//! Authored Store props only: bounded offline mesh import and native rendering.
//! GLB materials/UVs are converted by tools/store_props; no mission path uses it.
use mercs_render::device::{
    DepthPolicy, Device, DeviceVertex, Mode, Submission, TextureHandle, VertexShading,
};
use mercs_render::math::Vec3;
use mercs_render::raster::{DrawStats, Framebuffer};
use mercs_render::software::SoftwareDevice;
use mercs_render::texture::Texture;
use mercs_shell::shell::StockDisplay;

struct Vertex {
    position: Vec3,
    normal: Vec3,
    uv: [f32; 2],
}
struct Face {
    indices: [usize; 3],
    material: usize,
}
pub struct StoreProp {
    vertices: Vec<Vertex>,
    faces: Vec<Face>,
    materials: Vec<Texture>,
    centre: Vec3,
    radius: f32,
    half_height: f32,
}

impl StoreProp {
    pub fn load(family: StockDisplay) -> Result<Self, &'static str> {
        let bytes: &[u8] = match family {
            StockDisplay::Energy => {
                include_bytes!("../../../assets/store-assets/runtime/01-laser.spm")
            }
            StockDisplay::Ballistic => {
                include_bytes!("../../../assets/store-assets/runtime/02-ballistic.spm")
            }
            StockDisplay::Missile => {
                include_bytes!("../../../assets/store-assets/runtime/03-missile.spm")
            }
            StockDisplay::Ammunition => {
                include_bytes!("../../../assets/store-assets/runtime/04-ammunition.spm")
            }
            StockDisplay::Equipment => {
                include_bytes!("../../../assets/store-assets/runtime/05-equipment.spm")
            }
        };
        let mut model = Self::decode(bytes)?;
        // SLASER's thin emitter leads rise above its horizontal barrel. This
        // source alone was modelled Y-up before its exported +90 X node turn;
        // SPROJ/SAMMO/SEQUIP need that node turn to stand upright in the videos.
        if family == StockDisplay::Energy {
            for vertex in &mut model.vertices {
                let turn = |v: Vec3| Vec3::new(v.x, v.z, -v.y);
                vertex.position = turn(vertex.position);
                vertex.normal = turn(vertex.normal);
            }
        }
        model.fit_turntable();
        Ok(model)
    }

    fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 16 || &bytes[..4] != b"SPM1" {
            return Err("Invalid Store mesh header");
        }
        let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (vertex_count, face_count, material_count) = (word(4), word(8), word(12));
        if !(1..=1_000_000).contains(&vertex_count)
            || !(1..=1_000_000).contains(&face_count)
            || !(1..=64).contains(&material_count)
        {
            return Err("Invalid Store mesh counts");
        }
        let vertices_at = 16 + material_count * 4;
        let faces_at = vertices_at + vertex_count * 32;
        if bytes.len() != faces_at + face_count * 16 {
            return Err("Invalid Store mesh length");
        }
        let materials = bytes[16..vertices_at]
            .chunks_exact(4)
            .map(|c| Texture {
                width: 1,
                height: 1,
                mode_word: 0,
                texels: vec![[c[0], c[1], c[2], 255]],
            })
            .collect();
        let mut vertices = Vec::with_capacity(vertex_count);
        for bytes in bytes[vertices_at..faces_at].chunks_exact(32) {
            let values: [f32; 8] = std::array::from_fn(|i| {
                f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
            });
            if values.iter().any(|v| !v.is_finite() || v.abs() > 100_000.0) {
                return Err("Invalid Store mesh coordinate");
            }
            // The GLB node rotation is already baked into this Y-up mesh.
            // Preserve it: an extra X turn lays the reference displays sideways.
            vertices.push(Vertex {
                position: Vec3::new(values[0], values[1], values[2]),
                normal: Vec3::new(values[3], values[4], values[5]).normalised(),
                uv: [values[6], values[7]],
            });
        }
        let mut faces = Vec::with_capacity(face_count);
        for i in 0..face_count {
            let at = faces_at + i * 16;
            let indices = [word(at), word(at + 4), word(at + 8)];
            let material = word(at + 12);
            if indices.iter().any(|i| *i >= vertex_count) || material >= material_count {
                return Err("Invalid Store mesh index");
            }
            faces.push(Face { indices, material });
        }
        Ok(Self {
            vertices,
            faces,
            materials,
            centre: Vec3::new(0.0, 0.0, 0.0),
            radius: 0.0,
            half_height: 0.0,
        })
    }

    fn fit_turntable(&mut self) {
        let mut min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for vertex in &self.vertices {
            let p = vertex.position;
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            min.z = min.z.min(p.z);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
            max.z = max.z.max(p.z);
        }
        self.centre = Vec3::new(
            (min.x + max.x) * 0.5,
            (min.y + max.y) * 0.5,
            (min.z + max.z) * 0.5,
        );
        self.half_height = (max.y - min.y) * 0.5;
        self.radius = self
            .vertices
            .iter()
            .map(|v| {
                let p = v.position.minus(self.centre);
                p.x.hypot(p.z)
            })
            .fold(0.0, f32::max);
    }

    /// Smooth authored lighting through the existing device seam, cached by the
    /// UI until orientation/size/family changes. A one-pixel colour texture lets
    /// the existing Gouraud path interpolate the supplied vertex-normal lighting.
    pub fn render(&self, size: (u32, u32), yaw: f32, pitch: f32) -> Framebuffer {
        let mut frame = Framebuffer::new(size.0.clamp(1, 2048), size.1.clamp(1, 2048));
        frame.clear_transparent();
        let z = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let x = Vec3::new(0.0, 1.0, 0.0).cross(z).normalised();
        let y = z.cross(x);
        let basis = |v: Vec3| Vec3::new(v.dot(x), v.dot(y), v.dot(z));
        let positions: Vec<_> = self
            .vertices
            .iter()
            .map(|v| basis(v.position.minus(self.centre)))
            .collect();
        let mut min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for p in &positions {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            min.z = min.z.min(p.z);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
            max.z = max.z.max(p.z);
        }
        // Fit a complete turn, not each frame's silhouette: automatic rotation
        // must not zoom or shift as the prop turns end-on.
        let vertical = self.half_height * pitch.cos().abs() + self.radius * pitch.sin().abs();
        let scale = ((frame.width as f32 * 0.92) / (2.0 * self.radius).max(0.001))
            .min((frame.height as f32 * 0.88) / (2.0 * vertical).max(0.001));
        let key = Vec3::new(-0.35, 0.60, 0.75).normalised();
        let fill = Vec3::new(0.75, 0.30, -0.60).normalised();
        let half = Vec3::new(key.x, key.y, key.z + 1.0).normalised();
        let projected: Vec<_> = self
            .vertices
            .iter()
            .zip(&positions)
            .map(|(v, p)| {
                let normal = basis(v.normal);
                let light = (0.40
                    + 0.55 * normal.dot(key).max(0.0)
                    + 0.20 * normal.dot(fill).max(0.0)
                    + 0.18 * normal.dot(half).max(0.0).powi(24))
                .clamp(0.0, 1.0);
                DeviceVertex {
                    x: p.x * scale + frame.width as f32 * 0.5,
                    y: frame.height as f32 * 0.5 - p.y * scale,
                    depth: 0.05 + 0.9 * (max.z - p.z) / (max.z - min.z).max(0.001),
                    reciprocal_w: 1.0,
                    intensity: [(light * 256.0) as u16; 3],
                    colour: [255; 4],
                    fog: 255,
                    u: v.uv[0],
                    v: v.uv[1],
                }
            })
            .collect();
        let mut device = SoftwareDevice::new(&mut frame, &self.materials);
        let mut stats = DrawStats::default();
        for face in &self.faces {
            let vertices = face.indices.map(|i| projected[i]);
            device.submit(
                Submission {
                    mode: Mode::TexturedOpaque,
                    texture: Some(TextureHandle(face.material as u32)),
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Gouraud,
                    vertices: &vertices,
                },
                &mut stats,
            );
        }
        device.frame_boundary();
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_five_props_render_dark_complete_silhouettes() {
        for family in [
            StockDisplay::Energy,
            StockDisplay::Ballistic,
            StockDisplay::Missile,
            StockDisplay::Ammunition,
            StockDisplay::Equipment,
        ] {
            let model = StoreProp::load(family).unwrap();
            assert!(model.faces.len() > 28_000);
            for angle in [0.55, 2.2, 4.0] {
                let frame = model.render((640, 240), angle, 0.25);
                let covered = frame.colour.iter().filter(|p| p[3] != 0).count();
                assert!(covered > 3_000, "{family:?}: {covered}");
                assert!(
                    frame
                        .colour
                        .iter()
                        .any(|p| p[3] > 0 && p[0] > 40 && p[0].abs_diff(p[1]) < 10),
                    "dark material must retain lit surface detail"
                );
                assert!(
                    (0..frame.width as usize).all(|x| frame.colour[x][3] == 0
                        && frame.colour[(frame.height as usize - 1) * frame.width as usize + x][3]
                            == 0),
                    "top/bottom silhouette must fit"
                );
                assert!(
                    (0..frame.height as usize)
                        .all(|y| frame.colour[y * frame.width as usize][3] == 0
                            && frame.colour[(y + 1) * frame.width as usize - 1][3] == 0),
                    "left/right silhouette must fit"
                );
            }
            if let Ok(out) = std::env::var("MERCS_PROP_CAPTURE") {
                let out = std::path::Path::new(&out);
                std::fs::create_dir_all(out.join(format!("{family:?}"))).unwrap();
                let opening = if matches!(
                    family,
                    StockDisplay::Energy | StockDisplay::Ammunition | StockDisplay::Equipment
                ) {
                    std::f32::consts::PI - 0.55
                } else {
                    0.55
                };
                for index in 0..60 {
                    let frame = model.render(
                        (640, 240),
                        opening - index as f32 * std::f32::consts::TAU / 60.0,
                        0.25,
                    );
                    let png =
                        mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
                    if index == 0 {
                        std::fs::write(out.join(format!("{family:?}.png")), &png).unwrap();
                    }
                    std::fs::write(out.join(format!("{family:?}/{index:03}.png")), png).unwrap();
                }
            }
        }
    }
    #[test]
    fn malformed_derivatives_refuse_before_indexing() {
        let valid = include_bytes!("../../../assets/store-assets/runtime/01-laser.spm");
        assert!(StoreProp::decode(&valid[..15]).is_err());
        assert!(StoreProp::decode(&valid[..valid.len() - 1]).is_err());
        let mut bad = valid.to_vec();
        bad[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(StoreProp::decode(&bad).is_err());
        let mut bad = valid.to_vec();
        let len = bad.len();
        bad[len - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(StoreProp::decode(&bad).is_err());
        let mut bad = valid.to_vec();
        bad[48..52].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(StoreProp::decode(&bad).is_err());
    }
}
