//! **The drawn relief, as pictures** (stream G, G4): `--probe ground-review`
//! renders a flight's ground from review cameras chosen from its own relief
//! and masks, headless, through the client's own frame: an overview from
//! 120 m over the player's spawn (the levels of detail and the fog out to
//! the floor's edge), the highest rise and the deepest dip of open relief
//! and its steepest slope within 1.2 km, and where the relief meets a road,
//! a structure's feet and an authored sheet's border (each the shape of its
//! kind near the spawn with the most relief round it).
//!
//! **Not one of the probes `all` runs**: it writes pictures, into
//! `MERCS_RENDER_OUT` (a fresh folder), and checks only that each view was
//! written. The ground detail is the flight's own (`MERCS_RELIEF=<strength>`
//! or the Gameplay row); the world renderer, the images and the textures are
//! the levers', as a self-test's. The HUD is off. The views' places are
//! printed, so a sheet can label them.

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, GROUND_ALBEDO, ViewMode, compose_hardware};
use mercs_render::camera;
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;

/// The frames' size.
const SIZE: (u32, u32) = (1920, 1080);

/// How far from the spawn a view looks first: 1.2 km; and then, where
/// there is no open relief so near, 4 km.
const SEARCH: f64 = 120_000.0;
const WIDE: f64 = 400_000.0;

/// One view: its name, where the camera stands and what it looks at.
pub(super) struct View {
    pub(super) name: &'static str,
    pub(super) eye: Vec3,
    pub(super) target: Vec3,
    pub(super) what: String,
}

/// The relief's height at `(x, z)`, zero where the simulation's relief is
/// flat or absent.
fn relief_at(client: &Client, x: f64, z: f64) -> f32 {
    client
        .runtime
        .support
        .relief()
        .and_then(|field| field.height_at(x as f32, z as f32))
        .unwrap_or(0.0)
}

/// The most relief, either way, on rings 50 to 120 m round `(x, z)`, and
/// the bearing it lies on.
fn relief_round(client: &Client, x: f64, z: f64) -> (f32, f64) {
    let mut best = (0.0f32, 0.0f64);
    for radius in [5_000.0, 8_000.0, 12_000.0] {
        for k in 0..16 {
            let bearing = f64::from(k) * std::f64::consts::TAU / 16.0;
            let h = relief_at(
                client,
                x + radius * bearing.sin(),
                z + radius * bearing.cos(),
            );
            if h.abs() > best.0.abs() {
                best = (h, bearing);
            }
        }
    }
    best
}

/// A camera standing `back` units from `target` on `bearing` (radians, as
/// `(sin, cos)` along `x` and `z`), `up` units over the relief there,
/// looking at `target`.
fn standing_off(client: &Client, target: Vec3, bearing: f64, back: f64, up: f32) -> Vec3 {
    let x = f64::from(target.x) + back * bearing.sin();
    let z = f64::from(target.z) + back * bearing.cos();
    Vec3::new(x as f32, relief_at(client, x, z).max(0.0) + up, z as f32)
}

/// The shape point of a kind with the most relief round it, near `spawn`,
/// and that relief's height and bearing.
fn busiest(
    client: &Client,
    points: impl Iterator<Item = [f64; 2]>,
    spawn: [f64; 2],
) -> Option<([f64; 2], f32, f64)> {
    let mut best: Option<([f64; 2], f32, f64)> = None;
    for p in points {
        if (p[0] - spawn[0]).hypot(p[1] - spawn[1]) > WIDE {
            continue;
        }
        let (h, bearing) = relief_round(client, p[0], p[1]);
        if best.is_none_or(|(_, b, _)| h.abs() > b.abs()) {
            best = Some((p, h, bearing));
        }
    }
    best
}

/// A fixed close view of the nearest large authored ground-material wall.
/// Cameras come from unchanged archive faces, so material/normal variants
/// inspect the same world point even when remade drawing is selected.
/// `shading_review` (N04) sweeps out from the same wall.
pub(super) fn material_wall(client: &Client) -> Option<View> {
    let keys = crate::resident_world::image_keys(&client.world);
    let recipes = mercs_texgen::cache::recipes_by_key().ok()?;
    let me = client.runtime.pilots[0].mech.position;
    client.world.faces.iter().filter_map(|face| {
        let key = keys.get(face.image?).copied().flatten()?;
        let recipe = recipes.get(&key)?;
        crate::slope_materials::choice(recipe)?;
        let raw = face.normal()?;
        if raw.length() < 1_000_000.0 { return None; }
        let normal = raw.normalised();
        let angle = normal.y.abs().clamp(0.0, 1.0).acos().to_degrees();
        if angle < 25.0 { return None; }
        let positions = face.live_positions();
        let count = positions.len() as f64;
        let centre = Vec3::new(
            (positions.iter().map(|p| f64::from(p.x)).sum::<f64>() / count) as f32,
            (positions.iter().map(|p| f64::from(p.y)).sum::<f64>() / count) as f32,
            (positions.iter().map(|p| f64::from(p.z)).sum::<f64>() / count) as f32,
        );
        let distance = (centre.x - me.x).hypot(centre.z - me.z);
        if distance > WIDE as f32 { return None; }
        Some((distance, View {
            name: "material-wall",
            eye: Vec3::new(centre.x + normal.x * 6_000.0, centre.y + normal.y * 6_000.0 + 1_000.0, centre.z + normal.z * 6_000.0),
            target: centre,
            what: format!("fixed authored {} wall, key {}, {:.2} degrees; material pair and smooth normals only change shading", recipe.name(), key.hex(), angle),
        }))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, view)| view)
}

/// The views of this flight's ground.
fn views(client: &Client) -> Vec<View> {
    let me = client.runtime.pilots[0].mech.position;
    let spawn = [f64::from(me.x), f64::from(me.z)];
    let heading = f64::from(client.runtime.pilots[0].mech.heading_degrees).to_radians();
    let mut views = vec![View {
        name: "overview",
        eye: Vec3::new(me.x, me.y + 12_000.0, me.z),
        target: Vec3::new(
            me.x + 60_000.0 * heading.sin() as f32,
            me.y - 3_000.0,
            me.z + 60_000.0 * heading.cos() as f32,
        ),
        what: "120 m over the spawn, along the player's heading".to_owned(),
    }];
    if let Some(wall) = material_wall(client) {
        views.push(wall);
    }
    // Open relief round the spawn every 16 m within 1.2 km, or every 50 m
    // within 4 km where there is none nearer (a map whose play area is all
    // sheets): the highest, the deepest and the steepest (over 8 m either
    // way).
    let support = &client.runtime.support;
    let (mut high, mut low, mut steep) = (None, None, None);
    for (search, step) in [(SEARCH, 1_600.0), (WIDE, 5_000.0)] {
        let n = (search / step) as i64;
        for j in -n..=n {
            for i in -n..=n {
                let (x, z) = (spawn[0] + i as f64 * step, spawn[1] + j as f64 * step);
                let h = relief_at(client, x, z);
                if h == 0.0 || support.height_at(x as f32, z as f32, h) != h {
                    continue;
                }
                if high.is_none_or(|(_, _, b)| h > b) {
                    high = Some((x, z, h));
                }
                if low.is_none_or(|(_, _, b)| h < b) {
                    low = Some((x, z, h));
                }
                let gx = relief_at(client, x + 800.0, z) - relief_at(client, x - 800.0, z);
                let gz = relief_at(client, x, z + 800.0) - relief_at(client, x, z - 800.0);
                let slope = gx.hypot(gz) / 1_600.0;
                if steep.is_none_or(|(_, _, _, s)| slope > s) {
                    steep = Some((x, z, f64::from(gx).atan2(f64::from(gz)), slope));
                }
            }
        }
        if high.is_some() || low.is_some() {
            break;
        }
    }
    // The rise against the sky from 120 m off, at a Mech's eye; the dip
    // from 100 m up its side; the steepest from 80 m down it, looking up.
    if let Some((x, z, h)) = high {
        let target = Vec3::new(x as f32, h + 200.0, z as f32);
        views.push(View {
            name: "rise",
            eye: standing_off(client, target, heading + 2.5, 12_000.0, 600.0),
            target,
            what: format!("the highest open relief, {:.1} m", h / 100.0),
        });
    }
    if let Some((x, z, h)) = low {
        let target = Vec3::new(x as f32, h, z as f32);
        views.push(View {
            name: "dip",
            eye: standing_off(client, target, heading + 2.5, 10_000.0, 600.0),
            target,
            what: format!("the deepest open relief, {:.1} m", h / 100.0),
        });
    }
    if let Some((x, z, uphill, slope)) = steep {
        let target = Vec3::new(x as f32, relief_at(client, x, z) + 200.0, z as f32);
        views.push(View {
            name: "steep",
            eye: standing_off(
                client,
                target,
                uphill + std::f64::consts::PI,
                8_000.0,
                400.0,
            ),
            target,
            what: format!(
                "the steepest, {:.1}°, looking up it",
                slope.atan().to_degrees()
            ),
        });
    }
    // Where the relief meets a road, a structure and a sheet.
    let census = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime);
    let inputs = census.inputs;
    let centroid = |t: &[[f64; 2]; 3]| {
        [
            (t[0][0] + t[1][0] + t[2][0]) / 3.0,
            (t[0][1] + t[1][1] + t[2][1]) / 3.0,
        ]
    };
    let roads = busiest(client, inputs.roads.iter().map(centroid), spawn);
    let boxes = busiest(
        client,
        inputs
            .boxes
            .iter()
            .map(|b| [(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0]),
        spawn,
    );
    let sheets = busiest(
        client,
        inputs.sheets.iter().flat_map(|t| t.iter().copied()),
        spawn,
    );
    for (name, found, what) in [
        ("road", roads, "a road"),
        ("structure", boxes, "a structure's feet"),
        ("sheet", sheets, "a sheet's border"),
    ] {
        let Some((p, h, bearing)) = found else {
            continue;
        };
        let target = Vec3::new(p[0] as f32, 200.0, p[1] as f32);
        views.push(View {
            name,
            // From the relief round it, at a Mech's eye, looking down its
            // fall to where the mask holds it flat.
            eye: standing_off(client, target, bearing, 10_000.0, 800.0),
            target,
            what: format!("{what}, relief {:.1} m beside it", h / 100.0),
        });
    }
    views
}

/// **Render the views** into `MERCS_RENDER_OUT`; how many were written,
/// and how many asked for.
pub fn run(client: &mut Client) -> (usize, usize) {
    let asked = views(client);
    render(client, &asked, "ground")
}

/// **Render `views` into `MERCS_RENDER_OUT`** as `<prefix>-<name>.png`,
/// headless through the client's own frame with the HUD off, and say
/// where each stood; how many were written of how many asked. The river
/// review's too.
pub(super) fn render(client: &mut Client, views: &[View], prefix: &str) -> (usize, usize) {
    let label = format!("{prefix} review");
    let Ok(folder) = std::env::var("MERCS_RENDER_OUT") else {
        println!("{label}: MERCS_RENDER_OUT names no folder");
        return (0, 0);
    };
    let folder = std::path::PathBuf::from(folder);
    if let Err(e) = std::fs::create_dir_all(&folder) {
        println!("{label}: {}: {e}", folder.display());
        return (0, 0);
    }
    let mut device = match Hardware::headless_filtered(SIZE.0, SIZE.1, TextureFilter::from_env()) {
        Ok(device) => device,
        Err(reason) => {
            println!("{label}: no device ({reason})");
            return (0, 0);
        }
    };
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade
        && let Err(reason) = remade.upload(&mut device)
    {
        println!("{label}: the device could not hold the remade Mechs ({reason})");
    }
    client.resident_world = crate::resident_world::upload(
        &client.world,
        &client.reach,
        client.ground.face(0.0, 0.0, GROUND_ALBEDO).as_ref(),
        client.world_assets.as_ref(),
        &crate::resident_world::actor_images::ActorImages::of(client),
        &mut device,
    );
    client.hud_off = true;
    let mut layer = Framebuffer::new(SIZE.0, SIZE.1);
    let mut written = 0;
    for view in views {
        client.review_camera = Some(camera::Placement::at(view.eye, view.target));
        let path = folder.join(format!("{prefix}-{}.png", view.name));
        let done = compose_hardware(&mut device, client, ViewMode::Chase, None, &mut layer)
            .and_then(|drawn| drawn.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back())
            .and_then(|frame| {
                let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
                std::fs::write(&path, png).map_err(|e| e.to_string())
            });
        match done {
            Ok(()) => {
                written += 1;
                println!(
                    "{label}: {} from ({:.0}, {:.0}, {:.0}) at ({:.0}, {:.0}, {:.0}): {}",
                    path.display(),
                    view.eye.x,
                    view.eye.y,
                    view.eye.z,
                    view.target.x,
                    view.target.y,
                    view.target.z,
                    view.what
                );
            }
            Err(e) => println!("{label}: {}: {e}", view.name),
        }
    }
    client.review_camera = None;
    client.hud_off = false;
    (written, views.len())
}
