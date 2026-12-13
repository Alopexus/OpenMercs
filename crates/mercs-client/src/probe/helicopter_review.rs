//! **A walk under a hovering helicopter, alive and dead, and a head kill,
//! as a log and pictures** (wave 5, V9; the owner's flight notes of
//! 2026-10-18; [`mercs_sim::actor_pair_frame`], [`mercs_sim::head_throw`]).
//!
//! `--probe helicopter-review <scene>` (bet1scn1's `AIRCRFTA`s: every
//! flyer of the mission) takes each flyer in turn, holds it on its post,
//! and walks the player under it on the ground, 40 m either side of the
//! point below it over 400 ticks, counting the ticks the player's sweep
//! resolved against it (`runtime.pilots[0].collision.partner`) and printing the
//! contact trace's line for each (`MERCS_CONTACT_TRACE` or not). Then it
//! kills the craft where it hovers and walks under the wreck the same way,
//! saying whether it came apart. Pictures from the ground 150 m off
//! (`hNN-alive.png`, `hNN-dead-KK.png`) go to `MERCS_RENDER_OUT`.
//!
//! `--probe head-kill-review <scene>` stands the player 60 m from the first
//! AI Mech whose head has parts to throw, takes its head to zero each tick
//! until the head arm's draw kills it, and writes a frame every 4 ticks for
//! 2 s after (`head-KKK.png`), with the thrown parts listed.
//!
//! **Neither is one of the probes `all` runs**: they write pictures and
//! move the player. `MERCS_PAIR_FRAME=positions` and
//! `MERCS_HEAD_THROW=kept` are the controls.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, compose_hardware};

/// What the helicopter review found, per flyer.
#[derive(Debug, Clone, Default)]
pub struct Craft {
    pub actor: usize,
    pub chassis: String,
    /// Ticks of the walk under the living craft the player's sweep met it.
    pub met_alive: u32,
    /// The same under its wreck.
    pub met_dead: u32,
    /// Whether the wreck came apart in the walk.
    pub scattered: bool,
}

/// What a review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub craft: Vec<Craft>,
    pub written: usize,
    /// The head kill: the chassis, the ticks it took, the head's listed
    /// nodes and those thrown.
    pub head: Option<(String, u32, Vec<i32>, Vec<i32>)>,
}

/// Stand the player on the ground at `(x, z)`, facing `toward`, at rest,
/// kept whole.
pub(super) fn stand(client: &mut Client, x: f32, z: f32, toward: Vector3) {
    let runtime = &mut client.runtime;
    let y = runtime.support.height_below(x, z, 1.0e6);
    let at = Vector3 { x, y, z };
    if !runtime.pilots[0].mech.destroyed {
        runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
    }
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.heading_degrees = (toward.x - at.x).atan2(toward.z - at.z).to_degrees();
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    runtime.pilots[0].cockpit_view = true;
}

/// Tilt the torso onto `target` from the cockpit eye.
pub(super) fn aim(client: &mut Client, target: Vector3) {
    let eye = client.placement(ViewMode::Cockpit).eye;
    let level = (target.x - eye.x).hypot(target.z - eye.z).max(1.0);
    let pitch = (target.y - eye.y).atan2(level).to_degrees();
    client.runtime.pilots[0].mech.torso_tilt_ramp.current =
        pitch / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE;
    client.runtime.pilots[0].mech.torso_pan_ramp.current = 0.0;
}

/// The pictures' device and folder, and a closure-free writer.
pub(super) struct Pictures {
    device: Option<Hardware>,
    folder: Option<std::path::PathBuf>,
    resident: Option<crate::resident_world::ResidentWorld>,
    layer: Framebuffer,
}

impl Pictures {
    pub(super) fn new(client: &Client) -> Result<Self, String> {
        let folder = std::env::var("MERCS_RENDER_OUT")
            .ok()
            .map(std::path::PathBuf::from);
        if let Some(folder) = &folder {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        let size = crate::frame_size();
        let mut device = folder.as_ref().and_then(|_| {
            Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env()).ok()
        });
        let resident = device
            .as_mut()
            .and_then(|device| super::target_review::hold(client, device));
        Ok(Self {
            device,
            folder,
            resident,
            layer: Framebuffer::new(size.0, size.1),
        })
    }

    pub(super) fn take(&mut self, client: &mut Client, name: &str) -> usize {
        self.take_view(client, name, ViewMode::Cockpit)
    }

    /// [`Self::take`] from `view` (the outside view's slot, with a review
    /// camera: a close still).
    pub(super) fn take_view(&mut self, client: &mut Client, name: &str, view: ViewMode) -> usize {
        let (Some(device), Some(folder)) = (self.device.as_mut(), self.folder.as_ref()) else {
            return 0;
        };
        client.resident_world = self.resident.take();
        let drawn = compose_hardware(device, client, view, None, &mut self.layer)
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back());
        self.resident = client.resident_world.take();
        match drawn {
            Ok(frame) => usize::from(super::target_review::write(
                &folder.join(name),
                &frame,
                None,
            )),
            Err(e) => {
                println!("review: {name} not drawn: {e}");
                0
            }
        }
    }

    /// **One frame composed and timed**, written nowhere: the CPU's
    /// composition, and the wait for the device to finish it and hand it
    /// back (its GPU time, with the read back's copy, the same every frame),
    /// in milliseconds. `None` without a device.
    pub(super) fn timed(&mut self, client: &mut Client) -> Option<(f64, f64)> {
        let device = self.device.as_mut()?;
        client.resident_world = self.resident.take();
        let started = std::time::Instant::now();
        let drawn = compose_hardware(device, client, ViewMode::Cockpit, None, &mut self.layer);
        let composed = started.elapsed();
        let back = device.read_back();
        let finished = started.elapsed();
        self.resident = client.resident_world.take();
        drawn.ok()??;
        back.ok()?;
        Some((
            composed.as_secs_f64() * 1e3,
            (finished - composed).as_secs_f64() * 1e3,
        ))
    }

    pub(super) fn give_back(self, client: &mut Client) {
        client.resident_world = self.resident;
    }

    /// **The GPU's timers** (`MERCS_SELFTEST_PROFILE` set, as a profile's
    /// device has them): the last frame's read back, after [`Self::timed`];
    /// and the report, a line a row (empty when they are off).
    pub(super) fn timer_frame(&mut self) {
        if let Some(device) = self.device.as_mut() {
            device.gpu_timer_frame();
        }
    }

    pub(super) fn timer_report(&self) -> Vec<String> {
        self.device
            .as_ref()
            .map(crate::hardware::Hardware::gpu_timer_report)
            .unwrap_or_default()
    }
}

/// Where the craft at AI `slot` is drawn: its post, and the middle of its
/// model over it.
fn drawn_middle(client: &Client, slot: usize) -> Vector3 {
    let actor = client.runtime.ai[slot].actor_index;
    let post = client.runtime.ai[slot].mech.position;
    let middle = client
        .actor_chassis
        .get(actor)
        .and_then(|name| client.models.get(name))
        .map_or(0.0, |m| (m.min_y + m.max_y) / 2.0);
    Vector3 {
        y: post.y + middle,
        ..post
    }
}

/// Walk the player under the craft at `slot`, holding it on `post`: ticks
/// its sweep met the craft, and whether the craft came apart.
fn walk_under(client: &mut Client, slot: usize, post: Vector3, label: &str) -> (u32, bool) {
    let craft = client.runtime.ai[slot].actor_index;
    let idle = ActionState::default();
    let mut met = 0;
    let mut scattered = false;
    for tick in 0..400 {
        let along = -4_000.0 + 20.0 * tick as f32;
        {
            let mech = &mut client.runtime.ai[slot].mech;
            mech.position = post;
            mech.motion_x.velocity = 0.0;
            mech.motion_z.velocity = 0.0;
        }
        let ahead = Vector3 {
            x: post.x + 10_000.0,
            ..post
        };
        stand(client, post.x + along, post.z, ahead);
        client.step(&idle);
        client.leave_cockpit_due();
        if client.runtime.pilots[0].collision.partner == Some(craft) {
            met += 1;
            let line = crate::contact_trace::line(client).unwrap_or_default();
            println!("helicopter review: {label} tick {tick}: {line}");
        }
        if !scattered && client.runtime.ai[slot].mech.scattered {
            scattered = true;
            println!("helicopter review: {label} tick {tick}: the wreck came apart");
        }
    }
    (met, scattered)
}

/// **Run the helicopter review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let flyers: Vec<usize> = (0..client.runtime.ai.len())
        .filter(|slot| client.runtime.ai[*slot].mech.flies())
        .collect();
    if flyers.is_empty() {
        return Err("no flyer in this mission".to_owned());
    }
    println!(
        "helicopter review: {} flyers; pair frame {:?}, flyer class {:?}, give-way {}",
        flyers.len(),
        client.runtime.pair_frame,
        client.runtime.flyer_class,
        client.runtime.stand_ins().flyers_give_way
    );
    let mut pictures = Pictures::new(client)?;
    let mut out = Outcome::default();
    let idle = ActionState::default();
    for (n, &slot) in flyers.iter().enumerate() {
        let actor = client.runtime.ai[slot].actor_index;
        let chassis = client.actor_chassis.get(actor).cloned().unwrap_or_default();
        let post = client.runtime.ai[slot].mech.position;
        {
            let mech = &client.runtime.ai[slot].mech;
            println!(
                "helicopter review: h{n:02} actor {actor} {chassis} class {} at ({:.0}, {:.0}, {:.0}), rest {:.0}, model floor {:.0}, radius {:.0}, destroyed {}",
                mech.spec.actor_class,
                post.x,
                post.y,
                post.z,
                mech.spec.rest_height,
                mech.spec.model_floor,
                mech.spec.collision_radius,
                mech.destroyed
            );
        }
        let mut record = Craft {
            actor,
            chassis,
            ..Craft::default()
        };
        // The picture's place: the ground 150 m off, toward the player's
        // start.
        let look = |client: &mut Client, pictures: &mut Pictures, name: String| -> usize {
            let target = drawn_middle(client, slot);
            stand(client, post.x - 15_000.0, post.z, target);
            aim(client, target);
            client.step(&idle);
            client.leave_cockpit_due();
            pictures.take(client, &name)
        };
        out.written += look(client, &mut pictures, format!("h{n:02}-alive.png"));
        let (met, _) = walk_under(client, slot, post, &format!("h{n:02} alive"));
        record.met_alive = met;
        client.runtime.ai[slot].mech.destroyed = true;
        for k in 0..3 {
            for _ in 0..120 {
                client.runtime.ai[slot].mech.position = post;
                client.step(&idle);
                client.leave_cockpit_due();
            }
            out.written += look(client, &mut pictures, format!("h{n:02}-dead-{k:02}.png"));
        }
        let (met, scattered) = walk_under(client, slot, post, &format!("h{n:02} dead"));
        record.met_dead = met;
        record.scattered = scattered;
        out.written += look(client, &mut pictures, format!("h{n:02}-dead-after.png"));
        println!(
            "helicopter review: h{n:02} actor {} {}: met alive on {} ticks, dead on {}, came apart {}",
            record.actor, record.chassis, record.met_alive, record.met_dead, record.scattered
        );
        out.craft.push(record);
    }
    pictures.give_back(client);
    Ok(out)
}

/// **Run the head-kill review.**
pub fn run_head_kill(client: &mut Client) -> Result<Outcome, String> {
    let head = BodyLocation::Head as usize;
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            let mech = &client.runtime.ai[*slot].mech;
            mech.is_mech()
                && !mech.destroyed
                && client
                    .runtime
                    .section_throws
                    .get(client.runtime.ai[*slot].actor_index)
                    .is_some_and(|lists| !lists[head].is_empty())
        })
        .ok_or("no AI Mech with a head to throw")?;
    let actor = client.runtime.ai[slot].actor_index;
    let chassis = client.actor_chassis.get(actor).cloned().unwrap_or_default();
    let listed: Vec<i32> = client.runtime.section_throws[actor][head]
        .iter()
        .map(|t| t.node)
        .collect();
    println!(
        "head kill review: actor {actor} {chassis}, head list {listed:?}, head kill {:?}",
        client.runtime.head_throw
    );
    let mut pictures = Pictures::new(client)?;
    let mut out = Outcome::default();
    let idle = ActionState::default();
    let post = client.runtime.ai[slot].mech.position;
    let start = client.runtime.pilots[0].mech.position;
    let bearing = (start.x - post.x).atan2(start.z - post.z);
    let (x, z) = (
        post.x + bearing.sin() * 6_000.0,
        post.z + bearing.cos() * 6_000.0,
    );
    let target = |client: &Client| {
        let p = client.runtime.ai[slot].mech.position;
        Vector3 {
            y: p.y + 600.0,
            ..p
        }
    };
    let mut ticks = 0;
    let frozen = |client: &mut Client| {
        let mech = &mut client.runtime.ai[slot].mech;
        mech.position = post;
        mech.motion_x.velocity = 0.0;
        mech.motion_z.velocity = 0.0;
    };
    let t = target(client);
    stand(client, x, z, t);
    aim(client, t);
    client.step(&idle);
    client.leave_cockpit_due();
    out.written += pictures.take(client, "head-before.png");
    // **Until the head arm's own draw kills**: the head left at zero with
    // its mark set. A restoring draw puts it back at one point, and the
    // cockpit's critical in the component sweep may kill the Mech before the
    // arm draws at all, as in both builds; so the head is taken back to
    // zero until it stays there.
    let head_killed = |client: &Client| {
        let mech = &client.runtime.ai[slot].mech;
        mech.destroyed && mech.destroyed_marks[head] && mech.sections[head].internal <= 0.0
    };
    while !head_killed(client) {
        ticks += 1;
        if ticks > 4_000 {
            pictures.give_back(client);
            return Err("no head kill in 4,000 ticks".to_owned());
        }
        frozen(client);
        if !client.runtime.ai[slot].mech.destroyed_marks[head] {
            client.runtime.ai[slot].mech.sections[head].internal = 0.0;
        }
        let t = target(client);
        stand(client, x, z, t);
        aim(client, t);
        client.step(&idle);
        client.leave_cockpit_due();
    }
    println!("head kill review: killed by the head after {ticks} ticks");
    for k in 0..30 {
        let t = target(client);
        stand(client, x, z, t);
        aim(client, t);
        out.written += pictures.take(client, &format!("head-{:03}.png", k * 4));
        for _ in 0..4 {
            client.step(&idle);
            client.leave_cockpit_due();
        }
    }
    let thrown: Vec<i32> = client
        .runtime
        .thrown_nodes_of_actor(actor)
        .iter()
        .copied()
        .collect();
    println!("head kill review: thrown nodes {thrown:?}");
    out.head = Some((chassis, ticks, listed, thrown));
    pictures.give_back(client);
    Ok(out)
}
