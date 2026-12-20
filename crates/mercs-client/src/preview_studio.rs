//! **The preview studio** (ADR 0310): the Mech of Instant Action's and the
//! multiplayer page's preview lane drawn by the device, by the shell rooms'
//! own renderer, rather than rasterised on the processor.
//!
//! A page that stands its Mech in a lane (`bay_detail::turn_lane_dressed`)
//! hands it here where the studio stands ([`active`]): it marks the lane in
//! the interface where its picture of the Mech would have gone
//! (`ui::mark_studio_lane`) and submits the Mech, its wear and its turn
//! ([`submit`]). The device then draws, between the frame's backdrop and the
//! interface's layer: what the interface drew under the lane before the mark
//! (`ui::UiPaint::paint_underlay`), then the Mech, by its coverage. The
//! interface's layer has nothing of either where the lane is, and words and
//! buttons drawn after the mark lie over the Mech as they lay over its
//! picture. The Mech turns on the device each frame from the turn the page
//! last gave ([`Turn`]): the interface is not laid out, repainted or
//! uploaded while it turns.
//!
//! **On by default wherever the shell has a device** (the owner's word of
//! 20 December 2026, "On by default now"): `MERCS_PREVIEW_STUDIO=off` gives
//! the software previews exactly as they were. **Its look is `bay`**, the
//! Mech bay's own light as the Mech stands on its hall stand (the owner's
//! choice from item 93's sheets); `MERCS_PREVIEW_STUDIO_LOOK=rig` gives the
//! other: the Mech bay's materials (its reflection probe, its display
//! transform and bloom) under the software preview's key, fill and rim
//! (`hangar::preview_light`, their levers kept). The bay's sun shines
//! unshadowed in the studio, as the owner chose it; `MERCS_PREVIEW_STUDIO_SUN=
//! shadowed` lets it through only where the Mech bay's own walls and roof
//! do, from the room's own casters ([`Sun`]), for his eye. Either way the Mech stands on the bay's hall stand at the bay's
//! scale, framed as the software preview frames it, so it fills the lane
//! as before. The Mech is the one the Mech bay's room draws: the archive's
//! with flat normals in Classic, the remade one in its livery where the
//! package has it and Enhanced asks for it.
//!
//! With no device ([`stands`]), or when the studio fails (its world, its
//! light or its Mech), the pages draw their software preview, **frozen as
//! the no-device fallback at item 35's quality** (ADR 0310's dated section
//! of 21 December): built and tested, with no further work. A lost device
//! drops the studio's device state ([`Studio::reset_device`]) and a
//! reopened device makes it again; a draw that fails on a device already
//! lost is the loss, not the studio's failure, and stands nothing down.

use crate::hangar::MechPreview;
use crate::hardware::{
    Hardware,
    shell_world::{CameraLight, Pick, World, gpu_projection, scene::RoomLight},
};
use crate::shell_model::Model;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::Framebuffer;
use std::sync::{Arc, OnceLock};

/// The lever: `off` (or `0`) draws the software previews; unset or
/// anything else, the studio where there is a device.
pub const LEVER: &str = "MERCS_PREVIEW_STUDIO";
/// Which look the studio draws under: `bay` (the default) or `rig`.
pub const LOOK_LEVER: &str = "MERCS_PREVIEW_STUDIO_LOOK";
/// How the bay's sun reaches the Mech: `open` (the default, as the owner
/// chose it) or `shadowed` (only where the Mech bay's walls let it).
pub const SUN_LEVER: &str = "MERCS_PREVIEW_STUDIO_SUN";
/// The studio's multisampling: `4` (the default) or `1`.
pub const SAMPLES_LEVER: &str = "MERCS_PREVIEW_STUDIO_MSAA";

/// Whether [`LEVER`] asks for the studio. Read once.
#[must_use]
pub fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| wanted_of(std::env::var(LEVER).ok().as_deref()))
}

fn wanted_of(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "none" | "false")
    )
}

/// **Whether the studio stands for the shell's next pass**: there is a
/// device to draw it on and the studio has not stood down. With no device
/// (none ever opened, or none after a loss) the pages draw their software
/// preview.
#[must_use]
pub fn stands(device: bool, studio: &Studio) -> bool {
    device && studio.available()
}

/// **The studio's light**: see the module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The bay's materials under the software preview's key, fill and rim.
    Rig,
    /// The Mech bay's own light, as the Mech stands on its hall stand.
    Bay,
}

/// [`LOOK_LEVER`]'s look. Read once.
#[must_use]
pub fn look() -> Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    *LOOK.get_or_init(|| look_of(std::env::var(LOOK_LEVER).ok().as_deref()))
}

fn look_of(value: Option<&str>) -> Look {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("rig") => Look::Rig,
        _ => Look::Bay,
    }
}

/// **How the bay's sun reaches the Mech** in the [`Look::Bay`] look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sun {
    /// Everywhere the Mech's own body lets it: the look the owner chose.
    Open,
    /// Only where the Mech bay's own walls, roof and floor let it through,
    /// as in the room: their meshes cast the studio's cached shadow, in the
    /// room's own shadow projection. [`SUN_LEVER`]`=shadowed`.
    Shadowed,
    /// None at all: the instruments' control, which tells the faces the sun
    /// lights from the rest. Not the lever's.
    Off,
}

/// [`SUN_LEVER`]'s sun. Read once.
#[must_use]
pub fn sun() -> Sun {
    static SUN: OnceLock<Sun> = OnceLock::new();
    *SUN.get_or_init(|| sun_of(std::env::var(SUN_LEVER).ok().as_deref()))
}

fn sun_of(value: Option<&str>) -> Sun {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("shadowed") => Sun::Shadowed,
        _ => Sun::Open,
    }
}

/// [`SAMPLES_LEVER`]'s samples a pixel: 1 where it says so, else 4.
fn samples() -> u32 {
    static SAMPLES: OnceLock<u32> = OnceLock::new();
    *SAMPLES.get_or_init(
        || match std::env::var(SAMPLES_LEVER).ok().as_deref().map(str::trim) {
            Some("1" | "off") => 1,
            _ => 4,
        },
    )
}

const ACTIVE: &str = "preview-studio-active";
const REQUEST: &str = "preview-studio-request";

/// **Whether the studio stands for this pass**, said by the host before the
/// pages run (and its last request cleared): a page that would hand its
/// lane over reads it through [`active`].
pub fn set_active(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(ACTIVE), on);
        d.remove::<Request>(egui::Id::new(REQUEST));
    });
}

/// Whether the host said the studio stands for this pass ([`set_active`]).
#[must_use]
pub fn active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(ACTIVE)))
        .unwrap_or(false)
}

/// A page's Mech for the studio, this pass.
pub fn submit(ctx: &egui::Context, request: Request) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(REQUEST), request));
}

/// The Mech a page submitted this pass, if one did.
#[must_use]
pub fn take(ctx: &egui::Context) -> Option<Request> {
    ctx.data(|d| d.get_temp::<Request>(egui::Id::new(REQUEST)))
}

/// **What a page hands the studio**: its Mech, built as the room builds it,
/// each section's wear, its lane in points (as the page reserves it, which
/// may run past the screen) at the display's `scale`, and its turn. The
/// Mechlab's lane also hands the section it has chosen (`selected`, marked
/// as the room marks it) and a click on its Mech this pass (`click`, points
/// on the screen), for the studio to read the section under it
/// ([`Studio::pick`]).
#[derive(Clone)]
pub struct Request {
    pub model: Arc<MechPreview>,
    pub wear: [u8; 8],
    pub rect: egui::Rect,
    pub scale: f32,
    pub turn: Turn,
    pub selected: Option<u8>,
    pub click: Option<egui::Pos2>,
}

/// **The preview's turn as the page last left it**, its clock's own state
/// (`bay_detail`'s `PreviewClock`, advanced to `time`): the studio turns it
/// on from there by the clock, as the page's next pass would.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    /// Radians, at `time`.
    pub angle: f64,
    /// Radians a second.
    pub speed: f64,
    pub paused: bool,
    /// The toolkit's time until which a drag or the stick holds it.
    pub hold_until: f64,
    /// The toolkit's time when the page gave it, and the instant it did.
    pub time: f64,
    pub at: std::time::Instant,
}

impl Turn {
    /// The angle at the toolkit's time `now`.
    #[must_use]
    pub fn angle_at(&self, now: f64) -> f64 {
        if self.paused {
            return self.angle;
        }
        (self.angle + (now - self.time.max(self.hold_until)).max(0.0) * self.speed)
            .rem_euclid(std::f64::consts::TAU)
    }

    /// The angle now.
    #[must_use]
    pub fn angle_now(&self) -> f64 {
        self.angle_at(self.time + self.at.elapsed().as_secs_f64())
    }
}

/// **Where the Mech stands and what lights it** for one frame of the
/// studio: its model-to-world pose, the camera and the frame's light, the
/// practical lights, and the post chain's effects (exposure, bloom
/// threshold and strength, fade).
pub struct Stage {
    pub pose: Mat4,
    pub camera: CameraLight,
    pub lights: Vec<[f32; 20]>,
    pub effects: [f32; 4],
}

/// The software preview's rig light `light` as the direction from the Mech
/// toward it, for a camera at -Y looking +Y with +Z up: azimuth 0 toward
/// the camera, positive to the viewer's right (+X), elevation up.
fn rig_direction(light: &crate::hangar::preview_light::Light) -> [f32; 3] {
    let (azimuth, elevation) = (light.azimuth.to_radians(), light.elevation.to_radians());
    let level = elevation.cos();
    [
        azimuth.sin() * level,
        -azimuth.cos() * level,
        elevation.sin(),
    ]
}

/// **One frame's stage.** `height` and `radius` are the model's (metres,
/// `shell_model::Model`), `remade` whether it is the remade one; `lane` the
/// page's lane in frame pixels `[x, y, width, height]` (unrounded, perhaps
/// running past the frame) and `visible` the part of it drawn (the
/// interface's rounded, clipped lane); `angle` the turn; `room` the bay's
/// light; `rig` the software preview's lights for [`Look::Rig`]; `sun` how
/// the bay's sun reaches the Mech under [`Look::Bay`]: shadowed, the sun's
/// shadow is the room's own projection (centred where the room centres it,
/// [`RoomLight::shadow_centre`]), so the room's casters fall as they fall
/// in the room.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn stage(
    look: Look,
    sun: Sun,
    height: f32,
    radius: f32,
    remade: bool,
    lane: [f32; 4],
    visible: [u32; 4],
    angle: f32,
    room: &RoomLight,
    rig: &crate::hangar::preview_light::Rig,
) -> Stage {
    use crate::shell_environment::{
        AUTHORED_BAY_HALL_STAND, AUTHORED_BAY_MECH_SCALE, AUTHORED_BAY_STANDS,
    };
    let stand = AUTHORED_BAY_STANDS[AUTHORED_BAY_HALL_STAND];
    let scale = AUTHORED_BAY_MECH_SCALE;
    // The hall stand faces -Y and its camera stands in front of it, so the
    // page's turn is the stand's (`shell_environment`'s close-up).
    let pose = stand.pose(scale, std::f32::consts::PI - angle);
    // The software preview's own framing (`MechPreview::build`,
    // `remade_soft`): back 2.4 heights (3.6 radii for a wide remade Mech),
    // the eye at 0.58 of the height, looking at its middle, 38 degrees.
    let tall = height.max(0.5);
    let back = if remade {
        (tall * 2.4).max(radius * 3.6)
    } else {
        tall * 2.4
    };
    let p = stand.position;
    let eye = [p[0], p[1] - scale * back, p[2] + scale * tall * 0.58];
    let target = [p[0], p[1], p[2] + scale * tall * 0.5];
    let vec = |v: [f32; 3]| Vec3::new(v[0], v[1], v[2]);
    let aspect = lane[2].max(1.0) / lane[3].max(1.0);
    let projection = gpu_projection(Mat4::perspective(38f32.to_radians(), aspect, 0.1, 200.0));
    // The part of the lane drawn, as clip space: the lane's projection
    // cropped and scaled to the visible rectangle.
    let v = visible.map(|x| x as f32);
    let crop = Mat4([
        lane[2] / v[2].max(1.0),
        0.,
        0.,
        (2. * (lane[0] - v[0]) + lane[2]) / v[2].max(1.0) - 1.,
        0.,
        lane[3] / v[3].max(1.0),
        0.,
        1. - (2. * (lane[1] - v[1]) + lane[3]) / v[3].max(1.0),
        0.,
        0.,
        1.,
        0.,
        0.,
        0.,
        0.,
        1.,
    ]);
    let view_projection = crop.multiply(projection).multiply(Mat4::look_at(
        vec(eye),
        vec(target),
        Vec3::new(0., 0., 1.),
    ));
    let shadow_at = |centre: [f32; 3], direction: [f32; 3]| {
        let point = [
            centre[0] - direction[0] * 50.,
            centre[1] - direction[1] * 50.,
            centre[2] - direction[2] * 50.,
        ];
        let up = if direction[2].abs() > 0.99 {
            Vec3::new(0., 1., 0.)
        } else {
            Vec3::new(0., 0., 1.)
        };
        gpu_projection(Mat4::orthographic(32., 32., 0.1, 150.)).multiply(Mat4::look_at(
            vec(point),
            vec(centre),
            up,
        ))
    };
    let shadow_of = |direction: [f32; 3]| shadow_at(target, direction);
    let effects = [
        room.lighting.exposure,
        room.lighting.bloom_threshold,
        room.lighting.bloom_strength,
        0.,
    ];
    match look {
        Look::Bay => {
            let direction = room.sun.unwrap_or([0., 0.6, -0.8]);
            let shadow_projection = match (sun, room.shadow_centre) {
                (Sun::Shadowed, Some(centre)) => shadow_at(centre, direction),
                _ => shadow_of(direction),
            };
            let mut lights = room.lights.clone();
            if sun == Sun::Off {
                // A packed light's `flags.x` marks the sun, `colour_energy.w`
                // its energy (`scene::Light::packed`).
                for light in lights.iter_mut().filter(|l| l[16] > 0.5) {
                    light[11] = 0.;
                }
            }
            Stage {
                pose,
                camera: CameraLight {
                    view_projection,
                    shadow_projection,
                    eye,
                    direction,
                    key: [0.; 3],
                    ambience: [0.; 4],
                    ambient: room
                        .lighting
                        .probe_mean
                        .map(|v| (v * 0.3).clamp(0.015, 0.35)),
                    fog_density: room.lighting.fog_density,
                    shadows: room.sun.is_some(),
                },
                lights,
                effects,
            }
        }
        Look::Rig => {
            // The key is the frame's own light, which casts the Mech's
            // shadow on itself; the fill and the rim stand far off as
            // point lights, so each falls on it as a parallel light, its
            // energy such that a face square to it takes its intensity in
            // diffuse light, as the software preview's face does.
            let toward_key = rig_direction(&rig.key);
            let extent = scale * tall.max(radius * 2.);
            let distance = extent * 60.;
            let reach = distance * 4.;
            let falloff = (1. - (distance * distance / (reach * reach)).powi(2)).powi(2)
                / (4. * std::f32::consts::PI * distance * distance);
            let lights = [rig.fill, rig.rim]
                .iter()
                .map(|light| {
                    let d = rig_direction(light);
                    crate::hardware::shell_world::scene::point_light(
                        [
                            target[0] + d[0] * distance,
                            target[1] + d[1] * distance,
                            target[2] + d[2] * distance,
                        ],
                        light.colour,
                        light.intensity * std::f32::consts::PI / falloff,
                        reach,
                    )
                })
                .collect();
            let direction = toward_key.map(|v| -v);
            Stage {
                pose,
                camera: CameraLight {
                    view_projection,
                    shadow_projection: shadow_of(direction),
                    eye,
                    direction,
                    key: rig.key.colour.map(|c| c * rig.key.intensity),
                    ambience: [0.; 4],
                    ambient: [rig.ambient; 3],
                    fog_density: 0.,
                    shadows: true,
                },
                lights,
                effects,
            }
        }
    }
}

/// The Mech bay's package, which holds its light and its casters.
fn bay_root() -> std::path::PathBuf {
    crate::bundled::SHELL_ROOMS.root().join("mechbay/runtime")
}

/// **The bay's light**, read once from its package and kept for the
/// process (a new device takes it again from here).
fn room_light() -> Result<&'static RoomLight, String> {
    static LIGHT: OnceLock<Result<RoomLight, String>> = OnceLock::new();
    LIGHT
        .get_or_init(|| {
            let root = bay_root();
            RoomLight::load(&root)
                .map_err(|e| format!("the Mech bay's light from {}: {e}", root.display()))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// **A click on the lane as a pixel of the studio's own targets**: `click`
/// in points on the screen at the display's `scale`, `lane` the part of the
/// lane drawn (frame pixels, `ui::UiPaint::studio_lane`), whose size the
/// studio's targets take. `None` off the lane.
#[must_use]
pub fn lane_pixel(click: egui::Pos2, scale: f32, lane: [u32; 4]) -> Option<(u32, u32)> {
    let x = click.x * scale - lane[0] as f32;
    let y = click.y * scale - lane[1] as f32;
    (x >= 0. && y >= 0. && x < lane[2] as f32 && y < lane[3] as f32).then_some((x as u32, y as u32))
}

/// **An instrument's own view of the studio's Mech** (`--selftest-preview-
/// studio-bay`): the camera and the Mech's pose a room drew it with, in
/// place of the studio's framing, so the two pictures meet pixel for pixel.
#[derive(Clone, Copy)]
pub struct View {
    pub view_projection: Mat4,
    pub eye: [f32; 3],
    pub pose: Mat4,
}

/// **The studio's state on the device**, and the page's last Mech.
#[derive(Default)]
pub struct Studio {
    world: Option<World>,
    model: Option<(Arc<MechPreview>, Model)>,
    request: Option<Request>,
    failed: Option<String>,
    look: Option<Look>,
    sun: Option<Sun>,
    view: Option<View>,
    /// A click the page handed over, waiting for the next draw to read the
    /// section under it (points on the screen).
    click: Option<egui::Pos2>,
    /// The section read in flight, for the Mech it was read on.
    pick: Option<(Arc<MechPreview>, Pick)>,
    /// The section a click read, for the host to hand the page
    /// ([`Self::take_picked`]), as the room's `picked`.
    picked: Option<u8>,
    /// Frames the studio has drawn, for the instruments.
    pub drawn: u64,
}

impl Studio {
    /// **Whether the studio stands**: the lever is on and it has not failed.
    /// A host with no device does not ask.
    #[must_use]
    pub fn available(&self) -> bool {
        wanted() && self.failed.is_none()
    }

    /// The look this studio draws under in place of [`look`]'s (the sheets').
    pub fn set_look(&mut self, look: Look) {
        self.look = Some(look);
    }

    /// The sun this studio draws under in place of [`sun`]'s (the sheets'
    /// and the instruments'). A new one takes effect on a new device state.
    pub fn set_sun(&mut self, sun: Sun) {
        if self.sun != Some(sun) {
            self.reset_device();
        }
        self.sun = Some(sun);
    }

    /// An instrument's view in place of the studio's framing ([`View`]).
    pub fn set_view(&mut self, view: Option<View>) {
        self.view = view;
    }

    /// An instrument's Mech in place of a page's ([`Self::after_ui`]).
    pub fn set_request(&mut self, request: Option<Request>) {
        self.request = request;
    }

    /// Why the studio stood down, where it did.
    #[must_use]
    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// **After the pages' pass**: the Mech a page submitted, or none. A
    /// click it carried waits for the next draw ([`Self::draw`]).
    pub fn after_ui(&mut self, ctx: &egui::Context) {
        self.request = take(ctx);
        if let Some(click) = self.request.as_mut().and_then(|r| r.click.take()) {
            self.click = Some(click);
        }
    }

    /// **Read the section at `x`, `y` of the lane** (lane pixels: the
    /// studio's targets are at the lane's size) from the picture last
    /// drawn, without waiting: the answer comes by a later draw, to
    /// [`Self::take_picked`]. Answers whether the read was asked.
    pub fn pick(&mut self, h: &Hardware, x: u32, y: u32) -> bool {
        let (Some(world), Some((model, _))) = (self.world.as_ref(), self.model.as_ref()) else {
            return false;
        };
        let Some(pick) = world.pick(h, x, y) else {
            return false;
        };
        self.pick = Some((model.clone(), pick));
        true
    }

    /// The section a click read, once: for the page to choose, as a click
    /// on the room's Mech chooses it.
    pub fn take_picked(&mut self) -> Option<u8> {
        self.picked.take()
    }

    /// A read in flight, answered: kept where it was read on the Mech still
    /// shown, a miss (no section there) kept as nothing.
    fn poll(&mut self, h: &Hardware) {
        let Some((model, pick)) = &self.pick else {
            return;
        };
        let Some(result) = pick.poll(h) else {
            return;
        };
        if self
            .model
            .as_ref()
            .is_some_and(|(m, _)| Arc::ptr_eq(m, model))
            && let Some(section) = result
        {
            self.picked = Some(section);
        }
        self.pick = None;
    }

    /// The page's Mech, as it last submitted it.
    #[must_use]
    pub fn request(&self) -> Option<&Request> {
        self.request.as_ref()
    }

    /// Whether the Mech is turning, or a click waits to be read, so the
    /// host wants frames.
    #[must_use]
    pub fn turning(&self) -> bool {
        self.request.as_ref().is_some_and(|r| !r.turn.paused)
            || self.click.is_some()
            || self.pick.is_some()
    }

    /// **The device went**: everything held on it is let go, to be made
    /// again on the next device.
    pub fn reset_device(&mut self) {
        self.world = None;
        self.model = None;
        self.pick = None;
        self.click = None;
    }

    /// The studio's picking target as it stands (its picture's pixels,
    /// [`Self::picture`]), for the tests and the instruments.
    pub fn read_ids(&self, h: &Hardware) -> Option<Vec<u32>> {
        self.world.as_ref().and_then(|w| w.read_ids(h).ok())
    }

    /// The size of the studio's picture now (the lane's at a render scale
    /// of 1), or none before it drew.
    #[must_use]
    pub fn picture(&self) -> Option<(u32, u32)> {
        self.world.as_ref().map(World::studio_picture)
    }

    /// The studio's device memory, bytes (its targets and shadow map).
    #[must_use]
    pub fn device_bytes(&self) -> u64 {
        self.world.as_ref().map_or(0, World::studio_bytes)
    }

    /// **The page's Mech drawn into `lane`** (`ui::UiPaint::studio_lane`,
    /// frame pixels) over `underlay` (`ui::UiPaint::paint_underlay`, held at
    /// `revision`), between the frame's boundary and the interface's layer.
    /// Answers whether it drew; a failure is said once, stands the studio
    /// down for the process and lets its device state go.
    pub fn draw(
        &mut self,
        h: &mut Hardware,
        lane: [u32; 4],
        underlay: &Framebuffer,
        revision: u64,
    ) -> bool {
        let Some(request) = self.request.clone() else {
            return false;
        };
        self.poll(h);
        match self.try_draw(h, &request, lane, underlay, revision) {
            Ok(()) => {
                self.drawn += 1;
                // A click waiting is read off the picture just drawn, once
                // the last read is in.
                if self.pick.is_none()
                    && let Some(click) = self.click.take()
                    && let Some((x, y)) = lane_pixel(click, request.scale, lane)
                {
                    self.pick(h, x, y);
                }
                true
            }
            // **A device already lost** fails whatever is asked of it: that is
            // the loss, which the host recovers from, not the studio's own
            // failure. Its state goes, and a reopened device makes it again.
            Err(error) if h.lost().is_some() => {
                eprintln!("preview studio: {error} on a lost device; made again on the next");
                self.reset_device();
                false
            }
            Err(error) => {
                eprintln!(
                    "preview studio: {error}; the pages draw their software preview ({LEVER}=off is the same)"
                );
                self.failed = Some(error);
                self.reset_device();
                false
            }
        }
    }

    fn try_draw(
        &mut self,
        h: &mut Hardware,
        request: &Request,
        lane: [u32; 4],
        underlay: &Framebuffer,
        revision: u64,
    ) -> Result<(), String> {
        let room = room_light()?;
        let look = self.look.unwrap_or_else(look);
        let sun = self.sun.unwrap_or_else(sun);
        if self.world.is_none() {
            let mut world = World::studio(h, samples(), (lane[2], lane[3]))?;
            world.set_probe(h, &room.probe)?;
            world.post.set_lut(h, &room.lut)?;
            if look == Look::Bay && sun == Sun::Shadowed {
                // The room's own casters, once a device: geometry alone,
                // each under a texel of white, posed as the room poses it.
                let mut casters = Vec::new();
                for (mesh, matrix) in
                    crate::hardware::shell_world::scene::room_casters(&bay_root())?
                {
                    let caster = world.upload(h, &mesh, None)?;
                    caster.pose(
                        h,
                        crate::hardware::shell_world::scene::row_matrix(matrix),
                        None,
                    )?;
                    casters.push(caster);
                }
                world.set_room_casters(h, casters);
            }
            self.world = Some(world);
            self.model = None;
        }
        let Some(world) = self.world.as_mut() else {
            return Err("no world".into());
        };
        if !self
            .model
            .as_ref()
            .is_some_and(|(m, _)| Arc::ptr_eq(m, &request.model))
        {
            // Its sections tagged, as the room's Mech is: the wear is drawn
            // by section, the Mechlab's chosen one marked and a click read.
            self.model = Some((
                request.model.clone(),
                Model::upload(world, h, &request.model, true)?,
            ));
        }
        let Some((_, model)) = self.model.as_ref() else {
            return Err("no Mech".into());
        };
        let rig = crate::hangar::preview_light::Rig::chosen()
            .unwrap_or(crate::hangar::preview_light::DEFAULT);
        let s = request.scale;
        let mut stage = stage(
            look,
            sun,
            model.height,
            model.radius,
            request.model.remade().is_some(),
            [
                request.rect.min.x * s,
                request.rect.min.y * s,
                request.rect.width() * s,
                request.rect.height() * s,
            ],
            lane,
            request.turn.angle_now() as f32,
            room,
            &rig,
        );
        if let Some(view) = self.view {
            stage.pose = view.pose;
            stage.camera.view_projection = view.view_projection;
            stage.camera.eye = view.eye;
        }
        // The Mechlab's chosen section marked as the room marks it.
        let selected = request.selected.filter(|s| *s < 8);
        for mesh in &model.meshes {
            mesh.pose(h, stage.pose, selected)?;
            mesh.wear(h, request.wear);
        }
        world.set_lights(h, &stage.lights)?;
        world.post.effects = stage.effects;
        world.set_underlay(
            h,
            (underlay.width, underlay.height),
            underlay.colour.as_flattened(),
            revision,
        );
        world.timed_split = [0, model.meshes.len()];
        let meshes: Vec<_> = model.meshes.iter().collect();
        world.render_studio(h, &meshes, &stage.camera, lane)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **On unless its lever says off** (the owner's "On by default now",
    /// 20 December 2026): unset, the studio stands wherever there is a
    /// device; `off` is the software preview, the no-device fallback. The
    /// look is `bay` unless the lever says `rig`; the sun is open unless it
    /// says `shadowed`, and no lever's word turns it off (the instruments'
    /// control alone).
    #[test]
    fn the_studio_is_on_unless_its_lever_says_off() {
        assert!(wanted_of(None));
        assert!(wanted_of(Some("")));
        assert!(wanted_of(Some("on")));
        assert!(wanted_of(Some(" ON ")));
        assert!(wanted_of(Some("1")));
        assert!(wanted_of(Some("yes")));
        assert!(!wanted_of(Some("off")));
        assert!(!wanted_of(Some(" OFF ")));
        assert!(!wanted_of(Some("0")));
        assert!(!wanted_of(Some("none")));
        assert_eq!(look_of(None), Look::Bay);
        assert_eq!(look_of(Some("Bay")), Look::Bay);
        assert_eq!(look_of(Some("other")), Look::Bay);
        assert_eq!(look_of(Some("rig")), Look::Rig);
        assert_eq!(look_of(Some(" RIG ")), Look::Rig);
        assert_eq!(sun_of(None), Sun::Open);
        assert_eq!(sun_of(Some("open")), Sun::Open);
        assert_eq!(sun_of(Some("off")), Sun::Open);
        assert_eq!(sun_of(Some("shadowed")), Sun::Shadowed);
        assert_eq!(sun_of(Some(" Shadowed ")), Sun::Shadowed);
    }

    /// **The studio stands only on a device**: with none (none opened, or
    /// none after a loss) the pages draw the software preview; with one,
    /// the studio stands unless the lever is off or it stood down.
    #[test]
    fn the_studio_stands_only_on_a_device() {
        let mut studio = Studio::default();
        assert!(!stands(false, &studio), "no device, no studio");
        assert_eq!(stands(true, &studio), wanted());
        studio.failed = Some("its world would not build".into());
        assert!(!stands(true, &studio), "a studio that stood down");
        assert!(!stands(false, &studio));
    }

    /// The studio turns as the page's clock would: held until a drag's
    /// hold ends, still when paused, at the clock's speed after.
    #[test]
    fn the_studio_turns_as_the_pages_clock_would() {
        let turn = Turn {
            angle: 1.0,
            speed: 0.224,
            paused: false,
            hold_until: 11.0,
            time: 10.0,
            at: std::time::Instant::now(),
        };
        assert!(
            (turn.angle_at(10.5) - 1.0).abs() < 1e-12,
            "held by the drag"
        );
        assert!((turn.angle_at(13.0) - (1.0 + 2.0 * 0.224)).abs() < 1e-12);
        let paused = Turn {
            paused: true,
            ..turn
        };
        assert_eq!(paused.angle_at(100.0), 1.0);
        let wraps = Turn {
            angle: 6.2,
            hold_until: 0.0,
            ..turn
        };
        assert!(wraps.angle_at(11.0) < 1.0, "the turn wraps");
    }

    /// **A click is read at the lane's own pixel**: the studio's targets
    /// are at the lane's size, so a click in points on the screen is its
    /// frame pixel less the lane's corner; one off the lane reads nothing.
    #[test]
    fn a_click_is_read_at_the_lanes_own_pixel() {
        let lane = [624, 96, 672, 880];
        assert_eq!(lane_pixel(egui::pos2(624.0, 96.0), 1.0, lane), Some((0, 0)));
        assert_eq!(
            lane_pixel(egui::pos2(960.0, 536.0), 1.0, lane),
            Some((336, 440))
        );
        // At 1440 lines the toolkit's points are 4/3 of a pixel.
        let wide = [832, 128, 896, 1173];
        assert_eq!(
            lane_pixel(egui::pos2(960.0, 536.0), 4.0 / 3.0, wide),
            Some((448, 586))
        );
        assert_eq!(lane_pixel(egui::pos2(623.0, 300.0), 1.0, lane), None);
        assert_eq!(lane_pixel(egui::pos2(1296.0, 300.0), 1.0, lane), None);
        assert_eq!(lane_pixel(egui::pos2(700.0, 976.0), 1.0, lane), None);
    }

    /// **A lost device lets the studio's device state go and keeps the
    /// studio standing**, so a reopened device makes it again; a failure
    /// stands it down for the process, so the pages draw their software
    /// preview. With no page's Mech it draws nothing and wants no frames.
    #[test]
    fn a_lost_device_keeps_the_studio_and_a_failure_stands_it_down() {
        let mut studio = Studio::default();
        assert!(studio.request().is_none() && !studio.turning());
        assert_eq!(studio.device_bytes(), 0);
        studio.reset_device();
        assert_eq!(studio.failed(), None, "a lost device is not a failure");
        // On by default (the lever unset in the tests' environment).
        assert_eq!(studio.available(), wanted());
        studio.failed = Some("the bay's light would not load".into());
        assert!(!studio.available());
    }

    fn room() -> RoomLight {
        // A practical, then the sun (`flags.x` 1, its energy 2).
        let mut sun = [0.; 20];
        sun[4..7].copy_from_slice(&[0.19, 0.74, -0.64]);
        sun[11] = 2.;
        sun[16] = 1.;
        RoomLight {
            lights: vec![[0.5; 20], sun],
            sun: Some([0.19, 0.74, -0.64]),
            shadow_centre: Some([2., 18., 6.3]),
            lighting: crate::hardware::shell_world::scene::Lighting {
                probe_mean: [0.1, 0.05, 0.04],
                probe: String::new(),
                look: String::new(),
                bloom_threshold: 0.65,
                bloom_strength: 0.14,
                fog_density: 0.007,
                exposure: 0.,
            },
            lut: image::RgbaImage::new(1, 1),
            probe: Vec::new(),
        }
    }

    /// A point of the Mech's model space, through the stage's pose and
    /// camera, as lane pixels.
    fn on_lane(stage: &Stage, point: [f32; 3], lane: [f32; 4]) -> [f32; 2] {
        let world = stage
            .pose
            .transform_point(Vec3::new(point[0], point[1], point[2]));
        let m = stage.camera.view_projection.0;
        let clip: [f32; 4] = std::array::from_fn(|r| {
            m[r * 4] * world[0] + m[r * 4 + 1] * world[1] + m[r * 4 + 2] * world[2] + m[r * 4 + 3]
        });
        let (x, y) = (clip[0] / clip[3], clip[1] / clip[3]);
        [
            lane[0] + (x + 1.) * 0.5 * lane[2],
            lane[1] + (1. - y) * 0.5 * lane[3],
        ]
    }

    /// **Framed as the software preview frames it**: the Mech's middle at
    /// the lane's middle, its height at the software camera's share of the
    /// lane, the same at every turn and under both looks; the front faces
    /// the camera at the page's first turn (pi); a lane cut by the frame
    /// draws the same Mech in its visible part.
    #[test]
    fn the_studio_frames_the_mech_as_the_software_preview_does() {
        let (tall, radius) = (12.0, 4.0);
        let lane = [100.0, 50.0, 900.0, 900.0];
        let whole = [100, 50, 900, 900];
        let rig = crate::hangar::preview_light::DEFAULT;
        for look in [Look::Rig, Look::Bay] {
            for angle in [0.0f32, 1.0, std::f32::consts::PI] {
                let stage = stage(
                    look,
                    Sun::Open,
                    tall,
                    radius,
                    false,
                    lane,
                    whole,
                    angle,
                    &room(),
                    &rig,
                );
                let middle = on_lane(&stage, [0., 0., tall * 0.5], lane);
                assert!(
                    (middle[0] - 550.).abs() < 0.5,
                    "{look:?} {angle}: {middle:?}"
                );
                assert!(
                    (middle[1] - 500.).abs() < 0.5,
                    "{look:?} {angle}: {middle:?}"
                );
                let foot = on_lane(&stage, [0., 0., 0.], lane);
                let head = on_lane(&stage, [0., 0., tall], lane);
                // The software camera: 38 degrees, 2.4 heights back from a
                // point 0.08 heights below the eye: the height spans 0.604
                // of the lane's.
                let share = (foot[1] - head[1]) / lane[3];
                assert!((share - 0.604).abs() < 0.005, "{look:?} {angle}: {share}");
            }
            // At pi the Mech's front (+Y in its model) is nearer the eye.
            let stage = stage(
                look,
                Sun::Open,
                tall,
                radius,
                false,
                lane,
                whole,
                std::f32::consts::PI,
                &room(),
                &rig,
            );
            let front = stage.pose.transform_point(Vec3::new(0., 1., 6.));
            let back = stage.pose.transform_point(Vec3::new(0., -1., 6.));
            let eye = stage.camera.eye;
            let d = |p: [f32; 3]| (0..3).map(|i| (p[i] - eye[i]).powi(2)).sum::<f32>();
            assert!(d([front[0], front[1], front[2]]) < d([back[0], back[1], back[2]]));
        }
        // Half the lane off the frame's left: the visible half shows the
        // same points where they were.
        let cut = [-450.0, 50.0, 900.0, 900.0];
        let shown = [0, 50, 450, 900];
        let full = stage(
            Look::Rig,
            Sun::Open,
            tall,
            radius,
            false,
            cut,
            [0, 50, 900, 900],
            0.3,
            &room(),
            &rig,
        );
        let part = stage(
            Look::Rig,
            Sun::Open,
            tall,
            radius,
            false,
            cut,
            shown,
            0.3,
            &room(),
            &rig,
        );
        let point = [1.0, 0.5, 9.0];
        let a = on_lane(&full, point, [0.0, 50.0, 900.0, 900.0]);
        let b = on_lane(&part, point, [0.0, 50.0, 450.0, 900.0]);
        // `full` draws [0, 900) of the frame, `part` only [0, 450): the
        // point lands on the same pixel of the frame in both.
        assert!(
            (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01,
            "{a:?} {b:?}"
        );
    }

    /// **The rig look lights as the software preview's rig**: the key from
    /// the viewer's upper left in front, the fill on the right, the rim
    /// behind; the fill's diffuse on a face square to it is its intensity.
    /// The bay's look is the room's lights, its sun and its fog.
    #[test]
    fn the_looks_take_the_rig_or_the_bays_light() {
        let rig = crate::hangar::preview_light::DEFAULT;
        let lane = [0.0, 0.0, 800.0, 800.0];
        let s = stage(
            Look::Rig,
            Sun::Open,
            10.,
            3.,
            false,
            lane,
            [0, 0, 800, 800],
            0.5,
            &room(),
            &rig,
        );
        let towards_key = s.camera.direction.map(|v| -v);
        assert!(towards_key[0] < -0.3 && towards_key[1] < -0.3 && towards_key[2] > 0.3);
        assert_eq!(s.camera.key, rig.key.colour.map(|c| c * rig.key.intensity));
        assert_eq!(s.camera.ambient, [rig.ambient; 3]);
        assert_eq!(s.camera.fog_density, 0.);
        assert_eq!(s.lights.len(), 2);
        let centre = [2., 18. - 0., 0.68 * 5.];
        let (fill, rim) = (&s.lights[0], &s.lights[1]);
        assert!(fill[0] > centre[0] + 100., "the fill is on the right");
        assert!(rim[1] > centre[1] + 100., "the rim is behind");
        // The shader's diffuse from a point light: energy x falloff / pi.
        let d2 = (0..3).map(|i| (fill[i] - centre[i]).powi(2)).sum::<f32>();
        let r = fill[3];
        let falloff =
            (1. - (d2 / (r * r)).powi(2)).max(0.).powi(2) / (4. * std::f32::consts::PI * d2);
        let diffuse = fill[11] * falloff / std::f32::consts::PI;
        assert!(
            (diffuse - rig.fill.intensity).abs() < 0.03 * rig.fill.intensity,
            "{diffuse}"
        );
        let bay = |sun| {
            stage(
                Look::Bay,
                sun,
                10.,
                3.,
                false,
                lane,
                [0, 0, 800, 800],
                0.5,
                &room(),
                &rig,
            )
        };
        let b = bay(Sun::Open);
        assert_eq!(b.lights, room().lights);
        assert_eq!(b.camera.key, [0.; 3]);
        assert_eq!(b.camera.fog_density, 0.007);
        assert_eq!(b.camera.direction, [0.19, 0.74, -0.64]);
        assert!(b.camera.shadows);
        assert_eq!(b.effects, [0., 0.65, 0.14, 0.]);
        // **Shadowed, the sun's shadow is the room's**: centred where the
        // room centres it (its preview camera's target), so the room's
        // casters fall on the Mech as in the room; the lights the same.
        let shadowed = bay(Sun::Shadowed);
        assert_eq!(shadowed.lights, room().lights);
        assert!(shadowed.camera.shadows);
        let to_shadow = |s: &Stage, p: [f32; 3]| {
            let m = s.camera.shadow_projection.0;
            let clip: [f32; 4] = std::array::from_fn(|r| {
                m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3]
            });
            [clip[0] / clip[3], clip[1] / clip[3]]
        };
        let centre = to_shadow(&shadowed, [2., 18., 6.3]);
        assert!(
            centre[0].abs() < 1e-4 && centre[1].abs() < 1e-4,
            "the room's centre is the shadow's middle: {centre:?}"
        );
        let open_centre = to_shadow(&b, [2., 18., 6.3]);
        assert!(
            open_centre[0].abs() > 1e-3 || open_centre[1].abs() > 1e-3,
            "the open sun's shadow is the studio's own, about the Mech: {open_centre:?}"
        );
        // **The control, off**: the sun gives nothing, the rest as it was.
        let off = bay(Sun::Off);
        assert_eq!(off.lights[0], room().lights[0]);
        assert_eq!(off.lights[1][11], 0., "the sun still shines");
        assert_eq!(off.lights[1][..11], room().lights[1][..11]);
    }
}
