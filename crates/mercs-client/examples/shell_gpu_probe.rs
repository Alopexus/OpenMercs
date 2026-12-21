//! Local proof/benchmark; no campaign route is replaced. No archive data ships.
#![allow(dead_code, unused_imports)]
#[path = "../src/battle_wear.rs"]
mod battle_wear;
#[path = "../src/bundled.rs"]
mod bundled;
#[path = "../src/flight_switch.rs"]
mod flight_switch;
#[path = "../src/hangar/mod.rs"]
mod hangar;
#[path = "../src/hardware.rs"]
mod hardware;
#[path = "../src/light_pick.rs"]
mod light_pick;
#[path = "../src/lit_split.rs"]
mod lit_split;
#[path = "../src/remake.rs"]
mod remake;
#[path = "../src/title_scene.rs"]
mod title_scene;
/// The one item of `reporting` the device's `hardware.rs` calls (ADR 0195:
/// the log's line for the adapter); a probe keeps no log.
mod reporting {
    pub fn note_adapter(_: &wgpu::AdapterInfo) {}
}
/// The one item of `flight_loading` the device's `hardware/remade.rs` and
/// `hardware/world.rs` call (ADR 0315: where a mission's load turns the
/// window's loop on Linux); a probe loads no mission.
mod flight_loading {
    pub fn breathe() {}
}
/// The one item of `resident_world` the device's `hardware/ground_noise.rs`
/// reads (the ground's variety cell, since `2bbb442a`): the shell's rooms
/// draw no ground, so the variety reads as off, its noise baked for no cell.
mod resident_world {
    pub mod terrain_variety {
        pub struct Settings {
            pub cell: f32,
        }

        impl Settings {
            pub fn from_env() -> Option<Self> {
                None
            }
        }
    }
}
use hardware::shell_world::{CameraLight, Mesh, Vertex, World, gpu_projection};
use mercs_render::{
    device::Device,
    math::{Mat4, Vec3},
    overlay::{Overlay, Rect},
    raster::Framebuffer,
};
use std::{collections::BTreeMap, path::PathBuf, time::Instant};

fn save(path: PathBuf, frame: Framebuffer) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(
        path,
        &frame.colour.into_iter().flatten().collect::<Vec<_>>(),
        frame.width,
        frame.height,
        image::ColorType::Rgba8,
    )?;
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let args: Vec<_> = std::env::args().skip(1).collect();
    let sid = args.first().map_or("mechbay", String::as_str);
    if !["mechbay", "dropship", "office", "spaceport"].contains(&sid) {
        return Err("unknown scene".into());
    }
    let width = args.get(1).map_or(Ok(1920), |v| v.parse::<u32>())?;
    let height = width * 9 / 16;
    if !(320..=3840).contains(&width) {
        return Err("width must be 320..3840".into());
    }
    let out = root
        .join("out/shell-environments-review/gpu-prototype")
        .join(sid);
    let mesh = Mesh::decode(&std::fs::read(out.join("environment.swm"))?)?;
    let camera: Vec<f32> = std::fs::read_to_string(out.join("camera.txt"))?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    if camera.len() != 35 {
        return Err("invalid camera contract".into());
    }
    let view = Mat4(camera[..16].try_into()?);
    let proj = Mat4(camera[16..32].try_into()?);
    let mut h = hardware::Hardware::headless(width, height)?;
    let mut world = World::new(&h)?;
    let environment = world.upload(&h, &mesh, None)?;
    let mut baked_surfaces = Vec::new();
    if let Ok(list) = std::fs::read_to_string(out.join("baked-samples.txt")) {
        for row in list.lines() {
            let names: Vec<_> = row.split_whitespace().collect();
            if names.len() != 2
                || names.iter().any(|s| {
                    !s.starts_with("baked-sample-") || s.contains(['/', '\\']) || s.contains("..")
                })
            {
                return Err("invalid baked sample manifest".into());
            }
            let mesh = Mesh::decode(&std::fs::read(out.join(names[0]))?)?;
            let image = image::open(out.join(names[1]))?.to_rgba8();
            baked_surfaces.push(world.upload(&h, &mesh, Some(&image))?);
        }
    }
    let mut residents = Vec::new();
    let mut mech_height = 0.;
    if sid == "mechbay" {
        let prj = std::env::var_os("MERCS_PRJ")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                root.join(
                    "ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ",
                )
            });
        let bytes = std::fs::read(prj)?;
        let preview = hangar::MechPreview::build(&bytes, "direwolf").ok_or("Dire Wolf missing")?;
        let (faces, sections, textures) = preview.shell_geometry();
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for f in faces {
            for p in &f.positions[..f.corners] {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(v);
                    hi[i] = hi[i].max(v);
                }
            }
        }
        let centre = [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5];
        mech_height = (hi[1] - lo[1]) / 100.;
        let mut groups: BTreeMap<Option<usize>, Mesh> = BTreeMap::new();
        for (f, section) in faces.iter().zip(sections) {
            let group = groups.entry(f.image).or_insert(Mesh {
                vertices: vec![],
                indices: vec![],
            });
            let points: Vec<_> = f.positions[..f.corners]
                .iter()
                .map(|p| {
                    Vec3::new(
                        (p.x - centre[0]) / 100.,
                        -(p.z - centre[2]) / 100.,
                        (p.y - centre[1]) / 100.,
                    )
                })
                .collect();
            if points.len() < 3 {
                continue;
            }
            let normal = points[1]
                .minus(points[0])
                .cross(points[2].minus(points[0]))
                .normalised();
            if normal.length() < 0.01 {
                continue;
            }
            let mut uv = f.texels[..f.corners].to_vec();
            if let Some(i) = f.image {
                if !f.texels_normalised {
                    mercs_render::texture::normalise_face(
                        &textures[i],
                        f.channel,
                        mercs_render::texture::SkyAnimation::STILL,
                        &mut uv,
                    );
                }
            }
            let start = group.vertices.len() as u32;
            for (p, uv) in points.iter().zip(uv) {
                group.vertices.push(Vertex {
                    position: [p.x, p.y, p.z],
                    normal: [normal.x, normal.y, normal.z],
                    colour: [
                        f32::from(f.albedo[0]) / 255.,
                        f32::from(f.albedo[1]) / 255.,
                        f32::from(f.albedo[2]) / 255.,
                        0.,
                    ],
                    uv,
                    section: section.map_or(255, u32::from),
                });
            }
            for i in 1..points.len() - 1 {
                group
                    .indices
                    .extend([start, start + i as u32, start + i as u32 + 1]);
            }
        }
        for (image, mesh) in groups {
            if mesh.indices.is_empty() {
                continue;
            }
            let tex = image.map(|i| {
                let t = &textures[i];
                let alpha = t.carries_alpha();
                image::RgbaImage::from_raw(
                    t.width as u32,
                    t.height as u32,
                    t.texels
                        .iter()
                        .flat_map(|p| {
                            [
                                p[0],
                                p[1],
                                p[2],
                                if alpha {
                                    mercs_render::texture::device_alpha(p[3])
                                } else {
                                    255
                                },
                            ]
                        })
                        .collect(),
                )
                .unwrap()
            });
            residents.push(world.upload(&h, &mesh, tex.as_ref())?);
        }
    }
    // Place the prototype practical inside the bay, below its opaque roof.
    let light_eye = Vec3::new(-4., 8., 14.);
    let target = Vec3::new(2., 18., 0.);
    let direction = target.minus(light_eye).normalised();
    let shadow = gpu_projection(Mat4::orthographic(32., 32., 0.1, 130.)).multiply(Mat4::look_at(
        light_eye,
        target,
        Vec3::new(0., 0., 1.),
    ));
    let mut frame = CameraLight {
        view_projection: gpu_projection(proj).multiply(view),
        shadow_projection: shadow,
        eye: camera[32..35].try_into()?,
        direction: [direction.x, direction.y, direction.z],
        key: [1.1, 0.65, 0.38],
        ambience: [0.; 4],
        ambient: [0.11, 0.13, 0.16],
        fog_density: 0.006,
        shadows: true,
    };
    let mut ui = Framebuffer::new(width, height);
    ui.clear_transparent();
    let mut overlay = Overlay::new(&mut ui);
    overlay.fill_rect(
        Rect {
            x: 20,
            y: 20,
            width: 680,
            height: 58,
        },
        [8, 12, 16, 205],
    );
    overlay.text(
        35,
        36,
        2,
        "SHELL GPU PROTOTYPE / WORLD SPACE",
        [225, 230, 235, 255],
    );
    let mut times = Vec::new();
    for iteration in 0..72 {
        let angle = if (64..68).contains(&iteration) {
            (iteration - 64) as f32 * std::f32::consts::FRAC_PI_2
        } else {
            0.
        };
        let (s, c) = angle.sin_cos();
        let pose = Mat4([c, -s, 0., 2., s, c, 0., 18., 0., 0., 1., 0., 0., 0., 0., 1.]);
        for m in &mut residents {
            m.casts_shadow = iteration != 70;
            m.pose(&h, pose, None)?;
        }
        frame.shadows = iteration != 71;
        let refs: Vec<_> = std::iter::once(&environment)
            .chain(baked_surfaces.iter())
            .chain(residents.iter())
            .collect();
        let start = Instant::now();
        h.begin_frame([0, 0, 0, 255])?;
        world.render(&mut h, &refs, &frame)?;
        h.screen(&ui, 1);
        h.present()?;
        h.wait()?;
        if (4..64).contains(&iteration) {
            times.push(start.elapsed().as_secs_f64() * 1000.);
        }
        if iteration == 63 || (64..68).contains(&iteration) || iteration >= 70 {
            let name = if iteration == 63 {
                "baseline".to_owned()
            } else if iteration == 70 {
                "no-mech-shadow".to_owned()
            } else if iteration == 71 {
                "no-shadow".to_owned()
            } else {
                format!("yaw-{}", (iteration - 64) * 90)
            };
            save(out.join(format!("{name}-{width}.png")), h.read_back()?)?;
            let ids = world.read_ids(&h)?;
            std::fs::write(
                out.join(format!("{name}-{width}-ids.u32")),
                ids.iter().flat_map(|i| i.to_le_bytes()).collect::<Vec<_>>(),
            )?;
        }
    }
    times.sort_by(f64::total_cmp);
    let uploads = environment.upload_bytes
        + residents
            .iter()
            .chain(baked_surfaces.iter())
            .map(|m| m.upload_bytes)
            .sum::<u64>();
    let tris = environment.triangles
        + residents
            .iter()
            .chain(baked_surfaces.iter())
            .map(|m| m.triangles)
            .sum::<u32>();
    let (ui_uploads, ui_composites) = h.screen_traffic();
    let report = format!(
        "{{\"scene\":\"{sid}\",\"width\":{width},\"height\":{height},\"triangles_per_base_pass\":{tris},\"base_draws\":{},\"shadow_draws\":{},\"initial_geometry_upload_bytes\":{uploads},\"per_frame_geometry_upload_bytes\":0,\"per_frame_uniform_bytes\":{},\"mech_height_m\":{mech_height},\"cpu_gpu_fenced_frame_median_ms\":{},\"cpu_gpu_fenced_frame_p95_ms\":{},\"samples\":60,\"ui_uploads\":{ui_uploads},\"ui_composites\":{ui_composites},\"timing_scope\":\"submit plus GPU completion and UI; excludes readback, model pose writes, loading and decoding; not isolated GPU timestamps or interactive FPS\",\"appearance\":\"geometry/default material prototype; final baking not complete\"}}",
        1 + residents.len() + baked_surfaces.len(),
        1 + residents.len() + baked_surfaces.len(),
        192 + 80 * residents.len(),
        times[30],
        times[57]
    );
    std::fs::write(out.join(format!("benchmark-{width}.json")), &report)?;
    std::fs::write(out.join("adapter.txt"), format!("{}", h.report))?;
    println!("{report}");
    Ok(())
}
