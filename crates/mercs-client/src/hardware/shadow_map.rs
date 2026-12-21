//! **Modern shadows on the device** (N18 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0045, *Modern shadows*;
//! the fit is `mercs_render::shadow`).
//!
//! **One map a frame, shared by every view.** The client records the
//! frame's shadow casters once, a cascade at a time, between
//! [`Hardware::begin_shadow_casters`] and [`Hardware::end_shadow_casters`],
//! through the same calls that draw the world (`draw_world`,
//! `draw_resident`, `draw_terrain`, `draw_instances`) with the cascade's
//! light camera in place of a view's, plus the stage's own faces
//! ([`Hardware::draw_shadow_faces`]). Everything recorded inside the
//! bracket is drawn, before the frame's render pass and in the same
//! submission, into that cascade's layer of one depth texture array, by
//! each path's **caster pipeline**: its own vertex stage, depth alone, a
//! slope-scaled bias, and a fragment stage only where a texel's alpha cuts
//! the surface (a keyed world face, a prop's cut-out leaf). Then every view,
//! a headset's two eyes alike, reads that one map.
//!
//! **Receivers** read it in their frame block's `ShadowTerms`
//! ([`Hardware::set_shadow_terms`]) and through two bindings of their group
//! 0 ([`MAP_BINDING`], [`COMPARE_BINDING`]), with `shadow_receive.wgsl`
//! appended to their source: the resident world, the remade Mechs, the
//! ground relief, the props, and the stage's own opaque faces, which arrive
//! as screen positions and are found again in the world by the view's
//! inverse ([`Hardware::set_stage_receives`]).
//!
//! **The levers** (`MERCS_SHADOWS`, [`asked`]; the map's shape,
//! [`settings`]). With `draped` or `off` the map is one texel and nothing
//! here draws; the frame is the launch base's.
//!
//! Self-contained within the device, as `world.rs` is: the examples include
//! `hardware.rs` by path.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::{Command, Hardware};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::Viewport;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{Face, MAX_FACE_CORNERS};
use mercs_render::shadow::{
    FitShape, HeldLayer, MAX_CASCADES, ShadowSettings, ShadowTerms, device_clip,
};
use std::num::NonZeroU64;
use std::ops::Range;

/// L12g's instrument: each drawn layer's hash, `MERCS_SHADOW_DIGEST`.
#[path = "shadow_digest.rs"]
pub mod digest;

/// `MERCS_SHADOWS=modern|draped|off`; see [`asked`].
pub const LEVER: &str = "MERCS_SHADOWS";
/// `MERCS_SHADOW_FIT=eye|view` (N19): the cascades' spheres about the eye
/// (the default), or about their slices of the views' cone (N18's fit, the
/// control, whose cascades move with the view).
pub const FIT_LEVER: &str = "MERCS_SHADOW_FIT";
/// The map's depth format, unless [`FORMAT_LEVER`] says otherwise.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// **`MERCS_SHADOW_FORMAT=d16|d32`** (the Mali lane's second session): the
/// map's depth in 16 bits, half the bytes a tile-based GPU writes for every
/// layer drawn and half of what every receiver's reads fetch, or in
/// [`FORMAT`]'s 32. Unset: 32, and **16 on Android** (the owner's word on
/// the stills and the phone's figures, 2026-11-30: his recorded flight's
/// frame 0.4 ms cheaper quiet and 0.5 in the fight, the map's own row 1.18
/// to 0.70 and 2.91 to 2.46). The casters' bias is the same either way,
/// their slope's alone: a constant step or two more was tried and lost a
/// Mech's fine shadows on itself, and without it the desktop's stills of a
/// city, a hill and a night scene differ from the 32-bit map's in under
/// 0.05 % of their pixels.
pub const FORMAT_LEVER: &str = "MERCS_SHADOW_FORMAT";

/// The lever's word: `d16` or `d32`; unset or any other, the platform's.
#[must_use]
pub fn format_of(word: Option<&str>) -> wgpu::TextureFormat {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("d16") => wgpu::TextureFormat::Depth16Unorm,
        Some("d32") => FORMAT,
        _ if cfg!(target_os = "android") => wgpu::TextureFormat::Depth16Unorm,
        _ => FORMAT,
    }
}

/// **The map's depth format in force** ([`FORMAT_LEVER`]), read once.
#[must_use]
pub fn format() -> wgpu::TextureFormat {
    static READ: std::sync::OnceLock<wgpu::TextureFormat> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let format = format_of(std::env::var(FORMAT_LEVER).ok().as_deref());
        if format != FORMAT {
            println!("shadow map: its depth in 16 bits ({FORMAT_LEVER}=d32 for 32)");
        }
        format
    })
}
/// **A blast's cube's tiles** in its layer, across and down
/// (`shadow_receive.wgsl`'s `BLAST_TILE_*`).
pub const BLAST_TILES: [u32; 2] = [3, 2];
/// Where a receiver's group 0 binds the map and its comparing sampler.
pub const MAP_BINDING: u32 = 14;
pub const COMPARE_BINDING: u32 = 15;
/// The receivers' terms, appended to every variant of a world shader whose
/// frame block carries them.
pub const TERMS: &str = include_str!("shadow_terms.wgsl");
/// The receivers' shared WGSL, appended after [`TERMS`] to each variant
/// that draws shadows.
pub const RECEIVE: &str = include_str!("shadow_receive.wgsl");

/// `MERCS_SHADOW_FILTER=gather|taps` (N19): the receivers' tent read by four
/// gathers of its texels (the default) or by its nine bilinear comparisons
/// (N18's, the control).
pub const FILTER_LEVER: &str = "MERCS_SHADOW_FILTER";

/// **Whether the receivers read the tent by gathers** (N19): unless the
/// filter lever asks for the taps, or the softness lever widens the tent
/// past the one texel a gather's footprint is laid out for.
#[must_use]
pub fn gathers(lookup: &dyn Fn(&str) -> Option<String>) -> bool {
    let taps = lookup(FILTER_LEVER).is_some_and(|v| v.trim().eq_ignore_ascii_case("taps"));
    !taps && (settings_from(lookup).softness - 1.0).abs() < 1e-6
}

/// [`TERMS`], with [`RECEIVE`] after it where `receives`, its filter chosen
/// by [`gathers`].
#[must_use]
pub fn receiving(receives: bool) -> String {
    if receives {
        format!(
            "{TERMS}const SEARCHLIGHT: bool = {};\nconst SHADOW_GATHER: bool = {};\n{RECEIVE}",
            // The tests exercise it whatever the process's variable says.
            cfg!(test) || searchlight_compiled(std::env::var(SEARCHLIGHT_LEVER).ok().as_deref()),
            gathers(&|name| std::env::var(name).ok())
        )
    } else {
        // A variant that reads no shadows still lights by every point
        // light: the blast's cube says nothing there.
        format!("{TERMS}{BLAST_UNSHADOWED}")
    }
}

/// `MERCS_SEARCHLIGHT`: the searchlight's switch (`searchlight.rs`), and
/// whether its term is in the receivers' text.
pub const SEARCHLIGHT_LEVER: &str = "MERCS_SEARCHLIGHT";

/// **Whether the receivers carry the searchlight's term**, by
/// [`SEARCHLIGHT_LEVER`]'s word: standard in Enhanced (ADR 0314), so unless
/// it says `off`, the way back to a build without it.
#[must_use]
pub fn searchlight_compiled(word: Option<&str>) -> bool {
    !word.is_some_and(|value| value.trim().eq_ignore_ascii_case("off"))
}

/// `blast_lit` for the variants that draw no shadows: every light whole.
const BLAST_UNSHADOWED: &str = "
const SEARCHLIGHT: bool = false;
fn searchlight(s: ShadowTerms, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}
fn blast_lit(s: ShadowTerms, light: vec3<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    return 1.0;
}
";

/// **`MERCS_SHADOW_TERMS=inplace|copied`** (the M2's fights, 2026-10-28):
/// the receivers' functions read the shader's own terms where its frame
/// block holds them (`terms`, as [`receiving_at`] is told) rather than
/// the copy each is handed. Their arithmetic is the same, and the Catapult's
/// stills are the same to the byte, but on the M2 the copy of the whole
/// `ShadowTerms` cost every receiving fragment: in place, the owner's
/// recorded fight went from about 31.1 ms a frame to 21.7, and its quiet
/// flight from 20.4 to 17.1. **In place by default since 2026-10-30**
/// (item 17, the owner's go): on the GTX 960 it took a city frame's GPU
/// time from 32.1 ms to 17.8 (the world's faces 13.5 to 4.7), its 16 stills
/// the same to the byte; on the 3090 within 0.2 ms either way. `copied`
/// reads the copy, as before.
pub const TERMS_LEVER: &str = "MERCS_SHADOW_TERMS";

/// Whether [`TERMS_LEVER`] leaves the terms read in place.
#[must_use]
pub fn terms_in_place() -> bool {
    in_place_chosen(std::env::var(TERMS_LEVER).ok().as_deref())
}

/// In place unless `word` says `copied`.
#[must_use]
pub fn in_place_chosen(word: Option<&str>) -> bool {
    !word.is_some_and(|v| v.trim().eq_ignore_ascii_case("copied"))
}

/// [`receiving`] for a shader whose frame block holds the view's terms at
/// `terms` (`frame.shadow`, say): under [`terms_in_place`], every read of
/// a function's `s` reads `terms` instead ([`in_place`]).
#[must_use]
pub fn receiving_at(receives: bool, terms: &str) -> String {
    let text = receiving(receives);
    if receives && terms_in_place() {
        in_place(&text, terms)
    } else {
        text
    }
}

/// `text` with each `s.` that begins a name (no letter, digit or `_` before
/// it) read as `terms.`: the shared functions' handed terms, read where the
/// shader holds them. The parameter stays, unread.
#[must_use]
pub fn in_place(text: &str, terms: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1024);
    let mut previous: Option<char> = None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let starts_name = previous.is_none_or(|p| !(p.is_ascii_alphanumeric() || p == '_'));
        if starts_name && rest.starts_with("s.") {
            out.push_str(terms);
            out.push('.');
            rest = &rest[2..];
            previous = Some('.');
            continue;
        }
        out.push(c);
        previous = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}
/// The stage's faces' caster.
const FACES_SHADER: &str = include_str!("shadow_faces.wgsl");
/// One caster block a slot: a matrix, at the uniform alignment.
const CASTER_SLOT: u64 = 256;
const CASTER_SIZE: u64 = 64;
/// A caster vertex: a position about the frame's eye.
const FACE_STRIDE: u64 = 12;

/// **What `MERCS_SHADOWS` asks for**: the modern map, the original's draped
/// shadows, none at all, or (unset, or the old `on`) the preset's choice:
/// modern under Enhanced, draped under Classic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Modern,
    Draped,
    Off,
    Preset,
}

impl Asked {
    #[must_use]
    pub fn from_word(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("modern" | "map" | "maps") => Self::Modern,
            Some("draped" | "drape" | "original" | "classic") => Self::Draped,
            // The original's option's own word, and only it, as before.
            Some("off") => Self::Off,
            _ => Self::Preset,
        }
    }
}

/// **`MERCS_SHADOWS_SKIP=<passes>`**, for measuring (the M2's fights,
/// 2026-10-28: the shadows cost about 4.8 ms of a fight against 1.7 of
/// quiet flight, and the maps' own passes little of it): the receivers
/// named, any of `world`, `ground`, `remade`, `dressing` and `cockpit`
/// separated by commas, read no map, the maps drawn as before, so a replay
/// timed with each left out says which carries the cost. Not a setting.
/// Unset, every receiver reads it.
#[must_use]
pub fn receiver_skipped(pass: &str) -> bool {
    static SKIP: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| {
        std::env::var("MERCS_SHADOWS_SKIP")
            .map(|v| {
                v.split(',')
                    .map(|p| p.trim().to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    })
    .iter()
    .any(|p| p == pass)
}

/// **Where a shadow lever's word comes from**: the environment, or the
/// look-up the client installs at its start ([`install_words`]:
/// `graphics_settings::word`, the environment's word and under it the one
/// the machine's quality rows give, ADR 0189). This module is built into
/// the examples too, which have no settings, so it does not name them.
/// The interior's own lights' reach is read through it as well (ADR 0190).
static WORDS: std::sync::OnceLock<fn(&str) -> Option<String>> = std::sync::OnceLock::new();

/// Install the client's look-up for the shadow levers' words, once.
pub fn install_words(lookup: fn(&str) -> Option<String>) {
    let _ = WORDS.set(lookup);
}

pub(crate) fn word(name: &str) -> Option<String> {
    match WORDS.get() {
        Some(lookup) => lookup(name),
        None => std::env::var(name).ok(),
    }
}

/// The lever's word, read each time (a test sets it).
#[must_use]
pub fn asked() -> Asked {
    Asked::from_word(word(LEVER).as_deref())
}

/// **The map's shape from the levers**, each falling back to
/// [`ShadowSettings::default`]: `MERCS_SHADOW_CASCADES` (1 to 4),
/// `MERCS_SHADOW_SIZE` (texels a side, 256 to 8192), `MERCS_SHADOW_DISTANCE`
/// (metres), `MERCS_SHADOW_SPLIT` (0 even to 1 logarithmic) and
/// `MERCS_SHADOW_SOFTNESS` (the filter's radius in texels); N19's
/// [`FIT_LEVER`] and `MERCS_SHADOW_REFRESH` (frames between the last
/// cascade's redraws, 1 to 4; 2).
#[must_use]
pub fn settings_from(lookup: &dyn Fn(&str) -> Option<String>) -> ShadowSettings {
    let mut s = ShadowSettings::default();
    let number = |name: &str| {
        lookup(name)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
    };
    if let Some(v) = number("MERCS_SHADOW_CASCADES") {
        s.cascades = (v.round() as usize).clamp(1, MAX_CASCADES);
    }
    if let Some(v) = number("MERCS_SHADOW_SIZE") {
        s.size = (v.round() as u32).clamp(256, 8192);
    }
    if let Some(v) = number("MERCS_SHADOW_DISTANCE") {
        // Metres, as the owner reads distances; the world's units are
        // centimetres.
        s.distance = (v * 100.0).clamp(2_000.0, 1_000_000.0);
    }
    if let Some(v) = number("MERCS_SHADOW_SPLIT") {
        s.split = v.clamp(0.0, 1.0);
    }
    if let Some(v) = number("MERCS_SHADOW_SOFTNESS") {
        s.softness = v.clamp(0.25, 4.0);
    }
    if let Some(shape) = lookup(FIT_LEVER).as_deref().and_then(FitShape::from_word) {
        s.shape = shape;
    }
    if let Some(v) = number("MERCS_SHADOW_REFRESH") {
        // Frames between the last cascade's redraws: 1 every frame.
        s.refresh = (v.round() as u32).clamp(1, 4);
    }
    s
}

#[must_use]
pub fn settings() -> ShadowSettings {
    settings_from(&word)
}

/// **The shadow map** the device holds: one depth texture of a layer a
/// cascade, its layers' views to draw into, the whole array's to read, the
/// comparing sampler, and the stage's faces' caster. One texel and no
/// settings where the levers turn modern shadows off.
pub(super) struct ShadowMap {
    pub(super) settings: Option<ShadowSettings>,
    texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
    pub(super) compare: wgpu::Sampler,
    /// One texel of the map's format, bound in the casters' groups.
    stand_in: wgpu::TextureView,
    faces: FacesCaster,
    /// L12g: the layers' digest, where `MERCS_SHADOW_DIGEST` asks.
    digest: Option<digest::Digest>,
}

/// The stage's faces' caster: its pipeline, its block's layout and group,
/// and the buffers a pass's faces and blocks go up in.
struct FacesCaster {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    vertices: wgpu::Buffer,
}

/// **Every caster pipeline's depth**: the map's format, written and tested
/// less-or-equal, pushed back by the surface's own slope so a lit face does
/// not shadow itself where its depth and the map's quantise apart.
#[must_use]
pub(super) fn caster_depth() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: format(),
        depth_write_enabled: true,
        depth_compare: wgpu::CompareFunction::LessEqual,
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState {
            constant: 0,
            slope_scale: 1.5,
            clamp: 0.0,
        },
    }
}

/// Every caster's primitive state: triangles, both faces (a thin wall casts
/// whichever side faces the light).
#[must_use]
pub(super) fn caster_primitive() -> wgpu::PrimitiveState {
    wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        cull_mode: None,
        ..wgpu::PrimitiveState::default()
    }
}

/// **The two bindings a receiver's group 0 lays out** for the map, seen by
/// the fragment stage.
#[must_use]
pub(super) fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: MAP_BINDING,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: COMPARE_BINDING,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
    ]
}

/// **What a receiver keeps to bind the map again** when it remakes its
/// group 0 (its buffers grew): the array's view and the sampler, and a
/// one-texel stand-in for the group its casters are drawn with (a pass that
/// draws into the map may not also bind it).
#[derive(Clone, Debug)]
pub(super) struct Binding {
    pub(super) view: wgpu::TextureView,
    pub(super) compare: wgpu::Sampler,
    pub(super) stand_in: wgpu::TextureView,
}

impl Binding {
    /// The group entries for [`layout_entries`].
    #[must_use]
    pub(super) fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 2] {
        self.entries_of(&self.view)
    }

    /// The same for a group drawn inside the map's own pass: the stand-in.
    #[must_use]
    pub(super) fn caster_entries(&self) -> [wgpu::BindGroupEntry<'_>; 2] {
        self.entries_of(&self.stand_in)
    }

    fn entries_of<'a>(&'a self, view: &'a wgpu::TextureView) -> [wgpu::BindGroupEntry<'a>; 2] {
        [
            wgpu::BindGroupEntry {
                binding: MAP_BINDING,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: COMPARE_BINDING,
                resource: wgpu::BindingResource::Sampler(&self.compare),
            },
        ]
    }
}

impl ShadowMap {
    /// **The map the levers ask for**: full size unless `MERCS_SHADOWS`
    /// is `draped` or `off`, which never draw it. (Unset, the preset
    /// decides, and the client knows the preset only later, so the map is
    /// made and a Classic flight leaves it unused.)
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let settings = match asked() {
            Asked::Draped | Asked::Off => None,
            Asked::Modern | Asked::Preset => Some(settings()),
        };
        Self::with(device, settings)
    }

    pub(super) fn with(device: &wgpu::Device, settings: Option<ShadowSettings>) -> Self {
        // Each cascade's layer, and one more for a blast's cube
        // (`mercs_render::shadow::BlastShadow`), its faces as tiles.
        let (size, layers) = settings.map_or((1, 1), |s| {
            let side = s.size.min(device.limits().max_texture_dimension_2d);
            (side, s.cascades.clamp(1, MAX_CASCADES) as u32 + 1)
        });
        let settings = settings.map(|s| ShadowSettings { size, ..s });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: format(),
            usage: if settings.is_some() && digest::requested().is_some() {
                // L12g: the digest copies the layers out.
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            },
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("shadow map"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let layer_views = (0..layers)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow map layer"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..wgpu::TextureViewDescriptor::default()
                })
            })
            .collect();
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow compare"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..wgpu::SamplerDescriptor::default()
        });
        let stand_in = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map stand-in"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor {
                label: Some("shadow map stand-in"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..wgpu::TextureViewDescriptor::default()
            });
        let faces = FacesCaster::new(device);
        let digest = settings.and_then(|_| digest::Digest::new(device, size, layers));
        Self {
            settings,
            texture,
            view,
            layers: layer_views,
            compare,
            stand_in,
            faces,
            digest,
        }
    }

    /// What a receiver binds.
    #[must_use]
    pub(super) fn binding(&self) -> Binding {
        Binding {
            view: self.view.clone(),
            compare: self.compare.clone(),
            stand_in: self.stand_in.clone(),
        }
    }

    /// Whether the map is drawn at all.
    #[must_use]
    pub(super) fn live(&self) -> bool {
        self.settings.is_some()
    }
}

impl FacesCaster {
    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow faces"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(CASTER_SIZE),
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow_faces.wgsl"),
            source: wgpu::ShaderSource::Wgsl(FACES_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow faces"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow faces"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                }],
            },
            primitive: caster_primitive(),
            depth_stencil: Some(caster_depth()),
            multisample: wgpu::MultisampleState::default(),
            fragment: None,
            multiview: None,
            cache: None,
        });
        let uniforms = buffer(
            device,
            "shadow faces blocks",
            4 * CASTER_SLOT,
            wgpu::BufferUsages::UNIFORM,
        );
        let vertices = buffer(device, "shadow faces", 1 << 16, wgpu::BufferUsages::VERTEX);
        let group = Self::group_of(device, &layout, &uniforms);
        Self {
            pipeline,
            layout,
            group,
            uniforms,
            vertices,
        }
    }

    fn group_of(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniforms: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow faces"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: uniforms,
                    offset: 0,
                    size: NonZeroU64::new(CASTER_SIZE),
                }),
            }],
        })
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// **A shadow command** in the pass's list: a cascade's casters begin or
/// end, or the stage's faces cast (their block and their vertices).
#[derive(Debug)]
pub(super) enum Mark {
    Begin(u32),
    End,
    /// What follows into this tile of the layer, [`BLAST_TILES`] across
    /// and down.
    Tile(u32),
    Faces {
        block: u32,
        vertices: Range<u32>,
    },
}

/// **What a frame counts of its casters**, for the log and the evidence:
/// per cascade, the calls recorded, their triangles by path (the world, the
/// ground, the props, the remade Mechs) and the stage's faces' triangles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Census {
    pub calls: [u32; MAX_CASCADES],
    pub triangles: [[u64; 4]; MAX_CASCADES],
    pub face_triangles: [u32; MAX_CASCADES],
    /// The blast's cube by tile (ADR 0148): the calls each face drew and
    /// their triangles (the stage's faces' not among them).
    pub tile_calls: [u32; mercs_render::shadow::BLAST_FACES],
    pub tile_triangles: [u64; mercs_render::shadow::BLAST_FACES],
}

/// **`MERCS_SHADOW_TIMERS=layers|faces|kinds|kinds:<layer>`** (ADR 0148), for
/// measuring: the GPU timers' shadow map row split by layer (the cascades',
/// then the blast's cube's), by the cube's tiles, or by the casters' kind
/// (the world's, the relief ground, the props, the remade Mechs, the stage's
/// faces), in every layer or in the one named. Unset, one row, as before.
/// Not a setting; nothing drawn changes.
pub const TIMERS_LEVER: &str = "MERCS_SHADOW_TIMERS";

/// What [`TIMERS_LEVER`] asks the timers for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timers {
    Whole,
    Layers,
    Faces,
    Kinds(Option<u32>),
}

impl Timers {
    #[must_use]
    pub fn from_word(word: Option<&str>) -> Self {
        let word = word.map(|v| v.trim().to_ascii_lowercase());
        match word.as_deref() {
            Some("layers") => Self::Layers,
            Some("faces") => Self::Faces,
            Some("kinds") => Self::Kinds(None),
            Some(w) => w
                .strip_prefix("kinds:")
                .and_then(|n| n.trim().parse().ok())
                .map_or(Self::Whole, |n| Self::Kinds(Some(n))),
            None => Self::Whole,
        }
    }
}

/// [`TIMERS_LEVER`]'s word, once a run.
#[must_use]
pub fn timers() -> Timers {
    static ASKED: std::sync::OnceLock<Timers> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| Timers::from_word(std::env::var(TIMERS_LEVER).ok().as_deref()))
}

/// The row a layer's pass opens on under `timers`.
#[must_use]
fn layer_row(timers: Timers, layer: u32) -> super::gpu_timer::Part {
    use super::gpu_timer::Part;
    const LAYERS: [Part; 5] = [
        Part::ShadowLayer0,
        Part::ShadowLayer1,
        Part::ShadowLayer2,
        Part::ShadowLayer3,
        Part::ShadowLayer4,
    ];
    match timers {
        Timers::Layers => LAYERS
            .get(layer as usize)
            .copied()
            .unwrap_or(Part::ShadowMap),
        _ => Part::ShadowMap,
    }
}

/// The row a command of layer `layer`'s pass switches to under `timers`
/// (`blast` the cube's layer), or `None` to stay on the row it is on.
#[must_use]
fn command_row(
    timers: Timers,
    layer: u32,
    blast: u32,
    command: &Command,
) -> Option<super::gpu_timer::Part> {
    use super::gpu_timer::Part;
    const FACES: [Part; 6] = [
        Part::ShadowFace0,
        Part::ShadowFace1,
        Part::ShadowFace2,
        Part::ShadowFace3,
        Part::ShadowFace4,
        Part::ShadowFace5,
    ];
    match timers {
        Timers::Faces if layer == blast => match command {
            Command::Shadow(Mark::Tile(tile)) => FACES.get(*tile as usize).copied(),
            _ => None,
        },
        Timers::Kinds(only) if only.is_none_or(|n| n == layer) => match command {
            Command::World(_) => Some(Part::ShadowWorld),
            Command::Terrain(_) => Some(Part::ShadowGround),
            Command::Instanced(_) => Some(Part::ShadowProps),
            Command::Resident(_) => Some(Part::ShadowRemade),
            Command::Shadow(Mark::Faces { .. }) => Some(Part::ShadowFaces),
            _ => None,
        },
        _ => None,
    }
}

/// **The device's shadow state between frames**: the terms the next
/// receivers read, the cascade being recorded (with the viewport and terms
/// it put aside), the stage's inverse while its faces receive, the pass's
/// caster faces and blocks, and the census.
/// The frame at which the layers' redraws are said, once.
const HELD_SAID_AT: u32 = 900;

/// `MERCS_SHADOW_CENSUS=1`; see [`census_wanted`].
pub const CENSUS_LEVER: &str = "MERCS_SHADOW_CENSUS";

/// **Whether every frame's casters are said** (G7, [`CENSUS_LEVER`]), not
/// only the first's: the device's by cascade and path here, the props' by
/// layer in `modern_shadows`. An engineering instrument, off by default.
#[must_use]
pub fn census_wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(CENSUS_LEVER).is_ok_and(|v| v.trim() == "1"))
}

#[derive(Default)]
pub(super) struct Frame {
    pub(super) terms: Option<ShadowTerms>,
    recording: Option<(u32, Viewport, Option<ShadowTerms>)>,
    pub(super) stage: Option<[[f32; 4]; 3]>,
    blocks: Vec<u8>,
    vertices: Vec<u8>,
    pub(super) census: Census,
    /// Whether a frame's census has been said.
    said: bool,
    /// What each layer was last drawn for, and its age in frames (N19).
    held: [Option<HeldLayer>; MAX_CASCADES],
    /// Frames begun, and those that drew each cascade, until said once.
    frames: u32,
    drew: [u32; MAX_CASCADES],
}

impl Frame {
    /// **A frame begins**: nothing receives until a view says so, nothing
    /// is recorded, and the last frame's census is said, once a run.
    pub(super) fn next_frame(&mut self) {
        let census = std::mem::take(&mut self.census);
        if !self.said && census.calls.iter().any(|&c| c > 0) {
            println!(
                "shadow map: the first frame's casters, by cascade: {:?} calls recorded; triangles [world, ground, props, remade Mechs] {:?}; the stage's faces' triangles {:?}",
                census.calls, census.triangles, census.face_triangles
            );
            self.said = true;
        } else if census_wanted() && census.calls.iter().any(|&c| c > 0) {
            println!(
                "shadow map: a frame's casters, by cascade: {:?} calls recorded; triangles [world, ground, props, remade Mechs] {:?}; the stage's faces' triangles {:?}; the blast's cube by tile, calls {:?} triangles {:?}",
                census.calls,
                census.triangles,
                census.face_triangles,
                census.tile_calls,
                census.tile_triangles
            );
        }
        // The layers keep what they hold; a frame begins, so each is a
        // frame older.
        let mut held = self.held;
        for layer in held.iter_mut().flatten() {
            layer.age = layer.age.saturating_add(1);
        }
        let (mut frames, mut drew) = (self.frames, self.drew);
        for (count, &calls) in drew.iter_mut().zip(&census.calls) {
            *count += u32::from(calls > 0);
        }
        frames += 1;
        if frames == HELD_SAID_AT {
            println!("shadow map: over {frames} frames each cascade was drawn in {drew:?} of them");
        }
        let said = self.said;
        *self = Self {
            said,
            held,
            frames: frames.min(HELD_SAID_AT),
            drew,
            ..Self::default()
        };
    }

    /// Whether a cascade's casters are being recorded.
    #[must_use]
    pub(super) fn recording(&self) -> bool {
        self.recording.is_some()
    }

    /// The floats a receiver's frame block carries now: none while the
    /// casters are recorded, else the view's.
    #[must_use]
    pub(super) fn floats(&self) -> [f32; mercs_render::shadow::TERMS_FLOATS] {
        if self.recording.is_some() {
            return ShadowTerms::OFF;
        }
        mercs_render::shadow::floats_of(self.terms.as_ref())
    }

    /// [`Frame::floats`] for the receiving pass `pass`, none where
    /// [`receiver_skipped`] leaves it out.
    #[must_use]
    pub(super) fn floats_for(&self, pass: &str) -> [f32; mercs_render::shadow::TERMS_FLOATS] {
        if receiver_skipped(pass) {
            return ShadowTerms::OFF;
        }
        self.floats()
    }
}

/// The floats [`Hardware::push_uniform`]'s slot carries for the stage's
/// faces after its own twelve: the inverse's three rows, a flag that they
/// receive, and the view's terms.
#[must_use]
pub(super) fn stage_floats(frame: &Frame) -> Vec<f32> {
    let mut out = Vec::with_capacity(16 + mercs_render::shadow::TERMS_FLOATS);
    match frame
        .stage
        .filter(|_| frame.recording.is_none() && frame.terms.is_some())
    {
        Some(rows) => {
            out.extend(rows.iter().flatten());
            out.extend([1.0, 0.0, 0.0, 0.0]);
            out.extend(frame.floats());
        }
        None => {
            out.resize(16, 0.0);
            out.extend(ShadowTerms::OFF);
        }
    }
    out
}

/// **The stage's inverse**: rows taking `(x × w, y × w, w)` (a fragment's
/// normalised device position times its view depth, and the depth) back to
/// its place about the view's eye, from the view's projection about its eye
/// (`about_eye`, no translation): the inverse of its `x`, `y` and `w` rows'
/// linear parts. `None` for a singular one.
#[must_use]
pub fn stage_inverse(about_eye: Mat4) -> Option<[[f32; 4]; 3]> {
    let m = about_eye.0;
    let row = |r: usize| {
        [
            f64::from(m[r * 4]),
            f64::from(m[r * 4 + 1]),
            f64::from(m[r * 4 + 2]),
        ]
    };
    let a = [row(0), row(1), row(3)];
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-30 {
        return None;
    }
    let cofactor = |r: usize, c: usize| {
        let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
        let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
        a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0]
    };
    // The inverse is the adjugate (the cofactors transposed) over the
    // determinant.
    Some(std::array::from_fn(|r| {
        let mut out = [0.0f32; 4];
        for (c, value) in out.iter_mut().take(3).enumerate() {
            *value = (cofactor(c, r) / det) as f32;
        }
        out
    }))
}

impl Hardware {
    /// **The map's shape**, where this device draws modern shadows: the map
    /// is drawn and the world it holds has its casters (the Enhanced
    /// variant). `None` before a world is held.
    #[must_use]
    pub fn shadow_map_settings(&self) -> Option<ShadowSettings> {
        self.gpu
            .shadow
            .settings
            .filter(|_| self.world.as_ref().is_some_and(super::world::World::casts))
    }

    /// **Begin recording cascade `cascade`'s casters**: the draws until
    /// [`Self::end_shadow_casters`] are drawn into its layer, with the
    /// layer's whole rectangle and depth range, and read no shadow
    /// themselves. `false` (and nothing begun) where the map is not drawn,
    /// or the cascade is past its layers, or one is already begun.
    pub fn begin_shadow_casters(&mut self, cascade: u32) -> bool {
        let Some(settings) = self.gpu.shadow.settings else {
            return false;
        };
        if cascade as usize >= self.gpu.shadow.layers.len() || self.shadow.recording.is_some() {
            return false;
        }
        // Drawn again, the layer holds nothing said until the caster says.
        if let Some(slot) = self.shadow.held.get_mut(cascade as usize) {
            *slot = None;
        }
        let saved = (cascade, self.viewport, self.shadow.terms.take());
        self.shadow.recording = Some(saved);
        self.viewport = Viewport::frame(settings.size, settings.size);
        self.pass
            .commands
            .push(Command::Shadow(Mark::Begin(cascade)));
        true
    }

    /// **What layer `cascade` still holds** (N19), and its age.
    #[must_use]
    pub fn held_shadow_layer(&self, cascade: u32) -> Option<HeldLayer> {
        self.shadow.held.get(cascade as usize).copied().flatten()
    }

    /// **Say what the cascade being recorded is drawn for** (N19): only the
    /// cascade begun, and only while the map is drawn.
    pub fn hold_shadow_layer(&mut self, cascade: u32, held: HeldLayer) {
        if !matches!(self.shadow.recording, Some((c, _, _)) if c == cascade) {
            return;
        }
        if let Some(slot) = self.shadow.held.get_mut(cascade as usize) {
            *slot = Some(HeldLayer { age: 0, ..held });
        }
    }

    /// **Draw what follows into tile `tile`** of the layer being recorded
    /// ([`BLAST_TILES`]); nothing outside a recording.
    pub fn shadow_tile(&mut self, tile: u32) {
        if self.shadow.recording.is_some() {
            self.pass.commands.push(Command::Shadow(Mark::Tile(tile)));
        }
    }

    /// End the cascade begun, putting back the viewport and terms.
    pub fn end_shadow_casters(&mut self) {
        let Some((cascade, viewport, terms)) = self.shadow.recording.take() else {
            return;
        };
        // The calls this cascade recorded and their triangles, by path, for
        // the census.
        let mut calls = 0u32;
        let mut triangles = [0u64; 4];
        let begun = self
            .pass
            .commands
            .iter()
            .rposition(|c| matches!(c, Command::Shadow(Mark::Begin(_))))
            .map_or(0, |at| at + 1);
        let mut tile: Option<usize> = None;
        let mut tile_calls = [0u32; mercs_render::shadow::BLAST_FACES];
        let mut tile_triangles = [0u64; mercs_render::shadow::BLAST_FACES];
        for command in &self.pass.commands[begun..] {
            if let Command::Shadow(Mark::Tile(t)) = command {
                tile = Some(*t as usize);
                continue;
            }
            let (path, count) = match command {
                Command::World(recorded) => (0, recorded.caster_triangles()),
                Command::Terrain(recorded) => (1, recorded.caster_triangles()),
                Command::Instanced(recorded) => (2, self.instanced_caster_triangles(recorded)),
                Command::Resident(recorded) => (3, self.remade_caster_triangles(recorded)),
                Command::Shadow(Mark::Faces { .. }) => (4, 0),
                _ => continue,
            };
            calls += 1;
            if let Some(slot) = triangles.get_mut(path) {
                *slot += count;
            }
            if let Some(t) = tile.filter(|&t| t < mercs_render::shadow::BLAST_FACES) {
                tile_calls[t] += 1;
                tile_triangles[t] += count;
            }
        }
        let census = &mut self.shadow.census;
        for t in 0..mercs_render::shadow::BLAST_FACES {
            census.tile_calls[t] += tile_calls[t];
            census.tile_triangles[t] += tile_triangles[t];
        }
        if let Some(count) = census.calls.get_mut(cascade as usize) {
            *count += calls;
        }
        if let Some(slot) = census.triangles.get_mut(cascade as usize) {
            for (total, count) in slot.iter_mut().zip(triangles) {
                *total += count;
            }
        }
        self.pass.commands.push(Command::Shadow(Mark::End));
        self.viewport = viewport;
        self.shadow.terms = terms;
    }

    /// **The stage's faces cast** into the cascade being recorded, through
    /// `view_projection` about `eye`: each fanned from its first corner,
    /// its corners placed about the eye in `f64`. Nothing outside a
    /// cascade.
    pub fn draw_shadow_faces(&mut self, view_projection: Mat4, eye: Vec3, faces: &[Face]) {
        let Some((cascade, _, _)) = self.shadow.recording else {
            return;
        };
        if faces.is_empty() {
            return;
        }
        let frame = &mut self.shadow;
        let block = frame.blocks.len().div_ceil(CASTER_SLOT as usize) * CASTER_SLOT as usize;
        frame.blocks.resize(block, 0);
        for f in device_clip(view_projection) {
            frame.blocks.extend_from_slice(&f.to_le_bytes());
        }
        frame.blocks.resize(block + CASTER_SLOT as usize, 0);
        let first = (frame.vertices.len() as u64 / FACE_STRIDE) as u32;
        let (ex, ey, ez) = (f64::from(eye.x), f64::from(eye.y), f64::from(eye.z));
        let mut push = |p: Vec3| {
            for v in [
                (f64::from(p.x) - ex) as f32,
                (f64::from(p.y) - ey) as f32,
                (f64::from(p.z) - ez) as f32,
            ] {
                frame.vertices.extend_from_slice(&v.to_le_bytes());
            }
        };
        let mut triangles = 0u32;
        for face in faces {
            let corners = &face.positions[..face.corners.min(MAX_FACE_CORNERS)];
            for k in 1..corners.len().saturating_sub(1) {
                push(corners[0]);
                push(corners[k]);
                push(corners[k + 1]);
                triangles += 1;
            }
        }
        let last = (frame.vertices.len() as u64 / FACE_STRIDE) as u32;
        if let Some(count) = frame.census.face_triangles.get_mut(cascade as usize) {
            *count += triangles;
        }
        self.pass.commands.push(Command::Shadow(Mark::Faces {
            block: block as u32,
            vertices: first..last,
        }));
    }

    /// **The terms the receivers drawn after this read**, until the next
    /// call: a view's, or `None` for no shadows (every pass but a frame's
    /// views, and every frame under Classic).
    pub fn set_shadow_terms(&mut self, terms: Option<&ShadowTerms>) {
        if self.shadow.recording.is_some() {
            return;
        }
        let terms = terms.copied().filter(|_| self.gpu.shadow.live());
        if self.shadow.terms == terms {
            return;
        }
        self.shadow.terms = terms;
        if self.shadow.stage.is_some() {
            self.push_stage_uniform();
        }
    }

    /// **Whether the stage's faces drawn after this receive**, and the
    /// view's inverse they are found in the world by ([`stage_inverse`]).
    pub fn set_stage_receives(&mut self, inverse: Option<[[f32; 4]; 3]>) {
        let inverse = inverse.filter(|_| self.gpu.shadow.live());
        if self.shadow.stage == inverse {
            return;
        }
        self.shadow.stage = inverse;
        self.push_stage_uniform();
    }

    fn push_stage_uniform(&mut self) {
        let slot = self.push_uniform();
        self.pass.commands.push(Command::Uniform { slot });
    }

    /// The frame's census so far.
    #[must_use]
    pub fn shadow_census(&self) -> Census {
        self.shadow.census
    }

    /// Put the pass's caster faces and blocks in their buffers, growing
    /// them and the group when the pass outgrew them.
    pub(super) fn upload_shadow_pass(&mut self) {
        let frame = &self.shadow;
        if frame.blocks.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let faces = &mut self.gpu.shadow.faces;
        if frame.blocks.len() as u64 > faces.uniforms.size() {
            faces.uniforms = buffer(
                device,
                "shadow faces blocks",
                (frame.blocks.len() as u64).next_power_of_two(),
                wgpu::BufferUsages::UNIFORM,
            );
            faces.group = FacesCaster::group_of(device, &faces.layout, &faces.uniforms);
        }
        if frame.vertices.len() as u64 > faces.vertices.size() {
            faces.vertices = buffer(
                device,
                "shadow faces",
                (frame.vertices.len() as u64).next_power_of_two(),
                wgpu::BufferUsages::VERTEX,
            );
        }
        self.gpu
            .queue
            .write_buffer(&faces.uniforms, 0, &frame.blocks);
        if !frame.vertices.is_empty() {
            self.gpu
                .queue
                .write_buffer(&faces.vertices, 0, &frame.vertices);
        }
    }

    /// The pass's caster faces are submitted: start the next pass's.
    pub(super) fn clear_shadow_pass(&mut self) {
        self.shadow.blocks.clear();
        self.shadow.vertices.clear();
    }

    /// **Draw the pass's cascades** into their layers, ahead of the frame's
    /// render pass in the same encoder: each bracket a depth-only render
    /// pass over its layer, cleared, each recorded call through its path's
    /// caster pipeline. Nothing when the pass recorded none.
    pub(super) fn encode_shadow_map(&self, encoder: &mut wgpu::CommandEncoder) {
        // L12g: the last pass's layers, submitted since, read and hashed.
        if let Some(digest) = &self.gpu.shadow.digest {
            digest.read();
        }
        let commands = &self.pass.commands;
        if !commands
            .iter()
            .any(|c| matches!(c, Command::Shadow(Mark::Begin(_))))
        {
            return;
        }
        let map = &self.gpu.shadow;
        let Some(settings) = map.settings else {
            return;
        };
        self.gpu
            .timer
            .mark(encoder, super::gpu_timer::Part::ShadowMap);
        let timers = timers();
        let blast = settings.cascades.clamp(1, MAX_CASCADES) as u32;
        let mut i = 0;
        while i < commands.len() {
            let Command::Shadow(Mark::Begin(layer)) = &commands[i] else {
                i += 1;
                continue;
            };
            let end = commands[i + 1..]
                .iter()
                .position(|c| matches!(c, Command::Shadow(Mark::End)))
                .map_or(commands.len(), |k| i + 1 + k);
            let Some(target) = map.layers.get(*layer as usize) else {
                i = end + 1;
                continue;
            };
            // ADR 0148's split: the layer's own row, where asked.
            self.gpu.timer.mark(encoder, layer_row(timers, *layer));
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow map"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: target,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "shadow_map encode_shadow_map pass");
            let side = settings.size as f32;
            pass.set_viewport(0.0, 0.0, side, side, 0.0, 1.0);
            crate::lit_split::mark("shadow: layer begun");
            crate::lit_split::tally("n: shadow layers", 1.0);
            for command in &commands[i + 1..end] {
                // L12c: the device's counts of each caster kind's work.
                super::gpu_counts::caster(&self.gpu.device, &mut pass, command, *layer);
                if let Some(part) = command_row(timers, *layer, blast, command) {
                    self.gpu
                        .timer
                        .switch_in_pass(&self.gpu.device, &mut pass, part);
                }
                match command {
                    Command::World(recorded) => self.encode_world_caster(&mut pass, recorded),
                    Command::Resident(recorded) => self.encode_remade_caster(&mut pass, recorded),
                    Command::Terrain(recorded) => self.encode_terrain_caster(&mut pass, recorded),
                    Command::Instanced(recorded) => {
                        self.encode_instanced_caster(&mut pass, recorded);
                    }
                    Command::Shadow(Mark::Tile(tile)) => {
                        let [across, down] = BLAST_TILES;
                        let (w, h) = (side / across as f32, side / down as f32);
                        pass.set_viewport(
                            (tile % across) as f32 * w,
                            (tile / across % down) as f32 * h,
                            w,
                            h,
                            0.0,
                            1.0,
                        );
                    }
                    Command::Shadow(Mark::Faces { block, vertices }) => {
                        let faces = &map.faces;
                        pass.set_pipeline(&faces.pipeline);
                        pass.set_bind_group(0, &faces.group, &[*block]);
                        pass.set_vertex_buffer(0, faces.vertices.slice(..));
                        pass.draw(vertices.clone(), 0..1);
                    }
                    _ => {}
                }
                // The split's charge for each caster (item 17).
                let (kind, count) = match command {
                    Command::World(_) => ("shadow: world", "n: shadow world"),
                    Command::Resident(_) => ("shadow: remade", "n: shadow remade"),
                    Command::Terrain(_) => ("shadow: terrain", "n: shadow terrain"),
                    Command::Instanced(_) => ("shadow: instanced", "n: shadow instanced"),
                    Command::Shadow(Mark::Faces { .. }) => ("shadow: faces", "n: shadow faces"),
                    _ => ("shadow: other", "n: shadow other"),
                };
                crate::lit_split::mark(kind);
                crate::lit_split::tally(count, 1.0);
            }
            super::gpu_counts::end(&self.gpu.device, &mut pass);
            drop(pass);
            crate::lit_split::mark("shadow: layer ended");
            if let Some(digest) = &map.digest {
                digest.copy(encoder, &map.texture, *layer);
            }
            i = end + 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map's depth is 16 bits on Android unless the lever says.
    #[test]
    fn the_maps_format_is_the_platforms_unless_the_lever_says() {
        assert_eq!(format_of(Some(" D16 ")), wgpu::TextureFormat::Depth16Unorm);
        assert_eq!(format_of(Some("d32")), FORMAT);
        let platforms = if cfg!(target_os = "android") {
            wgpu::TextureFormat::Depth16Unorm
        } else {
            FORMAT
        };
        for word in [None, Some(""), Some("on")] {
            assert_eq!(format_of(word), platforms, "{word:?}");
        }
    }

    /// **The terms are read in place unless the lever says `copied`**
    /// (item 17).
    #[test]
    fn the_terms_are_read_in_place_unless_copied() {
        assert!(in_place_chosen(None));
        assert!(in_place_chosen(Some("inplace")));
        assert!(in_place_chosen(Some("")));
        assert!(!in_place_chosen(Some("copied")));
        assert!(!in_place_chosen(Some(" COPIED ")));
    }

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do: a stalled GPU otherwise holds every client's device.
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// **A roof shadows the floor where the key light says, and only
    /// there**: a flat floor and a roof above its middle, seen from above,
    /// drawn through the GPU world with the frame's map; the floor under
    /// the roof's shadow (shifted along the light, clear of the roof) is
    /// darker than the floor in the light, and with no terms the two are
    /// the floor's one colour, as before.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_roof_shadows_the_floor_the_key_light_says_and_nothing_else() {
        use super::super::TextureFilter;
        use super::super::world::{Chunk, Upload, WorldFan};
        use mercs_render::device::{Device, ResidentWorldDraw, ResidentWorldFrame};
        use mercs_render::raster::{Face, Lighting};
        use mercs_render::shadow::{KeyLight, ShadowFit, ViewCone};
        use mercs_render::texture::SkyAnimation;
        let _watchdog = watchdog("a_roof_shadows_the_floor_the_key_light_says_and_nothing_else");
        let (width, height) = (256u32, 256u32);
        let square = |half: f32, y: f32| {
            let mut face = Face::triangle(
                [
                    Vec3::new(-half, y, half),
                    Vec3::new(half, y, half),
                    Vec3::new(half, y, -half),
                ],
                [180, 180, 180],
            );
            face.positions[3] = Vec3::new(-half, y, -half);
            face.corners = 4;
            face
        };
        let faces = [square(4_000.0, 0.0), square(300.0, 600.0)];
        let chunks = [Chunk {
            faces: 0..2,
            origin: [0.0; 3],
        }];
        let drawn = [true; 2];
        let mut device =
            Hardware::headless_filtered(width, height, TextureFilter::Linear).expect("an adapter");
        device.upload_images(&[]);
        let held = device
            .upload_world(&Upload {
                sheets: &[],
                sheet_bands: &[],
                sheet_cover: None,
                sheet_roads: &[],
                morph_target: None,
                smooth_normals: None,
                faces: &faces,
                images: &[],
                keys: &[],
                chunks: &chunks,
                drawn: &drawn,
                floor: None,
                lighting: Lighting::default(),
                fan: WorldFan::Faces,
                meshes: &[],
            })
            .expect("the world held");
        assert_eq!(held, 2);
        let Some(settings) = device.shadow_map_settings() else {
            panic!("the map is drawn under the linear filter's Enhanced variant");
        };
        let eye = Vec3::new(0.0, 3_000.0, 0.0);
        let eye64 = [0.0, 3_000.0, 0.0];
        let forward = Vec3::new(0.0, -1.0, 0.0);
        let up = Vec3::new(0.0, 0.0, -1.0);
        let fov = 1.0f32;
        let lighting = Lighting::default();
        let share = (1.0 - lighting.ambient) * lighting.directional;
        let key = KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.0).normalised(),
            colour: [share; 3],
            abs_law: true,
            ambient: [lighting.ambient; 3],
            fill_travel: Vec3::new(0.0, -1.0, 0.0),
            fill_colour: [0.0; 3],
        };
        let k = 1.0 / (fov / 2.0).tan();
        let fit = ShadowFit::new(
            settings,
            key,
            eye64,
            &ViewCone {
                forward,
                k_side: k,
                k_up: k,
            },
        );
        let draws = [ResidentWorldDraw {
            morph: 0.0,
            faces: 0..2,
            rows: [
                [1.0, 0.0, 0.0, -eye.x],
                [0.0, 1.0, 0.0, -eye.y],
                [0.0, 0.0, 1.0, -eye.z],
            ],
        }];
        // The stand-in's sun travels the key's way, so the faces' own light
        // and the map agree.
        let lit = Lighting {
            direction: key.travel,
            ..lighting
        };
        let frame_of = |view_projection: Mat4| ResidentWorldFrame {
            view_projection,
            eye,
            lighting: lit,
            fog: None,
            far: f32::INFINITY,
            backface: false,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        };
        let projection = Mat4::perspective(fov, 1.0, 1.0, 4_000_000.0);
        let about_eye =
            projection.multiply(Mat4::look_along(Vec3::new(0.0, 0.0, 0.0), forward, up));
        let mut frames = Vec::new();
        for shadows in [true, false] {
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            if shadows {
                for cascade in 0..fit.cascades.len() {
                    assert!(device.begin_shadow_casters(cascade as u32));
                    device.draw_world(&frame_of(fit.view_projection(cascade, eye64)), &draws);
                    device.end_shadow_casters();
                }
                device.set_shadow_terms(Some(&fit.terms(eye64)));
            }
            device.draw_world(&frame_of(about_eye), &draws);
            device.set_shadow_terms(None);
            device.frame_boundary();
            frames.push(device.read_back().expect("a read-back"));
        }
        // The light travels towards -x and down at 45 degrees, so the roof's
        // shadow lies 600 units towards -x of it on the floor: x from -900
        // to -300, which from 3,000 units above with a field of one radian
        // is pixels 58 to 105 across; the roof itself covers 99 to 157.
        let pixel = |frame: &mercs_render::raster::Framebuffer, x: u32| {
            let p = frame.colour[(128 * width + x) as usize];
            u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
        };
        let (shadowed, sunlit) = (pixel(&frames[0], 75), pixel(&frames[0], 206));
        assert!(
            shadowed * 10 < sunlit * 8,
            "the floor in the roof's shadow {shadowed} against the sunlit floor {sunlit}"
        );
        assert_eq!(
            pixel(&frames[1], 75),
            pixel(&frames[1], 206),
            "with no map the floor is one colour"
        );
        assert_eq!(
            pixel(&frames[0], 206),
            pixel(&frames[1], 206),
            "the sunlit floor unchanged"
        );

        // A separate off-axis emitter shines through the roof's centre
        // toward the visible floor at (-600, 0, 0). Draw the very same
        // view with no beam, a clear path and then the roof in the cube.
        let mut fit = fit;
        let layer = u32::try_from(fit.cascades.len()).unwrap();
        let direction = Vec3::new(-1.0, -1.0, 0.0).normalised();
        let beam = mercs_render::shadow::BlastShadow::searchlight(
            [600.0, 1200.0, 0.0],
            [direction.x, direction.y, direction.z],
            layer,
        );
        let mut night = frame_of(about_eye);
        night.lighting.ambient = 0.08;
        night.lighting.directional = 0.0;
        let mut levels = Vec::new();
        for (on, blocked, fog) in [
            (false, false, false),
            (true, false, false),
            (true, true, false),
            (false, false, false),
            (true, false, true),
        ] {
            night.fog = fog.then_some(mercs_render::raster::Fog {
                distance: 6000.0,
                colour: [14; 3],
                scale: 1.0,
                curve: mercs_render::raster::FogCurve::Linear,
                layer: None,
            });
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            fit.blast = on.then_some(beam);
            for cascade in 0..fit.cascades.len() {
                assert!(device.begin_shadow_casters(cascade as u32));
                device.end_shadow_casters();
            }
            if on {
                assert!(device.begin_shadow_casters(layer));
                for k in 0..mercs_render::shadow::BLAST_FACES {
                    device.shadow_tile(u32::try_from(k).unwrap());
                    let mut cast = draws.clone();
                    cast[0].faces = 0..if blocked { 2 } else { 1 };
                    device.draw_world(&frame_of(beam.face(k, eye64)), &cast);
                }
                device.end_shadow_casters();
            }
            device.set_shadow_terms(Some(&fit.terms(eye64)));
            device.draw_world(&night, &draws);
            device.set_shadow_terms(None);
            device.frame_boundary();
            let frame = device.read_back().unwrap();
            levels.push((pixel(&frame, 81), pixel(&frame, 206)));
        }
        println!("searchlight (in cone, outside), off/clear/blocked/off/fog: {levels:?}");
        assert!(levels[1].0 > levels[0].0 + 50);
        assert_eq!(levels[1].1, levels[0].1);
        assert_eq!(levels[2], levels[0]);
        assert_eq!(levels[3], levels[0]);
        assert!(levels[0].0 < levels[4].0 && levels[4].0 < levels[1].0);
    }

    /// **A plant in the searchlight's cone is lit by it, one outside it is
    /// not**: two plants of the ground dressing's foliage on a night's
    /// ground, seen from above, one where the beam falls and one beside it
    /// out of the cone, drawn with the beam off and lit. The plant in the
    /// cone is brighter lit; the one outside is the same to the bit; and
    /// with the beam off twice the frames are the same (the control).
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn searchlight_lights_a_plant_in_its_cone_and_none_outside() {
        use super::super::TextureFilter;
        use super::super::instanced::InstancedMesh;
        use mercs_render::device::{
            Device, FOLIAGE_CORNER_FLOATS, FOLIAGE_PLANT_BYTES, FoliageCell, FoliageLibrary,
            FoliageTerms, ResidentWorldFrame, Wind,
        };
        use mercs_render::raster::Lighting;
        use mercs_render::shadow::{KeyLight, ShadowFit, ViewCone};
        use mercs_render::texture::SkyAnimation;
        let _watchdog = watchdog("searchlight_lights_a_plant_in_its_cone_and_none_outside");
        let (width, height) = (256u32, 256u32);
        let mut device =
            Hardware::headless_filtered(width, height, TextureFilter::Linear).expect("an adapter");
        device.upload_images(&[]);
        // A world held (one floor square, never drawn here), which the map
        // is made for.
        let mut floor = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-4_000.0, -10.0, 4_000.0),
                Vec3::new(4_000.0, -10.0, 4_000.0),
                Vec3::new(4_000.0, -10.0, -4_000.0),
            ],
            [180, 180, 180],
        );
        floor.positions[3] = Vec3::new(-4_000.0, -10.0, -4_000.0);
        floor.corners = 4;
        let held = device
            .upload_world(&super::super::world::Upload {
                sheets: &[],
                sheet_bands: &[],
                sheet_cover: None,
                sheet_roads: &[],
                morph_target: None,
                smooth_normals: None,
                faces: &[floor],
                images: &[],
                keys: &[],
                chunks: &[super::super::world::Chunk {
                    faces: 0..1,
                    origin: [0.0; 3],
                }],
                drawn: &[true],
                floor: None,
                lighting: Lighting::default(),
                fan: super::super::world::WorldFan::Faces,
                meshes: &[],
            })
            .expect("the world held");
        assert_eq!(held, 1);
        // The dressing's set the foliage rides: one small quad.
        let quad_positions = [
            [-50.0, -50.0, 0.0],
            [50.0, -50.0, 0.0],
            [50.0, 50.0, 0.0],
            [-50.0, 50.0, 0.0],
        ];
        let quad_normals = [[0.0, 0.0, 1.0]; 4];
        let quad_uvs = [[0.0, 0.0]; 4];
        let quad_sway = [0.0; 4];
        let quad_indices = [0, 1, 2, 0, 2, 3];
        device
            .upload_instanced(&[InstancedMesh {
                positions: &quad_positions,
                normals: &quad_normals,
                uvs: &quad_uvs,
                sway: &quad_sway,
                indices: &quad_indices,
                material: 0,
                morph: None,
                ground: 0.0,
            }])
            .expect("the dressing's set");
        // One kind: a flat square a unit across, half a unit up, both
        // levels the same, no sway.
        let square = [
            [-0.5, -0.5],
            [0.5, -0.5],
            [0.5, 0.5],
            [-0.5, -0.5],
            [0.5, 0.5],
            [-0.5, 0.5],
        ];
        let mut corners = Vec::new();
        for [x, z] in square {
            corners.extend([x, 0.5, z, 0.0, x, 0.5, z, 0.0, 0.5, 0.5, 0.5, 0.5]);
        }
        assert_eq!(corners.len(), 6 * FOLIAGE_CORNER_FLOATS);
        assert!(Device::upload_foliage(
            &mut device,
            &FoliageLibrary {
                corners: &corners,
                material: 0,
            }
        ));
        // Two plants 4 m tall on the ground: one at the origin, where the
        // beam falls, and one 10 m to -x, out of its cone.
        let mut plants = Vec::new();
        for at in [[0.0f32, 0.0, 0.0], [-1_000.0, 0.0, 0.0]] {
            let mut record = Vec::with_capacity(FOLIAGE_PLANT_BYTES);
            for v in at {
                record.extend(v.to_le_bytes());
            }
            record.extend(400.0f32.to_le_bytes());
            record.extend([0u8, 0, 0, 32]);
            record.extend([0u8; 4]);
            record.extend([255u8, 255, 255, 0]);
            record.resize(FOLIAGE_PLANT_BYTES, 0);
            plants.extend(record);
        }
        let Some(settings) = device.shadow_map_settings() else {
            panic!("the map is drawn under the linear filter's Enhanced variant");
        };
        let eye = Vec3::new(0.0, 3_000.0, 0.0);
        let eye64 = [0.0, 3_000.0, 0.0];
        let forward = Vec3::new(0.0, -1.0, 0.0);
        let up = Vec3::new(0.0, 0.0, -1.0);
        let fov = 1.0f32;
        let lighting = Lighting {
            ambient: 0.08,
            directional: 0.0,
            ..Lighting::default()
        };
        let key = KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.0).normalised(),
            colour: [0.0; 3],
            abs_law: true,
            ambient: [lighting.ambient; 3],
            fill_travel: Vec3::new(0.0, -1.0, 0.0),
            fill_colour: [0.0; 3],
        };
        let k = 1.0 / (fov / 2.0).tan();
        let mut fit = ShadowFit::new(
            settings,
            key,
            eye64,
            &ViewCone {
                forward,
                k_side: k,
                k_up: k,
            },
        );
        let layer = u32::try_from(fit.cascades.len()).unwrap();
        // From 15 m up and 15 m back along -z, down at 45 degrees onto the
        // first plant.
        let direction = Vec3::new(0.0, -1.0, 1.0).normalised();
        let beam = mercs_render::shadow::BlastShadow::searchlight(
            [0.0, 1_500.0, -1_500.0],
            [direction.x, direction.y, direction.z],
            layer,
        );
        let frame = ResidentWorldFrame {
            view_projection: Mat4::perspective(fov, 1.0, 1.0, 4_000_000.0)
                .multiply(Mat4::look_along(Vec3::new(0.0, 0.0, 0.0), forward, up)),
            eye,
            lighting,
            fog: None,
            far: f32::INFINITY,
            backface: false,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        };
        let terms = FoliageTerms {
            pixels: [-2.0, -1.0],
            morph: [1.0e8, 2.0e8],
            ground: [0.2; 3],
            root: 0.0,
            shadow: 0.0,
            sway: 0.0,
            wear: [0.0; 4],
        };
        let cell = FoliageCell {
            key: 1,
            plants: &plants,
            count: 2,
            first: 0,
            stride: 6,
            per_height: [1.0e8, 2.0e8],
            grown: 1.0,
            origin: [0.0, -3_000.0, 0.0],
            level: 1,
            reach: [1.0e8, 2.0e8],
            shadows: false,
            window: [0.0, 0.0],
        };
        let mut frames = Vec::new();
        for on in [false, true, false] {
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            fit.blast = on.then_some(beam);
            for cascade in 0..fit.cascades.len() {
                assert!(device.begin_shadow_casters(cascade as u32));
                device.end_shadow_casters();
            }
            if on {
                assert!(device.begin_shadow_casters(layer));
                for k in 0..mercs_render::shadow::BLAST_FACES {
                    device.shadow_tile(u32::try_from(k).unwrap());
                }
                device.end_shadow_casters();
            }
            device.set_shadow_terms(Some(&fit.terms(eye64)));
            assert!(Device::draw_foliage(
                &mut device,
                &frame,
                Wind::default(),
                &terms,
                &[cell]
            ));
            device.set_shadow_terms(None);
            device.frame_boundary();
            frames.push(device.read_back().expect("a read-back"));
        }
        // From 30 m up with a field of one radian, 10 m to -x is 78
        // pixels left of the middle; each plant is about 31 pixels across.
        let level = |frame: &mercs_render::raster::Framebuffer, x: u32| {
            let p = frame.colour[(128 * width + x) as usize];
            u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
        };
        let (cone_off, aside_off) = (level(&frames[0], 128), level(&frames[0], 50));
        let (cone_on, aside_on) = (level(&frames[1], 128), level(&frames[1], 50));
        println!(
            "searchlight on a plant (in its cone, beside it), off: ({cone_off}, {aside_off}); lit: ({cone_on}, {aside_on})"
        );
        assert!(cone_off > 0 && aside_off > 0, "both plants drawn");
        assert!(
            cone_on > cone_off + 60,
            "the plant in the cone is lit: {cone_off} to {cone_on}"
        );
        assert_eq!(aside_on, aside_off, "the plant beside it is not");
        assert_eq!(frames[2].colour, frames[0].colour, "off twice the same");
    }

    /// **A turned view changes no shadow on the ground** (N19, the owner's
    /// popping shadows): a roof 100 m from a still camera shadows the floor;
    /// the map is fitted to the views' cone turned in yaw and pitch, the
    /// camera held, so every pixel is a fixed world point. Fitted about the
    /// eye every frame is the first to the bit. The control, N18's fit about
    /// the view's cone: turned away, the roof's shadow is read from a
    /// coarser cascade and its pixels change.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_turned_view_changes_no_shadow_on_the_ground() {
        use super::super::TextureFilter;
        use super::super::world::{Chunk, Upload, WorldFan};
        use mercs_render::device::{Device, ResidentWorldDraw, ResidentWorldFrame};
        use mercs_render::raster::{Face, Lighting};
        use mercs_render::shadow::{KeyLight, ShadowFit, ViewCone};
        use mercs_render::texture::SkyAnimation;
        let _watchdog = watchdog("a_turned_view_changes_no_shadow_on_the_ground");
        let (width, height) = (256u32, 256u32);
        let square = |half: f32, y: f32, z: f32| {
            let mut face = Face::triangle(
                [
                    Vec3::new(-half, y, z + half),
                    Vec3::new(half, y, z + half),
                    Vec3::new(half, y, z - half),
                ],
                [180, 180, 180],
            );
            face.positions[3] = Vec3::new(-half, y, z - half);
            face.corners = 4;
            face
        };
        let faces = [square(40_000.0, 0.0, 0.0), square(300.0, 600.0, -10_000.0)];
        let chunks = [Chunk {
            faces: 0..2,
            origin: [0.0; 3],
        }];
        let mut device =
            Hardware::headless_filtered(width, height, TextureFilter::Linear).expect("an adapter");
        device.upload_images(&[]);
        device
            .upload_world(&Upload {
                sheets: &[],
                sheet_bands: &[],
                sheet_cover: None,
                sheet_roads: &[],
                morph_target: None,
                smooth_normals: None,
                faces: &faces,
                images: &[],
                keys: &[],
                chunks: &chunks,
                drawn: &[true; 2],
                floor: None,
                lighting: Lighting::default(),
                fan: WorldFan::Faces,
                meshes: &[],
            })
            .expect("the world held");
        let Some(settings) = device.shadow_map_settings() else {
            panic!("the map is drawn under the linear filter's Enhanced variant");
        };
        let eye = Vec3::new(0.0, 3_000.0, 0.0);
        let eye64 = [0.0, 3_000.0, 0.0];
        // At the roof's shadow, x -900 to -300 on the floor at z -10,000.
        let forward = Vec3::new(-600.0, -3_000.0, -10_000.0).normalised();
        let fov = 1.0f32;
        let lighting = Lighting::default();
        let share = (1.0 - lighting.ambient) * lighting.directional;
        let key = KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.0).normalised(),
            colour: [share; 3],
            abs_law: true,
            ambient: [lighting.ambient; 3],
            fill_travel: Vec3::new(0.0, -1.0, 0.0),
            fill_colour: [0.0; 3],
        };
        let draws = [ResidentWorldDraw {
            morph: 0.0,
            faces: 0..2,
            rows: [
                [1.0, 0.0, 0.0, -eye.x],
                [0.0, 1.0, 0.0, -eye.y],
                [0.0, 0.0, 1.0, -eye.z],
            ],
        }];
        let lit = Lighting {
            direction: key.travel,
            ..lighting
        };
        let frame_of = |view_projection: Mat4| ResidentWorldFrame {
            view_projection,
            eye,
            lighting: lit,
            fog: None,
            far: f32::INFINITY,
            backface: false,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        };
        let about_eye = Mat4::perspective(fov, 1.0, 1.0, 4_000_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            forward,
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let k = 1.0 / (fov / 2.0).tan();
        let turned = |yaw: f32, pitch: f32| {
            let heading = forward.x.atan2(forward.z) + yaw.to_radians();
            let rise = forward.y.asin() + pitch.to_radians();
            ViewCone {
                forward: Vec3::new(
                    rise.cos() * heading.sin(),
                    rise.sin(),
                    rise.cos() * heading.cos(),
                ),
                k_side: k,
                k_up: k,
            }
        };
        let turns = [
            (0.0, 0.0),
            (45.0, 0.0),
            (90.0, 0.0),
            (180.0, 0.0),
            (0.0, 40.0),
            (-120.0, 30.0),
        ];
        let mut drawn = |shape: FitShape| -> Vec<Vec<[u8; 4]>> {
            turns
                .iter()
                .map(|&(yaw, pitch)| {
                    let fit = ShadowFit::new(
                        ShadowSettings { shape, ..settings },
                        key,
                        eye64,
                        &turned(yaw, pitch),
                    );
                    assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
                    for cascade in 0..fit.cascades.len() {
                        assert!(device.begin_shadow_casters(cascade as u32));
                        device.draw_world(&frame_of(fit.view_projection(cascade, eye64)), &draws);
                        device.end_shadow_casters();
                    }
                    device.set_shadow_terms(Some(&fit.terms(eye64)));
                    device.draw_world(&frame_of(about_eye), &draws);
                    device.set_shadow_terms(None);
                    device.frame_boundary();
                    device.read_back().expect("a read-back").colour
                })
                .collect()
        };
        let brightness = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
        let about = drawn(FitShape::Eye);
        // The shadow is there: the frame's darkest floor pixel is well under
        // its brightest.
        let (dark, light) = about[0].iter().fold((u32::MAX, 0), |(lo, hi), &p| {
            let b = brightness(p);
            (lo.min(b), hi.max(b))
        });
        assert!(
            dark * 10 < light * 8,
            "a shadow on the floor: {dark} against {light}"
        );
        for (frame, turn) in about.iter().zip(turns).skip(1) {
            let moved = frame.iter().zip(&about[0]).filter(|(a, b)| a != b).count();
            assert_eq!(
                moved, 0,
                "about the eye, turned {turn:?}: {moved} pixels changed"
            );
        }
        // The control: N18's fit about the view's cone.
        let view = drawn(FitShape::View);
        let moved = view
            .iter()
            .skip(1)
            .map(|frame| frame.iter().zip(&view[0]).filter(|(a, b)| a != b).count())
            .max()
            .unwrap_or(0);
        println!(
            "n19: N18's fit, turned: at most {moved} pixels of {} changed",
            width * height
        );
        assert!(
            moved > 20,
            "the control: N18's fit moved {moved} pixels as the view turned"
        );
    }

    /// **The tent is gathered unless asked for the taps or widened** (N19),
    /// and the receivers' source says which.
    #[test]
    fn the_tent_is_gathered_unless_the_taps_are_asked_for() {
        let with = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert!(gathers(&with(&[])));
        assert!(gathers(&with(&[(FILTER_LEVER, "gather")])));
        assert!(!gathers(&with(&[(FILTER_LEVER, " Taps")])));
        assert!(!gathers(&with(&[("MERCS_SHADOW_SOFTNESS", "2")])));
        assert!(receiving(true).contains("const SHADOW_GATHER: bool = "));
        assert!(!receiving(false).contains("SHADOW_GATHER"));
    }

    /// **The searchlight's term is in the receivers by default** (Enhanced's
    /// standard): unset, empty or any word but `off`; `off` the way back to
    /// a build without it.
    #[test]
    fn searchlight_term_is_compiled_unless_switched_off() {
        assert!(searchlight_compiled(None), "unset: compiled in");
        assert!(searchlight_compiled(Some("")));
        assert!(searchlight_compiled(Some("lit")));
        assert!(searchlight_compiled(Some("on")));
        assert!(!searchlight_compiled(Some("off")));
        assert!(!searchlight_compiled(Some(" off ")));
    }

    /// **The terms read in place** (`MERCS_SHADOW_TERMS=inplace`): every
    /// read of a function's handed `s` reads the shader's own, a name that
    /// only ends in `s` untouched, and the handed copy is left unread.
    #[test]
    fn the_terms_are_read_where_the_shader_holds_them() {
        assert_eq!(
            in_place(
                "let t = s.texel[c] + (s.params.y); its.x; mass.y; -s.key",
                "frame.shadow"
            ),
            "let t = frame.shadow.texel[c] + (frame.shadow.params.y); its.x; mass.y; -frame.shadow.key"
        );
        let text = in_place(RECEIVE, "frame.world_shadow");
        for f in [
            "fn shadow_cascade(",
            "fn shadow_visibility(",
            "fn shadow_key_term(",
            "fn shadow_fixed_light(",
        ] {
            let at = text.find(f).expect(f);
            let body = &text[at..at + text[at..].find("\n}\n").expect("its end")];
            assert!(
                !body
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                    .any(|w| w.starts_with("s.")),
                "{f} still reads its copy"
            );
            assert!(
                body.contains("frame.world_shadow."),
                "{f} reads the shader's own"
            );
        }
    }

    #[test]
    fn the_lever_reads_its_words_and_leaves_the_rest_to_the_preset() {
        assert_eq!(Asked::from_word(None), Asked::Preset);
        assert_eq!(Asked::from_word(Some("on")), Asked::Preset);
        assert_eq!(Asked::from_word(Some(" Modern ")), Asked::Modern);
        assert_eq!(Asked::from_word(Some("draped")), Asked::Draped);
        assert_eq!(Asked::from_word(Some("off")), Asked::Off);
    }

    #[test]
    fn the_timers_split_only_what_the_lever_names() {
        use super::super::gpu_timer::Part;
        assert_eq!(Timers::from_word(None), Timers::Whole);
        assert_eq!(Timers::from_word(Some("nonsense")), Timers::Whole);
        assert_eq!(Timers::from_word(Some(" Layers")), Timers::Layers);
        assert_eq!(Timers::from_word(Some("faces")), Timers::Faces);
        assert_eq!(Timers::from_word(Some("kinds")), Timers::Kinds(None));
        assert_eq!(Timers::from_word(Some("kinds:3")), Timers::Kinds(Some(3)));
        assert_eq!(layer_row(Timers::Whole, 2), Part::ShadowMap);
        assert_eq!(layer_row(Timers::Layers, 3), Part::ShadowLayer3);
        assert_eq!(layer_row(Timers::Faces, 3), Part::ShadowMap);
        let tile = Command::Shadow(Mark::Tile(4));
        assert_eq!(
            command_row(Timers::Faces, 3, 3, &tile),
            Some(Part::ShadowFace4)
        );
        assert_eq!(command_row(Timers::Faces, 2, 3, &tile), None);
        assert_eq!(command_row(Timers::Whole, 3, 3, &tile), None);
        let faces = Command::Shadow(Mark::Faces {
            block: 0,
            vertices: 0..3,
        });
        assert_eq!(
            command_row(Timers::Kinds(None), 0, 3, &faces),
            Some(Part::ShadowFaces)
        );
        assert_eq!(command_row(Timers::Kinds(Some(3)), 0, 3, &faces), None);
        assert_eq!(
            command_row(Timers::Kinds(Some(3)), 3, 3, &faces),
            Some(Part::ShadowFaces)
        );
    }

    #[test]
    fn the_shape_levers_are_clamped_and_read_in_metres() {
        let s = settings_from(&|name| match name {
            "MERCS_SHADOW_CASCADES" => Some("9".into()),
            "MERCS_SHADOW_SIZE" => Some("4096".into()),
            "MERCS_SHADOW_DISTANCE" => Some("500".into()),
            "MERCS_SHADOW_SOFTNESS" => Some("x".into()),
            "MERCS_SHADOW_FIT" => Some(" View".into()),
            "MERCS_SHADOW_REFRESH" => Some("1".into()),
            _ => None,
        });
        assert_eq!(s.cascades, MAX_CASCADES);
        assert_eq!(s.size, 4096);
        assert!((s.distance - 50_000.0).abs() < 1e-3);
        assert_eq!(s.softness, ShadowSettings::default().softness);
        assert_eq!(s.shape, FitShape::View);
        assert_eq!(s.refresh, 1);
        assert_eq!(settings_from(&|_| None).refresh, 2);
        assert_eq!(settings_from(&|_| None).shape, FitShape::Eye);
        assert_eq!(
            settings_from(&|name| (name == FIT_LEVER).then(|| "sideways".into())).shape,
            FitShape::Eye
        );
    }

    /// **The stage's inverse finds a point again** from its normalised
    /// device position and view depth, through a centred and an off-axis
    /// projection about the eye.
    #[test]
    fn the_stage_inverse_finds_the_point_a_projection_drew() {
        let rotation = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.3, -0.2, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        for projection in [
            Mat4::perspective(1.1, 16.0 / 9.0, 100.0, 4_000_000.0),
            Mat4([
                0.9, 0.0, 0.1, 0.0, 0.0, 0.8, -0.05, 0.0, 0.0, 0.0, -1.0, -200.0, 0.0, 0.0, -1.0,
                0.0,
            ]),
        ] {
            let m = projection.multiply(rotation);
            let rows = stage_inverse(m).expect("invertible");
            let p = Vec3::new(1_234.5, -800.25, -9_000.0);
            let c = m.transform_point(p);
            let v = [c[0], c[1], c[3]];
            let back: Vec<f32> = rows
                .iter()
                .map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
                .collect();
            for (got, want) in back.iter().zip([p.x, p.y, p.z]) {
                assert!((got - want).abs() < 0.05, "{back:?} against {p:?}");
            }
        }
    }
}
