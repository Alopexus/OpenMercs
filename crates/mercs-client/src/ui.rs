//! The shell's UI toolkit, hosted through the device seam.
//!
//! [ADR 0021](../../../docs/decisions/0021-the-shell-ui-system.md): `egui`
//! enters this crate and nowhere else, and neither `egui-winit` nor
//! `egui-wgpu` enters at all. This module is the two things they would have
//! been: it turns `winit` events into the toolkit's input, and it turns the
//! toolkit's tessellated meshes into [`mesh2d`] triangles drawn into the
//! premultiplied overlay layer the HUD draws into, which each device
//! composites once a frame. That is the campaign plan's Route A: the shell
//! draws on both backends with no device code of its own, whichever
//! renderer flies under it.
//!
//! **Milestone 0 of the campaign plan is the spike this module exists
//! for**: [`spike`] is the test screen, and the cost of running the toolkit
//! and of painting its output is what the milestone measures. Nothing here
//! is a screen of the game yet.
//!
//! Coordinates: the toolkit lays out in points and the layer is in pixels;
//! [`UiHost::pixels_per_point`] is the scale between them, chosen from the
//! frame's height so a screen keeps its proportions at 960 by 600 and at
//! 1440p.
//!
//! [`mesh2d`]: mercs_render::mesh2d

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use mercs_render::mesh2d::{self, MeshStats, MeshTexture, MeshVertex};
use mercs_render::overlay::Rect;
use mercs_render::raster::Framebuffer;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WinitKey, NamedKey};

#[path = "ui_touch.rs"]
pub mod touch;

/// The toolkit's context and the state a platform integration keeps for it:
/// the textures it has uploaded, the events gathered since the last run,
/// the modifiers, and where the pointer is.
pub struct UiHost {
    context: egui::Context,
    /// The frame height at which one point is one pixel: 720 for the
    /// spike, the sheet's 1080 for the shell.
    reference_height: f32,
    textures: HashMap<egui::TextureId, Rc<MeshTexture>>,
    events: Vec<egui::Event>,
    dropped_files: Vec<egui::DroppedFile>,
    modifiers: egui::Modifiers,
    pointer: Option<egui::Pos2>,
    started: Instant,
    pixels_per_point: f32,
    /// Where the focused text field is, in points, when the last run left
    /// one focused: what the toolkit hands the platform for its input method.
    text_field: Option<egui::Rect>,
    /// The right stick's travel since the last run; see [`pad_look`].
    pad_look: egui::Vec2,
    /// The key the last pad step pushed, and how many more times it may be
    /// pushed again to carry the focus past a surface; see
    /// [`is_pointer_surface`].
    pad_step: Option<(egui::Key, u8)>,
    /// **Whether a finger is the pointer** ([`touch::touch_shell`] when the
    /// host is made): a `WindowEvent::Touch` is fed to the toolkit only then.
    touch: bool,
    /// The finger that is the pointer while it is down; see
    /// [`touch::pointer_events`].
    finger: Option<u64>,
    /// **The fit frame** ([`touch::fit_scale`]), in units, when the host
    /// lays out on it rather than on [`Self::reference_height`].
    fit: Option<egui::Vec2>,
    /// The display's pixels per dp (winit's scale factor), for the fit
    /// rule's floor.
    density: f32,
}

/// What one run of the toolkit produced: the meshes to paint, the textures
/// they reference, and the scale to paint them at. Cheap to clone and to
/// keep on the client between the run and the frame's tail, which is where
/// it is painted.
#[derive(Clone)]
pub struct UiPaint {
    primitives: Rc<Vec<egui::ClippedPrimitive>>,
    textures: HashMap<egui::TextureId, Rc<MeshTexture>>,
    pixels_per_point: f32,
    size: (u32, u32),
}

/// **A fresh name for a screen layer's contents.** Every caller that paints
/// a new picture into a kept layer mints one of these and hands it to
/// [`mercs_render::device::Device::screen`] with the layer, so a device that
/// holds the layer resident knows whether what it holds is still the
/// picture. Minted here, from one counter, rather than kept per caller: two
/// different layers must never carry the same number, and the client has
/// several — the mission's screen, the shell's, and the self-test's.
pub fn next_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// **The preview studio's lane** (ADR 0310): the texture a page's marker
/// names ([`mark_studio_lane`]) where the device draws a Mech in place of
/// the toolkit's picture of it. No image is ever held under it.
pub const STUDIO_LANE: egui::TextureId = egui::TextureId::User(0x5354_5544_494F);

/// **Mark `rect` as the preview studio's lane**, where the page would have
/// painted its picture of the Mech, in the order it would have painted it.
/// What the toolkit drew before the mark is the lane's underlay, laid under
/// the Mech by the device ([`UiPaint::paint_underlay`]); what it draws
/// after lies over the Mech in the layer, as over the picture before. The
/// mark itself paints nothing.
pub fn mark_studio_lane(painter: &egui::Painter, rect: egui::Rect) {
    let mut mesh = egui::Mesh::with_texture(STUDIO_LANE);
    mesh.add_rect_with_uv(
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::TRANSPARENT,
    );
    painter.add(egui::Shape::mesh(mesh));
}

/// `clip` less `hole`: the up to four bands of it outside the hole.
fn around(clip: Rect, hole: Rect) -> [Option<Rect>; 4] {
    let (left, top) = (clip.x.max(hole.x), clip.y.max(hole.y));
    let right = (clip.x + clip.width).min(hole.x + hole.width);
    let bottom = (clip.y + clip.height).min(hole.y + hole.height);
    if left >= right || top >= bottom {
        return [Some(clip), None, None, None];
    }
    let band =
        |x: i32, y: i32, r: i32, b: i32| (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y));
    let (clip_right, clip_bottom) = (clip.x + clip.width, clip.y + clip.height);
    [
        band(clip.x, clip.y, clip_right, top),
        band(clip.x, bottom, clip_right, clip_bottom),
        band(clip.x, top, left, bottom),
        band(right, top, clip_right, bottom),
    ]
}

/// The cost of one run, for the instrument.
#[derive(Debug, Clone, Copy, Default)]
pub struct UiRun {
    /// Laying the screen out, in seconds.
    pub run_seconds: f64,
    /// Tessellating it into meshes, in seconds.
    pub tessellate_seconds: f64,
    /// Meshes and triangles produced.
    pub meshes: usize,
    pub triangles: usize,
    /// Whether the toolkit asked to be run again at once (an animation or
    /// a held control), rather than only on input.
    pub repaint_now: bool,
}

/// Keep the name and the website separate. Only the link opens a browser.
pub fn about_credits(ui: &mut egui::Ui, label: impl Fn(&str) -> egui::RichText) -> egui::Response {
    use mercs_shell::about::{CREDITS, WEBSITE};
    let [director, music, sound] = CREDITS;
    let credit = |ui: &mut egui::Ui, line: &str, index: i32| {
        let Some((before, after)) = line.split_once("Alopex") else {
            ui.label(label(line));
            return;
        };
        ui.label(label(before));
        let name = ui.add(egui::Label::new(label("Alopex")).selectable(false));
        let mut rect = name.rect;
        if touch::kit::fitted(ui.ctx()) {
            rect = egui::Rect::from_center_size(
                rect.center(),
                egui::vec2(rect.width(), touch::TARGET),
            );
        }
        let id = egui::Id::new(("about-alopex", index));
        ui.interact(rect, id, egui::Sense::click());
        ui.label(label(after));
    };
    let link = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            credit(ui, director.strip_suffix(WEBSITE).unwrap(), 0);
            let text = label(WEBSITE)
                .color(ui.visuals().hyperlink_color)
                .underline();
            let response = if touch::kit::fitted(ui.ctx()) {
                ui.add(
                    egui::Button::new(text)
                        .frame(false)
                        .min_size(egui::vec2(0., touch::TARGET)),
                )
            } else {
                ui.add(egui::Link::new(text))
            };
            let response = follow_focus(response);
            if response.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(WEBSITE));
            }
            response
        })
        .inner;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        credit(ui, music, 1);
    });
    ui.label(label(sound));
    link
}

#[cfg(not(target_os = "android"))]
fn open_credits_site() {
    #[cfg(target_os = "windows")]
    let opener = "explorer.exe";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opener = "xdg-open";
    // Reap the opener without holding up the frame or passing text to a shell.
    std::thread::spawn(move || {
        let _ = std::process::Command::new(opener)
            .arg(mercs_shell::about::WEBSITE)
            .status();
    });
}

#[cfg(target_os = "android")]
fn open_credits_site() {
    crate::android::open_credits_site();
}

impl UiHost {
    #[must_use]
    pub fn new() -> Self {
        let context = egui::Context::default();
        install_theme(&context);
        let mut host = Self {
            context,
            reference_height: 720.0,
            textures: HashMap::new(),
            events: Vec::new(),
            dropped_files: Vec::new(),
            modifiers: egui::Modifiers::default(),
            pointer: None,
            started: Instant::now(),
            pixels_per_point: 1.0,
            text_field: None,
            pad_look: egui::Vec2::ZERO,
            pad_step: None,
            touch: false,
            finger: None,
            fit: None,
            density: 1.0,
        };
        if touch::touch_shell() {
            host.set_touch(true);
        }
        host
    }

    /// **Take a finger as the pointer, or not** (made from
    /// [`touch::touch_shell`]; a test's lever). On, the click slop is the
    /// touch scale's ([`touch::CLICK_SLOP`], [`touch::CLICK_SECONDS`]); off,
    /// egui's own.
    pub fn set_touch(&mut self, on: bool) {
        self.touch = on;
        self.finger = None;
        let defaults = egui::InputOptions::default();
        self.context.options_mut(|o| {
            o.input_options.max_click_dist = if on {
                touch::CLICK_SLOP
            } else {
                defaults.max_click_dist
            };
            o.input_options.max_click_duration = if on {
                touch::CLICK_SECONDS
            } else {
                defaults.max_click_duration
            };
        });
    }

    /// The toolkit's context, for a test to read what a pass left
    /// (responses, the focus), and for the pad's B to close a touch page's
    /// own ask (`screens::touch_ask_back`).
    #[must_use]
    pub fn context(&self) -> &egui::Context {
        &self.context
    }

    /// Input for the next run, as the window would have handed it, for a
    /// test.
    #[cfg(test)]
    pub fn push_events(&mut self, events: Vec<egui::Event>) {
        self.events.extend(events);
    }

    /// The input waiting for the next run, taken, for a test that runs it
    /// through its own context on a modelled clock.
    #[cfg(test)]
    pub fn take_events(&mut self) -> Vec<egui::Event> {
        std::mem::take(&mut self.events)
    }

    /// **Lay out on the touch frame while the host takes touch**: the
    /// kit's 960 x 440 fitted to the display ([`touch::fit_scale`]) in place
    /// of the reference height. Nothing while touch is off.
    pub fn fit_touch_frame(&mut self) {
        if self.touch {
            self.fit = Some(touch::FRAME);
        }
    }

    /// [`Self::fit_touch_frame`], for a host made in a struct's literal.
    #[must_use]
    pub fn with_touch_frame(mut self) -> Self {
        self.fit_touch_frame();
        self
    }

    /// The display's pixels per dp, winit's scale factor, for the fit
    /// rule's 44 dp floor. A window's `ScaleFactorChanged` sets it too.
    pub fn set_display_density(&mut self, density: f64) {
        if density.is_finite() && density > 0.0 {
            self.density = density as f32;
        }
    }

    /// Add the right stick's travel: its deflection, right and up positive,
    /// times the seconds it was held.
    pub fn add_pad_look(&mut self, travel: egui::Vec2) {
        self.pad_look += travel;
    }

    /// **Where the focus rests**, for `MERCS_PAD_FOCUS_LOG`: the widget's
    /// id, its rectangle in points, what it senses, and whether it is a
    /// surface a pad step carries on past.
    #[must_use]
    pub fn focus_report(&self) -> Option<String> {
        let id = self.context.memory(egui::Memory::focused)?;
        let Some(response) = self.context.read_response(id) else {
            return Some(format!("{id:?} (no response this pass)"));
        };
        Some(format!(
            "{id:?} at {:?} click {} drag {} surface {}",
            response.rect,
            response.sense.senses_click(),
            response.sense.senses_drag(),
            is_pointer_surface(&response)
        ))
    }

    /// The text field the last run left focused, in points: while there is
    /// one the pad types rather than moves (see [`crate::osk`]).
    #[must_use]
    pub fn text_field(&self) -> Option<egui::Rect> {
        self.text_field
    }

    /// Whether this host lays out on the touch frame (`fit_touch_frame`).
    #[must_use]
    pub fn fits_touch(&self) -> bool {
        self.fit.is_some()
    }

    /// Whether the touch keyboard is open on a field ([`crate::osk`]):
    /// the pad then types, as it does in a focused field.
    #[must_use]
    pub fn keyboard_open(&self) -> bool {
        crate::osk::is_open(&self.context)
    }

    /// Text for the focused field, as a keyboard's would arrive.
    pub fn push_text(&mut self, text: &str) {
        self.events.push(egui::Event::Text(text.to_owned()));
    }

    /// **An event as a platform would hand it**: the server window's
    /// remote input (`server_window::Remote`), a test's lever.
    pub fn push_event(&mut self, event: egui::Event) {
        self.events.push(event);
    }

    /// The pixels a point covered at the last run.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.pixels_per_point
    }

    /// A key pressed and let go.
    pub fn push_key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            });
        }
    }

    /// **A key from the window**, as the toolkit's event. **A first arrow
    /// focuses the first control**, as a pad's first step does
    /// ([`Self::push_pad_step`]): with nothing focused egui ignores an arrow,
    /// and the title's column waited for Tab (the owner, 2026-11-27: "a
    /// first arrow on the title should focus the column the way a pad's
    /// first step currently does"). On a page that names its start
    /// ([`touch::kit::page_start`]) that control is the first.
    pub(crate) fn push_window_key(&mut self, key: egui::Key, pressed: bool, repeat: bool) {
        if pressed && is_arrow(key) && self.context.memory(egui::Memory::focused).is_none() {
            if let Some(start) = touch::kit::page_start_of(&self.context) {
                self.context.memory_mut(|m| m.request_focus(start));
                return;
            }
            self.push_key(egui::Key::Tab);
            return;
        }
        self.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: self.modifiers,
        });
    }

    /// **A pad's menu step** (ADR 0034). With nothing focused yet, the first
    /// direction is a `Tab`, which focuses the first control. After that a
    /// direction moves the focus by [`Self::pad_target`], the pad's own
    /// choice of the next control, and not by egui's arrow keys: egui's
    /// choice weighs a control half the screen up and across as nearer than
    /// one straight along, so on the briefing a step right from STAND DOWN
    /// went to the video's PAUSE and nothing led on to LAUNCH (the owner,
    /// twice, 2026-09-25). A control that drags (a slider) keeps left and
    /// right for its own value, as egui's arrows. Accept is `Enter`, which
    /// presses the focused control.
    pub fn push_pad_step(&mut self, step: crate::pad_bindings::MenuNav) {
        use crate::pad_bindings::MenuNav;
        // **LT and RT jump between the screen's panels** ([`pad_panel`]).
        if let MenuNav::PreviousPanel | MenuNav::NextPanel = step {
            self.jump_panel(step == MenuNav::NextPanel);
            self.pad_step = None;
            return;
        }
        let focused = self.context.memory(egui::Memory::focused);
        // **Left and Right on a ringed value step it** ([`pad_value`]),
        // the ring staying where it is.
        if let (Some(id), MenuNav::Left | MenuNav::Right) = (focused, step)
            && let Some(minus) = self.value_of(id)
        {
            let by: i8 = if step == MenuNav::Left { -1 } else { 1 };
            self.context
                .data_mut(|d| d.insert_temp(egui::Id::new(PAD_VALUE_STEP), (minus, by)));
            self.pad_step = None;
            return;
        }
        let drags = focused
            .and_then(|id| self.context.read_response(id))
            .is_some_and(|r| r.sense.senses_drag());
        let direction = match step {
            MenuNav::Up => Some(egui::Vec2::UP),
            MenuNav::Down => Some(egui::Vec2::DOWN),
            MenuNav::Left => Some(egui::Vec2::LEFT),
            MenuNav::Right => Some(egui::Vec2::RIGHT),
            _ => None,
        };
        if let (Some(id), Some(direction)) = (focused, direction)
            && !(drags && direction.y == 0.0)
        {
            // **Down from a tab of the touch strip** goes to the page's
            // first control (touch-kit-a.md, the one focus override).
            let page = (direction == egui::Vec2::DOWN)
                .then(|| touch::kit::down_band(&self.context, id))
                .flatten()
                .and_then(|band| self.first_in_band(band));
            if let Some(next) = page.or_else(|| self.pad_target(id, direction)) {
                // **A step into a panel that names its entry** lands there.
                let next = self.panel_entry(id, next).unwrap_or(next);
                self.context.memory_mut(|m| m.request_focus(next));
                self.follow_pad(id, next, direction);
            }
            self.pad_step = None;
            return;
        }
        // **The control A pressed** in a scroll area: a step that later
        // leaves the area brings it back into view ([`Self::follow_pad`]).
        if let (Some(id), MenuNav::Accept) = (focused, step) {
            let views = self.views();
            let pick = self
                .last_place(id)
                .and_then(|w| innermost(&views, &w).copied())
                .map(|view| (id, view));
            self.context.data_mut(|d| match pick {
                Some(pick) => d.insert_temp(egui::Id::new(PAD_PICK), pick),
                None => d.remove::<(egui::Id, View)>(egui::Id::new(PAD_PICK)),
            });
        }
        // **A touch page's start** (touch-kit-a.md, *Start*): the first
        // step with nothing focused lands on the control the page names, not
        // on the first widget Tab finds. The touch pages name one, and the
        // desktop's contracts board.
        if focused.is_none()
            && direction.is_some()
            && let Some(start) = self
                .held()
                .and_then(|hold| self.first_held(&hold))
                .or_else(|| touch::kit::page_start_of(&self.context))
        {
            self.context.memory_mut(|m| m.request_focus(start));
            self.pad_step = None;
            return;
        }
        let key = match step {
            MenuNav::Up | MenuNav::Down | MenuNav::Left | MenuNav::Right if focused.is_none() => {
                egui::Key::Tab
            }
            MenuNav::Up => egui::Key::ArrowUp,
            MenuNav::Down => egui::Key::ArrowDown,
            MenuNav::Left => egui::Key::ArrowLeft,
            MenuNav::Right => egui::Key::ArrowRight,
            MenuNav::Accept => egui::Key::Enter,
            MenuNav::Back | MenuNav::Menu => egui::Key::Escape,
            MenuNav::PreviousPanel | MenuNav::NextPanel => return,
            // The Mechlab's buttons are the shell's routing's (ADR 0302):
            // nothing reaches the toolkit from them.
            MenuNav::LeftBumper
            | MenuNav::RightBumper
            | MenuNav::West
            | MenuNav::North
            | MenuNav::View => return,
        };
        self.push_key(key);
        self.pad_step = matches!(
            key,
            egui::Key::Tab
                | egui::Key::ArrowUp
                | egui::Key::ArrowDown
                | egui::Key::ArrowLeft
                | egui::Key::ArrowRight
        )
        .then_some((key, SURFACE_SKIPS));
    }

    /// **The first control in a band** of the screen (`top` to `bottom`):
    /// among the last pass's controls the pad can stop on (as
    /// [`Self::pad_target`] takes them) whose top lies in it, the top-most,
    /// and of those level with it (within 8) the left-most.
    fn first_in_band(&self, (top, bottom): (f32, f32)) -> Option<egui::Id> {
        let screen = self.context.screen_rect();
        self.context.viewport(|viewport| {
            let mut best: Option<(egui::Rect, egui::Id)> = None;
            for (_, widgets) in viewport.prev_pass.widgets.layers() {
                for widget in widgets {
                    let rect = widget.interact_rect;
                    if !widget.enabled
                        || !widget.sense.is_focusable()
                        || !rect.is_positive()
                        || !screen.intersects(rect)
                        || surface(widget.sense, rect)
                        || rect.top() < top
                        || rect.top() >= bottom
                    {
                        continue;
                    }
                    let better = best.is_none_or(|(held, _)| {
                        rect.top() < held.top() - 8.0
                            || (rect.top() <= held.top() + 8.0 && rect.left() < held.left())
                    });
                    if better {
                        best = Some((rect, widget.id));
                    }
                }
            }
            best.map(|(_, id)| id)
        })
    }

    /// **The control a pad step in `direction` goes to** from `from`, among
    /// the last pass's controls that take the focus, are enabled, are on
    /// screen and are not surfaces ([`is_pointer_surface`]). **A step keeps
    /// to its row**, or to its column going up or down: the nearest control
    /// that shares it wins, however far along. With none on it, the one whose
    /// gap along the step plus three times its drift across it is least.
    /// `None` when nothing lies that way.
    ///
    /// **A list scrolled past its fold** (the controller's traps): from a
    /// control in a scroll area, a step that finds nothing that way in the
    /// area's view goes to the area's next control that way the area has
    /// clipped away, which [`follow_focus`] then scrolls into view; only
    /// from the area's last control does the step leave the area. An area
    /// whose controls do not follow the focus keeps the old way, so the
    /// focus never rests where it cannot be shown.
    fn pad_target(&self, from: egui::Id, direction: egui::Vec2) -> Option<egui::Id> {
        let start = self.last_place(from)?;
        let here = start.interact_rect;
        // **A window or a question up holds the pad** ([`hold_pad`]): its
        // own controls are the only stops, and a step from outside them
        // goes to its first.
        let hold = self.held();
        if let Some(hold) = &hold
            && !self.in_hold(hold, from)
        {
            return self.first_held(hold);
        }
        let best = self.visible_target(from, here, direction, hold.as_ref());
        let views = self.views();
        let followers = self.followers();
        // The areas that show `from`: a control not yet shown (a page's
        // start under the fold) steps the old way.
        let shown = start.interact_rect;
        let mut around: Vec<&View> = views
            .iter()
            .filter(|v| {
                v.layer == start.layer_id
                    && shown.is_positive()
                    && shown.width().min(shown.height()) >= THINNEST_STOP
                    && v.shows(shown)
            })
            .collect();
        around.sort_by(|a, b| a.rect.area().total_cmp(&b.rect.area()));
        for view in around {
            if best.is_some_and(|(_, layer, at)| layer == view.layer && view.shows(at)) {
                break;
            }
            let listens = followers
                .iter()
                .any(|(layer, at)| *layer == view.layer && view.shows(*at));
            if !listens {
                continue;
            }
            if let Some(next) = self.clipped_target(view, from, here, direction, hold.as_ref()) {
                return Some(next);
            }
        }
        best.map(|(id, _, _)| id)
    }

    /// [`Self::pad_target`]'s choice among the controls on screen, with
    /// its layer and the part of it shown.
    fn visible_target(
        &self,
        from: egui::Id,
        here: egui::Rect,
        direction: egui::Vec2,
        hold: Option<&PadHold>,
    ) -> Option<(egui::Id, egui::LayerId, egui::Rect)> {
        let screen = self.context.screen_rect();
        self.context.viewport(|viewport| {
            let mut best: Option<((bool, f32), egui::Id, egui::LayerId, egui::Rect)> = None;
            for (layer, widgets) in viewport.prev_pass.widgets.layers() {
                for widget in widgets {
                    let rect = widget.interact_rect;
                    if widget.id == from
                        || layer.order == egui::Order::Tooltip
                        || !widget.enabled
                        || !widget.sense.is_focusable()
                        || !rect.is_positive()
                        || !screen.intersects(rect)
                        || surface(widget.sense, rect)
                        || hold.is_some_and(|h| !h.holds(*layer, widget.id))
                    {
                        continue;
                    }
                    let Some(score) = step_score(here, rect, direction) else {
                        continue;
                    };
                    let key = (u8::from(score.0), score.1);
                    if best.is_none_or(|(least, ..)| key < (u8::from(least.0), least.1)) {
                        best = Some((score, widget.id, *layer, rect));
                    }
                }
            }
            best.map(|(_, id, layer, rect)| (id, layer, rect))
        })
    }

    /// **The next control a scroll area has clipped away** in `direction`
    /// from `here`: among the area's controls that take the focus, are
    /// enabled and are not surfaces, those its clip hides wholly on the
    /// step's side, the nearest by [`step_score`] of its whole place.
    fn clipped_target(
        &self,
        view: &View,
        from: egui::Id,
        here: egui::Rect,
        direction: egui::Vec2,
        hold: Option<&PadHold>,
    ) -> Option<egui::Id> {
        self.context.viewport(|viewport| {
            let widgets = viewport
                .prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| **layer == view.layer)
                .flat_map(|(_, widgets)| widgets.iter());
            let mut best: Option<((bool, f32), egui::Id)> = None;
            for widget in widgets {
                if widget.id == from
                    || !widget.enabled
                    || !widget.sense.is_focusable()
                    || surface(widget.sense, widget.rect)
                    || view.hides(widget.rect, widget.interact_rect) != Some(direction)
                    || hold.is_some_and(|h| !h.holds(view.layer, widget.id))
                {
                    continue;
                }
                let Some(score) = step_score(here, widget.rect, direction) else {
                    continue;
                };
                let key = (u8::from(score.0), score.1);
                if best.is_none_or(|(least, _)| key < (u8::from(least.0), least.1)) {
                    best = Some((score, widget.id));
                }
            }
            best.map(|(_, id)| id)
        })
    }

    /// **The scroll areas of the last pass that have something to scroll**:
    /// each lays a surface that drags without clicking over its view while
    /// its content is larger than the view (egui's `ScrollArea`).
    ///
    /// **A slider's rail is no view** (the desktop Controls page): egui
    /// senses it as it senses that surface, a drag and no click, but a view
    /// holds the content it scrolls and a rail holds no other control. Taken
    /// for a view, the rail at a page's fold "hid" the rows under it, and the
    /// step's request to bring one into view waited for an answer from inside
    /// the rail, where nothing follows the focus.
    fn views(&self) -> Vec<View> {
        self.context.viewport(|viewport| {
            let widgets: Vec<(egui::LayerId, &egui::WidgetRect)> = viewport
                .prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order != egui::Order::Tooltip)
                .flat_map(|(layer, widgets)| widgets.iter().map(move |w| (*layer, w)))
                .collect();
            widgets
                .iter()
                .filter(|(_, w)| {
                    w.enabled
                        && w.sense.senses_drag()
                        && !w.sense.senses_click()
                        && w.interact_rect.is_positive()
                })
                .filter(|(layer, w)| {
                    widgets.iter().any(|(other_layer, other)| {
                        other_layer == layer
                            && other.id != w.id
                            && w.interact_rect.contains(other.rect.center())
                    })
                })
                .map(|(layer, w)| View {
                    id: w.id,
                    layer: *layer,
                    rect: w.interact_rect,
                })
                .collect()
        })
    }

    /// Where the controls that follow the focus ([`follow_focus`]) stood
    /// in the last pass, by layer.
    fn followers(&self) -> Vec<(egui::LayerId, egui::Rect)> {
        let pass = self.context.cumulative_pass_nr();
        self.context
            .data(|d| {
                d.get_temp::<(u64, Vec<(egui::LayerId, egui::Rect)>)>(egui::Id::new(PAD_FOLLOWERS))
            })
            .filter(|(drawn, _)| drawn + 1 >= pass)
            .map(|(_, at)| at)
            .unwrap_or_default()
    }

    /// **The scroll that follows the pad's focus** (the controller's traps):
    /// egui scrolls a list only for a focus it moved itself (a Tab), and the
    /// pad moves it between passes, so the step asks [`follow_focus`] to
    /// bring `next` into view. And a step out of a scroll area brings back
    /// into view the control A last pressed in it, so a list walked to its
    /// end on the way to the commit under it shows the pick again.
    ///
    /// **One control ahead**: egui lays a scroll area out before it applies
    /// the pass's scroll, so a scroll shows two passes after it is asked
    /// for. The step brings into view with `next` the control the same
    /// step would reach from it in the same area, and the list stands
    /// ready when the pad gets there.
    fn follow_pad(&self, from: egui::Id, next: egui::Id, direction: egui::Vec2) {
        let views = self.views();
        let (Some(was), Some(now)) = (self.last_place(from), self.last_place(next)) else {
            return;
        };
        let ahead = innermost(&views, &now).and_then(|view| {
            let here = if now.interact_rect.is_positive() {
                now.interact_rect
            } else {
                now.rect
            };
            let hold = self.held();
            self.visible_target(next, here, direction, hold.as_ref())
                .filter(|(_, layer, at)| *layer == view.layer && view.shows(*at))
                .map(|(id, ..)| id)
                .or_else(|| self.clipped_target(view, next, here, direction, hold.as_ref()))
                .and_then(|id| self.last_place(id))
                .map(|after| now.rect.union(after.rect))
        });
        let mut brings = vec![bring(&views, &now, ahead)];
        let pick = self
            .context
            .data(|d| d.get_temp::<(egui::Id, View)>(egui::Id::new(PAD_PICK)));
        if let Some((pick, view)) = pick
            && view.holds(&was)
            && !view.holds(&now)
            && let Some(picked) = self.last_place(pick)
            && view.holds(&picked)
        {
            brings.push(bring(&views, &picked, None));
        }
        let pass = self.context.cumulative_pass_nr();
        let brings: Vec<Bring> = brings
            .into_iter()
            .flatten()
            .map(|b| Bring { pass, ..b })
            .collect();
        self.context.data_mut(|d| {
            if brings.is_empty() {
                d.remove::<Vec<Bring>>(egui::Id::new(PAD_BRING));
            } else {
                d.insert_temp(egui::Id::new(PAD_BRING), brings);
            }
        });
    }

    /// **Where the last pass drew `id`**. Between passes egui's
    /// `read_response` answers from the pass before that one (it swaps its
    /// two tables at a pass's end and clears one only as the next begins),
    /// which a list that scrolled between them has moved.
    fn last_place(&self, id: egui::Id) -> Option<egui::WidgetRect> {
        self.context
            .viewport(|viewport| viewport.prev_pass.widgets.get(id).copied())
    }

    /// What the last pass held the pad to ([`hold_pad`]), if anything.
    fn held(&self) -> Option<PadHold> {
        let pass = self.context.cumulative_pass_nr();
        self.context
            .data(|d| d.get_temp::<(u64, PadHold)>(egui::Id::new(PAD_HOLD)))
            .filter(|(drawn, _)| drawn + 1 >= pass)
            .map(|(_, hold)| hold)
    }

    /// Whether `id` is one of the stops `hold` keeps the pad to.
    fn in_hold(&self, hold: &PadHold, id: egui::Id) -> bool {
        self.context.viewport(|viewport| {
            viewport.prev_pass.widgets.layers().any(|(layer, widgets)| {
                widgets.iter().any(|w| w.id == id && hold.holds(*layer, id))
            })
        })
    }

    /// The top-most, then left-most, stop of `hold`.
    fn first_held(&self, hold: &PadHold) -> Option<egui::Id> {
        let screen = self.context.screen_rect();
        self.context.viewport(|viewport| {
            let mut best: Option<(egui::Rect, egui::Id)> = None;
            for (layer, widgets) in viewport.prev_pass.widgets.layers() {
                for widget in widgets {
                    let rect = widget.interact_rect;
                    if !hold.holds(*layer, widget.id)
                        || !widget.enabled
                        || !widget.sense.is_focusable()
                        || !rect.is_positive()
                        || !screen.intersects(rect)
                        || surface(widget.sense, rect)
                    {
                        continue;
                    }
                    let better = best.is_none_or(|(held, _)| {
                        rect.top() < held.top() - 8.0
                            || (rect.top() <= held.top() + 8.0 && rect.left() < held.left())
                    });
                    if better {
                        best = Some((rect, widget.id));
                    }
                }
            }
            best.map(|(_, id)| id)
        })
    }

    /// **The screen's panels** as the last pass declared them ([`pad_panel`]),
    /// in the order declared.
    fn panels(&self) -> Vec<PadPanel> {
        let pass = self.context.cumulative_pass_nr();
        self.context
            .data(|d| d.get_temp::<(u64, Vec<PadPanel>)>(egui::Id::new(PAD_PANELS)))
            .filter(|(drawn, _)| drawn + 1 >= pass)
            .map(|(_, panels)| panels)
            .unwrap_or_default()
    }

    /// **The control the ring last stood on in each panel**, by the panel's
    /// id: kept from screen to screen, so a screen opened again comes back
    /// to its rows.
    fn panel_memory(&self) -> Vec<(egui::Id, egui::Id)> {
        self.context
            .data(|d| d.get_temp::<Vec<(egui::Id, egui::Id)>>(egui::Id::new(PAD_PANEL_MEMORY)))
            .unwrap_or_default()
    }

    /// After each pass: the panel the focus rests in remembers it, however
    /// it came there (the pad, the keyboard, a click).
    fn note_panel_focus(&self) {
        let Some(focused) = self.context.memory(egui::Memory::focused) else {
            return;
        };
        let panels = self.panels();
        if panels.is_empty() {
            return;
        }
        let Some(widget) = self.last_place(focused) else {
            return;
        };
        let views = self.views();
        let Some(panel) = panels.iter().find(|p| p.holds(&widget, &views)) else {
            return;
        };
        let mut memory = self.panel_memory();
        match memory.iter_mut().find(|(id, _)| *id == panel.id) {
            Some(kept) if kept.1 == focused => return,
            Some(kept) => kept.1 = focused,
            None => memory.push((panel.id, focused)),
        }
        self.context
            .data_mut(|d| d.insert_temp(egui::Id::new(PAD_PANEL_MEMORY), memory));
    }

    /// **The jump to the next panel** (`forward`) or the one before, round
    /// from the last to the first: to the control the ring last stood on in
    /// it, brought into view, or else the control the screen named for it,
    /// or else its top-most, then left-most, stop on screen. A panel with no
    /// stop is passed over. From a control in no panel, the first panel (or
    /// the last, going back). **A window or a question up holds the pad**
    /// ([`hold_pad`]): the jump does nothing behind it. A screen that
    /// declares no panels takes no jump.
    fn jump_panel(&self, forward: bool) {
        let Some((_, next)) = self.jump_target(forward) else {
            return;
        };
        self.context.memory_mut(|m| m.request_focus(next));
        let pass = self.context.cumulative_pass_nr();
        let views = self.views();
        let brings: Vec<Bring> = self
            .last_place(next)
            .and_then(|widget| bring(&views, &widget, None))
            .map(|b| Bring { pass, ..b })
            .into_iter()
            .collect();
        self.context.data_mut(|d| {
            if brings.is_empty() {
                d.remove::<Vec<Bring>>(egui::Id::new(PAD_BRING));
            } else {
                d.insert_temp(egui::Id::new(PAD_BRING), brings);
            }
        });
    }

    /// **Where LT and RT would take the ring** (the button pictures, ADR
    /// 0303), `[LT, RT]`: the place of each one's panel that its stop stands
    /// in, on screen, as [`Self::jump_panel`] would choose them now. `None`
    /// where it would not move.
    #[must_use]
    pub fn panel_jumps(&self) -> [Option<egui::Rect>; 2] {
        let views = self.views();
        let screen = self.context.screen_rect();
        [false, true].map(|forward| {
            let (panel, stop) = self.jump_target(forward)?;
            let widget = self.last_place(stop);
            let part = panel
                .parts
                .iter()
                .find(|(layer, rect)| {
                    widget.as_ref().is_some_and(|w| {
                        PadPanel {
                            id: panel.id,
                            parts: vec![(*layer, *rect)],
                            start: None,
                            enters: false,
                        }
                        .holds(w, &views)
                    })
                })
                .or_else(|| panel.parts.first())?;
            let rect = part.1.intersect(screen);
            rect.is_positive().then_some(rect)
        })
    }

    /// The panel and the stop [`Self::jump_panel`] goes to, back or on.
    fn jump_target(&self, forward: bool) -> Option<(PadPanel, egui::Id)> {
        if self.held().is_some() {
            return None;
        }
        let panels = self.panels();
        if panels.is_empty() {
            return None;
        }
        let views = self.views();
        let memory = self.panel_memory();
        let remembered =
            |panel: egui::Id| memory.iter().find(|(id, _)| *id == panel).map(|(_, c)| *c);
        let here = self.context.memory(egui::Memory::focused).and_then(|id| {
            self.last_place(id)
                .and_then(|w| panels.iter().position(|p| p.holds(&w, &views)))
                .or_else(|| panels.iter().position(|p| remembered(p.id) == Some(id)))
        });
        let count = panels.len();
        for k in 1..=count {
            let at = match here {
                Some(h) if forward => (h + k) % count,
                Some(h) => (h + count - k) % count,
                None if forward => k - 1,
                None => count - k,
            };
            if here == Some(at) {
                break;
            }
            let panel = &panels[at];
            let Some(next) = self.panel_stop(panel, remembered(panel.id), &views) else {
                continue;
            };
            return Some((panel.clone(), next));
        }
        None
    }

    /// **A step into a panel that names its entry** ([`pad_panel_entered_at`]):
    /// a step from `from`, standing in another of the screen's panels, to
    /// `next` in such a panel goes to the panel's start instead, where the
    /// start is a stop shown on screen that no layer covers and no window
    /// holds the pad away from. `None` otherwise: the step keeps its stop. A
    /// step from a control in no panel, or within the panel, is not one.
    fn panel_entry(&self, from: egui::Id, next: egui::Id) -> Option<egui::Id> {
        let panels = self.panels();
        if !panels.iter().any(|p| p.enters) {
            return None;
        }
        let views = self.views();
        let (was, now) = (self.last_place(from)?, self.last_place(next)?);
        // The step's own stop shown, not a row a list's clip hides (whose
        // whole place may lie over the panel under the list).
        let shown = now.interact_rect;
        if !shown.is_positive() || shown.width().min(shown.height()) < THINNEST_STOP {
            return None;
        }
        let into = panels.iter().find(|p| p.enters && p.holds(&now, &views))?;
        let start = into.start.filter(|start| *start != next)?;
        if into.holds(&was, &views)
            || !panels.iter().any(|p| p.holds(&was, &views))
            || panels
                .iter()
                .any(|p| p.id != into.id && p.holds(&now, &views))
        {
            return None;
        }
        let widget = self.last_place(start)?;
        let rect = widget.interact_rect;
        let stop = widget.enabled
            && widget.sense.is_focusable()
            && rect.is_positive()
            && rect.width().min(rect.height()) >= THINNEST_STOP
            && self.context.screen_rect().intersects(rect)
            && into.holds(&widget, &views)
            && self
                .held()
                .is_none_or(|hold| hold.holds(widget.layer_id, start));
        (stop && !self.covered(&widget)).then_some(start)
    }

    /// [`Self::jump_panel`]'s stop in `panel`: `remembered`, or the start
    /// the screen named, where each is still a stop of the panel (shown, or
    /// hidden by a scroll area's clip, which then brings it into view); else
    /// the panel's top-most, then left-most, stop shown whole enough to
    /// stand on. Never a control another layer covers.
    fn panel_stop(
        &self,
        panel: &PadPanel,
        remembered: Option<egui::Id>,
        views: &[View],
    ) -> Option<egui::Id> {
        let screen = self.context.screen_rect();
        let stop = |widget: &egui::WidgetRect| {
            widget.layer_id.order != egui::Order::Tooltip
                && widget.enabled
                && widget.sense.is_focusable()
                && !surface(widget.sense, widget.rect)
                && panel.holds(widget, views)
        };
        let shown = |widget: &egui::WidgetRect| {
            let rect = widget.interact_rect;
            rect.is_positive()
                && rect.width().min(rect.height()) >= THINNEST_STOP
                && screen.intersects(rect)
                && !self.covered(widget)
        };
        let scrolled = |widget: &egui::WidgetRect| {
            views.iter().any(|v| {
                v.layer == widget.layer_id && v.hides(widget.rect, widget.interact_rect).is_some()
            })
        };
        for id in remembered.into_iter().chain(panel.start) {
            if let Some(widget) = self.last_place(id)
                && stop(&widget)
                && (shown(&widget) || scrolled(&widget))
            {
                return Some(id);
            }
        }
        // Out of the viewport's lock first: `covered` reads the memory.
        let widgets: Vec<egui::WidgetRect> = self.context.viewport(|viewport| {
            viewport
                .prev_pass
                .widgets
                .layers()
                .flat_map(|(_, widgets)| widgets.iter().copied())
                .collect()
        });
        let mut best: Option<(egui::Rect, egui::Id)> = None;
        for widget in &widgets {
            if !stop(widget) || !shown(widget) {
                continue;
            }
            let rect = widget.interact_rect;
            let better = best.is_none_or(|(held, _)| {
                rect.top() < held.top() - 8.0
                    || (rect.top() <= held.top() + 8.0 && rect.left() < held.left())
            });
            if better {
                best = Some((rect, widget.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Whether another layer lies over `widget`'s middle: a window, a
    /// popup, an area drawn above it (tooltips aside).
    fn covered(&self, widget: &egui::WidgetRect) -> bool {
        self.context
            .layer_id_at(widget.interact_rect.center())
            .is_some_and(|top| {
                top != widget.layer_id
                    && top.order != egui::Order::Tooltip
                    && top.order >= widget.layer_id.order
            })
    }

    /// **The ringed value `id` belongs to** ([`pad_value`]), by its `−`'s
    /// id: `id` is its `−` or `+`, or the stop that explains why one is
    /// greyed (`explain_on_focus`).
    fn value_of(&self, id: egui::Id) -> Option<egui::Id> {
        self.ringed(id).map(|(minus, _)| minus)
    }

    /// The `−` and `+` of the ringed value `id` belongs to ([`Self::value_of`]);
    /// one stop for both on a slider's value ([`pad_slider`]).
    fn ringed(&self, id: egui::Id) -> Option<(egui::Id, egui::Id)> {
        let pass = self.context.cumulative_pass_nr();
        let (drawn, pairs) = self
            .context
            .data(|d| d.get_temp::<(u64, Vec<(egui::Id, egui::Id)>)>(egui::Id::new(PAD_VALUES)))?;
        if drawn + 1 < pass {
            return None;
        }
        pairs.into_iter().find(|(minus, plus)| {
            [
                *minus,
                *plus,
                minus.with("explained"),
                plus.with("explained"),
            ]
            .contains(&id)
        })
    }

    /// **Whether the focus rests on a ringed value's `−` or `+`**
    /// ([`pad_value`]): A held there repeats as a held direction does. Not on
    /// a slider's value ([`pad_slider`]), where A opens its keys as on any
    /// field.
    #[must_use]
    pub fn focus_on_value(&self) -> bool {
        self.context
            .memory(egui::Memory::focused)
            .and_then(|id| self.ringed(id))
            .is_some_and(|(minus, plus)| minus != plus)
    }

    /// **Whether a window or a question holds the pad** ([`hold_pad`]) as
    /// the last pass drew it: a screen's own buttons do nothing behind it.
    #[must_use]
    pub fn pad_held(&self) -> bool {
        self.held().is_some()
    }

    /// Whether input has arrived since the last run, which is one of the
    /// two reasons to run the toolkit again; the other is its own request.
    #[must_use]
    pub fn has_input(&self) -> bool {
        !self.events.is_empty() || !self.dropped_files.is_empty()
    }

    /// The scale a frame of this height lays out at: one point per pixel
    /// at 720 lines and below, and the height's ratio to 720 above it, so
    /// the same screen fills the same share of a 1440p frame.
    #[must_use]
    pub fn pixels_per_point(height: u32) -> f32 {
        (height as f32 / 720.0).max(1.0)
    }

    /// Lay out against another reference height: the token sheet's 1080
    /// lines, so its pixel values are points and a 720p frame is the
    /// sheet's `0.667`, below one.
    pub fn set_reference_height(&mut self, height: f32) {
        self.reference_height = height;
    }

    /// Feed a window event to the toolkit. Returns whether the toolkit
    /// wants the pointer, which is when a caller should not also read the
    /// event as game input.
    pub fn window_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::DroppedFile(path) => {
                self.dropped_files.push(egui::DroppedFile {
                    path: Some(path.clone()),
                    ..Default::default()
                });
                true
            }
            WindowEvent::CursorMoved { position, .. } => {
                let pos = egui::pos2(
                    position.x as f32 / self.pixels_per_point,
                    position.y as f32 / self.pixels_per_point,
                );
                self.pointer = Some(pos);
                self.events.push(egui::Event::PointerMoved(pos));
                true
            }
            // **A finger** (touch-0): the pointer's events, while the host
            // takes touch. Off, as before, nothing: Windows also hands a
            // touch screen's finger over as the mouse.
            WindowEvent::Touch(finger) => {
                if !self.touch {
                    return false;
                }
                let pos = egui::pos2(
                    finger.location.x as f32 / self.pixels_per_point,
                    finger.location.y as f32 / self.pixels_per_point,
                );
                let events = touch::pointer_events(&mut self.finger, finger, pos, self.modifiers);
                if let Some(egui::Event::PointerMoved(_)) = events.first() {
                    self.pointer = Some(pos);
                } else if matches!(events.last(), Some(egui::Event::PointerGone)) {
                    self.pointer = None;
                }
                self.events.extend(events);
                true
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.set_display_density(*scale_factor);
                false
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                self.events.push(egui::Event::PointerGone);
                false
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let Some(pos) = self.pointer else {
                    return false;
                };
                let button = match button {
                    MouseButton::Left => egui::PointerButton::Primary,
                    MouseButton::Right => egui::PointerButton::Secondary,
                    MouseButton::Middle => egui::PointerButton::Middle,
                    MouseButton::Back => egui::PointerButton::Extra1,
                    MouseButton::Forward => egui::PointerButton::Extra2,
                    MouseButton::Other(_) => return false,
                };
                self.events.push(egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: *state == ElementState::Pressed,
                    modifiers: self.modifiers,
                });
                true
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (unit, delta) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (egui::MouseWheelUnit::Line, egui::vec2(*x, *y))
                    }
                    MouseScrollDelta::PixelDelta(position) => (
                        egui::MouseWheelUnit::Point,
                        egui::vec2(
                            position.x as f32 / self.pixels_per_point,
                            position.y as f32 / self.pixels_per_point,
                        ),
                    ),
                };
                self.events.push(egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers: self.modifiers,
                });
                true
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.modifiers = egui::Modifiers {
                    alt: state.alt_key(),
                    ctrl: state.control_key(),
                    shift: state.shift_key(),
                    mac_cmd: false,
                    command: state.control_key(),
                };
                false
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let Some(key) = key_of(&event.logical_key) {
                    self.push_window_key(key, pressed, event.repeat);
                }
                // **The clipboard** (`clipboard`; the owner, checklist 17:
                // "Pasting into the field doesn't work"): a field takes a
                // paste and gives a copy as the toolkit's events, and the
                // system's clipboard is the host's to read and write. Only
                // while a field has the focus, so no other key reads it.
                if pressed && self.text_field.is_some() {
                    match clipboard_key(&event.logical_key, self.modifiers) {
                        Some(ClipboardKey::Paste) => {
                            if let Some(text) = crate::clipboard::text() {
                                self.events.push(egui::Event::Paste(text));
                            }
                        }
                        Some(ClipboardKey::Copy) => self.events.push(egui::Event::Copy),
                        Some(ClipboardKey::Cut) => self.events.push(egui::Event::Cut),
                        None => {}
                    }
                }
                // A key pressed with Ctrl is a command, not typing: Windows
                // hands Ctrl+V's "v" over as text as well, which a paste
                // left at the field's end. AltGr arrives as Ctrl and Alt
                // together and types.
                let typing = !self.modifiers.ctrl || self.modifiers.alt;
                if pressed
                    && typing
                    && let Some(text) = &event.text
                    && text.chars().all(|c| !c.is_control())
                {
                    self.events.push(egui::Event::Text(text.to_string()));
                }
                false
            }
            _ => false,
        }
    }

    /// Run the toolkit over a screen at this frame size, apply its texture
    /// changes, and tessellate what it drew.
    pub fn run(
        &mut self,
        size: (u32, u32),
        screen: impl FnMut(&egui::Context),
    ) -> (UiPaint, UiRun) {
        self.pixels_per_point = if let Some(frame) = self.fit {
            touch::fit_scale(size, frame, self.density)
        } else if self.reference_height == 720.0 {
            Self::pixels_per_point(size.1)
        } else {
            size.1 as f32 / self.reference_height
        };
        // A page asks this to pick its touch layout (`touch::kit::fitted`).
        let fitted = self.fit.is_some();
        self.context
            .data_mut(|d| d.insert_temp(egui::Id::new(touch::kit::FITTED), fitted));
        let mut events = std::mem::take(&mut self.events);
        // A tap whose press and release came in one batch: the release
        // and what follows wait one run, so the press is seen first.
        let held = if self.touch {
            touch::held_from(&events).map(|at| events.split_off(at))
        } else {
            None
        };
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(
                    size.0 as f32 / self.pixels_per_point,
                    size.1 as f32 / self.pixels_per_point,
                ),
            )),
            time: Some(self.started.elapsed().as_secs_f64()),
            modifiers: self.modifiers,
            events,
            dropped_files: std::mem::take(&mut self.dropped_files),
            ..egui::RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(self.pixels_per_point);
        }
        let look = std::mem::take(&mut self.pad_look);
        self.context
            .data_mut(|data| data.insert_temp(egui::Id::new(PAD_LOOK), look));
        let running = Instant::now();
        let output = self.context.run(input, screen);
        self.note_panel_focus();
        // A value's step is the pass's that followed it, and no other's.
        self.context
            .data_mut(|d| d.remove::<(egui::Id, i8)>(egui::Id::new(PAD_VALUE_STEP)));
        let run_seconds = running.elapsed().as_secs_f64();
        if let Some(mut held) = held {
            held.append(&mut self.events);
            self.events = held;
        }
        // A pad step that came to rest on a surface goes on the same way.
        if let Some((key, left)) = self.pad_step.take() {
            let resting = self
                .context
                .memory(egui::Memory::focused)
                .and_then(|id| self.context.read_response(id));
            if left > 0 && resting.is_some_and(|r| is_pointer_surface(&r)) {
                self.push_key(key);
                self.pad_step = Some((key, left - 1));
            }
        }
        self.text_field = output.platform_output.ime.map(|ime| ime.rect);
        // Only the built-in credit can leave the application. Ignore other URLs.
        if !cfg!(test) && output.platform_output.commands.iter().any(|command|
            matches!(command, egui::OutputCommand::OpenUrl(url) if url.url == mercs_shell::about::WEBSITE)
        ) {
            open_credits_site();
        }
        // What a field copied or cut, onto the system's clipboard.
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command
                && !text.is_empty()
            {
                crate::clipboard::set_text(text);
            }
        }

        for (id, delta) in &output.textures_delta.set {
            self.apply_texture(*id, delta);
        }
        let tessellating = Instant::now();
        let primitives = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let tessellate_seconds = tessellating.elapsed().as_secs_f64();
        let mut report = UiRun {
            run_seconds,
            tessellate_seconds,
            ..UiRun::default()
        };
        for primitive in &primitives {
            if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
                report.meshes += 1;
                report.triangles += mesh.indices.len() / 3;
            }
        }
        report.repaint_now = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        let paint = UiPaint {
            primitives: Rc::new(primitives),
            textures: self.textures.clone(),
            pixels_per_point: output.pixels_per_point,
            size,
        };
        for id in &output.textures_delta.free {
            self.textures.remove(id);
        }
        (paint, report)
    }

    /// A whole image, or a patch of one already held, as the toolkit's
    /// premultiplied colour, into this host's texture table.
    fn apply_texture(&mut self, id: egui::TextureId, delta: &egui::epaint::ImageDelta) {
        let egui::epaint::ImageData::Color(image) = &delta.image;
        let texels: Vec<[u8; 4]> = image.pixels.iter().map(|c| c.to_array()).collect();
        let (width, height) = (image.size[0] as u32, image.size[1] as u32);
        match delta.pos {
            None => {
                self.textures.insert(
                    id,
                    Rc::new(MeshTexture {
                        width,
                        height,
                        texels,
                    }),
                );
            }
            Some([x, y]) => {
                let Some(existing) = self.textures.get_mut(&id) else {
                    return;
                };
                Rc::make_mut(existing).write(x as u32, y as u32, width, height, &texels);
            }
        }
    }
}

impl Default for UiHost {
    fn default() -> Self {
        Self::new()
    }
}

impl UiPaint {
    /// Preserve the previous layer and replay only the area changed by meshes
    /// or texture uploads. Every intersecting primitive is replayed in order,
    /// including unchanged translucent panels above and below the changed one.
    /// A different layout topology or frame size takes the full paint path.
    /// `previous` must describe the pixels currently held in `target`.
    pub fn paint_changed(&self, previous: Option<&Self>, target: &mut Framebuffer) -> bool {
        let Some(previous) = previous.filter(|p| {
            p.size == self.size
                && p.pixels_per_point == self.pixels_per_point
                && p.primitives.len() == self.primitives.len()
        }) else {
            target.clear_transparent();
            self.paint(target);
            return true;
        };
        let mut dirty = egui::Rect::NOTHING;
        for (old, new) in previous.primitives.iter().zip(self.primitives.iter()) {
            let (egui::epaint::Primitive::Mesh(a), egui::epaint::Primitive::Mesh(b)) =
                (&old.primitive, &new.primitive)
            else {
                target.clear_transparent();
                self.paint(target);
                return true;
            };
            let texture_unchanged = match (
                previous.textures.get(&a.texture_id),
                self.textures.get(&b.texture_id),
            ) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if old.clip_rect == new.clip_rect && a == b && texture_unchanged {
                continue;
            }
            for (primitive, mesh) in [(old, a), (new, b)] {
                let bounds = egui::Rect::from_points(
                    &mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(),
                );
                dirty = dirty.union(bounds.intersect(primitive.clip_rect));
            }
        }
        if !dirty.is_positive() {
            return false;
        }
        // Include fractional edge coverage and clip to the actual framebuffer.
        let scale = self.pixels_per_point;
        let left = ((dirty.min.x * scale).floor() as i32 - 1).clamp(0, target.width as i32);
        let top = ((dirty.min.y * scale).floor() as i32 - 1).clamp(0, target.height as i32);
        let right = ((dirty.max.x * scale).ceil() as i32 + 1).clamp(left, target.width as i32);
        let bottom = ((dirty.max.y * scale).ceil() as i32 + 1).clamp(top, target.height as i32);
        if left == right || top == bottom {
            return false;
        }
        for row in target
            .colour
            .chunks_exact_mut(target.width as usize)
            .take(bottom as usize)
            .skip(top as usize)
        {
            row[left as usize..right as usize].fill([0; 4]);
        }
        self.paint_region(
            target,
            Some(Rect::new(left, top, right - left, bottom - top)),
        );
        true
    }

    /// Draw the meshes into a layer, each clipped to its own rectangle,
    /// through [`mesh2d::draw_triangles`]. The layer is in pixels; the
    /// meshes are in points and scale up here.
    pub fn paint(&self, target: &mut Framebuffer) -> MeshStats {
        self.paint_region(target, None)
    }

    fn paint_region(&self, target: &mut Framebuffer, region: Option<Rect>) -> MeshStats {
        let scale = self.pixels_per_point;
        let mut stats = MeshStats::default();
        let mut vertices = Vec::new();
        // A studio's lane (`STUDIO_LANE`): what was drawn before its mark
        // goes round it (its underlay holds that part), the mark is not drawn.
        let lane = self.lane();
        for (index, primitive) in self.primitives.iter().enumerate() {
            let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            let clip = Self::clip_pixels(primitive.clip_rect, scale);
            let clips = match lane {
                Some((mark, _)) if index == mark => continue,
                Some((mark, hole)) if index < mark => around(clip, hole),
                _ => [Some(clip), None, None, None],
            };
            vertices.clear();
            for clip in clips.into_iter().flatten() {
                let mut clip = clip;
                if let Some(region) = region {
                    let left = clip.x.max(region.x);
                    let top = clip.y.max(region.y);
                    let right = (clip.x + clip.width).min(region.x + region.width);
                    let bottom = (clip.y + clip.height).min(region.y + region.height);
                    if left >= right || top >= bottom {
                        continue;
                    }
                    clip = Rect::new(left, top, right - left, bottom - top);
                }
                if vertices.is_empty() {
                    vertices.extend(mesh.vertices.iter().map(|v| MeshVertex {
                        x: v.pos.x * scale,
                        y: v.pos.y * scale,
                        u: v.uv.x,
                        v: v.uv.y,
                        colour: v.color.to_array(),
                    }));
                }
                let texture = self.textures.get(&mesh.texture_id).map(Rc::as_ref);
                let drawn = mesh2d::draw_triangles(target, clip, texture, &vertices, &mesh.indices);
                stats.triangles += drawn.triangles;
                stats.tested += drawn.tested;
                stats.written += drawn.written;
            }
        }
        stats
    }

    /// A primitive's clip rectangle in the layer's pixels.
    fn clip_pixels(clip: egui::Rect, scale: f32) -> Rect {
        Rect::new(
            (clip.min.x * scale).floor() as i32,
            (clip.min.y * scale).floor() as i32,
            ((clip.max.x - clip.min.x) * scale).ceil() as i32,
            ((clip.max.y - clip.min.y) * scale).ceil() as i32,
        )
    }

    /// **The preview studio's lane** ([`mark_studio_lane`]): its mark's
    /// index among the primitives and its rectangle in the layer's pixels,
    /// the mark's corners rounded, inside its clip and the layer; `None`
    /// where no page marked one, or where it falls outside the layer.
    fn lane(&self) -> Option<(usize, Rect)> {
        let scale = self.pixels_per_point;
        self.primitives
            .iter()
            .enumerate()
            .find_map(|(index, primitive)| {
                let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
                    return None;
                };
                if mesh.texture_id != STUDIO_LANE || mesh.vertices.is_empty() {
                    return None;
                }
                let bounds = egui::Rect::from_points(
                    &mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(),
                );
                let clip = Self::clip_pixels(primitive.clip_rect, scale);
                let left = ((bounds.min.x * scale).round() as i32).max(clip.x).max(0);
                let top = ((bounds.min.y * scale).round() as i32).max(clip.y).max(0);
                let right = ((bounds.max.x * scale).round() as i32)
                    .min(clip.x + clip.width)
                    .min(self.size.0 as i32);
                let bottom = ((bounds.max.y * scale).round() as i32)
                    .min(clip.y + clip.height)
                    .min(self.size.1 as i32);
                (right > left && bottom > top)
                    .then(|| (index, Rect::new(left, top, right - left, bottom - top)))
            })
    }

    /// **How many lanes the pages marked** ([`mark_studio_lane`]): the
    /// studio draws one Mech, in the first; a page with two previews would
    /// want a second studio. For the pages' tests.
    #[cfg(test)]
    #[must_use]
    pub fn studio_marks(&self) -> usize {
        self.primitives
            .iter()
            .filter(|p| {
                matches!(&p.primitive, egui::epaint::Primitive::Mesh(mesh)
                    if mesh.texture_id == STUDIO_LANE && !mesh.vertices.is_empty())
            })
            .count()
    }

    /// **The preview studio's lane in the layer's pixels**, `[x, y, width,
    /// height]`, where a page marked one: where the device draws the Mech,
    /// and the size of [`Self::paint_underlay`]'s picture.
    #[must_use]
    pub fn studio_lane(&self) -> Option<[u32; 4]> {
        self.lane()
            .map(|(_, r)| [r.x as u32, r.y as u32, r.width as u32, r.height as u32])
    }

    /// **What the toolkit drew under the studio's lane**, before its mark,
    /// painted into `underlay` at the lane's size (made again at another),
    /// premultiplied as the layer is: for the device to lay under the Mech,
    /// as those shapes lay under the toolkit's picture of it. Answers
    /// whether `underlay` changed; with no lane, nothing is painted. Like
    /// [`Self::paint_changed`], `previous` must be the paint `underlay`
    /// was last painted from, and nothing is painted where no shape under
    /// the lane changed.
    pub fn paint_underlay(&self, previous: Option<&Self>, underlay: &mut Framebuffer) -> bool {
        let Some((mark, lane)) = self.lane() else {
            return false;
        };
        let size = (lane.width as u32, lane.height as u32);
        let scale = self.pixels_per_point;
        let resized = (underlay.width, underlay.height) != size;
        let unchanged = !resized
            && previous.is_some_and(|p| {
                p.size == self.size
                    && p.pixels_per_point == self.pixels_per_point
                    && p.primitives.len() == self.primitives.len()
                    && p.lane() == Some((mark, lane))
                    && (0..mark).all(|i| !Self::changed_in(p, self, i, lane))
            });
        if unchanged {
            return false;
        }
        if resized {
            *underlay = Framebuffer::new(size.0, size.1);
        }
        underlay.clear_transparent();
        let mut vertices = Vec::new();
        for primitive in self.primitives.iter().take(mark) {
            let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            let clip = Self::clip_pixels(primitive.clip_rect, scale);
            let left = clip.x.max(lane.x);
            let top = clip.y.max(lane.y);
            let right = (clip.x + clip.width).min(lane.x + lane.width);
            let bottom = (clip.y + clip.height).min(lane.y + lane.height);
            if left >= right || top >= bottom {
                continue;
            }
            let clip = Rect::new(left - lane.x, top - lane.y, right - left, bottom - top);
            vertices.clear();
            vertices.extend(mesh.vertices.iter().map(|v| MeshVertex {
                x: v.pos.x * scale - lane.x as f32,
                y: v.pos.y * scale - lane.y as f32,
                u: v.uv.x,
                v: v.uv.y,
                colour: v.color.to_array(),
            }));
            let texture = self.textures.get(&mesh.texture_id).map(Rc::as_ref);
            mesh2d::draw_triangles(underlay, clip, texture, &vertices, &mesh.indices);
        }
        true
    }

    /// Whether primitive `i` differs between `old` and `new` where it
    /// reaches into `lane` (pixels).
    fn changed_in(old: &Self, new: &Self, i: usize, lane: Rect) -> bool {
        let (a, b) = (&old.primitives[i], &new.primitives[i]);
        let (egui::epaint::Primitive::Mesh(ma), egui::epaint::Primitive::Mesh(mb)) =
            (&a.primitive, &b.primitive)
        else {
            return true;
        };
        let texture_unchanged = match (
            old.textures.get(&ma.texture_id),
            new.textures.get(&mb.texture_id),
        ) {
            (Some(x), Some(y)) => Rc::ptr_eq(x, y),
            (None, None) => true,
            _ => false,
        };
        if a.clip_rect == b.clip_rect && ma == mb && texture_unchanged {
            return false;
        }
        let scale = new.pixels_per_point;
        let lane = egui::Rect::from_min_size(
            egui::pos2(lane.x as f32 / scale, lane.y as f32 / scale),
            egui::vec2(lane.width as f32 / scale, lane.height as f32 / scale),
        );
        [(a, ma), (b, mb)].iter().any(|(primitive, mesh)| {
            let bounds =
                egui::Rect::from_points(&mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>());
            // A pixel's fringe either side: the rasteriser's coverage.
            bounds
                .expand(2.0 / scale)
                .intersect(primitive.clip_rect)
                .intersects(lane)
        })
    }

    /// Triangles across every mesh.
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.primitives
            .iter()
            .filter_map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(mesh) => Some(mesh.indices.len() / 3),
                egui::epaint::Primitive::Callback(_) => None,
            })
            .sum()
    }
}

/// The three faces, embedded under their licences beside them in `fonts/`
/// ([ADR 0021](../../../docs/decisions/0021-the-shell-ui-system.md)): the
/// toolkit's bundled fonts are off, and these are every family a screen
/// names. Weights are families of their own, since the toolkit picks a
/// face by family and not by weight.
fn font_definitions() -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    let mut fonts = egui::FontDefinitions::empty();
    let faces: [(&str, &[u8]); 6] = [
        (
            "condensed-600",
            include_bytes!("../fonts/BarlowCondensed-SemiBold.ttf"),
        ),
        (
            "condensed-700",
            include_bytes!("../fonts/BarlowCondensed-Bold.ttf"),
        ),
        ("body-400", include_bytes!("../fonts/Barlow-Regular.ttf")),
        ("body-500", include_bytes!("../fonts/Barlow-Medium.ttf")),
        (
            "mono-400",
            include_bytes!("../fonts/IBMPlexMono-Regular.ttf"),
        ),
        (
            "mono-500",
            include_bytes!("../fonts/IBMPlexMono-Medium.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.to_owned()]);
    }
    fonts
        .families
        .insert(FontFamily::Proportional, vec!["body-400".to_owned()]);
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["mono-400".to_owned()]);
    fonts
}

/// The family for a row of the sheet's type ramp.
#[must_use]
pub fn font_id(style: &mercs_shell::theme::TypeStyle) -> egui::FontId {
    use mercs_shell::theme::Face;
    let family = match (style.face, style.weight) {
        (Face::Condensed, w) if w >= 700 => "condensed-700",
        (Face::Condensed, _) => "condensed-600",
        (Face::Body, w) if w >= 500 => "body-500",
        (Face::Body, _) => "body-400",
        (Face::Mono, w) if w >= 500 => "mono-500",
        (Face::Mono, _) => "mono-400",
    };
    egui::FontId::new(style.size, egui::FontFamily::Name(family.into()))
}

/// The token sheet as the toolkit's look: the fonts, the glass, the amber
/// selection, square corners, and the ramp's body and button rows as the
/// standard text styles. Nothing is left at the toolkit's default.
const PAD_LOOK: &str = "pad-look";

/// **The right stick in the shell** (ADR 0034): its travel since the last
/// run, right and up positive, in stick-seconds. A screen's preview turns by
/// the left and right of it and its reading pane scrolls by the up and down
/// ([`pad_scroll`]); focus, which the D-pad and left stick move, reaches
/// neither.
#[must_use]
pub fn pad_look(context: &egui::Context) -> egui::Vec2 {
    context
        .data(|data| data.get_temp(egui::Id::new(PAD_LOOK)))
        .unwrap_or_default()
}

/// **A surface for the pointer alone**: it takes clicks and drags but is no
/// stop for the focus. The toolkit's own senses are all focusable, so a
/// fixed region's background or a preview the mouse turns was a stop the
/// ring drew around and A did nothing on; the pad reaches each of those by
/// its own path (the right stick, a section list) instead.
pub const POINTER_ONLY: egui::Sense = egui::Sense::CLICK.union(egui::Sense::DRAG);

/// **A pad step never rests on a surface.** egui makes its own scroll areas
/// focusable: the drag-to-scroll area (`Sense::drag`) and the scroll bar
/// (`Sense::click_and_drag`, two points wide at rest). Neither draws as a
/// control, so a step that lands on one looks like the focus vanished. On
/// the briefing it was worse: LAUNCH could be reached only by a step
/// right from STAND DOWN, and that step landed on the orders' scroll bar
/// (the owner, 2026-09-25: "the player can't reach the deploy button").
/// The pad reaches the reading panes by the right stick instead
/// ([`pad_scroll`]), as it does every surface [`POINTER_ONLY`] marks.
///
/// A surface is anything that drags without clicking, or is thinner than
/// [`THINNEST_STOP`] across.
#[must_use]
pub fn is_pointer_surface(response: &egui::Response) -> bool {
    surface(response.sense, response.rect)
}

fn surface(sense: egui::Sense, rect: egui::Rect) -> bool {
    let drag_only = sense.senses_drag() && !sense.senses_click();
    drag_only || rect.width().min(rect.height()) < THINNEST_STOP
}

/// How far `to` lies from `from` for a pad step in `direction`, one of the
/// four unit steps: whether it is off the step's row (`false` sorts first,
/// so a control on the row wins), then the gap between their edges along the
/// step plus three times the gap between them across it. `None` when `to`
/// is not that way at all, its centre not past `from`'s.
fn step_score(from: egui::Rect, to: egui::Rect, direction: egui::Vec2) -> Option<(bool, f32)> {
    if (to.center() - from.center()).dot(direction) <= 1.0 {
        return None;
    }
    let gap = |a: egui::Rangef, b: egui::Rangef| (b.min - a.max).max(a.min - b.max).max(0.0);
    let (along, across) = if direction.x == 0.0 {
        (
            gap(from.y_range(), to.y_range()),
            gap(from.x_range(), to.x_range()),
        )
    } else {
        (
            gap(from.x_range(), to.x_range()),
            gap(from.y_range(), to.y_range()),
        )
    };
    Some((across > 0.0, along + 3.0 * across))
}

/// Thinner than any control this shell draws, in points: the scroll bar is
/// two, the smallest checkbox is eighteen.
const THINNEST_STOP: f32 = 8.0;
/// How many surfaces one pad step may pass over before it rests anyway.
const SURFACE_SKIPS: u8 = 4;

/// A preview's turn, in radians, for a stick held fully over for a second.
pub const PAD_TURN_PER_SECOND: f32 = 2.5;
/// A reading pane's scroll, in points, for the same.
const PAD_SCROLL_PER_SECOND: f32 = 900.0;

/// Scroll the pane this is called inside by the right stick's up and down:
/// up shows what is above.
pub fn pad_scroll(ui: &egui::Ui) {
    let travel = pad_look(ui.ctx()).y;
    if travel != 0.0 {
        ui.scroll_with_delta_animation(
            egui::vec2(0.0, travel * PAD_SCROLL_PER_SECOND),
            egui::style::ScrollAnimation::none(),
        );
    }
}

/// **What a hover would say, said to the focus** (ADR 0034): a stop over
/// `response`'s rect that the pad's focus lands on, and while it is there,
/// `text` as the tooltip a pointer would have raised. For a greyed control,
/// which the toolkit keeps out of the focus, and a readout that is no control
/// at all. The mouse's own hover is left as it was.
pub fn explain_on_focus(ui: &mut egui::Ui, response: &egui::Response, text: &str) {
    let stop = follow_focus(ui.interact(
        response.rect,
        response.id.with("explained"),
        egui::Sense::focusable_noninteractive(),
    ));
    if stop.has_focus() {
        stop.show_tooltip_text(text);
    }
}

/// Whether a truncated label cut its text: laid out whole, it is wider than
/// the label was given.
#[must_use]
pub fn was_cut(ui: &egui::Ui, response: &egui::Response, text: &str, font: egui::FontId) -> bool {
    let width = ui.fonts(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    });
    width > response.rect.width() + 0.5
}

/// **A control scrolled into view as it takes the focus**, so a pad moving
/// down a list follows the focus past the fold: the toolkit moves the focus
/// to a row its scroll area has clipped away, and scrolls only for a pointer.
/// The row asks its own scroll area, the only one that will listen.
///
/// **And for the pad** (the controller's traps), whose step moves the focus
/// between passes, where egui sees no gain: the step leaves a request
/// ([`UiHost::follow_pad`]) that the control answers here when it is the
/// one asked for, or that another control following the focus in the same
/// scroll area answers for it, at the place the asked one now stands (a
/// button that does not call this is scrolled to all the same).
pub fn follow_focus(response: egui::Response) -> egui::Response {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    follow_pad_focus(response)
}

/// **[`follow_focus`]'s half for the pad alone**: the control counts as one
/// that follows the focus in its scroll area, so a pad's step goes on past
/// the area's fold, and it answers the step's request to bring a control
/// into view. A focus the keyboard's Tab or a click gives it scrolls
/// nothing, as the toolkit leaves it (the desktop Controls page, whose
/// keyboard and pointer stay as they were).
pub fn follow_pad_focus(response: egui::Response) -> egui::Response {
    note_follower(&response);
    answer_bring(&response);
    response
}

/// What the pad's step asked to be brought into view ([`follow_focus`]).
const PAD_BRING: &str = "pad-bring";
/// Where this pass's controls that follow the focus stand.
const PAD_FOLLOWERS: &str = "pad-followers";
/// The control the pad's A last pressed in a scroll area, and the area.
const PAD_PICK: &str = "pad-pick";
/// Within this of a scroll area's view a control's clip is the area's: egui
/// clips a scrolled axis three points outside the view.
const CLIP_SLACK: f32 = 4.0;

/// **A scroll area's view** as the last pass left it: the surface egui
/// lays over it, which drags without clicking.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    id: egui::Id,
    layer: egui::LayerId,
    rect: egui::Rect,
}

impl View {
    /// Whether the area shows `at`'s middle.
    fn shows(&self, at: egui::Rect) -> bool {
        self.rect.expand(CLIP_SLACK).contains(at.center())
    }

    /// **Which side of the view the area's clip hides a control on**
    /// (`rect` whole, `interact` what the clip left of it): a control
    /// clipped away at one of the view's edges, all but a sliver thinner
    /// than any stop (egui clips three points outside the view, so the row
    /// after the fold shows two or three), and across from it within the
    /// view. `None` for one that shows, or that another clip hid.
    fn hides(&self, rect: egui::Rect, interact: egui::Rect) -> Option<egui::Vec2> {
        let sliver =
            !interact.is_positive() || interact.width().min(interact.height()) < THINNEST_STOP;
        if !sliver || rect.width().min(rect.height()) < THINNEST_STOP {
            return None;
        }
        let (view, near) = (self.rect, |a: f32, b: f32| (a - b).abs() <= CLIP_SLACK);
        let along_x = rect.max.x > view.min.x && rect.min.x < view.max.x;
        let along_y = rect.max.y > view.min.y && rect.min.y < view.max.y;
        if along_x && near(interact.max.y, view.max.y) && rect.min.y >= view.max.y - CLIP_SLACK {
            Some(egui::Vec2::DOWN)
        } else if along_x
            && near(interact.min.y, view.min.y)
            && rect.max.y <= view.min.y + CLIP_SLACK
        {
            Some(egui::Vec2::UP)
        } else if along_y
            && near(interact.max.x, view.max.x)
            && rect.min.x >= view.max.x - CLIP_SLACK
        {
            Some(egui::Vec2::RIGHT)
        } else if along_y
            && near(interact.min.x, view.min.x)
            && rect.max.x <= view.min.x + CLIP_SLACK
        {
            Some(egui::Vec2::LEFT)
        } else {
            None
        }
    }

    /// Whether `widget` stands in the area: shown in its view, or hidden
    /// by its clip.
    fn holds(&self, widget: &egui::WidgetRect) -> bool {
        widget.layer_id == self.layer
            && (self.hides(widget.rect, widget.interact_rect).is_some()
                || (widget.interact_rect.is_positive() && self.shows(widget.interact_rect)))
    }
}

/// The smallest of `views` that holds `widget`.
fn innermost<'a>(views: &'a [View], widget: &egui::WidgetRect) -> Option<&'a View> {
    views
        .iter()
        .filter(|v| v.holds(widget))
        .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
}

/// **A control the pad asked to be brought into view**: its place and
/// layer as the last pass drew it, the view of its scroll area and the
/// views inside that one, and the pass that asked.
#[derive(Clone, Debug)]
struct Bring {
    id: egui::Id,
    rect: egui::Rect,
    /// What to bring into view, in the last pass's places: the control, or
    /// it and the one a step on from it.
    ahead: egui::Rect,
    layer: egui::LayerId,
    view: Option<egui::Rect>,
    inner: Vec<(egui::Id, egui::Rect)>,
    pass: u64,
}

/// The request to bring `response` into view, with `ahead` (its place
/// joined to the next stop's) when given; `None` when it shows whole and
/// stands in no scroll area.
fn bring(views: &[View], widget: &egui::WidgetRect, ahead: Option<egui::Rect>) -> Option<Bring> {
    let (rect, shown) = (widget.rect, widget.interact_rect);
    let whole = shown.is_positive()
        && shown.top() <= rect.top() + 0.5
        && shown.bottom() >= rect.bottom() - 0.5
        && shown.left() <= rect.left() + 0.5
        && shown.right() >= rect.right() - 0.5;
    let view = innermost(views, widget).copied();
    if whole && view.is_none() {
        return None;
    }
    let inner = view.map_or_else(Vec::new, |view| {
        views
            .iter()
            .filter(|v| {
                v.layer == view.layer && v.rect != view.rect && view.rect.contains_rect(v.rect)
            })
            .map(|v| (v.id, v.rect))
            .collect()
    });
    Some(Bring {
        id: widget.id,
        rect,
        ahead: ahead.unwrap_or(rect),
        layer: widget.layer_id,
        view: view.map(|v| v.rect),
        inner,
        pass: 0,
    })
}

/// Notes where a control that follows the focus stands this pass.
fn note_follower(response: &egui::Response) {
    if !response.interact_rect.is_positive() {
        return;
    }
    let pass = response.ctx.cumulative_pass_nr();
    response.ctx.data_mut(|d| {
        let followers = d.get_temp_mut_or_default::<(u64, Vec<(egui::LayerId, egui::Rect)>)>(
            egui::Id::new(PAD_FOLLOWERS),
        );
        if followers.0 != pass {
            *followers = (pass, Vec::new());
        }
        followers
            .1
            .push((response.layer_id, response.interact_rect));
    });
}

/// **Answers the pad's requests to bring a control into view** that
/// `response` can: its own, or, standing shown in the asked control's
/// scroll area (and in none inside it), the asked control's, at its last
/// place moved as far as `response` moved since the last pass.
/// At once, not eased: the pad's next step reads where the list stands.
fn answer_bring(response: &egui::Response) {
    let context = &response.ctx;
    let key = egui::Id::new(PAD_BRING);
    let Some(mut brings) = context.data(|d| d.get_temp::<Vec<Bring>>(key)) else {
        return;
    };
    let pass = context.cumulative_pass_nr();
    let before = brings.len();
    brings.retain(|asked| {
        if asked.pass + 2 < pass {
            return false;
        }
        let own = asked.id == response.id;
        let at = response.interact_rect;
        if !own {
            let Some(view) = asked.view else {
                return true;
            };
            if response.layer_id != asked.layer
                || !at.is_positive()
                || !view.expand(CLIP_SLACK).contains(at.center())
                || asked
                    .inner
                    .iter()
                    .any(|(id, inner)| *id != response.id && inner.contains(at.center()))
            {
                return true;
            }
        }
        let was = context
            .viewport(|v| v.prev_pass.widgets.get(response.id).map(|w| w.rect))
            .or(own.then_some(asked.rect));
        let Some(was) = was else {
            return true;
        };
        let mut stand_in = response.clone();
        stand_in.rect = asked.ahead.translate(response.rect.min - was.min);
        stand_in.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        false
    });
    if brings.len() != before {
        context.data_mut(|d| {
            if brings.is_empty() {
                d.remove::<Vec<Bring>>(key);
            } else {
                d.insert_temp(key, brings);
            }
        });
    }
}

/// The ringed values of the last pass ([`pad_value`]) and the step the pad
/// asked of one.
const PAD_VALUES: &str = "pad-values";
const PAD_VALUE_STEP: &str = "pad-value-step";
/// The slider's value the ring stood on at the last pass ([`pad_slider`]).
const PAD_SLIDER_RING: &str = "pad-slider-ring";
/// What the pad is held to ([`hold_pad`]).
const PAD_HOLD: &str = "pad-hold";

/// **What a window or a question up holds the pad to**: the controls of
/// one layer (an `egui::Window`'s), or the stops named.
#[derive(Debug, Clone, PartialEq)]
pub enum PadHold {
    Layer(egui::LayerId),
    Stops(Vec<egui::Id>),
}

impl PadHold {
    fn holds(&self, layer: egui::LayerId, id: egui::Id) -> bool {
        match self {
            Self::Layer(held) => *held == layer,
            Self::Stops(stops) => stops.contains(&id),
        }
    }
}

/// **Hold the pad to a window or a question** for this pass (the
/// controller's traps): while it is up its controls are the pad's only
/// stops, so a step never lands on a control it covers, and a step from
/// outside it goes to its first. The pointer and the keyboard are left as
/// they were.
pub fn hold_pad(context: &egui::Context, hold: PadHold) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| d.insert_temp(egui::Id::new(PAD_HOLD), (pass, hold)));
}

/// The screen's panels this pass ([`pad_panel`]), and the control the ring
/// last stood on in each ([`UiHost::jump_panel`]).
const PAD_PANELS: &str = "pad-panels";
const PAD_PANEL_MEMORY: &str = "pad-panel-memory";

/// **One of a screen's panels**: its places (a layer and a rect each; one
/// panel may stand in several areas), and the control the screen names as
/// its start, if any.
#[derive(Clone, Debug, PartialEq)]
struct PadPanel {
    id: egui::Id,
    parts: Vec<(egui::LayerId, egui::Rect)>,
    start: Option<egui::Id>,
    /// Whether a pad step into the panel from another panel lands on
    /// `start` ([`pad_panel_entered_at`]).
    enters: bool,
}

impl PadPanel {
    /// Whether `widget` stands in the panel: its middle (as shown, or
    /// whole where its clip hides it) in one of the panel's places on the
    /// same layer, or held by a scroll area whose view stands in one.
    fn holds(&self, widget: &egui::WidgetRect, views: &[View]) -> bool {
        let at = if widget.interact_rect.is_positive() {
            widget.interact_rect.center()
        } else {
            widget.rect.center()
        };
        self.parts.iter().any(|(layer, rect)| {
            *layer == widget.layer_id
                && (rect.contains(at)
                    || views.iter().any(|v| {
                        v.layer == *layer && rect.contains(v.rect.center()) && v.holds(widget)
                    }))
        })
    }
}

/// **Declare one of the screen's panels for this pass** (the controller's
/// panels with a memory): `rect`, on `ui`'s layer, is a region of the screen
/// (a scroll area's view, a group of controls) that the pad's LT and RT
/// jump to and from, each panel remembering the control the ring last stood
/// on in it. Panels are taken in the order declared; a second declaration
/// under the same `id` adds a place to the panel (one panel in two areas).
/// A screen that declares none takes no jump.
pub fn pad_panel(ui: &egui::Ui, id: impl std::hash::Hash, rect: egui::Rect) {
    note_panel(ui, egui::Id::new(id), rect, None, false);
}

/// [`pad_panel`], with the control a jump into the panel takes while the
/// ring has not yet stood in it (rather than its top-most stop).
pub fn pad_panel_from(ui: &egui::Ui, id: impl std::hash::Hash, rect: egui::Rect, start: egui::Id) {
    note_panel(ui, egui::Id::new(id), rect, Some(start), false);
}

/// [`pad_panel_from`], and **a pad step into the panel from another panel
/// lands on `start` too**, where it is a stop on screen, rather than on the
/// control nearest the step: the touch store's bar, whose commit stands at
/// the bar's far right, under no part of the list it serves, while BUY FIVE
/// stands under the list.
pub fn pad_panel_entered_at(
    ui: &egui::Ui,
    id: impl std::hash::Hash,
    rect: egui::Rect,
    start: egui::Id,
) {
    note_panel(ui, egui::Id::new(id), rect, Some(start), true);
}

fn note_panel(
    ui: &egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    start: Option<egui::Id>,
    enters: bool,
) {
    let context = ui.ctx();
    let layer = ui.layer_id();
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        let panels = d.get_temp_mut_or_default::<(u64, Vec<PadPanel>)>(egui::Id::new(PAD_PANELS));
        if panels.0 != pass {
            *panels = (pass, Vec::new());
        }
        match panels.1.iter_mut().find(|p| p.id == id) {
            Some(panel) => {
                panel.parts.push((layer, rect));
                if start.is_some() {
                    panel.start = start;
                }
                panel.enters |= enters;
            }
            None => panels.1.push(PadPanel {
                id,
                parts: vec![(layer, rect)],
                start,
                enters,
            }),
        }
    });
}

/// **A ringed value's `−` and `+`** (the controller's traps; the touch
/// lab's steppers' rule): while the pad's focus rests on either, its Left
/// and Right step the value rather than move on, and repeat while held, as
/// A held on either does. Each is still pressed by A, a click or Enter.
/// Registers the pair for this pass; answers the step the pad asked of it.
pub fn pad_value(context: &egui::Context, minus: egui::Id, plus: egui::Id) -> Option<i8> {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        let pairs = d
            .get_temp_mut_or_default::<(u64, Vec<(egui::Id, egui::Id)>)>(egui::Id::new(PAD_VALUES));
        if pairs.0 != pass {
            *pairs = (pass, Vec::new());
        }
        pairs.1.push((minus, plus));
        match d.get_temp::<(egui::Id, i8)>(egui::Id::new(PAD_VALUE_STEP)) {
            Some((id, by)) if id == minus => {
                d.remove::<(egui::Id, i8)>(egui::Id::new(PAD_VALUE_STEP));
                Some(by)
            }
            _ => None,
        }
    })
}

/// **A slider's value, a ringed value** ([`pad_value`]; the controller's
/// traps, on every slider): while the pad's focus rests on the slider's
/// value, its Left and Right step `value` by `step` within `range` rather
/// than move the value box's caret, and repeat while held; the ring stays,
/// and Up and Down walk on as before. Called after the slider is added, with
/// its response, which a step marks changed, so the page saves the step as
/// it saves a click; the value is drawn stepped from the next pass. A does
/// not repeat there: it opens the value's keys, as on any field. The
/// pointer, the keys and the slider's look are left as they were.
pub fn pad_slider<N: egui::emath::Numeric>(
    response: &mut egui::Response,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    step: f64,
) {
    let context = response.ctx.clone();
    // **The box shows the value's figure as the ring comes to it**: egui
    // drops the figure a value box keeps as a click or the keys' Tab gives
    // it the focus, not always as a pad's step does, so a value changed
    // while the ring was away (RESET TO DEFAULTS, a drag) could show the
    // figure it had when the ring left, and set it again as the focus left.
    let ring = egui::Id::new(PAD_SLIDER_RING);
    let focused = context.memory(egui::Memory::focused);
    let kept = context.data(|d| d.get_temp::<egui::Id>(ring));
    if response.has_focus() && kept != Some(response.id) {
        context.data_mut(|d| {
            d.remove::<String>(response.id);
            d.insert_temp(ring, response.id);
        });
        context.request_repaint();
    } else if kept.is_some() && kept != focused {
        context.data_mut(|d| d.remove::<egui::Id>(ring));
    }
    // One stop for both ways: the value box, whose id the slider's
    // response takes while the box has the focus.
    let Some(by) = pad_value(&context, response.id, response.id) else {
        return;
    };
    let (low, high) = ((*range.start()).to_f64(), (*range.end()).to_f64());
    let was = (*value).to_f64();
    let next = (was + f64::from(by) * step).clamp(low.min(high), high.max(low));
    if next != was {
        *value = N::from_f64(next);
        response.mark_changed();
    }
    // The figure the box keeps while it has the focus, which it would set
    // again as the focus leaves it.
    context.data_mut(|d| d.remove::<String>(response.id));
    context.request_repaint();
}

/// **A slider's step under the pad** where it declares none of its own
/// ([`pad_slider`]): a hundredth of its range.
#[must_use]
pub fn slider_step(range: &std::ops::RangeInclusive<f32>) -> f64 {
    (f64::from(*range.end()) - f64::from(*range.start())) / 100.0
}

/// **The focused control, ringed in amber**, for a player moving the focus
/// with a pad (ADR 0034). The shell's buttons name their own fill and stroke,
/// which the toolkit then keeps in every state, so a focused button looks
/// exactly like any other; this draws over everything instead, on the part
/// of the control its clip leaves showing.
pub fn draw_focus_ring(context: &egui::Context) {
    // The touch keyboard up covers the field it types in, and draws its
    // own ring on the pad's key.
    if crate::osk::is_open(context) {
        return;
    }
    let Some(response) = context
        .memory(|memory| memory.focused())
        .and_then(|id| context.read_response(id))
    else {
        return;
    };
    let rect = response.interact_rect;
    // A surface holds the focus only for the pass before a pad step
    // carries it on (`is_pointer_surface`); no ring for that one pass.
    if !rect.is_positive() || is_pointer_surface(&response) {
        return;
    }
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("focus-ring"),
    ));
    // An abutting row of the touch kit asks for the ring inside it.
    if touch::kit::wants_ring_inside(context, response.id) {
        touch::kit::ring(&painter, rect, touch::kit::Ring::Inside);
        return;
    }
    let amber = mercs_shell::theme::palette::AMBER_BRIGHT;
    painter.rect_stroke(
        rect.expand(2.0),
        0.0,
        egui::Stroke::new(2.0, egui::Color32::from_rgb(amber.r, amber.g, amber.b)),
        egui::StrokeKind::Outside,
    );
}

pub fn install_theme(context: &egui::Context) {
    use mercs_shell::theme::{controls, palette, type_ramp};
    let colour =
        |c: mercs_shell::theme::Colour| egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a);
    context.set_fonts(font_definitions());
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = colour(palette::PANEL_GLASS);
    visuals.window_fill = colour(palette::PANEL_GLASS);
    visuals.extreme_bg_color = colour(palette::FIELD_BLACK);
    visuals.faint_bg_color = colour(palette::ROW);
    visuals.override_text_color = Some(colour(palette::TEXT));
    visuals.hyperlink_color = colour(palette::AMBER_BRIGHT);
    visuals.selection.bg_fill = colour(palette::AMBER);
    visuals.selection.stroke = egui::Stroke::new(1.0, colour(palette::ON_AMBER));
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    let stroke = |c: mercs_shell::theme::Colour| egui::Stroke::new(1.0, colour(c));
    let glass = |alpha: u8, border: mercs_shell::theme::Colour| egui::style::WidgetVisuals {
        bg_fill: colour(mercs_shell::theme::Colour::white(alpha)),
        weak_bg_fill: colour(mercs_shell::theme::Colour::white(alpha)),
        bg_stroke: stroke(border),
        corner_radius: egui::CornerRadius::ZERO,
        fg_stroke: stroke(palette::TEXT),
        expansion: 0.0,
    };
    visuals.widgets.noninteractive = egui::style::WidgetVisuals {
        bg_fill: egui::Color32::TRANSPARENT,
        weak_bg_fill: egui::Color32::TRANSPARENT,
        bg_stroke: stroke(palette::STROKE_GLASS),
        corner_radius: egui::CornerRadius::ZERO,
        fg_stroke: stroke(palette::TEXT),
        expansion: 0.0,
    };
    visuals.widgets.inactive = glass(controls::GLASS_FILL, palette::STROKE_CONTROL);
    visuals.widgets.hovered = glass(controls::GLASS_FILL_HOVER, palette::STROKE_HOVER);
    visuals.widgets.active = glass(controls::GLASS_FILL_PRESSED, palette::STROKE_HOVER);
    visuals.widgets.open = glass(controls::GLASS_FILL_HOVER, palette::STROKE_HOVER);
    context.set_visuals(visuals);
    context.style_mut(|style| {
        style.text_styles = [
            (egui::TextStyle::Heading, font_id(&type_ramp::PANEL_TITLE)),
            (egui::TextStyle::Body, font_id(&type_ramp::BODY)),
            (egui::TextStyle::Monospace, font_id(&type_ramp::DATA)),
            (egui::TextStyle::Button, font_id(&type_ramp::BUTTON_SMALL)),
            (egui::TextStyle::Small, font_id(&type_ramp::FOOTNOTE)),
        ]
        .into();
        style.spacing.button_padding = egui::vec2(16.0, 8.0);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.interact_size.y = mercs_shell::theme::frame::MIN_HIT;
        style.animation_time = 0.0;
    });
}

/// The keys the toolkit's own controls answer to. Letters and digits reach
/// it as text; the rest of the keyboard is the game's.
/// A key that reaches the clipboard from a text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClipboardKey {
    Paste,
    Copy,
    Cut,
}

/// **The clipboard's keys**: Ctrl+V, Ctrl+C and Ctrl+X by the letter the
/// layout gives, and Windows' older Shift+Insert to paste (Shift+Delete is
/// left to the field, which deletes with it as well).
fn clipboard_key(key: &WinitKey, modifiers: egui::Modifiers) -> Option<ClipboardKey> {
    if modifiers.alt {
        return None;
    }
    match key {
        WinitKey::Character(text) if modifiers.ctrl && !modifiers.shift => {
            match text.to_ascii_lowercase().as_str() {
                "v" => Some(ClipboardKey::Paste),
                "c" => Some(ClipboardKey::Copy),
                "x" => Some(ClipboardKey::Cut),
                _ => None,
            }
        }
        WinitKey::Named(NamedKey::Insert) if modifiers.shift && !modifiers.ctrl => {
            Some(ClipboardKey::Paste)
        }
        _ => None,
    }
}

fn key_of(key: &WinitKey) -> Option<egui::Key> {
    Some(match key {
        WinitKey::Named(named) => match named {
            NamedKey::Escape => egui::Key::Escape,
            NamedKey::Enter => egui::Key::Enter,
            NamedKey::Tab => egui::Key::Tab,
            NamedKey::Backspace => egui::Key::Backspace,
            NamedKey::Delete => egui::Key::Delete,
            NamedKey::Space => egui::Key::Space,
            NamedKey::ArrowUp => egui::Key::ArrowUp,
            NamedKey::ArrowDown => egui::Key::ArrowDown,
            NamedKey::ArrowLeft => egui::Key::ArrowLeft,
            NamedKey::ArrowRight => egui::Key::ArrowRight,
            NamedKey::Home => egui::Key::Home,
            NamedKey::End => egui::Key::End,
            NamedKey::PageUp => egui::Key::PageUp,
            NamedKey::PageDown => egui::Key::PageDown,
            _ => return None,
        },
        WinitKey::Character(text) => match control_key(text) {
            Some(key) => key,
            None => egui::Key::from_name(&text.to_uppercase())?,
        },
        _ => return None,
    })
}

fn is_arrow(key: egui::Key) -> bool {
    matches!(
        key,
        egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight
    )
}

/// **A key Android names by its character** (the android lane,
/// 2026-11-27): winit's Android backend takes the logical key from the
/// device's key character map first, so Tab arrives as `Character("\t")`,
/// Enter as `"\n"`, Space as `" "`, Backspace as `"\u{8}"`, where the
/// desktop backends send `Named(Tab)`, `Named(Enter)` and so on. Without
/// this the title could take no focus and press no button from a keyboard
/// on the phone. No desktop backend sends these characters as a key's
/// logical value, so the desktop is unchanged.
fn control_key(text: &str) -> Option<egui::Key> {
    Some(match text {
        "\t" => egui::Key::Tab,
        "\n" | "\r" => egui::Key::Enter,
        " " => egui::Key::Space,
        "\u{8}" => egui::Key::Backspace,
        "\u{7f}" => egui::Key::Delete,
        "\u{1b}" => egui::Key::Escape,
        _ => return None,
    })
}

/// What the spike screen keeps between frames.
#[derive(Debug, Clone)]
pub struct SpikeState {
    pub slider: f32,
    pub clicks: u32,
    pub selected: Option<usize>,
    /// The last frame's costs, shown on the screen so a flight can read
    /// them off the window.
    pub last_run: UiRun,
    pub last_paint_seconds: f64,
    pub last_paint: MeshStats,
    /// Laying the painted layer over the last frame, in seconds: the
    /// steady cost, paid every frame whether or not the screen repainted.
    pub last_composite_seconds: f64,
    /// Repaints so far, against frames shown.
    pub repaints: u64,
    pub frames: u64,
}

impl Default for SpikeState {
    fn default() -> Self {
        Self {
            slider: 0.35,
            clicks: 0,
            selected: None,
            last_run: UiRun::default(),
            last_paint_seconds: 0.0,
            last_paint: MeshStats::default(),
            last_composite_seconds: 0.0,
            repaints: 0,
            frames: 0,
        }
    }
}

/// Milestone 0's test screen: a paragraph, a scrolling list of a hundred
/// rows, a slider, a button, and the instrument's own readout. Not a screen
/// of the game; the thing the spike measures.
pub fn spike(context: &egui::Context, state: &mut SpikeState) {
    // No fade-in and no hover animation: the instrument shows the settled
    // screen on its second pass, headless included, and a repaint is a
    // change rather than an animation frame.
    context.style_mut(|style| style.animation_time = 0.0);
    let screen = context.screen_rect();
    egui::Window::new("Shell spike")
        .default_pos(screen.center() - egui::vec2(260.0, 240.0))
        .default_size(egui::vec2(520.0, 480.0))
        .resizable(true)
        .show(context, |ui| {
            ui.heading("Milestone 0: the toolkit through the seam");
            ui.label(
                "This screen is tessellated by the toolkit and rasterised on the CPU into the \
                 overlay layer the HUD draws into, so both devices composite it once a frame. \
                 It is painted only when it changes, and laid over every frame after that. \
                 The readout below is what a repaint and the steady frame cost on this \
                 machine; the plan's threshold is a millisecond over the HUD's own cost at \
                 1440p. Press the grave key to hide it again.",
            );
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Slider");
                ui.add(egui::Slider::new(&mut state.slider, 0.0..=1.0).text("share"));
            });
            ui.horizontal(|ui| {
                if ui.button("Press").clicked() {
                    state.clicks += 1;
                }
                ui.label(format!("pressed {} times", state.clicks));
            });
            ui.separator();
            ui.label("A hundred rows:");
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for row in 0..100 {
                        let selected = state.selected == Some(row);
                        let label = format!(
                            "Row {row:>3}   chassis {:<10} tonnage {:>3}t",
                            ["timbrwlf", "atlas", "commando", "crab", "sentinel"][row % 5],
                            25 + (row * 5) % 80
                        );
                        if ui.selectable_label(selected, label).clicked() {
                            state.selected = Some(row);
                        }
                    }
                });
            ui.separator();
            let run = state.last_run;
            ui.monospace(format!(
                "repaint: run {:.2} ms, tessellate {:.2} ms, paint {:.2} ms",
                run.run_seconds * 1e3,
                run.tessellate_seconds * 1e3,
                state.last_paint_seconds * 1e3
            ));
            ui.monospace(format!(
                "every frame: composite {:.2} ms; {} repaints in {} frames",
                state.last_composite_seconds * 1e3,
                state.repaints,
                state.frames
            ));
            ui.monospace(format!(
                "{} meshes, {} triangles, {} fragments tested, {} written",
                run.meshes, run.triangles, state.last_paint.tested, state.last_paint.written
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every face draws the archive's punctuation** (item 18): the
    /// campaign's prose is Windows-1252, whose apostrophes, quotation
    /// marks, dashes and ellipsis are characters above ASCII, and each of
    /// the six embedded faces has a glyph of its own for every one, so no
    /// screen needs a fallback and none shows a blank or a box.
    #[test]
    fn every_face_draws_windows_1252_punctuation_and_accents() {
        let mut host = UiHost::new();
        let mut missing = Vec::new();
        host.run((1280, 720), |context| {
            for face in [
                "condensed-600",
                "condensed-700",
                "body-400",
                "body-500",
                "mono-400",
                "mono-500",
            ] {
                let font = egui::FontId::new(16.0, egui::FontFamily::Name(face.into()));
                // The marks the archive uses, the rest of the code page's
                // punctuation, and accented letters of Latin-1.
                for c in "‘’“”–—…•€™‹›«»¿¡éèêëáàâäíïóôöúùûüñçÉÜÑß".chars()
                {
                    if !context.fonts(|fonts| fonts.has_glyph(&font, c)) {
                        missing.push((face, c));
                    }
                }
            }
        });
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }

    /// **Android's Tab and Enter, named by their characters, are the
    /// toolkit's Tab and Enter**, as the desktop's named keys are; a letter
    /// stays a letter.
    #[test]
    fn android_control_characters_are_keys() {
        let character = |text: &str| WinitKey::Character(text.into());
        assert_eq!(key_of(&character("\t")), Some(egui::Key::Tab));
        assert_eq!(key_of(&character("\n")), Some(egui::Key::Enter));
        assert_eq!(key_of(&character(" ")), Some(egui::Key::Space));
        assert_eq!(key_of(&character("\u{8}")), Some(egui::Key::Backspace));
        assert_eq!(key_of(&character("\u{1b}")), Some(egui::Key::Escape));
        assert_eq!(
            key_of(&WinitKey::Named(NamedKey::Tab)),
            Some(egui::Key::Tab)
        );
        assert_eq!(key_of(&character("q")), Some(egui::Key::Q));
    }

    /// **A first arrow focuses the first control**, as a pad's first step
    /// does, and the next arrow moves down the column as egui's arrows do.
    #[test]
    fn a_first_arrow_focuses_the_column() {
        let mut host = UiHost::new();
        let draw = |host: &mut UiHost| {
            let mut ids = [egui::Id::NULL; 3];
            host.run((1920, 1080), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    ids[0] = ui.button("MERCENARY COMMANDER").id;
                    ids[1] = ui.button("MERCENARY").id;
                    ids[2] = ui.button("INSTANT ACTION").id;
                });
            });
            ids
        };
        let focused = |host: &UiHost| host.context.memory(egui::Memory::focused);
        let ids = draw(&mut host);
        assert_eq!(focused(&host), None);
        let press = |host: &mut UiHost, key: egui::Key| {
            host.push_window_key(key, true, false);
            host.push_window_key(key, false, false);
            draw(host);
            focused(host)
        };
        assert_eq!(press(&mut host, egui::Key::ArrowDown), Some(ids[0]));
        assert_eq!(press(&mut host, egui::Key::ArrowDown), Some(ids[1]));
    }

    /// **Right from STAND DOWN is LAUNCH, with the video's buttons up and
    /// across**, the briefing as it stands in flight: egui's own arrows went
    /// to PAUSE, and nothing led on to LAUNCH. And down from the video's
    /// buttons reaches the bar, and a column still walks down.
    #[test]
    fn a_pad_step_keeps_to_its_row() {
        use crate::pad_bindings::MenuNav;
        let mut host = UiHost::new();
        let draw = |host: &mut UiHost| {
            let mut ids = [egui::Id::NULL; 5];
            host.run((1920, 1080), |context| {
                egui::TopBottomPanel::bottom("bar").show(context, |ui| {
                    ui.horizontal(|ui| {
                        ids[0] = ui.button("STAND DOWN").id;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ids[1] = ui.button("LAUNCH").id;
                        });
                    });
                });
                egui::CentralPanel::default().show(context, |ui| {
                    ui.add_space(400.0);
                    ui.horizontal(|ui| {
                        ui.add_space(880.0);
                        ids[2] = ui.button("PAUSE").id;
                        ids[3] = ui.button("REPLAY").id;
                        ids[4] = ui.button("SKIP VIDEO").id;
                    });
                });
            });
            ids
        };
        let ids = draw(&mut host);
        let focused = |host: &UiHost| host.context.memory(egui::Memory::focused);
        let walk = |host: &mut UiHost, from: egui::Id, step: MenuNav| {
            host.context.memory_mut(|m| m.request_focus(from));
            draw(host);
            host.push_pad_step(step);
            draw(host);
            focused(host)
        };
        let [stand_down, launch, pause, replay, skip] = ids;
        assert_eq!(walk(&mut host, stand_down, MenuNav::Right), Some(launch));
        assert_eq!(walk(&mut host, launch, MenuNav::Left), Some(stand_down));
        assert_eq!(walk(&mut host, pause, MenuNav::Right), Some(replay));
        assert_eq!(walk(&mut host, skip, MenuNav::Down), Some(launch));
        assert_eq!(walk(&mut host, stand_down, MenuNav::Up), Some(pause));
        assert_eq!(
            walk(&mut host, launch, MenuNav::Right),
            Some(launch),
            "nothing further right: the focus stays"
        );
    }

    /// **A pad step carries past egui's scroll surfaces**, the briefing's
    /// shape: STAND DOWN at the bottom left, the orders in a scroll area
    /// above it, LAUNCH at the bottom right. One step right from STAND
    /// DOWN is LAUNCH; it used to rest on the orders' scroll bar, which
    /// draws as nothing.
    #[test]
    fn a_pad_step_carries_past_a_scroll_surface() {
        use crate::pad_bindings::MenuNav;
        let mut host = UiHost::new();
        let draw = |host: &mut UiHost| {
            let mut ids = (egui::Id::NULL, egui::Id::NULL, None);
            host.run((1280, 720), |context| {
                egui::TopBottomPanel::bottom("bar").show(context, |ui| {
                    ui.horizontal(|ui| {
                        ids.0 = ui.button("STAND DOWN").id;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ids.1 = ui.button("LAUNCH").id;
                        });
                    });
                });
                egui::CentralPanel::default().show(context, |ui| {
                    ui.columns(2, |columns| {
                        egui::ScrollArea::vertical().show(&mut columns[0], |ui| {
                            for line in 0..200 {
                                ui.label(format!("orders line {line}"));
                            }
                        });
                    });
                });
                ids.2 = context.memory(egui::Memory::focused);
            });
            ids
        };
        let (stand_down, launch, _) = draw(&mut host);
        host.context.memory_mut(|m| m.request_focus(stand_down));
        draw(&mut host);
        host.push_pad_step(MenuNav::Right);
        // What each pass saw while it laid out, which is the focus the pass
        // before it left: the step, the surface for one pass, then LAUNCH.
        let mut resting = vec![];
        for _ in 0..6 {
            let (_, _, focused) = draw(&mut host);
            resting.push(focused);
        }
        assert_ne!(stand_down, launch);
        assert_eq!(
            resting[2],
            Some(launch),
            "LAUNCH within two passes: {resting:?}"
        );
        assert!(
            resting[2..].iter().all(|id| *id == Some(launch)),
            "and it stays there: {resting:?}"
        );
    }

    /// A list of `rows` buttons in a scroll area 200 points high, each
    /// following the focus when `follows`, with COMMIT under it; the rows'
    /// ids, COMMIT's, and the focused control's place and shown part.
    fn long_list(
        host: &mut UiHost,
        rows: usize,
        follows: bool,
    ) -> (Vec<egui::Id>, egui::Id, Option<(egui::Rect, egui::Rect)>) {
        let mut out = (Vec::new(), egui::Id::NULL, None);
        host.run((1280, 720), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for row in 0..rows {
                            let button = ui
                                .add_sized([300.0, 40.0], egui::Button::new(format!("row {row}")));
                            out.0.push(button.id);
                            if follows {
                                follow_focus(button);
                            }
                        }
                    });
                out.1 = ui.button("COMMIT").id;
            });
            out.2 = context
                .memory(egui::Memory::focused)
                .and_then(|id| context.read_response(id))
                .map(|r| (r.rect, r.interact_rect));
        });
        out
    }

    /// **A pad walks a scroll area past its fold** (the controller's
    /// traps): Down from the first of 30 rows, one pass a step, reaches
    /// every row in order, each whole in view by the pass after its step,
    /// and only the last row's step leaves for COMMIT. Before, the step
    /// from the last row in view went to COMMIT.
    #[test]
    fn a_pad_step_walks_a_list_past_its_fold() {
        use crate::pad_bindings::MenuNav;
        let mut host = UiHost::new();
        let (rows, commit, _) = long_list(&mut host, 30, true);
        host.context.memory_mut(|m| m.request_focus(rows[0]));
        long_list(&mut host, 30, true);
        let mut reached = Vec::new();
        for step in 0..32 {
            host.push_pad_step(MenuNav::Down);
            let (_, _, first) = long_list(&mut host, 30, true);
            let (_, _, second) = long_list(&mut host, 30, true);
            let focused = host.context.memory(egui::Memory::focused);
            let whole = |seen: Option<(egui::Rect, egui::Rect)>| {
                seen.is_some_and(|(rect, shown)| {
                    shown.top() <= rect.top() + 0.5 && shown.bottom() >= rect.bottom() - 0.5
                })
            };
            reached.push((step, focused, whole(first), whole(second)));
            if focused == Some(commit) {
                break;
            }
        }
        let order: Vec<Option<egui::Id>> = reached.iter().map(|r| r.1).collect();
        let mut want: Vec<Option<egui::Id>> = rows[1..].iter().copied().map(Some).collect();
        want.push(Some(commit));
        assert_eq!(order, want, "the walk's stops");
        let late: Vec<_> = reached.iter().filter(|r| !r.3).collect();
        assert!(
            late.is_empty(),
            "rows not whole in view two passes after their step: {late:?}"
        );
    }

    /// **An area whose rows do not follow the focus keeps the old way**:
    /// a step never rests where nothing would bring it into view, so from
    /// the last row in view it goes on to COMMIT, as before.
    #[test]
    fn a_pad_step_keeps_to_the_view_where_nothing_follows_the_focus() {
        use crate::pad_bindings::MenuNav;
        let mut host = UiHost::new();
        let (rows, commit, _) = long_list(&mut host, 30, false);
        host.context.memory_mut(|m| m.request_focus(rows[0]));
        long_list(&mut host, 30, false);
        let mut order = Vec::new();
        for _ in 0..8 {
            host.push_pad_step(MenuNav::Down);
            long_list(&mut host, 30, false);
            order.push(host.context.memory(egui::Memory::focused));
            if order.last() == Some(&Some(commit)) {
                break;
            }
        }
        assert_eq!(order.last(), Some(&Some(commit)), "{order:?}");
        assert!(order.len() <= 6, "it left at the fold: {order:?}");
    }

    /// Two panels: a list of `rows` buttons that follow the focus in a
    /// scroll area 200 high, and ONE and TWO beside it; with `cover`, an
    /// area over ONE; with `window`, a window holding the pad to its QUIT.
    /// The rows' ids, ONE's, TWO's, QUIT's.
    fn two_panels(
        host: &mut UiHost,
        rows: usize,
        cover: bool,
        window: bool,
        declare: bool,
    ) -> (Vec<egui::Id>, egui::Id, egui::Id, egui::Id) {
        let mut out = (Vec::new(), egui::Id::NULL, egui::Id::NULL, egui::Id::NULL);
        host.run((1280, 720), |context| {
            egui::Area::new(egui::Id::new("panels-list"))
                .sense(POINTER_ONLY)
                .fixed_pos(egui::pos2(20.0, 20.0))
                .show(context, |ui| {
                    let list = egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for row in 0..rows {
                                let button = ui.add_sized(
                                    [300.0, 40.0],
                                    egui::Button::new(format!("row {row}")),
                                );
                                out.0.push(button.id);
                                follow_focus(button);
                            }
                        });
                    if declare {
                        pad_panel(ui, "panels-list", list.inner_rect);
                    }
                });
            egui::Area::new(egui::Id::new("panels-actions"))
                .sense(POINTER_ONLY)
                .fixed_pos(egui::pos2(600.0, 20.0))
                .show(context, |ui| {
                    out.1 = ui.add_sized([150.0, 40.0], egui::Button::new("ONE")).id;
                    out.2 = ui.add_sized([150.0, 40.0], egui::Button::new("TWO")).id;
                    if declare {
                        pad_panel(ui, "panels-actions", ui.min_rect());
                    }
                });
            if cover {
                egui::Area::new(egui::Id::new("panels-cover"))
                    .sense(POINTER_ONLY)
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(590.0, 15.0))
                    .show(context, |ui| {
                        ui.allocate_exact_size(egui::vec2(200.0, 40.0), egui::Sense::hover());
                    });
            }
            if window {
                let shown = egui::Area::new(egui::Id::new("panels-window"))
                    .sense(POINTER_ONLY)
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(900.0, 400.0))
                    .show(context, |ui| {
                        out.3 = ui.button("QUIT").id;
                    });
                hold_pad(context, PadHold::Layer(shown.response.layer_id));
            }
        });
        out
    }

    /// A list of `count` rows 40 high that follow the focus, in a scroll
    /// area of three rows' height at x 300 to 600 (a panel), LOOSE left of
    /// it in no panel, and right under both, on the same layer, a bar (a
    /// panel from ONE): FIVE under the list, ONE at the bar's right. As on
    /// the touch store, the first row the clip hides lies over the bar.
    /// `enters` declares the bar with [`pad_panel_entered_at`], else
    /// [`pad_panel_from`]; `one` enables ONE. The rows' ids, LOOSE's,
    /// FIVE's, ONE's.
    fn list_over_a_bar(
        host: &mut UiHost,
        count: usize,
        enters: bool,
        one: bool,
    ) -> (Vec<egui::Id>, egui::Id, egui::Id, egui::Id) {
        let mut out = (Vec::new(), egui::Id::NULL, egui::Id::NULL, egui::Id::NULL);
        host.run((1280, 720), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let place = |x: f32, y: f32, w: f32| {
                    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, 40.0))
                };
                let list = egui::Rect::from_x_y_ranges(300.0..=600.0, 100.0..=220.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                    ui.set_clip_rect(list);
                    egui::ScrollArea::vertical()
                        .id_salt("entry-scroll")
                        .max_height(list.height())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for row in 0..count {
                                let button = ui.add_sized(
                                    [300.0, 40.0],
                                    egui::Button::new(format!("row {row}")),
                                );
                                out.0.push(button.id);
                                follow_focus(button);
                            }
                        });
                });
                pad_panel(ui, "entry-list", list);
                out.1 = ui
                    .put(place(40.0, 140.0, 200.0), egui::Button::new("LOOSE"))
                    .id;
                out.2 = ui
                    .put(place(320.0, 240.0, 120.0), egui::Button::new("FIVE"))
                    .id;
                out.3 = ui
                    .add_enabled_ui(one, |ui| {
                        ui.put(place(900.0, 240.0, 160.0), egui::Button::new("ONE"))
                    })
                    .inner
                    .id;
                let bar = egui::Rect::from_x_y_ranges(0.0..=1280.0, 220.0..=300.0);
                if enters {
                    pad_panel_entered_at(ui, "entry-bar", bar, out.3);
                } else {
                    pad_panel_from(ui, "entry-bar", bar, out.3);
                }
            });
        });
        out
    }

    /// **A step into a panel that names its entry lands on it** (the touch
    /// store's walk to BUY ONE): Down from the list's last row goes to ONE,
    /// at the bar's right, not to FIVE under the list, and Left from ONE is
    /// FIVE. The controls: the same bar declared only with a start, Down
    /// goes to FIVE (the step's own nearest); with ONE greyed, to FIVE; and
    /// from LOOSE, in no panel, Down keeps its own stop. **A row the list's
    /// clip hides is not in the bar**, though its whole place lies over it:
    /// in a list of ten, Down from the last row shown goes on to the next
    /// row, not to ONE.
    #[test]
    fn a_pad_step_into_a_panel_that_names_its_entry_lands_there() {
        use crate::pad_bindings::MenuNav;
        const LOOSE: usize = usize::MAX;
        let step = |count: usize, enters: bool, one: bool, from: usize| {
            let mut host = UiHost::new();
            let (rows, loose, ..) = list_over_a_bar(&mut host, count, enters, one);
            let start = if from == LOOSE { loose } else { rows[from] };
            host.context.memory_mut(|m| m.request_focus(start));
            list_over_a_bar(&mut host, count, enters, one);
            list_over_a_bar(&mut host, count, enters, one);
            host.push_pad_step(MenuNav::Down);
            let ids = list_over_a_bar(&mut host, count, enters, one);
            list_over_a_bar(&mut host, count, enters, one);
            (host.context.memory(egui::Memory::focused), ids)
        };
        let (now, (_, _, five, one)) = step(3, true, true, 2);
        assert_eq!(
            now,
            Some(one),
            "Down from the last row enters the bar on ONE"
        );
        let (now, (.., five_plain, _)) = step(3, false, true, 2);
        assert_eq!(
            now,
            Some(five_plain),
            "a bar with only a start: Down to FIVE"
        );
        let (now, (.., five_grey, _)) = step(3, true, false, 2);
        assert_eq!(now, Some(five_grey), "ONE greyed: Down to FIVE");
        let (now, (_, loose, five_loose, one_loose)) = step(3, true, true, LOOSE);
        assert!(
            now != Some(one_loose) && now != Some(loose),
            "from LOOSE, in no panel, Down keeps its own stop: {now:?} (FIVE {five_loose:?})"
        );
        let (now, (rows, ..)) = step(10, true, true, 2);
        assert_eq!(
            now,
            Some(rows[3]),
            "Down from the last row shown goes on to the row the clip hides"
        );
        // Left from ONE is FIVE.
        let mut host = UiHost::new();
        list_over_a_bar(&mut host, 3, true, true);
        host.context.memory_mut(|m| m.request_focus(one));
        list_over_a_bar(&mut host, 3, true, true);
        list_over_a_bar(&mut host, 3, true, true);
        host.push_pad_step(MenuNav::Left);
        list_over_a_bar(&mut host, 3, true, true);
        assert_eq!(
            host.context.memory(egui::Memory::focused),
            Some(five),
            "Left from ONE"
        );
    }

    /// **LT and RT jump between panels, each back to its own row** (the
    /// controller's panels with a memory): from row 15 of a 30-row list,
    /// RT reaches ONE, LT comes back to row 15 shown whole; Down to TWO, LT
    /// to row 15, RT to TWO again (each panel remembers), and RT from the
    /// last panel goes round to the first. A window holding the pad stops
    /// the jump; a control another area covers is passed over for the
    /// panel's next; a screen with no panels takes no jump.
    #[test]
    fn a_trigger_jumps_between_panels_and_back_to_the_row() {
        use crate::pad_bindings::MenuNav;
        let focused = |host: &UiHost| host.context.memory(egui::Memory::focused);
        let press = |host: &mut UiHost, step: MenuNav, cover: bool, window: bool, declare: bool| {
            host.push_pad_step(step);
            two_panels(host, 30, cover, window, declare);
            two_panels(host, 30, cover, window, declare);
            two_panels(host, 30, cover, window, declare)
        };
        // Where the last pass drew it (`read_response` answers from the pass
        // before), shown whole.
        let whole = |host: &UiHost, id: egui::Id| {
            host.last_place(id).is_some_and(|r| {
                r.interact_rect.is_positive()
                    && r.interact_rect.top() <= r.rect.top() + 0.5
                    && r.interact_rect.bottom() >= r.rect.bottom() - 0.5
            })
        };
        let mut host = UiHost::new();
        let (rows, one, two, _) = two_panels(&mut host, 30, false, false, true);
        host.context.memory_mut(|m| m.request_focus(rows[0]));
        two_panels(&mut host, 30, false, false, true);
        for _ in 0..15 {
            press(&mut host, MenuNav::Down, false, false, true);
        }
        assert_eq!(focused(&host), Some(rows[15]), "walked to row 15");
        press(&mut host, MenuNav::NextPanel, false, false, true);
        assert_eq!(focused(&host), Some(one), "RT from row 15 is ONE");
        press(&mut host, MenuNav::PreviousPanel, false, false, true);
        assert_eq!(focused(&host), Some(rows[15]), "LT from ONE is row 15");
        assert!(whole(&host, rows[15]), "row 15 shown whole");
        press(&mut host, MenuNav::NextPanel, false, false, true);
        press(&mut host, MenuNav::Down, false, false, true);
        assert_eq!(focused(&host), Some(two));
        press(&mut host, MenuNav::PreviousPanel, false, false, true);
        assert_eq!(focused(&host), Some(rows[15]), "LT from TWO is row 15");
        press(&mut host, MenuNav::NextPanel, false, false, true);
        assert_eq!(
            focused(&host),
            Some(two),
            "RT back to TWO, the panel's memory"
        );
        press(&mut host, MenuNav::NextPanel, false, false, true);
        assert_eq!(
            focused(&host),
            Some(rows[15]),
            "RT from the last panel goes round"
        );
        // **A list scrolled away from the remembered row** (the wheel, the
        // right stick): the jump back brings it into view.
        press(&mut host, MenuNav::NextPanel, false, false, true);
        host.push_event(egui::Event::PointerMoved(egui::pos2(100.0, 100.0)));
        host.push_event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 2000.0),
            modifiers: egui::Modifiers::NONE,
        });
        // The wheel eases by the host's clock: let it come to rest by it.
        let until = Instant::now() + std::time::Duration::from_millis(1500);
        while Instant::now() < until {
            two_panels(&mut host, 30, false, false, true);
        }
        assert!(!whole(&host, rows[15]), "the wheel scrolled row 15 away");
        press(&mut host, MenuNav::PreviousPanel, false, false, true);
        assert_eq!(
            focused(&host),
            Some(rows[15]),
            "LT from TWO is row 15 again"
        );
        assert!(whole(&host, rows[15]), "and brought it back into view");
        // A window up holds the pad.
        two_panels(&mut host, 30, false, true, true);
        press(&mut host, MenuNav::NextPanel, false, true, true);
        assert_eq!(focused(&host), Some(rows[15]), "no jump behind a window");
        // A covered control is passed over, on a fresh host.
        let mut host = UiHost::new();
        let (rows, _, two, _) = two_panels(&mut host, 30, true, false, true);
        host.context.memory_mut(|m| m.request_focus(rows[0]));
        two_panels(&mut host, 30, true, false, true);
        press(&mut host, MenuNav::NextPanel, true, false, true);
        assert_eq!(
            focused(&host),
            Some(two),
            "ONE is covered: the jump takes TWO"
        );
        // No panels declared: no jump.
        let mut host = UiHost::new();
        let (rows, ..) = two_panels(&mut host, 30, false, false, false);
        host.context.memory_mut(|m| m.request_focus(rows[0]));
        two_panels(&mut host, 30, false, false, false);
        press(&mut host, MenuNav::NextPanel, false, false, false);
        assert_eq!(focused(&host), Some(rows[0]), "no panels, no jump");
    }

    /// A greyed button's reason is reached by the focus, which the button
    /// itself never is.
    #[test]
    fn a_greyed_buttons_reason_takes_the_focus() {
        let mut host = UiHost::new();
        let mut stop = None;
        let mut draw = |host: &mut UiHost| {
            host.run((640, 480), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let response = ui.add_enabled(false, egui::Button::new("FIT"));
                    explain_on_focus(ui, &response, "No room in the left arm.");
                    stop = Some(response.id.with("explained"));
                });
            });
        };
        draw(&mut host);
        host.push_key(egui::Key::Tab);
        draw(&mut host);
        draw(&mut host);
        let focused = host.context.memory(|memory| memory.focused());
        assert_eq!(focused, stop);
    }

    /// A fixed region and a preview the mouse turns are no stops for the
    /// focus once they sense [`POINTER_ONLY`]: every `Tab` lands on the one
    /// button. The toolkit's own senses made both stops.
    #[test]
    fn a_pointer_only_surface_is_no_stop_for_the_focus() {
        let stops = |sense: Option<egui::Sense>| {
            let mut host = UiHost::new();
            let mut button = None;
            let mut draw = |host: &mut UiHost| {
                host.run((640, 480), |context| {
                    let mut area = egui::Area::new(egui::Id::new("region"))
                        .fixed_pos(egui::pos2(10.0, 10.0))
                        .constrain(false);
                    if let Some(sense) = sense {
                        area = area.sense(sense);
                    }
                    area.show(context, |ui| {
                        ui.allocate_exact_size(
                            egui::vec2(200.0, 100.0),
                            sense.unwrap_or_else(egui::Sense::click_and_drag),
                        );
                        button = Some(ui.button("FIT").id);
                    });
                });
            };
            draw(&mut host);
            let mut focused = Vec::new();
            for _ in 0..4 {
                host.push_key(egui::Key::Tab);
                draw(&mut host);
                draw(&mut host);
                focused.push(host.context.memory(|memory| memory.focused()));
            }
            (focused, button)
        };
        let (focused, button) = stops(Some(POINTER_ONLY));
        assert!(focused.iter().all(|id| *id == button), "{focused:?}");
        let (focused, button) = stops(None);
        assert!(
            focused.iter().any(|id| *id != button),
            "the toolkit's own senses are stops: {focused:?}"
        );
    }

    /// Down on the right stick scrolls the pane that asked, and moves nothing
    /// without it.
    #[test]
    fn the_right_stick_scrolls_the_pane_it_is_asked_in() {
        let mut host = UiHost::new();
        let draw = |host: &mut UiHost| {
            let mut offset = 0.0;
            host.run((640, 480), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let output = egui::ScrollArea::vertical()
                        .max_height(100.0)
                        .show(ui, |ui| {
                            pad_scroll(ui);
                            for line in 0..100 {
                                ui.label(format!("line {line}"));
                            }
                        });
                    offset = output.state.offset.y;
                });
            });
            offset
        };
        draw(&mut host);
        assert_eq!(draw(&mut host), 0.0);
        host.add_pad_look(egui::vec2(0.0, -0.5));
        let first = draw(&mut host);
        let scrolled = draw(&mut host);
        assert!(
            scrolled > 100.0,
            "half a second down: {first} then {scrolled}"
        );
        assert_eq!(draw(&mut host), scrolled, "and it stays when let go");
    }

    #[test]
    fn incremental_paint_matches_full_composition_for_texture_motion_clipping_and_removal() {
        let white = Rc::new(MeshTexture {
            width: 1,
            height: 1,
            texels: vec![[255; 4]],
        });
        let image_a = Rc::new(MeshTexture {
            width: 2,
            height: 2,
            texels: vec![[160, 0, 0, 160], [0; 4], [0, 90, 0, 90], [0, 0, 255, 255]],
        });
        let image_b = Rc::new(MeshTexture {
            width: 2,
            height: 2,
            texels: vec![[0; 4], [200, 160, 0, 200], [0, 0, 80, 80], [0; 4]],
        });
        let make = |phase: usize, scale: f32| {
            let size = ((200.0 * scale) as u32, (160.0 * scale) as u32);
            let mut primitives = Vec::new();
            let mut quad = |rect: egui::Rect, clip: egui::Rect, id, colour| {
                let mut mesh = egui::Mesh::with_texture(id);
                mesh.add_rect_with_uv(
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    colour,
                );
                primitives.push(egui::ClippedPrimitive {
                    clip_rect: clip,
                    primitive: egui::epaint::Primitive::Mesh(mesh),
                });
            };
            let screen = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(200.0, 160.0));
            quad(
                screen,
                screen,
                egui::TextureId::Managed(0),
                egui::Color32::from_rgba_unmultiplied(20, 30, 45, 180),
            );
            if phase != 4 {
                let x = if phase >= 2 { 80.3 } else { 20.7 };
                let rect = egui::Rect::from_min_size(egui::pos2(x, 25.3), egui::vec2(85.7, 80.2));
                let clip = if phase == 3 {
                    egui::Rect::from_min_max(egui::pos2(95.2, 0.0), egui::pos2(142.1, 81.3))
                } else {
                    screen
                };
                quad(
                    rect,
                    clip,
                    egui::TextureId::Managed(1),
                    egui::Color32::WHITE,
                );
            }
            // Unchanged glass above the image must be redrawn after clearing it.
            quad(
                egui::Rect::from_min_size(egui::pos2(10.0, 65.0), egui::vec2(170.0, 40.0)),
                screen,
                egui::TextureId::Managed(0),
                egui::Color32::from_rgba_unmultiplied(60, 100, 80, 100),
            );
            UiPaint {
                primitives: Rc::new(primitives),
                pixels_per_point: scale,
                size,
                textures: HashMap::from([
                    (egui::TextureId::Managed(0), white.clone()),
                    (
                        egui::TextureId::Managed(1),
                        if phase == 0 {
                            image_a.clone()
                        } else {
                            image_b.clone()
                        },
                    ),
                ]),
            }
        };
        let mut previous = None;
        let mut cached = Framebuffer::new(200, 160);
        for (phase, scale) in [
            (0, 1.0),
            (1, 1.0),
            (2, 1.0),
            (3, 1.0),
            (4, 1.0),
            (0, 1.0),
            (0, 1.5),
            (1, 1.5),
        ] {
            let paint = make(phase, scale);
            if (cached.width, cached.height) != paint.size {
                cached = Framebuffer::new(paint.size.0, paint.size.1);
            }
            assert!(paint.paint_changed(previous.as_ref(), &mut cached));
            let mut full = Framebuffer::new(paint.size.0, paint.size.1);
            full.clear_transparent();
            paint.paint(&mut full);
            assert_eq!(cached.colour, full.colour, "phase {phase}, scale {scale}");
            assert!(
                !paint.paint_changed(Some(&paint), &mut cached),
                "an unchanged frame must do no work"
            );
            previous = Some(paint);
        }
    }

    /// A premultiplied texel over another.
    fn over(top: [u8; 4], bottom: [u8; 4]) -> [u8; 4] {
        std::array::from_fn(|c| {
            (u32::from(top[c]) + (u32::from(bottom[c]) * (255 - u32::from(top[3])) + 127) / 255)
                .min(255) as u8
        })
    }

    /// A page's layer for the studio's tests: a panel's glass over the
    /// whole screen, a shape the page draws before its Mech (`under`, its
    /// left edge), the lane's mark where the Mech would go (or none), a
    /// button's glass drawn after it (`over`, its colour's alpha), and a
    /// shape far from the lane (`far`, its top).
    fn studio_page(lane: bool, under: f32, over: u8, far: f32) -> UiPaint {
        // One texture for every page, as the host keeps one between passes.
        thread_local! {
            static WHITE: Rc<MeshTexture> = Rc::new(MeshTexture {
                width: 1,
                height: 1,
                texels: vec![[255; 4]],
            });
        }
        let white = WHITE.with(Rc::clone);
        let screen = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(200.0, 160.0));
        let mut primitives = Vec::new();
        let mut quad = |rect: egui::Rect, id, colour| {
            let mut mesh = egui::Mesh::with_texture(id);
            mesh.add_rect_with_uv(
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                colour,
            );
            primitives.push(egui::ClippedPrimitive {
                clip_rect: screen,
                primitive: egui::epaint::Primitive::Mesh(mesh),
            });
        };
        let white_id = egui::TextureId::Managed(0);
        quad(
            screen,
            white_id,
            egui::Color32::from_rgba_unmultiplied(20, 30, 45, 204),
        );
        quad(
            egui::Rect::from_min_size(egui::pos2(under, 40.3), egui::vec2(60.4, 20.2)),
            white_id,
            egui::Color32::from_rgb(200, 60, 40),
        );
        quad(
            egui::Rect::from_min_size(egui::pos2(150.0, far), egui::vec2(30.0, 10.0)),
            white_id,
            egui::Color32::from_rgb(90, 90, 200),
        );
        if lane {
            quad(
                egui::Rect::from_min_max(egui::pos2(50.3, 30.6), egui::pos2(130.2, 110.4)),
                STUDIO_LANE,
                egui::Color32::TRANSPARENT,
            );
        }
        quad(
            egui::Rect::from_min_size(egui::pos2(40.0, 95.0), egui::vec2(70.0, 30.0)),
            white_id,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, over),
        );
        UiPaint {
            primitives: Rc::new(primitives),
            pixels_per_point: 1.0,
            size: (200, 160),
            textures: HashMap::from([(white_id, white)]),
        }
    }

    /// **A studio's lane leaves what was drawn under it to its underlay**
    /// (ADR 0310): the layer outside the lane is the page's as before, to
    /// the texel; inside it holds only what was drawn after the mark, and
    /// nothing where nothing was; and the underlay laid over a backdrop,
    /// then the layer over that, is the page's own layer over the backdrop,
    /// within a step of rounding. Without a mark there is no lane and no
    /// underlay.
    #[test]
    fn a_studio_lane_lays_what_was_under_it_aside_and_keeps_what_is_over() {
        let plain = studio_page(false, 30.7, 150, 5.0);
        assert_eq!(plain.studio_lane(), None);
        let mut nothing = Framebuffer::new(1, 1);
        assert!(!plain.paint_underlay(None, &mut nothing));
        let split = studio_page(true, 30.7, 150, 5.0);
        let lane = split.studio_lane().expect("the marked lane");
        assert_eq!(lane, [50, 31, 80, 79], "the mark's corners rounded");
        let paint = |page: &UiPaint| {
            let mut layer = Framebuffer::new(200, 160);
            layer.clear_transparent();
            page.paint(&mut layer);
            layer.colour
        };
        let (whole, layer) = (paint(&plain), paint(&split));
        let mut underlay = Framebuffer::new(1, 1);
        assert!(split.paint_underlay(None, &mut underlay));
        assert_eq!((underlay.width, underlay.height), (lane[2], lane[3]));
        let inside = |x: u32, y: u32| {
            (lane[0]..lane[0] + lane[2]).contains(&x) && (lane[1]..lane[1] + lane[3]).contains(&y)
        };
        let backdrop = [10u8, 200, 90, 255];
        let mut worst = 0u8;
        for y in 0..160u32 {
            for x in 0..200u32 {
                let i = (y * 200 + x) as usize;
                if !inside(x, y) {
                    assert_eq!(layer[i], whole[i], "outside the lane at {x},{y}");
                    continue;
                }
                // Nothing drawn after the mark here: the layer is clear.
                if !(40..110).contains(&x) || !(95..125).contains(&y) {
                    assert_eq!(layer[i], [0; 4], "the lane is not clear at {x},{y}");
                }
                let under = underlay.colour[((y - lane[1]) * lane[2] + x - lane[0]) as usize];
                let split = over(layer[i], over(under, backdrop));
                let before = over(whole[i], backdrop);
                for c in 0..4 {
                    worst = worst.max(split[c].abs_diff(before[c]));
                }
            }
        }
        assert!(
            worst <= 2,
            "the lane's two layers differ from the page's by {worst}"
        );
    }

    /// **The underlay is painted only when what lies under the lane
    /// changes**, and a layer with a lane painted by its changes is the
    /// layer painted whole, through every change: the lane appearing, a
    /// shape over it, one under it, one far from it, and the lane gone.
    #[test]
    fn a_lanes_underlay_and_layer_follow_only_their_own_changes() {
        let mut underlay = Framebuffer::new(1, 1);
        let mut cached = Framebuffer::new(200, 160);
        let mut previous: Option<UiPaint> = None;
        // (lane, under's left, over's alpha, far's top, underlay repainted)
        for (lane, under, over_alpha, far, repainted) in [
            (false, 30.7, 150, 5.0, false),
            (true, 30.7, 150, 5.0, true),
            (true, 30.7, 150, 5.0, false),
            (true, 30.7, 90, 5.0, false),
            (true, 70.2, 90, 5.0, true),
            (true, 70.2, 90, 12.0, false),
            (false, 70.2, 90, 12.0, false),
        ] {
            let page = studio_page(lane, under, over_alpha, far);
            page.paint_changed(previous.as_ref(), &mut cached);
            let mut full = Framebuffer::new(200, 160);
            full.clear_transparent();
            page.paint(&mut full);
            assert_eq!(
                cached.colour, full.colour,
                "lane {lane}, under {under}, over {over_alpha}, far {far}"
            );
            assert_eq!(
                page.paint_underlay(previous.as_ref(), &mut underlay),
                repainted,
                "lane {lane}, under {under}, over {over_alpha}, far {far}"
            );
            previous = Some(page);
        }
    }

    /// The toolkit keeps a lane's mark as a primitive of its own, which a
    /// pass of a real page tessellates and the paint finds.
    #[test]
    fn a_marked_lane_survives_the_toolkits_tessellation() {
        let mut host = UiHost::new();
        let (paint, _) = host.run((400, 300), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_black_alpha(200));
                mark_studio_lane(
                    ui.painter(),
                    egui::Rect::from_min_size(egui::pos2(40.0, 30.0), egui::vec2(100.0, 120.0)),
                );
                ui.label("over the Mech");
            });
        });
        let lane = paint.studio_lane().expect("the lane's mark");
        let scale = paint.pixels_per_point;
        assert_eq!(
            lane,
            [
                (40.0 * scale).round() as u32,
                (30.0 * scale).round() as u32,
                (140.0 * scale).round() as u32 - (40.0 * scale).round() as u32,
                (150.0 * scale).round() as u32 - (30.0 * scale).round() as u32,
            ]
        );
    }

    /// The spike screen runs headless, uploads its atlas, tessellates to
    /// meshes, and paints something into a layer through the seam's own
    /// rasteriser. What the milestone's headless PNG rests on.
    #[test]
    fn the_spike_screen_runs_headless_and_paints_into_a_layer() {
        let mut host = UiHost::new();
        let mut state = SpikeState::default();
        // Two runs: the first lays the window out invisibly, as the toolkit
        // does with a new area whose size it does not yet know, and uploads
        // the atlas; the second is what a steady frame looks like.
        let (_, first) = host.run((960, 600), |context| spike(context, &mut state));
        let (paint, second) = host.run((960, 600), |context| spike(context, &mut state));
        assert!(first.repaint_now, "a new window asks for a second pass");
        assert!(second.triangles > 0);
        assert!(
            !host.textures.is_empty(),
            "the font atlas should be resident"
        );
        let mut layer = Framebuffer::new(960, 600);
        layer.clear_transparent();
        let stats = paint.paint(&mut layer);
        // Zero-area triangles are counted by the toolkit and skipped here.
        assert!(stats.triangles > 0 && stats.triangles as usize <= paint.triangles());
        assert!(stats.written > 10_000, "wrote {} fragments", stats.written);
        let covered = layer.colour.iter().filter(|c| c[3] > 0).count();
        assert!(covered > 10_000 && covered < 960 * 600, "covered {covered}");
    }

    /// At 1440p the screen lays out at two pixels per point and paints
    /// about four times the fragments of the 600-line frame. The first
    /// run at that size once painted nothing: the scale was set on the
    /// context by hand as well as through the viewport, and the two
    /// multiplied.
    /// **The clipboard's keys** (the owner, checklist 17: "Pasting into
    /// the field doesn't work"): Ctrl+V, Ctrl+C and Ctrl+X by the letter,
    /// either case, and Shift+Insert to paste; nothing with Alt or Shift
    /// beside Ctrl, and nothing without a modifier.
    #[test]
    fn the_clipboards_keys() {
        let ctrl = egui::Modifiers {
            ctrl: true,
            command: true,
            ..egui::Modifiers::default()
        };
        let shift = egui::Modifiers {
            shift: true,
            ..egui::Modifiers::default()
        };
        let letter = |text: &str| WinitKey::Character(text.into());
        assert_eq!(clipboard_key(&letter("v"), ctrl), Some(ClipboardKey::Paste));
        assert_eq!(clipboard_key(&letter("V"), ctrl), Some(ClipboardKey::Paste));
        assert_eq!(clipboard_key(&letter("c"), ctrl), Some(ClipboardKey::Copy));
        assert_eq!(clipboard_key(&letter("x"), ctrl), Some(ClipboardKey::Cut));
        assert_eq!(
            clipboard_key(&WinitKey::Named(NamedKey::Insert), shift),
            Some(ClipboardKey::Paste)
        );
        assert_eq!(
            clipboard_key(&letter("v"), egui::Modifiers::default()),
            None
        );
        assert_eq!(clipboard_key(&letter("v"), shift), None);
        assert_eq!(clipboard_key(&letter("a"), ctrl), None);
        let ctrl_shift = egui::Modifiers {
            shift: true,
            ..ctrl
        };
        assert_eq!(clipboard_key(&letter("v"), ctrl_shift), None);
        let ctrl_alt = egui::Modifiers { alt: true, ..ctrl };
        assert_eq!(clipboard_key(&letter("v"), ctrl_alt), None, "AltGr types");
    }

    #[test]
    fn the_spike_screen_paints_at_1440p() {
        let mut host = UiHost::new();
        let mut state = SpikeState::default();
        let _ = host.run((960, 600), |context| spike(context, &mut state));
        let (small, _) = host.run((960, 600), |context| spike(context, &mut state));
        let _ = host.run((2560, 1440), |context| spike(context, &mut state));
        let (large, run) = host.run((2560, 1440), |context| spike(context, &mut state));
        assert_eq!(large.pixels_per_point, 2.0);
        let mut layer = Framebuffer::new(960, 600);
        layer.clear_transparent();
        let small = small.paint(&mut layer);
        let mut layer = Framebuffer::new(2560, 1440);
        layer.clear_transparent();
        let large = large.paint(&mut layer);
        assert!(run.triangles > 0);
        assert!(
            large.written > small.written * 3 && large.written < small.written * 5,
            "{} at 1440p against {} at 600 lines",
            large.written,
            small.written
        );
    }

    /// The scale follows the frame's height, and a 1440p frame lays out
    /// at twice the points of a 720-line one.
    #[test]
    fn the_scale_follows_the_height() {
        assert_eq!(UiHost::pixels_per_point(600), 1.0);
        assert_eq!(UiHost::pixels_per_point(720), 1.0);
        assert_eq!(UiHost::pixels_per_point(1440), 2.0);
    }
}
