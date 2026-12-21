//! **The distant spires on the device** (N17, `MERCS_SKY=modern`;
//! `sky_spires.wgsl`): the mesh [`SkyAssets::spires`] taken up when the
//! sky's revision is new (positions, normals, the strip's texels and the
//! column's colour, 36 bytes a corner; 32-bit indices), and the ring's
//! painted strip for its rock. One indexed draw a view, after the modern
//! sky, at the frame's far depth where the world left it clear, writing no
//! depth; backs culled.
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{SkyAssets, SkyFrame, SpireFrame, SpireMesh};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = concat!(
    include_str!("sky_spires.wgsl"),
    include_str!("fog_layer.wgsl")
);

/// **The spires' look** (ADR 0270; the owner on `out1scn1`, checklist 8:
/// the distant peaks "look a bit low-detail compared to the rest of the
/// scene now, and stand out a bit too much in the distance for what should
/// be a bit more distance fog-concealed"). **Unset, or any other word,
/// `detail`** (his pick on checklist 9's addendum, 2026-12-10: "Detail."):
/// the haze and a detail layer, gullies down the slopes and a finer grain,
/// read by the light as a height and laid on the rock's tone; `haze` the
/// air between thickened and made thicker low, so the feet sit in it and
/// the summits stand clearer ([`LOOK_AIR`]); **`n17` the look he flew
/// before**, the shader's text as N17 wrote it, to the byte. Enhanced's sky
/// alone draws spires.
pub const LOOK_LEVER: &str = "MERCS_SKY_SPIRES_LOOK";
/// `MERCS_SKY_SPIRES_AIR=<km>`: the look's air length, kilometres of air at
/// the eye's height over which the range halves toward the horizon's colour
/// (`1..=100`) on every world; [`ONE_AIR`] [`LOOK_AIR`] on every world (the
/// air as flown to checklist 10); anything else the world's: [`THIN_AIR`] on
/// a thin-aired world, [`LOOK_AIR`] on the others. Only with [`LOOK_LEVER`].
pub const AIR_LEVER: &str = "MERCS_SKY_SPIRES_AIR";
/// The look's air length, world units (6 km; N17's is 35 km).
pub const LOOK_AIR: f32 = 600_000.0;
/// **The air on a thin-aired world** (ADR 0270's amendment of 2026-12-12; the
/// owner on `gra1scn1`, checklist 10: "I feel that this world implies less
/// atmosphere"), world units: 12 km, **a stand-in**, the length ADR 0270 saw
/// keep `gra1`'s rock at dusk, not a value the original carries. Which worlds
/// are thin is the original's data (`crate::sky_modern::thin_air`).
pub const THIN_AIR: f32 = 1_200_000.0;
/// [`AIR_LEVER`]'s word for one length on every world, [`LOOK_AIR`].
pub const ONE_AIR: &str = "one";

/// Which look the spires take ([`LOOK_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Look {
    /// N17's, as drawn before ADR 0270 and flown to checklist 9 (`n17`).
    N17,
    /// The air thickened, and thicker low.
    Haze,
    /// The haze and the detail layer: the default (the owner's pick).
    #[default]
    Detail,
}

impl Look {
    /// The lever's word: `n17` (the look flown before) or `haze`; anything
    /// else, unset included, `detail`.
    #[must_use]
    pub fn from_word(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("n17") => Self::N17,
            Some("haze") => Self::Haze,
            _ => Self::Detail,
        }
    }

    /// The lever's.
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_word(std::env::var(LOOK_LEVER).ok().as_deref())
    }

    /// The air length the look draws with, world units: N17's `n17`, else
    /// [`AIR_LEVER`]'s kilometres where `air` names a number in `1..=100`,
    /// else [`LOOK_AIR`] where it names [`ONE_AIR`] or the world is not
    /// `thin`, else [`THIN_AIR`].
    #[must_use]
    pub fn air(self, n17: f32, air: Option<&str>, thin: bool) -> f32 {
        if self == Self::N17 {
            return n17;
        }
        let one = air.is_some_and(|w| w.trim().eq_ignore_ascii_case(ONE_AIR));
        let world = if thin && !one { THIN_AIR } else { LOOK_AIR };
        air.and_then(|w| w.trim().parse::<f32>().ok())
            .filter(|km| (1.0..=100.0).contains(km))
            .map_or(world, |km| km * 100_000.0)
    }
}

/// The text the haze replaces: N17's air, by distance alone.
const N17_AIR: &str = "kept * (1.0 - exp2(-length(in.about_eye) / s.air.w))";
/// The haze's in its place.
const HAZE_AIR: &str = "kept * low_air(in.about_eye, s.air.w)";
/// N17's normal, which the detail replaces (its tone set there too).
const N17_NORMAL: &str = "    let n = normalize(in.normal);\n";
/// Where the look's functions go: before the fragment's entry.
const ENTRY: &str = "@fragment\nfn fs_main(";

/// **The look's functions** (ADR 0270). The haze: an atmosphere thinning
/// with height over the eye (scale height 1.5 km), so a ray's air is its
/// length times `H / h (1 - e^(-h/H))` for a point `h` above the eye: the
/// feet take the whole of it, a summit 3 km up under half.
const HAZE_FNS: &str = "// ADR 0270's haze: the air thicker low.
const LOOK_SCALE: f32 = 150000.0;

fn low_air(p: vec3<f32>, air: f32) -> f32 {
    let h = max(p.y, 0.0) / LOOK_SCALE;
    let thin = select(1.0, (1.0 - exp(-h)) / h, h > 1.0e-3);
    return 1.0 - exp2(-length(p) * thin / air);
}

";

/// The detail layer: a height of gullies (noise stretched down the slope)
/// and a finer grain, each octave faded out where a pixel spans a quarter
/// of it, read by the light through the screen's derivatives (a bump) and
/// laid on the tone; the painted range's snow brighter where a face looks
/// up and duller on the steep.
const DETAIL_FNS: &str = "// ADR 0270's detail: gullies and a grain, as a height and a tone.
fn look_relief(w: vec3<f32>, span: f32) -> f32 {
    let gullies = value(vec3<f32>(w.x / 4000.0, w.y / 16000.0, w.z / 4000.0));
    let grain = value(w / 1600.0);
    let keep_gullies = 1.0 - smoothstep(1000.0, 2000.0, span);
    let keep_grain = 1.0 - smoothstep(400.0, 800.0, span);
    return 0.5 + (gullies - 0.5) * keep_gullies + (grain - 0.5) * 0.45 * keep_grain;
}

fn look_normal(w: vec3<f32>, n: vec3<f32>, h: f32) -> vec3<f32> {
    let dx = dpdx(w);
    let dy = dpdy(w);
    let hx = dpdx(h) * 10000.0;
    let hy = dpdy(h) * 10000.0;
    let r1 = cross(dy, n);
    let r2 = cross(n, dx);
    let det = dot(dx, r1);
    let bent = abs(det) * n - sign(det) * (hx * r1 + hy * r2);
    let len = length(bent);
    return select(n, bent / len, len > 1.0e-6 * max(abs(det), 1.0e-6));
}

";

/// **The shader for a look**: N17's text itself, or N17's with the look's
/// functions before the fragment's entry and its lines in place of N17's.
#[must_use]
pub fn shader_for(look: Look) -> std::borrow::Cow<'static, str> {
    match look {
        Look::N17 => std::borrow::Cow::Borrowed(SHADER),
        Look::Haze | Look::Detail => {
            let mut fns = String::from(HAZE_FNS);
            if look == Look::Detail {
                fns.push_str(DETAIL_FNS);
            }
            fns.push_str(ENTRY);
            let mut text = SHADER
                .replacen(ENTRY, &fns, 1)
                .replacen(N17_AIR, HAZE_AIR, 1);
            if look == Look::Detail {
                text = text
                    .replacen(
                        N17_NORMAL,
                        "    let span = max(length(dpdx(in.world)), length(dpdy(in.world)));\n    \
                         let relief = look_relief(in.world, span);\n    \
                         let n = look_normal(in.world, normalize(in.normal), relief);\n    \
                         let snow = smoothstep(0.6, 0.8, max(painted.r, max(painted.g, painted.b)));\n    \
                         rock = rock * mix(0.6 + 0.8 * relief,0.8 + 0.35 * smoothstep(0.3, 0.8, n.y), snow);\n",
                        1,
                    );
            }
            std::borrow::Cow::Owned(text)
        }
    }
}

/// Where the cloud in front goes in: after the spires' air, before the
/// world's fog (as the sky fogs its clouds).
const FOG_LINE: &str = "    // The depth fog through the sky's layer";

/// **The spires in the clouds' volume** (ADR 0263,
/// `MERCS_SKY_VOLUME_PEAKS=on`; the owner on checklist 8, "perhaps we
/// could have the clouds intersect the distant mountain peaks", and on
/// checklist 9's addendum, the peaks "need to blend in a bit with the
/// clouds"): the volume's resolved image and where its cloud starts and
/// turns opaque (`sky_volume.wgsl`'s march), read at the fragment's pixel;
/// the share of the cloud in front of the spire's own distance kept over
/// its rock, ramped from where the cloud starts to where it is mostly
/// opaque (outback-australia's composite against depth), the four texels
/// round it blended bilinear (the other project takes the nearest by that
/// start, for tight edges against near towers; on a far peak it left the
/// quarter image's stair along a cloud's base). Hazed and faded at the
/// horizon as the volume's composite does the sky's.
const IN_CLOUD_FNS: &str = "// ADR 0263's spires in the cloud.
struct VolumeView {
    viewport: vec4<f32>,
    size: vec4<f32>,
}

@group(1) @binding(0) var<uniform> volume_view: VolumeView;
@group(1) @binding(1) var volume_colour: texture_2d<f32>;
@group(1) @binding(2) var volume_clamp: sampler;
@group(1) @binding(3) var volume_far: texture_2d<f32>;

fn in_cloud(frag: vec2<f32>, p: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    let reach = length(p);
    let d = p / max(reach, 1.0);
    if d.y < 0.012 {
        return under;
    }
    let size = max(volume_view.size.xy, vec2<f32>(1.0));
    let texel = (frag - volume_view.viewport.xy) / max(volume_view.size.z, 1.0);
    let c = textureSampleLevel(volume_colour, volume_clamp, texel / size, 0.0);
    if c.a <= 0.002 {
        return under;
    }
    // The spire's distance as the march stores its own (100,000 units).
    let at = reach / 100000.0;
    // Each of the four texels' share in front, blended as the colour is
    // (bilinear), so a cloud's base crosses a peak without the quarter
    // image's stair; the ramp at least a kilometre deep.
    let corner_at = texel - vec2<f32>(0.5);
    let corner = vec2<i32>(floor(corner_at));
    let w = corner_at - floor(corner_at);
    let top = vec2<i32>(size) - vec2<i32>(1);
    var kept = 0.0;
    var start = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let t = clamp(corner + o, vec2<i32>(0), top);
        let span = textureLoad(volume_far, t, 0).gb;
        let k = select(0.0, clamp((at - span.x) / max(span.y - span.x, 1.0), 0.0, 1.0), span.x > 0.0);
        let f = vec2<f32>(o);
        let weight = mix(1.0 - w.x, w.x, f.x) * mix(1.0 - w.y, w.y, f.y);
        kept += k * weight;
        start += select(at, span.x, span.x > 0.0) * weight;
    }
    let alpha = clamp(c.a * kept, 0.0, 1.0);
    let transmit = 1.0 - alpha;
    let cloud = max(c.rgb * kept, vec3<f32>(0.0)) + under * transmit;
    let far = 1.0 - exp(-max(start, 0.0) * 100000.0 / 2.5e6);
    let fade = smoothstep(0.012, 0.07, d.y);
    let hazed = mix(cloud, s.air.rgb * alpha + under * transmit, far);
    return mix(under, hazed, fade);
}

";

/// **The shader for a look in the clouds' volume**: [`shader_for`]'s with
/// the in-cloud part before the fragment's entry and its call before the
/// world's fog.
#[must_use]
pub fn shader_in_cloud(look: Look) -> String {
    let text = shader_for(look);
    let mut fns = String::from(IN_CLOUD_FNS);
    fns.push_str(ENTRY);
    text.replacen(ENTRY, &fns, 1).replacen(
        FOG_LINE,
        &format!("    colour = in_cloud(in.clip.xy, in.about_eye, colour);\n{FOG_LINE}"),
        1,
    )
}
/// The shader's `Spires`: one matrix and seven vec4s.
const BLOCK_SIZE: u64 = 64 + 7 * 16 + mercs_render::fog_layer::TERMS_BYTES;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;
/// A corner's bytes: position, normal, texel, colour.
pub const CORNER_BYTES: u64 = 12 + 12 + 8 + 4;
/// Which winding faces the eye: the mesh is wound counter-clockwise seen
/// from its normal's side (`mercs_texgen::spires`), and this projection
/// keeps that sense.
const FRONT: wgpu::FrontFace = wgpu::FrontFace::Ccw;

/// What the device holds for the spires.
pub(in crate::hardware) struct Spires {
    pipeline: wgpu::RenderPipeline,
    /// The pipeline in the clouds' volume (`MERCS_SKY_VOLUME_PEAKS=on`),
    /// made on its first draw.
    in_cloud: Option<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    around: wgpu::Sampler,
    strip: wgpu::TextureView,
    corners: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    count: u32,
    held: Option<u64>,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    store: Option<Spires>,
    refused: bool,
    /// Whether the device refused the pipeline in the cloud.
    cloud_refused: bool,
}

/// **A mesh's corners as the vertex buffer holds them.**
#[must_use]
pub fn corner_bytes(mesh: &SpireMesh) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(mesh.vertices.len() * CORNER_BYTES as usize);
    for (k, v) in mesh.vertices.iter().enumerate() {
        for f in v {
            bytes.extend_from_slice(&f.to_le_bytes());
        }
        let t = mesh.texels.get(k).copied().unwrap_or([0.0; 2]);
        bytes.extend_from_slice(&t[0].to_le_bytes());
        bytes.extend_from_slice(&t[1].to_le_bytes());
        let c = mesh.colours.get(k).copied().unwrap_or([96, 96, 96, 255]);
        bytes.extend_from_slice(&c);
    }
    bytes
}

/// **One draw's block**, as the shader's `Spires` reads it.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, spires: &SpireFrame, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    for column in 0..4 {
        for row in 0..4 {
            floats.push(frame.view_projection.0[row * 4 + column]);
        }
    }
    floats.extend(spires.offset);
    floats.push(depth_range.1);
    // The light's colour's `w` carries the spires' clearing (S9).
    let clearing = spires.clearing.clamp(0.0, 1.0);
    match spires.light {
        Some((towards, colour)) => {
            let d = towards.normalised();
            floats.extend([d.x, d.y, d.z, 1.0]);
            floats.extend(colour);
            floats.push(clearing);
        }
        None => floats.extend([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, clearing]),
    }
    floats.extend(spires.ambient);
    floats.push(spires.storm);
    match spires.fog {
        Some((colour, distance, share)) => {
            floats.extend(colour);
            floats.push(1.0);
            floats.extend([
                distance,
                share,
                spires.curve.index(),
                if spires.layer { 1.0 } else { 0.0 },
            ]);
        }
        None => floats.extend([0.0; 8]),
    }
    floats.extend(spires.air.0);
    floats.push(spires.air.1.max(0.0));
    // The mist's layer of fog (ADR 0207), the modern sky's.
    floats.extend(mercs_render::raster::FogLayer::terms(
        frame.modern.as_ref().and_then(|m| m.fog_layer),
    ));
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

fn strip_view(device: &wgpu::Device, queue: &wgpu::Queue, assets: &SkyAssets) -> wgpu::TextureView {
    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    let (w, h, bytes) = match assets.ring.as_ref().filter(|i| {
        i.width > 0 && i.height > 0 && i.rgba.len() == (i.width * i.height * 4) as usize
    }) {
        Some(image) => (image.width, image.height, image.rgba.as_slice()),
        None => (1, 1, &CLEAR[..]),
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("spires strip"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
    strip: &wgpu::TextureView,
    around: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("spires"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: blocks,
                    offset: 0,
                    size: NonZeroU64::new(BLOCK_SIZE),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(strip),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(around),
            },
        ],
    })
}

impl Spires {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("spires"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(BLOCK_SIZE),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline = make_pipeline(device, &[&layout], shader_for(Look::from_env()));
        let around = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("spires strip"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let strip = strip_view(device, queue, &SkyAssets::default());
        let blocks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spires blocks"),
            size: 4 * BLOCK_SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = make_group(device, &layout, &blocks, &strip, &around);
        Self {
            pipeline,
            in_cloud: None,
            layout,
            group,
            blocks,
            around,
            strip,
            corners: None,
            indices: None,
            count: 0,
            held: None,
        }
    }
}

/// **The spires' pipeline** of `source` over `layouts`: the mesh's corners,
/// backs culled, at the frame's far depth tested and not written.
fn make_pipeline(
    device: &wgpu::Device,
    layouts: &[&wgpu::BindGroupLayout],
    source: std::borrow::Cow<'_, str>,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sky_spires.wgsl"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("spires"),
        bind_group_layouts: layouts,
        push_constant_ranges: &[],
    });
    let attributes = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 12,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 24,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Unorm8x4,
            offset: 32,
            shader_location: 3,
        },
    ];
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("spires"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: CORNER_BYTES,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            }],
        },
        primitive: wgpu::PrimitiveState {
            front_face: FRONT,
            cull_mode: Some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FRAME_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

impl Spires {
    /// Take up a mission's mesh and strip.
    fn take_up(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, assets: &SkyAssets) {
        use wgpu::util::DeviceExt;
        self.strip = strip_view(device, queue, assets);
        self.group = make_group(
            device,
            &self.layout,
            &self.blocks,
            &self.strip,
            &self.around,
        );
        match assets.spires.as_ref().filter(|m| !m.indices.is_empty()) {
            Some(mesh) => {
                self.corners = Some(
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("spires corners"),
                        contents: &corner_bytes(mesh),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                );
                let indices: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
                self.indices = Some(
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("spires indices"),
                        contents: &indices,
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                );
                self.count = mesh.indices.len() as u32;
            }
            None => {
                self.corners = None;
                self.indices = None;
                self.count = 0;
            }
        }
        self.held = Some(assets.revision);
    }
}

impl Hardware {
    pub(in crate::hardware) fn prepare_spires(&mut self) -> bool {
        if self.sky.spires.refused {
            return false;
        }
        if self.sky.spires.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Spires::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the distant spires ({error})");
                self.sky.spires.refused = true;
                return false;
            }
            self.sky.spires.store = Some(made);
        }
        true
    }

    /// **Record one view's spires**, after its modern sky: the mesh taken up
    /// when the sky's revision is new, the view's block, one command.
    /// `false` when there is no mesh or the device refused the pipeline.
    /// `in_volume`: the view's sky took the clouds' volume, so with
    /// `MERCS_SKY_VOLUME_PEAKS=on` the spires keep the cloud in front of
    /// them ([`shader_in_cloud`]).
    pub(super) fn record_spires(
        &mut self,
        frame: &SkyFrame<'_>,
        spires: &SpireFrame,
        in_volume: bool,
    ) -> bool {
        if frame.assets.spires.is_none() || !self.prepare_spires() {
            return false;
        }
        let Some(store) = self.sky.spires.store.as_mut() else {
            return false;
        };
        if store.held != Some(frame.assets.revision) {
            store.take_up(&self.gpu.device, &self.gpu.queue, frame.assets);
        }
        if store.count == 0 {
            return false;
        }
        let in_cloud = in_volume && !self.sky.spires.cloud_refused && self.spires_in_cloud_made();
        let floats = block(frame, spires, self.viewport.depth_range);
        let pending = &mut self.pass.sky.spires;
        let at = pending.len().div_ceil(256) * 256;
        pending.resize(at, 0);
        for f in &floats {
            pending.extend_from_slice(&f.to_le_bytes());
        }
        pending.resize(at + BLOCK_SLOT as usize, 0);
        self.pass
            .commands
            .push(super::super::Command::Sky(super::Recorded {
                block: at as u32,
                kind: if in_cloud {
                    super::Kind::SpiresInCloud
                } else {
                    super::Kind::Spires
                },
            }));
        true
    }

    /// **The spires' pipeline in the cloud**, made on the first ask where
    /// the volume is made with `MERCS_SKY_VOLUME_PEAKS=on`: whether it is
    /// there.
    fn spires_in_cloud_made(&mut self) -> bool {
        let Some(volume) = self.sky_volume_spires_layout() else {
            return false;
        };
        let Some(store) = self.sky.spires.store.as_ref() else {
            return false;
        };
        if store.in_cloud.is_some() {
            return true;
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let made = make_pipeline(
            device,
            &[&store.layout, volume],
            std::borrow::Cow::Owned(shader_in_cloud(Look::from_env())),
        );
        if let Some(error) = block_on(device.pop_error_scope()) {
            eprintln!("sky: the device will not draw the spires in the clouds' volume ({error})");
            self.sky.spires.cloud_refused = true;
            return false;
        }
        println!(
            "sky: the distant spires keep the clouds' volume in front of them \
             (MERCS_SKY_VOLUME_PEAKS=on, ADR 0263)"
        );
        if let Some(store) = self.sky.spires.store.as_mut() {
            store.in_cloud = Some(made);
        }
        true
    }

    /// Put the pass's spire blocks in their buffer.
    pub(super) fn upload_spires_pass(&mut self) {
        let Some(store) = &mut self.sky.spires.store else {
            return;
        };
        let pending = &self.pass.sky.spires;
        if pending.is_empty() {
            return;
        }
        let wanted = pending.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("spires blocks"),
                size: wanted.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            store.group = make_group(
                &self.gpu.device,
                &store.layout,
                &store.blocks,
                &store.strip,
                &store.around,
            );
        }
        self.gpu.queue.write_buffer(&store.blocks, 0, pending);
    }

    /// Replay one recorded spires draw in the world's render pass.
    pub(super) fn encode_spires(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky_spires encode_spires");
        let Some(store) = &self.sky.spires.store else {
            return;
        };
        let (Some(corners), Some(indices)) = (&store.corners, &store.indices) else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[block]);
        pass.set_pipeline(&store.pipeline);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..store.count, 0, 0..1);
    }

    /// Replay one recorded spires draw in the clouds' volume: the volume's
    /// newest image as the second group; before the first march has run,
    /// the spires as they draw without it.
    pub(super) fn encode_spires_in_cloud(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let (Some(store), Some(cloud)) = (&self.sky.spires.store, self.sky_volume_spires_group())
        else {
            return self.encode_spires(pass, block);
        };
        let (Some(corners), Some(indices), Some(pipeline)) =
            (&store.corners, &store.indices, &store.in_cloud)
        else {
            return self.encode_spires(pass, block);
        };
        let pass =
            &mut crate::hardware::pass_census::In::new(pass, "sky_spires encode_spires_in_cloud");
        pass.set_bind_group(0, &store.group, &[block]);
        pass.set_bind_group(1, cloud, &[]);
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..store.count, 0, 0..1);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// **The block is the shader's**: its size and the struct's fields in
    /// the order `sky_spires.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 256);
        let start = SHADER.find("struct Spires {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in [
            "view_projection:",
            "offset:",
            "light:",
            "light_colour:",
            "ambient:",
            "fog:",
            "terms:",
            "air:",
            "fog_layer:",
        ] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
    }

    /// **A corner is 36 bytes** in the attributes' order.
    pub(crate) fn a_corner_is_its_attributes() {
        let mesh = SpireMesh {
            vertices: vec![[1.0, 2.0, 3.0, 0.0, 1.0, 0.0]],
            texels: vec![[0.25, 0.5]],
            colours: vec![[10, 20, 30, 255]],
            indices: vec![0, 0, 0],
            ..SpireMesh::default()
        };
        let bytes = corner_bytes(&mesh);
        assert_eq!(bytes.len() as u64, CORNER_BYTES);
        assert_eq!(&bytes[32..36], &[10, 20, 30, 255]);
        assert_eq!(f32::from_le_bytes(bytes[24..28].try_into().unwrap()), 0.25);
    }

    /// **The clearing rides in the light's colour's `w`** (S9), clamped,
    /// whether or not there is a key light, as `sky_spires.wgsl` reads it.
    #[test]
    fn the_clearing_is_the_light_colours_w() {
        let assets = SkyAssets::default();
        let frame = SkyFrame {
            assets: &assets,
            view_projection: mercs_render::math::Mat4::IDENTITY,
            fill: [0.0; 3],
            zenith: 1.0,
            ring: None,
            clouds: None,
            panels: &[],
            sun: None,
            fog: None,
            stars: 0.0,
            modern: None,
            band: None,
            space: None,
            bodies: None,
        };
        let spires = SpireFrame {
            offset: [0.0; 3],
            light: Some((mercs_render::math::Vec3::new(0.0, 1.0, 0.0), [1.0; 3])),
            ambient: [0.2; 3],
            fog: None,
            curve: mercs_render::raster::FogCurve::Linear,
            layer: true,
            storm: 0.0,
            air: ([0.5; 3], 1.0),
            clearing: 0.4,
        };
        // The matrix (16), the offset (4), towards the light (4), its
        // colour's rgb (3).
        let at = 16 + 4 + 4 + 3;
        assert!(SHADER.contains("s.light_colour.w"));
        assert_eq!(block(&frame, &spires, (0.0, 1.0))[at], 0.4);
        let dark = SpireFrame {
            light: None,
            clearing: 7.0,
            ..spires
        };
        assert_eq!(block(&frame, &dark, (0.0, 1.0))[at], 1.0);
        let n17 = SpireFrame {
            clearing: 0.0,
            ..spires
        };
        assert_eq!(block(&frame, &n17, (0.0, 1.0))[at], 0.0);
    }

    /// **ADR 0270's look, by its lever** (detail the default since the
    /// owner's pick, 2026-12-10): unset, empty or any other word is
    /// `detail`; `n17` is the look flown before, its shader the same text to
    /// the byte and its air N17's length; `haze` and `detail` take the look's
    /// air (6 km, or the air lever's kilometres in `1..=100`), and their
    /// shaders put each of the look's lines in once and validate (naga, no
    /// device).
    #[test]
    fn the_spires_look_is_detail_unless_the_lever_names_another() {
        for word in [None, Some(""), Some("off"), Some("DETAIL"), Some("hazy")] {
            assert_eq!(Look::from_word(word), Look::Detail, "{word:?}");
        }
        let flown = Look::from_word(Some(" N17 "));
        assert_eq!(flown, Look::N17);
        assert!(matches!(shader_for(flown), std::borrow::Cow::Borrowed(t) if t == SHADER));
        assert_eq!(flown.air(3_500_000.0, Some("9"), true), 3_500_000.0);
        assert_eq!(flown.air(3_500_000.0, None, true), 3_500_000.0);
        assert_eq!(Look::default(), Look::Detail);
        assert_eq!(Look::from_word(Some(" Haze ")), Look::Haze);
        for look in [Look::Haze, Look::Detail] {
            for thin in [false, true] {
                assert_eq!(look.air(3_500_000.0, Some(" 9 "), thin), 900_000.0);
                assert_eq!(look.air(3_500_000.0, Some(" One "), thin), LOOK_AIR);
            }
            // A thin-aired world's own air (ADR 0270, 2026-12-12), the
            // others' as flown.
            assert_eq!(look.air(3_500_000.0, None, false), LOOK_AIR);
            assert_eq!(look.air(3_500_000.0, None, true), THIN_AIR);
            assert_eq!(look.air(3_500_000.0, Some("0.5"), false), LOOK_AIR);
            assert_eq!(look.air(3_500_000.0, Some("0.5"), true), THIN_AIR);
            assert_eq!(look.air(3_500_000.0, Some("thick"), false), LOOK_AIR);
            let text = shader_for(look);
            assert_eq!(text.matches(HAZE_AIR).count(), 1);
            assert!(!text.contains(N17_AIR), "{look:?}");
            assert_eq!(text.matches("fn low_air(").count(), 1);
            let detail = look == Look::Detail;
            assert_eq!(text.contains("look_normal(in.world"), detail, "{look:?}");
            assert_eq!(!text.contains(N17_NORMAL), detail, "{look:?}");
            let module = wgpu::naga::front::wgsl::parse_str(&text)
                .unwrap_or_else(|e| panic!("{look:?} parses: {}", e.emit_to_string(&text)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{look:?} validates: {e:?}"));
        }
        // In the clouds' volume (`MERCS_SKY_VOLUME_PEAKS=on`), every look:
        // the look's text with the in-cloud part and its one call before
        // the world's fog, and it validates.
        for look in [Look::N17, Look::Haze, Look::Detail] {
            let text = shader_in_cloud(look);
            assert_eq!(text.matches("colour = in_cloud(in.clip.xy").count(), 1);
            let call = text.find("colour = in_cloud(").unwrap();
            assert!(call < text.find(FOG_LINE).unwrap(), "{look:?}");
            assert_eq!(
                text.replacen(IN_CLOUD_FNS, "", 1).replacen(
                    "    colour = in_cloud(in.clip.xy, in.about_eye, colour);\n",
                    "",
                    1
                ),
                shader_for(look)
            );
            let module = wgpu::naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| {
                panic!("{look:?} in cloud parses: {}", e.emit_to_string(&text))
            });
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{look:?} in cloud validates: {e:?}"));
        }
    }

    /// A GPU test that outlives two minutes ends the process, releasing the
    /// GPU for every other process on the machine (as `sky.rs`'s tests).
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

    /// A ring of mountains half the painted ring's height, 1,024 columns
    /// round, built as the client builds it.
    fn mesh() -> SpireMesh {
        let shape = mercs_texgen::spires::Shape {
            ring_radius: 184_518.0,
            ring_top: 93_993.0,
            crest: 760_000.0,
            width: 120_000.0,
            least_width: 20_000.0,
            columns: 1_024,
            seed: 3,
        };
        let shares: Vec<f32> = (0..1_024)
            .map(|j| 0.3 + 0.25 * (((j * 7) % 64) as f32 / 64.0))
            .collect();
        let built = mercs_texgen::spires::build(&shares, &vec![[110, 90, 70]; 1_024], &shape);
        SpireMesh {
            vertices: built
                .positions
                .iter()
                .zip(&built.normals)
                .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]])
                .collect(),
            texels: built.texels,
            colours: built.colours,
            indices: built.indices,
            inner: built.inner,
            outer: built.outer,
            top: built.top,
        }
    }

    /// **The spires stand where the skyline does, behind the world**: drawn
    /// from the ring's centre after a clear sky, the range covers the
    /// horizon up to its crest's elevation (so its fronts face the eye under
    /// the cull) and no higher; a near wall in front keeps every one of its
    /// pixels; and the nearest fetch (Classic's) draws none of it.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_spires_stand_on_the_skyline_behind_the_world() {
        use super::super::super::TextureFilter;
        use mercs_render::device::{CloudLayer, CloudTechnique, Device, ModernSky, Viewport};
        use mercs_render::math::{Mat4, Vec3};
        use mercs_render::raster::FogCurve;
        let _watchdog = watchdog("the_spires_stand_on_the_skyline_behind_the_world");
        let (w, h) = (256u32, 192u32);
        let fov = 1.0f32;
        let lens = Mat4::perspective(fov, w as f32 / h as f32, 100.0, 125_000.0);
        let view = lens.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let assets = SkyAssets {
            revision: 31,
            spires: Some(mesh()),
            ..SkyAssets::default()
        };
        let spires = SpireFrame {
            offset: [0.0, -2_000.0, 0.0],
            light: Some((Vec3::new(0.3, 0.6, -0.7), [1.0, 0.95, 0.8])),
            ambient: [0.2, 0.2, 0.25],
            fog: Some(([0.6, 0.55, 0.5], 125_000.0, 0.5 * 3f32.to_radians().sin())),
            curve: FogCurve::Smooth,
            layer: true,
            storm: 0.0,
            air: ([0.6, 0.55, 0.5], 2_500_000.0),
            clearing: 0.0,
        };
        let sky = |spires: Option<SpireFrame>| ModernSky {
            zenith: [0.05, 0.1, 0.5],
            horizon: [0.6, 0.55, 0.5],
            horizon_sine: 0.15,
            sun: None,
            moon: false,
            ambient: [0.2, 0.2, 0.25],
            fog: None,
            fog_curve: FogCurve::Linear,
            fog_layer: None,
            layers: [CloudLayer::default(); 3],
            technique: CloudTechnique::Layers,
            stars: 0.0,
            storm: 0.0,
            flash: 0.0,
            distant: None,
            seconds: 0.0,
            debug: 0,
            haze: 0.0,
            fall: (0, 0.0),
            spires,
            twilight: None,
        };
        let frame = |modern: ModernSky| SkyFrame {
            assets: &assets,
            view_projection: view,
            fill: [0.0; 3],
            zenith: 1.0,
            ring: None,
            clouds: None,
            panels: &[],
            sun: None,
            fog: None,
            stars: 0.0,
            modern: Some(modern),
            band: None,
            space: None,
            bodies: None,
        };
        let draw = |filter: TextureFilter, spires: Option<SpireFrame>, near_wall: bool| {
            let mut device = Hardware::headless_filtered(w, h, filter).expect("an adapter");
            assert_eq!(device.begin_frame([255, 0, 255, 255]), Ok(true));
            device.begin_viewport(Viewport::frame(w, h));
            if near_wall {
                let mut wall = mercs_render::raster::Face::triangle(
                    [
                        Vec3::new(-1_000.0, -2_000.0, -20_000.0),
                        Vec3::new(1_000.0, -2_000.0, -20_000.0),
                        Vec3::new(1_000.0, 10_000.0, -20_000.0),
                    ],
                    [128, 128, 128],
                );
                wall.positions[3] = Vec3::new(-1_000.0, 10_000.0, -20_000.0);
                wall.corners = 4;
                if wall
                    .normal()
                    .expect("a face")
                    .dot(wall.positions[0])
                    .is_sign_positive()
                {
                    wall.positions[..4].reverse();
                }
                mercs_render::submit::Stage::new(&mut device, (w, h)).faces(
                    &mut mercs_render::raster::DrawStats::default(),
                    view,
                    &[wall],
                    mercs_render::raster::Lighting {
                        ambient: 1.0,
                        ..mercs_render::raster::Lighting::default()
                    },
                    &[],
                    mercs_render::texture::SkyAnimation::STILL,
                    mercs_render::raster::Reach::UNBOUNDED,
                );
            }
            let drawn = device.draw_sky(&frame(sky(spires)));
            device.frame_boundary();
            (drawn, device.read_back().expect("a read-back").colour)
        };
        let (_, bare) = draw(TextureFilter::Linear, None, false);
        let (drawn, with) = draw(TextureFilter::Linear, Some(spires), false);
        assert!(drawn);
        if let Ok(path) = std::env::var("MERCS_SPIRES_TEST_PNG") {
            let png = mercs_render::png::encode_rgba(w, h, &with);
            std::fs::write(path, png).expect("the test's frame");
        }
        let changed: Vec<(u32, u32)> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| bare[(y * w + x) as usize] != with[(y * w + x) as usize])
            .collect();
        // The middle columns only: off the axis a point's image height is
        // its height over its depth along the view, not over its distance.
        let rows: std::collections::BTreeSet<u32> = changed
            .iter()
            .filter(|&&(x, _)| x.abs_diff(w / 2) <= 8)
            .map(|&(_, y)| y)
            .collect();
        let highest = rows.iter().next().copied().unwrap_or(h);
        // The tallest crest, seen from the centre 2,000 units up: about
        // 0.55 of the painted ring's elevation.
        let top = (0.55f32 * 93_993.0 / 184_518.0).atan();
        let top_row = h as f32 / 2.0 - top.tan() / (fov / 2.0).tan() * h as f32 / 2.0;
        println!(
            "spires: {} pixels changed, from row {highest} (the crest's {top_row:.1})",
            changed.len()
        );
        assert!(changed.len() > (w * h / 20) as usize, "the range is drawn");
        assert!(
            highest as f32 >= top_row - 2.0,
            "nothing above the painted line"
        );
        // A near wall keeps every pixel it had.
        let (_, walled_bare) = draw(TextureFilter::Linear, None, true);
        let (_, walled) = draw(TextureFilter::Linear, Some(spires), true);
        let wall_pixels = walled_bare
            .iter()
            .zip(&walled)
            .filter(|(b, _)| **b == [128, 128, 128, 255])
            .collect::<Vec<_>>();
        assert!(wall_pixels.len() > 100);
        assert!(
            wall_pixels.iter().all(|(b, a)| b == a),
            "the wall stands in front"
        );
        // The map's clearing (S9) spares the range the paling toward the
        // light horizon and fog: the same pixels, darker on the whole.
        let (_, cleared) = draw(
            TextureFilter::Linear,
            Some(SpireFrame {
                clearing: 1.0,
                ..spires
            }),
            false,
        );
        let lightness = |frame: &[[u8; 4]]| {
            changed
                .iter()
                .map(|&(x, y)| {
                    let p = frame[(y * w + x) as usize];
                    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
                })
                .sum::<u32>() as f64
                / changed.len() as f64
        };
        println!(
            "spires: mean of the range's pixels {:.1} as N17 drew it, {:.1} cleared",
            lightness(&with),
            lightness(&cleared)
        );
        assert!(
            lightness(&cleared) + 6.0 < lightness(&with),
            "the haze is lighter"
        );
        // Classic's fetch draws neither the modern sky nor its spires.
        let (declined, _) = draw(TextureFilter::Nearest, Some(spires), false);
        assert!(!declined);
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "needs a GPU and default graphics settings"]
fn join_prepares_sky_before_the_first_draw() {
    let mut device = Hardware::headless(128, 72).expect("an adapter");
    device.warm_join(false, true, false);
    assert!(device.sky.modern.store.is_some(), "modern sky at load");
    assert!(device.sky.spires.store.is_none());
    device.warm_join(false, true, true);
    assert!(device.sky.spires.store.is_some(), "spires at load");
    assert!(device.pass.commands.is_empty());
}
