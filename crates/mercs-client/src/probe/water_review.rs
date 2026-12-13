//! **The water and a Mech in it, staged before fixed cameras** (the water
//! lane's task 0): `--probe water-review <scene>` on a scene whose ground
//! has a river (`mercs_terrain::rivers::COURSES`), with the ground detail
//! on. It makes each thing the water is to answer happen in front of
//! cameras whose places come from the river alone, so two runs that differ
//! in a lever, or in the Mech `--mech` names, are the same pictures but for
//! what that changes.
//!
//! `MERCS_WATER_REVIEW=<act>,<act>...` names the acts (`stills` alone,
//! unset), run in the order written:
//!
//! - `stills`: the river and the nearest lake from a wading Mech's eye and
//!   from behind the Mech standing in each, the shore close by, a run of the
//!   river from 60 m up and in plan from 300 m, and the course from 600 m,
//!   1.2 km and 2 km off (where the drawn ground's coarser levels take it).
//! - `ford`: the Mech walked across the river from one bank to the other.
//! - `wade`: the Mech walked down the river's middle, steered along it.
//! - `drop`: the Mech let go over the lake's deep water (the river's
//!   middle where the scene has no lake), `MERCS_WATER_REVIEW_DROP` metres
//!   up (20).
//! - `hot`: the Mech stood in the same deep water, its heat held at
//!   `MERCS_WATER_REVIEW_HEAT` (80).
//! - `seat`: the same hot Mech from its own seat, the cockpit view as it
//!   is flown (`seat`), beside the `hot` act's near camera (`near`);
//!   `MERCS_WATER_REVIEW_TILT` degrees tilts the torso (0; negative looks
//!   down at the water under the nose).
//! - `shots`: a row of shots' splashes and a landing's along the river.
//! - `views`: stills from fixed cameras the lever names,
//!   `MERCS_WATER_REVIEW_VIEWS=<name>:<x>,<y>,<z>:<x>,<y>,<z>;...`, the eye
//!   then the point looked at, world metres; a height written `+<m>` is
//!   that far over the ground (or the water) there. Each is written as
//!   `water-view-<name>.png` and its line gives both places as drawn, so a
//!   second run under another lever can name the same cameras exactly.
//!
//! An act but `stills` is a clip: a frame every `MERCS_WATER_REVIEW_TICKS`
//! ticks (6, thirty frames a second) for `MERCS_WATER_REVIEW_SECONDS` (each
//! act's own length, unset), from each of its cameras
//! (`MERCS_WATER_REVIEW_CAMERAS=<name>,...` keeps only those), written as
//! `water-<act>-<camera>-<frame>.png` into `MERCS_RENDER_OUT`.
//! `MERCS_WATER_REVIEW_THROTTLE` is the walk's throttle (1), and
//! `MERCS_WATER_REVIEW_FORD=<steps>` moves the place along the course by
//! steps of 20 m.
//!
//! It also prints **the course's census**: how much of it stands in water
//! by the simulation's rule ([`RiverField::water`]), and how much of it the
//! drawn sheet covers where that rule says there is none (the ramps round a
//! mission's clearings). It checks only that each frame was written; the
//! HUD is off. Presentation and staging only: nothing here is flown.
//!
//! **A clip steps the client, not the simulation under it**
//! (`Simulation::step(client, ..)`): `Client` derefs to its simulation,
//! whose own `step` is the one a bare `client.step(..)` finds where the
//! trait is not in scope, and then nothing of the client's runs (the
//! splashes thrown, the water's marks, the atmospherics, the sounds).

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, GROUND_ALBEDO, ViewMode, compose_hardware};
use mercs_app::input::ActionState;
use mercs_app::relief_install::RiverField;
use mercs_app::runner::Simulation;
use mercs_render::camera;
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;
use mercs_sim::movement::Vector3;

/// The frames' size.
const SIZE: (u32, u32) = (1920, 1080);
/// The acts' lever, and the staging's.
pub const ACTS_ENV: &str = "MERCS_WATER_REVIEW";
const SECONDS_ENV: &str = "MERCS_WATER_REVIEW_SECONDS";
const TICKS_ENV: &str = "MERCS_WATER_REVIEW_TICKS";
const CAMERAS_ENV: &str = "MERCS_WATER_REVIEW_CAMERAS";
const THROTTLE_ENV: &str = "MERCS_WATER_REVIEW_THROTTLE";
const DROP_ENV: &str = "MERCS_WATER_REVIEW_DROP";
const HEAT_ENV: &str = "MERCS_WATER_REVIEW_HEAT";
const TILT_ENV: &str = "MERCS_WATER_REVIEW_TILT";
const FORD_ENV: &str = "MERCS_WATER_REVIEW_FORD";
const VIEWS_ENV: &str = "MERCS_WATER_REVIEW_VIEWS";
/// `MERCS_WATER_REVIEW_SEAT=1`: the wade's Mech in its seat, and the seat's
/// view among the wade's cameras (ADR 0253's sheet).
const SEAT_ENV: &str = "MERCS_WATER_REVIEW_SEAT";
/// The simulation's ticks a second.
const TICKS_A_SECOND: f32 = 181.0;

/// A lever's number, or `default` where it is unset or no number.
fn number(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

/// Where a camera stands: fixed in the world, or behind the player's Mech
/// (that far back along its heading, above its root and to its left),
/// looking at its root, or in the player's seat (the cockpit view as it is
/// flown, the cockpit drawn round it).
#[derive(Clone, Copy)]
enum Camera {
    Fixed { eye: Vec3, target: Vec3 },
    Chase { back: f32, up: f32, side: f32 },
    Seat,
}

impl Camera {
    fn placement(self, client: &Client) -> (Vec3, Vec3) {
        match self {
            Camera::Fixed { eye, target } => (eye, target),
            Camera::Chase { back, up, side } => {
                let mech = &client.runtime.pilots[0].mech;
                let (sin, cos) = mech.heading_degrees.to_radians().sin_cos();
                let root = mech.spec.vertical_extent - mech.spec.rest_height;
                let target = Vec3::new(mech.position.x, mech.position.y + root, mech.position.z);
                let eye = Vec3::new(
                    target.x - back * sin + side * cos,
                    target.y + up,
                    target.z - back * cos - side * sin,
                );
                (eye, target)
            }
            Camera::Seat => {
                let seat = client.placement(ViewMode::Cockpit);
                (seat.eye, seat.target)
            }
        }
    }
}

/// The device, the folder and the tally of frames.
struct Shooter {
    device: Hardware,
    layer: Framebuffer,
    folder: std::path::PathBuf,
    written: usize,
    asked: usize,
    keep: Option<Vec<String>>,
}

impl Shooter {
    fn new(client: &mut Client) -> Result<Self, String> {
        let folder = std::env::var("MERCS_RENDER_OUT")
            .map(std::path::PathBuf::from)
            .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let mut device = Hardware::headless_filtered(SIZE.0, SIZE.1, TextureFilter::from_env())
            .map_err(|reason| format!("no device ({reason})"))?;
        device.upload_images(&client.world.images);
        if let Some(remade) = &client.remade
            && let Err(reason) = remade.upload(&mut device)
        {
            println!("water review: the device could not hold the remade Mechs ({reason})");
        }
        client.resident_world = crate::resident_world::upload(
            &client.world,
            &client.reach,
            client.ground.face(0.0, 0.0, GROUND_ALBEDO).as_ref(),
            client.world_assets.as_ref(),
            &crate::resident_world::actor_images::ActorImages::of(client),
            &mut device,
        );
        let keep = std::env::var(CAMERAS_ENV).ok().map(|word| {
            word.split(',')
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .collect()
        });
        Ok(Self {
            device,
            layer: Framebuffer::new(SIZE.0, SIZE.1),
            folder,
            written: 0,
            asked: 0,
            keep,
        })
    }

    fn kept(&self, camera: &str) -> bool {
        self.keep
            .as_ref()
            .is_none_or(|keep| keep.iter().any(|k| k == camera))
    }

    /// Draw the frame from `camera`; written as `file` when it names one.
    fn shoot(&mut self, client: &mut Client, camera: Camera, file: Option<&str>) -> bool {
        // The seat is the client's own cockpit view; every other camera is
        // a review camera in the outside view's slot.
        let view = if matches!(camera, Camera::Seat) {
            client.review_camera = None;
            ViewMode::Cockpit
        } else {
            let (eye, target) = camera.placement(client);
            client.review_camera = Some(camera::Placement::at(eye, target));
            ViewMode::Chase
        };
        let drawn = compose_hardware(&mut self.device, client, view, None, &mut self.layer)
            .and_then(|drawn| drawn.ok_or_else(|| "the device skipped the frame".to_owned()));
        let Some(file) = file else {
            return drawn.is_ok();
        };
        self.asked += 1;
        let path = self.folder.join(file);
        let done = drawn
            .and_then(|_| self.device.read_back())
            .and_then(|frame| {
                let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
                std::fs::write(&path, png).map_err(|e| e.to_string())
            });
        match done {
            Ok(()) => {
                self.written += 1;
                true
            }
            Err(e) => {
                println!("water review: {file}: {e}");
                false
            }
        }
    }

    /// One still: the view drawn once unseen (what a first view waits for
    /// has then arrived), then written.
    fn still(&mut self, client: &mut Client, name: &str, camera: Camera, what: &str) {
        if !self.kept(name) {
            return;
        }
        self.shoot(client, camera, None);
        let file = format!("water-{name}.png");
        if self.shoot(client, camera, Some(&file)) {
            let (eye, target) = camera.placement(client);
            println!(
                "water review: {file} from ({:.0}, {:.0}, {:.0}) at ({:.0}, {:.0}, {:.0}): {what}",
                eye.x, eye.y, eye.z, target.x, target.y, target.z
            );
        }
    }

    /// **One act's clip**: a frame from each camera, then `ticks` steps
    /// under `each`'s actions, `frames` times over.
    fn clip(
        &mut self,
        client: &mut Client,
        stage: &Stage,
        act: &str,
        cameras: &[(&str, Camera)],
        seconds: f32,
        mut each: impl FnMut(&mut Client) -> ActionState,
    ) {
        let ticks = number(TICKS_ENV, 6.0).clamp(1.0, 181.0) as usize;
        let seconds = number(SECONDS_ENV, seconds).clamp(0.1, 60.0);
        let frames = (seconds * TICKS_A_SECOND / ticks as f32).ceil() as usize;
        for (name, camera) in cameras {
            if self.kept(name) {
                let (eye, target) = camera.placement(client);
                println!(
                    "water review: {act}: camera {name} from ({:.0}, {:.0}, {:.0}) at ({:.0}, {:.0}, {:.0}), {frames} frames {ticks} ticks apart",
                    eye.x, eye.y, eye.z, target.x, target.y, target.z
                );
                // Unseen once, for what a first view waits for.
                self.shoot(client, *camera, None);
            }
        }
        let first = client.runtime.tick;
        let mut was_supported = client.runtime.pilots[0].mech.supported;
        for k in 0..frames {
            client.effect_animation.update(
                &client.sim.runtime.effects,
                &client.effects,
                client.sim.runtime.tick,
            );
            for (name, camera) in cameras {
                if self.kept(name) {
                    let file = format!("water-{act}-{name}-{k:03}.png");
                    self.shoot(client, *camera, Some(&file));
                }
            }
            let mech = &client.runtime.pilots[0].mech;
            let p = mech.position;
            println!(
                "water review: {act} frame {k} tick {} (+{}): the Mech at ({:.0}, {:.0}, {:.0}), {} deep, {:.1} km/h, heat {:.1}, the water's share {:.3}, supported {}",
                client.runtime.tick,
                client.runtime.tick - first,
                p.x,
                p.y,
                p.z,
                stage
                    .rivers
                    .water(f64::from(p.x), f64::from(p.z))
                    .map_or_else(
                        || "out of the water".to_owned(),
                        |level| format!("{:.2} m", (level - f64::from(p.y)) / 100.0)
                    ),
                crate::wading::kph(mech),
                mech.heat.current,
                mech.water_cooling,
                mech.supported
            );
            for _ in 0..ticks {
                let actions = each(client);
                Simulation::step(client, &actions);
                client.leave_cockpit_due();
                gaits(client);
                let supported = client.runtime.pilots[0].mech.supported;
                if supported != was_supported {
                    println!(
                        "water review: {act}: the Mech {} at tick {} (+{})",
                        if supported {
                            "comes down"
                        } else {
                            "leaves the ground"
                        },
                        client.runtime.tick,
                        client.runtime.tick - first
                    );
                    was_supported = supported;
                }
            }
        }
    }
}

/// The places the acts happen at, from the river alone.
struct Stage {
    rivers: RiverField,
    /// The ford's step of the course, and +1 where the course's steps run
    /// downstream, -1 where they run up it.
    k: usize,
    downstream: f64,
    /// The lake nearest the ford, by its place among the river's.
    lake: Option<usize>,
}

impl Stage {
    fn of(client: &Client) -> Option<Self> {
        let rivers = client
            .relief_ground
            .as_ref()?
            .terrain()
            .relief
            .rivers()?
            .clone();
        let points = rivers.points();
        let levels = rivers.levels();
        let n = points.len();
        let me = client.runtime.pilots[0].mech.position;
        let near = |p: [f64; 2]| (p[0] - f64::from(me.x)).hypot(p[1] - f64::from(me.z));
        // A step with water for 200 m either way (100 m, where none has),
        // clear of every lake, the nearest the spawn.
        let wet = |k: usize| rivers.water(points[k][0], points[k][1]).is_some();
        let open = |k: usize| {
            rivers
                .lakes()
                .iter()
                .all(|lake| lake.past_shore(points[k][0], points[k][1]) > 6_000.0)
        };
        let fits = |k: usize, reach: usize| {
            k > reach && k + reach + 1 < n && (k - reach..=k + reach).all(|j| wet(j) && open(j))
        };
        let nearest = |reach: usize| {
            (0..n)
                .filter(|&k| fits(k, reach))
                .min_by(|&a, &b| near(points[a]).total_cmp(&near(points[b])))
        };
        let k = nearest(10).or_else(|| nearest(5))?;
        let moved = number(FORD_ENV, 0.0) as i64;
        let k = usize::try_from(k as i64 + moved)
            .ok()
            .filter(|&k| fits(k, 3))
            .unwrap_or(k);
        let downstream = if levels[0] >= levels[n - 1] {
            1.0
        } else {
            -1.0
        };
        let lake = (0..rivers.lakes().len()).min_by(|&a, &b| {
            let d = |i: usize| {
                let c = rivers.lakes()[i].centre;
                (c[0] - points[k][0]).hypot(c[1] - points[k][1])
            };
            d(a).total_cmp(&d(b))
        });
        Some(Self {
            rivers,
            k,
            downstream,
            lake,
        })
    }

    /// The course's way downstream at the ford.
    fn way(&self) -> (f64, f64) {
        let points = self.rivers.points();
        let (a, b) = (points[self.k - 1], points[self.k + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dz);
        (self.downstream * dx / length, self.downstream * dz / length)
    }

    /// The place `along` the flow from the ford and `side` to its left.
    fn at(&self, along: f64, side: f64) -> [f64; 2] {
        let (tx, tz) = self.way();
        let p = self.rivers.points()[self.k];
        [p[0] + along * tx - side * tz, p[1] + along * tz + side * tx]
    }

    /// The water's level at the ford, and the bed's half width there.
    fn level(&self) -> f32 {
        self.rivers.levels()[self.k] as f32
    }

    fn half(&self) -> f64 {
        self.rivers.widths()[self.k]
    }

    /// The course's step `steps` downstream of the ford, kept on the course.
    fn step(&self, steps: i64) -> usize {
        let n = self.rivers.points().len() as i64;
        (self.k as i64 + steps * self.downstream as i64).clamp(0, n - 1) as usize
    }

    /// **The deep water** the drop and the hot Mech use, its level, and
    /// the way from it to the nearest shore: 45 m inside the nearest
    /// lake's shore on the ford's side, or the ford's middle.
    fn deep(&self) -> ([f64; 2], f32, (f64, f64)) {
        let Some(lake) = self.lake.map(|i| self.rivers.lakes()[i]) else {
            let (tx, tz) = self.way();
            return (self.at(0.0, 0.0), self.level(), (-tz, tx));
        };
        let ford = self.rivers.points()[self.k];
        let (dx, dz) = (ford[0] - lake.centre[0], ford[1] - lake.centre[1]);
        let length = dx.hypot(dz).max(1.0);
        let (dx, dz) = (dx / length, dz / length);
        let shore = lake.shore_radius(
            lake.centre[0] + dx * lake.radius,
            lake.centre[1] + dz * lake.radius,
        );
        let out = (shore - 4_500.0).max(0.0);
        (
            [lake.centre[0] + dx * out, lake.centre[1] + dz * out],
            lake.level as f32,
            (dx, dz),
        )
    }
}

/// The simulation's ground under `(x, z)`.
fn ground(client: &Client, p: [f64; 2]) -> f32 {
    client
        .runtime
        .support
        .height_below(p[0] as f32, p[1] as f32, 1.0e6)
}

/// A point `up` over the ground at `p`, or over `level` where that is
/// higher (a camera over the water).
fn over(client: &Client, p: [f64; 2], level: f32, up: f32) -> Vec3 {
    Vec3::new(p[0] as f32, ground(client, p).max(level) + up, p[1] as f32)
}

fn on(p: [f64; 2], y: f32) -> Vec3 {
    Vec3::new(p[0] as f32, y, p[1] as f32)
}

/// Stand the player on the ground at `p`, facing `toward`, at rest.
fn stand(client: &mut Client, p: [f64; 2], toward: [f64; 2]) {
    let y = ground(client, p);
    place(client, p, y, toward, true);
}

fn place(client: &mut Client, p: [f64; 2], y: f32, toward: [f64; 2], supported: bool) {
    let at = Vector3 {
        x: p[0] as f32,
        y,
        z: p[1] as f32,
    };
    let pilot = &mut client.runtime.pilots[0];
    pilot.mech.position = at;
    pilot.mech.integrated_position = at;
    pilot.previous_position = at;
    pilot.mech.heading_degrees = ((toward[0] - p[0]).atan2(toward[1] - p[1])).to_degrees() as f32;
    pilot.mech.motion_x.velocity = 0.0;
    pilot.mech.motion_y.velocity = 0.0;
    pilot.mech.motion_z.velocity = 0.0;
    pilot.mech.supported = supported;
}

/// **The course's census**: its steps in water by the simulation's rule,
/// and the steps where the drawn sheet stands over the bed (the level over
/// the relief's own height at the course's middle) and that rule says
/// there is no water.
fn census(client: &Client, stage: &Stage) {
    let Some(ground) = client.relief_ground.as_ref() else {
        return;
    };
    let relief = &ground.terrain().relief;
    let rivers = &stage.rivers;
    let (points, levels) = (rivers.points(), rivers.levels());
    let mut wet = 0;
    let mut drawn_dry: Vec<(usize, f64)> = Vec::new();
    let mut deepest = 0.0_f64;
    for (k, p) in points.iter().enumerate() {
        let depth = (levels[k] - relief.height(p[0], p[1])) / 100.0;
        if rivers.water(p[0], p[1]).is_some() {
            wet += 1;
            deepest = deepest.max(depth);
        } else if depth > 0.05 {
            drawn_dry.push((k, depth));
        }
    }
    println!(
        "water review: the course has {} steps of 20 m, {wet} of them in water by the simulation's rule (the deepest middle {deepest:.2} m), {} lakes; the ford is step {} at ({:.0}, {:.0}), its bed {:.1} m wide, its water at {:.2} m",
        points.len(),
        rivers.lakes().len(),
        stage.k,
        points[stage.k][0],
        points[stage.k][1],
        2.0 * stage.half() / 100.0,
        f64::from(stage.level()) / 100.0
    );
    let most = drawn_dry.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1));
    match most {
        Some((k, depth)) => println!(
            "water review: {} steps are drawn as water where the simulation's rule says there is none (a clearing's ramp): the deepest {depth:.2} m at step {k}, ({:.0}, {:.0}); steps {:?}",
            drawn_dry.len(),
            points[k][0],
            points[k][1],
            drawn_dry.iter().map(|(k, _)| *k).collect::<Vec<_>>()
        ),
        None => println!(
            "water review: no step is drawn as water where the simulation's rule says there is none"
        ),
    }
}

/// Run the acts; how many frames were written, and how many asked for.
pub fn run(client: &mut Client) -> (usize, usize) {
    let Some(stage) = Stage::of(client) else {
        println!("water review: no river here (a scene with a course, the ground detail on)");
        return (0, 0);
    };
    census(client, &stage);
    let mut shooter = match Shooter::new(client) {
        Ok(shooter) => shooter,
        Err(why) => {
            println!("water review: {why}");
            return (0, 0);
        }
    };
    client.hud_off = true;
    let spawn = {
        let p = client.runtime.pilots[0].mech.position;
        [f64::from(p.x), f64::from(p.z)]
    };
    let acts = std::env::var(ACTS_ENV).unwrap_or_else(|_| "stills".to_owned());
    for act in acts.split(',').map(str::trim).filter(|a| !a.is_empty()) {
        match act {
            "stills" => stills(client, &stage, &mut shooter, spawn),
            "ford" => ford(client, &stage, &mut shooter),
            "wade" => wade(client, &stage, &mut shooter),
            "drop" => drop_in(client, &stage, &mut shooter),
            "hot" => hot(client, &stage, &mut shooter),
            "seat" => seat(client, &stage, &mut shooter),
            "shots" => shots(client, &stage, &mut shooter),
            "views" => views(client, &mut shooter),
            other => {
                println!(
                    "water review: no act {other:?} (stills, ford, wade, drop, hot, seat, shots, views)"
                );
            }
        }
    }
    client.review_camera = None;
    client.hud_off = false;
    (shooter.written, shooter.asked)
}

/// **The lever's fixed cameras** (`views`): each `<name>:<eye>:<target>`,
/// world metres, a height `+<m>` over the ground or the water there.
fn views(client: &mut Client, shooter: &mut Shooter) {
    let Ok(text) = std::env::var(VIEWS_ENV) else {
        println!("water review: views: {VIEWS_ENV} names no camera");
        return;
    };
    let point = |word: &str| -> Option<Vec3> {
        let parts: Vec<&str> = word.split(',').map(str::trim).collect();
        let [x, y, z] = parts[..] else {
            return None;
        };
        let (x, z) = (
            x.parse::<f64>().ok()? * 100.0,
            z.parse::<f64>().ok()? * 100.0,
        );
        let y = if let Some(up) = y.strip_prefix('+') {
            let up = up.parse::<f32>().ok()? * 100.0;
            let p = [x, z];
            let water = client
                .relief_ground
                .as_ref()
                .and_then(|g| g.terrain().relief.rivers())
                .and_then(|r| r.water(x, z))
                .map_or(f32::NEG_INFINITY, |w| w as f32);
            ground(client, p).max(water) + up
        } else {
            y.parse::<f32>().ok()? * 100.0
        };
        Some(Vec3::new(x as f32, y, z as f32))
    };
    let mut cameras = Vec::new();
    for entry in text.split(';').map(str::trim).filter(|e| !e.is_empty()) {
        let parts: Vec<&str> = entry.split(':').collect();
        let [name, eye, target] = parts[..] else {
            println!("water review: views: {entry:?} is not <name>:<eye>:<target>");
            continue;
        };
        let (Some(eye), Some(target)) = (point(eye), point(target)) else {
            println!("water review: views: {entry:?}: a place is not three numbers");
            continue;
        };
        cameras.push((name.to_owned(), eye, target));
    }
    for (name, eye, target) in cameras {
        let camera = Camera::Fixed { eye, target };
        shooter.still(
            client,
            &format!("view-{name}"),
            camera,
            &format!(
                "{name}:{:.2},{:.2},{:.2}:{:.2},{:.2},{:.2}",
                eye.x / 100.0,
                eye.y / 100.0,
                eye.z / 100.0,
                target.x / 100.0,
                target.y / 100.0,
                target.z / 100.0
            ),
        );
    }
}

/// The cameras behind the Mech and beside it.
const CHASE: Camera = Camera::Chase {
    back: 2_400.0,
    up: 900.0,
    side: 700.0,
};

fn stills(client: &mut Client, stage: &Stage, shooter: &mut Shooter, spawn: [f64; 2]) {
    let level = stage.level();
    let half = stage.half();
    // The Mech in the river's middle, looking downstream.
    stand(client, stage.at(0.0, 0.0), stage.at(1_000.0, 0.0));
    shooter.still(
        client,
        "river-chase",
        CHASE,
        "behind the Mech standing in the river's middle, looking downstream",
    );
    let mech = client.runtime.pilots[0].mech.position;
    shooter.still(
        client,
        "river-bank",
        Camera::Fixed {
            eye: over(client, stage.at(-1_500.0, half + 1_800.0), level, 700.0),
            target: Vec3::new(mech.x, level + 300.0, mech.z),
        },
        "from the bank, 7 m up, the Mech standing in the river's middle",
    );
    shooter.still(
        client,
        "river-above",
        Camera::Fixed {
            eye: over(client, stage.at(-22_000.0, 0.0), level, 6_000.0),
            target: on(stage.at(12_000.0, 0.0), level),
        },
        "60 m over the course 220 m upstream, looking down a run of 340 m",
    );
    shooter.still(
        client,
        "river-plan",
        Camera::Fixed {
            eye: on(stage.at(0.0, 0.0), level + 30_000.0),
            target: on(stage.at(100.0, 0.0), level),
        },
        "in plan from 300 m over the ford, downstream up the frame",
    );
    // The lake, the Mech in its deep water.
    let lake = stage.lake.map(|i| stage.rivers.lakes()[i]);
    if let Some(lake) = lake {
        let (deep, lake_level, (dx, dz)) = stage.deep();
        stand(client, deep, lake.centre);
        shooter.still(
            client,
            "lake-chase",
            CHASE,
            "behind the Mech standing in the lake's deep water, looking at its middle",
        );
        let shore = lake.shore_radius(
            lake.centre[0] + dx * lake.radius,
            lake.centre[1] + dz * lake.radius,
        );
        let beyond = |metres: f64| {
            [
                lake.centre[0] + dx * (shore + metres * 100.0),
                lake.centre[1] + dz * (shore + metres * 100.0),
            ]
        };
        shooter.still(
            client,
            "lake-above",
            Camera::Fixed {
                eye: over(client, beyond(35.0), lake_level, 3_500.0),
                target: on(lake.centre, lake_level),
            },
            "the lake from 35 m up, 35 m beyond its shore, the Mech in its deep water",
        );
        // The Mech out of the way: the eye's views.
        stand(client, spawn, stage.at(0.0, 0.0));
        shooter.still(
            client,
            "lake-eye",
            Camera::Fixed {
                eye: over(client, beyond(-8.0), lake_level, 900.0),
                target: on(lake.centre, lake_level),
            },
            "a wading Mech's eye 8 m inside the lake's shore, 9 m up, looking at its middle",
        );
        shooter.still(
            client,
            "lake-shore",
            Camera::Fixed {
                eye: over(client, beyond(5.0), lake_level, 450.0),
                target: on(beyond(-9.0), lake_level),
            },
            "the lake's shore close by, from 4.5 m up on the bank",
        );
    }
    stand(client, spawn, stage.at(0.0, 0.0));
    shooter.still(
        client,
        "river-eye",
        Camera::Fixed {
            eye: on(stage.at(-1_000.0, 0.0), level + 900.0),
            target: on(stage.at(8_000.0, 0.0), level),
        },
        "a wading Mech's eye in the river's middle, 9 m over the water, looking 90 m downstream",
    );
    shooter.still(
        client,
        "river-shore",
        Camera::Fixed {
            eye: over(client, stage.at(0.0, half + 500.0), level, 450.0),
            target: on(stage.at(1_400.0, half - 300.0), level),
        },
        "the river's shore close by, from 4.5 m up on the bank",
    );
    // The course from far off: the eye over the course's own steps.
    for (name, steps) in [("far-0600", 30_i64), ("far-1200", 60), ("far-2000", 100)] {
        let points = stage.rivers.points();
        let n = points.len() as i64;
        let k = stage.k as i64;
        // Whichever way has the course that far; upstream first.
        let from = [
            k - steps * stage.downstream as i64,
            k + steps * stage.downstream as i64,
        ]
        .into_iter()
        .find(|j| (0..n).contains(j));
        let Some(from) = from else {
            println!("water review: {name}: the course does not run that far from the ford");
            continue;
        };
        let eye = points[from as usize];
        let distance = (eye[0] - points[stage.k][0]).hypot(eye[1] - points[stage.k][1]);
        shooter.still(
            client,
            name,
            Camera::Fixed {
                eye: over(client, eye, level, 6_000.0),
                target: on(stage.at(0.0, 0.0), level),
            },
            &format!(
                "the ford from 60 m over the course {:.0} m off as the crow flies",
                distance / 100.0
            ),
        );
    }
}

/// **The planted walk, stepped as a flight's frame steps it** (`RULE` 83;
/// nothing under Recovered): every Mech's feet planted from the poses at this
/// tick, so a walk in a clip plants (and throws its footfall bursts) as it is
/// flown. Without this a probe's walkers all take the archive cycle.
fn gaits(client: &mut Client) {
    let eye = client.placement(ViewMode::Chase).eye;
    #[allow(clippy::cast_precision_loss)]
    let time = client.runtime.tick as f64 / f64::from(TICKS_A_SECOND);
    client.step_mech_gaits(time, eye);
}

fn throttle() -> ActionState {
    ActionState {
        throttle: number(THROTTLE_ENV, 1.0).clamp(0.0, 1.0),
        ..ActionState::default()
    }
}

/// **The ford**: from 25 m back from the left bank across to the right.
fn ford(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (level, half) = (stage.level(), stage.half());
    stand(
        client,
        stage.at(0.0, half + 2_500.0),
        stage.at(0.0, -half - 2_500.0),
    );
    let cameras = [
        // Over the river 40 m downstream, looking up it: the crossing runs
        // across the frame, the water in front of it.
        (
            "river",
            Camera::Fixed {
                eye: on(stage.at(4_000.0, 0.0), level + 600.0),
                target: on(stage.at(0.0, 0.0), level + 350.0),
            },
        ),
        (
            "above",
            Camera::Fixed {
                eye: on(stage.at(-2_500.0, 0.0), level + 4_500.0),
                target: on(stage.at(500.0, 0.0), level),
            },
        ),
        ("chase", CHASE),
    ];
    let actions = throttle();
    shooter.clip(client, stage, "ford", &cameras, 6.0, |_| actions);
}

/// **The wade**: from 160 m upstream down the river's middle, the heading
/// set each tick at the course 40 m ahead; filmed from 60 m short of the
/// ford, at its pace by then.
fn wade(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (level, half) = (stage.level(), stage.half());
    let points = stage.rivers.points().to_vec();
    let start = stage.step(-8);
    stand(client, points[start], points[stage.step(-7)]);
    let mut cameras = vec![
        (
            "bank",
            Camera::Fixed {
                eye: over(client, stage.at(1_000.0, half + 2_600.0), level, 700.0),
                target: on(stage.at(0.0, 0.0), level + 300.0),
            },
        ),
        (
            "above",
            Camera::Fixed {
                eye: on(stage.at(-3_000.0, 1_200.0), level + 4_500.0),
                target: on(stage.at(500.0, 0.0), level),
            },
        ),
        ("chase", CHASE),
    ];
    if number(SEAT_ENV, 0.0) > 0.0 {
        client.runtime.pilots[0].cockpit_view = true;
        cameras.push(("seat", Camera::Seat));
    }
    let actions = throttle();
    let ahead = 2 * stage.downstream as i64;
    let last = points.len() as i64 - 1;
    let ford = points[stage.k];
    let steer = |client: &mut Client| {
        let pilot = &mut client.runtime.pilots[0];
        let (x, z) = (
            f64::from(pilot.mech.position.x),
            f64::from(pilot.mech.position.z),
        );
        let nearest = (0..points.len())
            .min_by(|&a, &b| {
                (points[a][0] - x)
                    .hypot(points[a][1] - z)
                    .total_cmp(&(points[b][0] - x).hypot(points[b][1] - z))
            })
            .unwrap_or(0);
        let aim = points[(nearest as i64 + ahead).clamp(0, last) as usize];
        pilot.mech.heading_degrees = (aim[0] - x).atan2(aim[1] - z).to_degrees() as f32;
        actions
    };
    // Unseen, until the Mech is at its pace 60 m short of the ford.
    for _ in 0..30 * 181 {
        let p = client.runtime.pilots[0].mech.position;
        if (f64::from(p.x) - ford[0]).hypot(f64::from(p.z) - ford[1]) < 6_000.0 {
            break;
        }
        let actions = steer(client);
        Simulation::step(client, &actions);
        client.leave_cockpit_due();
        gaits(client);
    }
    shooter.clip(client, stage, "wade", &cameras, 7.0, steer);
}

/// **The drop**: let go over the deep water, falling at 5 units a tick.
fn drop_in(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (deep, level, (dx, dz)) = stage.deep();
    let height = number(DROP_ENV, 20.0).clamp(1.0, 200.0) * 100.0;
    let toward = [deep[0] + dx * 1_000.0, deep[1] + dz * 1_000.0];
    place(client, deep, level + height, toward, false);
    client.runtime.pilots[0].mech.motion_y.velocity = -5.0;
    let off = |metres: f64| [deep[0] + dx * metres * 100.0, deep[1] + dz * metres * 100.0];
    let cameras = [
        (
            "near",
            Camera::Fixed {
                eye: on(off(34.0), level + 700.0),
                target: on(deep, level + 350.0),
            },
        ),
        (
            "above",
            Camera::Fixed {
                eye: on(off(14.0), level + 4_200.0),
                target: on(deep, level),
            },
        ),
    ];
    let idle = ActionState::default();
    shooter.clip(client, stage, "drop", &cameras, 6.0, |_| idle);
}

/// **The hot Mech**: stood in the deep water, its heat held.
fn hot(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (deep, level, (dx, dz)) = stage.deep();
    let heat = number(HEAT_ENV, 80.0);
    let toward = [deep[0] + dx * 1_000.0, deep[1] + dz * 1_000.0];
    stand(client, deep, toward);
    let off = |metres: f64, across: f64| {
        [
            deep[0] + dx * metres * 100.0 - dz * across * 100.0,
            deep[1] + dz * metres * 100.0 + dx * across * 100.0,
        ]
    };
    let cameras = [
        (
            "near",
            Camera::Fixed {
                eye: on(off(24.0, 8.0), level + 600.0),
                target: on(deep, level + 400.0),
            },
        ),
        (
            "close",
            Camera::Fixed {
                eye: on(off(11.0, -4.0), level + 300.0),
                target: on(deep, level + 200.0),
            },
        ),
    ];
    let idle = ActionState::default();
    shooter.clip(client, stage, "hot", &cameras, 4.0, |client| {
        client.runtime.pilots[0].mech.heat.current = heat;
        idle
    });
}

/// **The hot Mech from its own seat**: stood in the deep water as `hot`
/// stands it, its heat held, seen through its own canopy and from `hot`'s
/// near camera at the same ticks; the torso tilted by [`TILT_ENV`].
fn seat(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (deep, level, (dx, dz)) = stage.deep();
    let heat = number(HEAT_ENV, 80.0);
    let tilt = number(TILT_ENV, 0.0).clamp(-45.0, 45.0);
    let toward = [deep[0] + dx * 1_000.0, deep[1] + dz * 1_000.0];
    stand(client, deep, toward);
    client.runtime.pilots[0].cockpit_view = true;
    let near = [
        deep[0] + dx * 2_400.0 - dz * 800.0,
        deep[1] + dz * 2_400.0 + dx * 800.0,
    ];
    let cameras = [
        ("seat", Camera::Seat),
        (
            "near",
            Camera::Fixed {
                eye: on(near, level + 600.0),
                target: on(deep, level + 400.0),
            },
        ),
    ];
    let idle = ActionState::default();
    shooter.clip(client, stage, "seat", &cameras, 4.0, |client| {
        let mech = &mut client.runtime.pilots[0].mech;
        mech.heat.current = heat;
        mech.torso_tilt_ramp.current = tilt / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE;
        mech.torso_pan_ramp.current = 0.0;
        idle
    });
}

/// **Shots and a landing**: river-review's row of splashes, thrown as the
/// clip starts, 20 m apart from 120 m downstream of the ford: a machine
/// gun's, a laser's, an autocannon's, an LRM's and an Arrow IV's, and a
/// jump's landing.
fn shots(client: &mut Client, stage: &Stage, shooter: &mut Shooter) {
    let (level, half) = (stage.level(), stage.half());
    stand(
        client,
        stage.at(-6_000.0, half + 3_000.0),
        stage.at(0.0, 0.0),
    );
    let sizes = [
        crate::wading::shot_splash(5, true),
        crate::wading::shot_splash(1, false),
        crate::wading::shot_splash(5, false),
        crate::wading::shot_splash(4, false),
        crate::wading::shot_splash(10, false),
        (900.0, 450.0, 1.0, 1.0),
    ];
    let tick = client.runtime.tick;
    let points = stage.rivers.points();
    for (n, (width, height, _, _)) in sizes.iter().enumerate() {
        let p = points[stage.step(6 + n as i64)];
        let Some(surface) = stage.rivers.water(p[0], p[1]) else {
            println!("water review: shots: no water for splash {n}");
            continue;
        };
        client
            .wading
            .throw([p[0], surface, p[1]], *width, *height, tick);
    }
    // From the bank 50 m off the row's middle, across the course there.
    let (a, middle, b) = (
        points[stage.step(7)],
        points[stage.step(8)],
        points[stage.step(9)],
    );
    let length = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
    let (tx, tz) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
    let eye = [
        middle[0] + tx * 1_000.0 - tz * 5_000.0,
        middle[1] + tz * 1_000.0 + tx * 5_000.0,
    ];
    let cameras = [(
        "bank",
        Camera::Fixed {
            eye: over(client, eye, level, 1_200.0),
            target: on(
                [middle[0] + tx * 1_000.0, middle[1] + tz * 1_000.0],
                level + 300.0,
            ),
        },
    )];
    let idle = ActionState::default();
    shooter.clip(client, stage, "shots", &cameras, 2.5, |_| idle);
}
