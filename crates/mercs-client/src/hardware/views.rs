//! **A frame's views on the device** (stream F's F5; `crate::views`).
//!
//! A frame drawn for several views draws each into its own rectangle of
//! the device's frame (`compose_world_views`). [`Hardware::copy_view`]
//! hands one rectangle of the finished frame to a texture of the caller's
//! on the same device: a headset's swapchain image, one eye a layer (V3,
//! `vr_frames`). The frame's bytes are the picture as displayed, so a
//! swapchain in the frame's format or its sRGB twin takes them as they
//! are. [`Hardware::read_frame`] reads a rectangle of the finished frame
//! back, for the check that an eye's image is its rectangle, and
//! [`Hardware::set_present_unpaced`] keeps the window from holding a
//! headset to its monitor's rate.
//!
//! **Why N passes and not `wgpu`'s multiview** is measured here:
//! `multiview_against_two_passes` draws one mesh into two layers through
//! `Features::MULTIVIEW` and through one pass a layer, and times both. See
//! `docs/perf/world-renderer.md`, *F5*.

use mercs_render::overlay::Rect;

use super::Hardware;

impl Hardware {
    /// **Copy one view of the finished frame into `target`**, at `origin`
    /// of its array layer `layer`: the frame's rectangle `rect`, recorded
    /// into `encoder`, which the caller submits. `target` must be a texture
    /// of this device, in the frame's format or its sRGB twin, with
    /// `COPY_DST`, and large enough; `rect` within the frame. An `Err` is
    /// why, and nothing is recorded.
    pub fn copy_view(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        rect: Rect,
        target: &wgpu::Texture,
        origin: [u32; 2],
        layer: u32,
    ) -> Result<(), String> {
        if rect.x < 0
            || rect.y < 0
            || rect.width <= 0
            || rect.height <= 0
            || (rect.x + rect.width) as u32 > self.width
            || (rect.y + rect.height) as u32 > self.height
        {
            return Err(format!(
                "the view {rect:?} is not within the {}x{} frame",
                self.width, self.height
            ));
        }
        let format = target.format();
        if format.remove_srgb_suffix() != super::FRAME_FORMAT.remove_srgb_suffix() {
            return Err(format!(
                "the target is {format:?}, and the frame {:?}",
                super::FRAME_FORMAT
            ));
        }
        if !target.usage().contains(wgpu::TextureUsages::COPY_DST) {
            return Err("the target cannot be copied into".to_owned());
        }
        let (w, h) = (rect.width as u32, rect.height as u32);
        if origin[0] + w > target.width() || origin[1] + h > target.height() {
            return Err(format!(
                "a {w}x{h} view at {origin:?} does not fit the {}x{} target",
                target.width(),
                target.height()
            ));
        }
        if layer >= target.depth_or_array_layers() {
            return Err(format!(
                "the target has {} layers, and the view is for layer {layer}",
                target.depth_or_array_layers()
            ));
        }
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[self.frames.current],
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: rect.x as u32,
                    y: rect.y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: origin[0],
                    y: origin[1],
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    /// The device this frame is drawn on, for a caller's own textures and
    /// encoders (a headset's swapchain images, V3).
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn gpu_device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    /// Its queue.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn gpu_queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// **A rectangle of the finished frame, read back**: RGBA8 rows, top
    /// first, packed. Windowed or headless; it waits for the device. For a
    /// check, not a frame's work.
    pub fn read_frame(&mut self, rect: Rect) -> Result<Vec<u8>, String> {
        if rect.x < 0
            || rect.y < 0
            || rect.width <= 0
            || rect.height <= 0
            || (rect.x + rect.width) as u32 > self.width
            || (rect.y + rect.height) as u32 > self.height
        {
            return Err(format!(
                "{rect:?} is not within the {}x{} frame",
                self.width, self.height
            ));
        }
        let (w, h) = (rect.width as u32, rect.height as u32);
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame read"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame read"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[self.frames.current],
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: rect.x as u32,
                    y: rect.y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.gpu.queue.submit([encoder.finish()]);
        // Bounded, as every wait on the GPU is (H1).
        super::gpu_wait::map_read(&self.gpu.device, buffer.slice(..), "reading a view back")?;
        let packed = {
            let bytes = buffer.slice(..).get_mapped_range();
            bytes
                .chunks_exact(row as usize)
                .flat_map(|r| &r[..w as usize * 4])
                .copied()
                .collect()
        };
        buffer.unmap();
        Ok(packed)
    }

    /// **The window's present no longer waits for its monitor** while
    /// `unpaced`, and waits as its setting says again once not: a VR
    /// session's frames are paced by the runtime, and a window presenting in
    /// step with a 60 Hz monitor would hold a 90 Hz headset to 60 (V3).
    /// Whether the surface's mode changed. Headless, nothing.
    pub fn set_present_unpaced(&mut self, unpaced: bool) -> bool {
        let super::Target::Surface {
            surface, config, ..
        } = &mut self.target
        else {
            return false;
        };
        let mode = if unpaced {
            wgpu::PresentMode::AutoNoVsync
        } else {
            super::present_mode()
        };
        if config.present_mode == mode {
            return false;
        }
        config.present_mode = mode;
        surface.configure(&self.gpu.device, config);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::device::{
        DepthPolicy, Device, DeviceVertex, Mode, Submission, VertexShading, Viewport,
    };
    use mercs_render::raster::DrawStats;

    /// **A GPU test that hangs is aborted** after two minutes rather than
    /// left holding the GPU (`hardware::world`'s tests).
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

    /// A flat-coloured quad over a viewport's whole rectangle.
    fn fill(device: &mut Hardware, rect: Rect, colour: [u8; 4]) {
        device.begin_viewport(Viewport {
            rect,
            depth_range: (0.0, 1.0),
            clear_depth: false,
            coarse_step: 1,
        });
        let (w, h) = (rect.width as f32, rect.height as f32);
        let at = |x: f32, y: f32| DeviceVertex {
            x,
            y,
            depth: 0.5,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour,
            fog: 255,
            u: 0.0,
            v: 0.0,
        };
        device.submit(
            Submission {
                mode: Mode::Flat,
                texture: None,
                depth: DepthPolicy::FACE,
                shading: VertexShading::Flat,
                vertices: &[at(0.0, 0.0), at(0.0, h), at(w, h), at(w, 0.0)],
            },
            &mut DrawStats::default(),
        );
        device.frame_boundary();
    }

    /// **Each view's rectangle reaches a swapchain-like texture whole**:
    /// two views side by side, each copied into an sRGB texture of its own
    /// size, read back as the frame's rectangle; a target of another format,
    /// or a rectangle off the frame, is refused.
    #[test]
    fn each_view_copies_into_a_target_of_its_own() {
        let _watchdog = watchdog("each_view_copies_into_a_target_of_its_own");
        let Ok(mut device) = Hardware::headless(64, 32) else {
            eprintln!("no hardware device; skipped");
            return;
        };
        assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
        let [left, right] = crate::views::side_by_side(32, 32);
        fill(&mut device, left, [200, 40, 10, 255]);
        fill(&mut device, right, [10, 90, 230, 255]);
        let frame = device.read_back().expect("the frame reads back");
        let target = |format| {
            device
                .gpu_device()
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("eye"),
                    size: wgpu::Extent3d {
                        width: 32,
                        height: 32,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
        };
        let eyes = [
            target(wgpu::TextureFormat::Rgba8UnormSrgb),
            target(wgpu::TextureFormat::Rgba8UnormSrgb),
        ];
        let mut encoder = device
            .gpu_device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        for (rect, eye) in [left, right].into_iter().zip(&eyes) {
            device
                .copy_view(&mut encoder, rect, eye, [0, 0], 0)
                .expect("the view copies");
        }
        let other = target(wgpu::TextureFormat::Bgra8Unorm);
        assert!(
            device
                .copy_view(&mut encoder, left, &other, [0, 0], 0)
                .is_err()
        );
        assert!(
            device
                .copy_view(&mut encoder, Rect::new(40, 0, 32, 32), &eyes[0], [0, 0], 0)
                .is_err()
        );
        // A layer the target has not.
        assert!(
            device
                .copy_view(&mut encoder, left, &eyes[0], [0, 0], 1)
                .is_err()
        );
        // Read each eye back.
        let readback = device.gpu_device().create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 2 * 256 * 32,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for (k, eye) in eyes.iter().enumerate() {
            encoder.copy_texture_to_buffer(
                eye.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: (k * 256 * 32) as u64,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(32),
                    },
                },
                wgpu::Extent3d {
                    width: 32,
                    height: 32,
                    depth_or_array_layers: 1,
                },
            );
        }
        device.gpu_queue().submit([encoder.finish()]);
        super::super::gpu_wait::map_read(
            device.gpu_device(),
            readback.slice(..),
            "reading the eyes back",
        )
        .expect("the read-back maps");
        let data = readback.slice(..).get_mapped_range();
        for (k, rect) in [left, right].iter().enumerate() {
            for y in 0..32 {
                for x in 0..32 {
                    let at = k * 256 * 32 + y * 256 + x * 4;
                    let expected = frame.colour[y * 64 + rect.x as usize + x];
                    assert_eq!(&data[at..at + 4], &expected[..], "eye {k} at {x},{y}");
                }
            }
        }
        // The two eyes are their own colours, the control that the copy
        // took each one's rectangle.
        assert_ne!(frame.colour[0], frame.colour[63]);
    }

    #[cfg(feature = "instruments")]
    /// The micro-benchmark's mesh: a grid of `cells x cells` quads over a
    /// unit square at depth `-2`, each quad two triangles.
    fn grid(cells: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let side = cells + 1;
        let mut positions = Vec::with_capacity((side * side) as usize);
        for j in 0..side {
            for i in 0..side {
                let (u, v) = (i as f32 / cells as f32, j as f32 / cells as f32);
                // A gentle wave, so the triangles are not all coplanar.
                let z = -2.0 - 0.05 * ((u * 31.0).sin() * (v * 17.0).cos());
                positions.push([u * 2.0 - 1.0, v * 2.0 - 1.0, z]);
            }
        }
        let mut indices = Vec::with_capacity((cells * cells * 6) as usize);
        for j in 0..cells {
            for i in 0..cells {
                let a = j * side + i;
                let (b, c, d) = (a + 1, a + side, a + side + 1);
                indices.extend([a, b, d, a, d, c]);
            }
        }
        (positions, indices)
    }

    #[cfg(feature = "instruments")]
    const BENCH_SHADER: &str = r"
struct Views { m: array<mat4x4<f32>, 2> }
@group(0) @binding(0) var<uniform> views: Views;

struct Out {
    @builtin(position) at: vec4<f32>,
    @location(0) shade: vec3<f32>,
}

// A little of the interior's vertex work: a placement, a turn of the
// normal, a projection.
fn place(p: vec3<f32>, m: mat4x4<f32>) -> Out {
    var out: Out;
    let turned = vec3<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8, p.z);
    out.at = m * vec4<f32>(turned, 1.0);
    out.shade = normalize(vec3<f32>(turned.xy, 1.0)) * 0.5 + 0.5;
    return out;
}

@vertex
fn vs_multi(@location(0) p: vec3<f32>, @builtin(view_index) view: i32) -> Out {
    return place(p, views.m[view]);
}

@vertex
fn vs_single(@location(0) p: vec3<f32>, @builtin(instance_index) view: u32) -> Out {
    return place(p, views.m[view]);
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(in.shade, 1.0);
}
";

    /// **Multiview against one pass a view, on this card** (F5's choice):
    /// one mesh into a two-layer target at a headset's per-eye size,
    /// 2016x2240, drawn once through `Features::MULTIVIEW` and once as two
    /// passes, one a layer, as F5 draws its views; GPU time from timestamps,
    /// the median of 40 frames each after 5 to warm, alternated. A mesh of a
    /// small and a large triangle count: multiview can save only the vertex
    /// work, so the large mesh is where it would show. `--ignored
    /// --nocapture`; it prints, and asserts only that both draw.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a GPU micro-benchmark: run alone with --nocapture"]
    fn multiview_against_two_passes() {
        let _watchdog = watchdog("multiview_against_two_passes");
        let instance = super::super::instance();
        let Ok((adapter, _)) = super::super::request_adapter(&instance, None) else {
            eprintln!("no adapter; skipped");
            return;
        };
        let info = adapter.get_info();
        let features = adapter.features();
        println!(
            "multiview: {} ({:?}), MULTIVIEW {}, TIMESTAMP_QUERY {}",
            info.name,
            info.backend,
            features.contains(wgpu::Features::MULTIVIEW),
            features.contains(wgpu::Features::TIMESTAMP_QUERY)
        );
        let wanted = wgpu::Features::MULTIVIEW | wgpu::Features::TIMESTAMP_QUERY;
        if !features.contains(wanted) {
            println!("multiview: not offered; nothing to measure");
            return;
        }
        let (device, queue) =
            super::super::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("multiview bench"),
                required_features: wanted,
                ..wgpu::DeviceDescriptor::default()
            }))
            .expect("a device with multiview");
        let (width, height) = (2016, 2240);
        let layers = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 2,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let colour = layers(
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let depth = layers(
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let view_of = |texture: &wgpu::Texture, first: u32, count: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(if count == 1 {
                    wgpu::TextureViewDimension::D2
                } else {
                    wgpu::TextureViewDimension::D2Array
                }),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..wgpu::TextureViewDescriptor::default()
            })
        };
        let both = (view_of(&colour, 0, 2), view_of(&depth, 0, 2));
        let each = [
            (view_of(&colour, 0, 1), view_of(&depth, 0, 1)),
            (view_of(&colour, 1, 1), view_of(&depth, 1, 1)),
        ];
        // Two eyes 64 mm apart about the mesh, off axis.
        let eye = |side: f32| {
            let t = crate::views::Tangents {
                left: -1.0 - 0.1 * side,
                right: 1.0 - 0.1 * side,
                down: -1.1,
                up: 1.1,
            };
            let projection = crate::views::off_axis(t, 0.1, 100.0);
            let shift = mercs_render::math::Mat4([
                1.0,
                0.0,
                0.0,
                -0.032 * side,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
            ]);
            let m = projection.multiply(shift).0;
            // Column-major for WGSL.
            (0..16).map(move |i| m[(i % 4) * 4 + i / 4])
        };
        let matrices: Vec<f32> = eye(-1.0).chain(eye(1.0)).collect();
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bytes: Vec<u8> = matrices.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&uniforms, 0, &bytes);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("multiview bench"),
            source: wgpu::ShaderSource::Wgsl(BENCH_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry: &str, multiview: Option<std::num::NonZeroU32>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: 12,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                    }],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                }),
                multiview,
                cache: None,
            })
        };
        let multi = pipeline("vs_multi", std::num::NonZeroU32::new(2));
        let single = pipeline("vs_single", None);
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 4,
        });
        let resolved = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let period = f64::from(queue.get_timestamp_period());
        for cells in [200_u32, 1000] {
            let (positions, indices) = grid(cells);
            let vertices = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (positions.len() * 12) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bytes: Vec<u8> = positions
                .iter()
                .flatten()
                .flat_map(|f| f.to_le_bytes())
                .collect();
            queue.write_buffer(&vertices, 0, &bytes);
            let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (indices.len() * 4) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            queue.write_buffer(&index_buffer, 0, &bytes);
            let count = indices.len() as u32;
            // One frame of one kind; the GPU milliseconds it took.
            let frame = |multiview: bool| -> f64 {
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                let targets: Vec<(&wgpu::TextureView, &wgpu::TextureView, Option<u32>)> =
                    if multiview {
                        vec![(&both.0, &both.1, None)]
                    } else {
                        vec![
                            (&each[0].0, &each[0].1, Some(0)),
                            (&each[1].0, &each[1].1, Some(1)),
                        ]
                    };
                let passes = targets.len() as u32;
                for (k, (colour, depth, view)) in targets.into_iter().enumerate() {
                    let k = k as u32;
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: None,
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: colour,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: depth,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                            query_set: &queries,
                            beginning_of_pass_write_index: Some(2 * k),
                            end_of_pass_write_index: Some(2 * k + 1),
                        }),
                        occlusion_query_set: None,
                    });
                    pass.set_pipeline(if multiview { &multi } else { &single });
                    pass.set_bind_group(0, &group, &[]);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    match view {
                        None => pass.draw_indexed(0..count, 0, 0..1),
                        Some(v) => pass.draw_indexed(0..count, 0, v..v + 1),
                    }
                }
                encoder.resolve_query_set(&queries, 0..2 * passes, &resolved, 0);
                encoder.copy_buffer_to_buffer(&resolved, 0, &read, 0, 32);
                queue.submit([encoder.finish()]);
                super::super::gpu_wait::map_read(&device, read.slice(..), "reading the timestamps")
                    .expect("the timestamps map");
                let ticks: Vec<u64> = read
                    .slice(..)
                    .get_mapped_range()
                    .chunks_exact(8)
                    .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                read.unmap();
                (0..passes as usize)
                    .map(|k| ticks[2 * k + 1].saturating_sub(ticks[2 * k]) as f64 * period * 1e-6)
                    .sum()
            };
            let (mut multi_ms, mut passes_ms) = (Vec::new(), Vec::new());
            for round in 0..45 {
                let (m, p) = (frame(true), frame(false));
                if round >= 5 {
                    multi_ms.push(m);
                    passes_ms.push(p);
                }
            }
            let median = |v: &mut Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let (m, p) = (median(&mut multi_ms), median(&mut passes_ms));
            println!(
                "multiview: {} triangles at {width}x{height} a view: multiview {m:.3} ms, two passes {p:.3} ms ({:+.1}%)",
                count / 3,
                100.0 * (m - p) / p
            );
            assert!(m > 0.0 && p > 0.0, "both kinds draw");
        }
    }
}
