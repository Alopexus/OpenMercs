//! VR-only presentation: floating panels (the status HUD in the head's axes,
//! `vr_hud_place`; the menu and map on the cockpit) and a scene-depth aim mark.
//! No tracked pose is sent to the simulation. Distances are world units (cm).
use crate::{
    instrument::{self, Panel},
    views::View,
    vr_head::Frame,
};
use mercs_render::{camera::ViewMode, math::Vec3};

/// **The satellite map on the centre display** in a headset (B5).
#[path = "vr_map_mfd.rs"]
pub mod map_mfd;

pub const CANVAS: (u32, u32) = (1280, 1080);
/// V5's canopy distance: the tests' reference for `vr_hud_place`'s default.
#[cfg(test)]
pub const HUD_DISTANCE: f32 = 200.0;
pub const MENU_DISTANCE: f32 = 150.0;
const NEAR: f32 = 5.0;

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}
fn scale(a: Vec3, b: f32) -> Vec3 {
    Vec3::new(a.x * b, a.y * b, a.z * b)
}
fn product(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

/// Plane coordinates are logical pixels, in the frame it is made in: the
/// cockpit's for the menu, the map and V7's camera panel; the head's for
/// the status HUD by default (`vr_hud_place`, N06).
/// This seam is shared by V7's centre-display/camera composition.
pub struct Plane {
    pub origin: Vec3,
    pub right: Vec3,
    pub down: Vec3,
}
impl Plane {
    pub fn new(frame: Frame, size: (u32, u32), distance: f32) -> Self {
        Self::with_field(frame, size, distance, 60.0)
    }
    /// V5's cockpit-anchored canopy, the tests' reference for
    /// `vr_hud_place`'s cockpit anchor (the draw places it there).
    #[cfg(test)]
    pub fn canopy(frame: Frame) -> Self {
        Self::with_field(frame, CANVAS, HUD_DISTANCE, 80.0)
    }
    pub(crate) fn with_field(frame: Frame, size: (u32, u32), distance: f32, field: f32) -> Self {
        let ahead = frame.forward.normalised();
        let right = ahead.cross(frame.up).normalised();
        let up = right.cross(ahead);
        // A chosen angular width at a fixed seated depth.
        let pixel = 2.0 * distance * ((field * 0.5).to_radians()).tan() / size.0 as f32;
        let origin = add(
            add(
                add(frame.offset, scale(ahead, distance)),
                scale(right, -pixel * size.0 as f32 * 0.5),
            ),
            scale(up, pixel * size.1 as f32 * 0.5),
        );
        Self {
            origin,
            right: scale(right, pixel),
            down: scale(up, -pixel),
        }
    }
    /// Unlike instrument::Panel's scale-normalized inverse, this retains
    /// 1/w as physical eye depth for near clipping and pointer rejection.
    pub fn inverse(&self, eye: &View) -> [f32; 9] {
        let h = self.projection(eye);
        let inverse = Panel::from_forward(h).inverse;
        let k = h[6] * inverse[2] + h[7] * inverse[5] + h[8] * inverse[8];
        inverse.map(|v| v / k)
    }
    /// Homogeneous pixel projection, including the view's rectangle.
    pub fn projection(&self, eye: &View) -> [f32; 9] {
        let m = eye
            .lens
            .projection(NEAR, 1_000_000.0)
            .multiply(eye.rotation());
        let t = m.transform_point(self.origin.minus(eye.offset));
        let u = m.transform_point(self.right);
        let v = m.transform_point(self.down);
        let r = eye.rect;
        let columns = [u, v, t];
        std::array::from_fn(|i| {
            let c = columns[i % 3];
            match i / 3 {
                0 => c[0] * r.width as f32 * 0.5 + c[3] * (r.x as f32 + r.width as f32 * 0.5),
                1 => -c[1] * r.height as f32 * 0.5 + c[3] * (r.y as f32 + r.height as f32 * 0.5),
                _ => c[3],
            }
        })
    }
}

/// Project a small vector from the untracked frame eye. Never subtract two
/// large world positions for the headset's eye separation.
pub fn project(eye: &View, relative: Vec3) -> Option<[f32; 3]> {
    let clip = eye
        .lens
        .projection(NEAR, 1_000_000.0)
        .multiply(eye.rotation())
        .transform_point(relative.minus(eye.offset));
    if !clip.iter().all(|v| v.is_finite()) || clip[3] < NEAR {
        return None;
    }
    let r = eye.rect;
    let x = r.x as f32 + (clip[0] / clip[3] + 1.0) * 0.5 * r.width as f32;
    let y = r.y as f32 + (1.0 - clip[1] / clip[3]) * 0.5 * r.height as f32;
    (x >= r.x as f32
        && x < (r.x + r.width) as f32
        && y >= r.y as f32
        && y < (r.y + r.height) as f32)
        .then_some([x, y, clip[3]])
}

/// Give the VR side tables their own row below the compass without changing
/// the desktop layout or glyph coordinates. Only panels used by this group
/// are copied; earlier groups retain their original transform.
pub(crate) fn shift_down(canvas: &mut instrument::Canvas<'_>, mark: usize, dy: f32) {
    let transform = [1.0, 0.0, 0.0, 0.0, 1.0, dy, 0.0, 0.0, 1.0];
    let mut mapped = std::collections::HashMap::new();
    for i in canvas.instances.iter_mut().skip(mark) {
        let next = *mapped.entry(i.panel).or_insert_with(|| {
            let panel =
                Panel::from_forward(product(transform, canvas.panels[i.panel as usize].forward));
            let at = canvas.panels.len() as u32;
            canvas.panels.push(panel);
            at
        });
        i.panel = next;
        i.quad[1] += dy;
        i.quad[3] += dy;
    }
}

/// Keep each original element's local panel, composing the canopy projection
/// above it; glyphs remain GPU vector instances. Clip to this eye only.
/// `MERCS_VR_HUD_ONCE`: on unless `off` (or `0`); see [`draw`].
fn hud_once() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("MERCS_VR_HUD_ONCE")
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("off") || v.trim() == "0")
    })
}

fn reproject(canvas: &mut instrument::Canvas<'_>, plane: &Plane, eye: &View) {
    let h = plane.projection(eye);
    for panel in &mut canvas.panels {
        *panel = Panel::from_forward(product(h, panel.forward));
    }
    let r = eye.rect;
    canvas.instances.retain_mut(|i| {
        let q = i.quad;
        let corners = [[q[0], q[1]], [q[2], q[1]], [q[2], q[3]], [q[0], q[3]]];
        // A glyph/segment crossing the eye's near plane is omitted, not
        // reflected through infinity. The rest of the panel remains visible.
        if corners
            .iter()
            .any(|p| h[6] * p[0] + h[7] * p[1] + h[8] < NEAR)
        {
            return false;
        }
        let p = corners.map(|p| instrument::apply(&h, p));
        i.quad = [
            p.iter()
                .map(|p| p[0])
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(r.x as f32),
            p.iter()
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(r.y as f32),
            p.iter()
                .map(|p| p[0])
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil()
                .min((r.x + r.width) as f32),
            p.iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil()
                .min((r.y + r.height) as f32),
        ];
        i.quad[0] < i.quad[2] && i.quad[1] < i.quad[3]
    });
}

pub fn draw(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    view: ViewMode,
    eyes: &[View],
) -> Result<(), String> {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        println!(
            "vr5: canopy HUD placed as the next line says, menu at 1.5 m; per-eye scene-depth aim; Active dash retained"
        )
    });
    let settings = crate::vr_head::Settings::from_env();
    let frames = client.head_frames(view, &settings);
    let frame = frames.world;
    let placed = crate::vr_hud_place::resolved();
    crate::vr_hud_place::announce(&placed);
    let plane = crate::vr_hud_place::plane(&placed, frame, eyes);
    // **Hidden on a glance at the dash** (N15), when the setting asks,
    // against the dash's edge where the head looks (B5): the status HUD's
    // centre fades in a layout, its whole canvas on the single plane; the
    // aim, the target box and the lead below never do.
    let interior = client.drawn_interior();
    let rule = crate::vr_hud_place::glance::rule_for(interior);
    let (glance, read) =
        crate::vr_hud_place::glance_step(&placed, frame, frames.model, eyes, &rule);
    let shown = glance.shown();
    crate::vr_hud_place::note(None);
    crate::vr_hud_place::layout::note(None);
    let map = client.radar_mode == 4
        && client.hud_art.is_some()
        && !client.hud_host
        && client.ui_layer.is_none();
    // **The satellite map on the centre display** (B5) where the cockpit has
    // one: drawn there under the status HUD, which then stays up; else it
    // floats as V5 placed it, after the HUD, which hides under it.
    let display = map.then(|| map_mfd::display_for(interior)).flatten();
    let on_display = display.zip(frames.model);
    // **The cockpit's move this frame** (B6), which what is fixed in it
    // rides.
    let ride = map_mfd::ride(client);
    if let Some((display, model)) = on_display {
        draw_map_on(hardware, client, display, model, eyes)?;
    }
    let visible = !client.hud_off && !client.hud_hidden && (!map || on_display.is_some());
    // **Classic's HUD** (B9): under the original's HUD, its canvas on a
    // plane ahead and its marks per eye, in place of what follows.
    if visible
        && !crate::vr_hud_place::classic::draw(hardware, client, view, frame, ride, eyes, read)?
    {
        let mut hud = client.hud_original();
        // The aim is drawn at scene depth below, never baked onto the canopy.
        hud.reticle = Some((-10000, -10000));
        hud.lead = None;
        if let Some(target) = hud.target.as_mut() {
            target.screen = None;
        }
        client.note_combat(&hud);
        let mechs = crate::hud_cards(client);
        // One weapons table, Quiet's, under the owner's placement (B7).
        let cockpit = crate::enhanced_hud::Cockpit {
            placement: crate::vr_hud_place::layout::drawn_places(
                &placed,
                client.instrument_placement(client.displays_in_view.get()),
            ),
            indicator: client.cockpit_indicator(),
            boot: client.boot_now(),
        };
        let (origin, direction, reach) = client.runtime.presentation_aim_ray();
        let anchor = client.placement(view).eye;
        let reach = if reach.is_finite() { reach } else { 150_000.0 };
        let relative = Vec3::new(
            (f64::from(origin.x) - f64::from(anchor.x) + f64::from(direction.x) * f64::from(reach))
                as f32,
            (f64::from(origin.y) - f64::from(anchor.y) + f64::from(direction.y) * f64::from(reach))
                as f32,
            (f64::from(origin.z) - f64::from(anchor.z) + f64::from(direction.z) * f64::from(reach))
                as f32,
        );
        // **Laid out for a headset** (N20): each element on its own plane,
        // or `None` for N06's single plane.
        // What is fixed in the cockpit rides it (B6): the interior's move.
        let laid =
            crate::vr_hud_place::layout::this_frame(&placed, frame, ride, eyes, cockpit.placement);
        crate::vr_hud_place::note(Some(crate::vr_hud_place::Noted {
            pitch_down: read.pitch_down,
            hide: glance.weight,
            gaze: read.gaze,
            at: read.at,
            centre_only: laid.is_some(),
            map_on_display: on_display.is_some(),
            ride_cm: Some(
                ride.iter().map(|c| c * c).sum::<f32>().sqrt() * 100.0
                    / crate::views::UNITS_PER_METRE,
            ),
            map_drift_px: on_display.and_then(|(display, model)| {
                map_mfd::drift_px(&display, model, ride, eyes.first()?)
            }),
            // The trace's HUD middle is the drawn centre's (round nine: a
            // layout's centre stands at the eyes' middle, off the single
            // plane's axis).
            ..crate::vr_hud_place::noted(
                &placed,
                laid.as_ref().map_or(&plane, |p| &p.centre),
                eyes,
                Some(relative),
            )
        }));
        let mut atlas = client.glyphs.borrow_mut();
        // **The status HUD laid out once a frame** (N08): its canvas is the
        // same for both eyes until each reprojects it onto its own lens, and
        // laying it out was a millisecond an eye. `MERCS_VR_HUD_ONCE=off`
        // lays it out per eye, as before.
        let enhanced = crate::enhanced_hud::enabled();
        let tick = client.runtime.tick;
        let flat = laid.is_some();
        // The Quiet cockpit's cards on planes of their own, flat (B7).
        let cards = laid.as_ref().is_some_and(|p| p.cards.is_some());
        let laid_out = (enhanced && hud_once()).then(|| {
            let mut canvas = instrument::Canvas::new(CANVAS, &mut atlas);
            let groups = crate::enhanced_hud::draw_vr_placed(
                &mut canvas,
                &hud,
                tick,
                &mechs,
                cockpit,
                flat,
                cards,
            );
            // **The radial command overlay** (ADR 0231), owned by no
            // element, so on the head-locked centre plane.
            client.draw_radial(&mut canvas, &hud.lance, true);
            (canvas.instances, canvas.panels, groups)
        });
        for eye in eyes {
            let mut canvas = instrument::Canvas::new(CANVAS, &mut atlas);
            let mut groups = Vec::new();
            if let Some((instances, panels, drawn)) = &laid_out {
                canvas.instances.clone_from(instances);
                canvas.panels.clone_from(panels);
                groups.clone_from(drawn);
            } else if enhanced {
                groups = crate::enhanced_hud::draw_vr_placed(
                    &mut canvas,
                    &hud,
                    tick,
                    &mechs,
                    cockpit,
                    flat,
                    cards,
                );
                client.draw_radial(&mut canvas, &hud.lance, true);
            }
            if let Some(planes) = &laid {
                crate::vr_hud_place::layout::reproject(&mut canvas, &groups, planes, eye, shown);
            } else {
                crate::vr_hud_place::fade_instances(&mut canvas.instances, shown);
                reproject(&mut canvas, &plane, eye);
            }
            hardware.record_instruments(
                &instrument::pack(&canvas.instances),
                &instrument::pack_panels(&canvas.panels),
                &canvas.atlas.texels,
                canvas.atlas.revision,
            )?;
            drop(canvas);
            let mut canvas = instrument::Canvas::new(hardware.size(), &mut atlas);
            // The aim and the target's marks sized by angle for this eye's
            // lens (B8), the eye's height over 1,080 lines before.
            let marks = crate::vr_hud_place::target_marks::pen_for(eye, placed.placement.size());
            if let Some(p) = project(eye, relative).filter(|_| {
                cockpit.boot.is_none_or(|b| b.hud.running)
                    && cockpit
                        .placement
                        .on_hud(crate::cockpit_modes::Element::Centre)
            }) {
                let mark = canvas.mark();
                let s = marks;
                for [x, y] in [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]] {
                    canvas.line(
                        [p[0] + x * 9.0 * s, p[1] + y * 9.0 * s],
                        [p[0] + x * 22.0 * s, p[1] + y * 22.0 * s],
                        2.0 * s,
                        [132, 242, 156, 255],
                    );
                }
                canvas.clip_since(
                    mark,
                    [
                        eye.rect.x as f32,
                        eye.rect.y as f32,
                        (eye.rect.x + eye.rect.width) as f32,
                        (eye.rect.y + eye.rect.height) as f32,
                    ],
                );
            }
            if crate::enhanced_hud::enabled() && cockpit.boot.is_none_or(|b| b.hud.running) {
                let mut spatial = hud;
                let size = eye.size();
                let mvp = eye
                    .lens
                    .projection(NEAR, 1_000_000.0)
                    .multiply(eye.view_matrix(anchor));
                if let Some(target) = spatial.target.as_mut() {
                    target.screen =
                        client
                            .target_screen(mvp, size.0, size.1)
                            .map(|screen| match screen {
                                mercs_render::hud::TargetScreen::OnScreen { x, y, half } => {
                                    mercs_render::hud::TargetScreen::OnScreen {
                                        x: x + eye.rect.x,
                                        y: y + eye.rect.y,
                                        half,
                                    }
                                }
                                mercs_render::hud::TargetScreen::OffScreen { x, y } => {
                                    mercs_render::hud::TargetScreen::OffScreen {
                                        x: x + eye.rect.x,
                                        y: y + eye.rect.y,
                                    }
                                }
                            });
                }
                spatial.lead = client
                    .lead_screen(mvp, size.0, size.1)
                    .map(|(x, y)| (x + eye.rect.x, y + eye.rect.y));
                crate::enhanced_hud::draw_spatial(&mut canvas, &spatial, marks);
                canvas.clip_since(
                    0,
                    [
                        eye.rect.x as f32,
                        eye.rect.y as f32,
                        (eye.rect.x + eye.rect.width) as f32,
                        (eye.rect.y + eye.rect.height) as f32,
                    ],
                );
            }
            hardware.record_instruments(
                &instrument::pack(&canvas.instances),
                &instrument::pack_panels(&canvas.panels),
                &canvas.atlas.texels,
                canvas.atlas.revision,
            )?;
        }
    }
    if map && on_display.is_none() {
        draw_map(hardware, client, frame, eyes)?;
    } else if !map {
        MAP.with(|held| *held.borrow_mut() = None);
    }
    let now = std::time::Instant::now();
    if let Some(chat) = crate::match_chat::visible(client, now) {
        // Keep incoming text in both eyes even when looking away from
        // cockpit-anchored instruments or using an unusually small HUD.
        // Leave physical space above the compass for all eight lines.
        // Canvas primitives are clipped before per-eye reprojection.
        const CHAT_CANVAS: (u32, u32) = (1280, 1728);
        let chat_plane = Plane::with_field(
            crate::vr_hud_place::head_frame(eyes).unwrap_or(frame),
            CHAT_CANVAS,
            placed.placement.distance(),
            62.,
        );
        let mut atlas = client.glyphs.borrow_mut();
        for eye in eyes {
            let mut canvas = instrument::Canvas::new(CHAT_CANVAS, &mut atlas);
            chat.paint_headset(&mut canvas, now);
            reproject(&mut canvas, &chat_plane, eye);
            hardware.record_instruments(
                &instrument::pack(&canvas.instances),
                &instrument::pack_panels(&canvas.panels),
                &canvas.atlas.texels,
                canvas.atlas.revision,
            )?;
        }
    }
    if let Some(menu) = &client.ui_layer {
        let plane = Plane::new(frame, (menu.width, menu.height), MENU_DISTANCE);
        let transforms: Vec<_> = eyes.iter().map(|eye| plane.inverse(eye)).collect();
        if transforms.len() == 2 {
            MENU.with(|m| {
                m.set(Some(MenuProjection {
                    inverse: [transforms[0], transforms[1]],
                    frame: hardware.size(),
                    size: (menu.width, menu.height),
                }))
            });
        }
        for (eye, inverse) in eyes.iter().zip(&transforms) {
            hardware.vr_panel(menu, client.ui_revision, inverse, eye.rect)?;
            if let Some(pointer) = POINTER.with(|p| p.get()) {
                let position = add(
                    add(plane.origin, scale(plane.right, pointer[0])),
                    scale(plane.down, pointer[1]),
                );
                if let Some(p) = project(eye, position) {
                    let mut atlas = client.glyphs.borrow_mut();
                    let mut canvas = instrument::Canvas::new(hardware.size(), &mut atlas);
                    canvas.disc([p[0], p[1]], 3.0, [255, 255, 255, 255]);
                    canvas.clip_since(
                        0,
                        [
                            eye.rect.x as f32,
                            eye.rect.y as f32,
                            (eye.rect.x + eye.rect.width) as f32,
                            (eye.rect.y + eye.rect.height) as f32,
                        ],
                    );
                    hardware.record_instruments(
                        &instrument::pack(&canvas.instances),
                        &instrument::pack_panels(&canvas.panels),
                        &canvas.atlas.texels,
                        canvas.atlas.revision,
                    )?;
                }
            }
        }
    } else {
        MENU.with(|m| m.set(None));
    }
    Ok(())
}

/// The existing satellite-map renderer, bounded to a logical panel, refreshed
/// on a simulation tick or zoom change. A paused unchanged map reuses its GPU
/// upload; head motion changes only the eye's homography.
const MAP_SIZE: (u32, u32) = (1024, 576);
struct MapSurface {
    tick: i32,
    range: u32,
    layer: mercs_render::raster::Framebuffer,
    revision: u64,
}
thread_local! {static MAP:std::cell::RefCell<Option<MapSurface>>=const{std::cell::RefCell::new(None)};}
/// The map's surface at `size`, drawn again on a new tick, zoom or size.
fn with_map<T>(client: &crate::Client, size: (u32, u32), then: impl FnOnce(&MapSurface) -> T) -> T {
    MAP.with(|held| {
        let mut held = held.borrow_mut();
        let range = client.radar_zoom.range(4).to_bits();
        if held
            .as_ref()
            .is_some_and(|s| (s.layer.width, s.layer.height) != size)
        {
            *held = None;
        }
        let surface = held.get_or_insert_with(|| MapSurface {
            tick: i32::MIN,
            range,
            layer: mercs_render::raster::Framebuffer::new(size.0, size.1),
            revision: 0,
        });
        if surface.tick != client.runtime.tick || surface.range != range {
            surface.layer.clear(client.background);
            let mut device = crate::SoftwareDevice::new(&mut surface.layer, &client.world.images);
            crate::compose_map(&mut device, size, client, &mut crate::Laps::new(None), None);
            surface.tick = client.runtime.tick;
            surface.range = range;
            surface.revision = crate::ui::next_revision();
        }
        then(surface)
    })
}
fn draw_map(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    frame: Frame,
    eyes: &[View],
) -> Result<(), String> {
    with_map(client, MAP_SIZE, |surface| {
        let plane = Plane::new(frame, MAP_SIZE, MENU_DISTANCE);
        for eye in eyes {
            hardware.vr_panel(
                &surface.layer,
                surface.revision,
                &plane.inverse(eye),
                eye.rect,
            )?;
        }
        Ok(())
    })
}
/// **The map on the cockpit's centre display** (B5): on the display's own
/// rectangle, turned with the cockpit (`model`) and moved with it (B6,
/// [`map_mfd::ride`]: the footstep's bounce and the jolt's shift), seen from
/// where each eye sees the cockpit (its pass's own eye, which a jolt
/// throws).
fn draw_map_on(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    display: map_mfd::Display,
    model: [[f32; 3]; 3],
    eyes: &[View],
) -> Result<(), String> {
    let size = display.map_size();
    with_map(client, size, |surface| {
        let plane = display.plane(model, map_mfd::ride(client), size);
        for eye in eyes {
            let (cockpit, _) = eye.cockpit_pass(NEAR);
            hardware.vr_panel(
                &surface.layer,
                surface.revision,
                &plane.inverse(&cockpit),
                eye.rect,
            )?;
        }
        Ok(())
    })
}

#[derive(Clone, Copy)]
struct MenuProjection {
    inverse: [[f32; 9]; 2],
    frame: (u32, u32),
    size: (u32, u32),
}
thread_local! {static MENU: std::cell::Cell<Option<MenuProjection>>=const{std::cell::Cell::new(None)};
static POINTER: std::cell::Cell<Option<[f32;2]>>=const{std::cell::Cell::new(None)};}
/// Invert the exact last drawn eye panel through the desktop mirror's
/// placing (both eyes fitted, or one filling the window).
/// Keyboard/controller menu navigation remains the ordinary mission menu's.
pub fn menu_event(
    event: &winit::event::WindowEvent,
    window: (u32, u32),
) -> winit::event::WindowEvent {
    use winit::event::WindowEvent;
    let WindowEvent::CursorMoved {
        device_id,
        position,
    } = event
    else {
        if matches!(event, WindowEvent::CursorLeft { .. }) {
            POINTER.with(|p| p.set(None));
        }
        return event.clone();
    };
    POINTER.with(|p| p.set(None));
    let Some(menu) = MENU.with(|m| m.get()) else {
        return WindowEvent::CursorLeft {
            device_id: *device_id,
        };
    };
    let [x, y, w, h] = crate::hardware::mirror::placed(menu.frame, window);
    let frame = [
        (position.x as f32 - x) / w * menu.frame.0 as f32,
        (position.y as f32 - y) / h * menu.frame.1 as f32,
    ];
    if frame[0] < 0.0
        || frame[1] < 0.0
        || frame[0] >= menu.frame.0 as f32
        || frame[1] >= menu.frame.1 as f32
    {
        return WindowEvent::CursorLeft {
            device_id: *device_id,
        };
    }
    let eye = usize::from(frame[0] >= menu.frame.0 as f32 * 0.5);
    let inverse = menu.inverse[eye];
    let depth = inverse[6] * frame[0] + inverse[7] * frame[1] + inverse[8];
    let p = instrument::apply(&inverse, frame);
    if depth <= 0.0
        || p[0] < 0.0
        || p[1] < 0.0
        || p[0] >= menu.size.0 as f32
        || p[1] >= menu.size.1 as f32
    {
        return WindowEvent::CursorLeft {
            device_id: *device_id,
        };
    }
    POINTER.with(|pointer| pointer.set(Some(p)));
    WindowEvent::CursorMoved {
        device_id: *device_id,
        position: winit::dpi::PhysicalPosition::new(f64::from(p[0]), f64::from(p[1])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::{Lens, Tangents};
    use mercs_render::overlay::Rect;
    fn eye(x: f32) -> View {
        View {
            rect: Rect::new(0, 0, 1000, 1000),
            lens: Lens::OffAxis(Tangents {
                left: -1.0,
                right: 1.0,
                down: -1.0,
                up: 1.0,
            }),
            forward: Vec3::new(0.0, 0.0, -1.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            offset: Vec3::new(x, 0.0, 0.0),
            cockpit: None,
        }
    }
    #[test]
    fn disparity_tracks_actual_depth_and_head_lean() {
        let (left, right) = (eye(-3.2), eye(3.2));
        for distance in [100.0, 200.0, 1000.0, 150000.0] {
            let point = Vec3::new(0.0, 0.0, -distance);
            let l = project(&left, point).unwrap();
            let r = project(&right, point).unwrap();
            let expected = 1000.0 * 3.2 / distance;
            assert!(
                (l[0] - r[0] - expected).abs() < 0.0001,
                "{distance}: {l:?} {r:?}"
            );
            let mut leaned = left;
            leaned.offset.x += 15.0;
            assert!(
                (project(&leaned, point).unwrap()[0] - l[0] + 500.0 * 15.0 / distance).abs()
                    < 0.0001
            );
        }
    }
    #[test]
    fn panel_projection_and_pointer_inverse_agree_after_yaw_pitch_roll_and_lean() {
        let plane = Plane::new(
            Frame::looking(Vec3::new(0.0, 0.0, -1.0)),
            CANVAS,
            HUD_DISTANCE,
        );
        for (yaw, pitch, roll) in [
            (0.0_f32, 0.0_f32, 0.0_f32),
            (20.0, 10.0, 30.0),
            (-30.0, -15.0, -20.0),
        ] {
            let q = mercs_xr::session::frame_loop::quaternion_yaw_pitch(
                yaw.to_radians(),
                pitch.to_radians(),
            );
            let roll = [
                0.0,
                0.0,
                (roll.to_radians() / 2.0).sin(),
                (roll.to_radians() / 2.0).cos(),
            ];
            let q = mercs_xr::session::frame_loop::product(q, roll);
            let mut eye = eye(-3.2);
            let forward = mercs_xr::session::frame_loop::rotate(q, [0.0, 0.0, -1.0]);
            let up = mercs_xr::session::frame_loop::rotate(q, [0.0, 1.0, 0.0]);
            eye.forward = Vec3::new(forward[0], forward[1], forward[2]);
            eye.up = Vec3::new(up[0], up[1], up[2]);
            eye.offset.y = 5.0;
            let h = plane.projection(&eye);
            let inverse = plane.inverse(&eye);
            for uv in [[960.0, 540.0], [500.0, 300.0], [1400.0, 800.0]] {
                let world = add(
                    add(plane.origin, scale(plane.right, uv[0])),
                    scale(plane.down, uv[1]),
                );
                let mapped = instrument::apply(&h, uv);
                if let Some(actual) = project(&eye, world) {
                    assert!(
                        (actual[0] - mapped[0]).abs() < 0.001
                            && (actual[1] - mapped[1]).abs() < 0.001
                    );
                } else {
                    assert!(
                        mapped[0] < 0.0
                            || mapped[0] >= 1000.0
                            || mapped[1] < 0.0
                            || mapped[1] >= 1000.0,
                        "only off-field samples may be clipped: {mapped:?}"
                    );
                }
                let depth = 1.0 / (inverse[6] * mapped[0] + inverse[7] * mapped[1] + inverse[8]);
                let expected = world.minus(eye.offset).dot(eye.forward.normalised());
                assert!(
                    (depth - expected).abs() < 0.001,
                    "physical depth {depth} vs {expected}"
                );
                let back = instrument::apply(&inverse, mapped);
                assert!((back[0] - uv[0]).abs() < 0.002 && (back[1] - uv[1]).abs() < 0.002);
            }
        }
    }
    #[test]
    fn behind_eye_and_near_clipping_never_mirror_the_aim() {
        let eye = eye(0.0);
        assert!(project(&eye, Vec3::new(0.0, 0.0, 0.0)).is_none());
        assert!(project(&eye, Vec3::new(0.0, 0.0, 100.0)).is_none());
        assert!(project(&eye, Vec3::new(0.0, 0.0, -1.0)).is_none());
        assert!(project(&eye, Vec3::new(1000.0, 0.0, -10.0)).is_none());
    }
}
