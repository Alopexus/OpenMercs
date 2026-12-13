//! **The world's shading, as pictures from fixed cameras** (task N04):
//! `--probe shading-review` renders the same views whatever the levers, so
//! two runs that differ in one lever (the normals, the steep materials, the
//! sheets' levels, the scene light, a debug channel through
//! `MERCS_SHADING_DEBUG`) differ only in what that lever changes. The ground
//! detail may be off or on.
//!
//! The views: G4b's close view of the nearest large authored ground-material
//! wall, whose camera comes from unchanged archive faces; the overview 120 m
//! over the spawn; a Mech's-eye pair looking along the walls either side of
//! the player's heading; and **a distance sweep** straight out from the wall
//! through both of the sheets' level transitions (500-900 m and
//! 1400-2200 m), so a fault that depends on distance or level shows as a
//! frame sequence. `MERCS_REVIEW_VIEWS=name:ex,ey,ez,tx,ty,tz;...` adds fixed
//! cameras in archive units, and `MERCS_REVIEW_CLIP=<view>,<frames>,<ticks>`
//! renders one view again and again as the mission steps idle, a clip of
//! what moves (the dynamic lights), from `MERCS_REVIEW_CLIP_FROM=<tick>` if
//! that is set; `MERCS_REVIEW_FOLLOW=<slot>,<back>,<up>,<side>` (R18) moves
//! the clip's camera with AI slot `<slot>` instead, that far behind it
//! along its heading, above it and to its left, looking at its root (a
//! fighter's smoke from behind it); `MERCS_REVIEW_KILL=<slot>@<tick>`
//! (R17b) destroys that AI slot at that tick and prints the debris in the
//! air with each frame (a Mech's death, its cards and its wreck's
//! bursts). The HUD is off; each view's place and
//! the frame's dynamic lights are printed.
//!
//! **Not one of the probes `all` runs**: it writes pictures, into
//! `MERCS_RENDER_OUT` (a fresh folder), and checks only that each view was
//! written.

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, GROUND_ALBEDO, ViewMode, compose_hardware};
use mercs_app::runner::Simulation;
use mercs_render::camera;
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;

/// The frames' size.
const SIZE: (u32, u32) = (1920, 1080);

/// The sweep's distances from the wall, metres: inside the first level,
/// across its geomorph (500-900 m), between, across the second
/// (1400-2200 m), and past it.
pub const SWEEP_METRES: [f32; 16] = [
    60.0, 150.0, 300.0, 450.0, 550.0, 650.0, 750.0, 850.0, 950.0, 1_200.0, 1_500.0, 1_700.0,
    1_900.0, 2_100.0, 2_300.0, 2_600.0,
];

/// One view: its name, where the camera stands and what it looks at.
pub struct View {
    pub name: String,
    pub eye: Vec3,
    pub target: Vec3,
    pub what: String,
}

/// The cameras `MERCS_REVIEW_VIEWS` adds: `name:ex,ey,ez,tx,ty,tz`, `;`
/// between views, archive units. A malformed entry is reported and skipped.
#[must_use]
pub fn extra_views(word: Option<&str>) -> Vec<View> {
    let Some(word) = word else {
        return Vec::new();
    };
    word.split(';')
        .filter(|entry| !entry.trim().is_empty())
        .filter_map(|entry| {
            let (name, numbers) = entry.split_once(':')?;
            let v: Vec<f32> = numbers
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            let name = name.trim();
            let valid = v.len() == 6
                && v.iter().all(|x| x.is_finite())
                && !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !valid {
                println!("shading review: skipped a malformed view {entry:?}");
                return None;
            }
            Some(View {
                name: name.to_owned(),
                eye: Vec3::new(v[0], v[1], v[2]),
                target: Vec3::new(v[3], v[4], v[5]),
                what: "a fixed camera from MERCS_REVIEW_VIEWS".to_owned(),
            })
        })
        .collect()
}

/// The sweep out from `wall`: the eye on the line from the wall's target
/// through its own eye, at each of [`SWEEP_METRES`], the same height above
/// the line's slope as the close view.
#[must_use]
pub fn sweep(wall: &View) -> Vec<View> {
    let d = Vec3::new(
        wall.eye.x - wall.target.x,
        wall.eye.y - wall.target.y,
        wall.eye.z - wall.target.z,
    );
    let length = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    if length <= 0.0 {
        return Vec::new();
    }
    SWEEP_METRES
        .iter()
        .enumerate()
        .map(|(k, metres)| {
            let s = metres * 100.0 / length;
            View {
                name: format!("sweep-{k:02}-{metres:04.0}m"),
                eye: Vec3::new(
                    wall.target.x + d.x * s,
                    wall.target.y + d.y * s,
                    wall.target.z + d.z * s,
                ),
                target: wall.target,
                what: format!("{metres} m out from the wall along its close view"),
            }
        })
        .collect()
}

/// **`MERCS_REVIEW_TURNAROUND=<view>,...`** (ADR 0261, the lights' still
/// tool): in place of the review's views, views of the player's own Mech:
/// `front`, `quarter-a` and `quarter-b` (45 degrees either side of its
/// front), `side` (90), `back`, from 1.6 times its height and half its
/// height up; `far<metres>` (`far150`), from that far off 45 degrees from
/// its front and 8 m up, a seat's height; `seat`, from its own seat (the
/// cockpit's view).
pub const TURNAROUND_ENV: &str = "MERCS_REVIEW_TURNAROUND";

/// **`MERCS_REVIEW_LIGHT_PASSES=<pass>,...`** (ADR 0261): each view drawn
/// once a pass, `shading-<view>-<pass>.png`: `flown` (the lights as
/// flown), `none`, `all`, `bits` (five frames, `bit0` to `bit4`, each
/// lighting the lights whose number has that bit: a spot's number read
/// from which frames light it).
pub const PASSES_ENV: &str = "MERCS_REVIEW_LIGHT_PASSES";

/// The view word that draws from the player's own seat.
const SEAT: &str = "seat";

/// [`TURNAROUND_ENV`]'s views about the player at `me` facing `heading`
/// (radians), `height` its height in archive units.
fn turnaround(word: &str, me: Vec3, heading: f64, height: f32) -> Vec<View> {
    word.split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .filter_map(|w| {
            let (turn, metres, up) = match w {
                "front" => (0.0f64, None, None),
                "quarter-a" => (45.0, None, None),
                "quarter-b" => (-45.0, None, None),
                "side" => (90.0, None, None),
                "back" => (180.0, None, None),
                SEAT => {
                    return Some(View {
                        name: SEAT.to_owned(),
                        eye: me,
                        target: me,
                        what: "from its own seat".to_owned(),
                    });
                }
                _ => {
                    let metres: f32 = w.strip_prefix("far")?.parse().ok()?;
                    (45.0, Some(metres * 100.0), Some(800.0))
                }
            };
            let bearing = heading + turn.to_radians();
            let out = metres.unwrap_or(height * 1.6);
            let up = up.unwrap_or(height * 0.5);
            #[allow(clippy::cast_possible_truncation)]
            let (sin, cos) = (bearing.sin() as f32, bearing.cos() as f32);
            Some(View {
                name: w.to_owned(),
                eye: Vec3::new(me.x + out * sin, me.y + up, me.z + out * cos),
                target: Vec3::new(me.x, me.y + height * 0.5, me.z),
                what: format!(
                    "its own Mech, {turn:+.0} degrees off its front, {:.0} m out",
                    out / 100.0
                ),
            })
        })
        .collect()
}

/// The views of this flight's shading.
fn views(client: &Client) -> Vec<View> {
    let me = client.runtime.pilots[0].mech.position;
    let heading = f64::from(client.runtime.pilots[0].mech.heading_degrees).to_radians();
    if let Ok(word) = std::env::var(TURNAROUND_ENV) {
        let height =
            crate::hardware::mech_lights::height_of(&client.player_chassis).unwrap_or(1000.0);
        println!(
            "shading review: the turnaround of {} ({:.1} m high)",
            client.player_chassis,
            height / 100.0
        );
        return turnaround(&word, Vec3::new(me.x, me.y, me.z), heading, height);
    }
    let mut views = vec![View {
        name: "overview".to_owned(),
        eye: Vec3::new(me.x, me.y + 12_000.0, me.z),
        target: Vec3::new(
            me.x + 60_000.0 * heading.sin() as f32,
            me.y - 3_000.0,
            me.z + 60_000.0 * heading.cos() as f32,
        ),
        what: "120 m over the spawn, along the player's heading".to_owned(),
    }];
    // A Mech's eye, 8 m up, looking 35 degrees either side of the heading,
    // 400 m out and 15 m up: along the walls, as a pilot sees them.
    for (name, turn) in [("along-left", -35.0f64), ("along-right", 35.0)] {
        let bearing = heading + turn.to_radians();
        views.push(View {
            name: name.to_owned(),
            eye: Vec3::new(me.x, me.y + 800.0, me.z),
            target: Vec3::new(
                me.x + 40_000.0 * bearing.sin() as f32,
                me.y + 1_500.0,
                me.z + 40_000.0 * bearing.cos() as f32,
            ),
            what: format!("a Mech's eye, {turn:+.0} degrees off the heading"),
        });
    }
    if let Some(wall) = super::ground_review::material_wall(client) {
        let wall = View {
            name: wall.name.to_owned(),
            eye: wall.eye,
            target: wall.target,
            what: wall.what,
        };
        views.extend(sweep(&wall));
        views.push(wall);
    }
    let mut extra = extra_views(std::env::var("MERCS_REVIEW_VIEWS").ok().as_deref());
    // **Over the relief ground** (`MERCS_REVIEW_VIEWS_OVER_GROUND=1`, an
    // instrument): each fixed camera's two heights are taken above the
    // ground drawn under its eye and under its target, rounded to whole
    // units, so the place printed for the view is the place it stood and a
    // client without this lever can be stood there by the printed numbers.
    if std::env::var(OVER_GROUND_ENV).is_ok_and(|v| v.trim() == "1")
        && let Some(ground) = client.relief_ground.as_ref()
    {
        for view in &mut extra {
            for point in [&mut view.eye, &mut view.target] {
                let under = ground.drawn_height(f64::from(point.x), f64::from(point.z));
                point.y = (point.y + under).round();
            }
        }
    }
    views.extend(extra);
    views
}

/// `MERCS_REVIEW_VIEWS_OVER_GROUND=1`: `MERCS_REVIEW_VIEWS`' heights are
/// above the relief ground drawn under each point.
pub const OVER_GROUND_ENV: &str = "MERCS_REVIEW_VIEWS_OVER_GROUND";

/// L10: the centre of every remade terrain sheet triangle the mission
/// draws, in the world, for [`in_view_by_range`].
fn sheet_triangle_centres(client: &Client) -> Vec<Vec3> {
    let Some(assets) = client.world_assets.as_ref() else {
        return Vec::new();
    };
    assets
        .substitutes
        .iter()
        .filter(|s| s.package.sheet)
        .flat_map(|s| s.faces())
        .map(|f| {
            let [a, b, c] = [f.positions[0], f.positions[1], f.positions[2]];
            Vec3::new(
                (a.x + b.x + c.x) / 3.0,
                (a.y + b.y + c.y) / 3.0,
                (a.z + b.z + c.z) / 3.0,
            )
        })
        .collect()
}

/// L10: **how many remade sheet triangles a view looks at, by range**: those
/// whose centre lies within a 90-degree field about the view's line (a cone,
/// the frame's width), counted within 1.25 km (the Enhanced fog), 1.25 to
/// 2.5 km, 2.5 to 5 km and past; the count a level-of-detail mesh would cut.
fn in_view_by_range(centres: &[Vec3], view: &View) -> String {
    let forward = view.target.minus(view.eye).normalised();
    let cos = std::f32::consts::FRAC_PI_4.cos();
    let mut bands = [0usize; 4];
    for c in centres {
        let d = c.minus(view.eye);
        let length = d.dot(d).sqrt();
        if length <= 0.0 || d.dot(forward) < cos * length {
            continue;
        }
        let band = match length {
            l if l < 125_000.0 => 0,
            l if l < 250_000.0 => 1,
            l if l < 500_000.0 => 2,
            _ => 3,
        };
        bands[band] += 1;
    }
    format!(
        "remade sheet triangles in a 90-degree field: {} within 1.25 km, {} at 1.25-2.5 km, {} at 2.5-5 km, {} past 5 km ({} in all; {} in the mission)",
        bands[0],
        bands[1],
        bands[2],
        bands[3],
        bands.iter().sum::<usize>(),
        centres.len()
    )
}

/// **Render the views** into `MERCS_RENDER_OUT`; how many were written,
/// and how many asked for.
pub fn run(client: &mut Client) -> (usize, usize) {
    let Ok(folder) = std::env::var("MERCS_RENDER_OUT") else {
        println!("shading review: MERCS_RENDER_OUT names no folder");
        return (0, 0);
    };
    let folder = std::path::PathBuf::from(folder);
    if let Err(e) = std::fs::create_dir_all(&folder) {
        println!("shading review: {}: {e}", folder.display());
        return (0, 0);
    }
    let mut device = match Hardware::headless_filtered(SIZE.0, SIZE.1, TextureFilter::from_env()) {
        Ok(device) => device,
        Err(reason) => {
            println!("shading review: no device ({reason})");
            return (0, 0);
        }
    };
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade
        && let Err(reason) = remade.upload(&mut device)
    {
        println!("shading review: the device could not hold the remade Mechs ({reason})");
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
    let channel = crate::hardware::image_look::shading_debug();
    println!("shading review: debug channel {channel} (MERCS_SHADING_DEBUG; 0 draws the scene)");
    let views = views(client);
    stage_impacts(client, &views);
    // The frame's dynamic lights, each a box with no falloff: what lights a
    // face whose centre is inside it.
    let lights = client.point_lights();
    println!(
        "shading review: {} dynamic lights (MERCS_LIGHTS=off clears them)",
        lights.len()
    );
    for light in &lights {
        println!(
            "shading review: light at ({:.0}, {:.0}, {:.0}), box half-side {:.0}, colour {:?}",
            light.position.x, light.position.y, light.position.z, light.radius, light.colour
        );
    }
    archive_census(client, &lights);
    let sheet_centres = sheet_triangle_centres(client);
    // L13: the reach census (`MERCS_REVIEW_CENSUS=1`): every body and actor
    // once, then per view what each kind hands the device.
    let census = std::env::var(CENSUS_ENV)
        .is_ok_and(|v| v.trim() == "1")
        .then(|| super::reach_census::Prepared::of(client));
    if census.is_some() {
        for line in super::reach_census::listing(client) {
            println!("{line}");
        }
    }
    let mut layer = Framebuffer::new(SIZE.0, SIZE.1);
    let mut written = 0;
    let passes: Vec<(String, u32)> = std::env::var(PASSES_ENV)
        .map(|word| {
            use crate::hardware::mech_lights::{ALL, AS_FLOWN, BIT, NONE};
            word.split(',')
                .map(str::trim)
                .flat_map(|w| match w {
                    "flown" => vec![(w.to_owned(), AS_FLOWN)],
                    "none" => vec![(w.to_owned(), NONE)],
                    "all" => vec![(w.to_owned(), ALL)],
                    "bits" => (0..5).map(|k| (format!("bit{k}"), BIT + k)).collect(),
                    _ => Vec::new(),
                })
                .collect()
        })
        .unwrap_or_default();
    let shots: Vec<(&View, Option<&(String, u32)>)> = views
        .iter()
        .flat_map(|view| {
            if passes.is_empty() {
                vec![(view, None)]
            } else {
                passes.iter().map(|pass| (view, Some(pass))).collect()
            }
        })
        .collect();
    for (view, pass) in shots {
        let seat = view.name == SEAT && std::env::var(TURNAROUND_ENV).is_ok();
        client.review_camera = (!seat).then(|| camera::Placement::at(view.eye, view.target));
        if let Some((_, choice)) = pass {
            crate::hardware::mech_lights::select(*choice);
        }
        if !sheet_centres.is_empty() {
            println!(
                "shading review: {}: {}",
                view.name,
                in_view_by_range(&sheet_centres, view)
            );
        }
        if let Some(prepared) = &census {
            for line in super::reach_census::view(client, prepared, &view.name) {
                println!("{line}");
            }
        }
        let path = folder.join(match pass {
            Some((word, _)) => format!("shading-{}-{word}.png", view.name),
            None => format!("shading-{}.png", view.name),
        });
        let mode = if seat {
            ViewMode::Cockpit
        } else {
            ViewMode::Chase
        };
        let done = compose_hardware(&mut device, client, mode, None, &mut layer)
            .and_then(|drawn| drawn.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back())
            .and_then(|frame| {
                let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
                std::fs::write(&path, png).map_err(|e| e.to_string())
            });
        if census.is_some()
            && let Some(line) = super::reach_census::dressing(client, &view.name)
        {
            println!("{line}");
            for line in super::reach_census::dressing_detail(client, &view.name) {
                println!("{line}");
            }
        }
        match done {
            Ok(()) => {
                written += 1;
                println!(
                    "shading review: {} from ({:.0}, {:.0}, {:.0}) at ({:.0}, {:.0}, {:.0}): {}",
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
            Err(e) => println!("shading review: {}: {e}", view.name),
        }
    }
    // **A clip from one fixed camera** (`MERCS_REVIEW_CLIP`): the mission
    // stepped idle between frames, so what changes is what moves in it, the
    // dynamic lights coming and going.
    let mut asked = views.len() * passes.len().max(1);
    if let Some((name, frames, ticks)) = clip(std::env::var("MERCS_REVIEW_CLIP").ok().as_deref())
        && let Some(view) = views.iter().find(|v| v.name == name)
    {
        // **At named ticks** (`MERCS_REVIEW_CLIP_AT`, G10): one frame at each
        // mission tick listed, in place of the clip's even spacing.
        let at = clip_at(std::env::var(CLIP_AT_ENV).ok().as_deref());
        let frames = at.as_ref().map_or(frames, Vec::len);
        asked += frames;
        let idle = mercs_app::input::ActionState::default();
        let followed = follow(std::env::var(FOLLOW_ENV).ok().as_deref());
        // **Beside a path task's node** (`MERCS_REVIEW_FOLLOW_PATH`): the
        // camera that far from it along the world's axes, looking at it.
        let beside = follow(std::env::var(FOLLOW_PATH_ENV).ok().as_deref());
        let place = |client: &Client| {
            let beside = beside.and_then(|(index, dx, dy, dz)| {
                let task = client.sim.runtime.path_tasks.get(index)?;
                task.motion.pose()?;
                let baked = task.load_inverse.orthogonal_inverse().apply([0.0; 3]);
                let node = task.carried.apply(baked).map(|v| v as f32);
                let target = Vec3::new(node[0], node[1] + 1_000.0, node[2]);
                let eye = Vec3::new(node[0] + dx, node[1] + dy, node[2] + dz);
                Some(camera::Placement::at(eye, target))
            });
            if let Some(placement) = beside {
                return placement;
            }
            followed
                .and_then(|(slot, back, up, side)| {
                    let mech = &client.sim.runtime.ai.get(slot)?.mech;
                    let (sin, cos) = mech.heading_degrees.to_radians().sin_cos();
                    let root = mech.spec.vertical_extent - mech.spec.rest_height;
                    let target =
                        Vec3::new(mech.position.x, mech.position.y + root, mech.position.z);
                    // `(cos, -sin)` in plan is to its left here (facing +Z, +X is left).
                    let eye = Vec3::new(
                        target.x - back * sin + side * cos,
                        target.y + up,
                        target.z - back * cos - side * sin,
                    );
                    Some(camera::Placement::at(eye, target))
                })
                .unwrap_or_else(|| camera::Placement::at(view.eye, view.target))
        };
        client.review_camera = Some(place(client));
        // **From a later tick** (`MERCS_REVIEW_CLIP_FROM`, G9): the mission
        // stepped idle, unseen, to that tick before the clip's first frame,
        // so a late event (spa2's carrier leaving at 7,826) is filmed densely.
        if let Some(from) = clip_from(std::env::var(CLIP_FROM_ENV).ok().as_deref()) {
            while client.sim.runtime.tick < from {
                client.step(&idle);
                client.leave_cockpit_due();
            }
            client.review_camera = Some(place(client));
            println!("shading review: clip {name} starts at tick {from}");
        }
        let first = client.sim.runtime.tick;
        let kill = kill_at(std::env::var(KILL_ENV).ok().as_deref());
        for k in 0..frames {
            let steps = at.as_ref().map_or(ticks, |at| {
                usize::try_from(at[k] - client.sim.runtime.tick).unwrap_or(0)
            });
            for _ in 0..steps {
                // **A Mech's death on cue** (`MERCS_REVIEW_KILL`, R17b): the
                // slot's centre torso structure to nothing, as G13's script
                // destroys an actor, so the clip films its death and its
                // wreck's burning bursts of debris.
                if let Some((slot, tick)) = kill
                    && client.sim.runtime.tick == tick
                    && let Some(actor) = client.sim.runtime.ai.get_mut(slot)
                {
                    let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
                    actor.mech.sections[centre].internal = 0.0;
                    println!("shading review: clip {name} AI {slot} destroyed at tick {tick}");
                }
                client.step(&idle);
                client.leave_cockpit_due();
                client.review_camera = Some(place(client));
            }
            // **The registry pass, after the steps**, as the frame driver
            // runs it, so a clip shows the animated images move (E5: the
            // smoke and fire cards, the billboard; the effects' frames).
            client.effect_animation.update(
                &client.sim.runtime.effects,
                &client.effects,
                client.sim.runtime.tick,
            );
            let path = folder.join(format!("shading-clip-{name}-{k:03}.png"));
            let done = compose_hardware(&mut device, client, ViewMode::Chase, None, &mut layer)
                .and_then(|drawn| drawn.ok_or_else(|| "the device skipped the frame".to_owned()))
                .and_then(|_| device.read_back())
                .and_then(|frame| {
                    let png =
                        mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
                    std::fs::write(&path, png).map_err(|e| e.to_string())
                });
            match done {
                Ok(()) => {
                    written += 1;
                    println!(
                        "shading review: clip {name} frame {k} after {} ticks, at tick {}: {} \
                         dynamic lights",
                        client.sim.runtime.tick - first,
                        client.sim.runtime.tick,
                        client.point_lights().len()
                    );
                    if kill.is_some() {
                        let effects = &client.sim.runtime.effects;
                        let cards = effects
                            .live()
                            .filter(|e| e.index == mercs_sim::effects::BURST_INDEX)
                            .collect::<Vec<_>>();
                        let highest = cards
                            .iter()
                            .map(|e| e.position.y)
                            .chain(effects.hidden_cards().map(|(_, p)| p.y))
                            .fold(f32::NEG_INFINITY, f32::max);
                        println!(
                            "shading review: clip {name} frame {k} debris: {} cards ({} flying), \
                             {} hidden and flying, {} parts, {} clouds, highest card y {:.0}, \
                             rule {:?}, roof {:?} ({} casts, {} bounces)",
                            cards.len(),
                            cards.iter().filter(|e| e.mover.is_some()).count(),
                            effects.hidden_movers(),
                            effects.parts().len(),
                            effects.clouds().len(),
                            highest,
                            effects.debris_gravity(),
                            effects.debris_roof(),
                            effects.roof_tally().casts,
                            effects.roof_tally().bounces
                        );
                    }
                    // Each AI actor where it stands (G9: spa2's Merc Mechs
                    // in their cages, dropped and landed).
                    if std::env::var("MERCS_REVIEW_ACTORS").is_ok_and(|v| v == "1") {
                        for (slot, actor) in client.sim.runtime.ai.iter().enumerate() {
                            let p = actor.mech.position;
                            println!(
                                "shading review: clip {name} frame {k} actor {slot} at ({:.0}, \
                                 {:.0}, {:.0}) supported {} caged {}",
                                p.x,
                                p.y,
                                p.z,
                                actor.mech.supported,
                                client.sim.runtime.cage_drops.caged(actor.actor_index)
                            );
                        }
                    }
                    // Each path task's node where it has been carried
                    // (`RULE` 109: dou1scn1's dropship over its mountains).
                    if std::env::var(PATHS_ENV).is_ok_and(|v| v == "1") {
                        for line in path_lines(&client.sim.runtime) {
                            println!("shading review: clip {name} frame {k} {line}");
                        }
                    }
                }
                Err(e) => println!("shading review: clip {name} frame {k}: {e}"),
            }
        }
    }
    // The relief ground's cut over these views' tiles (relief-cliffs).
    let [raised, turned, walkable] = crate::hardware::terrain::cut_census();
    println!(
        "relief ground: cut census: {raised} raised cells in the tiles taken up, {turned} cut along the contour, {walkable} of those with a triangle under 40 degrees in the simulation's own cut"
    );
    client.review_camera = None;
    client.hud_off = false;
    // The gate's figures for these views (`MERCS_LIGHT_GATE_STATS=1`).
    crate::hardware::world::light_gate::flush();
    (written, asked)
}

/// A face's span: the longest distance between two of its corners.
fn span(face: &mercs_render::raster::Face) -> f32 {
    let corners = face.live_positions();
    let mut most = 0.0f32;
    for (i, a) in corners.iter().enumerate() {
        for b in &corners[i + 1..] {
            let d = Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z);
            most = most.max((d.x * d.x + d.y * d.y + d.z * d.z).sqrt());
        }
    }
    most
}

/// **The archive's faces this flight draws** (wave 5, D5, Q9): the world's
/// faces the resident world does not draw remade, binned by span, and how
/// many of them a light's box holds by the stage's rule (the face's centre)
/// and how many straddle a box's side (a corner on each side of it, the
/// faces that switch whole as a light comes and goes), with the
/// placements holding the most faces over 50 m.
fn archive_census(client: &Client, lights: &[mercs_render::raster::PointLight]) {
    let world = &client.world;
    let remade = |i: usize| {
        client
            .resident_world
            .as_ref()
            .is_some_and(|r| r.drawn_remade(i))
    };
    let inside = |light: &mercs_render::raster::PointLight, p: &Vec3| {
        (light.position.x - p.x).abs() <= light.radius
            && (light.position.y - p.y).abs() <= light.radius
            && (light.position.z - p.z).abs() <= light.radius
    };
    let mut bins = [0usize; 4];
    let (mut archive, mut drawn_remade, mut held, mut straddling, mut straddling_large) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut large = vec![false; world.faces.len()];
    for (i, face) in world.faces.iter().enumerate() {
        if remade(i) {
            drawn_remade += 1;
            continue;
        }
        archive += 1;
        let metres = span(face) / 100.0;
        let bin = match metres {
            m if m < 10.0 => 0,
            m if m < 50.0 => 1,
            m if m < 200.0 => 2,
            _ => 3,
        };
        bins[bin] += 1;
        large[i] = metres >= 50.0;
        let corners = face.live_positions();
        let n = corners.len().max(1) as f32;
        let centre = corners.iter().fold(Vec3::new(0.0, 0.0, 0.0), |c, p| {
            Vec3::new(c.x + p.x / n, c.y + p.y / n, c.z + p.z / n)
        });
        if lights.iter().any(|l| inside(l, &centre)) {
            held += 1;
        }
        let crosses = lights.iter().any(|l| {
            let ins = corners.iter().filter(|p| inside(l, p)).count();
            ins > 0 && ins < corners.len()
        });
        if crosses {
            straddling += 1;
            straddling_large += usize::from(large[i]);
        }
    }
    println!(
        "shading review: archive census: {archive} of the world's {} faces drawn from the archive ({drawn_remade} drawn remade); spans under 10 m {}, 10-50 m {}, 50-200 m {}, over 200 m {}; centres in a light's box {held}; straddling a box's side {straddling} ({straddling_large} of them over 50 m)",
        world.faces.len(),
        bins[0],
        bins[1],
        bins[2],
        bins[3]
    );
    let mut by_placement: Vec<(usize, f32, String)> = world
        .placement_faces
        .iter()
        .filter_map(|((resource, key), range)| {
            let faces = range
                .clone()
                .filter(|&i| large.get(i).copied().unwrap_or(false));
            let (count, widest) = faces.fold((0usize, 0.0f32), |(n, w), i| {
                (n + 1, w.max(span(&world.faces[i]) / 100.0))
            });
            (count > 0).then(|| (count, widest, format!("{resource}#{key}")))
        })
        .collect();
    by_placement.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
    let mut placed = vec![false; world.faces.len()];
    for range in world.placement_faces.values() {
        for i in range.clone() {
            if let Some(p) = placed.get_mut(i) {
                *p = true;
            }
        }
    }
    let total_large = large.iter().filter(|l| **l).count();
    let unplaced = large
        .iter()
        .zip(&placed)
        .filter(|(l, p)| **l && !**p)
        .count();
    println!(
        "shading review: archive faces over 50 m: {total_large}, {unplaced} in no placement; the placements with most: {}",
        by_placement
            .iter()
            .take(12)
            .map(|(n, w, name)| format!("{name} {n} (widest {w:.0} m)"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// Where `MERCS_REVIEW_IMPACTS` stages its impacts: `x,y,z` in archive
/// units, or `<view>@<ahead>,<across>,<up>` in metres from that view's
/// target, `ahead` along the camera's level heading, `across` that heading
/// turned a quarter clockwise seen from above, `up` straight up; `;`
/// between impacts. A malformed entry or an unknown view is reported and
/// skipped.
#[must_use]
pub fn impact_points(word: Option<&str>, views: &[View]) -> Vec<Vec3> {
    let Some(word) = word else {
        return Vec::new();
    };
    word.split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let (view, numbers) = match entry.split_once('@') {
                Some((name, rest)) => (Some(views.iter().find(|v| v.name == name.trim())), rest),
                None => (None, entry),
            };
            let v: Vec<f32> = numbers
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            if v.len() != 3 || !v.iter().all(|x| x.is_finite()) {
                println!("shading review: skipped a malformed impact {entry:?}");
                return None;
            }
            let Some(view) = view else {
                return Some(Vec3::new(v[0], v[1], v[2]));
            };
            let Some(view) = view else {
                println!("shading review: skipped an impact at an unknown view {entry:?}");
                return None;
            };
            let (dx, dz) = (view.target.x - view.eye.x, view.target.z - view.eye.z);
            let level = (dx * dx + dz * dz).sqrt();
            let (ax, az) = if level > 0.0 {
                (dx / level, dz / level)
            } else {
                (0.0, 1.0)
            };
            let [ahead, across, up] = [v[0] * 100.0, v[1] * 100.0, v[2] * 100.0];
            Some(Vec3::new(
                view.target.x + ax * ahead + az * across,
                view.target.y + up,
                view.target.z + az * ahead - ax * across,
            ))
        })
        .collect()
}

/// **Impacts staged for the views** (wave 5, D5): each a missile's impact
/// (the PPC's where the mission binds no missile's), a lit effect, at a
/// point [`impact_points`] reads from `MERCS_REVIEW_IMPACTS`, so a fixed
/// camera sees the lights' edges cross the faces it looks at.
fn stage_impacts(client: &mut Client, views: &[View]) {
    let points = impact_points(std::env::var("MERCS_REVIEW_IMPACTS").ok().as_deref(), views);
    for at in points {
        let at = mercs_sim::movement::Vector3 {
            x: at.x,
            y: at.y,
            z: at.z,
        };
        let mut outcome = client.runtime.effects.spawn(3, at, None);
        if !matches!(outcome, mercs_sim::effects::SpawnOutcome::Created(_)) {
            outcome = client.runtime.effects.spawn(6, at, None);
        }
        println!(
            "shading review: an impact staged at ({:.0}, {:.0}, {:.0}): {outcome:?}",
            at.x, at.y, at.z
        );
    }
}

/// `MERCS_REVIEW_FOLLOW_PATH=<task>,<x>,<y>,<z>`: the clip's camera moves
/// with that path task's node, that far from it along the world's axes,
/// archive units, looking at it (`RULE` 109: beside dou1scn1's dropship as
/// it crosses its mountains). Read as [`follow`] reads its four numbers.
pub const FOLLOW_PATH_ENV: &str = "MERCS_REVIEW_FOLLOW_PATH";

/// `MERCS_REVIEW_PATHS=1`: print every posed path task with each frame of
/// a clip: where its node is, its `RULE` 109 lift, and how far the node
/// stands over the terrain under it.
pub const PATHS_ENV: &str = "MERCS_REVIEW_PATHS";

/// [`PATHS_ENV`]'s lines: for each path task that has a pose, its node in
/// the world, the lift it is carried by, **its clearance over the highest
/// terrain sheet under its footprint** (the centre and two rings of eight,
/// at half and the whole of the radius its profile holds clear; `none` over
/// no sheet) and over the highest relief at the same points (`none` where
/// the relief is level or not laid).
#[must_use]
pub fn path_lines(runtime: &mercs_sim::mission_runtime::MissionRuntime) -> Vec<String> {
    let support = &runtime.support;
    runtime
        .path_tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| task.motion.pose().is_some() && !task.unposed)
        .map(|(index, task)| {
            let baked = task.load_inverse.orthogonal_inverse().apply([0.0; 3]);
            let node = task.carried.apply(baked);
            let radius = task
                .clearance
                .as_ref()
                .map_or_else(|| task.footprint(), |profile| profile.radius);
            let mut top: Option<f32> = None;
            let mut relief: Option<f32> = None;
            let mut ask = |x: f64, z: f64| {
                if let Some(height) = support.terrain_top(x as f32, z as f32) {
                    top = Some(top.map_or(height, |best| best.max(height)));
                }
                if let Some(height) = support
                    .relief()
                    .and_then(|field| field.height_at(x as f32, z as f32))
                {
                    relief = Some(relief.map_or(height, |best| best.max(height)));
                }
            };
            ask(node[0], node[2]);
            for ring in [0.5, 1.0] {
                for step in 0..8 {
                    let angle = f64::from(step) * std::f64::consts::FRAC_PI_4;
                    ask(
                        node[0] + radius * ring * angle.cos(),
                        node[2] + radius * ring * angle.sin(),
                    );
                }
            }
            let over = |height: Option<f32>| {
                height.map_or_else(
                    || "none".to_owned(),
                    |height| format!("{:.1} m", (node[1] - f64::from(height)) / 100.0),
                )
            };
            format!(
                "path {index} node at ({:.0}, {:.0}, {:.0}) lift {:.1} m, over the terrain under \
                 its {:.0} m footprint {}, over the relief under it {}, ended {}",
                node[0],
                node[1],
                node[2],
                task.lift / 100.0,
                radius / 100.0,
                over(top),
                over(relief),
                task.motion.ended(),
            )
        })
        .collect()
}

/// `MERCS_REVIEW_CLIP=<view>,<frames>,<ticks>`: the named view's clip, that
/// many frames, that many ticks apart.
#[must_use]
pub fn clip(word: Option<&str>) -> Option<(String, usize, usize)> {
    let mut parts = word?.split(',').map(str::trim);
    let name = parts.next().filter(|n| !n.is_empty())?.to_owned();
    let frames = parts
        .next()?
        .parse()
        .ok()
        .filter(|f| (1..=600).contains(f))?;
    let ticks = parts
        .next()?
        .parse()
        .ok()
        .filter(|t| (1..=1_000).contains(t))?;
    Some((name, frames, ticks))
}

/// `MERCS_REVIEW_CENSUS=1`: print the reach census (L13,
/// `super::reach_census`) for every view: each body and actor once, then what
/// each kind of mesh hands the device and how much of it the frustum holds.
pub const CENSUS_ENV: &str = "MERCS_REVIEW_CENSUS";

/// `MERCS_REVIEW_CLIP_FROM=<tick>`: the mission tick a clip's first frame
/// waits for.
pub const CLIP_FROM_ENV: &str = "MERCS_REVIEW_CLIP_FROM";

/// `MERCS_REVIEW_FOLLOW=<slot>,<back>,<up>,<side>` (R18): the clip's
/// camera moves with that AI slot, archive units behind, above and to the
/// left of its root.
pub const FOLLOW_ENV: &str = "MERCS_REVIEW_FOLLOW";

/// [`FOLLOW_ENV`]'s slot and offsets; anything malformed is none.
#[must_use]
pub fn follow(word: Option<&str>) -> Option<(usize, f32, f32, f32)> {
    let parts: Vec<&str> = word?.split(',').map(str::trim).collect();
    let [slot, back, up, side] = parts.as_slice() else {
        return None;
    };
    Some((
        slot.parse().ok()?,
        back.parse().ok().filter(|v: &f32| v.is_finite())?,
        up.parse().ok().filter(|v: &f32| v.is_finite())?,
        side.parse().ok().filter(|v: &f32| v.is_finite())?,
    ))
}

/// `MERCS_REVIEW_KILL=<slot>@<tick>` (R17b): the clip destroys that AI
/// slot at that mission tick, its centre torso structure to nothing, and
/// prints the debris in the air with every frame.
pub const KILL_ENV: &str = "MERCS_REVIEW_KILL";

/// [`KILL_ENV`]'s slot and tick; anything malformed is none.
#[must_use]
pub fn kill_at(word: Option<&str>) -> Option<(usize, i32)> {
    let (slot, tick) = word?.split_once('@')?;
    Some((
        slot.trim().parse().ok()?,
        tick.trim().parse().ok().filter(|t: &i32| *t >= 0)?,
    ))
}

/// `MERCS_REVIEW_CLIP_AT=<tick>,<tick>,...`: the mission ticks a clip's
/// frames are taken at (G10: gra1 at ticks 1 and 300), ascending.
pub const CLIP_AT_ENV: &str = "MERCS_REVIEW_CLIP_AT";

/// [`CLIP_AT_ENV`]'s ticks: one to 600 of them, each from 1 to a day of
/// ticks, strictly ascending; anything else is no list.
#[must_use]
pub fn clip_at(word: Option<&str>) -> Option<Vec<i32>> {
    let ticks: Vec<i32> = word?
        .split(',')
        .map(|t| t.trim().parse().ok())
        .collect::<Option<_>>()?;
    let valid = (1..=600).contains(&ticks.len())
        && ticks.iter().all(|t| (1..=181 * 86_400).contains(t))
        && ticks.windows(2).all(|pair| pair[0] < pair[1]);
    valid.then_some(ticks)
}

/// [`CLIP_FROM_ENV`]'s tick, from 1 to a day of ticks.
#[must_use]
pub fn clip_from(word: Option<&str>) -> Option<i32> {
    word?
        .trim()
        .parse()
        .ok()
        .filter(|t| (1..=181 * 86_400).contains(t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_views_parse_and_reject_malformed_entries() {
        let views = extra_views(Some(
            "wall-a:1,2,3,4,5,6; bad:1,2,3 ;x y:1,2,3,4,5,6;;b:0,0,0,1,1,1",
        ));
        let names: Vec<_> = views.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["wall-a", "b"]);
        assert_eq!(views[0].eye, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(views[0].target, Vec3::new(4.0, 5.0, 6.0));
        assert!(extra_views(None).is_empty());
    }

    #[test]
    fn impacts_stage_at_points_or_about_a_views_target() {
        let views = [View {
            name: "wall".to_owned(),
            eye: Vec3::new(0.0, 500.0, 0.0),
            target: Vec3::new(0.0, 0.0, 10_000.0),
            what: String::new(),
        }];
        let points = impact_points(
            Some("1,2,3; wall@10,0,0; wall@0,5,2 ;nowhere@1,1,1; 1,2"),
            &views,
        );
        assert_eq!(points.len(), 3, "{points:?}");
        assert_eq!(points[0], Vec3::new(1.0, 2.0, 3.0));
        // Ten metres beyond the target along the level heading (+z).
        assert_eq!(points[1], Vec3::new(0.0, 0.0, 11_000.0));
        // Five metres across (the heading turned clockwise from above: +x
        // for +z) and two up.
        assert_eq!(points[2], Vec3::new(500.0, 200.0, 10_000.0));
        assert!(impact_points(None, &views).is_empty());
    }

    #[test]
    fn a_clip_names_its_view_frames_and_ticks() {
        assert_eq!(
            clip(Some("along-right, 90, 6")),
            Some(("along-right".to_owned(), 90, 6))
        );
        assert_eq!(clip(Some("along-right,0,6")), None);
        assert_eq!(clip(Some(",3,6")), None);
        assert_eq!(clip(Some("a,3")), None);
        assert_eq!(clip(None), None);
        assert_eq!(clip_from(Some(" 7600 ")), Some(7_600));
        assert_eq!(clip_from(Some("0")), None);
        assert_eq!(clip_from(Some("soon")), None);
        assert_eq!(clip_from(None), None);
    }

    #[test]
    fn a_clip_at_named_ticks_takes_an_ascending_list() {
        assert_eq!(clip_at(Some("1, 300")), Some(vec![1, 300]));
        assert_eq!(clip_at(Some("300,1")), None, "not ascending");
        assert_eq!(clip_at(Some("0,300")), None, "tick 0 is before any step");
        assert_eq!(clip_at(Some("1,x")), None);
        assert_eq!(clip_at(None), None);
    }

    #[test]
    fn a_kill_names_a_slot_and_a_tick() {
        assert_eq!(kill_at(Some("0@600")), Some((0, 600)));
        assert_eq!(kill_at(Some(" 3 @ 1200 ")), Some((3, 1200)));
        assert_eq!(kill_at(Some("0@-1")), None);
        assert_eq!(kill_at(Some("0,600")), None);
        assert_eq!(kill_at(None), None);
    }

    #[test]
    fn the_sweep_crosses_both_level_transitions_on_one_line() {
        let wall = View {
            name: "w".to_owned(),
            eye: Vec3::new(600.0, 1_000.0, 6_000.0),
            target: Vec3::new(0.0, 0.0, 0.0),
            what: String::new(),
        };
        let frames = sweep(&wall);
        assert_eq!(frames.len(), SWEEP_METRES.len());
        let distance =
            |v: &View| (v.eye.x * v.eye.x + v.eye.y * v.eye.y + v.eye.z * v.eye.z).sqrt();
        for (frame, metres) in frames.iter().zip(SWEEP_METRES) {
            assert!((distance(frame) - metres * 100.0).abs() < 1.0);
            assert_eq!(frame.target, wall.target);
        }
        for band in [(500.0, 900.0), (1_400.0, 2_200.0)] {
            assert!(
                SWEEP_METRES
                    .iter()
                    .filter(|m| **m > band.0 && **m < band.1)
                    .count()
                    >= 2,
                "two frames inside {band:?}"
            );
        }
    }
}
