//! **The thermal view through the cockpit's glass** (wave 5, B12; the
//! owner's note 3 of stage 7: "only apply the thermal optics filter to
//! anything visible through the cockpit glass, not the rest of the cockpit,
//! it can add a slight orange glow (proportionate to what's visible through
//! the glass) to the cockpit as ambiance", Enhanced only).
//!
//! The original's light amplification is the display palette's: the whole
//! picture read back through slot 12 (`Device::remap`, one tail pass). Here
//! the read-back is the same per pixel, but only where the depth buffer
//! holds the world's depth: the cockpit pass draws in its own slice at the
//! near end of the range (`COCKPIT_DEPTH_RANGE`), the interior's opaque faces
//! write it and its glass does not, so what is seen through the glass keeps
//! the world's depth. The cockpit's own pixels are kept and lit by a glow,
//! the recoloured world's mean colour over a grid of the whole frame (the
//! cockpit's samples counting as black, so the glass's share of the view
//! weighs it), measured on the GPU in the same frame: one compute dispatch
//! of one workgroup and one full-screen pass, where the whole picture takes
//! one full-screen pass. Nothing is read back to the CPU.
//!
//! [`Hardware::remap_glass`] is `Device::remap_through_glass`; a pipeline
//! the device refuses is said once, and the frame then takes the whole
//! picture's read-back, as the original's.

use super::{FRAME_FORMAT, Hardware, Tail, block_on, gpu_timer};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::palette::{DisplayPalette, GlassRemap, PaletteRemap, READ_BACK_BITS};

/// The measure's grid over the frame, columns and rows: 2,304 samples.
pub const GRID: [u32; 2] = [64, 36];

/// The shader, with the read-back cell's width substituted from
/// [`READ_BACK_BITS`] as `tail.wgsl`'s is.
#[must_use]
pub fn source() -> String {
    include_str!("thermal_glass.wgsl").replace("{{READ_BACK_BITS}}", &format!("{READ_BACK_BITS}u"))
}

/// What the device holds for it: nothing until the first frame through the
/// glass, then the pipelines, or the refusal.
#[derive(Default)]
pub struct Held {
    pipes: Option<Result<Pipes, String>>,
    /// Frames drawn through the glass, for the flight's last line.
    pub frames: u64,
}

struct Pipes {
    measure_layout: wgpu::BindGroupLayout,
    apply_layout: wgpu::BindGroupLayout,
    measure: wgpu::ComputePipeline,
    apply: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    measured: wgpu::Buffer,
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn frame_texture() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

fn depth_texture() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

fn layout(
    device: &wgpu::Device,
    stage: wgpu::ShaderStages,
    result: u32,
    writes: bool,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("thermal glass"),
        entries: &[
            entry(0, stage, frame_texture()),
            entry(1, stage, depth_texture()),
            entry(2, stage, frame_texture()),
            entry(
                3,
                stage,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(
                result,
                stage,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: !writes },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    })
}

impl Pipes {
    fn build(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("thermal_glass.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let measure_layout = layout(device, wgpu::ShaderStages::COMPUTE, 4, true);
        let apply_layout = layout(device, wgpu::ShaderStages::FRAGMENT, 5, false);
        let measure = device.compute_pipeline_cached(&wgpu::ComputePipelineDescriptor {
            label: Some("thermal glass measure"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("thermal glass measure"),
                    bind_group_layouts: &[&measure_layout],
                    push_constant_ranges: &[],
                }),
            ),
            module: &module,
            entry_point: Some("cs_measure"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let apply = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("thermal glass apply"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("thermal glass apply"),
                    bind_group_layouts: &[&apply_layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_fullscreen"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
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
                entry_point: Some("fs_apply"),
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
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("thermal glass params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let measured = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("thermal glass measured"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Self {
            measure_layout,
            apply_layout,
            measure,
            apply,
            params,
            measured,
        }
    }
}

/// The parameters' bytes, as `Params` in the shader lays them out.
#[must_use]
pub fn params_bytes(glass: &GlassRemap) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[0..4].copy_from_slice(&glass.cockpit_depth.to_le_bytes());
    bytes[4..8].copy_from_slice(&glass.glow.to_le_bytes());
    bytes[8..12].copy_from_slice(&GlassRemap::FLOOR.to_le_bytes());
    bytes[16..20].copy_from_slice(&GRID[0].to_le_bytes());
    bytes[20..24].copy_from_slice(&GRID[1].to_le_bytes());
    bytes
}

impl Hardware {
    /// Whether the device can draw the read-back through the glass: its
    /// pipelines built, or not yet asked for.
    pub(super) fn glass_remap_ready(&self) -> bool {
        !matches!(self.thermal_glass.pipes, Some(Err(_)))
    }

    /// **The pipes, made once** (or the reason the device refused them):
    /// at load by `Hardware::warm_up` where the flight looks through the
    /// glass, else on the light amplification's first frame. Made there, the
    /// shader's compile and the error scope's wait for the device fell in a
    /// flight: about 0.4 s on the M2, the simulation 24 steps behind
    /// (2026-10-28).
    pub(super) fn thermal_glass_pipes(&mut self) {
        if self.thermal_glass.pipes.is_some() {
            return;
        }
        self.gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let pipes = Pipes::build(&self.gpu.device);
        let built = match block_on(self.gpu.device.pop_error_scope()) {
            Some(error) => Err(error.to_string()),
            None => Ok(pipes),
        };
        match &built {
            Ok(_) => println!(
                "thermal: the light amplification drawn through the cockpit's glass ({}x{} samples measure the glow, one dispatch and one full-screen pass a frame)",
                GRID[0], GRID[1]
            ),
            Err(why) => eprintln!(
                "thermal: the device will not draw through the glass ({why}); the whole picture is read back, as the original's"
            ),
        }
        self.thermal_glass.pipes = Some(built);
    }

    /// **`Device::remap_through_glass`**: the measure, then the read-back
    /// with the glow, from the current frame texture into the other, which
    /// becomes current (as `remap`). A display equal to the base recolours
    /// nothing and is skipped, as `remap` skips it; so is a refused
    /// pipeline, after the whole picture's read-back.
    pub(super) fn remap_glass(
        &mut self,
        remap: &PaletteRemap,
        display: &DisplayPalette,
        glass: &GlassRemap,
    ) {
        if !self.begun || !remap.recolours(display) {
            return;
        }
        self.thermal_glass_pipes();
        let Some(Ok(pipes)) = &self.thermal_glass.pipes else {
            super::Device::remap(self, remap, display);
            return;
        };
        let table = remap.composed(display);
        super::Gpu::write_image(
            &self.gpu.queue,
            &self.lookup,
            1 << READ_BACK_BITS,
            1 << (READ_BACK_BITS * 2),
            table.as_flattened(),
        );
        self.gpu
            .queue
            .write_buffer(&pipes.params, 0, &params_bytes(glass));
        let from = self.frames.current;
        let to = 1 - from;
        let bind = |layout: &wgpu::BindGroupLayout, result: u32| {
            self.gpu
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("thermal glass"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&self.frames.views[from]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&self.depth),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&self.lookup_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: pipes.params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: result,
                            resource: pipes.measured.as_entire_binding(),
                        },
                    ],
                })
        };
        let measure_group = bind(&pipes.measure_layout, 4);
        let apply_group = bind(&pipes.apply_layout, 5);
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("thermal glass"),
            });
        self.gpu
            .timer
            .open(&mut encoder, gpu_timer::Part::of_tail(Tail::Remap));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("thermal glass measure"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipes.measure);
            pass.set_bind_group(0, &measure_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("thermal glass apply"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[to],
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
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "thermal_glass remap_glass pass");
            pass.set_pipeline(&pipes.apply);
            pass.set_bind_group(0, &apply_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.timer.close(&mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.frames.current = to;
        self.passes += 1;
        self.thermal_glass.frames += 1;
    }
}

#[cfg(test)]
#[path = "thermal_glass_tests.rs"]
mod tests;
