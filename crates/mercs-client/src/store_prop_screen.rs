use super::*;
use mercs_shell::shell::StockDisplay;
use std::sync::Arc;

// The principal original Store clips contain 60 frames at 1000/71 fps.
const TURN_SECONDS: f32 = 4.26;

#[derive(Clone, Copy)]
struct Pose {
    yaw: f32,
    pitch: f32,
    auto: bool,
    last_time: f64,
    hold_until: f64,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.25,
            auto: true,
            last_time: 0.0,
            hold_until: 0.0,
        }
    }
}

impl Pose {
    fn for_family(family: StockDisplay) -> Self {
        let mut pose = Self::default();
        // Match the principal clips' opening side: laser/ammo tips point right,
        // equipment cases left, ballistic barrel left and missile tubes right.
        if matches!(
            family,
            StockDisplay::Energy | StockDisplay::Ammunition | StockDisplay::Equipment
        ) {
            pose.yaw = std::f32::consts::PI - pose.yaw;
        }
        pose
    }
}

pub(super) fn draw(ui: &mut Ui, family: Option<StockDisplay>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 172.0), egui::Sense::DRAG);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("store-prop-rect"), rect));
        let Some(family) = family else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Select a category to inspect its display",
                ui::font_id(&type_ramp::BODY_SMALL),
                colour(palette::TEXT_MUTED),
            );
            ui.allocate_space(egui::vec2(1.0, 40.0));
            return;
        };
        let now = ui.input(|i| i.time);
        let mut pose = turn_and_paint(ui, family, rect, &response, 1.25);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 32.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                muted(ui, family.label());
                ui.add_space(12.0);
                muted(ui, "Drag to rotate");
                let button = ui.add(
                    egui::Button::new(if pose.auto { "PAUSE" } else { "ROTATE" })
                        .min_size(egui::vec2(76.0, 32.0)),
                );
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("store-prop-auto-rect"), button.rect)
                });
                if button.clicked() {
                    pose.auto = !pose.auto;
                }
                let reset =
                    ui.add(egui::Button::new("RESET VIEW").min_size(egui::vec2(100.0, 32.0)));
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("store-prop-reset-rect"), reset.rect)
                });
                if reset.clicked() {
                    pose = Pose {
                        last_time: now,
                        ..Pose::for_family(family)
                    };
                }
            },
        );
        ui.add_space(8.0);
        if pose.auto {
            ui.ctx().request_repaint();
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new(("store-prop-pose", family)), pose));
    });
}

/// **The touch Store's drag lane** (board 3: the prop you turn, its own
/// drag lane, never a pad stop): the family's prop turned by a finger's
/// drag (`Sense::DRAG` alone) or the pad's right stick and painted into
/// `rect` as the desktop's; with no family, the desktop's words. **A touch
/// stops its turn at once** and it turns by itself again
/// [`crate::ui::touch::kit::TURN_RESUME_AFTER`] seconds after the last
/// touch or stick ends (the owner, 2026-12-09: no PAUSE on the phone).
pub(crate) fn turn_lane(ui: &mut Ui, family: Option<StockDisplay>, rect: egui::Rect) {
    let response = ui.interact(rect, egui::Id::new("touch-store-lane"), egui::Sense::DRAG);
    let Some(family) = family else {
        // The desktop's words, wrapped to the lane.
        let galley = crate::ui::touch::kit::text(
            ui.painter(),
            "Select a category to inspect its display",
            12.0,
            crate::ui::touch::kit::Face::Mono,
            0.0,
            Some(rect.width() - 24.0),
        );
        ui.painter().galley(
            rect.center() - galley.size() * 0.5,
            galley,
            colour(palette::TEXT_MUTED),
        );
        return;
    };
    let pose = turn_and_paint(
        ui,
        family,
        rect,
        &response,
        crate::ui::touch::kit::TURN_RESUME_AFTER,
    );
    if pose.auto {
        ui.ctx().request_repaint();
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(("store-prop-pose", family)), pose));
}

/// The family's prop's turn and tilt, as its pose last left them.
#[cfg(test)]
pub(crate) fn yaw_pitch(context: &egui::Context, family: StockDisplay) -> Option<(f32, f32)> {
    context
        .data(|d| d.get_temp::<Pose>(egui::Id::new(("store-prop-pose", family))))
        .map(|pose| (pose.yaw, pose.pitch))
}

/// The desktop's RESET VIEW: the family's opening turn and tilt, turning
/// by itself.
pub(crate) fn reset_view(context: &egui::Context, family: StockDisplay) {
    let now = context.input(|i| i.time);
    let id = egui::Id::new(("store-prop-pose", family));
    context.data_mut(|d| {
        d.insert_temp(
            id,
            Pose {
                last_time: now,
                ..Pose::for_family(family)
            },
        );
    });
}

/// **The prop turned and painted into `rect`**: the pose advanced, held
/// while `response` is pressed or dragged or the right stick moves and for
/// `hold` seconds after, turned
/// and tilted by the drag; the render kept while the pose stands. Answers
/// the pose, for the caller to store once its buttons have answered.
fn turn_and_paint(
    ui: &mut Ui,
    family: StockDisplay,
    rect: egui::Rect,
    response: &egui::Response,
    hold: f64,
) -> Pose {
        let model_id = egui::Id::new(("store-prop-model", family));
        let model = ui
            .ctx()
            .data(|d| {
                d.get_temp::<Result<Arc<crate::store_prop::StoreProp>, &'static str>>(model_id)
            })
            .unwrap_or_else(|| {
                let model = crate::store_prop::StoreProp::load(family).map(Arc::new);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(model_id, model.clone()));
                model
            });
        let pose_id = egui::Id::new(("store-prop-pose", family));
        let mut pose = ui
            .ctx()
            .data(|d| d.get_temp::<Pose>(pose_id))
            .unwrap_or_else(|| Pose::for_family(family));
        let now = ui.input(|i| i.time);
        // The pad's right stick turns and tilts it as a drag does.
        let look = ui::pad_look(ui.ctx());
        if response.is_pointer_button_down_on() || response.dragged() || look != egui::Vec2::ZERO {
            pose.hold_until = now + hold;
        }
        pose.yaw -= look.x * ui::PAD_TURN_PER_SECOND;
        pose.pitch = (pose.pitch - look.y * ui::PAD_TURN_PER_SECOND * 0.5).clamp(-0.8, 0.8);
        if pose.auto && now > pose.hold_until {
            pose.yaw -= (now - pose.last_time.max(pose.hold_until)).clamp(0.0, 0.1) as f32
                * std::f32::consts::TAU
                / TURN_SECONDS;
        }
        pose.last_time = now;
        if response.dragged() {
            pose.yaw -= response.drag_delta().x * 0.008;
            pose.pitch = (pose.pitch + response.drag_delta().y * 0.005).clamp(-0.8, 0.8);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let image_id = egui::Id::new("store-prop-image");
        let key = (family, pose.yaw.to_bits(), pose.pitch.to_bits());
        let cached = ui
            .ctx()
            .data(|d| d.get_temp::<((StockDisplay, u32, u32), egui::TextureHandle)>(image_id));
        match model {
            Ok(model) => {
                let texture = match cached {
                    Some((previous, texture)) if previous == key => texture,
                    previous => {
                        let frame = model.render((768, 216), pose.yaw, pose.pitch);
                        let pixels: Vec<u8> = frame.colour.iter().flatten().copied().collect();
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &pixels,
                        );
                        let texture = if let Some((_, mut texture)) = previous {
                            texture.set(image, egui::TextureOptions::LINEAR);
                            texture
                        } else {
                            ui.ctx()
                                .load_texture("store-prop", image, egui::TextureOptions::LINEAR)
                        };
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(image_id, (key, texture.clone())));
                        texture
                    }
                };
                // Preserve the mesh image's aspect ratio at non-16:9 resolutions.
                let width = rect.width().min(rect.height() * 768.0 / 216.0);
                let image_rect = egui::Rect::from_center_size(
                    rect.center(),
                    egui::vec2(width, width * 216.0 / 768.0),
                );
                ui.painter().image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            Err(reason) => {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    reason,
                    ui::font_id(&type_ramp::BODY_SMALL),
                    colour(palette::TEXT_MUTED),
                );
            }
        }
        pose
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn prop_repaint_matches_full_paint_through_motion_family_changes_and_resize() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join("mercs-store-prop-repaint"),
        ));
        super::super::super::super::prepare_store_review(&mut shell, &archive);
        shell.select_tab(mercs_shell::Tab::Store);
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(1080.0);
        let mut cached = mercs_render::raster::Framebuffer::new(1920, 1080);
        let mut previous = None;
        for index in 0..18 {
            if index == 4 {
                shell.filter_stock(String::new(), StockFilter::Ballistic);
            }
            if index == 8 {
                shell.filter_stock(String::new(), StockFilter::Ammunition);
            }
            if index == 12 {
                shell.filter_stock(String::new(), StockFilter::Equipment);
            }
            if index == 16 {
                shell.select_tab(mercs_shell::Tab::Repair);
            }
            let size = if index >= 10 {
                (960, 600)
            } else {
                (1920, 1080)
            };
            if (cached.width, cached.height) != size {
                cached = mercs_render::raster::Framebuffer::new(size.0, size.1);
            }
            let family = shell.store_view().display;
            let (paint, _) = host.run(size, |context| {
                if let Some(family) = family {
                    context.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new(("store-prop-pose", family)),
                            Pose {
                                yaw: 0.55 + index as f32 * 0.09,
                                ..Default::default()
                            },
                        )
                    });
                }
                super::super::super::draw(context, &mut shell, &archive, &mut None, &mut None);
            });
            paint.paint_changed(previous.as_ref(), &mut cached);
            let mut full = mercs_render::raster::Framebuffer::new(size.0, size.1);
            full.clear_transparent();
            paint.paint(&mut full);
            assert_eq!(cached.colour, full.colour, "frame {index}, size {size:?}");
            previous = Some(paint);
        }
    }
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn prop_drag_and_rotation_reuse_texture_and_do_not_transact() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let root = std::env::temp_dir().join(format!("mercs-store-prop-ui-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(root));
        super::super::super::super::prepare_store_review(&mut shell, &archive);
        shell.select_tab(mercs_shell::Tab::Store);
        let before = shell.career.clone();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let clock = std::cell::Cell::new(0.0);
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            clock.set(clock.get() + 0.1);
            let _ = context.run(
                egui::RawInput {
                    time: Some(clock.get()),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::super::draw(context, shell, &archive, &mut None, &mut None);
                },
            );
        };
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for _ in 0..4 {
            frame(&mut shell, vec![]);
        }
        let pose = || {
            context
                .data(|d| {
                    d.get_temp::<Pose>(egui::Id::new(("store-prop-pose", StockDisplay::Energy)))
                })
                .unwrap()
        };
        let texture = || {
            context
                .data(|d| {
                    d.get_temp::<((StockDisplay, u32, u32), egui::TextureHandle)>(egui::Id::new(
                        "store-prop-image",
                    ))
                })
                .unwrap()
                .1
                .id()
        };
        let original_pose = pose();
        assert!(original_pose.auto, "Store starts rotating without a click");
        let expected =
            Pose::for_family(StockDisplay::Energy).yaw - 0.4 * std::f32::consts::TAU / TURN_SECONDS;
        assert!(
            (original_pose.yaw - expected).abs() < 0.0001,
            "reference loop cadence"
        );
        let original_texture = texture();
        let rect = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("store-prop-rect")))
            .unwrap();
        let start = rect.center();
        let end = start + egui::vec2(70.0, 15.0);
        frame(
            &mut shell,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        frame(&mut shell, vec![egui::Event::PointerMoved(end)]);
        frame(&mut shell, vec![pointer(end, false)]);
        assert!(pose().yaw < original_pose.yaw && pose().pitch > original_pose.pitch);
        assert_eq!(
            texture(),
            original_texture,
            "drag updates the resident texture"
        );
        let click_auto = |shell: &mut Shell| {
            let point = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("store-prop-auto-rect")))
                .unwrap()
                .center();
            frame(shell, vec![egui::Event::PointerMoved(point)]);
            frame(shell, vec![pointer(point, true)]);
            frame(shell, vec![pointer(point, false)]);
        };
        assert!(pose().auto);
        let initial = pose().yaw;
        for _ in 0..18 {
            frame(&mut shell, vec![]);
        }
        assert!(pose().yaw < initial);
        click_auto(&mut shell);
        assert!(!pose().auto);
        let paused = pose().yaw;
        for _ in 0..3 {
            frame(&mut shell, vec![]);
        }
        assert_eq!(pose().yaw, paused);
        click_auto(&mut shell);
        assert!(pose().auto);
        frame(&mut shell, vec![]);
        assert!(pose().yaw < paused, "resume continues the turn");
        let reset = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("store-prop-reset-rect")))
            .unwrap()
            .center();
        frame(
            &mut shell,
            vec![egui::Event::PointerMoved(reset), pointer(reset, true)],
        );
        frame(&mut shell, vec![pointer(reset, false)]);
        assert_eq!(pose().yaw, Pose::for_family(StockDisplay::Energy).yaw);
        assert!(pose().auto, "reset restores the automatic opening view");
        assert_eq!(texture(), original_texture);
        assert_eq!(
            shell.career, before,
            "inspection cannot buy, sell, repair or accept a refit"
        );
    }
}
