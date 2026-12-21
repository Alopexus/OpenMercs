//! **The modern sky on the device** (N13, `MERCS_SKY=modern`, an Enhanced
//! prototype; `sky_modern.wgsl`): one triangle over the viewport at its far
//! depth, where the world left the depth clear, writing none, as the remade
//! sky's main pass; nothing of the dome is drawn with it, so it is one draw
//! a view where the remade sky is two.
//!
//! **What it holds**: two images of noise made here, once a device, by
//! integer hashes and the four arithmetic operations (the same bytes on
//! every machine): a 256-square image of four octaves of periodic gradient
//! noise, one octave a channel, with its levels, for the cloud sheets and
//! the march's cover; and a 64-cube volume, periodic, of gradient noise and
//! three octaves of inverted cell noise, for the march. And the mission's
//! skyline ([`SkyAssets::distant`]) and the ring's original strip
//! ([`SkyAssets::ring`]), taken up when the sky's revision is new.
//! [`MEMORY`] counts their bytes.
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{CloudTechnique, ModernSky, SkyAssets, SkyFrame, SkyImage};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = concat!(
    include_str!("sky_modern.wgsl"),
    include_str!("fog_layer.wgsl")
);
/// **The twilight state's own lines** (ADR 0307): appended to [`SHADER`]
/// only in [`twilight_shader`].
pub const TWILIGHT: &str = include_str!("sky_twilight.wgsl");
/// **Where the twilight's shader differs from [`SHADER`]**: each line of it
/// (found exactly once) and what [`twilight_shader`] puts in its place. The
/// horizon's glow joins the sky under the clouds, the stars are the
/// twilight's, and the glow is carried through the haze and the fog the
/// horizon is drawn through.
pub const TWILIGHT_SPLICES: [(&str, &str); 4] = [
    (
        "if m.zenith.w > 0.0 {",
        "c += twilight_glow(d);\n    if m.zenith.w > 0.0 {",
    ),
    (
        "c += vec3<f32>(star_field(d, m.zenith.w) * dark);",
        "c += twilight_stars(d, c);",
    ),
    (
        "return mix(under, m.horizon.rgb, share);",
        "return mix(under, m.horizon.rgb + twilight_glow(d), share);",
    ),
    (
        "colour = mix(colour, m.fog.rgb, fogged(d));",
        "colour = mix(colour, m.fog.rgb + twilight_glow(d), fogged(d));",
    ),
];

/// **The twilight state's shader** (ADR 0307): [`SHADER`] with
/// [`TWILIGHT_SPLICES`] made and [`TWILIGHT`] appended. Compiled only where
/// a frame asks for the state, into a pipeline of its own; [`SHADER`] is
/// untouched, so the day's and the night's skies compile what they always
/// did and pay nothing for it.
#[must_use]
pub fn twilight_shader() -> String {
    let mut source = SHADER.to_owned();
    for (line, spliced) in TWILIGHT_SPLICES {
        source = source.replacen(line, spliced, 1);
    }
    source.push_str(TWILIGHT);
    source
}

/// The noise image's side, and the volume's.
pub const NOISE_2D: u32 = 256;
pub const NOISE_3D: u32 = 64;
/// The shader's `Modern`: one matrix, ten vec4s and the three layers' two.
const BLOCK_SIZE: u64 = 64 + 10 * 16 + mercs_render::fog_layer::TERMS_BYTES + 3 * 2 * 16;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;

/// The bytes the modern sky holds on the device besides its blocks: the
/// noise image with its levels, the volume, a skyline of 1,024 texels and
/// the ring's strip (1,024 by 128). The march alone reads the volume.
pub const MEMORY: [(&str, u64); 4] = [
    (
        "noise image, 256 square, RGBA8, with levels",
        noise_2d_bytes(),
    ),
    (
        "noise volume, 64 cube, RGBA8",
        (NOISE_3D * NOISE_3D * NOISE_3D * 4) as u64,
    ),
    ("skyline, 1,024 x 1, RGBA8", 1_024 * 4),
    ("ring strip, 1,024 x 128, RGBA8", 1_024 * 128 * 4),
];

const fn noise_2d_bytes() -> u64 {
    let mut total = 0u64;
    let mut side = NOISE_2D as u64;
    while side >= 1 {
        total += side * side * 4;
        if side == 1 {
            break;
        }
        side /= 2;
    }
    total
}

/// What the device holds for the modern sky.
pub(in crate::hardware) struct Modern {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    tiled: wgpu::Sampler,
    around: wgpu::Sampler,
    noise_2d: wgpu::TextureView,
    noise_3d: wgpu::TextureView,
    /// The skyline and the ring's rock ([`mission_views`]).
    images: [wgpu::TextureView; 2],
    held: Option<u64>,
    /// **The twilight state's pipeline** (ADR 0307, [`twilight_shader`]):
    /// made the first time a frame asks for the state, `None` until then.
    twilight: Option<wgpu::RenderPipeline>,
    /// Whether the device refused it: the state is then drawn as the day's.
    twilight_refused: bool,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    pub(in crate::hardware) store: Option<Modern>,
    refused: bool,
}

/// The lowbias32 hash, as the shaders' `mix32`.
fn mix32(v: u32) -> u32 {
    let mut x = v;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// A unit gradient at a lattice point of a periodic grid, from its hash:
/// one of sixteen directions round (two dimensions) or of twelve edges of a
/// cube (three), as gradient noise takes them.
fn gradient_2d(x: i64, y: i64, period: i64, seed: u32) -> [f32; 2] {
    let (x, y) = (x.rem_euclid(period) as u32, y.rem_euclid(period) as u32);
    let h = mix32(x ^ mix32(y ^ mix32(seed)));
    const R: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const DIRECTIONS: [[f32; 2]; 8] = [
        [1.0, 0.0],
        [R, R],
        [0.0, 1.0],
        [-R, R],
        [-1.0, 0.0],
        [-R, -R],
        [0.0, -1.0],
        [R, -R],
    ];
    DIRECTIONS[(h & 7) as usize]
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Periodic gradient noise at `(x, y)` in cells, `period` cells round,
/// `0..1`.
fn gradient_noise_2d(x: f32, y: f32, period: i64, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let dot = |cx: i64, cy: i64, dx: f32, dy: f32| {
        let g = gradient_2d(ix + cx, iy + cy, period, seed);
        g[0] * dx + g[1] * dy
    };
    let (u, v) = (fade(fx), fade(fy));
    let a = dot(0, 0, fx, fy) + (dot(1, 0, fx - 1.0, fy) - dot(0, 0, fx, fy)) * u;
    let b = dot(0, 1, fx, fy - 1.0) + (dot(1, 1, fx - 1.0, fy - 1.0) - dot(0, 1, fx, fy - 1.0)) * u;
    ((a + (b - a) * v) * 0.7 + 0.5).clamp(0.0, 1.0)
}

/// **The noise image**: four octaves, one a channel, 4, 8, 16 and 32 cells
/// across, each periodic over the image; its levels after, each the mean of
/// the four texels above it.
#[must_use]
pub fn noise_2d() -> (u32, Vec<u8>) {
    let n = NOISE_2D as usize;
    let mut top = vec![0u8; n * n * 4];
    for channel in 0..4usize {
        let cells = 4i64 << channel;
        for y in 0..n {
            for x in 0..n {
                let fx = (x as f32 + 0.5) / n as f32 * cells as f32;
                let fy = (y as f32 + 0.5) / n as f32 * cells as f32;
                let value = gradient_noise_2d(fx, fy, cells, 0x51ab_0000 + channel as u32);
                top[(y * n + x) * 4 + channel] = (value * 255.0 + 0.5) as u8;
            }
        }
    }
    let mut bytes = top.clone();
    let mut previous = top;
    let mut side = n;
    let mut levels = 1;
    while side > 1 {
        let half = side / 2;
        let mut next = vec![0u8; half * half * 4];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| u32::from(previous[(yy * side + xx) * 4 + c]);
                    let sum = at(2 * x, 2 * y)
                        + at(2 * x + 1, 2 * y)
                        + at(2 * x, 2 * y + 1)
                        + at(2 * x + 1, 2 * y + 1);
                    next[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        bytes.extend_from_slice(&next);
        previous = next;
        side = half;
        levels += 1;
    }
    (levels, bytes)
}

/// The point a periodic cell holds, `0..1` within it.
fn cell_point(x: i64, y: i64, z: i64, period: i64, seed: u32) -> [f32; 3] {
    let (x, y, z) = (
        x.rem_euclid(period) as u32,
        y.rem_euclid(period) as u32,
        z.rem_euclid(period) as u32,
    );
    let h = mix32(x ^ mix32(y ^ mix32(z ^ mix32(seed))));
    let h2 = mix32(h ^ 0x9e37_79b9);
    [
        (h & 0xFFFF) as f32 / 65_536.0,
        (h >> 16) as f32 / 65_536.0,
        (h2 & 0xFFFF) as f32 / 65_536.0,
    ]
}

/// Periodic cell noise at `p` in cells: one less the distance to the
/// nearest cell's point, `0..1`.
fn cell_noise(p: [f32; 3], period: i64, seed: u32) -> f32 {
    let base = p.map(|v| v.floor());
    let mut nearest = f32::MAX;
    for dz in -1..=1i64 {
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let c = [
                    base[0] as i64 + dx,
                    base[1] as i64 + dy,
                    base[2] as i64 + dz,
                ];
                let q = cell_point(c[0], c[1], c[2], period, seed);
                let d = [
                    c[0] as f32 + q[0] - p[0],
                    c[1] as f32 + q[1] - p[1],
                    c[2] as f32 + q[2] - p[2],
                ];
                nearest = nearest.min(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
        }
    }
    (1.0 - nearest.sqrt()).clamp(0.0, 1.0)
}

/// Periodic value noise in three dimensions at `p` in cells, `0..1`.
fn value_noise_3d(p: [f32; 3], period: i64, seed: u32) -> f32 {
    let base = p.map(|v| v.floor());
    let f = [p[0] - base[0], p[1] - base[1], p[2] - base[2]].map(fade);
    let value = |dx: i64, dy: i64, dz: i64| {
        let c = [
            base[0] as i64 + dx,
            base[1] as i64 + dy,
            base[2] as i64 + dz,
        ];
        cell_point(c[0], c[1], c[2], period, seed)[0]
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(value(0, 0, 0), value(1, 0, 0), f[0]);
    let x10 = lerp(value(0, 1, 0), value(1, 1, 0), f[0]);
    let x01 = lerp(value(0, 0, 1), value(1, 0, 1), f[0]);
    let x11 = lerp(value(0, 1, 1), value(1, 1, 1), f[0]);
    lerp(lerp(x00, x10, f[1]), lerp(x01, x11, f[1]), f[2])
}

/// **The noise volume**: red value noise 4 cells round, green, blue and
/// alpha cell noise 4, 8 and 16 cells round, all periodic over the volume.
#[must_use]
pub fn noise_3d() -> Vec<u8> {
    let n = NOISE_3D as usize;
    let mut bytes = vec![0u8; n * n * n * 4];
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let at = |cells: i64| {
                    let s = cells as f32 / n as f32;
                    [
                        (x as f32 + 0.5) * s,
                        (y as f32 + 0.5) * s,
                        (z as f32 + 0.5) * s,
                    ]
                };
                let i = ((z * n + y) * n + x) * 4;
                bytes[i] = (value_noise_3d(at(4), 4, 0x3d00_0001) * 255.0 + 0.5) as u8;
                bytes[i + 1] = (cell_noise(at(4), 4, 0x3d00_0002) * 255.0 + 0.5) as u8;
                bytes[i + 2] = (cell_noise(at(8), 8, 0x3d00_0003) * 255.0 + 0.5) as u8;
                bytes[i + 3] = (cell_noise(at(16), 16, 0x3d00_0004) * 255.0 + 0.5) as u8;
            }
        }
    }
    bytes
}

/// **One draw's block**, as the shader's `Modern` reads it.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, sky: &ModernSky, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    let inverse = super::inverse(frame.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    for column in 0..4 {
        for row in 0..4 {
            floats.push(inverse[row * 4 + column] as f32);
        }
    }
    floats.extend(sky.zenith);
    floats.push(sky.stars);
    floats.extend(sky.horizon);
    floats.push(sky.horizon_sine);
    match sky.sun {
        Some((direction, colour, degrees)) => {
            let d = direction.normalised();
            floats.extend([d.x, d.y, d.z, if sky.moon { 2.0 } else { 1.0 }]);
            floats.extend(colour);
            floats.push(degrees.to_radians());
        }
        None => floats.extend([0.0; 8]),
    }
    floats.extend(sky.ambient);
    floats.push(sky.seconds);
    match sky.fog {
        Some((colour, share)) => {
            floats.extend(colour);
            floats.push(share.max(0.0));
        }
        None => floats.extend([0.0; 4]),
    }
    floats.extend([
        match sky.technique {
            CloudTechnique::Layers => 0.0,
            // The volume's pipeline replaces the march's call with its own
            // (`sky_volume`), and a view it does not take draws the march.
            CloudTechnique::March | CloudTechnique::Volume => 1.0,
        },
        sky.storm,
        sky.flash,
        sky.debug as f32,
    ]);
    let distant = sky.distant.filter(|_| frame.assets.distant.is_some());
    match distant {
        Some([radius, top, eye]) => floats.extend([radius, top, eye, 1.0]),
        None => floats.extend([1.0, 1.0, 0.0, 0.0]),
    }
    // z: the world's fog ramp (N11), which `fogged()` takes through the layer;
    // w: the twilight's glow's reach (ADR 0307), 0 for any other sky.
    floats.extend([
        depth_range.1,
        depth_range.0,
        sky.fog_curve.index(),
        sky.twilight.map_or(0.0, |t| t.reach),
    ]);
    // The weather's air and what falls (N17); w: the twilight's glow.
    floats.extend([
        sky.haze.clamp(0.0, 1.0),
        sky.fall.0 as f32,
        sky.fall.1.clamp(0.0, 1.0),
        sky.twilight.map_or(0.0, |t| t.glow),
    ]);
    // The mist's layer of fog (ADR 0207).
    floats.extend(mercs_render::raster::FogLayer::terms(sky.fog_layer));
    for layer in &sky.layers {
        floats.extend([layer.height, layer.thickness, layer.cover, layer.opacity]);
        floats.extend([
            layer.span.max(1.0),
            layer.offset[0],
            layer.offset[1],
            layer.kind as f32,
        ]);
    }
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

/// Whether `MERCS_SKY_TRACE=<a>-<b>` (`sky_modern::TRACE_LEVER`'s window)
/// holds `seconds`: each modern sky the device records is then said, its
/// block's first floats and its layers, and the images it holds.
fn traced_at(seconds: f32) -> bool {
    static WINDOW: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
    WINDOW
        .get_or_init(|| {
            let value = std::env::var("MERCS_SKY_TRACE").ok()?;
            let (a, b) = value.trim().split_once('-')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .is_some_and(|(a, b)| (a..b).contains(&seconds))
}

fn texture_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    size: [u32; 3],
    dimension: wgpu::TextureDimension,
    levels: u32,
    bytes: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (mut w, mut h) = (size[0], size[1]);
    let mut at = 0usize;
    for level in 0..levels {
        let n = (w * h * size[2] * 4) as usize;
        if at + n > bytes.len() {
            break;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bytes[at..at + n],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: size[2],
            },
        );
        at += n;
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The mission's two images: the skyline ([`SkyAssets::distant`]) and the
/// ring's original strip ([`SkyAssets::ring`]), whose painted rock the
/// distant range takes its colour from; a clear texel for either missing.
fn mission_views(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: &SkyAssets,
) -> [wgpu::TextureView; 2] {
    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    let valid = |i: &&SkyImage| {
        i.width > 0 && i.height > 0 && i.rgba.len() == (i.width * i.height * 4) as usize
    };
    let view = |image: Option<&SkyImage>, label: &str| {
        let (w, h, bytes) = match image.filter(valid) {
            Some(image) => (image.width, image.height, image.rgba.as_slice()),
            None => (1, 1, &CLEAR[..]),
        };
        texture_view(
            device,
            queue,
            label,
            [w, h, 1],
            wgpu::TextureDimension::D2,
            1,
            bytes,
        )
    };
    [
        view(
            assets.distant.as_ref().filter(|i| i.height == 1),
            "modern sky skyline",
        ),
        view(assets.ring.as_ref(), "modern sky rock"),
    ]
}

/// The bind group over the block buffer, the noise, the mission's images
/// and the samplers.
#[allow(clippy::too_many_arguments)]
fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
    noise: [&wgpu::TextureView; 2],
    images: &[wgpu::TextureView; 2],
    tiled: &wgpu::Sampler,
    around: &wgpu::Sampler,
) -> wgpu::BindGroup {
    fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        }
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("modern sky"),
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
            view(1, noise[0]),
            view(2, noise[1]),
            view(3, &images[0]),
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(tiled),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(around),
            },
            view(6, &images[1]),
        ],
    })
}

impl Modern {
    /// The group's layout, which the volume's composite (ADR 0263) shares.
    pub(in crate::hardware) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// The group over the blocks, the noise and the mission's images.
    pub(in crate::hardware) fn bind_group(&self) -> &wgpu::BindGroup {
        &self.group
    }

    fn group(&self, device: &wgpu::Device) -> wgpu::BindGroup {
        make_group(
            device,
            &self.layout,
            &self.blocks,
            [&self.noise_2d, &self.noise_3d],
            &self.images,
            &self.tiled,
            &self.around,
        )
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let image = |binding: u32, dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("modern sky"),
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
                image(1, wgpu::TextureViewDimension::D2),
                image(2, wgpu::TextureViewDimension::D3),
                image(3, wgpu::TextureViewDimension::D2),
                sampler(4),
                sampler(5),
                image(6, wgpu::TextureViewDimension::D2),
            ],
        });
        let pipeline = make_pipeline(device, &layout, SHADER, "sky_modern.wgsl", "modern sky");
        let tiled = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("modern sky tiled"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let around = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("modern sky skyline"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let (levels, bytes) = noise_2d();
        let noise_2d = texture_view(
            device,
            queue,
            "modern sky noise",
            [NOISE_2D, NOISE_2D, 1],
            wgpu::TextureDimension::D2,
            levels,
            &bytes,
        );
        let noise_3d = texture_view(
            device,
            queue,
            "modern sky volume",
            [NOISE_3D, NOISE_3D, NOISE_3D],
            wgpu::TextureDimension::D3,
            1,
            &noise_3d(),
        );
        let images = mission_views(device, queue, &SkyAssets::default());
        let blocks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("modern sky blocks"),
            size: 4 * BLOCK_SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = make_group(
            device,
            &layout,
            &blocks,
            [&noise_2d, &noise_3d],
            &images,
            &tiled,
            &around,
        );
        Self {
            pipeline,
            layout,
            group,
            blocks,
            tiled,
            around,
            noise_2d,
            noise_3d,
            images,
            held: None,
            twilight: None,
            twilight_refused: false,
        }
    }
}

/// The modern sky's pipeline over `layout` from `source`: the day's and the
/// night's from [`SHADER`], the twilight's from [`twilight_shader`].
fn make_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    source: &str,
    module_label: &str,
    label: &str,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(module_label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[layout],
        push_constant_ranges: &[],
    });
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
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

impl Hardware {
    pub(in crate::hardware) fn prepare_modern_sky(&mut self) -> bool {
        if self.sky.modern.refused {
            return false;
        }
        if self.sky.modern.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Modern::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the modern sky ({error})");
                self.sky.modern.refused = true;
                return false;
            }
            self.sky.modern.store = Some(made);
        }
        true
    }

    /// **Record one view's modern sky**: the skyline taken up when the
    /// sky's revision is new, the view's block, one command. `false` when
    /// the device could not make the pipeline, which it then does not try
    /// again.
    pub(super) fn record_modern_sky(&mut self, frame: &SkyFrame<'_>, sky: &ModernSky) -> bool {
        if !self.prepare_modern_sky() {
            return false;
        }
        let Some(store) = self.sky.modern.store.as_mut() else {
            return false;
        };
        if store.held != Some(frame.assets.revision) {
            store.images = mission_views(&self.gpu.device, &self.gpu.queue, frame.assets);
            store.group = store.group(&self.gpu.device);
            store.held = Some(frame.assets.revision);
        }
        let floats = block(frame, sky, self.viewport.depth_range);
        let pending = &mut self.pass.sky.modern;
        let at = pending.len().div_ceil(256) * 256;
        if traced_at(sky.seconds) {
            println!(
                "sky trace: device block at {at} ({} s), images {:?} held {:?}, inverse {:?}, layers {:?}",
                sky.seconds,
                frame.assets.revision,
                store.held,
                &floats[..4],
                &floats[floats.len() - 24..]
            );
        }
        pending.resize(at, 0);
        for f in &floats {
            pending.extend_from_slice(&f.to_le_bytes());
        }
        pending.resize(at + BLOCK_SLOT as usize, 0);
        // **The clouds' volume** (ADR 0263), only where the lever asks: the
        // pass's first view takes it; another, or a device that refused
        // it, draws the march.
        let kind = if sky.technique == CloudTechnique::Volume && self.record_sky_volume(frame, sky)
        {
            super::Kind::ModernVolume
        } else if sky.twilight.is_some() && self.twilight_pipeline() {
            // **The twilight state** (ADR 0307), in its own pipeline.
            super::Kind::ModernTwilight
        } else {
            super::Kind::Modern
        };
        self.pass
            .commands
            .push(super::super::Command::Sky(super::Recorded {
                block: at as u32,
                kind,
            }));
        // **The distant spires** (N17) after the sky, where the frame is
        // still clear.
        if let Some(spires) = sky.spires {
            self.record_spires(frame, &spires, kind == super::Kind::ModernVolume);
        }
        true
    }

    /// Put the pass's modern blocks in their buffer, growing it when the
    /// pass outgrew it.
    pub(super) fn upload_modern_sky_pass(&mut self) {
        let Some(store) = &mut self.sky.modern.store else {
            return;
        };
        let pending = &self.pass.sky.modern;
        if pending.is_empty() {
            return;
        }
        let wanted = pending.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("modern sky blocks"),
                size: wanted.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            store.group = store.group(&self.gpu.device);
        }
        self.gpu.queue.write_buffer(&store.blocks, 0, pending);
    }

    /// **The twilight state's pipeline** (ADR 0307), made the first time a
    /// frame asks for it; `false` where the device refused it, said once,
    /// and the state is then drawn as the day's.
    fn twilight_pipeline(&mut self) -> bool {
        let Some(store) = self.sky.modern.store.as_mut() else {
            return false;
        };
        if store.twilight.is_none() && !store.twilight_refused {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = make_pipeline(
                device,
                &store.layout,
                &twilight_shader(),
                "sky_modern.wgsl + sky_twilight.wgsl",
                "modern sky twilight",
            );
            match block_on(device.pop_error_scope()) {
                Some(error) => {
                    eprintln!(
                        "sky: the device will not draw the twilight state ({error}); the day's sky is drawn"
                    );
                    store.twilight_refused = true;
                }
                None => store.twilight = Some(made),
            }
        }
        store.twilight.is_some()
    }

    /// Replay one recorded modern sky in the world's render pass.
    pub(super) fn encode_modern_sky(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky_modern encode_modern_sky");
        let Some(store) = &self.sky.modern.store else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[block]);
        pass.set_pipeline(&store.pipeline);
        pass.draw(0..3, 0..1);
    }

    /// Replay one recorded twilight sky (ADR 0307): the modern sky's draw
    /// with the twilight's pipeline.
    pub(super) fn encode_modern_twilight(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass =
            &mut crate::hardware::pass_census::In::new(pass, "sky_modern encode_modern_twilight");
        let Some((store, pipeline)) = self
            .sky
            .modern
            .store
            .as_ref()
            .and_then(|s| s.twilight.as_ref().map(|p| (s, p)))
        else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[block]);
        pass.set_pipeline(pipeline);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `sky_modern.wgsl` declares them.
    #[test]
    fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 400);
        const { assert!(BLOCK_SLOT >= BLOCK_SIZE && BLOCK_SLOT % 256 == 0) };
        let fields = [
            "inverse:",
            "zenith:",
            "horizon:",
            "sun:",
            "sun_colour:",
            "ambient:",
            "fog:",
            "weather:",
            "distant:",
            "depth:",
            "air:",
            "fog_layer:",
            "layers:",
        ];
        let start = SHADER.find("struct Modern {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in fields {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
    }

    /// **The twilight's shader is the modern sky's, spliced** (ADR 0307):
    /// each line it replaces stands once in [`SHADER`], the result parses
    /// and validates, and [`SHADER`] itself, which the day's and the night's
    /// skies compile, never names the twilight.
    #[test]
    fn the_twilight_shader_is_the_modern_one_spliced() {
        assert!(!SHADER.contains("twilight"));
        let source = twilight_shader();
        for (line, spliced) in TWILIGHT_SPLICES {
            assert_eq!(SHADER.matches(line).count(), 1, "{line}");
            assert!(source.contains(spliced), "{spliced}");
        }
        assert!(source.ends_with(TWILIGHT));
        for shader in [SHADER, source.as_str()] {
            let module = wgpu::naga::front::wgsl::parse_str(shader).expect("parses");
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .expect("validates");
        }
    }

    /// **The block of a sky without the state is the block before it**:
    /// the twilight's two floats are the two that were always 0.
    #[test]
    fn the_twilight_takes_only_the_blocks_spare_floats() {
        let assets = assets();
        let view = Mat4::perspective(1.2, 1.5, 100.0, 4_000_000.0);
        let day = block(
            &frame(&assets, view, sky(CloudTechnique::Layers, 0)),
            &sky(CloudTechnique::Layers, 0),
            (0.0, 1.0),
        );
        let twilight = ModernSky {
            twilight: Some(mercs_render::device::TwilightTerms {
                glow: 0.6,
                reach: 0.1,
            }),
            ..sky(CloudTechnique::Layers, 0)
        };
        let lit = block(&frame(&assets, view, twilight), &twilight, (0.0, 1.0));
        // The matrix is 16 floats, then ten vec4s: `depth` is the ninth
        // (its w at 16 + 8 * 4 + 3), `air` the tenth.
        let (reach, glow) = (16 + 8 * 4 + 3, 16 + 9 * 4 + 3);
        assert_eq!((day[reach], day[glow]), (0.0, 0.0));
        assert_eq!((lit[reach], lit[glow]), (0.1, 0.6));
        for (i, (a, b)) in day.iter().zip(&lit).enumerate() {
            if i != reach && i != glow {
                assert_eq!(a.to_bits(), b.to_bits(), "float {i}");
            }
        }
    }

    /// **The noise is the same bytes every time**, periodic at its edges,
    /// and spread over its range.
    #[test]
    fn the_noise_is_fixed_periodic_and_spread() {
        let (levels, a) = noise_2d();
        let (_, b) = noise_2d();
        assert_eq!(levels, 9);
        assert_eq!(a, b);
        assert_eq!(a.len() as u64, MEMORY[0].1);
        let n = NOISE_2D as usize;
        // The left and right columns, and the top and bottom rows, meet
        // as neighbours do: no seam where the image repeats.
        for channel in 0..4 {
            let mut seam = 0i32;
            let mut inside = 0i32;
            for y in 0..n {
                let at = |x: usize| i32::from(a[(y * n + x) * 4 + channel]);
                seam = seam.max((at(0) - at(n - 1)).abs());
                inside = inside.max((at(1) - at(0)).abs());
            }
            assert!(
                seam <= inside + 2,
                "channel {channel}: seam {seam} against {inside}"
            );
        }
        let low = a[..n * n * 4].iter().filter(|&&v| v < 64).count();
        let high = a[..n * n * 4].iter().filter(|&&v| v > 192).count();
        assert!(low > 1_000 && high > 1_000, "{low} low, {high} high");
        let volume = noise_3d();
        assert_eq!(volume.len() as u64, MEMORY[1].1);
        assert_eq!(volume, noise_3d());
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

    use mercs_render::device::CloudLayer;
    use mercs_render::math::{Mat4, Vec3};

    /// A skyline of a jagged range, and a strip of rock under a haze.
    fn assets() -> SkyAssets {
        let w = 1_024u32;
        let distant = SkyImage {
            width: w,
            height: 1,
            rgba: (0..w)
                .flat_map(|x| [(40 + x * 37 % 90) as u8, 90, 80, 70])
                .collect(),
        };
        let ring = SkyImage {
            width: w,
            height: 128,
            rgba: (0..w * 128)
                .flat_map(|i| {
                    let (x, y) = (i % w, i / w);
                    [
                        (x % 200) as u8,
                        70,
                        (y * 2) as u8,
                        if y > 64 { 255 } else { 90 },
                    ]
                })
                .collect(),
        };
        SkyAssets {
            revision: 21,
            distant: Some(distant),
            ring: Some(ring),
            ..SkyAssets::default()
        }
    }

    fn sky(technique: CloudTechnique, debug: u32) -> ModernSky {
        let layer = |height: f32, cover: f32, kind: u32| CloudLayer {
            height,
            thickness: 60_000.0,
            cover,
            opacity: 0.9,
            span: 400_000.0,
            offset: [0.3, 0.7],
            kind,
        };
        ModernSky {
            zenith: [0.05, 0.08, 0.6],
            horizon: [0.8, 0.6, 0.4],
            horizon_sine: 0.15,
            sun: Some((Vec3::new(0.3, 0.6, -0.7), [1.0, 0.95, 0.8], 0.55)),
            moon: false,
            ambient: [0.2, 0.22, 0.3],
            fog: Some(([0.8, 0.6, 0.4], 0.026)),
            fog_curve: mercs_render::raster::FogCurve::Linear,
            fog_layer: None,
            layers: [
                layer(110_000.0, 0.5, 0),
                layer(350_000.0, 0.3, 1),
                layer(800_000.0, 0.35, 2),
            ],
            technique,
            stars: 0.0,
            storm: 0.0,
            flash: 0.0,
            distant: Some([184_518.0, 93_993.0, 2_000.0]),
            seconds: 12.0,
            debug,
            haze: 0.0,
            fall: (0, 0.0),
            spires: None,
            twilight: None,
        }
    }

    fn frame<'a>(assets: &'a SkyAssets, view_projection: Mat4, modern: ModernSky) -> SkyFrame<'a> {
        SkyFrame {
            assets,
            view_projection,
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
        }
    }

    /// **Two eyes see one modern sky, to the pixel**, under either cloud
    /// technique: nothing of the eye's place enters the sky, and the
    /// march's jitter is read from the direction, not the pixel, so the two
    /// halves of one frame take the same steps. And the nearest fetch
    /// (Classic's) declines it.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn two_eyes_see_one_modern_sky_and_classic_declines_it() {
        use super::super::super::TextureFilter;
        use mercs_render::device::{Device, Viewport};
        use mercs_render::overlay::Rect;
        let _watchdog = watchdog("two_eyes_see_one_modern_sky_and_classic_declines_it");
        let (eye_w, h) = (256u32, 192u32);
        let lens = Mat4::perspective(1.4, eye_w as f32 / h as f32, 100.0, 4_000_000.0);
        let rotation = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.35, 0.12, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let view_projection = lens.multiply(rotation);
        let assets = assets();
        for technique in [CloudTechnique::Layers, CloudTechnique::March] {
            let mut device = Hardware::headless_filtered(eye_w * 2, h, TextureFilter::Linear)
                .expect("an adapter");
            assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
            for eye in 0..2 {
                device.begin_viewport(Viewport {
                    rect: Rect::new((eye * eye_w) as i32, 0, eye_w as i32, h as i32),
                    depth_range: (0.0, 1.0),
                    clear_depth: false,
                    coarse_step: 1,
                });
                assert!(device.draw_sky(&frame(&assets, view_projection, sky(technique, 0))));
            }
            device.frame_boundary();
            let both = device.read_back().expect("a read-back").colour;
            let at = |x: u32, y: u32| both[(y * eye_w * 2 + x) as usize];
            let mut differ = 0;
            let mut distinct = std::collections::HashSet::new();
            for y in 0..h {
                for x in 0..eye_w {
                    if at(x, y) != at(x + eye_w, y) {
                        differ += 1;
                    }
                    distinct.insert(at(x, y));
                    assert_ne!(at(x, y), [255, 0, 0, 255], "the fill shows at {x} {y}");
                }
            }
            println!(
                "{technique:?}: {differ} pixels differ; {} colours",
                distinct.len()
            );
            assert_eq!(differ, 0, "{technique:?}");
            assert!(
                distinct.len() > 200,
                "{technique:?}: {} colours",
                distinct.len()
            );
        }
        let mut device =
            Hardware::headless_filtered(64, 64, TextureFilter::Nearest).expect("an adapter");
        assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
        assert!(!device.draw_sky(&frame(
            &assets,
            view_projection,
            sky(CloudTechnique::Layers, 0)
        )));
        device.frame_boundary();
        let frame = device.read_back().expect("a read-back").colour;
        assert!(frame.iter().all(|&p| p == [255, 0, 0, 255]));
    }

    /// **The diagnostic counts samples**: each pixel's grey is its texture
    /// samples, at most the sheets' handful under the sheets and more under
    /// the march where its slab is crossed.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_diagnostic_counts_each_pixels_samples() {
        use super::super::super::TextureFilter;
        use mercs_render::device::Device;
        let _watchdog = watchdog("the_diagnostic_counts_each_pixels_samples");
        let (w, h) = (160u32, 120u32);
        let lens = Mat4::perspective(1.2, w as f32 / h as f32, 100.0, 4_000_000.0);
        let rotation = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.35, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let assets = assets();
        let mut most = Vec::new();
        for technique in [CloudTechnique::Layers, CloudTechnique::March] {
            let mut device =
                Hardware::headless_filtered(w, h, TextureFilter::Linear).expect("an adapter");
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            assert!(device.draw_sky(&frame(&assets, lens.multiply(rotation), sky(technique, 1))));
            device.frame_boundary();
            let image = device.read_back().expect("a read-back").colour;
            let samples: Vec<u32> = image.iter().map(|p| u32::from(p[0])).collect();
            let max = samples.iter().copied().max().unwrap_or(0);
            let mean = samples.iter().sum::<u32>() as f32 / samples.len() as f32;
            println!("{technique:?}: mean {mean:.1}, most {max} samples a pixel");
            assert!(max > 0);
            most.push(max);
        }
        // Sheets: at most 2 + 2 + 3 for the clouds, 7 for the range.
        assert!(most[0] <= 14, "{most:?}");
        assert!(most[1] > most[0], "{most:?}");
    }

    /// A pre-dawn sky (ADR 0307's numbers for a sun 4 degrees under, toward
    /// `+x`): a dark zenith, a cool fogged horizon, no clouds, stars at
    /// three quarters.
    fn predawn(twilight: Option<mercs_render::device::TwilightTerms>) -> ModernSky {
        let down = 4f32.to_radians();
        ModernSky {
            zenith: [0.002, 0.004, 0.017],
            horizon: [0.1, 0.09, 0.155],
            sun: Some((
                Vec3::new(down.cos(), -down.sin(), 0.0),
                [0.74, 0.41, 0.2],
                0.55,
            )),
            fog: Some(([0.1, 0.09, 0.155], 0.026)),
            layers: [CloudLayer::default(); 3],
            distant: None,
            stars: 0.75,
            twilight,
            ..sky(CloudTechnique::Layers, 0)
        }
    }

    /// One frame of `modern` looking level along `toward`, its rows' and
    /// columns' sRGB pixels; the horizon is its middle row.
    fn level_frame(modern: ModernSky, toward: Vec3, w: u32, h: u32) -> (Vec<[u8; 4]>, bool) {
        use super::super::super::TextureFilter;
        use mercs_render::device::Device;
        let lens = Mat4::perspective(1.4, w as f32 / h as f32, 100.0, 4_000_000.0);
        let rotation = Mat4::look_along(Vec3::new(0.0, 0.0, 0.0), toward, Vec3::new(0.0, 1.0, 0.0));
        let assets = assets();
        let mut device =
            Hardware::headless_filtered(w, h, TextureFilter::Linear).expect("an adapter");
        assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
        assert!(device.draw_sky(&frame(&assets, lens.multiply(rotation), modern)));
        device.frame_boundary();
        let made = device
            .sky
            .modern
            .store
            .as_ref()
            .is_some_and(|store| store.twilight.is_some());
        (device.read_back().expect("a read-back").colour, made)
    }

    /// **The twilight state draws stars and a glowing horizon together**
    /// (ADR 0307): looking toward the sun, the band a few degrees over the
    /// horizon glows in the sun's colour, well over the fog it is seen
    /// through and over the same band looking away; stars stand high up
    /// on both sides and thin out into the glow; and from the horizon up
    /// the sky darkens without a step between two rows (no seam where the
    /// glow gives way to the stars' sky).
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_twilight_draws_stars_over_a_glowing_horizon() {
        let _watchdog = watchdog("the_twilight_draws_stars_over_a_glowing_horizon");
        let (w, h) = (240u32, 200u32);
        let terms = Some(mercs_render::device::TwilightTerms {
            glow: 0.6,
            reach: 0.1,
        });
        let (toward, made) = level_frame(predawn(terms), Vec3::new(1.0, 0.0, 0.0), w, h);
        let (away, _) = level_frame(predawn(terms), Vec3::new(-1.0, 0.0, 0.0), w, h);
        // The state's pipeline is made where it is asked for, and only there.
        let (_, made_by_day) = level_frame(predawn(None), Vec3::new(1.0, 0.0, 0.0), w, h);
        assert!(made && !made_by_day, "made {made}, by day {made_by_day}");
        let at = |image: &[[u8; 4]], x: u32, y: u32| image[(y * w + x) as usize];
        // The band 1 to 4 degrees up, in the middle third: its mean red.
        let degrees = |y: u32| {
            ((h as f32 / 2.0 - y as f32 - 0.5) / (h as f32 / 2.0) * 0.7f32.tan())
                .atan()
                .to_degrees()
        };
        let band = |image: &[[u8; 4]]| {
            let rows: Vec<u32> = (0..h / 2)
                .filter(|&y| (1.0..4.0).contains(&degrees(y)))
                .collect();
            let mut sum = [0.0f32; 3];
            let mut n = 0.0;
            for &y in &rows {
                for x in w / 3..2 * w / 3 {
                    let p = at(image, x, y);
                    for c in 0..3 {
                        sum[c] += f32::from(p[c]);
                    }
                    n += 1.0;
                }
            }
            sum.map(|s| s / n)
        };
        let (lit, unlit) = (band(&toward), band(&away));
        // The fog's own colour, sRGB: about 89, 84, 109.
        println!("the band toward the sun {lit:?}, away {unlit:?}");
        assert!(
            lit[0] > 150.0 && lit[0] > lit[2] + 30.0,
            "toward the sun {lit:?}"
        );
        assert!(lit[0] > unlit[0] + 60.0, "{lit:?} against {unlit:?}");
        // Stars: pixels standing well over the sky beside them, high up
        // (25 to 40 degrees) and low toward the sun (2 to 8 degrees).
        let stars = |image: &[[u8; 4]], low: f32, high: f32| {
            let mut n = 0;
            for y in 1..h / 2 {
                if !(low..high).contains(&degrees(y)) {
                    continue;
                }
                for x in 1..w - 1 {
                    let lum = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
                    let p = lum(at(image, x, y));
                    let beside = (lum(at(image, x - 1, y)) + lum(at(image, x + 1, y))) / 2;
                    if p > beside + 60 {
                        n += 1;
                    }
                }
            }
            n
        };
        let (high_toward, high_away) = (stars(&toward, 25.0, 40.0), stars(&away, 25.0, 40.0));
        let low_toward = stars(&toward, 2.0, 8.0);
        println!("stars high toward {high_toward}, high away {high_away}, low toward {low_toward}");
        assert!(
            high_toward > 20 && high_away > 20,
            "{high_toward} {high_away}"
        );
        assert!(
            low_toward * 4 < high_toward,
            "{low_toward} against {high_toward}"
        );
        // No seam: the middle column's rows, the stars taken out by a
        // median of five, darken from the horizon up by small steps.
        let column: Vec<u32> = (2..h / 2 - 2)
            .map(|y| {
                let mut v: Vec<u32> = (w / 2 - 2..=w / 2 + 2)
                    .map(|x| {
                        let p = at(&toward, x, y);
                        u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
                    })
                    .collect();
                v.sort_unstable();
                v[2]
            })
            .collect();
        let step = column
            .windows(2)
            .map(|p| p[0].abs_diff(p[1]))
            .max()
            .unwrap_or(0);
        println!("the middle column's largest step between rows: {step} (of 765)");
        assert!(step <= 24, "a step of {step} between two rows: {column:?}");
    }
}
