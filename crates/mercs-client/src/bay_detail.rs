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
        let tint = if item.damaged {
            palette::MONEY_NEG
        } else if counts {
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
        } else if counts && item.damaged {
            " (damaged)"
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
/// no model for it. For the preview studio (`studio`) it is built as the
/// room's is, the remade Mech in its livery from its package.
#[allow(clippy::type_complexity)]
fn bay_model(
    ui: &Ui,
    archive: &Archive,
    entry: &HangarRow,
    dressed: Option<&crate::remake::Wearing>,
    studio: bool,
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
        let software = !studio
            && !crate::shell_environment::active(ui.ctx())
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
/// store once its own PAUSE (the desktop's) has answered. A turning clock
/// asks for the next frame's pass where it `repaints`; the preview studio
/// turns its Mech on the device without one.
fn turn_clock(ui: &Ui, response: &egui::Response, hold: f64, repaints: bool) -> PreviewClock {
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
        if !clock.paused && repaints {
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
        // A lane's preview (`turn_lane`) is rendered at the lane's pixels,
        // anti-aliased and under its own lights, off the frame; a
        // self-test's still, and the Hangar's own preview, on it.
        let sharp = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new(SHARP_LANE)))
            .unwrap_or(false);
        let look = format!(
            "{chassis}:{crest_key:?}:{wear:?}:{render_size:?}{}{}",
            if remade.is_some() { ":remade" } else { "" },
            if sharp { ":lane" } else { "" }
        );
        let context = ui.ctx().clone();
        let still = context
            .data(|d| d.get_temp::<bool>(egui::Id::new(super::TITLE_STILL)))
            .unwrap_or(false);
        let off_frame = sharp && !still && preview_worker_on();
        // **Paced** (a lane's, off the frame): as many samples as the last
        // pictures' cost says fit [`preview_budget`] while the Mech turns,
        // and every sample the target allows once it holds still.
        let full = if sharp {
            preview_samples(render_size)
        } else {
            1
        };
        let turned = format!("{look}:{}@", angle.to_bits());
        let key_at = |samples: u32| format!("{turned}{samples}");
        let image_id = egui::Id::new("bay-preview-image");
        let cached =
            context.data(|d| d.get_temp::<(String, egui::TextureHandle, egui::Rect)>(image_id));
        let (texture, uv) = match cached {
            Some((k, texture, uv)) if k == key_at(full) => (texture, uv),
            previous => {
                // The same turn at fewer samples: the Mech holds still, so
                // the whole picture is asked for; the paced one is drawn
                // until it is in.
                let holding = previous
                    .as_ref()
                    .is_some_and(|(k, _, _)| k.starts_with(&turned));
                let samples = if !off_frame || holding {
                    full
                } else {
                    samples_within(render_size, full, cost_per_sample(), preview_budget())
                };
                let job = PreviewJob {
                    key: key_at(samples),
                    look: look.clone(),
                    model: model.clone(),
                    remade: remade.clone(),
                    size: render_size,
                    samples,
                    angle,
                    wear,
                    rig: if sharp {
                        crate::hangar::preview_light::Rig::chosen()
                    } else {
                        None
                    },
                    asked: std::time::Instant::now(),
                    off_frame,
                };
                // What was drawn on the pass before this one is drawn until
                // the next picture is in; one left from an earlier visit is
                // not.
                let pass = context.cumulative_pass_nr();
                let shown_id = egui::Id::new(SHOWN_PASS);
                let shown = context.data(|d| d.get_temp::<u64>(shown_id));
                let previous =
                    previous.filter(|_| !off_frame || shown.is_some_and(|s| s + 1 >= pass));
                let image = if off_frame {
                    post_preview(job, &context);
                    // A picture of the Mech, or the look, the pilot has
                    // just stepped past is not shown.
                    take_preview().filter(|made| made.look == look)
                } else {
                    Some(job.make())
                };
                match (image, previous) {
                    (Some(made), previous) => {
                        PICTURES_SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        trace_preview(rect, context.pixels_per_point(), &made);
                        let PreviewImage { key, image, uv, .. } = made;
                        let texture = if let Some((_, mut texture, _)) = previous {
                            texture.set(image, egui::TextureOptions::LINEAR);
                            texture
                        } else {
                            context.load_texture("bay-preview", image, egui::TextureOptions::LINEAR)
                        };
                        context.data_mut(|d| d.insert_temp(image_id, (key, texture.clone(), uv)));
                        (texture, uv)
                    }
                    (None, Some((_, texture, uv))) => (texture, uv),
                    (None, None) => return,
                }
            }
        };
        // The pass is read before the write: the context's lock is not
        // re-entrant, and a read inside `data_mut` waits on itself.
        let pass = context.cumulative_pass_nr();
        context.data_mut(|d| d.insert_temp(egui::Id::new(SHOWN_PASS), pass));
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

/// **The software previews' pictures shown since the process began**, a
/// count for the instrument that times what each new picture costs the
/// main thread (`--selftest-preview-cost`). Counted, never read to draw.
static PICTURES_SHOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [`PICTURES_SHOWN`] as it stands.
pub(crate) fn pictures_shown() -> u64 {
    PICTURES_SHOWN.load(std::sync::atomic::Ordering::Relaxed)
}

/// **The most samples one preview frame renders**: the memory bound. A
/// sample holds 9 bytes while it is drawn (colour, depth, and the frame's
/// section byte), so the bound is 63 MB of transient memory on the CPU; the
/// image the GPU is given is one sample in four of it at most.
pub(super) const PREVIEW_MOST_SAMPLES: u64 = 7_000_000;

/// **Samples a pixel along each side** where the bound allows: four a
/// pixel, averaged, so the silhouette and the panel lines are anti-aliased
/// and the rasteriser's nearest texel fetch no longer sparkles as the Mech
/// turns (`MERCS_PREVIEW_SAMPLES`, 1 to 4, sets it).
pub(super) const PREVIEW_SAMPLES: u32 = 2;

/// `MERCS_PREVIEW_TARGET=before`: the target as it was before the owner's
/// "quite low-resolution" (480 wide whatever the lane, one sample a pixel).
fn preview_target_before() -> bool {
    static BEFORE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BEFORE.get_or_init(|| {
        std::env::var("MERCS_PREVIEW_TARGET").is_ok_and(|v| v.eq_ignore_ascii_case("before"))
    })
}

/// **The size the preview of a lane of `lane` points is rendered at** on a
/// display of `scale` pixels a point: **the lane's own pixels** (the
/// owner, tester plan 4: "quite low-resolution"; it was 480 wide whatever
/// the lane, which the toolkit then stretched over 1.7 to 2.7 pixels a
/// texel), giving way, shape kept, only past [`PREVIEW_MOST_SAMPLES`].
pub(super) fn preview_size(lane: egui::Vec2, scale: f32) -> (u32, u32) {
    if preview_target_before() {
        return (
            480,
            (480.0 * lane.y / lane.x.max(1.0)).clamp(320.0, 880.0) as u32,
        );
    }
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let mut size = (lane.x.max(1.0) * scale, lane.y.max(1.0) * scale);
    let most = PREVIEW_MOST_SAMPLES as f32;
    if size.0 * size.1 > most {
        let shrink = (most / (size.0 * size.1)).sqrt();
        size = (size.0 * shrink, size.1 * shrink);
    }
    let (mut w, mut h) = (
        (size.0.round() as u32).max(1),
        (size.1.round() as u32).max(1),
    );
    // Rounding may step a pixel past the bound.
    while u64::from(w) * u64::from(h) > PREVIEW_MOST_SAMPLES {
        if w >= h {
            w -= 1;
        } else {
            h -= 1;
        }
    }
    (w, h)
}

/// **Samples a pixel, along each side**, for a preview rendered at `size`:
/// [`PREVIEW_SAMPLES`] (or `MERCS_PREVIEW_SAMPLES`), fewer where that many
/// would pass [`PREVIEW_MOST_SAMPLES`], one at the least.
pub(super) fn preview_samples(size: (u32, u32)) -> u32 {
    if preview_target_before() {
        return 1;
    }
    static WANTED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let wanted = *WANTED.get_or_init(|| {
        std::env::var("MERCS_PREVIEW_SAMPLES")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|s| (1..=4).contains(s))
            .unwrap_or(PREVIEW_SAMPLES)
    });
    let pixels = u64::from(size.0) * u64::from(size.1);
    (1..=wanted)
        .rev()
        .find(|s| pixels * u64::from(s * s) <= PREVIEW_MOST_SAMPLES)
        .unwrap_or(1)
}

/// The context's flag `turn_lane` raises around its `draw_model`: render
/// this preview at its own size, anti-aliased, off the frame.
const SHARP_LANE: &str = "bay-preview-sharp";
/// The pass the software preview was last drawn on.
const SHOWN_PASS: &str = "bay-preview-shown";

/// **How long one picture of a lane's preview may take while the Mech
/// turns**, in milliseconds (`MERCS_PREVIEW_BUDGET_MS`, 5 to 500): the
/// samples a pixel give way to it, the target's size never does. 40 ms
/// keeps the turn at 25 pictures a second or more on a CPU half as quick
/// as the one it was measured on.
pub(super) const PREVIEW_BUDGET_MS: f32 = 40.0;

/// [`PREVIEW_BUDGET_MS`], or its lever.
fn preview_budget() -> f32 {
    static BUDGET: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *BUDGET.get_or_init(|| {
        std::env::var("MERCS_PREVIEW_BUDGET_MS")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|ms| (5.0..=500.0).contains(ms))
            .unwrap_or(PREVIEW_BUDGET_MS)
    })
}

/// The last pictures' cost, nanoseconds a sample (an `f32`'s bits; 0 until
/// one is made), weighed half to the newest so a change of Mech is felt at
/// once.
static COST_PER_SAMPLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn cost_per_sample() -> Option<f32> {
    let bits = COST_PER_SAMPLE.load(std::sync::atomic::Ordering::Relaxed);
    (bits != 0).then(|| f32::from_bits(bits))
}

fn record_cost(samples: u64, took: std::time::Duration) {
    if samples == 0 {
        return;
    }
    let newest = took.as_nanos() as f32 / samples as f32;
    let weighed = cost_per_sample().map_or(newest, |last| (last + newest) * 0.5);
    COST_PER_SAMPLE.store(weighed.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// **The samples a side a turning preview at `size` is made with**: the
/// most, up to `full`, that `cost` (nanoseconds a sample, as measured) says
/// fit `budget_ms`; `full` until a picture has been measured, one at the
/// least.
pub(super) fn samples_within(
    size: (u32, u32),
    full: u32,
    cost: Option<f32>,
    budget_ms: f32,
) -> u32 {
    let Some(cost) = cost else {
        return full.max(1);
    };
    let pixels = f64::from(size.0) * f64::from(size.1);
    (1..=full.max(1))
        .rev()
        .find(|s| pixels * f64::from(s * s) * f64::from(cost) <= f64::from(budget_ms) * 1e6)
        .unwrap_or(1)
}

/// `MERCS_PREVIEW_WORKER=off`: a lane's preview rendered on the frame, as
/// the Hangar's own is.
fn preview_worker_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("MERCS_PREVIEW_WORKER").is_ok_and(|v| v.eq_ignore_ascii_case("off"))
    })
}

/// **One picture of the preview to make**: the Mech, its turn, the target
/// and its samples a side.
struct PreviewJob {
    key: String,
    /// The key less the turn: the Mech and its look, the target and its
    /// samples. A picture made for another look is not shown.
    look: String,
    model: std::sync::Arc<crate::hangar::MechPreview>,
    remade: Option<std::sync::Arc<crate::hangar::remade_soft::RemadeSoft>>,
    size: (u32, u32),
    samples: u32,
    angle: f32,
    wear: [u8; 8],
    /// The lights a lane's preview draws under; `None` is the hall's.
    rig: Option<crate::hangar::preview_light::Rig>,
    asked: std::time::Instant,
    off_frame: bool,
}

/// **A picture made**, ready for the toolkit: the image at the target's
/// size and the part of it the Mech covers.
struct PreviewImage {
    key: String,
    look: String,
    image: egui::ColorImage,
    uv: egui::Rect,
    size: (u32, u32),
    samples: u32,
    remade: bool,
    /// The rasteriser's time, and the whole job's (render, resolve, crop).
    rendered: std::time::Duration,
    made: std::time::Duration,
    asked: std::time::Instant,
    off_frame: bool,
}

impl PreviewJob {
    /// **Render the Mech at `samples` times the target along each side,
    /// average each block into one pixel** ([`resolve`]), and find the part
    /// the Mech covers.
    fn make(self) -> PreviewImage {
        let started = std::time::Instant::now();
        let (w, h) = self.size;
        let sampled = (w * self.samples, h * self.samples);
        let rig = self.rig.as_ref();
        let frame = match &self.remade {
            Some(remade) => remade.render_lit(sampled, self.angle, usize::MAX, self.wear, rig),
            None => self
                .model
                .render_picture(sampled, self.angle, self.wear, rig),
        };
        let rendered = started.elapsed();
        let colour = resolve(frame.image.colour, sampled, self.samples);
        // Keep the full camera framing, but don't rasterise the large
        // transparent margins as a textured UI quad on every frame.
        // One texel of padding preserves the bilinear silhouette edge.
        let mut min = [w, h];
        let mut max = [0, 0];
        for (index, pixel) in colour.iter().enumerate() {
            if pixel[3] == 0 {
                continue;
            }
            let x = index as u32 % w;
            let y = index as u32 / w;
            min[0] = min[0].min(x);
            min[1] = min[1].min(y);
            max[0] = max[0].max(x + 1);
            max[1] = max[1].max(y + 1);
        }
        let uv = egui::Rect::from_min_max(
            egui::pos2(
                min[0].saturating_sub(1) as f32 / w as f32,
                min[1].saturating_sub(1) as f32 / h as f32,
            ),
            egui::pos2(
                (max[0] + 1).min(w) as f32 / w as f32,
                (max[1] + 1).min(h) as f32 / h as f32,
            ),
        );
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            colour.as_flattened(),
        );
        record_cost(
            u64::from(sampled.0) * u64::from(sampled.1),
            started.elapsed(),
        );
        PreviewImage {
            key: self.key,
            look: self.look,
            image,
            uv,
            size: self.size,
            samples: self.samples,
            remade: self.remade.is_some(),
            rendered,
            made: started.elapsed(),
            asked: self.asked,
            off_frame: self.off_frame,
        }
    }
}

/// **`samples` x `samples` blocks of `colour` (straight alpha, `sampled`
/// in size) averaged into one pixel each**: the alpha by coverage, the
/// colour weighted by it, so an edge pixel the Mech half covers is the
/// Mech's colour at half its alpha and the page shows through as much.
/// Rows are shared among the machine's cores. One sample is `colour` as it
/// stands.
fn resolve(colour: Vec<[u8; 4]>, sampled: (u32, u32), samples: u32) -> Vec<[u8; 4]> {
    let s = samples.max(1) as usize;
    if s == 1 {
        return colour;
    }
    let (sw, sh) = (sampled.0 as usize, sampled.1 as usize);
    let (w, h) = (sw / s, sh / s);
    let mut out = vec![[0u8; 4]; w * h];
    if w == 0 || h == 0 {
        return out;
    }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 8));
    let rows = h.div_ceil(cores);
    let n = (s * s) as u32;
    let colour = &colour;
    std::thread::scope(|scope| {
        for (band, chunk) in out.chunks_mut(rows * w).enumerate() {
            scope.spawn(move || {
                for (i, pixel) in chunk.iter_mut().enumerate() {
                    let (x, y) = (i % w, band * rows + i / w);
                    let mut sum = [0u32; 4];
                    for dy in 0..s {
                        let row = (y * s + dy) * sw + x * s;
                        for p in &colour[row..row + s] {
                            let a = u32::from(p[3]);
                            for c in 0..3 {
                                sum[c] += u32::from(p[c]) * a;
                            }
                            sum[3] += a;
                        }
                    }
                    if sum[3] > 0 {
                        let average = |c: usize| ((sum[c] + sum[3] / 2) / sum[3]) as u8;
                        *pixel = [
                            average(0),
                            average(1),
                            average(2),
                            ((sum[3] + n / 2) / n) as u8,
                        ];
                    }
                }
            });
        }
    });
    out
}

/// **The preview's worker**: one thread that makes the newest picture asked
/// of it, so a lane's preview never holds the frame (a remade Mech at a
/// 1440p lane's pixels, anti-aliased, is some 40 ms of rasterising). The
/// page draws the last picture made until the next is in.
struct PreviewWorker {
    state: std::sync::Mutex<WorkerState>,
    asked: std::sync::Condvar,
}

#[derive(Default)]
struct WorkerState {
    /// The newest job, which replaces one not yet begun.
    waiting: Option<(PreviewJob, egui::Context)>,
    /// The key of the job being made.
    making: Option<String>,
    /// The last picture made and not yet taken.
    made: Option<PreviewImage>,
}

/// The worker, started on first use; `None` if its thread would not start,
/// for the caller to make the picture on the frame.
fn preview_worker() -> Option<&'static PreviewWorker> {
    static WORKER: std::sync::OnceLock<Option<&'static PreviewWorker>> = std::sync::OnceLock::new();
    *WORKER.get_or_init(|| {
        let worker: &'static PreviewWorker = Box::leak(Box::new(PreviewWorker {
            state: std::sync::Mutex::new(WorkerState::default()),
            asked: std::sync::Condvar::new(),
        }));
        std::thread::Builder::new()
            .name("mech-preview".into())
            .spawn(move || {
                loop {
                    let (job, context) = {
                        let mut state = worker.state.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if let Some((job, context)) = state.waiting.take() {
                                state.making = Some(job.key.clone());
                                break (job, context);
                            }
                            state = worker.asked.wait(state).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    let made = job.make();
                    {
                        let mut state = worker.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.making = None;
                        state.made = Some(made);
                    }
                    context.request_repaint();
                }
            })
            .ok()
            .map(|_| worker)
    })
}

/// **Ask the worker for `job`'s picture**, unless it is being made, made,
/// or asked for already; it replaces a job not yet begun. With no worker
/// the picture is made here and left to be taken.
fn post_preview(job: PreviewJob, context: &egui::Context) {
    let Some(worker) = preview_worker() else {
        let made = job.make();
        FALLBACK.with_borrow_mut(|slot| *slot = Some(made));
        return;
    };
    let mut state = worker.state.lock().unwrap_or_else(|e| e.into_inner());
    if state.making.as_deref() == Some(job.key.as_str())
        || state.made.as_ref().is_some_and(|m| m.key == job.key)
        || state
            .waiting
            .as_ref()
            .is_some_and(|(w, _)| w.key == job.key)
    {
        return;
    }
    state.waiting = Some((job, context.clone()));
    worker.asked.notify_one();
}

thread_local! {
    /// The picture made on the frame when the worker would not start.
    static FALLBACK: std::cell::RefCell<Option<PreviewImage>> =
        const { std::cell::RefCell::new(None) };
}

/// **The newest picture the worker has made**, if one is in.
fn take_preview() -> Option<PreviewImage> {
    match preview_worker() {
        Some(worker) => worker
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .made
            .take(),
        None => FALLBACK.with_borrow_mut(Option::take),
    }
}

/// **`MERCS_PREVIEW_TRACE=1`: one line for each picture the software
/// preview shows**: the lane it is drawn into (points and pixels), the
/// display's scale, the target the Mech is rendered at and its samples a
/// pixel, the part of the lane the Mech's own pixels cover and how far the
/// toolkit's bilinear filter stretches each texel over it, and the times:
/// the rasteriser's, the whole picture's, and from asking to showing.
fn trace_preview(rect: egui::Rect, scale: f32, made: &PreviewImage) {
    if std::env::var("MERCS_PREVIEW_TRACE").as_deref() != Ok("1") {
        return;
    }
    let (uv, target, samples) = (made.uv, made.size, made.samples);
    let drawn = uv.size() * rect.size() * scale;
    let texels = uv.size() * egui::vec2(target.0 as f32, target.1 as f32);
    println!(
        "mech preview: lane {:.0}x{:.0} pt at ({:.0}, {:.0}), scale {scale:.3}, lane {:.0}x{:.0} px; \
         target {}x{} px, {samples} sample(s) a side, texels nearest in the rasteriser, linear in the toolkit; \
         Mech drawn over {:.0}x{:.0} px from {:.0}x{:.0} texels ({:.2} px a texel); {}; \
         render {:.1} ms, picture {:.1} ms, asked to shown {:.1} ms, {}",
        rect.width(),
        rect.height(),
        rect.left(),
        rect.top(),
        rect.width() * scale,
        rect.height() * scale,
        target.0,
        target.1,
        drawn.x,
        drawn.y,
        texels.x,
        texels.y,
        drawn.y / texels.y.max(1.0),
        if made.remade { "remade" } else { "archive" },
        made.rendered.as_secs_f64() * 1000.0,
        made.made.as_secs_f64() * 1000.0,
        made.asked.elapsed().as_secs_f64() * 1000.0,
        if made.off_frame {
            "off the frame"
        } else {
            "on the frame"
        },
    );
}

/// Each section's wear on `entry`, 0 as authored to 255 destroyed.
fn section_wear(entry: &HangarRow) -> [u8; 8] {
    std::array::from_fn(|i| {
        entry
            .mech
            .sections
            .get(i)
            .map_or(0, mercs_shell::shell::SectionLine::wear)
    })
}

/// **Whether a preview of the bay hands its Mech to the preview studio**:
/// the studio stands (`crate::preview_studio::active`) and no room does. A
/// room draws its own Mech, so the two never draw one page's Mech.
fn studio_stands(ui: &Ui) -> bool {
    crate::preview_studio::active(ui.ctx()) && !crate::shell_environment::active(ui.ctx())
}

/// **`entry`'s Mech handed to the preview studio** (ADR 0310) to draw into
/// `rect` from `clock`'s turn, and the lane marked where the page would
/// have painted its picture, in that order of the page's shapes.
fn hand_to_studio(
    ui: &Ui,
    entry: &HangarRow,
    model: std::sync::Arc<crate::hangar::MechPreview>,
    rect: egui::Rect,
    clock: &PreviewClock,
) {
    crate::preview_studio::submit(
        ui.ctx(),
        crate::preview_studio::Request {
            model,
            wear: section_wear(entry),
            rect,
            scale: ui.ctx().pixels_per_point(),
            turn: crate::preview_studio::Turn {
                angle: clock.turn,
                speed: ROTATION_SPEED,
                paused: clock.paused,
                hold_until: clock.hold_until,
                time: clock.last_time,
                at: std::time::Instant::now(),
            },
            selected: None,
            click: None,
        },
    );
    crate::ui::mark_studio_lane(ui.painter(), rect);
}

/// **The desktop's preview of the bay's Mech** (the Hangar's and
/// Repair's): drawn by the shell's room where one stands; else by the
/// preview studio where it stands (its Mech the room's, remade where the
/// package has it, turning on the device); else the software picture.
pub(super) fn preview(ui: &mut Ui, archive: &Archive, entry: Option<&HangarRow>, size: egui::Vec2) {
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
        let Some(entry) = entry else {
            ui.allocate_space(size);
            return;
        };
        let studio = studio_stands(ui);
        let (chassis, crest_key, model, remade) = bay_model(ui, archive, entry, None, studio);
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
        let mut clock = turn_clock(ui, &response, DESKTOP_HOLD, !studio);
        if studio {
            hand_to_studio(ui, entry, model, rect, &clock);
        } else {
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
        }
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
            // The studio's Mech holds or turns again from the next pass's
            // Mech, which this asks for.
            if studio {
                ui.ctx().request_repaint();
            }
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
/// phone). Where no room stands and the preview studio does, the studio
/// draws it (ADR 0310). Answers whether a model was drawn.
pub(super) fn turn_lane(
    ui: &mut Ui,
    archive: Option<&Archive>,
    entry: Option<&HangarRow>,
    rect: egui::Rect,
) -> bool {
    turn_lane_dressed(ui, archive, entry, rect, None, true)
}

/// **[`turn_lane`] with the Mech in `dressed`** (ADR 0287): a design's own
/// scheme, number and coating, the defaults filled in, where it wears any.
/// A page that may hand its lane to the preview studio says so (`studio`):
/// where the studio stands (`crate::preview_studio::active`) and no room
/// does, the Mech is the device's, drawn under the interface where the lane
/// is marked, and it turns there with no pass of the toolkit (ADR 0310).
pub(super) fn turn_lane_dressed(
    ui: &mut Ui,
    archive: Option<&Archive>,
    entry: Option<&HangarRow>,
    rect: egui::Rect,
    dressed: Option<&crate::remake::Wearing>,
    studio: bool,
) -> bool {
    let response = ui.interact(rect, egui::Id::new("touch-bay-lane"), egui::Sense::DRAG);
    let Some(entry) = entry else {
        return false;
    };
    let studio = studio && studio_stands(ui);
    let clock = turn_clock(
        ui,
        &response,
        crate::ui::touch::kit::TURN_RESUME_AFTER,
        !studio,
    );
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(CLOCK), clock));
    let Some(archive) = archive else {
        return false;
    };
    let (chassis, crest_key, model, remade) = bay_model(ui, archive, entry, dressed, studio);
    let Some(model) = model else {
        return false;
    };
    if studio {
        hand_to_studio(ui, entry, model, rect, &clock);
        return true;
    }
    // The software frame is kept by its look: the livery is part of it.
    let chassis = match dressed {
        Some(dressed) => format!("{chassis}:{dressed:?}"),
        None => chassis,
    };
    let render_size = preview_size(rect.size(), ui.ctx().pixels_per_point());
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(SHARP_LANE), true));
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
    ui.ctx()
        .data_mut(|d| d.remove::<bool>(egui::Id::new(SHARP_LANE)));
    true
}

/// **The preview's turn held at `turn` radians**, paused, for a sheet's
/// stills (`--selftest-preview-studio-sheet`): the software preview and the
/// studio draw the Mech at the same angle.
pub(crate) fn hold_preview_turn(context: &egui::Context, turn: f64) {
    let now = context.input(|i| i.time);
    let clock = PreviewClock {
        turn,
        last_time: now,
        paused: true,
        hold_until: now,
    };
    context.data_mut(|d| d.insert_temp(egui::Id::new(CLOCK), clock));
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
    // **The software preview, the no-device fallback** (ADR 0310): no host
    // stands the preview studio here (`preview_studio::active` is false
    // until a host with a device says otherwise), so every page these tests
    // draw paints item 35's software picture, as a machine with no device
    // does, whatever `MERCS_PREVIEW_STUDIO` says.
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

    /// **The preview is rendered at the lane's own pixels** (the owner:
    /// "quite low-resolution"; it was 480 wide whatever the lane): the
    /// lane's points times the display's scale, the lanes as the pages
    /// draw them (traced by their self-tests) at 1920x1080, 2560x1440 and on
    /// the touch frame at 2400x1080; and anti-aliased, two samples a side,
    /// where that stays within the bound.
    #[test]
    fn the_preview_target_follows_the_lane_and_the_scale() {
        for (lane, scale, want) in [
            // Instant Action at 1920x1080 and 2560x1440.
            (egui::vec2(962.0, 962.0), 1.0, (962, 962)),
            (egui::vec2(962.0, 962.0), 4.0 / 3.0, (1283, 1283)),
            // Multiplayer at the same two.
            (egui::vec2(921.0, 921.0), 1.0, (921, 921)),
            (egui::vec2(921.0, 921.0), 4.0 / 3.0, (1228, 1228)),
            // Both on the touch frame at 2400x1080, and the touch Hangar's
            // drag lane there.
            (egui::vec2(339.0, 339.0), 2.455, (832, 832)),
            (egui::vec2(240.0, 248.0), 2.455, (589, 609)),
            // A lane that is not square keeps its shape.
            (egui::vec2(600.0, 400.0), 1.5, (900, 600)),
        ] {
            let size = preview_size(lane, scale);
            assert_eq!(size, want, "{lane:?} at {scale}");
            assert_eq!(preview_samples(size), 2, "{size:?} is anti-aliased");
        }
    }

    /// **The resolve averages by coverage**: a block the Mech half covers is
    /// the Mech's colour at half alpha (not darkened toward the clear
    /// background's black), a full one its average, an empty one clear.
    #[test]
    fn the_resolve_keeps_an_edge_its_colour_at_its_coverage() {
        let (red, blue, clear) = ([200, 40, 20, 255], [20, 40, 200, 255], [0, 0, 0, 0]);
        // Three 2x2 blocks side by side, 6 x 2 samples.
        let colour = vec![
            red, clear, red, blue, clear, clear, red, clear, red, blue, clear, clear,
        ];
        let out = resolve(colour, (6, 2), 2);
        assert_eq!(
            out,
            vec![[200, 40, 20, 128], [110, 40, 110, 255], [0, 0, 0, 0]]
        );
        assert_eq!(resolve(vec![red, blue], (2, 1), 1), vec![red, blue]);
    }

    /// **The memory bound holds at the largest size**: Instant Action's
    /// lane (the larger) on a 4K display and past it, and a lane no display
    /// draws, render within [`PREVIEW_MOST_SAMPLES`], giving up the extra
    /// samples first and the size only past that.
    #[test]
    fn the_preview_stays_within_its_memory_bound() {
        for (lane, scale) in [
            (egui::vec2(962.0, 962.0), 2.0),
            (egui::vec2(962.0, 962.0), 3.0),
            (egui::vec2(4000.0, 3000.0), 4.0),
        ] {
            let size = preview_size(lane, scale);
            let samples = u64::from(preview_samples(size));
            let rendered = u64::from(size.0) * u64::from(size.1) * samples * samples;
            assert!(
                rendered <= PREVIEW_MOST_SAMPLES,
                "{lane:?} at {scale}: {size:?} x{samples}"
            );
        }
        // 4K keeps its full size at one sample: 1924 x 1924.
        assert_eq!(preview_size(egui::vec2(962.0, 962.0), 2.0), (1924, 1924));
        assert_eq!(preview_samples((1924, 1924)), 1);
        // Past the bound the size gives way, keeping its shape.
        let (w, h) = preview_size(egui::vec2(4000.0, 3000.0), 4.0);
        assert!((w as f32 / h as f32 - 4.0 / 3.0).abs() < 0.01, "{w}x{h}");
        assert!(u64::from(w) * u64::from(h) <= PREVIEW_MOST_SAMPLES);
    }

    /// **A turning preview gives up samples, never its size, to its time
    /// budget**, by the cost measured: every sample until a picture has
    /// been measured; at the remade Mech's 8 to 11 ns a sample (measured on
    /// the development machine) the multiplayer page's 1080p target turns
    /// at two samples a side and its 1440p one at one; on a CPU twice as
    /// slow the 1080p one gives way too; never fewer than one.
    #[test]
    fn a_turning_preview_keeps_to_its_time_budget() {
        assert_eq!(samples_within((1228, 1228), 2, None, 40.0), 2);
        assert_eq!(samples_within((1228, 1228), 2, Some(11.0), 40.0), 1);
        assert_eq!(samples_within((921, 921), 2, Some(8.0), 40.0), 2);
        assert_eq!(samples_within((921, 921), 2, Some(16.0), 40.0), 1);
        assert_eq!(samples_within((1924, 1924), 1, Some(100.0), 40.0), 1);
        assert_eq!(samples_within((921, 921), 2, Some(11.0), 400.0), 2);
    }

    /// **The pictures for the owner's sheet**: the same Mech at the same
    /// turn, as the pages made it before (480 wide, one sample, the hall's
    /// light) and now (each page's target at each size, its samples, and
    /// one sample as it turns), the archive's Mech, the remade one, and the
    /// remade one in a design's paint. Written to `MERCS_PREVIEW_SHEET_OUT`.
    #[test]
    #[ignore = "review instrument; needs MERCS_PRJ, MERCS_REMAKE and MERCS_PREVIEW_SHEET_OUT"]
    fn preview_pictures_for_the_sheet() {
        // An instrument: with no folder named it has nothing to write.
        let Ok(out) = std::env::var("MERCS_PREVIEW_SHEET_OUT") else {
            return;
        };
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let chassis = std::env::var("MERCS_PREVIEW_CHASSIS").unwrap_or_else(|_| "timbrwlf".into());
        let model = std::sync::Arc::new(
            crate::hangar::MechPreview::build_archive(&bytes, &chassis).unwrap(),
        );
        let light = (
            0.65,
            mercs_render::math::Vec3::new(-0.35, -0.78, -0.5),
            0.65,
        );
        let geometry = mercs_assets::chassis_model::geometry(&bytes, &chassis, 1);
        let sides = std::array::from_fn(|s| s as u8);
        let remade = crate::hangar::remade_soft::build_dressed(
            &chassis,
            &geometry,
            sides,
            light,
            crate::remake::Dress::market(&chassis),
        )
        .map(std::sync::Arc::new);
        let painted = crate::hangar::remade_soft::build_dressed(
            &chassis,
            &geometry,
            sides,
            light,
            crate::remake::Dress::owned(&bytes, "tiger desert".into(), 42, "gold".into(), None),
        )
        .map(std::sync::Arc::new);
        let turn = std::env::var("MERCS_PREVIEW_SHEET_TURN")
            .ok()
            .and_then(|t| t.parse::<f32>().ok())
            .unwrap_or(std::f32::consts::PI + 0.75);
        let rig = crate::hangar::preview_light::Rig::chosen();
        for (mech, soft) in [("archive", None), ("remade", remade), ("painted", painted)] {
            if mech != "archive" && soft.is_none() {
                continue;
            }
            for (look, size) in [
                ("before", (480, 480)),
                ("ia-1080", (962, 962)),
                ("ia-1440", (1283, 1283)),
                ("mp-1080", (921, 921)),
                ("mp-1440", (1228, 1228)),
                ("touch", (832, 832)),
            ] {
                let before = look == "before";
                let samples = preview_samples(size);
                for (suffix, samples) in [("", samples), ("-turning", 1)] {
                    if before && !suffix.is_empty() {
                        continue;
                    }
                    let made = PreviewJob {
                        key: String::new(),
                        look: String::new(),
                        model: model.clone(),
                        remade: soft.clone(),
                        size,
                        samples: if before { 1 } else { samples },
                        angle: turn,
                        wear: [0; 8],
                        rig: if before { None } else { rig },
                        asked: std::time::Instant::now(),
                        off_frame: false,
                    }
                    .make();
                    let pixels: Vec<[u8; 4]> = made
                        .image
                        .pixels
                        .iter()
                        .map(|c| c.to_srgba_unmultiplied())
                        .collect();
                    std::fs::write(
                        out.join(format!("{mech}-{look}{suffix}.png")),
                        mercs_render::png::encode_rgba(size.0, size.1, &pixels),
                    )
                    .unwrap();
                }
            }
        }
    }

    /// **What one picture of a lane's preview costs**, the archive's Mech
    /// and (with `MERCS_REMAKE` naming the packages) the remade one: the
    /// target as it was (480 wide, one sample, the hall's light) and the
    /// lanes' targets now (their samples, the rig, the resolve and the
    /// crop), the median and the most of twenty turns each.
    #[test]
    #[ignore = "release-mode timing instrument; needs MW2.PRJ via MERCS_PRJ, MERCS_REMAKE for the remade"]
    fn preview_render_cost_by_size() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let chassis = std::env::var("MERCS_PREVIEW_CHASSIS").unwrap_or_else(|_| "timbrwlf".into());
        let model = std::sync::Arc::new(
            crate::hangar::MechPreview::build_archive(&bytes, &chassis).unwrap(),
        );
        let remade = std::env::var_os("MERCS_REMAKE").and_then(|_| {
            let geometry = mercs_assets::chassis_model::geometry(&bytes, &chassis, 1);
            crate::hangar::remade_soft::build_dressed(
                &chassis,
                &geometry,
                std::array::from_fn(|s| s as u8),
                (
                    0.65,
                    mercs_render::math::Vec3::new(-0.35, -0.78, -0.5),
                    0.65,
                ),
                crate::remake::Dress::market(&chassis),
            )
            .map(std::sync::Arc::new)
        });
        let rig = crate::hangar::preview_light::Rig::chosen();
        let cases: [(&str, (u32, u32), bool); 7] = [
            ("before", (480, 480), false),
            ("IA 1080p", (962, 962), true),
            ("IA 1440p", (1283, 1283), true),
            ("MP 1080p", (921, 921), true),
            ("MP 1440p", (1228, 1228), true),
            ("touch", (832, 832), true),
            ("IA 4K", (1924, 1924), true),
        ];
        for (label, size, lane) in cases {
            for remade in [None, remade.clone()] {
                let name = if remade.is_some() {
                    "remade"
                } else {
                    "archive"
                };
                if name == "remade" && std::env::var_os("MERCS_REMAKE").is_none() {
                    continue;
                }
                let samples = if lane { preview_samples(size) } else { 1 };
                let mut times = Vec::new();
                for index in 0..20 {
                    let job = PreviewJob {
                        key: String::new(),
                        look: String::new(),
                        model: model.clone(),
                        remade: remade.clone(),
                        size,
                        samples,
                        angle: 3.34 + index as f32 * 0.004,
                        wear: [0; 8],
                        rig: if lane { rig } else { None },
                        asked: std::time::Instant::now(),
                        off_frame: false,
                    };
                    let started = std::time::Instant::now();
                    std::hint::black_box(job.make());
                    times.push(started.elapsed().as_secs_f64() * 1000.0);
                }
                times.sort_by(f64::total_cmp);
                println!(
                    "preview cost: {chassis} {name} {label}: target {}x{} x{samples} a side, \
                     median {:.1} ms, max {:.1} ms",
                    size.0,
                    size.1,
                    times[times.len() / 2],
                    times[times.len() - 1]
                );
            }
        }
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
