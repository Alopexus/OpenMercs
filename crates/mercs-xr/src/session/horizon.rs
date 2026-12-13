//! **A world-locked horizon for each eye** (V2): the picture the frame loop
//! draws until the world is drawn per eye (V3).
//!
//! A cleared colour (V1's `xr_clear`) proves a frame reaches each eye, but
//! not that it was drawn for the pose it is submitted with: a flat colour
//! looks the same from every pose. This draws, per eye, what a head at that
//! pose would see of a sky over flat ground: the horizon, a line every 15° of
//! heading (straight ahead at the session's start in red), and a line every
//! 10° of elevation. **If the loop locates the views late and submits the
//! same views it drew with, the pattern stays put in the world as the head
//! turns**; a pose taken early, or a mismatch between the drawn and the
//! submitted pose, makes it swim. Each eye is tinted, the left warm and the
//! right cool, so a swapped eye still shows as V1's colours did.
//!
//! One full-screen triangle per eye, no vertex buffer, one small uniform per
//! eye: a few hundred microseconds on any GPU that runs a headset.

use super::frame_loop::EyeView;
use super::swapchain::EYES;

const SHADER: &str = r"
struct Eye {
    // The eye's orientation, a unit quaternion (x, y, z, w).
    orientation: vec4<f32>,
    // tan of the field of view's left, right, down and up angles.
    tangents: vec4<f32>,
    tint: vec4<f32>,
};
@group(0) @binding(0) var<uniform> eye: Eye;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> Out {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    let p = corner * 2.0 - 1.0;
    var out: Out;
    out.clip = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    return out;
}

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn near_line(value: f32, every: f32, width: f32) -> bool {
    let off = abs(fract(value / every + 0.5) - 0.5) * every;
    return off < width;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let s = (in.ndc + vec2<f32>(1.0)) * 0.5;
    let x = mix(eye.tangents.x, eye.tangents.y, s.x);
    let y = mix(eye.tangents.z, eye.tangents.w, s.y);
    let d = normalize(rotate(eye.orientation, vec3<f32>(x, y, -1.0)));
    let elevation = degrees(asin(clamp(d.y, -1.0, 1.0)));
    // Heading, positive to the left of the session's ahead (-Z).
    let heading = degrees(atan2(-d.x, -d.z));
    // Degrees a texel spans, for lines about two texels wide anywhere.
    let texel = max(fwidth(elevation), 0.01);

    var colour: vec3<f32>;
    if (elevation >= 0.0) {
        let up = clamp(elevation / 90.0, 0.0, 1.0);
        colour = mix(vec3<f32>(0.55, 0.62, 0.70), vec3<f32>(0.10, 0.20, 0.42), sqrt(up));
    } else {
        let down = clamp(-elevation / 90.0, 0.0, 1.0);
        colour = mix(vec3<f32>(0.30, 0.25, 0.18), vec3<f32>(0.12, 0.10, 0.08), sqrt(down));
    }
    let meridian_width = texel * 1.2 / max(cos(radians(elevation)), 0.05);
    if (near_line(elevation, 10.0, texel * 1.2)) {
        colour = mix(colour, vec3<f32>(0.85), 0.35);
    }
    if (abs(elevation) < 90.0 - 2.0 && near_line(heading, 15.0, meridian_width)) {
        colour = mix(colour, vec3<f32>(0.85), 0.35);
    }
    if (abs(elevation) < texel * 2.0) {
        colour = vec3<f32>(0.95, 0.92, 0.80);
    }
    if (abs(heading) < meridian_width * 1.5 && abs(elevation) < 60.0) {
        colour = vec3<f32>(0.85, 0.15, 0.10);
    }
    return vec4<f32>(colour * eye.tint.rgb, 1.0);
}
";

/// The tint of each eye: the left warm, the right cool.
pub const EYE_TINTS: [[f32; 3]; EYES] = [[1.0, 0.82, 0.82], [0.82, 0.86, 1.0]];

/// Bytes in one eye's uniform: three `vec4<f32>`.
const UNIFORM_BYTES: u64 = 48;

/// The horizon pattern's pipeline and its two eyes' uniforms.
pub struct Horizon {
    pipeline: wgpu::RenderPipeline,
    uniforms: [wgpu::Buffer; EYES],
    groups: [wgpu::BindGroup; EYES],
    format: wgpu::TextureFormat,
}

impl Horizon {
    /// The pipeline for eye images of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xr horizon"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("xr horizon"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("xr horizon"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("xr horizon"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let uniforms = [0, 1].map(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("xr horizon eye"),
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let groups = [0, 1].map(|eye| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("xr horizon eye"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms[eye].as_entire_binding(),
                }],
            })
        });
        Self {
            pipeline,
            uniforms,
            groups,
            format,
        }
    }

    /// The format the pipeline was made for.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Draw each eye's horizon for its located view.
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: &[wgpu::TextureView; EYES],
        views: &[EyeView; EYES],
    ) {
        for eye in 0..EYES {
            queue.write_buffer(
                &self.uniforms[eye],
                0,
                &uniform_bytes(&views[eye], EYE_TINTS[eye]),
            );
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("xr horizon"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets[eye],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.groups[eye], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// One eye's uniform: its orientation, its field of view's tangents (left,
/// right, down, up) and its tint.
fn uniform_bytes(view: &EyeView, tint: [f32; 3]) -> [u8; UNIFORM_BYTES as usize] {
    let fov = view.fov;
    let values: [f32; 12] = [
        view.orientation[0],
        view.orientation[1],
        view.orientation[2],
        view.orientation[3],
        fov.left.tan(),
        fov.right.tan(),
        fov.down.tan(),
        fov.up.tan(),
        tint[0],
        tint[1],
        tint[2],
        1.0,
    ];
    let mut bytes = [0_u8; UNIFORM_BYTES as usize];
    for (chunk, value) in bytes.chunks_exact_mut(4).zip(values) {
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// The image row the horizon crosses at the image's centre column, from the
/// top, for an eye `side` texels high: where [`Horizon`] draws it. A check
/// on a read-back image, and the measure of the stand-in's late pose.
#[must_use]
pub fn horizon_row(view: &EyeView, side: u32) -> Option<f32> {
    // The centre column's ray at view-space height y is (xc, y, -1); its
    // world elevation is zero where the rotated ray's y is zero, which is
    // linear in y.
    let xc = 0.5 * (view.fov.left.tan() + view.fov.right.tan());
    let at = |y: f32| super::frame_loop::rotate(view.orientation, [xc, y, -1.0])[1];
    let (a, b) = (at(0.0), at(1.0) - at(0.0));
    if b.abs() < 1e-6 {
        return None;
    }
    let y = -a / b;
    let (down, up) = (view.fov.down.tan(), view.fov.up.tan());
    let from_bottom = (y - down) / (up - down);
    #[allow(clippy::cast_precision_loss)]
    let side = side as f32;
    Some((1.0 - from_bottom) * side)
}

#[cfg(test)]
mod tests {
    use super::super::frame_loop::{Fov, StandIn, quaternion_yaw_pitch};
    use super::*;

    fn view(yaw: f32, pitch: f32) -> EyeView {
        EyeView {
            orientation: quaternion_yaw_pitch(yaw.to_radians(), pitch.to_radians()),
            position: [0.0; 3],
            fov: Fov {
                left: -45_f32.to_radians(),
                right: 45_f32.to_radians(),
                up: 45_f32.to_radians(),
                down: -45_f32.to_radians(),
            },
        }
    }

    #[test]
    fn the_horizon_sits_mid_image_for_a_level_head_and_falls_as_it_looks_up() {
        let level = horizon_row(&view(30.0, 0.0), 512).unwrap();
        assert!((level - 256.0).abs() < 1e-3, "{level}");
        // Looking up 45 degrees with a 45-degree half field: the horizon is
        // at the bottom edge.
        let up = horizon_row(&view(0.0, 45.0), 512).unwrap();
        assert!((up - 512.0).abs() < 1e-2, "{up}");
        let down = horizon_row(&view(0.0, -20.0), 512).unwrap();
        // tan 20 deg over tan 45: 0.364 of the half height above centre.
        assert!(
            (down - (256.0 - 256.0 * 20_f32.to_radians().tan())).abs() < 1e-2,
            "{down}"
        );
    }

    #[test]
    fn the_uniform_packs_the_orientation_tangents_and_tint() {
        let eye = StandIn::head_at(0.7)[0];
        let bytes = uniform_bytes(&eye, EYE_TINTS[0]);
        let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(float(3), eye.orientation[3]);
        assert!((float(4) - eye.fov.left.tan()).abs() < 1e-7);
        assert!((float(7) - eye.fov.up.tan()).abs() < 1e-7);
        assert_eq!(float(8), EYE_TINTS[0][0]);
        assert_eq!(float(11), 1.0);
    }
}
