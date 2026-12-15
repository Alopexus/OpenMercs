//! **The title's live backdrop, its GPU half** (`crate::title_scene` is the
//! rest): the sky, the owner's planes, the smoke between them and the
//! sprites, drawn as the frame's first pass, under the shell's screen.
//!
//! One render pass, cleared, straight into the frame texture: the planes
//! are the picture's own gamma-encoded colours and are composited as the
//! still was, premultiplied, so nothing here goes through the rooms' HDR,
//! bloom or display transform.
use super::shell_world::textures::Pixels;
use super::{FRAME_FORMAT, Hardware, Pass, block_on};
use crate::title_scene::{self, Effects, Kind, Parallax, SLOTS, STAGES, Stage};
use std::time::Instant;
use wgpu::util::DeviceExt;

/// Floats per sprite: where and how big, its colour, angle, shape and
/// depth, and four for the shader.
const SPRITE_FLOATS: usize = 16;
/// The globals block, in floats: four `vec4`s and three arrays of eight.
const GLOBAL_FLOATS: usize = 4 * 4 + 3 * 8 * 4;
/// The most planes the globals hold.
const MOST_PLANES: usize = 8;

/// The planes decoded, flag cut and mipped: the slow part, which a thread
/// makes without the device.
pub struct Prepared {
    planes: Vec<(Pixels, [f32; 4], usize, Kind)>,
}

impl Prepared {
    /// Decode and mip every plane. Seconds in a debug build, a few hundred
    /// milliseconds in a release one; call it off the window's thread.
    pub fn make() -> Result<Self, String> {
        let planes = title_scene::load()?;
        Ok(Self {
            planes: planes
                .planes
                .into_iter()
                .map(|p| {
                    let rect = [
                        p.origin[0],
                        p.origin[1],
                        p.image.width() as f32,
                        p.image.height() as f32,
                    ];
                    (Pixels::rgba(&p.image, false), rect, p.slot, p.kind)
                })
                .collect(),
        })
    }
}

struct Resident {
    binding: wgpu::BindGroup,
    slot: usize,
    kind: Kind,
}

/// The backdrop, resident on a device.
pub struct Backdrop {
    sky: wgpu::RenderPipeline,
    plane: wgpu::RenderPipeline,
    smoke: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    grade: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_binding: wgpu::BindGroup,
    planes: Vec<Resident>,
    rects: Vec<[f32; 4]>,
    sprites: wgpu::Buffer,
    capacity: usize,
}

/// One frame of it.
pub struct Frame<'a> {
    /// Seconds on the scene's own clock.
    pub time: f64,
    pub offsets: [[f32; 2]; SLOTS],
    pub effects: &'a Effects,
    /// The effects' strength as they arrive, 0 to 1.
    pub strength: f32,
    /// The still's opacity over the live scene, fading out.
    pub still: f32,
}

const PREMULTIPLIED: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

impl Backdrop {
    /// Make the pipelines and upload the planes.
    pub fn new(h: &Hardware, prepared: Prepared) -> Result<Self, String> {
        let d = &h.gpu.device;
        d.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("title backdrop"),
            source: wgpu::ShaderSource::Wgsl(include_str!("title_backdrop.wgsl").into()),
        });
        let globals_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("title globals"),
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
            ],
        });
        let plane_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("title plane"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let globals = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("title globals"),
            size: (GLOBAL_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let [light_width, light_height] = title_scene::SKY_LIGHT_SIZE;
        let sky_light = d
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("title sky light"),
                    size: wgpu::Extent3d {
                        width: light_width,
                        height: light_height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &title_scene::SKY_LIGHT,
            )
            .create_view(&wgpu::TextureViewDescriptor::default());
        let smooth = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("title sky light"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globals_binding = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("title globals"),
            layout: &globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sky_light),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&smooth),
                },
            ],
        });
        let bare = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("title"),
            bind_group_layouts: &[&globals_layout],
            push_constant_ranges: &[],
        });
        let textured = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("title plane"),
            bind_group_layouts: &[&globals_layout, &plane_layout],
            push_constant_ranges: &[],
        });
        let sprite_attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4
        ];
        let sprite_buffers = [wgpu::VertexBufferLayout {
            array_stride: (SPRITE_FLOATS * 4) as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &sprite_attributes,
        }];
        let make = |label: &str,
                    layout: &wgpu::PipelineLayout,
                    vertex: &str,
                    fragment: &str,
                    buffers: &[wgpu::VertexBufferLayout<'_>],
                    blend: Option<wgpu::BlendState>| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let sky = make("title sky", &bare, "fullscreen", "sky", &[], None);
        let plane = make(
            "title planes",
            &textured,
            "plane_vertex",
            "plane_fragment",
            &[],
            Some(PREMULTIPLIED),
        );
        let smoke = make(
            "title smoke",
            &bare,
            "smoke_vertex",
            "smoke_fragment",
            &[],
            Some(PREMULTIPLIED),
        );
        let sprite = make(
            "title sprites",
            &bare,
            "sprite_vertex",
            "sprite_fragment",
            &sprite_buffers,
            Some(PREMULTIPLIED),
        );
        let grade = make(
            "title grade",
            &bare,
            "fullscreen",
            "grade",
            &[],
            Some(PREMULTIPLIED),
        );

        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("title planes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut planes = Vec::new();
        let mut rects = Vec::new();
        for (pixels, rect, slot, kind) in prepared.planes.iter().take(MOST_PLANES) {
            let view = pixels
                .upload(h, "title plane")
                .create_view(&wgpu::TextureViewDescriptor::default());
            planes.push(Resident {
                binding: d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("title plane"),
                    layout: &plane_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                }),
                slot: *slot,
                kind: *kind,
            });
            rects.push(*rect);
        }
        let capacity = 1024;
        let sprites = Self::sprite_buffer(h, capacity);
        if let Some(error) = block_on(d.pop_error_scope()) {
            return Err(format!("the title backdrop would not build: {error}"));
        }
        Ok(Self {
            sky,
            plane,
            smoke,
            sprite,
            grade,
            globals,
            globals_binding,
            planes,
            rects,
            sprites,
            capacity,
        })
    }

    fn sprite_buffer(h: &Hardware, capacity: usize) -> wgpu::Buffer {
        h.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("title sprites"),
            size: (capacity * SPRITE_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Draw the backdrop as the frame's first pass: it clears the frame
    /// and covers it, and the screen composites over it after the boundary.
    pub fn render(&mut self, h: &mut Hardware, frame: &Frame<'_>) -> Result<(), String> {
        if !h.begun || h.passes != 0 {
            return Err("the title backdrop must be the first pass after begin_frame".into());
        }
        let (width, height) = h.size();
        let view = title_scene::view([width as f32, height as f32]);

        let mut globals = Vec::with_capacity(GLOBAL_FLOATS);
        globals.extend([
            view.scale,
            view.origin[0],
            view.origin[1],
            // An hour's wrap keeps the noise's inputs small enough for f32.
            (frame.time % 3600.0) as f32,
        ]);
        let strike = &frame.effects.strike;
        globals.extend([width as f32, height as f32, frame.strength, strike.strength]);
        globals.extend([
            strike.at[0],
            strike.at[1],
            strike.strength,
            strike.reach.max(1.0),
        ]);
        globals.extend([frame.still, 0.0, 0.0, 0.0]);
        for offset in &frame.offsets {
            globals.extend([offset[0], offset[1], 0.0, 0.0]);
        }
        for i in 0..MOST_PLANES {
            globals.extend(self.rects.get(i).copied().unwrap_or_default());
        }
        for i in 0..MOST_PLANES {
            let (slot, kind) = self
                .planes
                .get(i)
                .map_or((0.0, 0.0), |p| (p.slot as f32, p.kind as u8 as f32));
            globals.extend([slot, kind, 0.0, 0.0]);
        }
        let bytes: Vec<u8> = globals.iter().flat_map(|f| f.to_le_bytes()).collect();
        h.gpu.queue.write_buffer(&self.globals, 0, &bytes);

        // The sprites, stage after stage in one buffer.
        let mut ranges = [(0u32, 0u32); STAGES];
        let mut data = Vec::with_capacity(frame.effects.count() * SPRITE_FLOATS);
        let mut count = 0u32;
        for (stage, range) in ranges.iter_mut().enumerate() {
            let start = count;
            for s in &frame.effects.stages[stage] {
                data.extend([s.at[0], s.at[1], s.size[0], s.size[1]]);
                data.extend(s.colour);
                data.extend([s.angle, s.shape as u8 as f32, s.slot as f32, 0.0]);
                data.extend(s.extra);
                count += 1;
            }
            *range = (start, count);
        }
        if count as usize > self.capacity {
            self.capacity = (count as usize).next_power_of_two();
            self.sprites = Self::sprite_buffer(h, self.capacity);
        }
        if !data.is_empty() {
            let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
            h.gpu.queue.write_buffer(&self.sprites, 0, &bytes);
        }

        let mut encoder = h
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("title backdrop"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("title backdrop"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &h.frames.views[h.frames.current],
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
            pass.set_bind_group(0, &self.globals_binding, &[]);
            pass.set_vertex_buffer(0, self.sprites.slice(..));
            let planes = &self.planes;
            let draw_planes = |pass: &mut wgpu::RenderPass<'_>, slot: usize| {
                pass.set_pipeline(&self.plane);
                for (i, p) in planes.iter().enumerate() {
                    if p.slot == slot && p.kind != Kind::Still {
                        pass.set_bind_group(1, &p.binding, &[]);
                        pass.draw(0..6, i as u32..i as u32 + 1);
                    }
                }
            };
            let draw_smoke = |pass: &mut wgpu::RenderPass<'_>, layer: u32| {
                if frame.strength > 0.0 {
                    pass.set_pipeline(&self.smoke);
                    pass.draw(0..6, layer..layer + 1);
                }
            };
            let draw_sprites = |pass: &mut wgpu::RenderPass<'_>, stage: Stage| {
                let (start, end) = ranges[stage as usize];
                if end > start {
                    pass.set_pipeline(&self.sprite);
                    pass.draw(0..6, start..end);
                }
            };
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            draw_sprites(&mut pass, Stage::Far);
            draw_planes(&mut pass, title_scene::RIGHT_REAR);
            draw_smoke(&mut pass, 0);
            draw_planes(&mut pass, title_scene::CITY);
            draw_smoke(&mut pass, 1);
            draw_planes(&mut pass, title_scene::CLIFF);
            draw_sprites(&mut pass, Stage::Cliff);
            draw_planes(&mut pass, title_scene::MECH);
            draw_sprites(&mut pass, Stage::Mech);
            draw_smoke(&mut pass, 2);
            draw_planes(&mut pass, title_scene::GROUND);
            draw_sprites(&mut pass, Stage::Front);
            draw_smoke(&mut pass, 3);
            pass.set_pipeline(&self.grade);
            pass.draw(0..3, 0..1);
            // The still over it all while it fades, as the egui path drew it.
            if frame.still > 0.0 {
                pass.set_pipeline(&self.plane);
                for (i, p) in planes.iter().enumerate() {
                    if p.kind == Kind::Still {
                        pass.set_bind_group(1, &p.binding, &[]);
                        pass.draw(0..6, i as u32..i as u32 + 1);
                    }
                }
            }
        }
        h.gpu.queue.submit([encoder.finish()]);
        h.passes = 1;
        h.pass = Pass::default();
        Ok(())
    }
}

/// How long the still takes to give way to the live scene, and the effects
/// to arrive.
const STILL_SECONDS: f64 = 1.6;
const ARRIVAL_SECONDS: f64 = 2.5;
/// The instant a scene held still for a picture shows.
const STILL_TIME: f64 = 20.0;

enum Loading {
    Off,
    /// Not asked for yet: the title has not been shown by this shell.
    Idle,
    Decoding(std::thread::JoinHandle<Result<Prepared, String>>),
    Ready(Box<Backdrop>),
    Failed,
}

/// **The backdrop's life on the shell**: decoded on a thread the first time
/// the title is shown (a shell is built again after every mission, load and
/// save, and most never show it), made resident, then drawn under the title
/// with the pointer's parallax and its own clock. The still shows while it
/// decodes and then fades into it. `MERCS_TITLE_SCENE=off` keeps the still.
pub struct Title {
    loading: Loading,
    parallax: Parallax,
    clock: Instant,
    last: Option<Instant>,
    /// The scene's clock when it went live, for the still's fade.
    live_at: Option<f64>,
    /// The pointer across the screen, `-1` to `1`, while it is over it.
    pub pointer: Option<[f32; 2]>,
    /// `MERCS_SHELL_REDUCED_MOTION=1`: the planes held at rest, no
    /// lightning, and no fade from the still, as the rooms go immediate.
    reduced: bool,
}

impl Default for Title {
    fn default() -> Self {
        let off = std::env::var("MERCS_TITLE_SCENE").is_ok_and(|v| v.eq_ignore_ascii_case("off"));
        Self {
            loading: if off { Loading::Off } else { Loading::Idle },
            parallax: Parallax::default(),
            clock: Instant::now(),
            last: None,
            live_at: None,
            pointer: None,
            reduced: std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1"),
        }
    }
}

impl Title {
    /// Whether it is still being made, which wants frames to finish it.
    #[must_use]
    pub fn pending(&self) -> bool {
        matches!(self.loading, Loading::Decoding(_))
    }

    /// **The device it was resident on is gone** (lost, see
    /// `Hardware::lost`): its pipelines and planes go with it, and the next
    /// [`Self::ready`] that wants it decodes it again for the new device. A
    /// backdrop that failed is tried again too, since a dead device fails
    /// whatever it is asked to make. One still decoding carries on: what it
    /// prepares is the processor's, and goes up on whichever device is
    /// there when it ends.
    pub fn reset_device(&mut self) {
        if matches!(self.loading, Loading::Ready(_) | Loading::Failed) {
            self.loading = Loading::Idle;
            self.last = None;
        }
    }

    /// Start making the backdrop if the title `wants` it, make it resident
    /// once its planes are decoded, and answer whether it is ready to draw.
    pub fn ready(&mut self, h: &Hardware, wants: bool) -> bool {
        if wants && matches!(self.loading, Loading::Idle) {
            self.loading = Loading::Decoding(std::thread::spawn(Prepared::make));
        }
        if let Loading::Decoding(thread) = &self.loading
            && thread.is_finished()
        {
            let Loading::Decoding(thread) = std::mem::replace(&mut self.loading, Loading::Failed)
            else {
                unreachable!("matched above");
            };
            let made = thread
                .join()
                .map_err(|_| "the decoding thread panicked".to_owned())
                .and_then(|prepared| prepared)
                .and_then(|prepared| Backdrop::new(h, prepared));
            match made {
                Ok(backdrop) => {
                    println!("shell: the title's live backdrop is resident");
                    self.loading = Loading::Ready(Box::new(backdrop));
                }
                Err(error) => eprintln!("shell: the title keeps its still: {error}"),
            }
        }
        matches!(self.loading, Loading::Ready(_))
    }

    /// Draw a frame of it, first in the device's frame. `still` holds it at
    /// one instant with the pointer centred, for a repeatable picture.
    pub fn render(&mut self, h: &mut Hardware, still: bool) -> Result<(), String> {
        let Loading::Ready(backdrop) = &mut self.loading else {
            return Err("the title backdrop is not resident".into());
        };
        let now = Instant::now();
        let dt = self
            .last
            .map_or(0.0, |last| (now - last).as_secs_f32())
            .min(0.1);
        self.last = Some(now);
        let clock = self.clock.elapsed().as_secs_f64();
        let live_at = *self.live_at.get_or_insert(clock);
        let (time, strength, fade) = if still {
            self.parallax = Parallax::default();
            (STILL_TIME, 1.0, 0.0)
        } else if self.reduced {
            (clock, 1.0, 0.0)
        } else {
            self.parallax.follow(self.pointer, dt);
            let since = clock - live_at;
            let fade = 1.0 - (since / STILL_SECONDS).clamp(0.0, 1.0);
            (
                clock,
                (since / ARRIVAL_SECONDS).clamp(0.0, 1.0) as f32,
                (fade * fade * (3.0 - 2.0 * fade)) as f32,
            )
        };
        let effects = title_scene::effects(time, strength, !self.reduced);
        let offsets = if self.reduced {
            [[0.0; 2]; SLOTS]
        } else {
            self.parallax.offsets(time)
        };
        backdrop.render(
            h,
            &Frame {
                time,
                offsets,
                effects: &effects,
                strength,
                still: fade,
            },
        )
    }
}

#[cfg(all(test, feature = "instruments"))]
mod tests {
    use super::*;
    use mercs_render::device::Device;

    /// **What a frame costs on this machine's GPU**: sixty frames at 1080p
    /// and at 1440p, each finished by a read back so the time is the
    /// device's and not only the submission's. Ignored, as it needs a GPU.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs a GPU; prints timings"]
    fn time_the_backdrop() {
        for (width, height) in [(1920, 1080), (2560, 1440)] {
            let mut h = Hardware::headless(width, height).expect("a GPU adapter");
            let mut backdrop =
                Backdrop::new(&h, Prepared::make().expect("the planes")).expect("resident");
            let mut draw = |h: &mut Hardware, t: f64| {
                let effects = title_scene::effects(t, 1.0, true);
                h.begin_frame([0, 0, 0, 255]).expect("a frame");
                backdrop
                    .render(
                        h,
                        &Frame {
                            time: t,
                            offsets: Parallax::default().offsets(t),
                            effects: &effects,
                            strength: 1.0,
                            still: 0.0,
                        },
                    )
                    .expect("drawn");
                h.frame_boundary();
                h.read_back().expect("read back");
            };
            draw(&mut h, 0.0);
            let mut read_back_only = std::time::Duration::ZERO;
            for _ in 0..10 {
                let start = Instant::now();
                h.begin_frame([0, 0, 0, 255]).expect("a frame");
                h.frame_boundary();
                h.read_back().expect("read back");
                read_back_only += start.elapsed();
            }
            let start = Instant::now();
            for i in 0..60 {
                draw(&mut h, f64::from(i) / 60.0);
            }
            let each = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
            let base = read_back_only.as_secs_f64() * 1000.0 / 10.0;
            println!(
                "{width}x{height}: {each:.2} ms a frame with its read back, {base:.2} ms for the read back alone"
            );
        }
    }

    /// **A look at the backdrop on a real device**, written to
    /// `out/title-backdrop/`: the scene at rest, at several moments, and
    /// with the pointer at each side. Ignored, as it needs a GPU.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs a GPU; writes pictures to look at"]
    fn render_the_backdrop_for_review() {
        let (width, height) = (1920, 1080);
        let mut h = Hardware::headless(width, height).expect("a GPU adapter");
        let mut backdrop =
            Backdrop::new(&h, Prepared::make().expect("the planes")).expect("resident");
        let out =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/title-backdrop");
        std::fs::create_dir_all(&out).expect("the review folder");
        let times: Vec<f64> = std::env::var("MERCS_TITLE_TIMES")
            .ok()
            .map(|s| s.split(',').filter_map(|t| t.trim().parse().ok()).collect())
            .unwrap_or_else(|| vec![20.0, 3.3, 8.15, 41.0]);
        let mut shots = vec![];
        for &t in &times {
            shots.push((format!("t{t:07.2}"), t, [0.0f32, 0.0], 0.0f32));
        }
        // And the moments worth seeing in the first minute: the brightest
        // strokes of lightning, a scrap burning close, the most tracer.
        let moments: Vec<(f64, title_scene::Effects)> = (0..3000)
            .map(|i| f64::from(i) * 0.02)
            .map(|t| (t, title_scene::effects(t, 1.0, true)))
            .collect();
        let mut best = |name: &str, score: &dyn Fn(&title_scene::Effects) -> f32| {
            let (t, _) = moments
                .iter()
                .max_by(|a, b| score(&a.1).total_cmp(&score(&b.1)))
                .expect("moments");
            shots.push((format!("{name}-{t:05.2}"), *t, [0.0, 0.0], 0.0));
        };
        best("lightning", &|e| e.strike.strength);
        best("tatter", &|e| {
            e.stages[Stage::Front as usize]
                .iter()
                .filter(|s| {
                    s.shape == title_scene::Shape::Tatter && (300.0..1500.0).contains(&s.at[0])
                })
                .map(|s| s.size[1])
                .fold(0.0, f32::max)
        });
        best("gunfire", &|e| {
            e.stages[Stage::Far as usize]
                .iter()
                .filter(|s| s.shape == title_scene::Shape::Streak && s.extra[1] < 0.5)
                .count() as f32
        });
        shots.push(("pointer-left".into(), 20.0, [-1.0, -1.0], 0.0));
        shots.push(("pointer-right".into(), 20.0, [1.0, 1.0], 0.0));
        shots.push(("still".into(), 20.0, [0.0, 0.0], 1.0));
        for (name, t, cursor, still) in shots {
            let parallax = Parallax { cursor };
            let effects = title_scene::effects(t, 1.0, true);
            h.begin_frame([0, 0, 0, 255]).expect("a frame");
            backdrop
                .render(
                    &mut h,
                    &Frame {
                        time: t,
                        offsets: parallax.offsets(if name.starts_with("pointer") {
                            0.0
                        } else {
                            t
                        }),
                        effects: &effects,
                        strength: 1.0,
                        still,
                    },
                )
                .expect("drawn");
            h.frame_boundary();
            let frame = h.read_back().expect("read back");
            let path = out.join(format!("{name}.png"));
            std::fs::write(
                &path,
                mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
            )
            .expect("written");
            println!("wrote {}", path.display());
        }
    }

    /// **The backdrop as a seamless video loop**, 1080p at 60 frames a
    /// second, piped to `ffmpeg` and written to
    /// `out/title-backdrop/menu-background-loop-1080p.mp4` (or
    /// `MERCS_TITLE_LOOP_OUT`). `MERCS_TITLE_LOOP_SECONDS` sets its length,
    /// 300 by default. Ignored, as it needs a GPU and `ffmpeg` on the path.
    ///
    /// Nothing in the scene repeats, so the loop is made two ways. The planes'
    /// drift is the game's with each frequency rounded to a whole number of
    /// turns a loop, so they come round exactly; and the effects and the sky
    /// are crossfaded over the first `CROSSFADE` seconds from where the loop's
    /// end would carry on, at a moment chosen with no lightning on either side.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs a GPU and ffmpeg; writes a video"]
    fn render_the_backdrop_loop() {
        use std::io::Write as _;
        const FPS: u32 = 60;
        const CROSSFADE: f64 = 3.0;
        let (width, height) = (1920u32, 1080u32);
        let seconds: f64 = std::env::var("MERCS_TITLE_LOOP_SECONDS")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(300.0);
        let frames = (seconds * f64::from(FPS)).round() as u32;
        let length = f64::from(frames) / f64::from(FPS);
        let out = std::env::var("MERCS_TITLE_LOOP_OUT").map_or_else(
            |_| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../out/title-backdrop/menu-background-loop-1080p.mp4")
            },
            std::path::PathBuf::from,
        );
        std::fs::create_dir_all(out.parent().expect("a folder")).expect("the folder");

        // Where the seam falls: the start whose two crossfaded windows have
        // the least lightning, then the least tracer.
        let busy = |from: f64| -> f32 {
            let mut score = 0.0f32;
            for i in 0..=(CROSSFADE * 20.0) as u32 {
                for t in [
                    from + f64::from(i) * 0.05,
                    from + length + f64::from(i) * 0.05,
                ] {
                    let e = title_scene::effects(t, 1.0, true);
                    score += e.strike.strength * 100.0
                        + e.stages[Stage::Far as usize]
                            .iter()
                            .filter(|s| s.shape == title_scene::Shape::Streak)
                            .count() as f32
                            * 0.01;
                }
            }
            score
        };
        let start = (0..240)
            .map(|i| 10.0 + f64::from(i) * 0.5)
            .map(|t| (t, busy(t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a start")
            .0;
        println!("loop of {length} s from scene time {start} s");

        // The game's drift, its frequencies rounded to whole turns a loop.
        let turns = |rate: f64| (rate * length / std::f64::consts::TAU).round().max(1.0);
        let rate = |rate: f64| (turns(rate) * std::f64::consts::TAU / length) as f32;
        let (a, b, c) = (rate(0.11), rate(0.043), rate(0.083));
        let offsets = |tau: f64| -> [[f32; 2]; SLOTS] {
            let t = tau as f32;
            let look = [
                title_scene::DRIFT * (a * t).sin() * (b * t + 1.0).cos(),
                title_scene::DRIFT * 0.7 * (c * t + 2.0).sin(),
            ];
            std::array::from_fn(|slot| {
                [
                    -look[0] * title_scene::TRAVEL[slot][0],
                    -look[1] * title_scene::TRAVEL[slot][1],
                ]
            })
        };

        let mut h = Hardware::headless(width, height).expect("a GPU adapter");
        let mut backdrop =
            Backdrop::new(&h, Prepared::make().expect("the planes")).expect("resident");
        let mut draw = |h: &mut Hardware, t: f64, offsets: [[f32; 2]; SLOTS]| -> Vec<u8> {
            let effects = title_scene::effects(t, 1.0, true);
            h.begin_frame([0, 0, 0, 255]).expect("a frame");
            backdrop
                .render(
                    h,
                    &Frame {
                        time: t,
                        offsets,
                        effects: &effects,
                        strength: 1.0,
                        still: 0.0,
                    },
                )
                .expect("drawn");
            h.frame_boundary();
            let frame = h.read_back().expect("read back");
            assert_eq!((frame.width, frame.height), (width, height));
            frame.colour.into_iter().flatten().collect()
        };

        let mut ffmpeg = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(["-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{width}x{height}"), "-r", &FPS.to_string()])
            .args(["-i", "-"])
            .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
            .args(["-c:v", "libx264", "-preset", "slow", "-crf", "16"])
            .args(["-pix_fmt", "yuv420p", "-colorspace", "bt709"])
            .args(["-color_primaries", "bt709", "-color_trc", "bt709"])
            .args(["-movflags", "+faststart"])
            .arg(&out)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg on the path");
        let mut pipe = ffmpeg.stdin.take().expect("ffmpeg's input");
        let began = Instant::now();
        for i in 0..frames {
            let tau = f64::from(i) / f64::from(FPS);
            let mut pixels = draw(&mut h, start + tau, offsets(tau));
            if tau < CROSSFADE {
                // Fade in from where the end of the loop carries on.
                let after = draw(&mut h, start + length + tau, offsets(tau));
                let x = tau / CROSSFADE;
                let w = (x * x * (3.0 - 2.0 * x)) as f32;
                for (p, q) in pixels.iter_mut().zip(after) {
                    *p = (f32::from(*p) * w + f32::from(q) * (1.0 - w)).round() as u8;
                }
            }
            pipe.write_all(&pixels).expect("piped to ffmpeg");
            if i % (FPS * 10) == 0 {
                println!(
                    "frame {i} of {frames}, {:.0} s in",
                    began.elapsed().as_secs_f64()
                );
            }
        }
        drop(pipe);
        assert!(ffmpeg.wait().expect("ffmpeg").success(), "ffmpeg failed");
        println!("wrote {}", out.display());
    }

    /// **The video loop with a pointer drifting across it**: as
    /// `render_the_backdrop_loop`, with a virtual mouse that wanders the screen
    /// to work the parallax, three sweeps across and two up and down a loop.
    /// It starts at the centre and ends there, so the loop still closes.
    /// `MERCS_TITLE_LOOP_HEIGHT` sets its height, 1080 by default, the width
    /// following at 16:9. Written to
    /// `out/title-backdrop/menu-background-loop-<height>p-parallax.mp4` (or
    /// `MERCS_TITLE_LOOP_OUT`).
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs a GPU and ffmpeg; writes a video"]
    fn render_the_backdrop_loop_with_pointer() {
        use std::io::Write as _;
        const FPS: u32 = 60;
        const CROSSFADE: f64 = 3.0;
        let height: u32 = std::env::var("MERCS_TITLE_LOOP_HEIGHT")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(1080);
        let width = (height * 16 / 9 + 1) & !1;
        let seconds: f64 = std::env::var("MERCS_TITLE_LOOP_SECONDS")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(300.0);
        let frames = (seconds * f64::from(FPS)).round() as u32;
        let length = f64::from(frames) / f64::from(FPS);
        let out = std::env::var("MERCS_TITLE_LOOP_OUT").map_or_else(
            |_| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../../out/title-backdrop/menu-background-loop-{height}p-parallax.mp4"
                ))
            },
            std::path::PathBuf::from,
        );
        std::fs::create_dir_all(out.parent().expect("a folder")).expect("the folder");

        // Where the seam falls: the start whose two crossfaded windows have
        // the least lightning, then the least tracer.
        let busy = |from: f64| -> f32 {
            let mut score = 0.0f32;
            for i in 0..=(CROSSFADE * 20.0) as u32 {
                for t in [
                    from + f64::from(i) * 0.05,
                    from + length + f64::from(i) * 0.05,
                ] {
                    let e = title_scene::effects(t, 1.0, true);
                    score += e.strike.strength * 100.0
                        + e.stages[Stage::Far as usize]
                            .iter()
                            .filter(|s| s.shape == title_scene::Shape::Streak)
                            .count() as f32
                            * 0.01;
                }
            }
            score
        };
        let start = (0..240)
            .map(|i| 10.0 + f64::from(i) * 0.5)
            .map(|t| (t, busy(t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a start")
            .0;
        println!("loop of {length} s from scene time {start} s");

        // The virtual pointer, `-1` to `1` across the screen, `y` down. Whole
        // sweeps a loop, so it leaves the centre and comes back to it.
        let pointer = |tau: f64| -> [f32; 2] {
            let turn = tau / length * std::f64::consts::TAU;
            [(3.0 * turn).sin() as f32, (2.0 * turn).sin() as f32]
        };

        // The game's drift, its frequencies rounded to whole turns a loop,
        // added to the pointer as `Parallax::offsets` adds them.
        let turns = |rate: f64| (rate * length / std::f64::consts::TAU).round().max(1.0);
        let rate = |rate: f64| (turns(rate) * std::f64::consts::TAU / length) as f32;
        let (a, b, c) = (rate(0.11), rate(0.043), rate(0.083));
        let offsets = |tau: f64| -> [[f32; 2]; SLOTS] {
            let t = tau as f32;
            let drift = [
                title_scene::DRIFT * (a * t).sin() * (b * t + 1.0).cos(),
                title_scene::DRIFT * 0.7 * (c * t + 2.0).sin(),
            ];
            let cursor = pointer(tau);
            let look: [f32; 2] = std::array::from_fn(|i| {
                (cursor[i] * (1.0 - title_scene::DRIFT) + drift[i]).clamp(-1.0, 1.0)
            });
            std::array::from_fn(|slot| {
                [
                    -look[0] * title_scene::TRAVEL[slot][0],
                    -look[1] * title_scene::TRAVEL[slot][1],
                ]
            })
        };

        let mut h = Hardware::headless(width, height).expect("a GPU adapter");
        let mut backdrop =
            Backdrop::new(&h, Prepared::make().expect("the planes")).expect("resident");
        let mut draw = |h: &mut Hardware, t: f64, offsets: [[f32; 2]; SLOTS]| -> Vec<u8> {
            let effects = title_scene::effects(t, 1.0, true);
            h.begin_frame([0, 0, 0, 255]).expect("a frame");
            backdrop
                .render(
                    h,
                    &Frame {
                        time: t,
                        offsets,
                        effects: &effects,
                        strength: 1.0,
                        still: 0.0,
                    },
                )
                .expect("drawn");
            h.frame_boundary();
            let frame = h.read_back().expect("read back");
            assert_eq!((frame.width, frame.height), (width, height));
            frame.colour.into_iter().flatten().collect()
        };

        let mut ffmpeg = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(["-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{width}x{height}"), "-r", &FPS.to_string()])
            .args(["-i", "-"])
            .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
            .args(["-c:v", "libx264", "-preset", "slow", "-crf", "16"])
            .args(["-pix_fmt", "yuv420p", "-colorspace", "bt709"])
            .args(["-color_primaries", "bt709", "-color_trc", "bt709"])
            .args(["-movflags", "+faststart"])
            .arg(&out)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg on the path");
        let mut pipe = ffmpeg.stdin.take().expect("ffmpeg's input");
        let began = Instant::now();
        for i in 0..frames {
            let tau = f64::from(i) / f64::from(FPS);
            let mut pixels = draw(&mut h, start + tau, offsets(tau));
            if tau < CROSSFADE {
                // Fade in from where the end of the loop carries on.
                let after = draw(&mut h, start + length + tau, offsets(tau));
                let x = tau / CROSSFADE;
                let w = (x * x * (3.0 - 2.0 * x)) as f32;
                for (p, q) in pixels.iter_mut().zip(after) {
                    *p = (f32::from(*p) * w + f32::from(q) * (1.0 - w)).round() as u8;
                }
            }
            pipe.write_all(&pixels).expect("piped to ffmpeg");
            if i % (FPS * 10) == 0 {
                println!(
                    "frame {i} of {frames}, {:.0} s in",
                    began.elapsed().as_secs_f64()
                );
            }
        }
        drop(pipe);
        assert!(ffmpeg.wait().expect("ffmpeg").success(), "ffmpeg failed");
        println!("wrote {}", out.display());
    }
}
