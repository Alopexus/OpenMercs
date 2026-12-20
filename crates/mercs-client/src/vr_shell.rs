//! A seated panel in OpenXR LOCAL coordinates. Both eyes and both lasers
//! use the same inverse seat transform. The texture is the complete shell
//! frame before the desktop mirror adds its own fit bars.
use crate::{ui::UiHost, views::Pose};
use egui::{Color32, Event, Pos2};
use mercs_xr::{
    input::{Action, ActionSnapshot},
    session::{controllers::Ray, frame_loop::rotate},
};

mod draw;
mod pull;
#[cfg(test)]
mod pull_model;
#[cfg(test)]
mod tests;
pub use draw::Renderer;

const DEPTH: f32 = 1.45;
/// A stable 16:9 canvas for both the headset texture and its laser hit tests.
/// Its size is independent of the desktop mirror and the headset eye buffers.
pub const SHELL_SIZE: (u32, u32) = (1920, 1080);
const COLOURS: [Color32; 2] = [
    Color32::from_rgb(80, 228, 255),
    Color32::from_rgb(255, 184, 80),
];

#[derive(Clone, Copy)]
pub struct Panel {
    reference: Pose,
    half: [f32; 2],
    rays: [Option<Ray>; 2],
}

impl Panel {
    pub fn new(reference: Pose, (w, h): (u32, u32), rays: [Option<Ray>; 2]) -> Self {
        // Cap both angular dimensions even on portrait or ultrawide windows.
        let aspect = w.max(1) as f32 / h.max(1) as f32;
        let half = [(0.78 * aspect).min(1.25), (1.25 / aspect).min(0.78)];
        let mut panel = Self {
            reference,
            half,
            rays: [None; 2],
        };
        panel.rays = rays.map(|r| {
            r.map(|r| Ray {
                origin: panel.position(r.origin),
                direction: panel.direction(r.direction),
            })
        });
        panel
    }
    fn direction(&self, v: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.reference.orientation;
        rotate([-x, -y, -z, w], v)
    }
    fn position(&self, p: [f32; 3]) -> [f32; 3] {
        self.direction(std::array::from_fn(|i| p[i] - self.reference.position[i]))
    }
    fn hit(&self, i: usize) -> Option<[f32; 2]> {
        let Ray {
            origin: [x, y, z],
            direction: [dx, dy, dz],
        } = self.rays[i]?;
        if dz >= -0.0001 || z <= -DEPTH {
            return None;
        }
        let t = (-DEPTH - z) / dz;
        let uv = [
            0.5 + 0.5 * (x + t * dx) / self.half[0],
            0.5 - 0.5 * (y + t * dy) / self.half[1],
        ];
        uv.iter().all(|u| (0.0..=1.0).contains(u)).then_some(uv)
    }
    /// Degrees between hand `i`'s aim and the line from its origin to a
    /// spot on the panel (unit coordinates, as [`Self::hit`] gives them).
    fn degrees_to(&self, i: usize, [u, v]: [f32; 2]) -> f32 {
        let Some(Ray { origin, direction }) = self.rays[i] else {
            return f32::INFINITY;
        };
        let spot = [
            (u - 0.5) * 2. * self.half[0],
            (0.5 - v) * 2. * self.half[1],
            -DEPTH,
        ];
        let to: [f32; 3] = std::array::from_fn(|k| spot[k] - origin[k]);
        let dot: f32 = (0..3).map(|k| to[k] * direction[k]).sum();
        let norm = |a: [f32; 3]| a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let cos = dot / (norm(to) * norm(direction));
        if cos.is_finite() {
            cos.clamp(-1., 1.).acos().to_degrees()
        } else {
            f32::INFINITY
        }
    }
}

#[derive(Default)]
pub struct Pointers {
    down: [bool; 2],
    armed: [bool; 2],
    capture: Option<usize>,
    /// Each hand's pull: where its point is held (`pull`, ADR 0311).
    holds: [pull::Hold; 2],
    tuning: pull::Tuning,
    hover: Option<usize>,
    last: [Option<Pos2>; 2],
    mouse: bool,
    mouse_held: bool,
    back: bool,
    recentre: bool,
    pub keys: Vec<(egui::Rect, crate::osk::Key)>,
    key_down: Option<crate::osk::Key>,
}

impl Pointers {
    /// The mouse can take hover, never another device's drag. A rejected
    /// mouse down also rejects its later up.
    pub fn consumes(&mut self, event: &winit::event::WindowEvent) -> bool {
        use winit::event::{MouseButton, WindowEvent as W};
        match event {
            W::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if self.capture.is_some() || (!state.is_pressed() && !self.mouse_held) {
                    return true;
                }
                self.mouse_held = state.is_pressed();
                self.mouse = true;
                self.hover = None;
            }
            W::CursorMoved { .. } | W::CursorLeft { .. } | W::MouseWheel { .. } => {
                if self.capture.is_some() {
                    return true;
                }
                self.mouse = true;
                self.hover = None;
            }
            W::Focused(false) => self.mouse_held = false,
            W::KeyboardInput { event, .. }
                if event.state.is_pressed()
                    && !event.repeat
                    && event.physical_key
                        == winit::keyboard::PhysicalKey::Code(crate::vr_head::RECENTRE_KEY) =>
            {
                crate::vr_head::request_recentre(crate::vr_head::Recentre::Key);
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn visible(&self) -> bool {
        self.last.iter().any(Option::is_some)
    }

    pub fn markers(&self, ctx: &egui::Context) {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("xr markers"),
        ));
        for (i, p) in self.last.iter().enumerate() {
            if let Some(pos) = p {
                let radius = if self.capture == Some(i) { 6. } else { 10. };
                painter.circle_stroke(*pos, radius, (5., Color32::BLACK));
                painter.circle_stroke(*pos, radius, (2., COLOURS[i]));
                painter.circle_filled(*pos, 2., COLOURS[i]);
            }
        }
    }

    pub fn update(
        &mut self,
        ui: &mut UiHost,
        keyboard: &mut crate::osk::Keyboard,
        panel: Option<Panel>,
        buttons: &ActionSnapshot,
        size: (u32, u32),
        dt: f32,
    ) -> bool {
        let mut points = [None; 2];
        let mut press = [false; 2];
        let scale = ui.scale();
        for (i, trigger) in [Action::LeftTrigger, Action::RightTrigger]
            .into_iter()
            .enumerate()
        {
            let value = buttons.float(trigger);
            let tuning = self.tuning;
            if panel.is_none_or(|p| p.rays[i].is_none()) {
                self.armed[i] = false;
            } else if value < tuning.release {
                self.armed[i] = true;
            }
            let threshold = if self.down[i] {
                tuning.release
            } else {
                tuning.press
            };
            let held = self.armed[i] && value >= threshold;
            press[i] = held && !self.down[i];
            self.down[i] = held;
            let live = panel.and_then(|p| p.hit(i)).map(|[u, v]| {
                let pixel = |u: f32, n: u32| (u * n as f32).min(n.saturating_sub(1) as f32) / scale;
                let p = egui::pos2(pixel(u, size.0), pixel(v, size.1));
                // A small dead band at rest without delaying the trigger edge.
                let p = self.last[i]
                    .filter(|q| q.distance(p) < 1.25 && !press[i])
                    .unwrap_or(p);
                (p, [u, v])
            });
            // **The pull holds the point** from the last frame the trigger
            // rested until it opens (`pull`), so the squeeze's dip moves
            // neither the press nor the release.
            points[i] = self.holds[i].step(
                &tuning,
                live,
                |spot| panel.map_or(f32::INFINITY, |p| p.degrees_to(i, spot)),
                value,
                held,
                press[i],
                dt,
            );
        }
        // The mouse holds hover until a deliberate movement or press.
        if self.mouse
            && !self.mouse_held
            && (0..2).any(|i| {
                points[i]
                    .zip(self.last[i])
                    .is_some_and(|(p, q)| p.distance(q) > 4.)
            })
        {
            self.mouse = false;
        }
        if !self.mouse_held && self.capture.is_none() {
            if let Some(i) = (0..2).find(|&i| press[i] && points[i].is_some()) {
                self.mouse = false;
                self.capture = Some(i);
                self.key_down = self.key_at(points[i]);
            } else if !self.mouse {
                self.hover = (0..2)
                    .find(|&i| points[i].is_some() && points[i] != self.last[i])
                    .or(self.hover.filter(|&i| points[i].is_some()))
                    .or_else(|| points.iter().position(Option::is_some));
            }
        }
        let active = self.capture.or(self.hover);
        if !self.mouse
            && let Some(i) = active
        {
            let key = self.key_at(points[i]);
            if self.key_down.is_none()
                && let Some(pos) = points[i]
            {
                ui.push_event(Event::PointerMoved(pos));
                if press[i] && self.capture == Some(i) {
                    button(ui, pos, true);
                }
                let y = buttons.vector2([Action::LeftStick, Action::RightStick][i])[1];
                if y.abs() > 0.25 {
                    ui.push_event(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., y * dt.min(0.05) * 780.),
                        modifiers: Default::default(),
                    });
                }
            }
            if self.capture.is_some() && (!self.down[i] || points[i].is_none()) {
                if let Some(k) = self.key_down.take() {
                    if Some(k) == key {
                        use crate::osk::Typed;
                        match keyboard.press(k) {
                            Some(Typed::Text(s)) => ui.push_text(&s),
                            Some(Typed::Delete) => ui.push_key(egui::Key::Backspace),
                            Some(Typed::Done) => ui.push_key(egui::Key::Tab),
                            None => {}
                        }
                    }
                } else {
                    // Release off the screen on loss so a button cannot click.
                    let pos = points[i].unwrap_or(egui::pos2(-1024., -1024.));
                    ui.push_event(Event::PointerMoved(pos));
                    button(ui, pos, false);
                }
                self.capture = None;
                self.hover = points[i].map(|_| i);
            }
            if points[i].is_none() {
                ui.push_event(Event::PointerGone);
            }
        }
        if !self.mouse && active.is_none() && self.last.iter().any(Option::is_some) {
            ui.push_event(Event::PointerGone);
        }
        self.last = points;
        let recentre = buttons.boolean(Action::Recentre)
            || (buttons.boolean(Action::LeftStickClick)
                && buttons.boolean(Action::RightStickClick));
        if recentre && !self.recentre {
            crate::vr_head::request_recentre(crate::vr_head::Recentre::Action);
        }
        self.recentre = recentre;
        // **The menu button is the lasers' back.** B is the pad's, since the
        // hands are its second source in the VR shell on every route: read
        // here as well it went back twice.
        let back = buttons.boolean(Action::Start);
        let pressed = back && !self.back;
        self.back = back;
        pressed
    }

    fn key_at(&self, p: Option<Pos2>) -> Option<crate::osk::Key> {
        let p = p?;
        self.keys
            .iter()
            .find(|(r, _)| r.contains(p))
            .map(|(_, k)| *k)
    }
}
fn button(ui: &mut UiHost, pos: Pos2, pressed: bool) {
    ui.push_event(Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Default::default(),
    });
}
