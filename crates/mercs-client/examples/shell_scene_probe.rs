//! Native textured scene validation; game media and captures remain local.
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
#[path = "../src/shell_model.rs"]
mod shell_model;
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
use hardware::shell_world::scene::{Package, Scene};
use mercs_render::{
    device::Device,
    math::Mat4,
    overlay::{Overlay, Rect},
    raster::Framebuffer,
};
use std::{path::PathBuf, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let sid = args.first().map_or("mechbay", String::as_str);
    let width = args.get(1).map_or(Ok(1920), |s| s.parse::<u32>())?;
    if !matches!(sid, "mechbay" | "dropship" | "office" | "spaceport")
        || !(320..=3840).contains(&width)
    {
        return Err("invalid scene/width".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root
        .join("out/shell-environments-review/runtime-build")
        .join(sid);
    std::fs::create_dir_all(&out)?;
    let started = Instant::now();
    let package = Package::load(&root.join(format!("assets/shell-environments/{sid}/runtime")))?;
    let loaded = started.elapsed().as_secs_f64();
    let mut h = hardware::Hardware::headless(width, width * 9 / 16)?;
    let mut scene = Scene::upload(&h, package, 0.)?;
    let debug = std::env::var("MERCS_SHELL_DEBUG_SHADING")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    scene.world.debug_mode = debug;
    let reference = std::env::var("MERCS_SHELL_REFERENCE").as_deref() == Ok("1");
    let mut model = None;
    if sid == "mechbay" && !reference {
        let prj = std::env::var_os("MERCS_PRJ")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                root.join(
                    "ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ",
                )
            });
        let bytes = std::fs::read(prj)?;
        let preview = hangar::MechPreview::build(&bytes, "direwolf").ok_or("missing Dire Wolf")?;
        let m = shell_model::Model::upload(&scene.world, &h, &preview, true)?;
        for mesh in &m.meshes {
            mesh.pose(
                &h,
                Mat4([
                    1., 0., 0., 2., 0., 1., 0., 18., 0., 0., 1., 0., 0., 0., 0., 1.,
                ]),
                None,
            )?;
        }
        model = Some(m);
    }
    let review = args.iter().any(|a| a == "--review");
    let shots: Vec<_> = scene
        .manifest
        .actions
        .iter()
        .filter(|a| a.policy == "one_shot_hold")
        .map(|a| a.action.clone())
        .collect();
    let frames_dir = out.join("native-action-frames");
    if review {
        std::fs::create_dir_all(&frames_dir)?;
    }
    let mut times = Vec::new();
    for frame in 0..if review { 140 } else { 92 } {
        let now = frame as f64 * if review { 0.071 } else { 1. / 60. };
        if review && frame >= 14 && (frame - 14) % 28 == 0 {
            if let Some(action) = shots.get((frame - 14) / 28) {
                scene.trigger(action, now);
            }
        }
        scene.tick(&h, now);
        let camera = scene.camera(sid == "mechbay" && !reference);
        let mut meshes: Vec<_> = scene.meshes.iter().collect();
        if let Some(m) = &model {
            meshes.extend(m.meshes.iter());
        }
        let start = Instant::now();
        h.begin_frame([0, 0, 0, 255])?;
        scene.world.render(&mut h, &meshes, &camera)?;
        h.present()?;
        h.wait()?;
        if review {
            let image = h.read_back()?;
            image::save_buffer(
                frames_dir.join(format!("{frame:04}.png")),
                &image.colour.iter().flatten().copied().collect::<Vec<_>>(),
                width,
                width * 9 / 16,
                image::ColorType::Rgba8,
            )?;
        }
        if frame >= 32 {
            times.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    let image = h.read_back()?;
    image::save_buffer(
        out.join(format!(
            "native-{width}-debug{debug}{}.png",
            if reference { "-reference" } else { "" }
        )),
        &image.colour.iter().flatten().copied().collect::<Vec<_>>(),
        width,
        width * 9 / 16,
        image::ColorType::Rgba8,
    )?;
    if review {
        println!("Wrote 140 frames at 71 ms: {}", frames_dir.display());
        return Ok(());
    }
    let ids = scene.world.read_ids(&h)?;
    std::fs::write(
        out.join(format!("native-{width}-ids.u32")),
        ids.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
    )?;
    times.sort_by(f64::total_cmp);
    let report = serde_json::json!({"scene":sid,"width":width,"height":width*9/16,"median_submit_wait_ms":times[30],"p95_submit_wait_ms":times[57],"samples":60,"load_decode_mips_seconds":loaded,"texture_bytes":scene.meshes.iter().map(|m|m.texture_bytes).sum::<u64>(),"geometry_bytes":scene.meshes.iter().map(|m|m.upload_bytes).sum::<u64>(),"batches":scene.meshes.len(),"adapter":format!("{}",h.report),"scope":"HDR PBR, baked illumination, reflection probe, normal maps, bloom/display LUT and GPU completion; no production UI, loading or readback in timing"});
    std::fs::write(
        out.join(format!("performance-{width}.json")),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{report}");
    Ok(())
}
