//! **The recovered HUD, drawn by the device.** Stage 2 of
//! `docs/PLAN_GPU_HUD.md`: a [`HudCanvas`] that records the HUD's primitives
//! as instances, and the pass that draws them into the frame in one call.
//!
//! - **The art is resident as palette indices.** [`AtlasLayout`] packs every
//!   shape of a `HudArt` variant and every glyph of its font into one
//!   `R16Uint` texture: a shape texel holds its index, a glyph texel holds
//!   ink, and [`TRANSPARENT`] marks neither. Index 0 is black, a real colour,
//!   which is why the texels are sixteen bits.
//! - **The colours are a 256-texel row**, written only when the table changes.
//! - **Each primitive is one instance**, clipped on the CPU to its clip and the
//!   frame, so the quad the GPU fills is exactly the pixels the CPU canvas
//!   would visit and the shader tests no clip.
//! - **Sampling is a table, not a division.** The shader looks
//!   `mercs_render::hud_canvas::sample` up in a texture the CPU fills with that
//!   function's own results, one row per art scale. See `hud.wgsl` for why.
//!
//! The result must match `FramebufferCanvas` pixel for pixel; the parity test
//! at the foot of this file holds it to that across `hud_cases`.

use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::collections::HashMap;

use mercs_assets::hud_art::{HudArt, HudFont, Shape};
use mercs_render::hud_canvas::{HudCanvas, Placement, sample};
use mercs_render::overlay::Rect;
use wgpu::util::DeviceExt;

use super::{FRAME_FORMAT, Gpu, Hardware, block_on};

const SHADER: &str = include_str!("hud.wgsl");

/// An atlas texel that is neither art nor ink.
pub const TRANSPARENT: u16 = 0x100;
/// An instance drawn in its art's own indices.
const NO_TINT: u32 = 0x100;
const KIND_SPAN: u32 = 0;
const KIND_MAGNIFIED: u32 = 1;
const KIND_STRETCHED: u32 = 2;

/// One instance's bytes: quad, dest and source (four 32-bit fields each),
/// origin (two) and mode (four).
pub const INSTANCE_STRIDE: usize = 72;

/// What a recording that named art the atlas does not hold says.
pub const MISSING_ART: &str = "named art that is not resident";

/// The widest a sample table may be: the device's guaranteed texture size.
const TABLE_LIMIT: u32 = 8192;

/// Where each shape and glyph of one `HudArt` sits in the atlas, and the
/// atlas's texels.
pub struct AtlasLayout {
    pub width: u32,
    pub height: u32,
    pub texels: Vec<u16>,
    /// By the shape's address in the `HudArt` it was built from: every shape
    /// reaches the pen as a reference into that map, so its address names it
    /// for as long as the art lives.
    shapes: HashMap<usize, [u32; 4]>,
    /// By character code; `None` for a glyph with no width.
    glyphs: Vec<Option<[u32; 4]>>,
    /// Which art this was built from, to tell a new variant from the same one.
    key: ArtKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArtKey {
    address: usize,
    resolution: usize,
    shapes: usize,
    font_height: u32,
}

impl ArtKey {
    fn of(art: &HudArt) -> Self {
        Self {
            address: std::ptr::from_ref(art) as usize,
            resolution: art.resolution,
            shapes: art.shapes.len(),
            font_height: art.font.height,
        }
    }
}

fn shape_address(shape: &Shape) -> usize {
    std::ptr::from_ref(shape) as usize
}

impl AtlasLayout {
    /// Shelf-pack every shape and glyph, tallest first, one texel apart.
    #[must_use]
    pub fn build(art: &HudArt) -> Self {
        enum Item<'a> {
            Shape(&'a Shape),
            Glyph(usize, u32, &'a [bool]),
        }
        let mut items: Vec<(u32, u32, Item<'_>)> = Vec::new();
        for shape in art.shapes.values() {
            let (w, h) = (shape.frame.width, shape.frame.height);
            if w > 0 && h > 0 {
                items.push((w, h, Item::Shape(shape)));
            }
        }
        let font: &HudFont = &art.font;
        for (code, (width, ink)) in font.glyphs.iter().enumerate() {
            if *width > 0 && font.height > 0 {
                items.push((*width, font.height, Item::Glyph(code, *width, ink)));
            }
        }
        // Tallest first, then widest, then a stable order so two builds of the
        // same art agree.
        items.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        let widest = items.iter().map(|i| i.0).max().unwrap_or(1);
        let mut width = 1024.max(widest + 1).next_power_of_two();
        let place = |width: u32| {
            let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
            let mut spots = Vec::with_capacity(items.len());
            for (w, h, _) in &items {
                if x + w > width {
                    y += shelf + 1;
                    x = 0;
                    shelf = 0;
                }
                spots.push((x, y));
                x += w + 1;
                shelf = shelf.max(*h);
            }
            (spots, y + shelf)
        };
        let (mut spots, mut height) = place(width);
        while height > TABLE_LIMIT && width < TABLE_LIMIT {
            width *= 2;
            (spots, height) = place(width);
        }
        let height = height.max(1);
        let mut texels = vec![TRANSPARENT; (width * height) as usize];
        let mut shapes = HashMap::new();
        let mut glyphs = vec![None; font.glyphs.len()];
        for ((w, h, item), (x, y)) in items.iter().zip(spots) {
            let rect = [x, y, *w, *h];
            match item {
                Item::Shape(shape) => {
                    for row in 0..*h {
                        for column in 0..*w {
                            if let Some(index) = shape.frame.pixel(column, row) {
                                texels[((y + row) * width + x + column) as usize] =
                                    u16::from(index);
                            }
                        }
                    }
                    shapes.insert(shape_address(shape), rect);
                }
                Item::Glyph(code, glyph_width, ink) => {
                    for row in 0..*h {
                        for column in 0..*glyph_width {
                            if ink[(row * glyph_width + column) as usize] {
                                texels[((y + row) * width + x + column) as usize] = 0;
                            }
                        }
                    }
                    glyphs[*code] = Some(rect);
                }
            }
        }
        Self {
            width,
            height,
            texels,
            shapes,
            glyphs,
            key: ArtKey::of(art),
        }
    }
}

/// The HUD recorded for one frame: instances and the sample table they read.
pub struct HudRecorder<'a> {
    layout: &'a AtlasLayout,
    frame: (u32, u32),
    instances: Vec<u8>,
    /// The distinct art scales, bit for bit, in first-use order: the table's
    /// rows.
    scales: Vec<f32>,
    /// How wide the table must be for every magnified instance's offsets.
    table_width: u32,
    /// Primitives whose art is not in the atlas, and so were not drawn.
    pub missing: usize,
}

impl<'a> HudRecorder<'a> {
    #[must_use]
    pub fn new(layout: &'a AtlasLayout, frame: (u32, u32)) -> Self {
        Self {
            layout,
            frame,
            instances: Vec::new(),
            scales: Vec::new(),
            table_width: 1,
            missing: 0,
        }
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.instances.len() / INSTANCE_STRIDE
    }

    /// `rect` narrowed to `clip` and the frame, or `None` if nothing is left.
    fn quad(&self, rect: Rect, clip: Option<Rect>) -> Option<[i32; 4]> {
        let mut left = i64::from(rect.x);
        let mut top = i64::from(rect.y);
        let mut right = left + i64::from(rect.width.max(0));
        let mut bottom = top + i64::from(rect.height.max(0));
        if let Some(clip) = clip {
            left = left.max(i64::from(clip.x));
            top = top.max(i64::from(clip.y));
            right = right.min(i64::from(clip.x) + i64::from(clip.width));
            bottom = bottom.min(i64::from(clip.y) + i64::from(clip.height));
        }
        let (left, top) = (left.max(0), top.max(0));
        let right = right.min(i64::from(self.frame.0));
        let bottom = bottom.min(i64::from(self.frame.1));
        (left < right && top < bottom).then(|| {
            [
                left as i32,
                top as i32,
                (right - left) as i32,
                (bottom - top) as i32,
            ]
        })
    }

    fn row_of(&mut self, scale: f32) -> u32 {
        let bits = scale.to_bits();
        if let Some(row) = self.scales.iter().position(|s| s.to_bits() == bits) {
            return row as u32;
        }
        self.scales.push(scale);
        (self.scales.len() - 1) as u32
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        quad: [i32; 4],
        dest: Rect,
        source: [u32; 4],
        origin: (i32, i32),
        kind: u32,
        tint: u32,
        row: u32,
    ) {
        let out = &mut self.instances;
        for value in quad
            .into_iter()
            .chain([dest.x, dest.y, dest.width, dest.height])
        {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in source {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&origin.0.to_le_bytes());
        out.extend_from_slice(&origin.1.to_le_bytes());
        for value in [kind, tint, row, 0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }

    /// Widen the table to cover a magnified instance: every offset it draws,
    /// or as far as the first offset whose sample already reaches the art's
    /// last texel, past which the shader's clamp gives the same answer.
    fn cover(&mut self, quad: [i32; 4], origin: (i32, i32), source: [u32; 4], scale: f32) {
        for (far, origin, length) in [
            (quad[0] + quad[2] - 1, origin.0, source[2]),
            (quad[1] + quad[3] - 1, origin.1, source[3]),
        ] {
            let offset = far - origin;
            if offset < 0 {
                continue;
            }
            let saturates = ((length.saturating_sub(1)) as f32 * scale).ceil() as i64 + 1;
            let needed = i64::from(offset).min(saturates.max(0)) + 1;
            self.table_width = self
                .table_width
                .max(needed.clamp(1, i64::from(TABLE_LIMIT)) as u32);
        }
    }

    /// The sample table: `sample(offset, scale)` before its clamp, row per
    /// scale, as little-endian `u32`s.
    fn table(&self) -> (u32, u32, Vec<u8>) {
        let rows = self.scales.len().max(1) as u32;
        let width = self.table_width;
        let mut bytes = Vec::with_capacity((width * rows * 4) as usize);
        for row in 0..rows as usize {
            let scale = self.scales.get(row).copied().unwrap_or(1.0);
            for offset in 0..width as i32 {
                let at = sample(offset, scale, i32::MAX).max(0) as u32;
                bytes.extend_from_slice(&at.to_le_bytes());
            }
        }
        (width, rows, bytes)
    }
}

impl HudCanvas for HudRecorder<'_> {
    fn span(&mut self, rect: Rect, index: u8, clip: Option<Rect>) {
        if let Some(quad) = self.quad(rect, clip) {
            self.push(quad, rect, [0; 4], (0, 0), KIND_SPAN, u32::from(index), 0);
        }
    }

    fn shape(
        &mut self,
        shape: &Shape,
        dest: Rect,
        placement: Placement,
        tint: Option<u8>,
        clip: Option<Rect>,
    ) {
        let Some(quad) = self.quad(dest, clip) else {
            return;
        };
        let Some(&source) = self.layout.shapes.get(&shape_address(shape)) else {
            self.missing += 1;
            return;
        };
        let tint = tint.map_or(NO_TINT, u32::from);
        match placement {
            Placement::Magnified { origin, scale } => {
                let row = self.row_of(scale);
                self.cover(quad, origin, source, scale);
                self.push(quad, dest, source, origin, KIND_MAGNIFIED, tint, row);
            }
            Placement::Stretched => {
                self.push(quad, dest, source, (0, 0), KIND_STRETCHED, tint, 0);
            }
        }
    }

    fn glyph(
        &mut self,
        _font: &HudFont,
        byte: u8,
        dest: Rect,
        scale: f32,
        index: u8,
        clip: Option<Rect>,
    ) {
        let Some(quad) = self.quad(dest, clip) else {
            return;
        };
        let Some(Some(source)) = self.layout.glyphs.get(usize::from(byte)).copied() else {
            // A glyph with no width draws nothing on the CPU either.
            return;
        };
        let origin = (dest.x, dest.y);
        let row = self.row_of(scale);
        self.cover(quad, origin, source, scale);
        self.push(
            quad,
            dest,
            source,
            origin,
            KIND_MAGNIFIED,
            u32::from(index),
            row,
        );
    }
}

/// The device's HUD state: the pipeline, the resident art, the colours, the
/// sample table and the instance buffer.
pub struct HudGpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    atlas: Option<(AtlasLayout, wgpu::Texture)>,
    palette: wgpu::Texture,
    colours: Option<[[u8; 3]; 256]>,
    samples: wgpu::Texture,
    /// The table last uploaded, to skip an unchanged one.
    samples_held: Vec<u8>,
    samples_size: (u32, u32),
    instances: wgpu::Buffer,
    bindings: Option<wgpu::BindGroup>,
}

impl HudGpu {
    fn new(gpu: &Gpu) -> Result<Self, String> {
        let device = &gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1, wgpu::TextureSampleType::Uint),
                texture_entry(2, wgpu::TextureSampleType::Float { filterable: false }),
                texture_entry(3, wgpu::TextureSampleType::Uint),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Sint32x4,
            1 => Sint32x4,
            2 => Uint32x4,
            3 => Sint32x2,
            4 => Uint32x4,
        ];
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("hud"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_hud"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_STRIDE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_hud"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud frame"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let palette = Self::texture(gpu, "hud palette", 256, 1, wgpu::TextureFormat::Rgba8Unorm);
        let samples = Self::texture(gpu, "hud samples", 1, 1, wgpu::TextureFormat::R32Uint);
        let instances = Self::instance_buffer(gpu, 4096);
        if let Some(error) = block_on(device.pop_error_scope()) {
            return Err(format!("the HUD pipeline was refused: {error}"));
        }
        Ok(Self {
            pipeline,
            layout,
            frame,
            atlas: None,
            palette,
            colours: None,
            samples,
            samples_held: Vec::new(),
            samples_size: (1, 1),
            instances,
            bindings: None,
        })
    }

    fn texture(
        gpu: &Gpu,
        label: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn instance_buffer(gpu: &Gpu, instances: usize) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud instances"),
            size: (instances * INSTANCE_STRIDE) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn write(gpu: &Gpu, texture: &wgpu::Texture, width: u32, height: u32, bytes: &[u8]) {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes.len() as u32 / height),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn upload_art(&mut self, gpu: &Gpu, art: &HudArt) {
        if self
            .atlas
            .as_ref()
            .is_some_and(|(layout, _)| layout.key == ArtKey::of(art))
        {
            return;
        }
        let layout = AtlasLayout::build(art);
        let bytes: Vec<u8> = layout.texels.iter().flat_map(|t| t.to_le_bytes()).collect();
        let texture = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("hud atlas"),
                size: wgpu::Extent3d {
                    width: layout.width,
                    height: layout.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R16Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &bytes,
        );
        self.atlas = Some((layout, texture));
        self.bindings = None;
    }
}

impl Hardware {
    /// Make a HUD art variant resident for [`Hardware::record_hud`]. Cheap
    /// when the same art is already resident.
    pub fn upload_hud_art(&mut self, art: &HudArt) -> Result<(), String> {
        if self.hud.is_none() {
            self.hud = Some(HudGpu::new(&self.gpu)?);
        }
        if let Some(hud) = &mut self.hud {
            hud.upload_art(&self.gpu, art);
        }
        Ok(())
    }

    /// Forget the resident art, so the next upload builds the atlas again.
    ///
    /// For the one case the art's key cannot see: a new `HudArt` allocated
    /// where a dropped one was, with the same variant and counts. Its shapes
    /// live at new addresses, so a recording finds them missing, and the
    /// device's `draw_hud` rebuilds and records once more.
    pub fn forget_hud_art(&mut self) {
        if let Some(hud) = &mut self.hud {
            hud.atlas = None;
            hud.bindings = None;
        }
    }

    /// **The HUD drawn straight into the frame**, after the boundary, in
    /// `colours`: `record` draws through the canvas it is handed, and what it
    /// recorded is drawn in one call. Returns how many instances were drawn.
    ///
    /// The art the recording draws must be the art last handed to
    /// [`Hardware::upload_hud_art`]; a shape from any other is counted as
    /// missing and not drawn, and a missing shape is an error.
    pub fn record_hud(
        &mut self,
        colours: &[[u8; 3]; 256],
        record: impl FnOnce(&mut dyn HudCanvas),
    ) -> Result<usize, String> {
        if !self.begun {
            return Err("the HUD came with no frame begun".into());
        }
        let size = (self.width, self.height);
        let Some(hud) = &mut self.hud else {
            return Err("no HUD art is resident".into());
        };
        let Some((layout, _)) = &hud.atlas else {
            return Err("no HUD art is resident".into());
        };
        let mut recorder = HudRecorder::new(layout, size);
        record(&mut recorder);
        if recorder.missing > 0 {
            return Err(format!("{} HUD primitives {MISSING_ART}", recorder.missing));
        }
        let count = recorder.count();
        let (table_width, table_rows, table) = recorder.table();
        let instances = std::mem::take(&mut recorder.instances);
        let gpu = &self.gpu;

        if hud.colours.as_ref() != Some(colours) {
            let bytes: Vec<u8> = colours
                .iter()
                .flat_map(|[r, g, b]| [*r, *g, *b, 255])
                .collect();
            HudGpu::write(gpu, &hud.palette, 256, 1, &bytes);
            hud.colours = Some(*colours);
        }
        if (table_width, table_rows) != hud.samples_size {
            hud.samples = HudGpu::texture(
                gpu,
                "hud samples",
                table_width,
                table_rows,
                wgpu::TextureFormat::R32Uint,
            );
            hud.samples_size = (table_width, table_rows);
            hud.samples_held.clear();
            hud.bindings = None;
        }
        if hud.samples_held != table {
            HudGpu::write(gpu, &hud.samples, table_width, table_rows, &table);
            hud.samples_held = table;
        }
        let mut uniform = Vec::with_capacity(16);
        uniform.extend_from_slice(&(size.0 as f32).to_le_bytes());
        uniform.extend_from_slice(&(size.1 as f32).to_le_bytes());
        uniform.extend_from_slice(&(table_width as i32).to_le_bytes());
        uniform.extend_from_slice(&0i32.to_le_bytes());
        gpu.queue.write_buffer(&hud.frame, 0, &uniform);
        if count == 0 {
            return Ok(0);
        }
        if hud.instances.size() < instances.len() as u64 {
            hud.instances = HudGpu::instance_buffer(gpu, count.next_power_of_two());
        }
        gpu.queue.write_buffer(&hud.instances, 0, &instances);
        let Some((_, atlas)) = &hud.atlas else {
            return Err("no HUD art is resident".into());
        };
        let bindings = hud.bindings.get_or_insert_with(|| {
            let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hud"),
                layout: &hud.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: hud.frame.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view(atlas)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&view(&hud.palette)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&view(&hud.samples)),
                    },
                ],
            })
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hud") });
        gpu.timer.open(&mut encoder, super::gpu_timer::Part::Hud);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[self.frames.current],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "hud record_hud pass");
            pass.set_pipeline(&hud.pipeline);
            pass.set_bind_group(0, &*bindings, &[]);
            pass.set_vertex_buffer(0, hud.instances.slice(..instances.len() as u64));
            pass.draw(0..6, 0..count as u32);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
        self.passes += 1;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_assets::hud_art::hud_colours;
    use mercs_formats::palette::Palette;
    use mercs_formats::prj_directory;
    use mercs_render::device::Device;
    use mercs_render::hud_cases::{self, Entry};
    use mercs_render::hud_original::{self, HudArtRef};
    use mercs_render::raster::Framebuffer;

    /// What both frames are cleared to before either backend draws: a colour
    /// no HUD palette entry is, so a texel one backend wrote and the other did
    /// not shows as a difference. Opaque, because the device's clear is and
    /// every HUD texel is.
    const KEY: [u8; 4] = [9, 18, 27, 255];

    fn palettes(bytes: &[u8]) -> Vec<(String, [[u8; 3]; 256])> {
        let group = prj_directory::parse_group(bytes, "PAL").expect("PAL group should parse");
        let table = |index: usize| {
            let entry = &group.resources[index];
            let content = prj_directory::resource_content(bytes, entry).expect("palette content");
            hud_colours(&Palette::from_6bit_bytes(
                content.try_into().expect("768 bytes"),
            ))
        };
        let first = table(0);
        let last = table(group.resources.len() - 1);
        let flash = first.map(|[r, g, b]| {
            let toward = |c: u8| c + ((255 - u16::from(c)) * 3 / 5) as u8;
            [toward(r), toward(g), toward(b)]
        });
        vec![
            ("pal-first".into(), first),
            ("pal-last".into(), last),
            ("flash".into(), flash),
        ]
    }

    /// **The GPU backend against the CPU one, pixel for pixel**, across every
    /// case of `hud_cases` at every run and palette: stage 2's gate.
    ///
    /// ```text
    /// MERCS_PRJ=".../MW2.PRJ" [MERCS_HUD_PARITY_OUT=<scratch directory>] \
    ///   cargo test --release -p mercs-client --bin mercs-client hud_gpu_parity -- --ignored --nocapture
    /// ```
    ///
    /// With `MERCS_HUD_PARITY_OUT` set, the first differing layers are written
    /// there as the CPU's picture, the device's, and a mask of the difference.
    #[test]
    #[ignore = "needs an original MW2.PRJ and a GPU adapter; set MERCS_PRJ"]
    fn hud_gpu_parity() {
        let Ok(path) = std::env::var("MERCS_PRJ") else {
            eprintln!("MERCS_PRJ is not set; skipping");
            return;
        };
        let bytes = std::fs::read(&path).expect("MERCS_PRJ readable");
        let palettes = palettes(&bytes);
        let out = std::env::var_os("MERCS_HUD_PARITY_OUT").map(std::path::PathBuf::from);
        let (mut layers, mut differing, mut written) = (0usize, Vec::new(), 0usize);
        let mut most_instances = (0usize, String::new());
        let mut instance_counts = Vec::new();
        for (width, height, scale, every_palette) in hud_cases::RUNS {
            let mut device = Hardware::headless(width, height).expect("a GPU adapter");
            let art = HudArt::load(&bytes, width, height).expect("HUD art");
            device.upload_hud_art(&art).expect("HUD art resident");
            let chosen = if every_palette {
                &palettes[..]
            } else {
                &palettes[..1]
            };
            let cases = hud_cases::cases(width, height);
            for (palette_name, colours) in chosen {
                let art_ref = HudArtRef {
                    art: &art,
                    colours,
                    scale,
                };
                for case in &cases {
                    let mut cpu = Framebuffer::new(width, height);
                    cpu.colour.fill(KEY);
                    match case.entry {
                        Entry::Hud => hud_original::draw(&mut cpu, &case.state, &art_ref),
                        Entry::MapOverlay => {
                            hud_original::draw_map_overlay(&mut cpu, &case.state, &art_ref);
                        }
                    }
                    assert_eq!(device.begin_frame(KEY), Ok(true));
                    device.frame_boundary();
                    let drawn = device
                        .record_hud(colours, |canvas| match case.entry {
                            Entry::Hud => hud_original::draw_on(
                                canvas,
                                (width, height),
                                &case.state,
                                &art_ref,
                            ),
                            Entry::MapOverlay => hud_original::draw_map_overlay_on(
                                canvas,
                                (width, height),
                                &case.state,
                                &art_ref,
                            ),
                        })
                        .expect("the HUD drawn by the device");
                    let gpu = device.read_back().expect("a read-back");
                    layers += 1;
                    let key = format!(
                        "{width}x{height}/{}/{palette_name}/{}",
                        scale.map_or("rule".to_owned(), |s| format!("x{s}")),
                        case.name
                    );
                    if drawn > most_instances.0 {
                        most_instances = (drawn, key.clone());
                    }
                    instance_counts.push(drawn);
                    let wrong: Vec<usize> = cpu
                        .colour
                        .iter()
                        .zip(&gpu.colour)
                        .enumerate()
                        .filter(|(_, (a, b))| a != b)
                        .map(|(i, _)| i)
                        .collect();
                    if wrong.is_empty() {
                        continue;
                    }
                    let first = wrong[0];
                    let at = (first % width as usize, first / width as usize);
                    differing.push(format!(
                        "{key}: {} pixels, first at {at:?}: cpu {:?} gpu {:?}",
                        wrong.len(),
                        cpu.colour[first],
                        gpu.colour[first]
                    ));
                    if let Some(out) = &out
                        && written < 12
                    {
                        std::fs::create_dir_all(out).expect("parity output directory");
                        let name = key.replace('/', "__");
                        let mut mask = vec![[0u8, 0, 0, 255]; cpu.colour.len()];
                        for &i in &wrong {
                            mask[i] = [255, 0, 255, 255];
                        }
                        for (suffix, colour) in
                            [("cpu", &cpu.colour), ("gpu", &gpu.colour), ("diff", &mask)]
                        {
                            let png = mercs_render::png::encode_rgba(width, height, colour);
                            std::fs::write(out.join(format!("{name}-{suffix}.png")), png)
                                .expect("PNG writable");
                        }
                        written += 1;
                    }
                }
            }
        }
        instance_counts.sort_unstable();
        println!(
            "hud gpu parity: {layers} layers, {} differ; instances a layer: median {}, most {} ({})",
            differing.len(),
            instance_counts[instance_counts.len() / 2],
            most_instances.0,
            most_instances.1
        );
        assert!(
            differing.is_empty(),
            "the device's HUD differs from the CPU's:\n{}",
            differing.join("\n")
        );
    }
}
