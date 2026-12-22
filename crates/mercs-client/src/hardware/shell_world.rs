//! Opt-in authored shell renderer: persistent indexed geometry and GPU transforms,
//! clipping, lighting, hard shadows and depth-correct anatomical picking.
//! No mission submission/device laws are changed. SWM1 is a bounded prototype
//! cache accompanied by a versioned material/action manifest; not a general glTF loader.
#![allow(dead_code)]
use super::gpu_timer::Part;
use super::{Hardware, Pass, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::math::Mat4;
use wgpu::util::DeviceExt;
#[path = "shell_post.rs"]
pub mod post;
#[path = "shell_scene.rs"]
pub mod scene;
#[path = "shell_textures.rs"]
pub mod textures;

/// The display's backing scale, as the window last reported it, in `f32` bits.
static DISPLAY_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);

/// Record the window's scale factor, for [`render_scale`]'s default.
pub fn set_display_scale(factor: f64) {
    if factor.is_finite() && factor > 0. {
        DISPLAY_SCALE.store(
            (factor as f32).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

/// The room's render scale on Android by default, and on a card that cannot
/// hold a room at the frame's size ([`render_scale`]).
pub const REDUCED_SCALE: f32 = 0.67;

/// **Whether this card was too slow for a room at the frame's size**
/// ([`RoomPace`]): for the rest of the run, so that no room changes twice.
static REDUCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// **A room's pace at the frame's size** (Windows and Linux; the owner's word,
/// 2026-12-23): the GPU's time for its frames, once its first second is over.
/// A GTX 960 takes 40 ms for one at 1920 x 1080 and 20 at [`REDUCED_SCALE`],
/// FSR's one pass included. A card that holds 60 frames a second at the whole
/// draws rooms there, as they were approved.
#[derive(Default)]
struct RoomPace {
    started: Option<std::time::Instant>,
    over: usize,
    timed: usize,
}

/// Whether a room's size follows the card here ([`RoomPace`]).
const fn judged_platform() -> bool {
    cfg!(any(target_os = "windows", target_os = "linux"))
}

impl RoomPace {
    /// The GPU's time for a frame at 60 a second, milliseconds.
    const BUDGET: f64 = 1000. / 60.;
    /// A room's first frames upload and settle: not judged.
    const GRACE: std::time::Duration = std::time::Duration::from_secs(1);
    /// The timed frames it judges by.
    const FRAMES: usize = 24;
    /// The share of them that must be over.
    const SHARE: f64 = 0.75;

    /// Frames of `busy` ms, `after` the room's first: `true` once they say
    /// the card is too slow. Judged by [`Self::FRAMES`] at a time.
    fn observe(&mut self, after: std::time::Duration, busy: &[f64]) -> bool {
        if after < Self::GRACE {
            return false;
        }
        for ms in busy {
            self.timed += 1;
            self.over += usize::from(*ms > Self::BUDGET);
            if self.timed == Self::FRAMES {
                if self.over as f64 >= Self::SHARE * Self::FRAMES as f64 {
                    return true;
                }
                (self.timed, self.over) = (0, 0);
            }
        }
        false
    }
}

/// **The share of the frame's width and height the room is rendered at.**
///
/// The room's fragment work — PBR, shadow and probe samples, the practical
/// loop, a half-float target and an ID target — is paid per pixel, and on a
/// 2x Retina window that is four pixels per point. An M2 measured the MechBay
/// at 48 ms of GPU time at 3840x2160 and about 14 ms at 1920x1080. So on macOS
/// the room renders one pixel per point, `1 / scale factor`, and the display
/// pass scales it to the frame; the UI layer stays at full resolution, so text
/// is as sharp as before. **On Android it is [`REDUCED_SCALE`]** (the owner's
/// word, 2026-11-29): the rooms were bound by their pixels on the phone (the
/// starport 40 fps at 2772x1272, 70 at 0.67), and at the shell's 30 frames a
/// second 0.67 ran the SoC at 52 C against 67 at full size; FSR's one pass
/// brings the room to the frame (`shell_post`'s `MERCS_SHELL_FSR`).
/// Elsewhere it is 1, the behaviour the rooms were approved at, until a card
/// proves too slow for that ([`RoomPace`]); then [`REDUCED_SCALE`] there too.
/// `MERCS_SHELL_RENDER_SCALE=<0.25..2>` overrides them all.
///
/// **2 is supersampling** (2026-09-24): every screen pixel is four fully
/// shaded room pixels, averaged by the display pass weighted toward the dark
/// (`shell_post.wgsl`'s `room`). It is what smooths a highlight on geometry
/// thinner than a pixel, which MSAA and specular anti-aliasing cannot,
/// because both still shade once a pixel. It costs about four times the
/// room's shading. A scale between 1 and 2 is taken as 2, the one ratio at
/// which each screen pixel covers whole room pixels.
pub fn render_scale() -> f32 {
    static OVERRIDE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    if let Some(scale) = *OVERRIDE
        .get_or_init(|| scale_from(std::env::var("MERCS_SHELL_RENDER_SCALE").ok().as_deref()))
    {
        return scale;
    }
    if cfg!(target_os = "macos") {
        let display = f32::from_bits(DISPLAY_SCALE.load(std::sync::atomic::Ordering::Relaxed));
        (1. / display).clamp(0.25, 1.)
    } else if cfg!(target_os = "android") || REDUCED.load(std::sync::atomic::Ordering::Relaxed) {
        REDUCED_SCALE
    } else {
        1.
    }
}

/// **The rooms' anti-aliasing**, `MERCS_SHELL_AA`.
///
/// **Temporal, by the owner's choice of 2026-09-24**, after he flew it
/// against 4x MSAA: it resolves highlights and cables thinner than a pixel,
/// which MSAA leaves dotted, and it costs less, which matters because the
/// rooms are to run well on older, mid-range and onboard graphics. See
/// `shell_taa.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiAliasing {
    /// The default, or `taa`.
    Temporal,
    /// `msaa`: 4x MSAA, the rooms' anti-aliasing before TAA, its sample
    /// count still `MERCS_SHELL_MSAA`'s.
    Multisampled,
    /// `off`, `0` or `none`.
    Off,
}

fn anti_aliasing_from(value: Option<&str>) -> AntiAliasing {
    match value {
        Some("msaa") => AntiAliasing::Multisampled,
        Some("off" | "0" | "none") => AntiAliasing::Off,
        _ => AntiAliasing::Temporal,
    }
}

/// The rooms' anti-aliasing for this run. See [`AntiAliasing`].
pub fn anti_aliasing() -> AntiAliasing {
    static MODE: std::sync::OnceLock<AntiAliasing> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| anti_aliasing_from(std::env::var("MERCS_SHELL_AA").ok().as_deref()))
}

/// **The room's multisampling**: 4x under `MERCS_SHELL_AA=msaa`, unless
/// `MERCS_SHELL_MSAA` is `off`, `0`, `1` or `none`; one sample otherwise.
///
/// MSAA smooths every geometry edge, the hanging cables included. Four
/// samples of `Rgba16Float` and `Depth32Float` are guaranteed by WebGPU, so no
/// adapter is asked.
pub fn msaa_samples() -> u32 {
    static SAMPLES: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *SAMPLES.get_or_init(|| {
        if anti_aliasing() == AntiAliasing::Multisampled {
            samples_from(std::env::var("MERCS_SHELL_MSAA").ok().as_deref())
        } else {
            1
        }
    })
}

fn samples_from(value: Option<&str>) -> u32 {
    if matches!(value, Some("off" | "0" | "1" | "none")) {
        1
    } else {
        4
    }
}

/// Whether the rooms use temporal anti-aliasing. See [`AntiAliasing`].
pub fn temporal() -> bool {
    anti_aliasing() == AntiAliasing::Temporal
}

/// The jitter's eight positions, in texels from the pixel's centre: the
/// Halton sequence in bases 2 and 3, the usual choice for TAA.
fn jitter(frame: u32) -> [f32; 2] {
    let halton = |mut i: u32, base: u32| {
        let (mut f, mut r) = (1., 0.);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    };
    let i = frame % 8 + 1;
    [halton(i, 2) - 0.5, halton(i, 3) - 0.5]
}

/// A 4x4 matrix's inverse, row-major as [`Mat4`], by cofactors in f64, or
/// `None` if it has none.
fn inverse(m: Mat4) -> Option<Mat4> {
    let a: [f64; 16] = std::array::from_fn(|i| f64::from(m.0[i]));
    let mut inv = [0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15]
        + a[9] * a[7] * a[14]
        + a[13] * a[6] * a[11]
        - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15]
        - a[8] * a[7] * a[14]
        - a[12] * a[6] * a[11]
        + a[12] * a[7] * a[10];
    inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15]
        + a[8] * a[7] * a[13]
        + a[12] * a[5] * a[11]
        - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14]
        - a[8] * a[6] * a[13]
        - a[12] * a[5] * a[10]
        + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15]
        - a[9] * a[3] * a[14]
        - a[13] * a[2] * a[11]
        + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15]
        + a[8] * a[3] * a[14]
        + a[12] * a[2] * a[11]
        - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15]
        - a[8] * a[3] * a[13]
        - a[12] * a[1] * a[11]
        + a[12] * a[3] * a[9];
    inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14]
        + a[8] * a[2] * a[13]
        + a[12] * a[1] * a[10]
        - a[12] * a[2] * a[9];
    inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15]
        + a[5] * a[3] * a[14]
        + a[13] * a[2] * a[7]
        - a[13] * a[3] * a[6];
    inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15]
        - a[4] * a[3] * a[14]
        - a[12] * a[2] * a[7]
        + a[12] * a[3] * a[6];
    inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15]
        + a[4] * a[3] * a[13]
        + a[12] * a[1] * a[7]
        - a[12] * a[3] * a[5];
    inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14]
        - a[4] * a[2] * a[13]
        - a[12] * a[1] * a[6]
        + a[12] * a[2] * a[5];
    inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11]
        - a[5] * a[3] * a[10]
        - a[9] * a[2] * a[7]
        + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11]
        + a[4] * a[3] * a[10]
        + a[8] * a[2] * a[7]
        - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11]
        - a[4] * a[3] * a[9]
        - a[8] * a[1] * a[7]
        + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10]
        + a[4] * a[2] * a[9]
        + a[8] * a[1] * a[6]
        - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det.abs() < 1e-18 || !det.is_finite() {
        return None;
    }
    Some(Mat4(std::array::from_fn(|i| (inv[i] / det) as f32)))
}

/// `MERCS_SHELL_RENDER_SCALE`, read: 0.25 to 1 as given, anything above 1
/// up to 2 taken as 2, and nothing else.
fn scale_from(value: Option<&str>) -> Option<f32> {
    let scale = value?.trim().parse::<f32>().ok()?;
    if (0.25..=1.).contains(&scale) {
        Some(scale)
    } else if scale > 1. && scale <= 2. {
        Some(2.)
    } else {
        None
    }
}

/// **The preview studio's render scale** (ADR 0310): the share of its
/// lane's width and height the studio draws its Mech at, by the rooms' own
/// rule where that rule was made for the device's pixels. **On Android it is
/// [`REDUCED_SCALE`]**, as the rooms' (the phone was bound by its pixels and
/// its heat, the owner's word of 2026-11-29), the placing pass reading the
/// smaller picture bilinearly across the lane; `MERCS_SHELL_RENDER_SCALE`
/// overrides it as it overrides the rooms'. Elsewhere 1: the lane's own
/// pixels. Never above 1, the studio's own 4x multisampling being its
/// anti-aliasing; and not the rooms' macOS rule, which holds a room to one
/// pixel a point and would halve a Retina lane the owner has not seen.
pub fn studio_scale() -> f32 {
    static SCALE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        studio_scale_of(
            scale_from(std::env::var("MERCS_SHELL_RENDER_SCALE").ok().as_deref()),
            cfg!(target_os = "android"),
        )
    })
}

fn studio_scale_of(over: Option<f32>, android: bool) -> f32 {
    over.unwrap_or(if android { REDUCED_SCALE } else { 1. })
        .clamp(0.25, 1.)
}

/// **A studio's picture size for a lane of `lane` pixels** at `scale`
/// ([`studio_scale`]): the lane's own at 1, never below a pixel.
#[must_use]
pub fn studio_target(lane: (u32, u32), scale: f32) -> (u32, u32) {
    if scale >= 1. {
        return (lane.0.max(1), lane.1.max(1));
    }
    (
        ((lane.0 as f32 * scale).round() as u32).max(1),
        ((lane.1 as f32 * scale).round() as u32).max(1),
    )
}

/// The room's render size for this device's frame. See [`render_scale`].
/// Supersampled, it is held to the device's largest texture, falling back to
/// the frame's own size past it.
pub fn render_size(h: &Hardware) -> (u32, u32) {
    let (w, height) = h.size();
    let most = h.gpu.device.limits().max_texture_dimension_2d;
    let scale = match render_scale() {
        s if s > 1. && (w as f32 * s > most as f32 || height as f32 * s > most as f32) => 1.,
        s => s,
    };
    (
        ((w as f32 * scale).round() as u32).max(1),
        ((height as f32 * scale).round() as u32).max(1),
    )
}

fn report_render_size(internal: (u32, u32), frame: (u32, u32)) {
    println!(
        "shell: the room renders at {}x{} for a {}x{} frame (MERCS_SHELL_RENDER_SCALE overrides), anti-aliasing {:?}, {}x multisampled (MERCS_SHELL_AA, MERCS_SHELL_MSAA)",
        internal.0,
        internal.1,
        frame.0,
        frame.1,
        anti_aliasing(),
        msaa_samples()
    );
}

const STRIDE: u64 = 52;
const MAX_VERTICES: usize = 2_000_000;
const MAX_INDICES: usize = 6_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB multiplier and emission strength (not alpha).
    pub colour: [f32; 4],
    pub uv: [f32; 2],
    /// 0..7 anatomy, 255 scenery/unselectable geometry, and 254 a hanging
    /// cable the shader sways (`crate::shell_ambience::CABLE_SECTION`).
    pub section: u32,
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[..4] != b"SWM1" {
            return Err("invalid SWM1 header".into());
        }
        let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let nv = word(4) as usize;
        let ni = word(8) as usize;
        if nv == 0 || nv > MAX_VERTICES || ni == 0 || ni > MAX_INDICES || ni % 3 != 0 {
            return Err("invalid SWM1 counts".into());
        }
        if bytes.len() != 12 + nv * STRIDE as usize + ni * 4 {
            return Err("invalid SWM1 length".into());
        }
        let mut vertices = Vec::with_capacity(nv);
        for i in 0..nv {
            let at = 12 + i * STRIDE as usize;
            let a: [f32; 12] = std::array::from_fn(|j| f32::from_bits(word(at + j * 4)));
            vertices.push(Vertex {
                position: [a[0], a[1], a[2]],
                normal: [a[3], a[4], a[5]],
                colour: [a[6], a[7], a[8], a[9]],
                uv: [a[10], a[11]],
                section: word(at + 48),
            });
        }
        let start = 12 + nv * STRIDE as usize;
        let indices = (0..ni).map(|i| word(start + i * 4)).collect();
        let mesh = Self { vertices, indices };
        mesh.validate()?;
        Ok(mesh)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.vertices.is_empty()
            || self.vertices.len() > MAX_VERTICES
            || self.indices.is_empty()
            || self.indices.len() > MAX_INDICES
            || self.indices.len() % 3 != 0
        {
            return Err("invalid mesh counts".into());
        }
        for v in &self.vertices {
            if v.position
                .iter()
                .chain(v.normal.iter())
                .chain(v.colour.iter())
                .chain(v.uv.iter())
                .any(|x| !x.is_finite() || x.abs() > 100_000.)
                || (!matches!(v.section,0..=7 | 249..=255))
                || v.normal.iter().map(|x| x * x).sum::<f32>() < 0.00001
            {
                return Err("invalid vertex attributes".into());
            }
        }
        if self
            .indices
            .iter()
            .any(|&i| i as usize >= self.vertices.len())
        {
            return Err("index out of bounds".into());
        }
        if self.indices.chunks_exact(3).any(|t| {
            self.vertices[t[0] as usize].section != self.vertices[t[1] as usize].section
                || self.vertices[t[0] as usize].section != self.vertices[t[2] as usize].section
        }) {
            return Err("triangle crosses section IDs".into());
        }
        Ok(())
    }
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}
/// The engine matrix is row-major; WGSL matrices are column-major.
fn matrix(m: Mat4) -> Vec<f32> {
    (0..16).map(|i| m.0[(i % 4) * 4 + i / 4]).collect()
}

pub struct CameraLight {
    /// Clip Z must be 0..1 (see gpu_projection).
    pub view_projection: Mat4,
    pub shadow_projection: Mat4,
    pub eye: [f32; 3],
    /// Direction light travels in world space.
    pub direction: [f32; 3],
    pub key: [f32; 3],
    /// The room's ambience (`crate::shell_ambience::Frame::shader`): the
    /// sway clock, the cables' sway and turbulence, and the takeoff's glow.
    /// Zero in every room but the MechBay.
    pub ambience: [f32; 4],
    pub ambient: [f32; 3],
    pub fog_density: f32,
    pub shadows: bool,
}
pub fn gpu_projection(opengl: Mat4) -> Mat4 {
    Mat4([
        1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0.5, 0.5, 0., 0., 0., 1.,
    ])
    .multiply(opengl)
}

pub struct ResidentMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    binding: wgpu::BindGroup,
    pub triangles: u32,
    pub upload_bytes: u64,
    pub visible: bool,
    pub casts_shadow: bool,
    pub baked: bool,
    pub glass: bool,
    pub texture_bytes: u64,
    albedo: wgpu::Texture,
    pub bounds: ([f32; 3], f32),
    centre: std::cell::Cell<[f32; 3]>,
    radius: std::cell::Cell<f32>,
}
impl ResidentMesh {
    /// **A world-space half-space this mesh is not drawn beyond.**
    ///
    /// `[nx, ny, nz, d]`, discarding where `dot(n, position) > d`. A zero
    /// normal means no clipping, which is every mesh but a sliding door's
    /// leaf: those travel along the front of a wall rather than into a
    /// pocket, so nothing in the room hides the part that has passed the
    /// doorway and it has to hide itself. See
    /// `shell_navigation::Door::clip_plane`.
    pub fn clip(&self, h: &Hardware, plane: [f32; 4]) {
        h.gpu
            .queue
            .write_buffer(&self.uniform, 128, &floats(plane.to_vec()));
    }
    /// **How much of the clipped half-space to keep**, 0 to 1.
    ///
    /// Zero is the plain clip a sliding door wants and what [`Self::pose`]
    /// leaves behind, so nothing that does not ask for this is affected. One
    /// draws the region whole. In between it is dissolved with an ordered
    /// dither, which is how the Dropship's foreground gets out of the way.
    pub fn keep_clipped(&self, h: &Hardware, fraction: f32) {
        h.gpu
            .queue
            .write_buffer(&self.uniform, 76, &floats([fraction.clamp(0., 1.)]));
    }
    /// **How strongly this mesh takes the takeoff's amber glow**, which the
    /// frame's ambience scales; 0, the default, not at all. `surface.w`,
    /// which [`Self::pose`] leaves alone.
    pub fn glow(&self, h: &Hardware, strength: f32) {
        h.gpu
            .queue
            .write_buffer(&self.uniform, 92, &floats([strength]));
    }
    pub fn pickable(&self, h: &Hardware, enabled: bool) {
        h.gpu
            .queue
            .write_buffer(&self.uniform, 68, &floats([if enabled { 0. } else { 1. }]));
    }
    /// Each section's wear, 0 as authored to 255 destroyed, drawn as
    /// [`crate::battle_wear`] by the shader's copy of it.
    pub fn wear(&self, h: &Hardware, wear: [u8; 8]) {
        h.gpu.queue.write_buffer(
            &self.uniform,
            96,
            &floats(wear.map(|w| f32::from(w) / 255.).to_vec()),
        );
    }
    /// Nonsingular, orientation-preserving affine transforms. The vertex shader
    /// applies inverse-transpose normals, including authored nonuniform scales.
    pub fn pose(&self, h: &Hardware, transform: Mat4, selected: Option<u8>) -> Result<(), String> {
        if transform.0.iter().any(|x| !x.is_finite()) || selected.is_some_and(|s| s >= 8) {
            return Err("invalid pose".into());
        }
        let a = transform.0;
        let det = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[1] * (a[4] * a[10] - a[6] * a[8])
            + a[2] * (a[4] * a[9] - a[5] * a[8]);
        if det < 0.000001 || !det.is_finite() {
            return Err("pose must preserve winding and be nonsingular".into());
        }
        self.radius.set(
            self.bounds.1
                * (a[0] * a[0]
                    + a[1] * a[1]
                    + a[2] * a[2]
                    + a[4] * a[4]
                    + a[5] * a[5]
                    + a[6] * a[6]
                    + a[8] * a[8]
                    + a[9] * a[9]
                    + a[10] * a[10])
                    .sqrt(),
        );
        if transform.0[12..16] != [0., 0., 0., 1.] {
            return Err("pose must be affine".into());
        }
        let mut values = matrix(transform);
        values.extend([selected.map_or(255., f32::from), 0., 0., 0.]);
        h.gpu.queue.write_buffer(&self.uniform, 0, &floats(values));
        let c = transform.transform_point(mercs_render::math::Vec3::new(
            self.bounds.0[0],
            self.bounds.0[1],
            self.bounds.0[2],
        ));
        self.centre.set([c[0], c[1], c[2]]);
        Ok(())
    }
    pub fn update_pixels(&self, h: &Hardware, pixels: &textures::Pixels) -> Result<(), String> {
        if self.albedo.width() != pixels.width
            || self.albedo.height() != pixels.height
            || self.albedo.format() != pixels.format
            || self.albedo.mip_level_count() != pixels.levels
        {
            return Err("screen frame layout changed".into());
        }
        let stride = if pixels.format == wgpu::TextureFormat::Rgba16Float {
            8
        } else {
            4
        };
        let (mut w, mut hh) = (pixels.width, pixels.height);
        let mut at = 0;
        for mip in 0..pixels.levels {
            let bytes = (w * hh * stride) as usize;
            h.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.albedo,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels.bytes[at..at + bytes],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * stride),
                    rows_per_image: Some(hh),
                },
                wgpu::Extent3d {
                    width: w,
                    height: hh,
                    depth_or_array_layers: 1,
                },
            );
            at += bytes;
            w = (w / 2).max(1);
            hh = (hh / 2).max(1);
        }
        Ok(())
    }
}

pub struct Pick {
    buffer: wgpu::Buffer,
    rx: std::sync::mpsc::Receiver<bool>,
}
impl Pick {
    pub fn poll(&self, h: &Hardware) -> Option<Option<u8>> {
        let _ = h.gpu.device.poll(wgpu::PollType::Poll);
        let ok = self.rx.try_recv().ok()?;
        if !ok {
            return Some(None);
        }
        let data = self.buffer.slice(..).get_mapped_range();
        let id = u32::from_le_bytes(data[..4].try_into().unwrap());
        drop(data);
        self.buffer.unmap();
        Some((id < 8).then_some(id as u8))
    }
}
/// **One of the shell's particles** (`shell_particles.wgsl`): a welding spark
/// when it has a velocity, streaked along it, or a mote of dust when it has
/// none. `colour` is linear light already scaled by brightness, and
/// `width` its half-width in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub colour: [f32; 3],
    pub width: f32,
}

/// The temporal pass itself, which no size enters: made once a world and
/// kept through a resize, so a room that goes to [`REDUCED_SCALE`] builds no
/// shader in that frame.
#[derive(Clone)]
struct TemporalPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}
/// A particle's size in the instance buffer.
const PARTICLE_STRIDE: u64 = 40;

/// **The temporal anti-aliasing's state** (`shell_taa.wgsl`): what this frame
/// is drawn into, the two histories it alternates between, and the camera it
/// last saw.
struct Temporal {
    pass: TemporalPass,
    uniform: wgpu::Buffer,
    current: wgpu::TextureView,
    history: [wgpu::TextureView; 2],
    /// Reading `history[i]`, for the frames that write the other.
    bindings: [wgpu::BindGroup; 2],
    parity: usize,
    frame: u32,
    previous: Option<Mat4>,
}

/// The multisampled room pass's own targets. See [`World::targets`].
struct Multisampled {
    colour: wgpu::TextureView,
    /// `colour` bound for the resolve into `post.hdr` (`shell_resolve.wgsl`).
    colour_binding: wgpu::BindGroup,
    ids: wgpu::TextureView,
    /// `ids` bound for the copy into the single-sampled ID texture.
    id_binding: wgpu::BindGroup,
}

pub struct World {
    frame_buffer: wgpu::Buffer,
    frame_binding: wgpu::BindGroup,
    shadow_binding: wgpu::BindGroup,
    object_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_view: wgpu::TextureView,
    id_texture: wgpu::Texture,
    id_view: wgpu::TextureView,
    /// The room's own depth, at [`render_size`] rather than the frame's, and
    /// at [`msaa_samples`].
    depth: wgpu::TextureView,
    /// [`msaa_samples`], fixed when the world is made.
    samples: u32,
    /// Multisampled, the colour the room pass draws into (resolved into
    /// `post.hdr`) and its section IDs (copied into `id_texture` by
    /// `id_copy`). `None` single-sampled, where both are drawn directly.
    multisampled: Option<Multisampled>,
    id_copy: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    /// The tone-weighted resolve of the multisampled colour, in place of the
    /// hardware's plain average (`shell_resolve.wgsl`).
    resolve: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    /// `MERCS_SHELL_AA=taa`. See [`temporal`].
    temporal: Option<Temporal>,
    /// The temporal pass a resize keeps for the targets it makes again.
    temporal_pass: Option<TemporalPass>,
    particle_pipeline: wgpu::RenderPipeline,
    /// This frame's particles, and how many the buffer holds.
    particles: Option<(wgpu::Buffer, u64)>,
    particle_count: u32,
    /// The room's pace while it draws at the frame's size.
    pace: RoomPace,
    /// The frame size and the render size the targets were made for.
    size: (u32, u32),
    internal: (u32, u32),
    pub post: post::Post,
    glass_pipeline: wgpu::RenderPipeline,
    frame_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    static_shadow: wgpu::TextureView,
    dummy_shadow: wgpu::TextureView,
    probe: wgpu::TextureView,
    probe_sampler: wgpu::Sampler,
    static_shadow_key: Option<[f32; 16]>,
    pub debug_mode: u32,
    lights_buffer: wgpu::Buffer,
    /// **Where [`Self::render`]'s meshes change hands, for the GPU's
    /// timers alone** (`gpu_timer`, under the profile): the meshes before
    /// the first index are the room's, those before the second the Mech's
    /// the page shows, and the rest the other stands' Mechs. Read by the
    /// timers' rows and by nothing that draws.
    pub timed_split: [usize; 2],
    /// **A preview studio's world** ([`World::studio`]): what it lays into
    /// the frame under the Mech. `None` in a room, which draws as it did.
    studio: Option<Studio>,
    /// Temporal anti-aliasing: [`temporal`] in a room, fixed when it is
    /// made; never in a studio, which multisamples.
    temporal_on: bool,
}

/// **What a studio's world holds beside a room's**: the interface's
/// underlay for its lane (the toolkit's shapes drawn before the Mech,
/// `ui::UiPaint::paint_underlay`), its size and the revision it holds.
///
/// Its render scale ([`studio_scale`]), and the room's own shadow casters
/// where the studio shadows the room's sun (`preview_studio::Sun::Shadowed`,
/// [`World::set_room_casters`]): drawn into its cached shadow alone, never
/// into its picture.
struct Studio {
    underlay: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32), u64)>,
    scale: f32,
    casters: Vec<ResidentMesh>,
}

/// **The timer's row for `part`**: a room's own; in a studio the Mech's
/// passes are its one row, and the post chain its placing.
fn studio_row(studio: bool, part: Part) -> Part {
    match (studio, part) {
        (false, part) => part,
        (true, Part::ShellPost) => Part::StudioPlace,
        (true, _) => Part::StudioMech,
    }
}

/// The row of the mesh at `index` in [`World::render`]'s list, split at
/// [`World::timed_split`]: the room's, the Mech's or the others'.
fn split_row(split: [usize; 2], index: usize, rows: [Part; 3]) -> Part {
    if index < split[0] {
        rows[0]
    } else if index < split[1] {
        rows[1]
    } else {
        rows[2]
    }
}

impl World {
    /// One pixel, submitted after world rendering. Never waits for GPU completion.
    ///
    /// `x` and `y` are frame pixels; the IDs are at the render size.
    pub fn pick(&self, h: &Hardware, x: u32, y: u32) -> Option<Pick> {
        let x = (u64::from(x) * u64::from(self.internal.0) / u64::from(self.size.0.max(1))) as u32;
        let y = (u64::from(y) * u64::from(self.internal.1) / u64::from(self.size.1.max(1))) as u32;
        if x >= self.id_texture.width() || y >= self.id_texture.height() {
            return None;
        }
        let buffer = h.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell asynchronous section pick"),
            size: 256,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = h.gpu.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.id_texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        h.gpu.queue.submit([e.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        Some(Pick { buffer, rx })
    }
    /// **This frame's particles**, drawn after the glass until the next call.
    pub fn set_particles(&mut self, h: &Hardware, particles: &[Particle]) {
        self.particle_count = particles.len() as u32;
        if particles.is_empty() {
            return;
        }
        let wanted = particles.len() as u64 * PARTICLE_STRIDE;
        if self
            .particles
            .as_ref()
            .is_none_or(|(_, size)| *size < wanted)
        {
            let size = wanted.next_power_of_two().max(64 * PARTICLE_STRIDE);
            let buffer = h.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shell particles"),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.particles = Some((buffer, size));
        }
        let bytes = floats(particles.iter().flat_map(|p| {
            p.position
                .into_iter()
                .chain(p.velocity)
                .chain(p.colour)
                .chain([p.width])
        }));
        if let Some((buffer, _)) = &self.particles {
            h.gpu.queue.write_buffer(buffer, 0, &bytes);
        }
    }
    pub fn set_lights(&self, h: &Hardware, lights: &[[f32; 20]]) -> Result<(), String> {
        if lights.len() > 96 || lights.iter().flatten().any(|v| !v.is_finite()) {
            return Err("invalid practical lights".into());
        }
        let mut data = vec![lights.len() as f32, 0., 0., 0.];
        data.extend(lights.iter().flatten().copied());
        h.gpu
            .queue
            .write_buffer(&self.lights_buffer, 0, &floats(data));
        Ok(())
    }
    pub fn set_probe(&mut self, h: &Hardware, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() < 8 {
            return Err("truncated reflection probe".into());
        }
        let size = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let levels = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if size == 0 || size > 512 || !size.is_power_of_two() || levels != size.ilog2() + 1 {
            return Err("invalid reflection probe dimensions".into());
        }
        let expected: usize = (0..levels)
            .map(|l| ((size >> l).max(1) as usize).pow(2) * 8 * 6)
            .sum();
        if bytes.len() != 8 + expected {
            return Err("invalid reflection probe length".into());
        }
        for v in bytes[8..].chunks_exact(2) {
            let v = u16::from_le_bytes(v.try_into().unwrap());
            if v & 0x7c00 == 0x7c00 {
                return Err("nonfinite reflection probe".into());
            }
        }
        self.probe = h
            .gpu
            .device
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("authored reflection probe"),
                    size: wgpu::Extent3d {
                        width: size,
                        height: size,
                        depth_or_array_layers: 6,
                    },
                    mip_level_count: levels,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &bytes[8..],
            )
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                ..Default::default()
            });
        self.rebind(h);
        Ok(())
    }
    /// The frame's and the shadow pass's bindings made again over the
    /// world's current probe and shadow maps.
    fn rebind(&mut self, h: &Hardware) {
        let bind = |dynamic, static_view| {
            h.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shell lighting"),
                layout: &self.frame_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.frame_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(dynamic),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(static_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.probe),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&self.probe_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: self.lights_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        self.frame_binding = bind(&self.shadow_view, &self.static_shadow);
        self.shadow_binding = bind(&self.dummy_shadow, &self.dummy_shadow);
    }
    /// **A studio's picture at `scale` of its lane** (tests and instruments;
    /// a studio is made at [`studio_scale`]). Nothing in a room.
    pub fn set_studio_scale(&mut self, scale: f32) {
        if let Some(studio) = &mut self.studio {
            studio.scale = scale.clamp(0.25, 1.);
        }
    }
    /// The size a studio's targets stand at now (its picture), for tests
    /// and the report.
    #[must_use]
    pub fn studio_picture(&self) -> (u32, u32) {
        self.internal
    }
    /// **The room's own shadow casters for a studio** (ADR 0310's shadowed
    /// sun): meshes drawn into the studio's cached shadow, as a room draws
    /// its baked meshes into its own, and never into the picture, so the
    /// Mech takes the room's sun only where the room lets it through. The
    /// cached shadow is made at the room's 2048 texels for it (a studio's is
    /// a texel without), and redrawn on the next frame. Nothing in a room.
    pub fn set_room_casters(&mut self, h: &Hardware, casters: Vec<ResidentMesh>) {
        let Some(studio) = &mut self.studio else {
            return;
        };
        studio.casters = casters;
        self.static_shadow = h
            .gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("studio room shadow"),
                size: wgpu::Extent3d {
                    width: 2048,
                    height: 2048,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        self.static_shadow_key = None;
        self.rebind(h);
    }
    pub fn new(h: &Hardware) -> Result<Self, String> {
        let internal = render_size(h);
        let world = Self::make(h, msaa_samples(), temporal(), internal, false)?;
        report_render_size(internal, h.size());
        Ok(world)
    }
    /// **A preview studio's world** (ADR 0310): the rooms' renderer for a
    /// Mech alone, drawn by [`Self::render_studio`] into its own targets at
    /// a lane's `size` and laid into the frame there, under the interface.
    /// Its anti-aliasing is its own, not the rooms' process-wide
    /// `MERCS_SHELL_AA`: `samples` 4 (WebGPU's guaranteed count) or 1, and
    /// never temporal, so a turning Mech leaves no trail and its coverage
    /// is the edge the page's backdrop shows through. Its cached shadow is
    /// a texel, there being no room to cast one.
    pub fn studio(h: &Hardware, samples: u32, size: (u32, u32)) -> Result<Self, String> {
        let samples = if samples > 1 { 4 } else { 1 };
        Self::make(h, samples, false, (size.0.max(1), size.1.max(1)), true)
    }
    fn make(
        h: &Hardware,
        samples: u32,
        temporal_on: bool,
        internal: (u32, u32),
        studio: bool,
    ) -> Result<Self, String> {
        let d = &h.gpu.device;
        d.push_error_scope(wgpu::ErrorFilter::Validation);
        let uniform_entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture_entry = |binding, dimension, depth| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: if depth {
                    wgpu::TextureSampleType::Depth
                } else {
                    wgpu::TextureSampleType::Float { filterable: true }
                },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let frame_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell frame"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture_entry(3, wgpu::TextureViewDimension::D2, true),
                texture_entry(4, wgpu::TextureViewDimension::Cube, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let object_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell object"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(3, wgpu::TextureViewDimension::D2, false),
                texture_entry(4, wgpu::TextureViewDimension::D2, false),
                texture_entry(5, wgpu::TextureViewDimension::D2, false),
                texture_entry(6, wgpu::TextureViewDimension::D2, false),
            ],
        });
        let frame_buffer = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell camera lights"),
            size: 208,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights_buffer = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell practical lights"),
            size: 16 + 96 * 80,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let depth_texture = |label, size| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let shadow_view = depth_texture("shell hard shadow", 2048).create_view(&Default::default());
        // Separate dummy depth binding avoids sampling the same attachment that
        // the shadow pass is writing, even though its entry point is vertex-only.
        let dummy = depth_texture("shell unused shadow", 1).create_view(&Default::default());
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shell shadow compare"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let static_shadow = depth_texture("shell static shadow", if studio { 1 } else { 2048 })
            .create_view(&Default::default());
        let probe = d
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("shell default probe"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 6,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[32u8; 24],
            )
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                ..Default::default()
            });
        let probe_sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let binding = |dynamic_view, static_view| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shell frame"),
                layout: &frame_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: frame_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(dynamic_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(static_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&probe),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&probe_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: lights_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let frame_binding = binding(&shadow_view, &static_shadow);
        let shadow_binding = binding(&dummy, &dummy);
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell world"),
            bind_group_layouts: &[&frame_layout, &object_layout],
            push_constant_ranges: &[],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shell world"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shell_world.wgsl").into()),
        });
        let attrs =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,4=>Uint32];
        let vertex_buffers = [wgpu::VertexBufferLayout {
            array_stride: STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs,
        }];
        // Multisampled, the IDs are drawn as `R8Uint`, which can be (they are
        // 0 to 7 and 255), and copied into the `R32Uint` texture picking reads.
        let id_format = if samples > 1 {
            wgpu::TextureFormat::R8Uint
        } else {
            wgpu::TextureFormat::R32Uint
        };
        let targets = [
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: id_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
        ];
        let glass_targets = [
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: id_format,
                blend: None,
                write_mask: wgpu::ColorWrites::empty(),
            }),
        ];
        let make = |shadow, glass| {
            d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(if shadow {
                    "shell shadow"
                } else {
                    "shell world"
                }),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if shadow { "shadow_vertex" } else { "vertex" }),
                    compilation_options: Default::default(),
                    buffers: &vertex_buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if shadow {
                        "shadow_fragment"
                    } else {
                        "fragment"
                    }),
                    compilation_options: Default::default(),
                    targets: if shadow {
                        &[]
                    } else if glass {
                        &glass_targets
                    } else {
                        &targets
                    },
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: !glass,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: if shadow {
                        wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 2.,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: if shadow { 1 } else { samples },
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        };
        let pipeline = make(false, false);
        let glass_pipeline = make(false, true);
        let particle_pipeline = {
            let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("shell particles"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shell_particles.wgsl").into()),
            });
            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shell particles"),
                bind_group_layouts: &[&frame_layout],
                push_constant_ranges: &[],
            });
            let attributes =
                wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
            d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("shell particles"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: PARTICLE_STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    }],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::REPLACE,
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        };
        let shadow_pipeline = make(true, false);
        let post = if studio {
            post::Post::studio(h, internal)
        } else {
            let mut post = post::Post::new(h, internal);
            if judged_platform() && internal == h.size() && render_scale() == 1. {
                post.ready_fsr(h);
            }
            post
        };
        let (id_texture, id_view) = Self::ids(h, internal);
        let id_copy = (samples > 1).then(|| Self::id_copy(h));
        let resolve = (samples > 1).then(|| Self::resolve(h, studio));
        let (depth, multisampled) =
            Self::targets(h, internal, samples, id_copy.as_ref(), resolve.as_ref());
        if let Some(e) = block_on(d.pop_error_scope()) {
            return Err(e.to_string());
        }
        Ok(Self {
            post,
            glass_pipeline,
            frame_layout,
            shadow_sampler: sampler,
            static_shadow,
            dummy_shadow: dummy,
            probe,
            probe_sampler,
            static_shadow_key: None,
            debug_mode: 0,
            lights_buffer,
            timed_split: [usize::MAX; 2],
            frame_buffer,
            frame_binding,
            shadow_binding,
            object_layout,
            pipeline,
            shadow_pipeline,
            shadow_view,
            id_texture,
            id_view,
            depth,
            samples,
            multisampled,
            id_copy,
            resolve,
            temporal: None,
            temporal_pass: None,
            particle_pipeline,
            particles: None,
            particle_count: 0,
            pace: RoomPace::default(),
            size: if studio { internal } else { h.size() },
            internal,
            studio: studio.then(|| Studio {
                underlay: None,
                scale: studio_scale(),
                casters: Vec::new(),
            }),
            temporal_on,
        })
    }
    /// The room pass's depth, and at more than one sample its colour and IDs.
    fn targets(
        h: &Hardware,
        size: (u32, u32),
        samples: u32,
        id_copy: Option<&(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
        resolve: Option<&(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    ) -> (wgpu::TextureView, Option<Multisampled>) {
        let make = |label, format, usage| {
            h.gpu
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0.max(1),
                        height: size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let depth = make(
            "shell depth",
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let multisampled = id_copy
            .zip(resolve)
            .map(|((_, layout), (_, colour_layout))| {
                let ids = make(
                    "shell multisampled section IDs",
                    wgpu::TextureFormat::R8Uint,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                );
                let id_binding = h.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shell ID copy"),
                    layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&ids),
                    }],
                });
                let colour = make(
                    "shell multisampled HDR",
                    wgpu::TextureFormat::Rgba16Float,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                );
                let colour_binding = h.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shell resolve"),
                    layout: colour_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&colour),
                    }],
                });
                Multisampled {
                    colour,
                    colour_binding,
                    ids,
                    id_binding,
                }
            });
        (depth, multisampled)
    }
    /// The temporal anti-aliasing's pass ([`TemporalPass`]).
    fn temporal_pass(h: &Hardware) -> TemporalPass {
        let d = &h.gpu.device;
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell temporal"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Float { filterable: true }),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                texture(2, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shell temporal"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shell_taa.wgsl").into()),
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell temporal"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let target = Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba16Float,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        });
        let pipeline = d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("shell temporal"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[target.clone(), target],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shell temporal"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        TemporalPass {
            pipeline,
            layout,
            sampler,
        }
    }
    /// The temporal anti-aliasing's targets for `size` and this `depth`, read
    /// by `pass`; made again at every resize, which starts its history afresh.
    fn temporal(
        h: &Hardware,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        pass: TemporalPass,
    ) -> Temporal {
        let d = &h.gpu.device;
        let make = |label| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let current = make("shell temporal current");
        let history = [
            make("shell temporal history 0"),
            make("shell temporal history 1"),
        ];
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell temporal"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |past: &wgpu::TextureView| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shell temporal"),
                layout: &pass.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&current),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(past),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&pass.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let bindings = [bind(&history[0]), bind(&history[1])];
        Temporal {
            pass,
            uniform,
            current,
            history,
            bindings,
            parity: 0,
            frame: 0,
            previous: None,
        }
    }
    /// The pass that resolves the multisampled colour into `post.hdr`,
    /// weighting each sample toward the dark (`shell_resolve.wgsl`); in a
    /// studio, keeping each pixel's coverage as its alpha
    /// (`shell_studio_resolve.wgsl`).
    fn resolve(h: &Hardware, studio: bool) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let d = &h.gpu.device;
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell resolve"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: true,
                },
                count: None,
            }],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shell resolve"),
            source: wgpu::ShaderSource::Wgsl(if studio {
                include_str!("shell_studio_resolve.wgsl").into()
            } else {
                include_str!("shell_resolve.wgsl").into()
            }),
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell resolve"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("shell resolve"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        (pipeline, layout)
    }
    /// The pass that copies one sample of each pixel's section ID out of the
    /// multisampled room pass (`shell_ids.wgsl`).
    fn id_copy(h: &Hardware) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let d = &h.gpu.device;
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell ID copy"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: true,
                },
                count: None,
            }],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shell ID copy"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shell_ids.wgsl").into()),
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell ID copy"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("shell ID copy"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::R32Uint,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        (pipeline, layout)
    }
    fn ids(h: &Hardware, size: (u32, u32)) -> (wgpu::Texture, wgpu::TextureView) {
        let t = h.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shell section IDs"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let v = t.create_view(&Default::default());
        (t, v)
    }
    pub fn upload(
        &self,
        h: &Hardware,
        mesh: &Mesh,
        texture: Option<&image::RgbaImage>,
    ) -> Result<ResidentMesh, String> {
        self.upload_material(h, mesh, &textures::Material::simple(texture))
    }
    pub fn upload_material(
        &self,
        h: &Hardware,
        mesh: &Mesh,
        material: &textures::Material,
    ) -> Result<ResidentMesh, String> {
        mesh.validate()?;
        let d = &h.gpu.device;
        let mut bytes = Vec::with_capacity(mesh.vertices.len() * STRIDE as usize);
        for v in &mesh.vertices {
            bytes.extend(floats(
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.colour)
                    .chain(v.uv),
            ));
            bytes.extend(v.section.to_le_bytes());
        }
        let vertices = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("resident shell vertices"),
            contents: &bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("resident shell indices"),
            contents: &mesh
                .indices
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::INDEX,
        });
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell rigid pose"),
            // model 64, parameters 16, surface 16, wear 32, clip 16.
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for image in [
            &material.base,
            &material.normal,
            &material.orm,
            &material.light,
            &material.emission,
        ] {
            if image.width == 0
                || image.height == 0
                || image.width > d.limits().max_texture_dimension_2d
                || image.height > d.limits().max_texture_dimension_2d
            {
                return Err("invalid material texture size".into());
            }
        }
        let t = material.base.upload(h, "shell base colour");
        let view = t.create_view(&Default::default());
        let normal = material
            .normal
            .upload(h, "shell normals")
            .create_view(&Default::default());
        let orm = material
            .orm
            .upload(h, "shell ORM")
            .create_view(&Default::default());
        let light = material
            .light
            .upload(h, "shell baked illumination")
            .create_view(&Default::default());
        let emission = material
            .emission
            .upload(h, "shell emission")
            .create_view(&Default::default());
        let bytes_material = [
            &material.base,
            &material.normal,
            &material.orm,
            &material.light,
            &material.emission,
        ]
        .iter()
        .map(|i| i.bytes.len() as u64)
        .sum();
        h.gpu.queue.write_buffer(
            &uniform,
            80,
            &floats([
                if material.baked { 1. } else { 0. },
                if material.glass { 0.10 } else { 1. },
                if material.video { 1. } else { 0. },
                0.,
            ]),
        );
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let binding = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shell material"),
            layout: &self.object_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&normal),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&orm),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&light),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&emission),
                },
            ],
        });
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for v in &mesh.vertices {
            for j in 0..3 {
                lo[j] = lo[j].min(v.position[j]);
                hi[j] = hi[j].max(v.position[j]);
            }
        }
        let centre = std::array::from_fn(|j| (lo[j] + hi[j]) * 0.5);
        let radius = (0..3).map(|j| (hi[j] - lo[j]).powi(2)).sum::<f32>().sqrt() * 0.5;
        let resident = ResidentMesh {
            baked: material.baked,
            glass: material.glass,
            texture_bytes: bytes_material,
            albedo: t,
            bounds: (centre, radius),
            centre: std::cell::Cell::new(centre),
            radius: std::cell::Cell::new(radius),
            vertices,
            indices,
            uniform,
            binding,
            triangles: (mesh.indices.len() / 3) as u32,
            upload_bytes: bytes.len() as u64 + mesh.indices.len() as u64 * 4,
            visible: true,
            casts_shadow: true,
        };
        resident.pose(h, Mat4::IDENTITY, None)?;
        Ok(resident)
    }
    pub fn render(
        &mut self,
        h: &mut Hardware,
        meshes: &[&ResidentMesh],
        frame: &CameraLight,
    ) -> Result<(), String> {
        if !h.begun || h.passes != 0 {
            return Err("shell world must be first pass after begin_frame".into());
        }
        // A flight's surfaces for the scales it could step to are not the
        // menus' to hold.
        if h.scales_kept() {
            h.keep_scales(&[]);
        }
        self.follow_the_card(h);
        let internal = render_size(h);
        if (self.size, self.internal) != (h.size(), internal) {
            self.resize_targets(h, internal);
            self.size = h.size();
            report_render_size(self.internal, self.size);
        }
        let mut encoder = self.encode(h, meshes, frame)?;
        h.gpu.timer.mark(&mut encoder, Part::ShellPost);
        self.post.encode(h, &mut encoder);
        h.gpu.timer.close(&mut encoder);
        h.gpu.queue.submit([encoder.finish()]);
        h.passes = 1;
        h.pass = Pass::default();
        Ok(())
    }
    /// **The room drawn smaller from here on where the card is too slow**
    /// ([`RoomPace`]). Judged only at the frame's own size, by the GPU's own
    /// timers; without them the room stays there.
    fn follow_the_card(&mut self, h: &Hardware) {
        if !judged_platform() || self.internal != h.size() || render_scale() != 1. {
            return;
        }
        let Some(started) = self.pace.started else {
            self.pace.started = Some(std::time::Instant::now());
            h.gpu.timer.feed_room(true);
            return;
        };
        let busy = h.gpu.timer.take_fed_room();
        if self.pace.observe(started.elapsed(), &busy) {
            REDUCED.store(true, std::sync::atomic::Ordering::Relaxed);
            h.gpu.timer.feed_room(false);
            println!(
                "shell: rooms at {:.0}% from here on: the GPU takes over {:.1} ms a frame at the whole",
                REDUCED_SCALE * 100.,
                RoomPace::BUDGET
            );
        }
    }
    /// The render size's targets made again, which starts a temporal
    /// history afresh.
    fn resize_targets(&mut self, h: &Hardware, internal: (u32, u32)) {
        self.temporal = None;
        (self.id_texture, self.id_view) = Self::ids(h, internal);
        (self.depth, self.multisampled) = Self::targets(
            h,
            internal,
            self.samples,
            self.id_copy.as_ref(),
            self.resolve.as_ref(),
        );
        self.internal = internal;
        self.post.resize(h, internal);
    }
    /// **Every pass up to the post chain**, recorded: the frame's camera and
    /// light written, the shadows, the colour and IDs, the glass, the
    /// particles, the resolve or the temporal pass, the IDs copied. Shared by
    /// a room's [`Self::render`] and a studio's [`Self::render_studio`].
    fn encode(
        &mut self,
        h: &Hardware,
        meshes: &[&ResidentMesh],
        frame: &CameraLight,
    ) -> Result<wgpu::CommandEncoder, String> {
        // TAA: this frame's jitter, a fraction of a texel, added in clip space.
        // Screen y runs down and clip y up, hence the sign.
        if self.temporal_on && self.temporal.is_none() {
            let pass = self
                .temporal_pass
                .get_or_insert_with(|| Self::temporal_pass(h))
                .clone();
            self.temporal = Some(Self::temporal(h, self.internal, &self.depth, pass));
        }
        let unjittered = frame.view_projection;
        let mut view_projection = frame.view_projection;
        let offset = self.temporal.as_ref().map_or([0.; 2], |t| jitter(t.frame));
        if self.temporal.is_some() {
            let (dx, dy) = (
                2. * offset[0] / self.internal.0 as f32,
                -2. * offset[1] / self.internal.1 as f32,
            );
            for j in 0..4 {
                view_projection.0[j] += dx * view_projection.0[12 + j];
                view_projection.0[4 + j] += dy * view_projection.0[12 + j];
            }
        }
        let mut values = matrix(view_projection);
        values.extend(matrix(frame.shadow_projection));
        values.extend(frame.eye);
        values.push(self.debug_mode as f32);
        values.extend(frame.direction);
        values.push(if frame.shadows { 1. } else { 0. });
        values.extend(frame.key);
        values.push(0.);
        values.extend(frame.ambient);
        values.push(frame.fog_density);
        values.extend(frame.ambience);
        if values.iter().any(|v| !v.is_finite()) {
            return Err("nonfinite camera/light".into());
        }
        h.gpu
            .queue
            .write_buffer(&self.frame_buffer, 0, &floats(values));
        let mut encoder = h.gpu.device.create_command_encoder(&Default::default());
        // **The GPU's own timers** (`gpu_timer`, only under the profile): a
        // row a pass, and inside the shadow, colour and glass passes the
        // Mech the page shows apart from the room (`timed_split`). With the
        // timers off none of these writes anything.
        let split = self.timed_split;
        let studio = self.studio.is_some();
        let timed = |part| studio_row(studio, part);
        h.gpu
            .timer
            .open(&mut encoder, timed(Part::ShellShadowCached));
        if frame.shadows && self.static_shadow_key != Some(frame.shadow_projection.0) {
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cached room shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.static_shadow,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(&self.shadow_pipeline);
            p.set_bind_group(0, &self.shadow_binding, &[]);
            // A studio's room casters (none in a room) with the baked meshes.
            let casters = self.studio.as_ref().map_or(&[][..], |s| &s.casters[..]);
            for m in meshes
                .iter()
                .copied()
                .filter(|m| m.visible && m.casts_shadow && m.baked)
                .chain(casters)
            {
                p.set_bind_group(1, &m.binding, &[]);
                p.set_vertex_buffer(0, m.vertices.slice(..));
                p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..m.triangles * 3, 0, 0..1);
            }
            self.static_shadow_key = Some(frame.shadow_projection.0);
        }
        if frame.shadows {
            h.gpu.timer.mark(&mut encoder, timed(Part::ShellShadowRoom));
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell hard shadows"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(&self.shadow_pipeline);
            p.set_bind_group(0, &self.shadow_binding, &[]);
            for (i, m) in meshes
                .iter()
                .enumerate()
                .filter(|(_, m)| m.visible && m.casts_shadow && !m.baked)
            {
                let row = [
                    Part::ShellShadowRoom,
                    Part::ShellShadowMech,
                    Part::ShellShadowRoom,
                ];
                h.gpu
                    .timer
                    .switch_in_pass(&h.gpu.device, &mut p, timed(split_row(split, i, row)));
                p.set_bind_group(1, &m.binding, &[]);
                p.set_vertex_buffer(0, m.vertices.slice(..));
                p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..m.triangles * 3, 0, 0..1);
            }
        }
        // Multisampled, the passes draw into their own targets and one resolve
        // after them all writes `post.hdr`; single-sampled, they draw there.
        let resolve_target: Option<&wgpu::TextureView> = None;
        let (colour, ids) = match (&self.multisampled, &self.temporal) {
            (Some(m), _) => (&m.colour, &m.ids),
            (None, Some(t)) => (&t.current, &self.id_view),
            (None, None) => (&self.post.hdr, &self.id_view),
        };
        h.gpu.timer.mark(&mut encoder, timed(Part::ShellRoom));
        {
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell colour and picking"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: colour,
                        resolve_target,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            // A studio's backdrop is the page's: clear.
                            load: wgpu::LoadOp::Clear(if studio {
                                wgpu::Color::TRANSPARENT
                            } else {
                                wgpu::Color::BLACK
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: ids,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 255.,
                                g: 0.,
                                b: 0.,
                                a: 0.,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(&self.pipeline);
            p.set_bind_group(0, &self.frame_binding, &[]);
            for (i, m) in meshes
                .iter()
                .enumerate()
                .filter(|(_, m)| m.visible && !m.glass && in_frustum(m, frame.view_projection))
            {
                let row = [Part::ShellRoom, Part::ShellMech, Part::ShellOthers];
                h.gpu
                    .timer
                    .switch_in_pass(&h.gpu.device, &mut p, timed(split_row(split, i, row)));
                p.set_bind_group(1, &m.binding, &[]);
                p.set_vertex_buffer(0, m.vertices.slice(..));
                p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..m.triangles * 3, 0, 0..1);
            }
        }
        {
            let mut transparent: Vec<_> = meshes
                .iter()
                .enumerate()
                .filter(|(_, m)| m.visible && m.glass && in_frustum(m, frame.view_projection))
                .collect();
            let distance = |(_, m): &(usize, &&ResidentMesh)| {
                m.centre
                    .get()
                    .iter()
                    .zip(frame.eye)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
            };
            transparent.sort_by(|a, b| distance(b).total_cmp(&distance(a)));
            if !transparent.is_empty() {
                h.gpu.timer.mark(&mut encoder, timed(Part::ShellGlass));
                let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("shell glass"),
                    color_attachments: &[
                        Some(wgpu::RenderPassColorAttachment {
                            view: colour,
                            resolve_target,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: ids,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        }),
                    ],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
                p.set_pipeline(&self.glass_pipeline);
                p.set_bind_group(0, &self.frame_binding, &[]);
                for (i, m) in transparent {
                    let row = [Part::ShellGlass, Part::ShellGlassMech, Part::ShellGlass];
                    h.gpu.timer.switch_in_pass(
                        &h.gpu.device,
                        &mut p,
                        timed(split_row(split, i, row)),
                    );
                    p.set_bind_group(1, &m.binding, &[]);
                    p.set_vertex_buffer(0, m.vertices.slice(..));
                    p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                    p.draw_indexed(0..m.triangles * 3, 0, 0..1);
                }
            }
        }
        if let (Some((buffer, _)), true) = (&self.particles, self.particle_count > 0) {
            h.gpu.timer.mark(&mut encoder, timed(Part::ShellParticles));
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell particles"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: colour,
                    resolve_target,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(&self.particle_pipeline);
            p.set_bind_group(0, &self.frame_binding, &[]);
            p.set_vertex_buffer(
                0,
                buffer.slice(..u64::from(self.particle_count) * PARTICLE_STRIDE),
            );
            p.draw(0..6, 0..self.particle_count);
        }
        if let (Some(m), Some((pipeline, _))) = (&self.multisampled, &self.resolve) {
            h.gpu.timer.mark(&mut encoder, timed(Part::ShellResolve));
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell resolve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post.hdr,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(pipeline);
            p.set_bind_group(0, &m.colour_binding, &[]);
            p.draw(0..3, 0..1);
        }
        if let Some(t) = &mut self.temporal {
            let first = t.previous.is_none();
            let inverse = inverse(unjittered).unwrap_or(unjittered);
            let mut values = matrix(inverse);
            values.extend(matrix(t.previous.unwrap_or(unjittered)));
            values.extend([offset[0], offset[1], 0.1, if first { 1. } else { 0. }]);
            h.gpu.queue.write_buffer(&t.uniform, 0, &floats(values));
            let write = 1 - t.parity;
            h.gpu.timer.mark(&mut encoder, timed(Part::ShellTemporal));
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell temporal"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.post.hdr,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.history[write],
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(&t.pass.pipeline);
            p.set_bind_group(0, &t.bindings[t.parity], &[]);
            p.draw(0..3, 0..1);
            drop(p);
            t.parity = write;
            t.frame = t.frame.wrapping_add(1);
            t.previous = Some(unjittered);
        }
        if let (Some(m), Some((pipeline, _))) = (&self.multisampled, &self.id_copy) {
            h.gpu.timer.mark(&mut encoder, timed(Part::ShellIds));
            let p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell ID copy"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.id_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut p = crate::hardware::pass_census::Pass::new(p, "shell_world render pass");
            p.set_pipeline(pipeline);
            p.set_bind_group(0, &m.id_binding, &[]);
            p.draw(0..3, 0..1);
        }
        Ok(encoder)
    }
    /// **The Mech alone, drawn into `lane` of the frame** (the preview
    /// studio, ADR 0310): `lane` is `[x, y, width, height]` in frame pixels,
    /// and the world's targets follow its size. The passes are a room's
    /// (`encode`), cleared to nothing rather than black; then the bloom, and
    /// one pass into the frame there, loading what is under it: the
    /// interface's underlay ([`Self::set_underlay`]) laid first, the Mech
    /// over it by its coverage. Not the frame's first pass, and it leaves
    /// the frame's own passes as they were: a room drawn first keeps its
    /// picture outside the lane, and nothing here moves `h.passes`.
    pub fn render_studio(
        &mut self,
        h: &mut Hardware,
        meshes: &[&ResidentMesh],
        frame: &CameraLight,
        lane: [u32; 4],
    ) -> Result<(), String> {
        if self.studio.is_none() {
            return Err("the studio's draw is a studio's world's".into());
        }
        if !h.begun {
            return Err("the studio draws into a begun frame".into());
        }
        let (width, height) = h.size();
        if lane[2] == 0
            || lane[3] == 0
            || u64::from(lane[0]) + u64::from(lane[2]) > u64::from(width)
            || u64::from(lane[1]) + u64::from(lane[3]) > u64::from(height)
        {
            return Err(format!(
                "the studio's lane {lane:?} is not inside the {width}x{height} frame"
            ));
        }
        let size = (lane[2], lane[3]);
        // The picture at the studio's scale of the lane; the lane is its
        // size on the frame (a pick's pixel is scaled between the two).
        let picture = studio_target(size, self.studio.as_ref().map_or(1., |s| s.scale));
        if self.internal != picture {
            self.resize_targets(h, picture);
        }
        self.size = size;
        let mut encoder = self.encode(h, meshes, frame)?;
        h.gpu.timer.mark(&mut encoder, Part::StudioPlace);
        let underlay = self
            .studio
            .as_ref()
            .and_then(|s| s.underlay.as_ref())
            .filter(|u| u.2 == size)
            .map(|u| &u.1);
        self.post
            .encode_studio(h, &mut encoder, lane, underlay, picture != size);
        h.gpu.timer.close(&mut encoder);
        h.gpu.queue.submit([encoder.finish()]);
        Ok(())
    }
    /// **The interface's underlay for a studio's lane**: what the toolkit
    /// drew there before the Mech, premultiplied, `size` texels, written
    /// only when `revision` is not the one held. Nothing in a room.
    pub fn set_underlay(&mut self, h: &Hardware, size: (u32, u32), texels: &[u8], revision: u64) {
        let Some(studio) = &mut self.studio else {
            return;
        };
        if size.0 == 0 || size.1 == 0 || texels.len() != (size.0 * size.1 * 4) as usize {
            studio.underlay = None;
            return;
        }
        if studio.underlay.as_ref().is_none_or(|u| u.2 != size) {
            let texture = h.gpu.create_upload(size.0, size.1);
            let view = texture.create_view(&Default::default());
            studio.underlay = Some((texture, view, size, revision.wrapping_add(1)));
        }
        if let Some(underlay) = &mut studio.underlay
            && underlay.3 != revision
        {
            super::Gpu::write_image(&h.gpu.queue, &underlay.0, size.0, size.1, texels);
            underlay.3 = revision;
        }
    }
    /// **The studio's device memory**, bytes: its targets at the lane's
    /// size and the shadow map. For the report; a room answers 0.
    pub fn studio_bytes(&self) -> u64 {
        if self.studio.is_none() {
            return 0;
        }
        let pixels = u64::from(self.internal.0) * u64::from(self.internal.1);
        let samples = u64::from(self.samples);
        // Depth 4 and IDs 1 (4 single-sampled) a sample, the colour 8 when
        // multisampled; the resolved HDR 8, the picking IDs 4, the bloom's
        // three sixteenths at 8, the underlay 4.
        let targets = if samples > 1 {
            pixels * samples * (4 + 1 + 8)
        } else {
            pixels * 4
        };
        // The underlay is at the lane's size, the rest at the picture's.
        let lane = u64::from(self.size.0) * u64::from(self.size.1);
        // The room's casters and their cached shadow, where it holds them.
        let casters = self.studio.as_ref().map_or(0, |s| {
            if s.casters.is_empty() {
                0
            } else {
                2048 * 2048 * 4 + s.casters.iter().map(|c| c.upload_bytes).sum::<u64>()
            }
        });
        targets + pixels * (8 + 4) + lane * 4 + pixels * 3 * 8 / 16 + 2048 * 2048 * 4 + casters
    }
    /// Diagnostic readback. Production should read only a requested pixel and
    /// resolve asynchronously rather than stall or copy all IDs every frame.
    pub fn read_ids(&self, h: &Hardware) -> Result<Vec<u32>, String> {
        let (w, height) = self.internal;
        let row = (w * 4).div_ceil(256) * 256;
        let b = h.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell ID readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = h.gpu.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.id_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &b,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width: w,
                height,
                depth_or_array_layers: 1,
            },
        );
        h.gpu.queue.submit([e.finish()]);
        super::gpu_wait::map_read(&h.gpu.device, b.slice(..), "reading the shell's ids back")?;
        let data = b.slice(..).get_mapped_range();
        let mut ids = Vec::with_capacity((w * height) as usize);
        for y in 0..height {
            for x in 0..w {
                let at = (y * row + x * 4) as usize;
                ids.push(u32::from_le_bytes(data[at..at + 4].try_into().unwrap()));
            }
        }
        drop(data);
        b.unmap();
        Ok(ids)
    }
}

fn in_frustum(m: &ResidentMesh, matrix: Mat4) -> bool {
    let a = matrix.0;
    let c = m.centre.get();
    let radius = m.radius.get();
    for plane in [0, 1, 2, 3, 4, 5] {
        let p: [f32; 4] = std::array::from_fn(|j| match plane {
            0 => a[12 + j] + a[j],
            1 => a[12 + j] - a[j],
            2 => a[12 + j] + a[4 + j],
            3 => a[12 + j] - a[4 + j],
            4 => a[8 + j],
            _ => a[12 + j] - a[8 + j],
        });
        let d = p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3];
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if d < -radius * n {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quad(z: f32, section: u32, left: f32, right: f32) -> Mesh {
        Mesh {
            vertices: [(left, -0.8), (right, -0.8), (right, 0.8), (left, 0.8)]
                .into_iter()
                .map(|(x, y)| Vertex {
                    position: [x, y, z],
                    normal: [0., 0., 1.],
                    colour: [0.4, 0.4, 0.4, 0.],
                    uv: [0., 0.],
                    section,
                })
                .collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }
    /// **A room is drawn smaller only where the card cannot hold it**: not
    /// for a slow first second, not for a few long frames, and at a GTX
    /// 960's 40 ms within its first [`RoomPace::FRAMES`] judged.
    #[test]
    fn a_room_gives_way_only_on_a_slow_card() {
        let (loading, after) = (RoomPace::GRACE / 2, RoomPace::GRACE);
        let mut pace = RoomPace::default();
        assert!(!pace.observe(loading, &[90.; 200]));
        for _ in 0..50 {
            assert!(!pace.observe(after, &[9., 9., 40., 9.]));
        }
        assert!(!RoomPace::default().observe(after, &[16.6; 500]));
        let mut slow = RoomPace::default();
        assert!(!slow.observe(after, &[40.; RoomPace::FRAMES - 1]));
        assert!(slow.observe(after, &[40.]));
    }

    #[test]
    fn cache_rejects_bad_counts_lengths_indices_and_attributes() {
        assert!(Mesh::decode(b"SWM1").is_err());
        let mut bytes = b"SWM1".to_vec();
        bytes.extend(u32::MAX.to_le_bytes());
        bytes.extend(3u32.to_le_bytes());
        assert!(Mesh::decode(&bytes).is_err());
        let mut m = quad(0.5, 4, -0.8, 0.8);
        m.indices[0] = 100;
        assert!(m.validate().is_err());
        m.indices[0] = 0;
        m.vertices[0].normal = [0.; 3];
        assert!(m.validate().is_err());
        m.vertices[0].normal = [0., 0., 1.];
        m.vertices[0].position[0] = f32::NAN;
        assert!(m.validate().is_err());
        m.vertices[0].position[0] = -0.8;
        m.vertices[0].section = 9;
        assert!(m.validate().is_err());
        m.vertices[0].section = 1;
        assert!(m.validate().is_err());
    }
    #[test]
    fn projection_converts_depth_once() {
        use mercs_render::math::Vec3;
        let p = gpu_projection(Mat4::perspective(1., 1., 0.1, 100.));
        let near = p.transform_point(Vec3::new(0., 0., -0.1));
        let far = p.transform_point(Vec3::new(0., 0., -100.));
        assert!((near[2] / near[3]).abs() < 0.00001);
        assert!((far[2] / far[3] - 1.).abs() < 0.00001);
    }
    /// **A room brought down to a slow card's size builds no shader there**:
    /// FSR's pass was made with the room and is taken by the change, and the
    /// temporal pass is the one the room had.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn gpu_a_room_changes_size_with_the_passes_it_has() {
        let _watch = watchdog("the room's change of size GPU test");
        let h = Hardware::headless(96, 60).expect("GPU adapter");
        let mut room = World::make(&h, 1, true, h.size(), false).expect("the room's pipelines");
        assert!(room.post.fsr_is_ready(), "made with the room");
        room.temporal_pass = Some(World::temporal_pass(&h));
        room.resize_targets(&h, (64, 40));
        assert!(!room.post.fsr_is_ready(), "taken by the change");
        assert!(room.temporal_pass.is_some(), "kept through the change");
        assert_eq!(room.internal, (64, 40));
    }
    /// **The inverse undoes the camera**, and the jitter stays within half a
    /// texel and visits eight distinct positions.
    #[test]
    fn the_inverse_and_the_jitter() {
        use mercs_render::math::Vec3;
        let m = gpu_projection(Mat4::perspective(0.8, 1.7, 0.1, 200.)).multiply(Mat4::look_at(
            Vec3::new(3., -20., 9.),
            Vec3::new(1., 5., 4.),
            Vec3::new(0., 0., 1.),
        ));
        let i = inverse(m).unwrap().multiply(m);
        for r in 0..4 {
            for c in 0..4 {
                let want = if r == c { 1. } else { 0. };
                assert!(
                    (i.0[r * 4 + c] - want).abs() < 1e-4,
                    "{r},{c}: {}",
                    i.0[r * 4 + c]
                );
            }
        }
        let points: Vec<[f32; 2]> = (0..8).map(jitter).collect();
        for p in &points {
            assert!(p[0].abs() <= 0.5 && p[1].abs() <= 0.5);
        }
        for a in 0..8 {
            for b in a + 1..8 {
                assert_ne!(points[a], points[b]);
            }
        }
        assert_eq!(jitter(0), jitter(8));
    }
    /// The render scale lever: a shrink as given, supersampling as 2.
    #[test]
    fn the_render_scale_takes_a_shrink_or_supersampling() {
        assert_eq!(scale_from(Some("0.5")), Some(0.5));
        assert_eq!(scale_from(Some("1")), Some(1.));
        assert_eq!(scale_from(Some("1.5")), Some(2.));
        assert_eq!(scale_from(Some("2")), Some(2.));
        assert_eq!(scale_from(Some("3")), None);
        assert_eq!(scale_from(Some("0.1")), None);
        assert_eq!(scale_from(None), None);
    }
    /// **Temporal unless asked otherwise**: the default and anything unknown
    /// is TAA, `msaa` the MSAA it replaced, and `off` none.
    #[test]
    fn the_rooms_default_to_temporal_anti_aliasing() {
        for taa in [None, Some("taa"), Some("")] {
            assert_eq!(anti_aliasing_from(taa), AntiAliasing::Temporal, "{taa:?}");
        }
        assert_eq!(anti_aliasing_from(Some("msaa")), AntiAliasing::Multisampled);
        for off in ["off", "0", "none"] {
            assert_eq!(anti_aliasing_from(Some(off)), AntiAliasing::Off);
        }
    }
    /// Four samples unless the lever turns them off.
    #[test]
    fn the_rooms_multisample_unless_turned_off() {
        for on in [None, Some("4"), Some("on"), Some("")] {
            assert_eq!(samples_from(on), 4, "{on:?}");
        }
        for off in ["off", "0", "1", "none"] {
            assert_eq!(samples_from(Some(off)), 1, "{off}");
        }
    }
    #[test]
    #[ignore = "requires a working GPU adapter"]
    fn gpu_world_depth_clipping_pose_alpha_and_resize() {
        let mut h = Hardware::headless(64, 64).expect("GPU adapter");
        let mut w = World::new(&h).expect("world pipelines");
        let a = w.upload(&h, &quad(0.7, 4, -0.8, 0.8), None).unwrap();
        let b = w.upload(&h, &quad(0.3, 255, 0., 0.8), None).unwrap();
        let light = CameraLight {
            view_projection: Mat4::IDENTITY,
            shadow_projection: Mat4::IDENTITY,
            eye: [0., 0., 3.],
            direction: [0., 0., -1.],
            key: [1.; 3],
            ambience: [0.; 4],
            ambient: [0.1; 3],
            fog_density: 0.,
            shadows: true,
        };
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&a, &b], &light).unwrap();
        let ids = w.read_ids(&h).unwrap();
        assert_eq!(ids[32 * 64 + 16], 4);
        let pick = w.pick(&h, 16, 32).unwrap();
        h.wait().unwrap();
        assert_eq!(pick.poll(&h), Some(Some(4)));
        assert!(w.pick(&h, 64, 32).is_none());
        assert_eq!(ids[32 * 64 + 48], 255);
        // Another roster Mech keeps anatomy for damage shading but cannot
        // masquerade as a limb of the focused Mech, even with identical assets.
        a.pickable(&h, false);
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&a, &b], &light).unwrap();
        assert!(w.read_ids(&h).unwrap().iter().all(|&id| id == 255));
        a.pickable(&h, true);
        // Scenery in front masks a selectable limb, independent of draw order.
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&b, &a], &light).unwrap();
        let again = w.read_ids(&h).unwrap();
        if temporal() {
            // Each frame is jittered differently, so an edge's pixels may
            // move between frames; nothing else may.
            let moved = ids.iter().zip(&again).filter(|(a, b)| a != b).count();
            assert!(moved * 20 < ids.len(), "{moved} of {}", ids.len());
        } else {
            assert_eq!(ids, again);
        }
        for z in [-0.2, 1.2] {
            let outside = w.upload(&h, &quad(z, 0, -0.8, 0.8), None).unwrap();
            h.begin_frame([0; 4]).unwrap();
            w.render(&mut h, &[&outside], &light).unwrap();
            assert!(w.read_ids(&h).unwrap().iter().all(|&id| id == 255));
        }
        // Crosses the near clip plane: hardware must generate the clipped shape.
        let mut crossed = quad(0.5, 3, -0.8, 0.8);
        crossed.vertices[0].position[2] = -0.5;
        crossed.vertices[1].position[2] = -0.5;
        let clipped = w.upload(&h, &crossed, None).unwrap();
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&clipped], &light).unwrap();
        let ids = w.read_ids(&h).unwrap();
        assert!(ids.contains(&3));
        assert_eq!(ids[54 * 64 + 32], 255);
        assert_eq!(ids[16 * 64 + 32], 3);
        let alpha = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 0]));
        let cutout = w
            .upload(&h, &quad(0.2, 255, -0.8, 0.8), Some(&alpha))
            .unwrap();
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&a, &cutout], &light).unwrap();
        assert_eq!(w.read_ids(&h).unwrap()[32 * 64 + 32], 4);
        let mut pose = Mat4::IDENTITY;
        pose.0[3] = 3.;
        a.pose(&h, pose, None).unwrap();
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&a], &light).unwrap();
        assert!(w.read_ids(&h).unwrap().iter().all(|&id| id == 255));
        pose.0[0] = 2.;
        assert!(a.pose(&h, pose, None).is_ok());
        pose.0[0] = 0.;
        assert!(a.pose(&h, pose, None).is_err());
        a.pose(&h, Mat4::IDENTITY, None).unwrap();
        h.resize(96, 48);
        h.begin_frame([0; 4]).unwrap();
        w.render(&mut h, &[&a], &light).unwrap();
        let ids = w.read_ids(&h).unwrap();
        assert_eq!(ids.len(), 96 * 48);
        assert_eq!(ids[24 * 96 + 48], 4);
    }

    /// **A room's passes are timed when the profile asks** (the hardware
    /// previews' step 0): every pass of the room's frame a row of the GPU's
    /// own timers, the room's draws and the focused Mech's apart, and the
    /// rows summing to the frame's span. Run with `MERCS_SELFTEST_PROFILE=1`,
    /// which is what gives the device its timestamp queries.
    #[test]
    #[ignore = "requires a working GPU adapter; run with MERCS_SELFTEST_PROFILE=1"]
    fn gpu_a_rooms_passes_are_timed_with_the_mech_apart() {
        assert!(
            std::env::var_os("MERCS_SELFTEST_PROFILE").is_some(),
            "run with MERCS_SELFTEST_PROFILE=1"
        );
        let mut h = Hardware::headless(64, 64).expect("GPU adapter");
        let mut w = World::new(&h).expect("world pipelines");
        let room = w.upload(&h, &quad(0.7, 255, -0.8, 0.8), None).unwrap();
        let mech = w.upload(&h, &quad(0.3, 4, -0.4, 0.4), None).unwrap();
        w.timed_split = [1, 2];
        let light = CameraLight {
            view_projection: Mat4::IDENTITY,
            shadow_projection: Mat4::IDENTITY,
            eye: [0., 0., 3.],
            direction: [0., 0., -1.],
            key: [1.; 3],
            ambience: [0.; 4],
            ambient: [0.1; 3],
            fog_density: 0.,
            shadows: true,
        };
        for _ in 0..6 {
            h.begin_frame([0; 4]).unwrap();
            w.render(&mut h, &[&room, &mech], &light).unwrap();
            h.present().unwrap();
            h.wait().unwrap();
            h.gpu_timer_frame();
        }
        let report = h.gpu_timer_report();
        println!("{}", report.join("\n"));
        let row = |label: &str| {
            report
                .iter()
                .find(|l| l.starts_with(&format!("row \"{label}\" mean ")))
                .unwrap_or_else(|| panic!("no row {label:?} in {report:#?}"))
                .split_whitespace()
                .nth(label.split_whitespace().count() + 2)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap()
        };
        assert!(row("shell: colour, the room") > 0.);
        assert!(row("shell: colour, the Mech") > 0.);
        assert!(row("shell: hard shadows, the Mech") > 0.);
        assert!(row("shell: post chain and display") > 0.);
        let span = row("frame span");
        let sum = row("sum of rows");
        assert!((span - sum).abs() < 1e-3, "span {span} against rows {sum}");
    }

    /// The meshes' rows split where the room's end and the Mech's end;
    /// a world nobody split is the room's throughout.
    #[test]
    fn a_meshs_row_is_the_rooms_the_mechs_or_the_others() {
        let rows = [Part::ShellRoom, Part::ShellMech, Part::ShellOthers];
        let row = |split, i| split_row(split, i, rows);
        assert_eq!(row([2, 4], 0), Part::ShellRoom);
        assert_eq!(row([2, 4], 1), Part::ShellRoom);
        assert_eq!(row([2, 4], 2), Part::ShellMech);
        assert_eq!(row([2, 4], 3), Part::ShellMech);
        assert_eq!(row([2, 4], 4), Part::ShellOthers);
        // A Mech left undrawn: the room's, then the others' at once.
        assert_eq!(row([2, 2], 2), Part::ShellOthers);
        assert_eq!(row([usize::MAX; 2], 1000), Part::ShellRoom);
    }

    /// **A second room renderer on one device** (the hardware previews'
    /// question of a studio of its own): two `World`s, each with its own
    /// shadow maps and targets, each draw whole frames on the same device,
    /// and one's picking target is left as it drew it by the other's frame.
    /// But the second is refused in a frame the first has drawn: a world's
    /// render must be the frame's first pass, and its post chain writes the
    /// frame itself. A studio on a second `World` needs a render into a
    /// target of its own.
    #[test]
    #[ignore = "requires a working GPU adapter"]
    fn gpu_two_worlds_share_a_device_but_not_a_frame() {
        let mut h = Hardware::headless(64, 64).expect("GPU adapter");
        let mut a = World::new(&h).expect("world pipelines");
        let mut b = World::new(&h).expect("a second world's pipelines");
        let left = a.upload(&h, &quad(0.5, 4, -0.8, 0.), None).unwrap();
        let right = b.upload(&h, &quad(0.5, 3, 0., 0.8), None).unwrap();
        let light = CameraLight {
            view_projection: Mat4::IDENTITY,
            shadow_projection: Mat4::IDENTITY,
            eye: [0., 0., 3.],
            direction: [0., 0., -1.],
            key: [1.; 3],
            ambience: [0.; 4],
            ambient: [0.1; 3],
            fog_density: 0.,
            shadows: true,
        };
        for _ in 0..3 {
            h.begin_frame([0; 4]).unwrap();
            a.render(&mut h, &[&left], &light).unwrap();
            assert!(
                b.render(&mut h, &[&right], &light).is_err(),
                "a second world drew into a frame the first had drawn"
            );
            h.present().unwrap();
            h.wait().unwrap();
            let ids = a.read_ids(&h).unwrap();
            assert_eq!((ids[32 * 64 + 16], ids[32 * 64 + 48]), (4, 255));
            h.begin_frame([0; 4]).unwrap();
            b.render(&mut h, &[&right], &light).unwrap();
            h.present().unwrap();
            h.wait().unwrap();
            let ids = b.read_ids(&h).unwrap();
            assert_eq!((ids[32 * 64 + 16], ids[32 * 64 + 48]), (255, 3));
            let ids = a.read_ids(&h).unwrap();
            assert_eq!(ids[32 * 64 + 16], 4, "the first world's target was touched");
        }
    }

    /// A flat plane wider than the frame at `z`: no edge in view for a
    /// jitter to move, so a room of it draws the same picture every frame.
    fn plane(z: f32) -> Mesh {
        Mesh {
            vertices: [(-3., -3.), (3., -3.), (3., 3.), (-3., 3.)]
                .into_iter()
                .map(|(x, y)| Vertex {
                    position: [x, y, z],
                    normal: [0., 0., 1.],
                    colour: [0.2, 0.5, 0.3, 0.],
                    uv: [0., 0.],
                    section: 255,
                })
                .collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    /// **A preview studio draws its Mech into its lane and nowhere else**
    /// (ADR 0310). A room draws the frame first; a studio's world then
    /// draws a Mech alone into a lane of it, at the lane's size, over the
    /// interface's underlay there: outside the lane the frame is the
    /// room's to the byte; inside, the underlay lies over the room where
    /// the Mech is not, the Mech over both where it is, and its edges are
    /// part-covered (its multisampled coverage); the studio's own picking
    /// target holds the Mech's section. The room's next frame is the same
    /// to the byte as before the studio drew: the studio touched nothing of
    /// the room's. And the studio refuses a lane past the frame, as a room
    /// refuses the studio's draw.
    #[test]
    #[ignore = "requires a working GPU adapter"]
    fn gpu_a_studio_draws_its_mech_into_its_lane_and_nothing_else() {
        use mercs_render::device::Device as _;
        let _watch = watchdog("the studio's GPU test");
        let (width, height) = (64u32, 64u32);
        let lane = [16u32, 8, 32, 32];
        let mut h = Hardware::headless(width, height).expect("GPU adapter");
        let mut room = World::new(&h).expect("the room's pipelines");
        let mut studio = World::studio(&h, 4, (lane[2], lane[3])).expect("the studio's pipelines");
        let floor = room.upload(&h, &plane(0.7), None).unwrap();
        let mech = studio.upload(&h, &quad(0.5, 4, -0.4, 0.4), None).unwrap();
        let light = CameraLight {
            view_projection: Mat4::IDENTITY,
            shadow_projection: Mat4::IDENTITY,
            eye: [0., 0., 3.],
            direction: [0., 0., -1.],
            key: [1.; 3],
            ambience: [0.; 4],
            ambient: [0.1; 3],
            fog_density: 0.,
            shadows: true,
        };
        // The room lit by its ambient alone: no highlight for its jitter
        // to move, so its frames are the same to the byte.
        let room_light = CameraLight {
            key: [0.; 3],
            ambient: [0.5; 3],
            ..light
        };
        // Half-transparent red, premultiplied, as the interface's layer is.
        let underlay = [64u8, 0, 0, 128].repeat((lane[2] * lane[3]) as usize);
        let frame = |h: &mut Hardware, room: &mut World, with: Option<&mut World>| {
            h.begin_frame([0, 0, 0, 255]).unwrap();
            room.render(h, &[&floor], &room_light).unwrap();
            h.frame_boundary();
            if let Some(studio) = with {
                studio.set_underlay(h, (lane[2], lane[3]), &underlay, 7);
                studio.render_studio(h, &[&mech], &light, lane).unwrap();
            }
            h.present().unwrap();
            h.wait().unwrap();
            h.read_back().unwrap().colour
        };
        let before = frame(&mut h, &mut room, None);
        let with = frame(&mut h, &mut room, Some(&mut studio));
        let again = frame(&mut h, &mut room, Some(&mut studio));
        let after = frame(&mut h, &mut room, None);
        assert_eq!(
            before, after,
            "the room's frame changed after the studio drew"
        );
        assert_eq!(
            with, again,
            "the studio's picture is not the same frame to frame"
        );
        let inside = |x: u32, y: u32| {
            (lane[0]..lane[0] + lane[2]).contains(&x) && (lane[1]..lane[1] + lane[3]).contains(&y)
        };
        let at = |x: u32, y: u32| (y * width + x) as usize;
        let outside_changed = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| !inside(x, y) && before[at(x, y)] != with[at(x, y)])
            .count();
        assert_eq!(outside_changed, 0, "the studio drew outside its lane");
        // The underlay over the room, where the Mech is not: the lane's
        // corner.
        let room_texel = before[at(lane[0] + 1, lane[1] + 1)];
        let over = |c: u8, u: u8| u16::from(u) + u16::from(c) * 127 / 255;
        let corner = with[at(lane[0] + 1, lane[1] + 1)];
        for (channel, u) in [64u8, 0, 0].into_iter().enumerate() {
            let want = over(room_texel[channel], u);
            assert!(
                (i32::from(corner[channel]) - i32::from(want)).abs() <= 2,
                "the underlay over the room: {corner:?} against {want} in {channel}"
            );
        }
        // The Mech in the lane's middle, unlike the underlay's corner.
        let middle = with[at(lane[0] + 16, lane[1] + 16)];
        assert_ne!(middle, corner, "no Mech in the lane's middle");
        // Its edges part-covered: a pixel along its row neither the
        // underlay's nor the Mech's.
        let row = lane[1] + 16;
        let between = (lane[0]..lane[0] + lane[2])
            .map(|x| with[at(x, row)])
            .filter(|p| {
                let far = |a: [u8; 4], b: [u8; 4]| (0..3).any(|c| a[c].abs_diff(b[c]) > 4);
                far(*p, middle) && far(*p, corner)
            })
            .count();
        assert!(
            between >= 2,
            "no part-covered edge pixels along the Mech's row: {between}"
        );
        let ids = studio.read_ids(&h).unwrap();
        assert_eq!(ids.len(), (lane[2] * lane[3]) as usize);
        assert_eq!(
            ids[16 * lane[2] as usize + 16],
            4,
            "the Mech's section in the studio's IDs"
        );
        // A lane past the frame, and a room asked to draw as a studio.
        h.begin_frame([0, 0, 0, 255]).unwrap();
        assert!(
            studio
                .render_studio(&mut h, &[&mech], &light, [40, 40, 32, 32])
                .is_err()
        );
        assert!(room.render_studio(&mut h, &[&floor], &light, lane).is_err());
        h.present().unwrap();
        h.wait().unwrap();
    }

    /// The studio's Mech (a quad of section 4) under a key from straight
    /// above, into a 32-pixel lane of a 64-pixel frame: the frame read back.
    fn studio_frame(h: &mut Hardware, studio: &mut World, mech: &ResidentMesh) -> Vec<[u8; 4]> {
        use mercs_render::device::Device as _;
        let light = CameraLight {
            view_projection: Mat4::IDENTITY,
            shadow_projection: Mat4::IDENTITY,
            eye: [0., 0., 3.],
            direction: [0., 0., -1.],
            key: [1.; 3],
            ambience: [0.; 4],
            ambient: [0.05; 3],
            fog_density: 0.,
            shadows: true,
        };
        h.begin_frame([0, 0, 0, 255]).unwrap();
        h.frame_boundary();
        studio
            .render_studio(h, &[mech], &light, [16, 16, 32, 32])
            .unwrap();
        h.present().unwrap();
        h.wait().unwrap();
        h.read_back().unwrap().colour
    }

    /// **A studio's room casters shadow its sun and are never drawn**
    /// (ADR 0310's shadowed sun): a caster between the light and the left
    /// half of the Mech darkens that half alone; the caster itself is not
    /// in the picture (the right half, and the Mech's IDs, are as without
    /// it). The control: without casters both halves are alike.
    #[test]
    #[ignore = "requires a working GPU adapter"]
    fn gpu_a_studios_room_casters_shadow_its_sun_and_are_not_drawn() {
        let _watch = watchdog("the studio's casters GPU test");
        let mut h = Hardware::headless(64, 64).expect("GPU adapter");
        let mut open = World::studio(&h, 4, (32, 32)).expect("the studio's pipelines");
        let mut shadowed = World::studio(&h, 4, (32, 32)).expect("a second studio");
        let mech = open.upload(&h, &quad(0.5, 4, -0.6, 0.6), None).unwrap();
        let mech_too = shadowed.upload(&h, &quad(0.5, 4, -0.6, 0.6), None).unwrap();
        // Nearer the light than the Mech, over its left half only.
        let caster = shadowed
            .upload(&h, &quad(0.2, 255, -0.8, 0.), None)
            .unwrap();
        shadowed.set_room_casters(&h, vec![caster]);
        let a = studio_frame(&mut h, &mut open, &mech);
        let b = studio_frame(&mut h, &mut shadowed, &mech_too);
        let at = |x: u32, y: u32| (y * 64 + x) as usize;
        let level = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
        // The lane's left and right quarters, on its middle row.
        let (left, right) = (at(16 + 8, 32), at(16 + 24, 32));
        println!(
            "open {:?} {:?}, shadowed {:?} {:?}",
            a[left], a[right], b[left], b[right]
        );
        assert!(
            level(a[left]).abs_diff(level(a[right])) <= 6,
            "the control's halves differ"
        );
        assert!(
            level(b[left]) + 60 < level(b[right]),
            "the caster's half is not in its shadow: {:?} against {:?}",
            b[left],
            b[right]
        );
        assert!(
            level(b[right]).abs_diff(level(a[right])) <= 6,
            "the lit half changed: the caster was drawn or shadowed it"
        );
        let ids = shadowed.read_ids(&h).unwrap();
        assert_eq!(ids[16 * 32 + 8], 4, "the caster was drawn into the IDs");
        assert!(shadowed.studio_bytes() > open.studio_bytes() + 2048 * 2048 * 4 - 1);
    }

    /// **A studio at a reduced render scale fills its lane** (the rooms'
    /// rule on Android, `studio_scale`): its picture is the lane's size at
    /// the scale, and the Mech covers the lane where it did at full size,
    /// read across it. At a scale of 1 the picture is the lane's own.
    #[test]
    #[ignore = "requires a working GPU adapter"]
    fn gpu_a_studio_at_a_reduced_scale_fills_its_lane() {
        let _watch = watchdog("the studio's scale GPU test");
        let mut h = Hardware::headless(64, 64).expect("GPU adapter");
        let mut full = World::studio(&h, 4, (32, 32)).expect("the studio's pipelines");
        full.set_studio_scale(1.);
        let mut reduced = World::studio(&h, 4, (32, 32)).expect("a second studio");
        reduced.set_studio_scale(0.5);
        let mech = full.upload(&h, &quad(0.5, 4, -0.6, 0.6), None).unwrap();
        let mech_too = reduced.upload(&h, &quad(0.5, 4, -0.6, 0.6), None).unwrap();
        let a = studio_frame(&mut h, &mut full, &mech);
        let b = studio_frame(&mut h, &mut reduced, &mech_too);
        assert_eq!(full.studio_picture(), (32, 32));
        assert_eq!(reduced.studio_picture(), (16, 16), "the picture at half");
        // Pixels at least half the Mech's level (149 here): the edge where
        // the coverage is half, wherever the bilinear read feathers it.
        let lit = |f: &[[u8; 4]]| f.iter().filter(|p| p[0] > 74).count();
        let (n_full, n_reduced) = (lit(&a), lit(&b));
        println!("Mech pixels: full {n_full}, at half {n_reduced}");
        assert!(n_full > 300, "no Mech at full size: {n_full}");
        assert!(
            n_reduced.abs_diff(n_full) * 5 < n_full,
            "the half picture does not fill the lane: {n_reduced} against {n_full}"
        );
        let middle = (32 * 64 + 32) as usize;
        assert!(b[middle][0] > 8, "no Mech at the lane's middle");
        assert_eq!(
            studio_target((962, 962), REDUCED_SCALE),
            (645, 645),
            "the phone's scale"
        );
        assert_eq!(studio_target((962, 880), 1.), (962, 880));
        assert_eq!(studio_scale_of(None, false), 1.);
        assert_eq!(studio_scale_of(None, true), REDUCED_SCALE);
        assert_eq!(studio_scale_of(Some(2.), false), 1., "never supersampled");
        assert_eq!(studio_scale_of(Some(0.5), true), 0.5);
    }

    /// A GPU test's guard: abort after two minutes rather than leave the
    /// machine's GPU held (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    /// **The studio's shaders compile** (naga, no device): its resolve,
    /// which keeps the coverage, and its placing pass.
    #[test]
    fn the_studios_shaders_validate() {
        for (name, source) in [
            (
                "shell_studio_resolve.wgsl",
                include_str!("shell_studio_resolve.wgsl"),
            ),
            ("shell_studio.wgsl", include_str!("shell_studio.wgsl")),
        ] {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }

    /// The studio's rows: its Mech's passes one row, its post chain the
    /// placing; a room's rows its own.
    #[test]
    fn a_studios_passes_are_its_own_rows() {
        assert_eq!(studio_row(false, Part::ShellMech), Part::ShellMech);
        assert_eq!(studio_row(false, Part::ShellPost), Part::ShellPost);
        assert_eq!(studio_row(true, Part::ShellRoom), Part::StudioMech);
        assert_eq!(studio_row(true, Part::ShellShadowMech), Part::StudioMech);
        assert_eq!(studio_row(true, Part::ShellPost), Part::StudioPlace);
    }
}
