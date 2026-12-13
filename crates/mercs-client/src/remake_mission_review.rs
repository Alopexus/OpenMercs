//! `--selftest-remake-mission`: **the player's remade Mech in a mission, as
//! pictures**, headless (ADR 0043, build order step 4).
//!
//! Flies the scene the arguments name with the Mech `--mech` names, powered,
//! and stands a review camera round the player's Mech from several sides,
//! standing and mid-stride. Each view is written with the archive's Mech and
//! with the remade one under each of the trial's four looks: the recovered
//! law's `abs` or a clamp at the terminator, each with and without the sun's
//! highlight. `MERCS_REMAKE_REVIEW` names the folder, which should be a fresh
//! one; `MERCS_MECHS=remade` must be set or there is nothing remade to show.
use mercs_app::input::ActionState;
use mercs_app::replay::Recorder;
use mercs_app::session::Session;
use mercs_render::camera;
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;

use crate::hardware::Hardware;
use crate::hardware::remade::Look;
use crate::{Client, ViewMode, compose_hardware};

/// The looks, named as the files are: the recovered law's `abs` or not, and
/// the highlight's strength, at the reference's glass; the rest the levers'.
const LOOKS: [(&str, bool, f32); 4] = [
    ("classic", true, 0.0),
    ("clamped", false, 0.0),
    ("classic-highlight", true, 1.0),
    ("clamped-highlight", false, 1.0),
];

fn looks() -> Vec<(&'static str, Look)> {
    let base = crate::remake_mission::look_from_env();
    LOOKS
        .iter()
        .map(|&(name, recovered_law, highlight)| {
            (
                name,
                Look {
                    recovered_law,
                    highlight,
                    glass: 1.0,
                    ..base
                },
            )
        })
        .collect()
}

/// The views: a name, the camera's bearing in degrees, from the Mech's nose
/// or (`true`) from the way to the sun, its distance in Mech heights, and the
/// height it looks at and from, in Mech heights. The two by the sun are where
/// the lighting trial shows: the sunlit side, and the highlight looking into
/// the sun.
///
/// A negative distance and height are world units, not Mech heights: the
/// last view, **from the seat of a Mech standing 60 m off** (ADR 0265's
/// stills), its eye 8.5 m up.
const VIEWS: [(&str, bool, f32, f32, f32, f32); 9] = [
    ("front-left", false, 35.0, 2.2, 0.55, 0.75),
    ("left", false, 90.0, 2.2, 0.55, 0.6),
    ("back", false, 180.0, 2.2, 0.55, 0.7),
    ("front-right", false, -35.0, 2.2, 0.55, 0.75),
    ("thigh-close", false, 70.0, 0.95, 0.42, 0.45),
    ("cockpit-close", false, 20.0, 0.8, 0.85, 0.95),
    ("sun-behind", true, 0.0, 2.2, 0.55, 0.9),
    ("into-sun", true, 180.0, 2.2, 0.55, 0.6),
    ("seat-60m", false, 25.0, -6000.0, 0.5, -850.0),
];

/// The glass set (`MERCS_REMAKE_REVIEW_SET=glass`): the windscreen at eye
/// level, from below and from above, and the head from the front.
const GLASS_VIEWS: [(&str, bool, f32, f32, f32, f32); 4] = [
    ("glass-level", false, 20.0, 0.8, 0.88, 0.9),
    ("glass-below", false, 10.0, 1.1, 0.9, 0.35),
    ("glass-above", false, 25.0, 0.9, 0.85, 1.35),
    ("head-front", false, 0.0, 1.6, 0.75, 0.85),
];

/// The glass set's looks: the lever's, or with `MERCS_REMAKE_REVIEW_GLASS`
/// (`1,0.7,0.5`) one a strength, named `glass-<strength>`.
fn glass_looks() -> Vec<(&'static str, Look)> {
    let base = crate::remake_mission::look_from_env();
    let Ok(list) = std::env::var("MERCS_REMAKE_REVIEW_GLASS") else {
        return vec![("remade", base)];
    };
    list.split(',')
        .filter_map(|v| v.trim().parse::<f32>().ok())
        .map(|glass| {
            let name: &'static str = Box::leak(format!("glass-{glass}").into_boxed_str());
            (name, Look { glass, ..base })
        })
        .collect()
}

fn advance(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    held: ActionState,
    frames: u32,
) {
    for _ in 0..frames {
        let stepped = session.frame(client, recorder, 16_667, held);
        if let mercs_app::session::Frame::Stepped(due) = stepped {
            client.sky.advance(due);
        }
    }
}

fn write(
    device: &mut Hardware,
    client: &Client,
    layer: &mut Framebuffer,
    path: &std::path::Path,
) -> Result<(), String> {
    compose_hardware(device, client, ViewMode::Chase, None, layer)?
        .ok_or("the device skipped the frame")?;
    let frame = device.read_back()?;
    image::RgbaImage::from_raw(
        frame.width,
        frame.height,
        frame.colour.as_flattened().to_vec(),
    )
    .ok_or("a frame of the wrong size")?
    .save(path)
    .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    device: &mut Hardware,
    layer: &mut Framebuffer,
) {
    let Ok(folder) = std::env::var("MERCS_REMAKE_REVIEW") else {
        println!("remake review: MERCS_REMAKE_REVIEW names no folder");
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    if let Err(e) = std::fs::create_dir_all(&folder) {
        println!("remake review: {}: {e}", folder.display());
        return;
    }
    if std::env::var("MERCS_REMAKE_REVIEW_SET").is_ok_and(|v| v == "gait") {
        client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
        gait(client, session, recorder, device, layer, &folder);
        return;
    }
    if std::env::var("MERCS_REMAKE_REVIEW_SET").is_ok_and(|v| v == "actors") {
        client.hud_off = true;
        client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
        actors(client, session, recorder, device, layer, &folder);
        return;
    }
    if client.remade.is_none() {
        println!(
            "remake review: nothing is drawn remade here (MERCS_MECHS=remade, and a package for the chassis)"
        );
        return;
    }
    client.hud_off = true;
    client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    if std::env::var("MERCS_REMAKE_REVIEW_SET").is_ok_and(|v| v == "ai") {
        ai(client, session, recorder, device, layer, &folder);
        return;
    }
    if std::env::var("MERCS_REMAKE_REVIEW_SET").is_ok_and(|v| v == "damage") {
        damage(client, session, recorder, device, layer, &folder);
        return;
    }
    let height = client
        .models
        .get(&client.player_chassis)
        .map_or(900.0, |model| model.height());
    let still = ActionState::default();
    let walking = ActionState {
        throttle: 1.0,
        ..ActionState::default()
    };
    // `MERCS_REMAKE_REVIEW_WALK` frames of walking before the second pose,
    // which picks the moment of the stride.
    let walk: u32 = std::env::var("MERCS_REMAKE_REVIEW_WALK")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(150);
    // `MERCS_REMAKE_REVIEW_SET=glass`: the glass views, standing, in the
    // look the lever gives (clamped, highlighted by default) beside the
    // archive's canopy.
    let glass = std::env::var("MERCS_REMAKE_REVIEW_SET").is_ok_and(|v| v == "glass");
    let (views, looks, poses): (&[_], Vec<(&str, Look)>, &[_]) = if glass {
        (&GLASS_VIEWS, glass_looks(), &[("standing", still, 90)])
    } else {
        (
            &VIEWS,
            looks(),
            &[("standing", still, 90), ("walking", walking, walk)],
        )
    };
    // `MERCS_REMAKE_REVIEW_VISORS=all`: each view once a windscreen coating.
    let visors: Vec<Option<String>> = if std::env::var("MERCS_REMAKE_REVIEW_VISORS").is_ok() {
        crate::remake::visors()
            .map(|v| v.visors.iter().map(|v| Some(v.name.clone())).collect())
            .unwrap_or_default()
    } else {
        vec![None]
    };
    for &(pose, held, frames) in poses {
        advance(client, session, recorder, held, frames);
        let mech = &client.runtime.pilots[0].mech;
        let (at, heading) = (
            Vec3::new(mech.position.x, mech.position.y, mech.position.z),
            mech.heading_degrees,
        );
        // Where it stands, for a fixed camera's profile on it
        // (`MERCS_SELFTEST_CAMERA`, ADR 0265's cost).
        println!(
            "remake review: {pose}, the player at ({:.0}, {:.0}, {:.0}) heading {heading:.1}",
            at.x, at.y, at.z
        );
        // The mission's light travels along `direction`; the sun is the other way.
        let light = mercs_render::raster::Lighting::default().direction;
        let sun = (-light.x).atan2(-light.z).to_degrees();
        for &(view, by_sun, bearing, distance, look_at, from) in views {
            let from_nose = if by_sun { sun } else { heading };
            let way = camera::direction(from_nose + bearing, 0.0);
            let target = Vec3::new(at.x, at.y + height * look_at, at.z);
            let units = |share: f32| if share < 0.0 { -share } else { height * share };
            let eye = Vec3::new(
                at.x + way.x * units(distance),
                at.y + units(from),
                at.z + way.z * units(distance),
            );
            client.review_camera = Some(camera::Placement::at(eye, target));
            let remade = client.remade.take();
            let name = folder.join(format!("{pose}-{view}-archive.png"));
            if let Err(e) = write(device, client, layer, &name) {
                println!("remake review: {e}");
            }
            client.remade = remade;
            for &(look_name, look) in &looks {
                device.set_remade_look(look);
                for visor in &visors {
                    let label = match visor {
                        Some(visor) => format!("{look_name}-visor-{visor}"),
                        None => look_name.to_owned(),
                    };
                    if let Some(remade) = client.remade.as_mut() {
                        remade.player_visor = visor.clone();
                    }
                    let name = folder.join(format!("{pose}-{view}-{label}.png"));
                    if let Err(e) = write(device, client, layer, &name) {
                        println!("remake review: {e}");
                    }
                }
            }
        }
    }
    client.review_camera = None;
    println!("remake review: written to {}", folder.display());
}

/// **The lance, as pictures**: a mission built from a career's launch
/// (`campaign::selftest_remake_lance`), let settle, then a camera before the
/// player and each mate in the player's group: the whole Mech, its thigh (the
/// number and the insignia) and its head (the windscreen). No shot of them
/// together: a launch spawns the mates at their formation slots, thousands
/// of units apart. Each written remade and archive, into
/// `MERCS_REMAKE_REVIEW`.
pub fn lance(mut client: Client, bytes: &[u8]) {
    let Ok(folder) = std::env::var("MERCS_REMAKE_REVIEW") else {
        println!("remake lance: MERCS_REMAKE_REVIEW names no folder");
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _ = std::fs::create_dir_all(&folder);
    let mut device = match crate::hardware::Hardware::headless_filtered(
        crate::frame_width(),
        crate::frame_height(),
        crate::hardware::TextureFilter::from_env(),
    ) {
        Ok(device) => device,
        Err(reason) => {
            println!("remake lance: no hardware device: {reason}");
            return;
        }
    };
    device.upload_images(&client.world.images);
    match &client.remade {
        Some(remade) => {
            if let Err(reason) = remade.upload(&mut device) {
                println!("remake lance: the device could not hold the remade Mechs: {reason}");
            }
        }
        None => println!("remake lance: nothing is drawn remade (MERCS_MECHS=remade)"),
    }
    let _ = bytes;
    let mut layer = Framebuffer::new(crate::frame_width(), crate::frame_height());
    let mut session = Session::new(mercs_app::clock::StepAccumulator::new(
        mercs_app::SIMULATION_STEP_MICROSECONDS,
        64,
    ));
    let mut recorder = Recorder::new(0);
    client.hud_off = true;
    client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    advance(
        &mut client,
        &mut session,
        &mut recorder,
        ActionState::default(),
        240,
    );
    let group = client.runtime.pilots[0].group;
    let mut company: Vec<usize> = client.runtime.pilots[0].actor_index.into_iter().collect();
    company.extend(
        client
            .runtime
            .ai
            .iter()
            .filter(|actor| actor.group == group)
            .map(|actor| actor.actor_index),
    );
    let height = client
        .models
        .get(&client.player_chassis)
        .map_or(900.0, |model| model.height());
    let mut shots: Vec<(String, camera::Placement)> = Vec::new();
    for (at, &index) in company.iter().enumerate() {
        let (position, heading, _) = client.live_placement_with_pitch(index);
        let name = if at == 0 {
            "player".to_owned()
        } else {
            format!("mate-{at}")
        };
        let chassis = client.actor_chassis.get(index).cloned().unwrap_or_default();
        println!("remake lance: {name} is actor {index}, a {chassis}");
        // The whole Mech, its left thigh (the number and the insignia) and
        // its head (the windscreen): a bearing from its nose, a distance and
        // the heights looked at and from, in Mech heights.
        for (shot, bearing, distance, look_at, from) in [
            ("whole", 30.0, 1.9, 0.55, 0.8),
            ("thigh", 70.0, 0.95, 0.42, 0.45),
            ("head", 15.0, 0.8, 0.88, 0.92),
        ] {
            let way = camera::direction(heading + bearing, 0.0);
            let target = Vec3::new(position.x, position.y + height * look_at, position.z);
            let eye = Vec3::new(
                position.x + way.x * height * distance,
                position.y + height * from,
                position.z + way.z * height * distance,
            );
            shots.push((format!("{name}-{shot}"), camera::Placement::at(eye, target)));
        }
    }
    for (name, placement) in shots {
        client.review_camera = Some(placement);
        if let Err(e) = write(
            &mut device,
            &client,
            &mut layer,
            &folder.join(format!("{name}-remade.png")),
        ) {
            println!("remake lance: {e}");
        }
        let remade = client.remade.take();
        if let Err(e) = write(
            &mut device,
            &client,
            &mut layer,
            &folder.join(format!("{name}-archive.png")),
        ) {
            println!("remake lance: {e}");
        }
        client.remade = remade;
    }
    println!("remake lance: written to {}", folder.display());
}

/// **The AI's remade Mechs, as pictures** (`MERCS_REMAKE_REVIEW_SET=ai`): each
/// AI actor drawn remade, outside the player's group, pictured whole, at its
/// thigh and at its head, remade and archive, and what it wears printed
/// beside it: its team, the original scheme the mission's `CAMO` table gives
/// the team and the authored one that maps to, its number (its formation
/// slot) and where its insignia came from.
fn ai(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    device: &mut Hardware,
    layer: &mut Framebuffer,
    folder: &std::path::Path,
) {
    advance(client, session, recorder, ActionState::default(), 90);
    let group = client.runtime.pilots[0].group;
    let actors: Vec<(usize, i32)> = client
        .runtime
        .ai
        .iter()
        .filter(|actor| actor.group != group)
        .map(|actor| (actor.actor_index, actor.formation_slot))
        .collect();
    let mut shown = 0;
    for (index, slot) in actors {
        let Some(chassis) = client.drawn_chassis(index).map(str::to_owned) else {
            continue;
        };
        let Some(mission) = client.remade.as_ref().filter(|m| m.draws(&chassis)) else {
            continue;
        };
        let team = client.team_of_actor(index);
        let dress = mission.dress(
            index,
            client.is_company_actor(index),
            false,
            team,
            Some(slot),
        );
        let original = team.and_then(|t| mission.team_scheme(t));
        let source = team
            .and_then(|t| mission.insignia_source.get(&t))
            .cloned()
            .unwrap_or_else(|| "none".into());
        let name = format!("ai-{index}");
        println!(
            "remake ai: {name}, a {chassis}, team {team:?}, original scheme {original:?} -> {}, \
             number {:?}, insignia {source}, visor {}",
            dress.scheme,
            dress.number,
            dress
                .visor
                .clone()
                .unwrap_or_else(|| crate::remake::default_visor_for(&chassis))
        );
        let height = client
            .models
            .get(&chassis)
            .map_or(900.0, |model| model.height());
        let (position, heading, _) = client.live_placement_with_pitch(index);
        for (shot, bearing, distance, look_at, from) in [
            ("whole", 30.0, 1.9, 0.55, 0.8),
            ("thigh", 70.0, 0.95, 0.42, 0.45),
            ("head", 15.0, 0.8, 0.88, 0.92),
        ] {
            let way = camera::direction(heading + bearing, 0.0);
            let target = Vec3::new(position.x, position.y + height * look_at, position.z);
            let eye = Vec3::new(
                position.x + way.x * height * distance,
                position.y + height * from,
                position.z + way.z * height * distance,
            );
            client.review_camera = Some(camera::Placement::at(eye, target));
            for archive in [false, true] {
                let remade = if archive { client.remade.take() } else { None };
                let label = if archive { "archive" } else { "remade" };
                let path = folder.join(format!("{name}-{shot}-{label}.png"));
                if let Err(e) = write(device, client, layer, &path) {
                    println!("remake ai: {e}");
                }
                if archive {
                    client.remade = remade;
                }
            }
        }
        shown += 1;
    }
    client.review_camera = None;
    println!(
        "remake ai: {shown} AI Mechs drawn remade, written to {}",
        folder.display()
    );
}

/// **The planted gait in the mission, as pictures** (`RULE` 83, M1b):
/// `MERCS_REMAKE_REVIEW_SET=gait`. The player walks (throttle full, turning
/// a little) with every Mech's walk stepped each frame as the window's loop
/// steps it, for `MERCS_REMAKE_REVIEW_WALK` frames (default 600); then two
/// strips of eight stills five frames apart, the player walking on: its own
/// legs from the left at their height (`player-NN.png`), and the AI Mech
/// walking fastest from its side (`enemy-NN.png`). Run it under
/// `MERCS_MECH_GAIT=planted` and `=recovered` into two folders to compare.
/// Each still is the hardware device's, remade where the mission draws a
/// chassis remade.
fn gait(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    device: &mut Hardware,
    layer: &mut Framebuffer,
    folder: &std::path::Path,
) {
    let walking = ActionState {
        throttle: 1.0,
        turn: 0.15,
        ..ActionState::default()
    };
    let step = |client: &mut Client, session: &mut Session, recorder: &mut Recorder| {
        // The walks are stepped from the player's eye, never the review
        // camera's: the ladder would let the player's walk go when the
        // camera stood by a distant enemy.
        client.review_camera = None;
        let stepped = session.frame(client, recorder, 16_667, walking);
        if let mercs_app::session::Frame::Stepped(due) = stepped {
            client.sky.advance(due);
        }
        #[allow(clippy::cast_precision_loss)]
        let time =
            client.runtime.tick as f64 / f64::from(mercs_assets::gait::seed::TICKS_PER_SECOND);
        let eye = client.placement(ViewMode::Cockpit).eye;
        client.step_mech_gaits(time, eye);
    };
    let frames: u32 = std::env::var("MERCS_REMAKE_REVIEW_WALK")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(600);
    let start: Vec<(usize, mercs_sim::movement::Vector3)> = client
        .runtime
        .ai
        .iter()
        .map(|a| (a.actor_index, a.mech.position))
        .collect();
    for _ in 0..frames.saturating_sub(60) {
        step(client, session, recorder);
    }
    let before: Vec<(usize, mercs_sim::movement::Vector3)> = client
        .runtime
        .ai
        .iter()
        .map(|a| (a.actor_index, a.mech.position))
        .collect();
    for _ in 0..60.min(frames) {
        step(client, session, recorder);
    }
    // The AI Mech that moved furthest over the last second, alive.
    let group = client.runtime.pilots[0].group;
    let enemy = client
        .runtime
        .ai
        .iter()
        .filter(|a| {
            // A walking Mech: not a vehicle, a turret or an emplacement, and
            // a chassis with feet.
            a.group != group
                && !a.mech.destroyed
                && !a.mech.is_emplacement()
                && !a.mech.is_shared_family_vehicle()
                && !a.mech.turns_about_mount()
                && client
                    .actor_chassis
                    .get(a.actor_index)
                    .and_then(|c| client.models.get(c))
                    .is_some_and(|m| !m.foot_parts().is_empty())
        })
        .filter_map(|a| {
            let from = before.iter().find(|(i, _)| *i == a.actor_index)?.1;
            let d = (a.mech.position.x - from.x).hypot(a.mech.position.z - from.z);
            Some((a.actor_index, d))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let moved_at_all = client
        .runtime
        .ai
        .iter()
        .filter(|a| {
            start.iter().any(|(i, p)| {
                *i == a.actor_index
                    && (a.mech.position.x - p.x).hypot(a.mech.position.z - p.z) > 1.0
            })
        })
        .count();
    println!(
        "remake gait: gait {:?}, the player a {}, {} AI Mechs moved, the fastest {:?}",
        crate::mech_gait::chosen(),
        client.player_chassis,
        moved_at_all,
        enemy
    );
    client.hud_off = true;
    let player_height = client
        .models
        .get(&client.player_chassis)
        .map_or(900.0, |model| model.height());
    for k in 0..8 {
        for _ in 0..5 {
            step(client, session, recorder);
        }
        let mech = &client.runtime.pilots[0].mech;
        let at = Vec3::new(mech.position.x, mech.position.y, mech.position.z);
        client.review_camera = Some(around(
            at,
            mech.heading_degrees,
            player_height,
            (90.0, 1.6, 0.3, 0.3),
        ));
        let path = folder.join(format!("player-{k:02}.png"));
        if let Err(e) = write(device, client, layer, &path) {
            println!("remake gait: {e}");
        }
        if let Some((index, _)) = enemy
            && let Some(chassis) = client.drawn_chassis(index).map(str::to_owned)
        {
            let height = client
                .models
                .get(&chassis)
                .map_or(900.0, |model| model.height());
            let (position, heading, _) = client.live_placement_with_pitch(index);
            client.review_camera = Some(around(position, heading, height, (90.0, 1.6, 0.3, 0.3)));
            let path = folder.join(format!("enemy-{k:02}.png"));
            if let Err(e) = write(device, client, layer, &path) {
                println!("remake gait: {e}");
            }
        }
    }
    client.review_camera = None;
    println!(
        "remake gait: {} plants raised, written to {}",
        client.mech_gaits.raised,
        folder.display()
    );
}

/// A camera round a point: a bearing from `heading`, a distance, and the
/// heights looked at and from, all in Mech heights.
fn around(
    at: Vec3,
    heading: f32,
    height: f32,
    (bearing, distance, look_at, from): (f32, f32, f32, f32),
) -> camera::Placement {
    let way = camera::direction(heading + bearing, 0.0);
    let target = Vec3::new(at.x, at.y + height * look_at, at.z);
    let eye = Vec3::new(
        at.x + way.x * height * distance,
        at.y + height * from,
        at.z + way.z * height * distance,
    );
    camera::Placement::at(eye, target)
}

/// Write the frame the review camera sees, remade and archive.
fn both(
    client: &mut Client,
    device: &mut Hardware,
    layer: &mut Framebuffer,
    folder: &std::path::Path,
    name: &str,
) {
    for archive in [false, true] {
        let remade = if archive { client.remade.take() } else { None };
        let label = if archive { "archive" } else { "remade" };
        let path = folder.join(format!("{name}-{label}.png"));
        if let Err(e) = write(device, client, layer, &path) {
            println!("remake damage: {e}");
        }
        if archive {
            client.remade = remade;
        }
    }
}

/// **The archive actors' remade albedo, as pictures**
/// (`MERCS_REMAKE_REVIEW_SET=actors`, T4a, ADR 0047 section 11): one actor
/// of each chassis the mission draws from the archive, the player's
/// included, from its front quarter, with the sun behind the camera, and
/// close to its flank; each view written with the stage's originals
/// (`-original`) and with the remade albedo (`-remade`) from the same
/// camera on the same device. Needs `MERCS_TEXTURES=remade` and, so the
/// frames hold every albedo, `MERCS_TEXTURES_WAIT=1`.
fn actors(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    device: &mut Hardware,
    layer: &mut Framebuffer,
    folder: &std::path::Path,
) {
    advance(client, session, recorder, ActionState::default(), 90);
    let (dressed, mib) = device.stage_albedo_held();
    println!("actors review: {dressed} remade albedos on the stage, {mib} MiB");
    let light = mercs_render::raster::Lighting::default().direction;
    let sun = (-light.x).atan2(-light.z).to_degrees();
    let mut seen = std::collections::BTreeSet::new();
    let mut subjects: Vec<(String, Vec3, f32)> = Vec::new();
    let player = client.player_chassis.to_ascii_lowercase();
    if !client.remade.as_ref().is_some_and(|m| m.draws(&player)) {
        let mech = &client.runtime.pilots[0].mech;
        subjects.push((
            format!("player-{player}"),
            Vec3::new(mech.position.x, mech.position.y, mech.position.z),
            mech.heading_degrees,
        ));
        seen.insert(player);
    }
    let indices: Vec<usize> = client
        .runtime
        .ai
        .iter()
        .filter(|actor| !actor.mech.destroyed)
        .map(|actor| actor.actor_index)
        .collect();
    for index in indices {
        let Some(chassis) = client
            .actor_chassis
            .get(index)
            .map(|c| c.to_ascii_lowercase())
        else {
            continue;
        };
        // A chassis of a handful of faces (`DUMBFUCK`, one triangle) is a
        // marker, not a thing to look at.
        let drawn = client
            .chassis_faces
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(&chassis))
            .map_or(0, |(_, faces)| faces.len());
        if drawn < 8
            || client.remade.as_ref().is_some_and(|m| m.draws(&chassis))
            || !seen.insert(chassis.clone())
        {
            continue;
        }
        let (position, heading, _) = client.live_placement_with_pitch(index);
        subjects.push((format!("{index:02}-{chassis}"), position, heading));
    }
    for (name, at, heading) in subjects {
        let chassis = name.rsplit('-').next().unwrap_or_default();
        // The model's own heights: a vehicle drawn by its model's frame (an
        // aircraft) carries its altitude in its vertices.
        let (low, high) = client
            .chassis_faces
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(chassis))
            .map_or((0.0, 900.0), |(_, faces)| {
                faces
                    .iter()
                    .flat_map(|face| face.live_positions().iter().map(|p| p.y))
                    .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
            });
        let low = if low > 0.0 && low < f32::MAX {
            low
        } else {
            0.0
        };
        let at = Vec3::new(at.x, at.y + low, at.z);
        let height = (high - low).max(200.0);
        println!("actors review: {name} at {at:?}, {height:.0} high");
        for (view, by_sun, framing) in [
            ("front-left", false, (35.0, 2.2, 0.55, 0.75)),
            ("sun-behind", true, (0.0, 2.2, 0.55, 0.9)),
            ("flank-close", false, (70.0, 1.0, 0.5, 0.55)),
        ] {
            let from = if by_sun { sun } else { heading };
            client.review_camera = Some(around(at, from, height, framing));
            for (label, shown) in [("original", false), ("remade", true)] {
                device.show_stage_albedo(shown);
                let path = folder.join(format!("{name}-{view}-{label}.png"));
                if let Err(e) = write(device, client, layer, &path) {
                    println!("actors review: {e}");
                }
            }
        }
    }
    device.show_stage_albedo(true);
    client.review_camera = None;
    println!("actors review: written to {}", folder.display());
}

/// Take a section of `mech` down to the damage level `target` without
/// destroying it: its armour and structure scaled together, as little as
/// reaches the level. The structure is never taken to nothing, so the
/// section's parts stay on; a standing section's worst is 14.
fn damage_to(mech: &mut mercs_sim::mech::MechState, section: usize, target: u8) {
    let built = mech.spec.sections[section];
    for step in 0..=1000 {
        let share = 1.0 - step as f32 / 1000.0;
        mech.sections[section].front_armor = built.front_armor * share;
        mech.sections[section].rear_armor = built.rear_armor * share;
        mech.sections[section].internal = (built.internal * share).max(built.internal * 0.0005);
        if mech.damage_appearance_level(section) >= target {
            return;
        }
    }
}

/// **Damage and wrecks, as pictures** (`MERCS_REMAKE_REVIEW_SET=damage`,
/// ADR 0043's bring-up step 5). First the player's Mech standing at three
/// patterns of damage: each section at its own level (the head 0 up to the
/// right leg 14), every section at 7, and every section at 14, the worst a
/// section can stand at. Then the first AI Mech drawn remade outside the
/// player's group is shot until it dies, through the simulation's own
/// projectiles, and pictured as it falls and after, near and wide, with its
/// thrown parts close to. Each written remade and archive.
fn damage(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    device: &mut Hardware,
    layer: &mut Framebuffer,
    folder: &std::path::Path,
) {
    advance(client, session, recorder, ActionState::default(), 90);
    let height = client
        .models
        .get(&client.player_chassis)
        .map_or(900.0, |model| model.height());
    let built = client.runtime.pilots[0].mech.sections;
    let patterns: [(&str, [u8; 8]); 3] = [
        ("graded", [0, 2, 4, 6, 8, 10, 12, 14]),
        ("all-7", [7; 8]),
        ("all-14", [14; 8]),
    ];
    for (pattern, levels) in patterns {
        client.runtime.pilots[0].mech.sections = built;
        for (section, &level) in levels.iter().enumerate() {
            damage_to(&mut client.runtime.pilots[0].mech, section, level);
        }
        let drawn: Vec<u8> = (0..8)
            .map(|s| client.runtime.pilots[0].mech.damage_appearance_level(s))
            .collect();
        println!("remake damage: the player's Mech, {pattern}: levels {drawn:?}");
        let mech = &client.runtime.pilots[0].mech;
        let (at, heading) = (
            Vec3::new(mech.position.x, mech.position.y, mech.position.z),
            mech.heading_degrees,
        );
        for (view, framing) in [
            ("front-left", (35.0, 2.2, 0.55, 0.75)),
            ("back-right", (-150.0, 2.2, 0.55, 0.75)),
            ("thigh-close", (70.0, 0.95, 0.42, 0.45)),
        ] {
            client.review_camera = Some(around(at, heading, height, framing));
            both(
                client,
                device,
                layer,
                folder,
                &format!("player-{pattern}-{view}"),
            );
        }
    }
    client.runtime.pilots[0].mech.sections = built;

    // The wreck: the first AI Mech outside the player's group drawn remade.
    let group = client.runtime.pilots[0].group;
    let found = client
        .runtime
        .ai
        .iter()
        .filter(|actor| actor.group != group && !actor.mech.destroyed)
        .map(|actor| actor.actor_index)
        .find(|&index| {
            let chassis = client.actor_chassis.get(index);
            client
                .remade
                .as_ref()
                .zip(chassis)
                .is_some_and(|(mission, chassis)| mission.draws(chassis))
        });
    let index = std::env::var("MERCS_REMAKE_REVIEW_ACTOR")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .or(found);
    let Some(index) = index else {
        println!("remake damage: no AI Mech here is drawn remade, so no wreck");
        client.review_camera = None;
        return;
    };
    let Some(handle) = client.runtime.actor_handles.get(index).copied().flatten() else {
        println!("remake damage: actor {index} has no handle");
        return;
    };
    let owner = u32::from(handle.0);
    let chassis = client.actor_chassis[index].clone();
    let height = client
        .models
        .get(&chassis)
        .map_or(900.0, |model| model.height());
    println!("remake damage: shooting actor {index}, a {chassis}");
    let dead = |client: &Client| {
        client
            .runtime
            .ai
            .iter()
            .any(|actor| actor.actor_index == index && actor.mech.destroyed)
    };
    // `MERCS_REMAKE_REVIEW_SHOT`: each shot's damage, 20 by default;
    // `MERCS_REMAKE_REVIEW_AIM` the height aimed at, in Mech heights, the
    // head's by default. A head kill keeps the parts on and leaves a wreck;
    // the centre torso is the root of the part tree, and its destruction
    // throws everything hung on it.
    let lever = |name: &str, default: f32| -> f32 {
        std::env::var(name)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(default)
    };
    let damage = lever("MERCS_REMAKE_REVIEW_SHOT", 20.0);
    let aim = lever("MERCS_REMAKE_REVIEW_AIM", 0.92);
    let mut shots = 0;
    while !dead(client) && shots < 200 {
        use mercs_sim::{movement::Vector3, projectiles};
        let Some(at) = client.runtime.world.position(handle) else {
            break;
        };
        let to = Vector3 {
            y: at.y + aim * height,
            ..at
        };
        let from = Vector3 {
            x: to.x + 3000.,
            ..to
        };
        let source = client.runtime.player_shot_source();
        client.runtime.projectiles.spawn(projectiles::Spawn {
            position: from,
            velocity: Vector3 {
                x: (to.x - from.x) / 8.,
                y: 0.,
                z: 0.,
            },
            acceleration: Vector3::default(),
            damage,
            heat_payload: 0.,
            source,
            impact_effect: -1,
            lifetime_ticks: 30,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
            target: None,
        });
        advance(client, session, recorder, ActionState::default(), 4);
        shots += 1;
    }
    if !dead(client) {
        println!("remake damage: actor {index} still stands after {shots} shots");
        client.review_camera = None;
        return;
    }
    let scattered = |client: &Client| {
        client
            .runtime
            .ai
            .iter()
            .any(|actor| actor.actor_index == index && actor.mech.scattered)
    };
    println!(
        "remake damage: actor {index} died after {shots} shots, {}",
        if scattered(client) {
            "and came apart at once"
        } else {
            "a wreck"
        }
    );
    let mut elapsed = 0;
    for (moment, frames) in [
        ("death", 0),
        ("0.3s", 20),
        ("1s", 40),
        ("3s", 120),
        ("8s", 300),
    ] {
        advance(client, session, recorder, ActionState::default(), frames);
        elapsed += frames;
        let (position, heading, pitch) = client.live_placement_with_pitch(index);
        let thrown: Vec<(Option<usize>, Vec3)> = client
            .runtime
            .effects
            .parts()
            .iter()
            .filter(|part| part.owner == owner)
            .map(|part| {
                (
                    part.part,
                    Vec3::new(part.position.x, part.position.y, part.position.z),
                )
            })
            .collect();
        println!(
            "remake damage: {moment} ({elapsed} frames): pitch {pitch:.1}, scattered {}, {} thrown parts {:?}",
            scattered(client),
            thrown.len(),
            thrown.iter().map(|(part, _)| *part).collect::<Vec<_>>()
        );
        for (view, framing) in [
            ("near", (30.0, 1.9, 0.3, 0.8)),
            ("wide", (30.0, 3.6, 0.2, 1.5)),
            ("back", (-150.0, 1.9, 0.3, 0.8)),
        ] {
            client.review_camera = Some(around(position, heading, height, framing));
            both(
                client,
                device,
                layer,
                folder,
                &format!("wreck-{moment}-{view}"),
            );
        }
        if moment == "1s" {
            for (n, (part, at)) in thrown
                .iter()
                .filter(|(p, _)| p.is_some())
                .take(4)
                .enumerate()
            {
                let placement = camera::Placement::at(
                    Vec3::new(
                        at.x + height * 0.45,
                        at.y + height * 0.3,
                        at.z + height * 0.3,
                    ),
                    *at,
                );
                client.review_camera = Some(placement);
                println!("remake damage: thrown {n} is part {part:?} at {at:?}");
                both(client, device, layer, folder, &format!("thrown-{n}"));
            }
        }
    }
    client.review_camera = None;
    println!("remake damage: written to {}", folder.display());
}
