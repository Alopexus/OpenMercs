//! **An emplacement standing, locked and shot down, as a log and pictures**
//! (wave 5, A7; the owner's Q24 of stage 2b; [`mercs_sim::empty_sections`]).
//!
//! `--probe turret-review <scene>` takes every emplacement of the mission
//! (sig2scn1's two Clan turrets by default: any class 3 actor) in turn,
//! stands the player on the ground `MERCS_TURRET_REVIEW_METRES` (250) from
//! it, faces it and holds it as the target, and then:
//!
//! - **waits** while it is dormant: sig2scn1's are authored into `shutdown`
//!   until the mission's orders release them, about 21 s in, and the
//!   player's validator holds no dormant actor (up to 9,000 ticks);
//! - **looks**: 450 ticks with the torso on the turret and a guided weapon
//!   selected, no fire, so the HUD's box and the missile lock show whether
//!   the turret stands to be locked (`tNN-look-K.png`, three frames);
//! - **fires**: every weapon at once (the guided ones on that lock) at the
//!   turret's middle, its bins topped up, until the turret is destroyed or
//!   3,600 ticks pass, a frame every 60 ticks (`tNN-fire-KK.png`), and two
//!   more after it dies.
//!
//! Each turret's state is printed at the start (destroyed, the sections it
//! carries, which empty ones stand unstruck), as the lock runs (whether the
//! target is held and the lock made), and as each of its sections is
//! handled; then the tick it died and whom it was credited to. Frames go
//! to `MERCS_RENDER_OUT` (a fresh folder; none without it).
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::TargetHandle;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, compose_hardware};

/// The default distance, metres.
const DEFAULT_METRES: f32 = 250.0;
/// Ticks of looking, and the frames written over them.
const LOOK_TICKS: u32 = 450;
/// The longest burst, and the ticks between its frames.
const FIRE_TICKS: u32 = 3_600;
const FIRE_FRAME_EVERY: u32 = 60;
/// The longest wait for a dormant turret to wake.
const WAKE_TICKS: u32 = 9_000;

/// One turret's record.
#[derive(Debug, Clone, Default)]
pub struct Turret {
    pub actor: usize,
    /// A wreck before anything was fired.
    pub wrecked_at_start: bool,
    /// The mission tick it was found awake at, `None` if it never woke.
    pub woke_at: Option<i32>,
    /// The target was still held at the end of the look, and the missile
    /// lock was made on it during the look.
    pub held: bool,
    pub locked: bool,
    /// The tick of the burst the turret died at, and whether the death was
    /// credited to the player.
    pub destroyed_at: Option<u32>,
    pub credited_to_player: bool,
}

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub turrets: Vec<Turret>,
    pub written: usize,
    /// The rule the flight ran under.
    pub standing: bool,
}

fn metres() -> f32 {
    std::env::var("MERCS_TURRET_REVIEW_METRES")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|m: &f32| m.is_finite() && *m > 0.0)
        .unwrap_or(DEFAULT_METRES)
}

/// The turret's state, for the log.
fn state(client: &Client, ai: usize) -> String {
    let mech = &client.runtime.ai[ai].mech;
    let sections: Vec<String> = mech
        .sections
        .iter()
        .map(|s| format!("{:.0}/{:.0}/{:.0}", s.front_armor, s.rear_armor, s.internal))
        .collect();
    format!(
        "destroyed {}, sections [{}], unstruck empty {:?}, marks {:?}",
        mech.destroyed,
        sections.join(" "),
        mech.unstruck_empty,
        mech.destroyed_marks
    )
}

fn wrecked(client: &Client, ai: usize, handle: TargetHandle) -> bool {
    client.runtime.ai[ai].mech.destroyed
        || client
            .runtime
            .world
            .flags(handle)
            .is_some_and(|f| f.contains(ContactFlags::DESTRUCTION_B))
}

/// Stand the player at `at`, facing `target`, holding `handle`, **kept
/// whole**: the review is of the turret, and sig2scn1's other enemies would
/// otherwise kill a player held still in the open (an Enhanced run lost
/// its Mech before the second turret fell).
fn stand(client: &mut Client, at: Vector3, target: Vector3, handle: TargetHandle) {
    let runtime = &mut client.runtime;
    if !runtime.pilots[0].mech.destroyed {
        runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
    }
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.heading_degrees = (target.x - at.x).atan2(target.z - at.z).to_degrees();
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    runtime.pilots[0].cockpit_view = true;
    runtime.pilots[0].lock = Some(handle);
    if let Some(flags) = runtime.world.flags(handle) {
        runtime
            .world
            .set_flags(handle, flags.union(ContactFlags::IDENTIFIED));
    }
    let group = runtime.pilots[0].group;
    runtime.world.mark_discovered(handle, group);
}

/// Tilt the torso onto `target` from the cockpit eye.
fn aim(client: &mut Client, target: Vector3) {
    let eye = client.placement(ViewMode::Cockpit).eye;
    let level = (target.x - eye.x).hypot(target.z - eye.z).max(1.0);
    let pitch = (target.y - eye.y).atan2(level).to_degrees();
    client.runtime.pilots[0].mech.torso_tilt_ramp.current =
        pitch / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE;
    client.runtime.pilots[0].mech.torso_pan_ramp.current = 0.0;
}

/// **Run the review.** `Err` says why nothing could be reviewed.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .ok()
        .map(std::path::PathBuf::from);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let posts: Vec<usize> = (0..client.runtime.ai.len())
        .filter(|i| client.runtime.ai[*i].mech.is_emplacement())
        .collect();
    if posts.is_empty() {
        return Err("no emplacement in this mission".to_owned());
    }
    let mut out = Outcome {
        standing: client.runtime.empty_sections
            == mercs_sim::empty_sections::EmptySections::Standing,
        ..Outcome::default()
    };
    println!(
        "turret review: {} emplacements, empty sections {:?}",
        posts.len(),
        client.runtime.empty_sections
    );
    let size = crate::frame_size();
    let mut device = folder
        .as_ref()
        .and_then(|_| Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env()).ok());
    let mut resident = device
        .as_mut()
        .and_then(|device| super::target_review::hold(client, device));
    let mut layer = Framebuffer::new(size.0, size.1);
    let mut picture = |client: &mut Client, name: String, out: &mut Outcome| {
        let (Some(device), Some(folder)) = (device.as_mut(), folder.as_ref()) else {
            return;
        };
        client.resident_world = resident.take();
        let drawn = compose_hardware(device, client, ViewMode::Cockpit, None, &mut layer)
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back());
        resident = client.resident_world.take();
        match drawn {
            Ok(frame) => {
                out.written += usize::from(super::target_review::write(
                    &folder.join(name),
                    &frame,
                    None,
                ));
            }
            Err(e) => println!("turret review: {name} not drawn: {e}"),
        }
    };
    let weapons = &client.runtime.pilots[0].mech.spec.weapons;
    let guided = weapons.iter().position(|mount| mount.class.guided);
    let source = client.runtime.player_shot_source();
    let distance = metres() * 100.0;
    let idle = ActionState::default();
    // Every weapon at once, the guided ones on the lock the look made.
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    for (n, &ai) in posts.iter().enumerate() {
        let actor = client.runtime.ai[ai].actor_index;
        let Some(handle) = client.runtime.actor_handles.get(actor).copied().flatten() else {
            println!("turret review: actor {actor} has no handle");
            continue;
        };
        let mut record = Turret {
            actor,
            wrecked_at_start: wrecked(client, ai, handle),
            ..Turret::default()
        };
        println!(
            "turret review: t{n:02} actor {actor} at the start: {}",
            state(client, ai)
        );
        let middle = client
            .actor_chassis
            .get(actor)
            .and_then(|name| client.models.get(name))
            .map_or(250.0, |m| (m.min_y + m.max_y) / 2.0);
        let post = client.live_placement(actor).0;
        let target = Vector3 {
            x: post.x,
            y: post.y + middle,
            z: post.z,
        };
        // From the side the player started on.
        let start = client.runtime.pilots[0].mech.position;
        let bearing = (start.x - post.x).atan2(start.z - post.z);
        let (x, z) = (
            post.x + bearing.sin() * distance,
            post.z + bearing.cos() * distance,
        );
        let y = client.runtime.support.height_below(x, z, 1.0e6);
        let at = Vector3 { x, y, z };

        // **Wait for it to wake**: sig2scn1's turrets are authored into the
        // `shutdown` state, dormant (`ACTOR_DORMANT_OR_CONSTRUCTED`), until
        // the mission's orders release them (about 21 s in), and the
        // player's validator will not hold a dormant actor.
        let dormant = |client: &Client| {
            client
                .runtime
                .world
                .flags(handle)
                .is_some_and(|f| f.contains(ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED))
        };
        let mut waited = 0;
        while dormant(client) && waited < WAKE_TICKS && !wrecked(client, ai, handle) {
            stand(client, at, target, handle);
            client.step(&idle);
            client.leave_cockpit_due();
            waited += 1;
        }
        record.woke_at = (!dormant(client)).then_some(client.runtime.tick);
        println!(
            "turret review: t{n:02} waited {waited} ticks; dormant {}, mission tick {}",
            dormant(client),
            client.runtime.tick
        );

        // **Look**: the torso on it, a guided weapon selected, no fire.
        client.controller.select_weapon(guided);
        let mut lock_made = None;
        for tick in 0..LOOK_TICKS {
            stand(client, at, target, handle);
            aim(client, target);
            client.step(&idle);
            client.leave_cockpit_due();
            if lock_made.is_none()
                && client.runtime.pilots[0].lock == Some(handle)
                && client.runtime.pilots[0].missile_lock.locked
            {
                lock_made = Some(tick);
            }
            if tick % (LOOK_TICKS / 3) == LOOK_TICKS / 3 - 1 {
                picture(
                    client,
                    format!("t{n:02}-look-{}.png", tick / (LOOK_TICKS / 3)),
                    &mut out,
                );
            }
        }
        record.held = client.runtime.pilots[0].lock == Some(handle);
        record.locked = lock_made.is_some();
        println!("turret review: t{n:02} the missile lock first made at look tick {lock_made:?}");
        println!(
            "turret review: t{n:02} after {LOOK_TICKS} ticks of looking: target held {}, missile lock {} (dwell {}), {}",
            record.held,
            client.runtime.pilots[0].missile_lock.locked,
            client.runtime.pilots[0].missile_lock.dwell_ticks,
            state(client, ai)
        );

        // **Fire** everything at its middle.
        let mut handled = client.runtime.ai[ai].mech.destroyed_marks;
        let mut after = 0;
        for tick in 0..FIRE_TICKS {
            for bin in &mut client.runtime.pilots[0].mech.ammunition {
                bin.rounds = bin.rounds.max(1_000);
            }
            stand(client, at, target, handle);
            aim(client, target);
            let dead = record.destroyed_at.is_some();
            let before = state(client, ai);
            let near: Vec<String> = client
                .runtime
                .effects
                .live()
                .filter(|e| (e.position.x - post.x).hypot(e.position.z - post.z) < 3_000.0)
                .map(|e| format!("effect {} owner {:?}", e.index, e.owner))
                .collect();
            client.step(if dead { &idle } else { &fire });
            client.leave_cockpit_due();
            let marks = client.runtime.ai[ai].mech.destroyed_marks;
            for section in 0..marks.len() {
                if marks[section] && !handled[section] {
                    println!("turret review: t{n:02} tick {tick}: section {section} handled");
                }
            }
            handled = marks;
            if !dead && client.runtime.ai[ai].mech.destroyed {
                record.destroyed_at = Some(tick);
                let by = client.runtime.killed_by.get(&handle.0).copied().flatten();
                record.credited_to_player = by == Some(source);
                println!(
                    "turret review: t{n:02} destroyed at tick {tick} of the burst, credited to {by:?} (the player's shots are {source}); {}",
                    state(client, ai)
                );
                println!(
                    "turret review: t{n:02} the tick before: {before}; effects about it {near:?}"
                );
            }
            if dead {
                after += 1;
            }
            if tick % FIRE_FRAME_EVERY == FIRE_FRAME_EVERY - 1 || after == 30 || after == 90 {
                picture(client, format!("t{n:02}-fire-{:04}.png", tick), &mut out);
            }
            if after > 90 {
                break;
            }
        }
        if record.destroyed_at.is_none() {
            println!(
                "turret review: t{n:02} stood {FIRE_TICKS} ticks of fire: {}",
                state(client, ai)
            );
        }
        out.turrets.push(record);
    }
    client.resident_world = resident;
    Ok(out)
}
