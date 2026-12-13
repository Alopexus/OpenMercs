//! Local authoring diagnostic. Does not change the client or mission renderer.
#![allow(dead_code, unused_imports)]
#[path = "../src/battle_wear.rs"]
mod battle_wear;
#[path = "../src/bundled.rs"]
mod bundled;
#[path = "../src/flight_switch.rs"]
mod flight_switch;
#[path = "../src/hangar/mod.rs"]
mod hangar;
#[path = "../src/remake.rs"]
mod remake;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{DrawStats, Framebuffer, Lighting, PointLight, Reach};
use mercs_render::texture::SkyAnimation;
use std::{fs, io::Write, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var("MERCS_PROBE_OUT")?);
    fs::create_dir_all(&root)?;
    let bytes = fs::read(std::env::var("MERCS_PRJ")?)?;
    let requested = std::env::var("MERCS_PROBE_CHASSIS").unwrap_or_else(|_| {
        "commando,whitwort,vindicat,centurio,trebuche,timbrwlf,direwolf".to_owned()
    });
    let names: Vec<&str> = requested
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let export_only = std::env::var_os("MERCS_PROBE_EXPORT_ONLY").is_some();
    let export_textures = std::env::var_os("MERCS_PROBE_EXPORT_TEXTURES").is_some();
    for name in names {
        let mut scene = hangar::build_authored(&bytes, &[name.to_owned()]).ok_or("no chassis")?;
        scene.authored.clear();
        if scene.faces.is_empty() {
            eprintln!("{name}: no archive geometry resolved; skipped");
            continue;
        }
        if export_textures {
            let mut texture_rows = Vec::new();
            let used: std::collections::BTreeSet<_> =
                scene.faces.iter().filter_map(|f| f.image).collect();
            for i in used {
                let texture = &scene.images[i];
                let file = format!("{name}-texture-{i}.rgba");
                let raw: Vec<u8> = texture.texels.iter().flat_map(|p| *p).collect();
                fs::write(root.join(&file), raw)?;
                texture_rows.push(format!("{{\"index\":{i},\"width\":{},\"height\":{},\"carries_alpha\":{},\"file\":\"{file}\"}}", texture.width,texture.height,texture.carries_alpha()));
            }
            let mut face_rows = Vec::new();
            for face in &scene.faces {
                let mut uv = face.texels[..face.corners].to_vec();
                if let Some(i) = face.image {
                    if !face.texels_normalised {
                        mercs_render::texture::normalise_face(
                            &scene.images[i],
                            face.channel,
                            SkyAnimation::STILL,
                            &mut uv,
                        );
                    }
                }
                for pair in &mut uv {
                    for v in pair {
                        if !v.is_finite() {
                            *v = 0.0;
                        }
                    }
                }
                let image = face
                    .image
                    .map_or_else(|| "null".to_owned(), |i| i.to_string());
                face_rows.push(format!(
                    "{{\"image\":{image},\"albedo\":{:?},\"uv\":{uv:?}}}",
                    face.albedo
                ));
            }
            fs::write(
                root.join(format!("{name}-surfaces.json")),
                format!(
                    "{{\"policy\":\"LOCAL ORIGINAL TEXTURES ONLY; never ship with authored environments\",\"textures\":[{}],\"faces\":[{}]}}",
                    texture_rows.join(","),
                    face_rows.join(",")
                ),
            )?;
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for face in &scene.faces {
            for p in face.positions.iter().take(face.corners) {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(v);
                    hi[i] = hi[i].max(v);
                }
            }
        }
        let origin = [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5];
        let mut obj = fs::File::create(root.join(format!("{name}.obj")))?;
        writeln!(
            obj,
            "# LOCAL ARCHIVE REFERENCE ONLY. World -> Blender (x,-z,y)/100. No winding reversal."
        )?;
        let mut index = 1;
        for face in &mut scene.faces {
            for p in face.positions.iter_mut().take(face.corners) {
                p.x -= origin[0];
                p.y -= origin[1];
                p.z -= origin[2];
                writeln!(obj, "v {} {} {}", p.x / 100.0, -p.z / 100.0, p.y / 100.0)?;
            }
            write!(obj, "f")?;
            for i in 0..face.corners {
                write!(obj, " {}", index + i)?;
            }
            writeln!(obj)?;
            index += face.corners;
        }
        fs::write(
            root.join(format!("{name}-bounds.json")),
            format!(
                "{{\"chassis\":\"{name}\",\"height_m\":{},\"width_m\":{},\"depth_m\":{},\"faces\":{},\"recenter_from_bay_world_units\":[{},{},{}],\"authored_stand_world_units\":[{},{},{}],\"ground_method\":\"hangar feet_offset then measured sole plane; XZ bounds centre retains preview centring\"}}",
                (hi[1] - lo[1]) / 100.0,
                (hi[0] - lo[0]) / 100.0,
                (hi[2] - lo[2]) / 100.0,
                scene.faces.len(),
                origin[0],
                origin[1],
                origin[2],
                scene.stands[0].x,
                scene.stands[0].y,
                scene.stands[0].z
            ),
        )?;
        println!(
            "{name}: {} faces, height {} m",
            scene.faces.len(),
            (hi[1] - lo[1]) / 100.0
        );
        if export_only {
            continue;
        }
        if let Ok(contract) = fs::read_to_string(root.join("camera.txt")) {
            let v: Vec<f32> = contract
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<_, _>>()?;
            let convert = |i: usize| Vec3::new(v[i] * 100.0, v[i + 2] * 100.0, -v[i + 1] * 100.0);
            let eye = convert(0);
            let target = convert(3);
            let stand = convert(6);
            for angle in [0_i32, 90, 180, 270] {
                let yaw = (angle as f32).to_radians();
                let (s, c) = yaw.sin_cos();
                let faces: Vec<_> = scene
                    .faces
                    .iter()
                    .map(|f| {
                        let mut f = *f;
                        for p in f.positions.iter_mut().take(f.corners) {
                            let x = p.x;
                            let z = p.z;
                            p.x = x * c + z * s + stand.x;
                            p.y += stand.y;
                            p.z = -x * s + z * c + stand.z;
                        }
                        f
                    })
                    .collect();
                let size = (960, 540);
                let mut frame = Framebuffer::new(size.0, size.1);
                frame.colour.fill([0; 4]);
                let mvp =
                    Mat4::perspective(v[9].to_radians(), 16.0 / 9.0, v[10] * 100.0, v[11] * 100.0)
                        .multiply(Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0)));
                let started = std::time::Instant::now();
                {
                    let mut device =
                        mercs_render::software::SoftwareDevice::new(&mut frame, &scene.images);
                    {
                        let mut stage = mercs_render::submit::Stage::new(&mut device, size);
                        let lights = [
                            PointLight {
                                position: Vec3::new(-500.0, 1800.0, -1200.0),
                                radius: 2400.0,
                                colour: [0.25, 0.12, 0.06],
                                falloff: false,
                            },
                            PointLight {
                                position: Vec3::new(1000.0, 1700.0, -2200.0),
                                radius: 2400.0,
                                colour: [0.10, 0.16, 0.25],
                                falloff: false,
                            },
                        ];
                        stage.faces(
                            &mut DrawStats::default(),
                            mvp,
                            &faces,
                            Lighting {
                                ambient: 0.35,
                                directional: 0.3,
                                dynamic: &lights,
                                direction: Vec3::new(-0.4, 0.8, 0.2),
                                ..Lighting::default()
                            },
                            &scene.images,
                            SkyAnimation::default(),
                            Reach {
                                eye: Some(eye),
                                ..Reach::default()
                            },
                        );
                    }
                    mercs_render::device::Device::frame_boundary(&mut device);
                }
                let raw: Vec<u8> = frame.colour.iter().flat_map(|p| *p).collect();
                fs::write(root.join(format!("{name}-{angle}.rgba")), raw)?;
                let depth: Vec<u8> = frame.depth.iter().flat_map(|d| d.to_le_bytes()).collect();
                fs::write(root.join(format!("{name}-{angle}.depth")), depth)?;
                println!(
                    "render {name}/{angle}: {:.2} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    Ok(())
}
