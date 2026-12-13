//! **sol1's billboard drawn from its strokes, in a sliver of video memory**
//! (wave 5, P12; the owner's Q4 of stage 9: "That's extremely inefficient.
//! Perhaps we need to write a new tool to draw this a bit more pratically?
//! I don't want to be spending more than 50 MB of video memory on it (even
//! that much would be very excessive honestly)."; Enhanced only).
//!
//! P11 remade the billboard's 32 frames as recipes of round-ended strokes
//! (`mercs_texgen::remade`, `LRANIM01`-`32`) and the remade textures made
//! each into a 1,024-texel albedo with its levels: 32 textures, about 170
//! MiB on the device. Measured (P12's report): the 32 recipes lay 504
//! distinct strokes, each shown over one run of frames (written on, then
//! wiped off), and a frame's colour is one red per column; the lettering
//! covers a fifth of the image and a frame differs from the one before in
//! 0.5 to 8.5 % of its texels. So the device holds the strokes themselves
//! ([`Drawing`]): each stroke's two ends, half width and first and last
//! frame; a grid of which strokes reach each cell; the frames' colours by
//! column. The stage's shader reads the frame's texel from them
//! (`stage_strokes.wgsl`, in place of the image's fetch), the frame named by
//! the image the stage draws, so the animation is the registry's, frame for
//! frame. About 100 KB in all, sharp at any distance.
//!
//! **Where**: exactly where P11's frames reach (the remade textures, not
//! Classic, the linear filter, the GPU world, the stage sampling by its
//! levels; `resident_world::stage_world`). `MERCS_BILLBOARD=frames` draws
//! P11's 32 remade frames instead ([`LEVER`]); `MERCS_REMADE_DECALS=off` the
//! archive's. E7's glow is the face's channel (`0x1F2` in the stage's full
//! colour), so it holds.
//!
//! **The halo** ([`HALO_LEVER`]; the owner, on E7's question: "lets see how
//! the billboard looksk with a halo after P12."): a soft glow beyond the
//! lettering's edge, following the strokes the frame shows (not the board),
//! as bright as its column's red.
use super::{Hardware, Kind, PipelineKey};
use mercs_texgen::Recipe;
use mercs_texgen::shapes::Shapes;
use std::collections::HashMap;

/// `MERCS_BILLBOARD`: `strokes` (the default) draws the billboard from its
/// strokes; `frames` draws P11's 32 remade frames (about 170 MiB).
pub const LEVER: &str = "MERCS_BILLBOARD";

/// `MERCS_BILLBOARD_HALO`: `on` (the default) or a strength in `(0, 1]`;
/// `off` (or `0`) draws the lettering alone.
pub const HALO_LEVER: &str = "MERCS_BILLBOARD_HALO";

/// The shader appended to the device's.
pub const SHADER: &str = include_str!("stage_strokes.wgsl");

/// What draws the billboard's frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Billboard {
    /// From its strokes (P12).
    Strokes,
    /// P11's remade frames, an image each.
    Frames,
}

/// The lever's word: `frames` (or `p11`, `images`) for P11's frames;
/// anything else, or nothing, the strokes.
#[must_use]
pub fn billboard_word(value: Option<&str>) -> Billboard {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("frames" | "p11" | "images") => Billboard::Frames,
        _ => Billboard::Strokes,
    }
}

/// [`LEVER`] as the environment gives it.
#[must_use]
pub fn billboard() -> Billboard {
    billboard_word(std::env::var(LEVER).ok().as_deref())
}

/// **The halo's reach** beyond the lettering's edge, in tiles: 2.5 of the
/// original's 128 texels (the strokes are 1 to 10 across).
pub const HALO_REACH: f32 = 0.02;

/// **The halo's strength by default**: its glow at the edge, a share of
/// full cover, falling off over [`HALO_REACH`] as a square.
pub const HALO_STRENGTH: f32 = 0.55;

/// **The paint's grain**: a share of the light, either way (P11's recipes
/// lay a 3 % grain over the paint).
pub const GRAIN: f32 = 0.03;

/// The halo: its strength at the edge (0 none) and its reach in tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halo {
    pub strength: f32,
    pub reach: f32,
}

#[cfg(test)]
impl Halo {
    pub const OFF: Self = Self {
        strength: 0.0,
        reach: HALO_REACH,
    };
}

/// The halo lever's word: `off`, `0` or `none` none; a number its strength
/// (clamped to `[0, 1]`); anything else, or nothing, [`HALO_STRENGTH`].
#[must_use]
pub fn halo_word(value: Option<&str>) -> Halo {
    let word = value.map(|v| v.trim().to_ascii_lowercase());
    let strength = match word.as_deref() {
        Some("off" | "0" | "none" | "no") => 0.0,
        Some(number) => number
            .parse::<f32>()
            .ok()
            .filter(|s| s.is_finite())
            .map_or(HALO_STRENGTH, |s| s.clamp(0.0, 1.0)),
        None => HALO_STRENGTH,
    };
    Halo {
        strength,
        reach: HALO_REACH,
    }
}

/// [`HALO_LEVER`] as the environment gives it.
#[must_use]
pub fn halo() -> Halo {
    halo_word(std::env::var(HALO_LEVER).ok().as_deref())
}

/// The columns a frame's colour is laid by: the original's 128.
pub const COLUMNS: usize = 128;

/// The grid of cells over the tile, each listing the strokes that reach it.
pub const GRID: u32 = 64;

/// How far beyond a stroke's edge it is listed in a cell: the halo's reach
/// and a pixel's filter.
const MARGIN: f32 = HALO_REACH + 0.004;

/// One round-ended stroke, in tiles, and the frames it shows (first and
/// last, from 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub half: f32,
    pub on: u32,
    pub off: u32,
}

impl Stroke {
    /// The distance from `p` to the stroke's centre line and the unit way
    /// out from it.
    fn distance(&self, p: [f32; 2]) -> (f32, [f32; 2]) {
        let ab = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let length2 = ab[0] * ab[0] + ab[1] * ab[1];
        let t = if length2 > 0.0 {
            (((p[0] - self.from[0]) * ab[0] + (p[1] - self.from[1]) * ab[1]) / length2)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [
            p[0] - (self.from[0] + t * ab[0]),
            p[1] - (self.from[1] + t * ab[1]),
        ];
        let d = (q[0] * q[0] + q[1] * q[1]).sqrt();
        let n = if d > 1e-7 {
            [q[0] / d, q[1] / d]
        } else if length2 > 0.0 {
            let l = length2.sqrt();
            [-ab[1] / l, ab[0] / l]
        } else {
            [1.0, 0.0]
        };
        (d, n)
    }
}

/// **The billboard as strokes**: every stroke with its frames, and each
/// frame's colour by column (sRGB).
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub strokes: Vec<Stroke>,
    pub colours: Vec<[[u8; 3]; COLUMNS]>,
}

/// The grain's hash: the shader's `stroke_hash`, bit for bit.
#[cfg(test)]
fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// The shader's `stroke_noise`.
#[cfg(test)]
fn noise(p: [f32; 2], cells: f32) -> f32 {
    let q = [p[0] * cells, p[1] * cells];
    let i = [q[0].floor(), q[1].floor()];
    let f = [q[0] - i[0], q[1] - i[1]];
    let s = f.map(|f| f * f * (3.0 - 2.0 * f));
    let n = cells as u32;
    let (x0, y0) = (i[0] as u32 % n, i[1] as u32 % n);
    let (x1, y1) = ((x0 + 1) % n, (y0 + 1) % n);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let a = mix(hash(x0, y0), hash(x1, y0), s[0]);
    let b = mix(hash(x0, y1), hash(x1, y1), s[0]);
    mix(a, b, s[1])
}

impl Drawing {
    /// **The drawing of a run of frames' recipes**, in frame order: each
    /// recipe a keyed cutout of round-ended lines (or nothing painted) and
    /// a layer of colour bands by column, as `tools/remake/remade_lranim.py`
    /// writes them. A stroke is every distinct line; it must show over one
    /// run of frames.
    ///
    /// # Errors
    ///
    /// A recipe is not of that shape, or a stroke shows twice.
    pub fn from_recipes(frames: &[&Recipe]) -> Result<Self, String> {
        if frames.is_empty() || frames.len() > 255 {
            return Err(format!("{} frames (1 to 255)", frames.len()));
        }
        let mut index: HashMap<[u32; 5], usize> = HashMap::new();
        let mut strokes: Vec<Stroke> = Vec::new();
        let mut shown: Vec<Vec<bool>> = Vec::new();
        let mut colours = Vec::with_capacity(frames.len());
        for (f, recipe) in frames.iter().enumerate() {
            let name = recipe.name();
            let cutout = recipe
                .cutout
                .as_ref()
                .ok_or_else(|| format!("{name}: no cutout"))?;
            if cutout.clear.is_some() {
                return Err(format!("{name}: a cutout with a clear pattern"));
            }
            match &cutout.paint {
                mercs_texgen::recipe::Pattern::Flat { value } if *value <= 0.0 => {}
                mercs_texgen::recipe::Pattern::Shapes(Shapes { shapes, .. }) => {
                    for shape in shapes {
                        let (Some(line), Some(width), Some(_)) =
                            (shape.line, shape.width, shape.round)
                        else {
                            return Err(format!("{name}: a shape not a round-ended line"));
                        };
                        let key = [
                            line[0].to_bits(),
                            line[1].to_bits(),
                            line[2].to_bits(),
                            line[3].to_bits(),
                            width.to_bits(),
                        ];
                        let at = *index.entry(key).or_insert_with(|| {
                            strokes.push(Stroke {
                                from: [line[0], line[1]],
                                to: [line[2], line[3]],
                                half: width / 2.0,
                                on: 0,
                                off: 0,
                            });
                            shown.push(vec![false; frames.len()]);
                            strokes.len() - 1
                        });
                        shown[at][f] = true;
                    }
                }
                _ => return Err(format!("{name}: a cutout that is not lines")),
            }
            colours.push(Self::columns(recipe)?);
        }
        for (stroke, frames) in strokes.iter_mut().zip(&shown) {
            let first = frames.iter().position(|&s| s).unwrap_or(0);
            let last = frames.iter().rposition(|&s| s).unwrap_or(0);
            if frames[first..=last].iter().any(|&s| !s) {
                return Err("a stroke shows over two runs of frames".to_owned());
            }
            stroke.on = first as u32;
            stroke.off = last as u32;
        }
        Ok(Self { strokes, colours })
    }

    /// A recipe's colour by column: its band layer's rectangles across the
    /// tile, each its ramp's colour by tone; the recipe's base where none
    /// lies (a frame with nothing painted).
    fn columns(recipe: &Recipe) -> Result<[[u8; 3]; COLUMNS], String> {
        let base = recipe.base.colours.first().map_or([0; 3], |c| c.0);
        let mut out = [base; COLUMNS];
        let Some(layer) = recipe
            .layers
            .iter()
            .find(|l| matches!(&l.pattern, mercs_texgen::recipe::Pattern::Shapes(s) if s.shapes.iter().all(|s| s.rect.is_some())))
        else {
            return Ok(out);
        };
        let mercs_texgen::recipe::Pattern::Shapes(bands) = &layer.pattern else {
            return Ok(out);
        };
        if layer.colours.is_empty() {
            return Err(format!("{}: a band layer with no colours", recipe.name()));
        }
        let last = (layer.colours.len() - 1) as f32;
        for (column, colour) in out.iter_mut().enumerate() {
            let u = (column as f32 + 0.5) / COLUMNS as f32;
            if let Some(band) = bands
                .shapes
                .iter()
                .find(|s| s.rect.is_some_and(|r| r[0] <= u && u <= r[2]))
            {
                let tone = band.tone.unwrap_or(0.0).clamp(0.0, 1.0);
                *colour = layer.colours[(tone * last).round() as usize].0;
            }
        }
        Ok(out)
    }

    /// The frames drawn.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.colours.len()
    }

    /// The strokes a frame shows.
    #[cfg(test)]
    #[must_use]
    pub fn shown(&self, frame: usize) -> usize {
        let f = frame as u32;
        self.strokes
            .iter()
            .filter(|s| s.on <= f && f <= s.off)
            .count()
    }

    /// **The grid**: `GRID * GRID` cells, each `offset << 8 | count` into
    /// the same array, then each cell's list of the strokes that come within
    /// [`MARGIN`] of it.
    ///
    /// # Panics
    ///
    /// A cell lists more than 255 strokes.
    #[must_use]
    pub fn cells(&self) -> Vec<u32> {
        let g = GRID as usize;
        let side = 1.0 / GRID as f32;
        // A cell's centre to its corner.
        let corner = 0.5 * side * std::f32::consts::SQRT_2;
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); g * g];
        for (id, stroke) in self.strokes.iter().enumerate() {
            let reach = stroke.half + MARGIN + corner;
            let lo = |a: f32, b: f32| ((a.min(b) - reach) / side).floor().max(0.0) as usize;
            let hi = |a: f32, b: f32| (((a.max(b) + reach) / side).ceil() as usize).min(g);
            for y in lo(stroke.from[1], stroke.to[1])..hi(stroke.from[1], stroke.to[1]) {
                for x in lo(stroke.from[0], stroke.to[0])..hi(stroke.from[0], stroke.to[0]) {
                    let centre = [(x as f32 + 0.5) * side, (y as f32 + 0.5) * side];
                    if stroke.distance(centre).0 <= reach {
                        lists[y * g + x].push(id as u32);
                    }
                }
            }
        }
        let mut out = vec![0u32; g * g];
        for (cell, list) in lists.iter().enumerate() {
            assert!(list.len() <= 255, "a cell lists {} strokes", list.len());
            out[cell] = ((out.len() as u32) << 8) | list.len() as u32;
            out.extend_from_slice(list);
        }
        out
    }

    /// The strokes as the shader reads them: two vec4 a stroke.
    #[must_use]
    pub fn stroke_words(&self) -> Vec<f32> {
        self.strokes
            .iter()
            .flat_map(|s| {
                [
                    s.from[0],
                    s.from[1],
                    s.to[0],
                    s.to[1],
                    s.half,
                    s.on as f32,
                    s.off as f32,
                    0.0,
                ]
            })
            .collect()
    }

    /// The colours as the shader reads them: RGBA8 a column, by frame.
    #[must_use]
    pub fn colour_words(&self) -> Vec<u32> {
        self.colours
            .iter()
            .flat_map(|frame| {
                frame.iter().map(|c| {
                    u32::from(c[0]) | (u32::from(c[1]) << 8) | (u32::from(c[2]) << 16) | (255 << 24)
                })
            })
            .collect()
    }

    /// **What it holds on the device**, in bytes: the strokes, the grid,
    /// the colours and one uniform slot a frame.
    #[must_use]
    pub fn device_bytes(&self) -> u64 {
        (self.stroke_words().len() * 4
            + self.cells().len() * 4
            + self.colour_words().len() * 4
            + self.frames() * UNIFORM_SLOT as usize
            + 4) as u64
    }

    /// **The texel the shader draws** for `frame` at `uv`, the pixel's
    /// footprint `gx`, `gy` (tiles a pixel, across and down), with `halo`:
    /// sRGB colour and alpha. `stage_strokes.wgsl`'s `sample_image`, less
    /// the decode under linear light.
    #[cfg(test)]
    #[must_use]
    pub fn sample(
        &self,
        frame: usize,
        uv: [f32; 2],
        gx: [f32; 2],
        gy: [f32; 2],
        halo: Halo,
    ) -> [f32; 4] {
        let p = [uv[0] - uv[0].floor(), uv[1] - uv[1].floor()];
        let f = frame as f32;
        let mut cover = 0.0f32;
        let mut edge = f32::INFINITY;
        for stroke in &self.strokes {
            if f < stroke.on as f32 || f > stroke.off as f32 {
                continue;
            }
            let (d, n) = stroke.distance(p);
            if d - stroke.half > MARGIN {
                continue;
            }
            let w = ((n[0] * gx[0] + n[1] * gx[1]).abs() + (n[0] * gy[0] + n[1] * gy[1]).abs())
                .max(1e-7);
            let c = ((d + 0.5 * w).min(stroke.half) - (d - 0.5 * w).max(-stroke.half)).max(0.0) / w;
            cover = cover.max(c.clamp(0.0, 1.0));
            edge = edge.min(d - stroke.half);
        }
        let column = ((p[0] * COLUMNS as f32) as usize).min(COLUMNS - 1);
        let frame_colours = &self.colours[frame.min(self.colours.len() - 1)];
        let grain = (noise(p, 192.0) + 0.5 * noise(p, 384.0)) / 1.5;
        let mut rgb = frame_colours[column]
            .map(|c| (f32::from(c) / 255.0 * (1.0 + GRAIN * (grain - 0.5) * 2.0)).clamp(0.0, 1.0));
        let mut alpha = cover;
        if halo.strength > 0.0 && cover < 1.0 && edge.is_finite() {
            let bright = rgb[0].max(rgb[1]).max(rgb[2]);
            let fall = 1.0 - (edge.max(0.0) / halo.reach).clamp(0.0, 1.0);
            let glow = (halo.strength * fall * fall * bright).clamp(0.0, 1.0);
            let a = cover + (1.0 - cover) * glow;
            if a > 0.0 {
                rgb = rgb.map(|c| (c * cover + c / bright.max(1e-4) * (1.0 - cover) * glow) / a);
            }
            alpha = a;
        }
        [rgb[0], rgb[1], rgb[2], alpha]
    }
}

/// One frame's uniform slot (`StrokeFrame`, 32 bytes, at the device's
/// uniform offset alignment).
const UNIFORM_SLOT: u64 = 256;
const UNIFORM_SIZE: u64 = 32;

/// **The drawing on the device**: its pipelines (the device's own kinds,
/// with this shader and layout), a group a frame, and which frame each of
/// the mission's images is.
pub(super) struct Bound {
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    groups: Vec<wgpu::BindGroup>,
    by_image: Vec<Option<usize>>,
}

impl Bound {
    /// The pipeline and group the stage draws `image` with under `key`,
    /// where the image is one of the drawing's frames.
    pub(super) fn drawn(
        &self,
        image: u32,
        key: &PipelineKey,
    ) -> Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)> {
        let frame = self.by_image.get(image as usize).copied().flatten()?;
        Some((self.pipelines.get(key)?, self.groups.get(frame)?))
    }
}

/// **The device's shader with the strokes' fetch**: its `sample_image`
/// renamed and [`SHADER`] appended. `None` where the device's shader has no
/// `sample_image` (not the Enhanced look's variant).
#[must_use]
pub fn shader_source(device_shader: &str) -> Option<String> {
    const FETCH: &str =
        "fn sample_image(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {";
    if device_shader.matches(FETCH).count() != 1 {
        return None;
    }
    let renamed = device_shader.replace(
        FETCH,
        "fn sample_image_of_the_image(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {",
    );
    Some(format!("{renamed}\n{SHADER}"))
}

impl Hardware {
    /// **Draw `images` from `drawing`**: each `(image, frame)` the stage
    /// draws with the strokes' fetch for that frame, with `halo`. The bytes
    /// it put on the device, or why it could not (the originals, or the
    /// remade frames, are drawn then).
    ///
    /// # Errors
    ///
    /// The device's shader is not the Enhanced look's, or the device
    /// refused the shader or a pipeline.
    pub fn draw_stage_strokes(
        &mut self,
        drawing: &Drawing,
        images: &[(usize, usize)],
        halo: Halo,
    ) -> Result<u64, String> {
        use wgpu::util::DeviceExt;
        let gpu = &self.gpu;
        let source = shader_source(&gpu.look.device_shader())
            .ok_or("the device's shader is not the Enhanced look's (no gradient fetch)")?;
        let device = &gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("device.wgsl + stage_strokes.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let storage = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage strokes"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(UNIFORM_SIZE),
                    },
                    count: None,
                },
                storage(3),
                storage(4),
                storage(5),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stage strokes"),
            bind_group_layouts: &[&gpu.pass_layout, &layout],
            push_constant_ranges: &[],
        });
        let mut pipelines = HashMap::new();
        for key in PipelineKey::ISSUED {
            if matches!(
                key.kind,
                Kind::TexturedOpaque
                    | Kind::TexturedKeyed
                    | Kind::TexturedOpaqueSmooth
                    | Kind::TexturedKeyedSmooth
            ) {
                pipelines.insert(key, gpu.pipeline_with(key, &module, &pipeline_layout));
            }
        }
        let blank = device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("stage strokes: no image"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[0, 0, 0, 0],
        );
        let blank = blank.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("stage strokes"),
            ..wgpu::SamplerDescriptor::default()
        });
        let words = |label: &str, bytes: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        let stroke_words = drawing.stroke_words();
        let cells = drawing.cells();
        let colours = drawing.colour_words();
        let as_bytes = |words: &[u32]| {
            words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<u8>>()
        };
        let strokes_buffer = words(
            "stage strokes: strokes",
            &stroke_words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<u8>>(),
        );
        let cells_buffer = words("stage strokes: cells", &as_bytes(&cells));
        let colours_buffer = words("stage strokes: colours", &as_bytes(&colours));
        let mut uniforms = vec![0u8; drawing.frames() * UNIFORM_SLOT as usize];
        for frame in 0..drawing.frames() {
            let at = frame * UNIFORM_SLOT as usize;
            let block: [u32; 8] = [
                frame as u32,
                GRID,
                COLUMNS as u32,
                0,
                halo.strength.to_bits(),
                halo.reach.to_bits(),
                GRAIN.to_bits(),
                0,
            ];
            for (k, word) in block.iter().enumerate() {
                uniforms[at + k * 4..at + k * 4 + 4].copy_from_slice(&word.to_le_bytes());
            }
        }
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stage strokes: frames"),
            contents: &uniforms,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let groups = (0..drawing.frames())
            .map(|frame| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("stage strokes: a frame"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&blank),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &uniform_buffer,
                                offset: frame as u64 * UNIFORM_SLOT,
                                size: std::num::NonZeroU64::new(UNIFORM_SIZE),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: strokes_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: cells_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: colours_buffer.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect();
        if let Some(error) = super::block_on(device.pop_error_scope()) {
            return Err(format!("the device refused the strokes' shader: {error}"));
        }
        let mut by_image = Vec::new();
        for &(image, frame) in images {
            if frame >= drawing.frames() {
                continue;
            }
            if by_image.len() <= image {
                by_image.resize(image + 1, None);
            }
            by_image[image] = Some(frame);
        }
        self.stage_albedo.strokes = Some(Bound {
            pipelines,
            groups,
            by_image,
        });
        Ok(drawing.device_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levers_words() {
        assert_eq!(billboard_word(None), Billboard::Strokes);
        assert_eq!(billboard_word(Some("strokes")), Billboard::Strokes);
        assert_eq!(billboard_word(Some(" Frames ")), Billboard::Frames);
        assert_eq!(billboard_word(Some("p11")), Billboard::Frames);
        assert_eq!(billboard_word(Some("typo")), Billboard::Strokes);
        assert_eq!(halo_word(None).strength, HALO_STRENGTH);
        assert_eq!(halo_word(Some("on")).strength, HALO_STRENGTH);
        assert_eq!(halo_word(Some("off")).strength, 0.0);
        assert_eq!(halo_word(Some("0")).strength, 0.0);
        assert_eq!(halo_word(Some("0.3")).strength, 0.3);
        assert_eq!(halo_word(Some("7")).strength, 1.0);
        assert_eq!(halo_word(Some("nan")).strength, HALO_STRENGTH);
    }

    /// The device's Enhanced shader takes the strokes' fetch in place of
    /// the image's; the other variants do not.
    #[test]
    fn the_strokes_fetch_replaces_the_images_in_the_enhanced_shader() {
        use super::super::TextureFilter;
        use super::super::image_look::Look;
        let enhanced = Look::plain(TextureFilter::Linear).with_stage_levels(true);
        let source = shader_source(&enhanced.device_shader()).expect("the Enhanced shader");
        assert_eq!(source.matches("fn sample_image(").count(), 1);
        assert!(source.contains("fn sample_image_of_the_image("));
        assert!(source.contains("var<storage, read> strokes"));
        assert!(shader_source(&Look::plain(TextureFilter::Nearest).device_shader()).is_none());
    }

    fn line(x0: f32, y0: f32, x1: f32, y1: f32, w: f32) -> mercs_texgen::shapes::Shape {
        mercs_texgen::shapes::Shape {
            line: Some([x0, y0, x1, y1]),
            width: Some(w),
            round: Some(w / 2.0),
            ..mercs_texgen::shapes::Shape::default()
        }
    }

    fn frame(name: &str, lines: Vec<mercs_texgen::shapes::Shape>, tone: f32) -> Recipe {
        let mut recipe = mercs_texgen::remade::remade()
            .expect("the remade recipes")
            .into_iter()
            .find(|r| r.name() == "LRANIM16")
            .expect("LRANIM16");
        recipe.names = vec![name.to_owned()];
        recipe.cutout = Some(mercs_texgen::recipe::Cutout {
            paint: if lines.is_empty() {
                mercs_texgen::recipe::Pattern::Flat { value: 0.0 }
            } else {
                mercs_texgen::recipe::Pattern::Shapes(Shapes {
                    shapes: lines,
                    profile: mercs_texgen::shapes::Profile::Flat,
                    width: 0.0,
                    soft: 0.0006,
                })
            },
            clear: None,
        });
        if let mercs_texgen::recipe::Pattern::Shapes(bands) = &mut recipe.layers[0].pattern {
            bands.shapes = vec![mercs_texgen::shapes::Shape {
                rect: Some([0.0, 0.0, 1.0, 1.0]),
                tone: Some(tone),
                ..mercs_texgen::shapes::Shape::default()
            }];
        }
        recipe
    }

    /// **A run of frames becomes strokes with their frames**: a stroke in
    /// frames 0 and 1 shows 0 to 1, one only in 1 shows 1 to 1; frame 2
    /// paints nothing; a stroke that comes back is refused.
    #[test]
    fn frames_become_strokes_shown_over_their_run() {
        let a = line(0.2, 0.5, 0.4, 0.5, 0.05);
        let b = line(0.6, 0.5, 0.8, 0.5, 0.05);
        let f0 = frame("A", vec![a.clone()], 1.0);
        let f1 = frame("B", vec![a.clone(), b.clone()], 0.0);
        let f2 = frame("C", Vec::new(), 1.0);
        let drawing = Drawing::from_recipes(&[&f0, &f1, &f2]).expect("drawn");
        assert_eq!(drawing.strokes.len(), 2);
        assert_eq!((drawing.strokes[0].on, drawing.strokes[0].off), (0, 1));
        assert_eq!((drawing.strokes[1].on, drawing.strokes[1].off), (1, 1));
        assert_eq!(
            [drawing.shown(0), drawing.shown(1), drawing.shown(2)],
            [1, 2, 0]
        );
        // The ramp's ends: tone 1 is the bright red, tone 0 the darkest.
        assert_eq!(drawing.colours[0][10], [252, 12, 12]);
        assert_eq!(drawing.colours[1][10], [36, 0, 0]);
        let fine = [1e-4, 0.0];
        let down = [0.0, 1e-4];
        let at = |f: usize, x: f32| drawing.sample(f, [x, 0.5], fine, down, Halo::OFF)[3];
        assert_eq!(at(0, 0.3), 1.0);
        assert_eq!(at(0, 0.7), 0.0);
        assert_eq!(at(1, 0.7), 1.0);
        assert_eq!(at(2, 0.3), 0.0);
        let back = frame("D", vec![a], 1.0);
        assert!(Drawing::from_recipes(&[&f0, &f2, &back]).is_err());
    }

    /// **The edge is the pixel's**: half covered on the edge at any pixel
    /// size; a stroke narrower than the pixel covers its share of it; the
    /// halo glows beyond the edge and is gone at its reach.
    #[test]
    fn the_edge_is_filtered_by_the_pixel_and_the_halo_follows_it() {
        let f0 = frame("A", vec![line(0.2, 0.5, 0.8, 0.5, 0.04)], 1.0);
        let drawing = Drawing::from_recipes(&[&f0]).expect("drawn");
        for pixel in [1e-4f32, 1e-3, 1e-2] {
            let c = drawing.sample(0, [0.5, 0.52], [pixel, 0.0], [0.0, pixel], Halo::OFF)[3];
            assert!((c - 0.5).abs() < 1e-3, "{pixel}: {c}");
        }
        // A 0.04 stroke under a 0.16 pixel: a quarter.
        let wide = drawing.sample(0, [0.5, 0.5], [0.16, 0.0], [0.0, 0.16], Halo::OFF)[3];
        assert!((wide - 0.25).abs() < 1e-3, "{wide}");
        let halo = Halo {
            strength: 0.5,
            reach: HALO_REACH,
        };
        let near = drawing.sample(0, [0.5, 0.5 + 0.02 + 0.002], [1e-4, 0.0], [0.0, 1e-4], halo);
        let far = drawing.sample(
            0,
            [0.5, 0.5 + 0.02 + HALO_REACH + 0.001],
            [1e-4, 0.0],
            [0.0, 1e-4],
            halo,
        );
        assert!(near[3] > 0.3, "{near:?}");
        assert!(near[0] > 0.9 && near[1] < 0.1, "a red glow: {near:?}");
        assert_eq!(far[3], 0.0);
        let none = drawing.sample(0, [0.5, 0.522], [1e-4, 0.0], [0.0, 1e-4], Halo::OFF);
        assert_eq!(none[3], 0.0);
    }

    /// **P11's 32 frames become 504 strokes**, each over one run, written on
    /// to frame 16 and wiped to nothing at 32, in about 100 KB.
    #[test]
    fn the_billboards_recipes_become_its_strokes() {
        let remade = mercs_texgen::remade::remade().expect("the remade recipes");
        let frames: Vec<&Recipe> = (1..=32)
            .map(|n| {
                let name = format!("LRANIM{n:02}");
                remade
                    .iter()
                    .find(|r| r.name() == name)
                    .expect("a frame's recipe")
            })
            .collect();
        let drawing = Drawing::from_recipes(&frames).expect("drawn");
        assert_eq!(drawing.strokes.len(), 504);
        assert_eq!(drawing.frames(), 32);
        assert_eq!(drawing.shown(15), 504);
        assert_eq!(drawing.shown(31), 0);
        assert_eq!(drawing.shown(0), 55);
        let cells = drawing.cells();
        let most = cells[..(GRID * GRID) as usize]
            .iter()
            .map(|c| c & 0xFF)
            .max()
            .unwrap_or(0);
        let bytes = drawing.device_bytes();
        println!(
            "strokes: {} cells' words {}, most in a cell {most}, {bytes} bytes",
            drawing.strokes.len(),
            cells.len()
        );
        assert!(most <= 32, "{most}");
        assert!(bytes < 200_000, "{bytes}");
        // Frame 16's colour runs from the darkest red to the brightest.
        assert_eq!(drawing.colours[15][0], [36, 0, 0]);
        assert_eq!(drawing.colours[15][COLUMNS - 1], [252, 12, 12]);
    }

    /// A GPU test that outlives two minutes ends the process, releasing the
    /// GPU for every other process on the machine (`hardware::world`'s
    /// tests, F2b).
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

    const SIZE: (u32, u32) = (320, 180);
    const BACKGROUND: [u8; 4] = [0, 0, 255, 255];

    /// The frame a keyed quad facing the eye draws through the stage, its
    /// image clear everywhere, with `drawing` bound for its image as `frame`
    /// (none: the original).
    fn draw(drawing: Option<(&Drawing, usize, Halo)>) -> Vec<[u8; 4]> {
        use super::super::TextureFilter;
        use super::super::image_look::{self, Look};
        use mercs_render::device::Device;
        use mercs_render::math::{Mat4, Vec3};
        use mercs_render::raster::{DrawStats, Face, Lighting, Reach};
        use mercs_render::submit::Stage;
        use mercs_render::texture::{SkyAnimation, Texture};
        let image = Texture {
            width: 128,
            height: 128,
            mode_word: 1,
            texels: vec![[0, 0, 0, 0]; 128 * 128],
        };
        let p = |x: f32, y: f32| Vec3::new(x, y, -60.0);
        let mut face = Face::triangle(
            [p(-48.0, 27.0), p(48.0, 27.0), p(48.0, -27.0)],
            [90, 90, 90],
        );
        face.positions[3] = p(-48.0, -27.0);
        face.texels[..4].copy_from_slice(&[[0.0, 0.0], [128.0, 0.0], [128.0, 128.0], [0.0, 128.0]]);
        face.corners = 4;
        face.image = Some(0);
        face.channel = 0x1F2;
        if face
            .normal()
            .expect("a face")
            .dot(face.positions[0])
            .is_sign_positive()
        {
            face.positions[..4].reverse();
            face.texels[..4].reverse();
        }
        let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 10_000.0);
        let view = projection.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let look = Look::plain(TextureFilter::Linear).with_stage_levels(true);
        image_look::with_look(look, || {
            let mut device =
                Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
            let images = std::slice::from_ref(&image);
            device.upload_images(images);
            if let Some((drawing, frame, halo)) = drawing {
                device
                    .draw_stage_strokes(drawing, &[(0, frame)], halo)
                    .expect("drawn");
            }
            assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
            Stage::new(&mut device, SIZE).faces(
                &mut DrawStats::default(),
                view,
                &[face],
                Lighting::default(),
                images,
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: Some(Vec3::new(0.0, 0.0, 0.0)),
                },
            );
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        })
    }

    /// **The device draws the strokes the frame shows**, keyed: a stroke
    /// across the middle covers its share of the quad (the CPU law's, within
    /// a few percent), red where it lies and the background elsewhere; the
    /// frame that shows nothing draws nothing, as the clear original does;
    /// the halo lays a glow beyond the stroke.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_device_draws_the_frames_strokes() {
        let _watchdog = watchdog("the_device_draws_the_frames_strokes");
        let f0 = frame("A", vec![line(0.1, 0.5, 0.9, 0.5, 0.1)], 1.0);
        let f1 = frame("B", Vec::new(), 1.0);
        let full = frame("C", vec![line(0.5, -0.5, 0.5, 1.5, 3.0)], 1.0);
        let drawing = Drawing::from_recipes(&[&f0, &f1]).expect("drawn");
        let whole = Drawing::from_recipes(&[&full]).expect("drawn");
        let differs =
            |frame: &[[u8; 4]]| frame.iter().filter(|p| p[..3] != BACKGROUND[..3]).count();
        let red = |frame: &[[u8; 4]]| {
            frame
                .iter()
                .filter(|p| p[0] > 40 && p[0] > p[2] && u16::from(p[1]) * 3 < u16::from(p[0]))
                .count()
        };
        let original = draw(None);
        assert_eq!(differs(&original), 0, "the clear original draws nothing");
        let quad = red(&draw(Some((&whole, 0, Halo::OFF))));
        assert!(quad > 10_000, "the quad: {quad}");
        let stroke = draw(Some((&drawing, 0, Halo::OFF)));
        let share = red(&stroke) as f32 / quad as f32;
        // The CPU law's share of the unit square.
        let n = 400;
        let covered = (0..n * n)
            .filter(|i| {
                let uv = [
                    ((i % n) as f32 + 0.5) / n as f32,
                    ((i / n) as f32 + 0.5) / n as f32,
                ];
                drawing.sample(0, uv, [1e-4, 0.0], [0.0, 1e-4], Halo::OFF)[3] >= 0.5
            })
            .count() as f32
            / (n * n) as f32;
        println!("stroke share: device {share:.4}, law {covered:.4}");
        assert!(
            (share - covered).abs() < 0.01,
            "device {share} law {covered}"
        );
        assert_eq!(
            differs(&draw(Some((&drawing, 1, Halo::OFF)))),
            0,
            "an empty frame"
        );
        let halo = Halo {
            strength: 0.8,
            reach: HALO_REACH,
        };
        let glowing = differs(&draw(Some((&drawing, 0, halo))));
        let bare = differs(&stroke);
        println!("halo: {glowing} pixels drawn against {bare}");
        assert!(glowing > bare + bare / 10, "{glowing} {bare}");
    }
}
