//! Signal's fox-intro, astrolabe and vapor field, compressed to three seconds.
//! Project into the shell layer so the same 3D scene works on both presenters.
use super::smooth;
use mercs_render::{
    math::{Mat4, Vec3},
    raster::{self, Framebuffer, Lighting, Triangle},
};
use std::f32::consts::{PI, TAU};

struct Particle {
    base: Vec3,
    normal: Vec3,
    pigment: [f32; 3],
    seed: [f32; 4],
}

pub(super) struct Fox {
    triangles: Vec<Triangle>,
    edges: Vec<(Vec3, Vec3, f32)>,
    cloud: Vec<Particle>,
    pointer: egui::Vec2,
    influence: f32,
    last: f32,
}

fn position(bytes: &[u8]) -> Vec3 {
    let coord = |i| i16::from_le_bytes([bytes[i], bytes[i + 1]]) as f32 / 8192.;
    Vec3::new(coord(0), coord(2), coord(4))
}

impl Fox {
    pub fn new() -> Self {
        // tools/bake-opening.mjs writes three counts, indexed geometry,
        // then surface samples. Only trusted, embedded data is decoded here.
        let bytes = include_bytes!("../../../../assets/alopex-fox.bin");
        let count = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        let (vertices, rest) = bytes[12..].split_at(count(0) * 6);
        let (faces, rest) = rest.split_at(count(4) * 6);
        let (wires, samples) = rest.split_at(count(8) * 5);
        let vertices: Vec<_> = vertices.chunks_exact(6).map(position).collect();
        let vertex = |b: &[u8], i| vertices[u16::from_le_bytes([b[i], b[i + 1]]) as usize];
        let triangles = faces
            .chunks_exact(6)
            .map(|b| Triangle {
                positions: [vertex(b, 0), vertex(b, 2), vertex(b, 4)],
                albedo: [0; 3],
            })
            .collect();
        let edges = wires
            .chunks_exact(5)
            .map(|b| (vertex(b, 0), vertex(b, 2), b[4] as f32 / 255.))
            .collect();
        let cloud = samples
            .chunks_exact(16)
            .filter_map(|b| {
                let [r, g, blue] = [b[9], b[10], b[11]].map(|c| (c as f32 / 255.).powf(2.2));
                if g > r.max(blue) * 1.15 + 0.005 {
                    return None;
                }
                let n = |i: usize| b[i] as i8 as f32 / 127.;
                Some(Particle {
                    base: position(b),
                    normal: Vec3::new(n(6), n(7), n(8)),
                    pigment: [r, g, blue],
                    seed: std::array::from_fn(|i| b[12 + i] as f32 / 255.),
                })
            })
            .collect();
        Self {
            triangles,
            edges,
            cloud,
            pointer: egui::Vec2::ZERO,
            influence: 0.,
            last: 0.,
        }
    }

    pub fn draw(
        &mut self,
        layer: &mut Framebuffer,
        t: f32,
        pointer: Option<egui::Vec2>,
        burst: Option<f32>,
        opacity: f32,
    ) {
        let dt = (t - self.last).max(0.);
        self.last = t;
        self.pointer += (pointer.unwrap_or_default() - self.pointer) * (1. - (-dt * 7.).exp());
        self.influence +=
            (if pointer.is_some() { 1. } else { 0. } - self.influence) * (1. - (-dt * 5.).exp());
        let half = egui::vec2(layer.width as f32, layer.height as f32) * 0.5;
        let aspect = half.x / half.y;
        let fov = 38_f32.to_radians();
        let tan = (fov * 0.5).tan();
        let distance = (10.6 + 0.9 * smooth(2.25, 3., t)).max(3.6 / (tan * aspect));
        let (sy, cy) = (self.pointer.x * 0.22 + (t * 1.3).sin() * 0.065).sin_cos();
        let (sx, cx) = (self.pointer.y * 0.09 + (t * 1.1).sin() * 0.025).sin_cos();
        let view = Mat4([
            cy,
            0.,
            sy,
            0.,
            sx * sy,
            cx,
            -sx * cy,
            0.,
            -cx * sy,
            sx,
            cx * cy,
            -distance,
            0.,
            0.,
            0.,
            1.,
        ]);
        let matrix = Mat4::perspective(fov, aspect, 1., 64.).multiply(view);
        let stage = Stage {
            matrix,
            half,
            scale: half.y / 500.,
            opacity,
        };
        layer.clear([0, 0, 0, 255]);
        // Keep writing depth through the wire beat, even while the skull is invisible.
        let solid = smooth(0.64, 1.08, t);
        let flash = burst.map_or(0., |at| (-(t - at) * 6.).exp());
        let albedo = [36., 63., 83.].map(|c| ((c + 115. * flash) * solid * opacity) as u8);
        for triangle in &mut self.triangles {
            triangle.albedo = albedo;
        }
        raster::draw(
            layer,
            matrix,
            &self.triangles,
            Lighting {
                direction: Vec3::new(0.8, -1., -0.5),
                ambient: 0.18,
                ..Default::default()
            },
        );
        stage.rings(layer, t);
        if solid < 1. {
            let head = (t / 0.78).min(1.) * 1.4;
            for &(a, b, order) in &self.edges {
                if head <= order {
                    continue;
                }
                let on = smooth(order, order + 0.1, head);
                let hot = on * (1. - smooth(order + 0.1, order + 0.4, head));
                let colour = [88. + 165. * hot, 187. + 43. * hot, 223. - 19. * hot];
                let alpha = (on * 0.65 + hot * 0.35) * (1. - smooth(0.35, 1., solid));
                stage.wire(layer, a, b, colour, alpha);
            }
        }
        if t < 0.91 {
            return;
        }
        let local = self.pointer * ((distance - 0.4) * tan);
        let cursor = egui::vec2(local.x * aspect, -local.y);
        let pour = ((t - 0.91) / 1.44).min(1.);
        // A press even during the wire beat scatters the arriving cloud;
        // settle a little faster than the website to fit the opening.
        let scatter = burst.map_or(0., |at| {
            let age = (t - at.max(1.25)).max(0.);
            (-age * 3.4).exp() * (1. + age * 4.5)
        });
        let top = (distance + 3.) * tan + 0.5;
        for particle in &self.cloud {
            let Particle {
                base,
                normal,
                pigment,
                seed: [a, b, c, d],
            } = *particle;
            let delay = (base.y / 5.5 + 0.5) * 0.6 + d * 0.4;
            let arrive = ((pour - delay * 0.65) / 0.35).clamp(0., 1.);
            if arrive <= 0. {
                continue;
            }
            let loose = smooth(0.58, 1., a);
            let flow = curl(base, 1.05, c * 0.28, t * 0.34);
            let mut p = offset(base, flow, 0.1845 * (0.45 + loose * 2.1));
            p = offset(p, normal, 0.025 + loose * 0.168);
            if arrive < 1. {
                let start = Vec3::new(
                    base.x * 0.3 + (a - 0.5) * 2.2,
                    top + b * 2.5,
                    base.z * 0.3 + (c - 0.5) * 1.2,
                );
                let y = p.y + (start.y - p.y) * (1. - arrive).powi(3);
                p = offset(start, p.minus(start), smooth(0., 1., arrive));
                p.y = y;
                p = offset(
                    p,
                    curl(p, 0.7, c * 3., t * 0.51),
                    (arrive * PI).sin() * 0.55,
                );
            }
            let delta = egui::vec2(p.x, p.y) - cursor;
            let influence = (-delta.length_sq() / 1.1).exp() * self.influence;
            let away = Vec3::new(delta.x, delta.y, (p.z - 0.4) * 0.25).normalised();
            p = offset(p, away, influence * 0.45);
            p.x -= delta.y * influence * 0.12;
            p.y += delta.x * influence * 0.12;
            if scatter > 0. {
                let radial =
                    offset(Vec3::new(base.x, base.y * 0.7, base.z), normal, 0.6).normalised();
                p = offset(
                    offset(p, radial, scatter * (0.8 + b * 2.)),
                    flow,
                    scatter * 0.38,
                );
            }
            let heat = 0.12
                + b * 0.25
                + influence * 0.65
                + scatter * 0.3
                + flow.x.max(0.) * 0.22
                + (1. - arrive) * 0.5;
            let warm = smooth(0.43, 1., heat);
            let cool = [
                0.22 + 0.45 * loose,
                0.60 + 0.28 * loose,
                0.78 + 0.16 * loose,
            ];
            let colour = std::array::from_fn(|i| {
                let tint = cool[i] + ([1., 0.46, 0.19][i] - cool[i]) * warm;
                (0.2 * tint + 0.8 * pigment[i] * (1. + warm * 0.3)).sqrt() * 178.
            });
            let alpha = (0.4 + d * 0.55) * (1. - loose * 0.3) * smooth(0., 0.06, arrive);
            let (at, w) = stage.project(p);
            stage.glow(
                layer,
                at,
                (23. + c * 18.) / w * 1.2 * stage.scale,
                colour,
                alpha,
            );
        }
    }
}

fn offset(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    Vec3::new(a.x + b.x * k, a.y + b.y * k, a.z + b.z * k)
}

// Analytic curl field from fox-particles.ts.
fn curl(p: Vec3, scale: f32, seed: f32, t: f32) -> Vec3 {
    let [x, y, z] = [p.x, p.y, p.z].map(|v| v * scale + seed);
    let (a, b) = (x * 0.9 - t * 0.6).sin_cos();
    let (c, d) = (z * 0.8 + t * 0.8).sin_cos();
    let (e, f) = (y * 0.9 + t).sin_cos();
    let (g, h) = (x * 1.1).sin_cos();
    let (i, j) = (y * 1.2).sin_cos();
    let (k, l) = (z * 1.1).sin_cos();
    Vec3::new(
        -1.2 * a * i - 0.8 * d * h,
        -1.1 * e * k - 0.9 * b * j,
        -1.1 * c * g - 0.9 * f * l,
    )
}

struct Stage {
    matrix: Mat4,
    half: egui::Vec2,
    scale: f32,
    opacity: f32,
}

impl Stage {
    fn project(&self, p: Vec3) -> (Vec3, f32) {
        let [x, y, z, w] = self.matrix.transform_point(p);
        (
            Vec3::new(
                (1. + x / w) * self.half.x,
                (1. - y / w) * self.half.y,
                z / w * 0.5 + 0.5,
            ),
            w,
        )
    }

    // Small additive sprites with a soft edge, depth tested against the skull.
    fn glow(&self, layer: &mut Framebuffer, p: Vec3, radius: f32, rgb: [f32; 3], alpha: f32) {
        let r = radius.max(0.95);
        let inv = 1. / (r * r);
        let rgb = rgb.map(|c| c * alpha * self.opacity);
        let w = layer.width as usize;
        let left = (p.x - r) as usize;
        let right = ((p.x + r + 1.) as usize).min(w);
        for y in (p.y - r) as usize..((p.y + r + 1.) as usize).min(layer.height as usize) {
            let dy = (y as f32 + 0.5 - p.y).powi(2);
            for x in left..right {
                let k = y * w + x;
                let dist = ((x as f32 + 0.5 - p.x).powi(2) + dy) * inv;
                if dist >= 1. || p.z > layer.depth[k] + 0.00045 {
                    continue;
                }
                let light = (1. - dist).powi(4);
                for (channel, value) in layer.colour[k][..3].iter_mut().zip(rgb) {
                    *channel = channel.saturating_add((value * light) as u8);
                }
            }
        }
    }

    fn wire(&self, layer: &mut Framebuffer, a: Vec3, b: Vec3, colour: [f32; 3], alpha: f32) {
        let start = self.project(a).0;
        let delta = self.project(b).0.minus(start);
        let steps = delta.x.abs().max(delta.y.abs()).ceil().max(1.);
        for i in 0..steps as usize {
            let p = offset(start, delta, i as f32 / steps);
            self.glow(layer, p, 1.25 * self.scale.max(0.95), colour, alpha);
        }
    }

    fn rings(&self, layer: &mut Framebuffer, t: f32) {
        let grow = ((t - 0.14) / 1.36).clamp(0., 1.);
        let fade = 1. - smooth(2.32, 3., t);
        // Radius, two tilts, turns per second, delay, divisions. Negative
        // divisions mark the two tick scales of the site's astrolabe.
        let specs: [(f32, f32, f32, f32, f32, i32); 7] = [
            (3., 0.1, 0.05, 0.05, 0., 0),
            (3.2, 0.1, 0.05, -0.03, 0.08, -120),
            (3.8, -0.32, 0.18, -0.035, 0.18, 36),
            (4.4, 0.28, -0.3, 0.028, 0.3, 0),
            (4.6, 0.28, -0.3, 0.02, 0.36, -120),
            (5.3, -0.12, 0.34, -0.02, 0.46, 60),
            (6.4, 0.2, 0.12, 0.015, 0.56, 8),
        ];
        for (radius, rx, ry, speed, delay, dashes) in specs {
            let sweep = smooth(delay, delay + 0.45, grow);
            let (sx, cx) = rx.sin_cos();
            let (sy, cy) = ry.sin_cos();
            let steps = if dashes < 0 {
                120
            } else {
                (radius * 420.) as usize
            };
            for i in 0..(steps as f32 * sweep) as usize {
                let u = i as f32 / steps as f32;
                if dashes > 0 && (u * dashes as f32).fract() < 0.42 {
                    continue;
                }
                let (y, x) = ((u + t * speed) * TAU).sin_cos();
                let lead = if sweep < 1. {
                    1. - smooth(0., 0.1, sweep - u)
                } else {
                    0.
                };
                let hot = if dashes == 60 { 0.65 } else { lead };
                let colour = [72. + 183. * hot, 176. - 36. * hot, 210. - 140. * hot];
                let ticks = if dashes >= 0 {
                    1
                } else if i % 5 == 0 {
                    7
                } else {
                    3
                };
                for j in 0..ticks {
                    let r = radius + j as f32 * 0.045;
                    let p = Vec3::new(
                        (x * cy + y * sx * sy) * r,
                        y * cx * r,
                        (y * sx * cy - x * sy) * r - 3.2,
                    );
                    let (at, w) = self.project(p);
                    self.glow(
                        layer,
                        at,
                        29. / w * self.scale,
                        colour,
                        (0.61 + lead) * fade,
                    );
                }
            }
        }
    }
}
