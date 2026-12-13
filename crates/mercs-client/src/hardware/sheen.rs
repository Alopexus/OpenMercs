//! **The sheen** (ADR 0262, the go-live plan's item 8, "screen-space
//! reflections, done cheap"; Enhanced defaults to rain and water
//! with the ground filter from checklist 11): the bloom's lights reflected on wet ground and on water. A
//! port of Phaethon's cheap path (its "sheen"), not of its ray march: no
//! march at all.
//!
//! **Where.** Inside the bloom's own submission (`bloom.rs`, ADR 0230), in
//! `Device::finish_scene` after the SMAA and before the scale-up, the HUD
//! and the panes: after the quarter's and the eighth's blurs, `layer`
//! (`sheen.wgsl`) draws at a quarter of the scene's size into the quarter
//! level's second texture, free by then (no new render target); the bloom's
//! composite is then drawn by this module's `composite`, which lays the
//! layer into the glow before the screen blend where the pixel's own
//! surface faces up and is not the cockpit's. Its own GPU timer row,
//! `bloom: sheen` (the layer); the composite stays under `bloom: composite`.
//! **No bloom, no sheen**: it reflects the bloom's texture.
//!
//! **How wet is known** ([`Choice`]): the water by the frame's alpha, which the
//! water's pipeline leaves at one minus its cover. With the fitted foliage
//! mask it leaves one minus half the cover instead. A visible leaf writes
//! zero. See `water.rs` and `sheen_kept.wgsl`. Rain follows the scene's fall
//! (the weather table's rain, [`settle`]; [`RAIN_LEVER`] for a review); the
//! shores by the water's share a few metres either way along the ground.
//!
//! **Off** ([`LEVER`] at `off`): nothing is made or drawn, the water's
//! pipeline is today's, the bloom's composite is `bloom.wgsl`'s: the frame
//! is today's.

use super::{Hardware, gpu_timer};
use crate::hardware::pipeline_cache::CachedPipelines as _;

/// **`MERCS_SHEEN=off|water|rain|wet`**: off; the
/// open water only; the water, and all ground that faces up while the scene
/// rains; the water, the ground in rain, and the ground within a few metres
/// of water (shores and river banks). The flight default is `rain` with
/// `fit=3` in Enhanced. Explicit choices keep their original tuning.
pub const LEVER: &str = "MERCS_SHEEN";

/// **`MERCS_SHEEN_TUNE=strength=<x>,reach=<m>,streak=<x>,far=<m>,shore=<m>`**:
/// the sheen's strength over the bloom's (1 by default, the second step 2),
/// the mirror's reach (metres, 40; a quarter of it sampled too), a streak
/// tap's step (a share of the screen's height, 0.02), where it has faded out (metres, 400) and the
/// shore's reach under `wet` (metres, 3); and the streak's form (sheen2,
/// ADR 0262's amendment): `jitter`, `taps`, `up`, `gate`, `reaches`, `wide`
/// ([`Settings`]), the word `flown` for the form flown on 2026-12-09.
pub const TUNE_LEVER: &str = "MERCS_SHEEN_TUNE";

/// **`MERCS_SHEEN_RAIN=on`**: the flight counts as raining whatever its
/// scene's fall, for a review (no city map rains: the weather table's rain
/// is wol1, wol2 and wol4's, by day).
pub const RAIN_LEVER: &str = "MERCS_SHEEN_RAIN";

pub const SOURCE: &str = include_str!("sheen.wgsl");

/// **The layer kept to the ground** (sheen4, `fit=3`): appended to
/// [`SOURCE`] as a second module, so the flown entries are compiled from
/// [`SOURCE`] alone.
pub const KEPT_SOURCE: &str = include_str!("sheen_kept.wgsl");

/// World units a metre.
const UNITS: f32 = 100.0;

/// The uniform block's size: two matrices and six rows.
const BLOCK: u64 = 224;

/// The block's rows after the view: the terms, what is wet, the bloom's
/// strength with the diagnostics, the streak's form, and the layer's fit.
pub type Rows = [[f32; 4]; 5];

/// **What counts as wet** ([`LEVER`]'s word).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The open water alone.
    Water,
    /// The water, and every face that faces up while the scene rains.
    Rain,
    /// As `Rain`, and the ground within [`Settings::shore`] of water.
    Wet,
}

impl Choice {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Water => "water",
            Self::Rain => "rain",
            Self::Wet => "wet",
        }
    }
}

/// The sheen's settings: what is wet and the tune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub wet: Choice,
    // Only the ground term is scaled. Reflected water keeps its own mask.
    pub ground_gain: f32,
    /// Over the bloom's own strength.
    pub strength: f32,
    /// The mirror's reach, metres.
    pub reach: f32,
    /// A streak tap's step, a share of the screen's height.
    pub streak: f32,
    /// Where the sheen has faded out, metres.
    pub far: f32,
    /// The shore's reach under [`Choice::Wet`], metres.
    pub shore: f32,
    /// A diagnostic view (`debug=1`: the layer red, the gate green, the
    /// water blue; `2`: the layer's weight, fade and facing), 0 none.
    pub debug: f32,
    /// The streak's start jittered a share of a step by the pixel (1, as
    /// flown on 2026-12-09), or not (0, the default since: the jitter's
    /// grain at the layer's quarter size, sheen2).
    pub jitter: f32,
    /// The streak's taps: 4 (as flown), or 8 at half the step (the
    /// default since: a smooth streak without the jitter).
    pub taps: f32,
    /// How the composite reads the layer: 0 one bilinear read (as
    /// flown), 1 four reads half a texel either way (a tent over three by
    /// three of the layer's texels; the default since).
    pub up: f32,
    /// The gate by the surface's normal: 1 in the composite, a pixel at a
    /// time from three of the depth's texels (as flown); 2 in the layer, at
    /// its quarter size, softly, from the depth two texels either way (the
    /// default since: the flown gate cut the reflection pixel by pixel on
    /// grass, leaves and relief, a cut that changed every frame in motion,
    /// the "jagged level step changes" of checklist 8); 0
    /// none (a diagnostic: every pixel but the cockpit's and the sky's).
    pub gate: f32,
    /// The mirror's reaches: 2 (the reach and a quarter of it, the
    /// brighter, as flown), 1 the reach alone.
    pub reaches: f32,
    /// The streak's taps past the first read from the wide level alone (1),
    /// or from both levels (0, as flown).
    pub wide: f32,
    /// How the composite fits the layer to the screen's pixels under the
    /// gate in the layer (`gate=2`; sheen3, the owner's checklist 9: the
    /// sheen "muddied up" and "an odd pixelated shimmer" where a tree stands
    /// over it): 0 (the default) as flown on 2026-12-10 (one read, or the
    /// tent of `up`), which cuts the reflection behind the leaves in the
    /// layer's blocks of four by four pixels, blinking as the leaves move,
    /// and lays it over the leaves; 1 the layer's two by two texels about
    /// the pixel, each kept as far as the surface it was drawn from lies at
    /// the pixel's height (the blocks gone, but a few leaves inside a canopy
    /// lit and flickering: for him to look at, not the default); 2 the same
    /// over three by three in a tent; 3 as 1, the layer kept to the ground
    /// (sheen4, the owner's checklist 10: "odd illuminated squares ... that
    /// shift around over trees when a light is in the scene"): a texel drawn
    /// from a surface that faces up but ends within a reach, where the eye
    /// sees the ground below it (a leaf, a car's roof), refused outright, so
    /// the composite neither lights a leaf with it nor darkens the street
    /// beside it (`sheen_kept.wgsl`, its own pipeline).
    pub fit: f32,
    /// Fitted: a layer's texel drawn from the farthest of four of its
    /// pixels (1, the default: the ground behind the leaves wherever they
    /// leave a gap), or from its middle one (0).
    pub pick: f32,
    /// The layer drawn at the scene's whole size (1, a diagnostic: a new
    /// target of the scene's size), or at its quarter (0).
    pub full: f32,
    /// Fitted: the height (metres) a layer's texel may lie off the pixel's
    /// own and still count as its surface (three times it counts for
    /// nothing; more past 50 m off, in proportion).
    pub tol: f32,
}

/// **The settings `word` and `tune` say**: `None` unless a choice is named.
#[must_use]
pub fn settings_of(word: Option<&str>, tune: Option<&str>) -> Option<Settings> {
    let wet = match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("water") => Choice::Water,
        Some("rain") => Choice::Rain,
        Some("wet" | "on") => Choice::Wet,
        _ => return None,
    };
    let mut s = Settings {
        wet,
        strength: 1.0,
        ground_gain: 1.0,
        reach: 40.0,
        streak: 0.02,
        far: 400.0,
        shore: 3.0,
        debug: 0.0,
        jitter: 0.0,
        taps: 8.0,
        up: 1.0,
        gate: 2.0,
        reaches: 2.0,
        wide: 0.0,
        fit: 0.0,
        pick: 1.0,
        full: 0.0,
        tol: 0.5,
    };
    for pair in tune.unwrap_or("").split(',') {
        if pair.trim() == "flown" {
            // The streak and the gate as flown on 2026-12-09 (checklist 8).
            (s.jitter, s.taps, s.up, s.gate) = (1.0, 4.0, 0.0, 1.0);
            continue;
        }
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let Ok(value) = value.trim().parse::<f32>() else {
            continue;
        };
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        match key.trim() {
            "strength" => s.strength = value.min(8.0),
            "reach" => s.reach = value.max(1.0),
            "streak" => s.streak = value.min(0.1),
            "far" => s.far = value.max(1.0),
            "shore" => s.shore = value,
            "debug" => s.debug = value.min(2.0),
            "jitter" => s.jitter = value.min(1.0),
            "taps" => s.taps = if value > 6.0 { 8.0 } else { 4.0 },
            "up" => s.up = value.min(1.0).round(),
            "gate" => s.gate = value.min(2.0).round(),
            "reaches" => s.reaches = if value < 1.5 { 1.0 } else { 2.0 },
            "wide" => s.wide = value.min(1.0).round(),
            "fit" => {
                s.fit = if (2.5..3.5).contains(&value) {
                    3.0
                } else {
                    value.min(2.0).round()
                }
            }
            "pick" => s.pick = value.min(1.0).round(),
            "full" => s.full = value.min(1.0).round(),
            "tol" => s.tol = value.clamp(0.01, 10.0),
            _ => {}
        }
    }
    Some(s)
}

// Keep the review parser literal. An explicit mode still reproduces
// its old baseline, and a standalone tune overrides the flight default.
fn flight_settings(classic: bool, word: Option<&str>, tune: Option<&str>) -> Option<Settings> {
    if !classic && word.is_none() {
        settings_of(Some("rain"), tune.or(Some("fit=3")))
    } else {
        settings_of(word, tune)
    }
}

fn read() -> Option<Settings> {
    flight_settings(
        super::image_look::classic_images(),
        std::env::var(LEVER).ok().as_deref(),
        std::env::var(TUNE_LEVER).ok().as_deref(),
    )
}

/// **Whether the water marks itself in the frame's alpha**: the sheen asked
/// for, whatever the choice (each counts the water). Read as the water's
/// pipeline is made; the lever is the process's.
#[must_use]
pub fn marks_water() -> bool {
    read().is_some()
}

/// **Whether [`RAIN_LEVER`] forces rain**: the ground counts as wet under
/// the sheen, and the scene's rainfall is drawn whatever its own fall
/// (`falls::Weather::of_mission`), with or without the sheen.
#[must_use]
pub fn rain_forced() -> bool {
    matches!(
        std::env::var(RAIN_LEVER).ok().as_deref().map(str::trim),
        Some("on" | "1")
    )
}

/// **`MERCS_SHEEN_STILLS=<name>:<word>[/<tune>];...`**, a review lever for
/// the self-test's stills: each still drawn again once a named variant,
/// the sheen's word and tune in force for that drawing alone
/// (`still-<second>s-<name>.png`; `off` draws none). The frames between
/// stills keep the flight's own.
pub const STILLS_LEVER: &str = "MERCS_SHEEN_STILLS";

/// The variants [`STILLS_LEVER`] names: each its name and its settings.
#[must_use]
pub fn still_variants(value: &str) -> Vec<(String, Option<Settings>)> {
    value
        .split(';')
        .filter_map(|part| {
            let (name, rest) = part.split_once(':')?;
            let (word, tune) = rest.split_once('/').unwrap_or((rest, ""));
            let name = name.trim();
            (!name.is_empty()).then(|| (name.to_owned(), settings_of(Some(word), Some(tune))))
        })
        .collect()
}

/// A still's variant in force (`Some`), over the flight's.
static STILL: std::sync::Mutex<Option<Option<Settings>>> = std::sync::Mutex::new(None);

/// **Draw with `settings` until put back** (`None`: the flight's own).
pub fn set_still_variant(settings: Option<Option<Settings>>) {
    if let Ok(mut still) = STILL.lock() {
        *still = settings;
    }
}

fn preview(scene: &str, snow: bool, word: Option<&str>) -> bool {
    let space = scene.to_ascii_lowercase().starts_with("spa");
    match word {
        Some("snow") => snow,
        Some("space") => space,
        Some("both") => space || snow,
        _ => false,
    }
}

/// A flight's sheen and whether it has a ground response, settled as it is built.
static SETTLED: std::sync::Mutex<Option<(Option<Settings>, bool)>> = std::sync::Mutex::new(None);

/// **A flight's sheen, settled as it is built** (`build_mission`), with
/// whether its scene `rains` (its own fall, or [`RAIN_LEVER`]), and said.
pub fn settle(scene: &str, rains: bool, snow: bool) -> Option<Settings> {
    let rains = rains || rain_forced();
    let mut settings = read();
    let preview = !rains
        && !super::image_look::classic_images()
        && preview(
            scene,
            snow,
            std::env::var("MERCS_SHEEN_PREVIEW").ok().as_deref(),
        );
    if preview && let Some(s) = settings.as_mut() {
        s.ground_gain = 0.23;
        println!("sheen: {scene}: mild surface preview, 23 percent, weather unchanged");
    }
    if let Ok(mut settled) = SETTLED.lock() {
        *settled = Some((settings, rains || preview));
    }
    if let Some(s) = settings {
        println!(
            "sheen: {scene}: {} (the scene {}), fit {}, strength {}, reach {} m, streak {}, \
             faded by {} m, shores {} m ({LEVER}, {TUNE_LEVER}; with the bloom only)",
            s.wet.name(),
            if rains { "rains" } else { "is dry" },
            s.fit,
            s.strength,
            s.reach,
            s.streak,
            s.far,
            s.shore,
        );
    }
    settings
}

/// The sheen in force and whether the flight rains: the flight's
/// ([`settle`]), or before any the environment's, dry.
fn settled() -> (Option<Settings>, bool) {
    let (settings, rains) = SETTLED
        .lock()
        .ok()
        .and_then(|s| *s)
        .unwrap_or_else(|| (read(), false));
    match STILL.lock().ok().and_then(|s| *s) {
        Some(still) => (still, rains),
        None => (settings, rains),
    }
}

/// **The block's four rows** for `settings` under `rains`: the terms, what
/// is wet, and the bloom's strength (the cockpit's depth in `wet`'s last).
#[must_use]
pub fn rows(settings: Settings, rains: bool, cockpit_depth: f32, strength: f32) -> Rows {
    let ground = if rains && settings.wet != Choice::Water {
        settings.ground_gain
    } else {
        0.0
    };
    let shore = if settings.wet == Choice::Wet {
        settings.shore * UNITS
    } else {
        0.0
    };
    [
        [
            settings.strength,
            settings.reach * UNITS,
            settings.streak,
            settings.far * UNITS,
        ],
        [1.0, ground, shore, cockpit_depth],
        [strength, settings.debug, settings.reaches, settings.wide],
        [settings.jitter, settings.taps, settings.up, settings.gate],
        [
            settings.fit,
            settings.pick,
            settings.full,
            settings.tol * UNITS,
        ],
    ]
}

// Water-only and dry scenes have no rain streak on land. Preserve their
// original water encoding and blend, even during a bright explosion.
fn needs_plant_mask(settings: Settings, rains: bool) -> bool {
    settings.fit > 2.5 && rains && settings.wet != Choice::Water && settings.ground_gain > 0.0
}

fn plant_mask_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        !matches!(
            std::env::var("MERCS_SHEEN_FOLIAGE").as_deref(),
            Ok("off" | "0")
        )
    })
}

/// **The view the sheen reflects in**: the frame's first view of the world
/// with the whole depth range, its projection about the eye into the
/// scene's clip space and back, column-major, and its rectangle in the
/// scene's uv.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    clip: [f32; 16],
    unclip: [f32; 16],
    rect: [f32; 4],
}

/// The inverse of a row-major 4x4 matrix, `None` if it has none.
fn inverse(m: [[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = m;
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for column in 0..4 {
        let pivot =
            (column..4).max_by(|&x, &y| a[x][column].abs().total_cmp(&a[y][column].abs()))?;
        if a[pivot][column].abs() < 1e-30 {
            return None;
        }
        a.swap(column, pivot);
        out.swap(column, pivot);
        let scale = 1.0 / a[column][column];
        for k in 0..4 {
            a[column][k] *= scale;
            out[column][k] *= scale;
        }
        for row in 0..4 {
            if row != column {
                let f = a[row][column];
                for k in 0..4 {
                    a[row][k] -= f * a[column][k];
                    out[row][k] -= f * out[column][k];
                }
            }
        }
    }
    Some(out)
}

/// **The view of `view_projection`** (a frame's, GL-style, about the eye)
/// drawn into `viewport` of a scene `size` pixels: `None` unless its depth
/// range is the whole (the world's) and its rectangle holds pixels.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn view_of(
    view_projection: mercs_render::math::Mat4,
    viewport: &mercs_render::device::Viewport,
    size: (u32, u32),
) -> Option<View> {
    // A perspective (the shadow map's cascades draw the world first, by an
    // orthographic projection into their own 2048 square: its `w` row is
    // `0, 0, 0, 1`), inside the scene and the most of it (not a feed in
    // its corner).
    let m = view_projection.0;
    let r = viewport.rect;
    let (sw, sh) = (i64::from(size.0), i64::from(size.1));
    let (x, y, w, h) = (
        i64::from(r.x),
        i64::from(r.y),
        i64::from(r.width),
        i64::from(r.height),
    );
    if viewport.depth_range != (0.0, 1.0)
        || m[12].abs() + m[13].abs() + m[14].abs() < 0.5
        || x < 0
        || y < 0
        || x + w > sw
        || y + h > sh
        || w * 2 < sw
        || h * 2 < sh
    {
        return None;
    }
    let columns = super::remade::clip_matrix(view_projection, (0.0, 1.0));
    let rows: [[f64; 4]; 4] =
        std::array::from_fn(|r| std::array::from_fn(|c| f64::from(columns[c * 4 + r])));
    let back = inverse(rows)?;
    #[allow(clippy::cast_possible_truncation)]
    let unclip = std::array::from_fn(|i| back[i % 4][i / 4] as f32);
    let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
    Some(View {
        clip: columns,
        unclip,
        rect: [
            r.x as f32 / w,
            r.y as f32 / h,
            r.width as f32 / w,
            r.height as f32 / h,
        ],
    })
}

/// The sheen's pipelines, its layout and its block.
pub(super) struct Passes {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pub(super) layer: wgpu::RenderPipeline,
    /// The layer and the composite kept to the ground ([`Settings::fit`] 3,
    /// sheen4), made on the first frame that asks.
    kept: Option<(
        wgpu::RenderPipeline,
        wgpu::RenderPipeline,
        wgpu::RenderPipeline,
    )>,
    pub(super) composite: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    block: wgpu::Buffer,
    /// The layer at the scene's whole size ([`Settings::full`], a
    /// diagnostic), made on the first frame that asks, with its size.
    pub(super) full: Option<((u32, u32), wgpu::TextureView)>,
}

impl Passes {
    pub(super) fn new(device: &wgpu::Device) -> Self {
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
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sheen"),
            entries: &[
                texture(0, float),
                texture(1, float),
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
                        min_binding_size: std::num::NonZeroU64::new(BLOCK),
                    },
                    count: None,
                },
                texture(5, float),
                texture(6, float),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sheen"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sheen"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let pipeline = |entry: &'static str, format, blend| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let layer = pipeline("layer", wgpu::TextureFormat::Rgba16Float, None);
        let composite = pipeline("composite", super::FRAME_FORMAT, Some(screen_blend()));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sheen"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sheen"),
            size: BLOCK,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            pipeline_layout,
            layer,
            kept: None,
            composite,
            sampler,
            block,
            full: None,
        }
    }

    /// The layer and the composite kept to the ground ([`Settings::fit`] 3),
    /// made once from [`SOURCE`] and [`KEPT_SOURCE`] together (the flown
    /// entries' module is [`SOURCE`]'s alone).
    fn ensure_kept(&mut self, device: &wgpu::Device) {
        if self.kept.is_some() {
            return;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sheen kept"),
            source: wgpu::ShaderSource::Wgsl(format!("{SOURCE}\n{KEPT_SOURCE}").into()),
        });
        let pipeline = |entry: &'static str, format, blend| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let layer = pipeline("layer_kept", wgpu::TextureFormat::Rgba16Float, None);
        let composite = pipeline("composite_kept", super::FRAME_FORMAT, Some(screen_blend()));
        let masked = pipeline("composite_masked", super::FRAME_FORMAT, None);
        self.kept = Some((layer, composite, masked));
    }

    /// **The layer's and the composite's pipelines for `rows`**, and the
    /// rows to write: kept to the ground where the fit is 3 (its rows then
    /// say fit 1), else the flown entries with the rows as they are.
    pub(super) fn pipelines_for(
        &self,
        rows: Rows,
    ) -> (&wgpu::RenderPipeline, &wgpu::RenderPipeline, Rows) {
        let (kept, rows) = kept_rows(rows);
        match self.kept.as_ref().filter(|_| kept) {
            Some((layer, composite, masked)) => (
                layer,
                if rows[1][0] > 1.5 { masked } else { composite },
                rows,
            ),
            None => (&self.layer, &self.composite, rows),
        }
    }

    /// The layer's target at the scene's whole `size` ([`Settings::full`]),
    /// made or remade to it.
    fn ensure_full(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.full.as_ref().is_some_and(|(s, _)| *s == size) {
            return;
        }
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("sheen layer, whole size"),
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
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.full = Some((size, view));
    }

    /// The block for this frame: `view` and the `rows` ([`rows`]).
    pub(super) fn write(&self, queue: &wgpu::Queue, view: &View, rows: Rows) {
        let mut floats = Vec::with_capacity((BLOCK / 4) as usize);
        floats.extend(view.clip);
        floats.extend(view.unclip);
        floats.extend(view.rect);
        for row in rows {
            floats.extend(row);
        }
        let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.block, 0, &bytes);
    }

    /// A pass's bindings: the two glow levels, the depth and `extra` (the
    /// frame for the layer, the layer for the composite).
    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        glow: &wgpu::TextureView,
        wide: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        extra: &wgpu::TextureView,
        scene: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sheen"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(glow),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(wide),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.block.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(extra),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
            ],
        })
    }
}

/// The bloom's screen blend; the frame's alpha set back to one (the water's
/// mark wiped).
const fn screen_blend() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::OneMinusDst,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

/// **Whether `rows` ask for the layer kept to the ground** (the fit 3), and
/// the rows the shaders read: the fit 1 there (the kept layer is fitted, and
/// the composite gathers two by two).
#[must_use]
pub fn kept_rows(rows: Rows) -> (bool, Rows) {
    let mut out = rows;
    let kept = rows[4][0] > 2.5;
    if kept {
        out[4][0] = 1.0;
    }
    (kept, out)
}

/// **`MERCS_SHEEN_TRACE=on`**: the view the sheen reflects in said each
/// frame (as `debug` does, without changing the picture).
fn traced() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| {
        std::env::var("MERCS_SHEEN_TRACE").is_ok_and(|v| matches!(v.trim(), "on" | "1"))
    })
}

/// What a bloomed frame hands its passes when the sheen is asked: the
/// pipelines, and the timer row of the layer.
pub(super) const ROW: gpu_timer::Part = gpu_timer::Part::Sheen;

impl Hardware {
    /// **The view the sheen reflects in**, noted from a world or terrain
    /// draw: the frame's first with the whole depth range, when the sheen
    /// and the bloom are asked.
    pub(super) fn note_sheen_view(&mut self, view_projection: mercs_render::math::Mat4) {
        if self.bloom.sheen_view.is_some() || !self.bloom.asked_any() {
            return;
        }
        if settled().0.is_none() {
            return;
        }
        self.bloom.sheen_view = view_of(view_projection, &self.viewport, (self.width, self.height));
        if let Some(view) = self
            .bloom
            .sheen_view
            .filter(|_| settled().0.is_some_and(|s| s.debug > 0.0) || traced())
        {
            eprintln!(
                "sheen: view {:?} of {}x{}, depth range {:?}, clip {:?}",
                view.rect, self.width, self.height, self.viewport.depth_range, view.clip
            );
        }
    }

    /// Only tag visible plants when a fitted composite will consume the tag.
    /// The comparison switch restores the previous depth-only fit.
    pub(super) fn mask_sheen_plants(&self) -> bool {
        if self.bloom.sheen_view.is_none() || !plant_mask_enabled() {
            return false;
        }
        let (settings, rains) = settled();
        settings.is_some_and(|s| needs_plant_mask(s, rains))
    }

    /// **This frame's sheen**, when asked and a view was noted: its settings
    /// and whether the flight rains, the pipelines made on the first.
    pub(super) fn sheen_for_frame(&mut self) -> Option<(Settings, bool, View)> {
        let view = self.bloom.sheen_view?;
        let (settings, rains) = settled();
        let settings = settings?;
        if self.bloom.sheen.is_none() {
            self.bloom.sheen = Some(Passes::new(&self.gpu.device));
        }
        if settings.fit > 2.5 {
            if let Some(passes) = self.bloom.sheen.as_mut() {
                passes.ensure_kept(&self.gpu.device);
            }
        }
        if settings.full > 0.5 {
            let size = (self.width, self.height);
            if let Some(passes) = self.bloom.sheen.as_mut() {
                passes.ensure_full(&self.gpu.device, size);
            }
        }
        if traced() {
            // The size of every target the sheen reads (sheen3), once.
            static SAID: std::sync::Once = std::sync::Once::new();
            let (w, h) = (self.width, self.height);
            SAID.call_once(|| {
                eprintln!(
                    "sheen: sizes: the frame and its depth {w}x{h}, the glow (the bloom's quarter) \
                     {}x{}, the wide glow (its eighth) {}x{}, the layer {}",
                    (w / 4).max(1),
                    (h / 4).max(1),
                    (w / 8).max(1),
                    (h / 8).max(1),
                    if settings.full > 0.5 {
                        format!("{w}x{h} (full=1)")
                    } else {
                        format!(
                            "{}x{} (the quarter's second texture)",
                            (w / 4).max(1),
                            (h / 4).max(1)
                        )
                    },
                );
            });
        }
        Some((settings, rains, view))
    }
}

#[cfg(test)]
#[path = "sheen_coverage_tests.rs"]
mod coverage_tests;

#[cfg(test)]
mod tests {
    use super::{
        Choice, KEPT_SOURCE, SOURCE, flight_settings, inverse, kept_rows, rows, settings_of,
        still_variants, view_of,
    };

    /// Off unless a choice is named; each choice what it counts as wet, and
    /// the tune's keys; the block's rows by the choice and the rain; the
    /// inverse undoes its matrix; and the shader validates with both
    /// entries.
    #[test]
    #[allow(clippy::needless_range_loop)]
    fn the_sheen_reads_its_levers_and_its_shader_validates() {
        for word in [None, Some(""), Some("off"), Some("0"), Some("bogus")] {
            assert_eq!(settings_of(word, None), None, "{word:?}");
        }
        assert_eq!(flight_settings(true, None, None), None);
        assert_eq!(flight_settings(false, Some("off"), None), None);
        assert_eq!(
            flight_settings(false, None, None),
            settings_of(Some("rain"), Some("fit=3"))
        );
        assert_eq!(
            flight_settings(false, None, Some("fit=1")),
            settings_of(Some("rain"), Some("fit=1"))
        );
        let water = settings_of(Some("water"), None).expect("water");
        let rain = settings_of(Some(" Rain "), None).expect("rain");
        assert!(!super::preview("bet1scn1", false, Some("both")));
        assert!(super::preview("spa2scn1", false, Some("space")));
        assert!(super::preview("iva1scn1", true, Some("snow")));
        assert!(!super::preview("spa1scn1", false, None));
        assert_eq!(
            rows(
                super::Settings {
                    ground_gain: 0.23,
                    ..rain
                },
                true,
                0.01,
                2.0
            )[1][1],
            0.23
        );
        let wet = settings_of(Some("wet"), Some("strength=2,shore=5,far=-3,bogus")).expect("wet");
        assert_eq!(
            (water.wet, rain.wet, wet.wet),
            (Choice::Water, Choice::Rain, Choice::Wet)
        );
        assert!((water.strength - 1.0).abs() < 1e-6 && (wet.strength - 2.0).abs() < 1e-6);
        assert!((wet.shore - 5.0).abs() < 1e-6 && (wet.far - 400.0).abs() < 1e-6);
        // The ground is wet only in rain and not under `water`; the shore
        // only under `wet`.
        assert_eq!(rows(water, true, 0.01, 2.0)[1], [1.0, 0.0, 0.0, 0.01]);
        assert_eq!(rows(rain, true, 0.01, 2.0)[1], [1.0, 1.0, 0.0, 0.01]);
        assert_eq!(rows(rain, false, 0.01, 2.0)[1], [1.0, 0.0, 0.0, 0.01]);
        assert_eq!(rows(wet, false, 0.01, 8.0)[1], [1.0, 0.0, 500.0, 0.01]);
        assert_eq!(rows(wet, false, 0.01, 8.0)[2], [8.0, 0.0, 2.0, 0.0]);
        // The streak's form: sheen2's unless the tune names another;
        // `flown` the form flown on 2026-12-09.
        assert_eq!(rows(rain, true, 0.01, 2.0)[3], [0.0, 8.0, 1.0, 2.0]);
        // The layer's fit (sheen3): as flown on 2026-12-10 unless the tune
        // says; `fit=1` by the surface's height from the farthest pixel.
        assert_eq!(rows(rain, true, 0.01, 2.0)[4], [0.0, 1.0, 0.0, 50.0]);
        let fits = |tune| {
            rows(
                settings_of(Some("rain"), Some(tune)).expect("rain"),
                true,
                0.01,
                2.0,
            )[4]
        };
        assert_eq!(fits("fit=1"), [1.0, 1.0, 0.0, 50.0]);
        assert_eq!(fits("fit=7,pick=0,full=1,tol=0.2"), [2.0, 0.0, 1.0, 20.0]);
        // The layer kept to the ground (sheen4): the fit 3, its own pipeline,
        // the shaders told fit 1; every other fit's rows as they are.
        assert_eq!(fits("fit=3"), [3.0, 1.0, 0.0, 50.0]);
        let kept = rows(
            settings_of(Some("rain"), Some("fit=3")).expect("rain"),
            true,
            0.01,
            2.0,
        );
        assert!(kept_rows(kept).0);
        assert_eq!(kept_rows(kept).1[4], [1.0, 1.0, 0.0, 50.0]);
        assert_eq!(kept_rows(kept).1[..4], kept[..4]);
        for tune in ["", "fit=1", "fit=2", "fit=7"] {
            let r = rows(
                settings_of(Some("rain"), Some(tune)).expect("rain"),
                true,
                0.01,
                2.0,
            );
            assert_eq!(kept_rows(r), (false, r), "{tune}");
        }
        let flown = settings_of(Some("rain"), Some("flown")).expect("rain");
        assert_eq!(rows(flown, true, 0.01, 2.0)[3], [1.0, 4.0, 0.0, 1.0]);
        let formed = settings_of(
            Some("rain"),
            Some("jitter=1,taps=4,up=0,gate=0,reaches=1,wide=1"),
        )
        .expect("rain");
        assert_eq!(rows(formed, true, 0.01, 2.0)[3], [1.0, 4.0, 0.0, 0.0]);
        assert_eq!(rows(formed, true, 0.01, 2.0)[2], [2.0, 0.0, 1.0, 1.0]);
        // The stills' variants: a name, a word, a tune; `off` draws none.
        let variants = still_variants("off:off;base:rain;rough:rain/jitter=1,taps=4;:wet;bad");
        assert_eq!(variants.len(), 3);
        assert_eq!((variants[0].0.as_str(), variants[0].1), ("off", None));
        assert_eq!(variants[1].1, Some(rain));
        assert!(
            variants[2]
                .1
                .is_some_and(|s| s.jitter > 0.5 && s.taps < 5.0)
        );

        let m = [
            [1.2, 0.0, 0.3, 0.0],
            [0.0, 1.7, 0.0, 0.2],
            [0.0, 0.0, -1.0, -0.2],
            [0.0, 0.0, -1.0, 0.0],
        ];
        let back = inverse(m).expect("invertible");
        for (i, row) in m.iter().enumerate() {
            for j in 0..4 {
                let v: f64 = (0..4).map(|k| row[k] * back[k][j]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((v - want).abs() < 1e-9, "{i},{j}: {v}");
            }
        }
        // The shadow map's orthographic view is never the one reflected in;
        // a perspective over the whole scene is.
        let frame = mercs_render::device::Viewport::frame(1920, 1080);
        assert!(view_of(mercs_render::math::Mat4::IDENTITY, &frame, (1920, 1080)).is_none());
        let mut perspective = mercs_render::math::Mat4::IDENTITY;
        perspective.0[14] = -1.0;
        perspective.0[15] = 0.0;
        perspective.0[11] = -0.2;
        assert!(view_of(perspective, &frame, (1920, 1080)).is_some());
        assert!(view_of(perspective, &frame, (4096, 4096)).is_none());
        let module = wgpu::naga::front::wgsl::parse_str(SOURCE).expect("sheen.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("sheen.wgsl validates");
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        for entry in ["fullscreen", "layer", "composite"] {
            assert!(entries.contains(&entry), "{entry} missing");
        }
        // The kept layer's module: the flown one with `sheen_kept.wgsl` after.
        let module = wgpu::naga::front::wgsl::parse_str(&format!("{SOURCE}\n{KEPT_SOURCE}"))
            .expect("sheen.wgsl with sheen_kept.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("sheen.wgsl with sheen_kept.wgsl validates");
        for entry in ["layer_kept", "composite_kept", "composite_masked"] {
            assert!(
                module.entry_points.iter().any(|e| e.name == entry),
                "{entry} missing"
            );
        }
    }
}
