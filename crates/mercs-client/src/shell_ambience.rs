//! **The MechBay's ambience**: small, living detail in the authored room,
//! asked for by the owner on 2026-09-24. None of it is recovered: the
//! original's bay is a still picture with a few looping lights.
//!
//! - The hanging cables sway slowly. They are merged into the room's large
//!   meshes, so at load [`tag_cables`] finds each one by its measured bounds
//!   and marks its vertices [`CABLE_SECTION`]. The shader swings those about
//!   the ceiling, the lowest parts furthest. The package is not changed.
//! - Now and then a work lamp flickers, its fitting's glow with it.
//! - The catwalk's amber insets follow the chase lights the package already
//!   animates, which before this glowed at a constant level.
//! - Rarely, a Dropship takes off beyond the roof. The lamps stutter, the
//!   cables swing harder, the camera rumbles and settles, and an amber glow
//!   comes through the clerestory ([`Takeoff`]).
//!
//! - Now and then a welder works on the Mech in garage B or C, never both at
//!   once, in sessions of bursts with long quiet between. The torch is on the
//!   far side of the Mech's other leg, out of the camera's sight: sparks spray
//!   out, bounce on the floor and die, and a blue-white arc light flickers on
//!   the garage and the Mech. The welder stops while the lab has its Mech in
//!   view.
//! - Dust drifts, dense, in the work lamps' beams, dimming when its lamp
//!   flickers.
//!
//! Everything here decides; nothing draws. [`Ambience::step`] turns elapsed
//! time into a [`Frame`] of numbers the environment hands to the renderer, so
//! the whole of it can be tested without a GPU.
//!
//! `MERCS_SHELL_AMBIENCE=off` stills it all. `MERCS_SHELL_TAKEOFF=<seconds>`
//! schedules the first takeoff that many seconds after the room loads, so a
//! flight can see one without waiting minutes for chance, and
//! `MERCS_SHELL_WELDING=on` keeps the welder in session, its bursts still
//! starting and stopping.

use crate::hardware::shell_world::scene::{LightTweak, Manifest, point_light};
use crate::hardware::shell_world::{Mesh, Particle};

/// The section value a swaying cable's vertices carry. Anatomy is 0 to 7 and
/// scenery 255; picking reports only anatomy, so a cable is never picked.
pub const CABLE_SECTION: u32 = 254;

/// **The 18 hanging cables**, measured from the package (2026-09-24): each is
/// one connected piece of its batch once coincident vertices are welded, and
/// these are its bounds in metres. Three kinds, from the authoring scripts:
/// U-shaped service cables hung from two points at z 23.2, single drops from
/// one point at z 22.2, and slack cables strung diagonally at z 22.0.
pub const CABLES: [(&str, [f32; 3], [f32; 3]); 18] = [
    ("room-near", [-14.05, -12.05, 11.92], [-9.64, -6.95, 22.01]),
    ("room-near", [-13.06, -10.06, 7.12], [-7.94, -9.94, 23.21]),
    ("room-near", [-8.06, -6.07, 8.12], [-2.94, -5.93, 23.21]),
    ("room-near", [-13.51, -6.03, 9.68], [-11.97, -5.97, 22.20]),
    ("room-near", [-0.06, -5.07, 9.12], [5.06, -4.93, 23.21]),
    ("room-near", [-9.05, -5.05, 13.23], [-4.72, 0.05, 22.01]),
    ("room-near", [2.94, -2.07, 11.12], [8.06, -1.93, 23.21]),
    ("room-near", [-10.51, -0.03, 9.68], [-8.97, 0.03, 22.20]),
    ("room-near", [-5.06, 3.95, 13.94], [-0.77, 9.05, 22.01]),
    ("room-near", [-5.51, 4.97, 9.68], [-3.97, 5.03, 22.20]),
    ("room-near", [10.97, 7.97, 13.15], [16.03, 8.03, 23.21]),
    ("room-far", [12.94, 9.95, 13.94], [17.23, 15.05, 22.01]),
    ("room-far", [2.94, 9.97, 13.18], [3.94, 10.03, 22.20]),
    ("room-far", [-11.03, 11.97, 14.15], [-5.97, 12.03, 23.21]),
    ("room-far", [11.97, 19.97, 15.15], [17.03, 20.03, 23.21]),
    ("room-far", [15.95, 24.95, 11.41], [20.39, 30.05, 22.01]),
    ("room-far", [7.49, 25.97, 9.68], [9.03, 26.03, 22.20]),
    ("room-far", [8.97, 28.97, 16.15], [14.03, 29.03, 23.21]),
];

/// How closely a piece's bounds must match a table entry, in metres.
const CABLE_TOLERANCE: f32 = 0.03;

/// **Mark the cables in one of the MechBay's batches** as [`CABLE_SECTION`],
/// returning how many of the table's cables for that batch were found. Pieces
/// are connected through shared indices and through coincident positions
/// (1 mm), because a cable's texture seams split its vertices.
pub fn tag_cables(batch: &str, mesh: &mut Mesh) -> usize {
    let wanted: Vec<_> = CABLES.iter().filter(|(b, _, _)| *b == batch).collect();
    if wanted.is_empty() {
        return 0;
    }
    let n = mesh.vertices.len();
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn find(parent: &mut [u32], mut a: u32) -> u32 {
        while parent[a as usize] != a {
            parent[a as usize] = parent[parent[a as usize] as usize];
            a = parent[a as usize];
        }
        a
    }
    let union = |parent: &mut Vec<u32>, a: u32, b: u32| {
        let (ra, rb) = (find(parent, a), find(parent, b));
        if ra != rb {
            parent[ra as usize] = rb;
        }
    };
    for t in mesh.indices.chunks_exact(3) {
        union(&mut parent, t[0], t[1]);
        union(&mut parent, t[0], t[2]);
    }
    let mut seen = std::collections::HashMap::with_capacity(n);
    for (i, v) in mesh.vertices.iter().enumerate() {
        let key = v.position.map(|x| (x * 1000.).round() as i64);
        match seen.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => {
                union(&mut parent, i as u32, *e.get());
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(i as u32);
            }
        }
    }
    let mut bounds = std::collections::HashMap::<u32, ([f32; 3], [f32; 3])>::new();
    for (i, v) in mesh.vertices.iter().enumerate() {
        let root = find(&mut parent, i as u32);
        let b = bounds.entry(root).or_insert((v.position, v.position));
        for k in 0..3 {
            b.0[k] = b.0[k].min(v.position[k]);
            b.1[k] = b.1[k].max(v.position[k]);
        }
    }
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() <= CABLE_TOLERANCE);
    let cables: std::collections::HashSet<u32> = bounds
        .iter()
        .filter(|(_, (lo, hi))| {
            wanted
                .iter()
                .any(|(_, a, b)| near(*lo, *a) && near(*hi, *b))
        })
        .map(|(root, _)| *root)
        .collect();
    for i in 0..n {
        if cables.contains(&find(&mut parent, i as u32)) {
            mesh.vertices[i].section = CABLE_SECTION;
        }
    }
    cables.len()
}

/// What the renderer is told for one frame.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// One per practical light, in the manifest's order.
    pub tweaks: Vec<LightTweak>,
    /// The shader's `frame.ambience`: the sway clock in seconds (wrapped at
    /// [`SWAY_PERIOD`]), the cables' sway in metres at their lowest, their
    /// turbulence from 0 to 1, and the takeoff's glow from 0 to 1.
    pub shader: [f32; 4],
    /// Added to the camera's eye and target, metres.
    pub shake: [f32; 3],
    /// Added to the room's exposure, stops.
    pub exposure: f32,
    /// A takeoff began this frame: its sound should start.
    pub takeoff_began: bool,
    pub ballast: bool,
    /// One of [`ACCENTS`] is due this frame.
    pub accent: Option<u32>,
    /// Sparks and dust.
    pub particles: Vec<Particle>,
    /// Lights to add after the package's: the welding arcs.
    pub lights: Vec<[f32; 20]>,
}

/// **A garage as the environment sees it**: where a welder would be working
/// on its Mech, the way the sparks fly, and whether anyone may work now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Garage {
    /// The weld, on the Mech's left flank as the garage's camera sees it.
    pub point: [f32; 3],
    /// Which way the sparks spray, roughly.
    pub outward: [f32; 3],
    /// False with no Mech in the garage, or with the lab looking at it.
    pub working: bool,
}

/// **The garages a welder works in**: B and C, the second and third, and
/// only one of them at a time (the owner, 2026-09-24).
const WELDING_GARAGES: [usize; 2] = [1, 2];
/// A welding session's length, and the quiet between sessions, seconds.
const SESSION: (f64, f64) = (20., 60.);
const SESSION_REST: (f64, f64) = (45., 150.);
/// Within a session, how long the torch burns and how long it is down.
const BURST: (f64, f64) = (1.5, 6.);
const BURST_GAP: (f64, f64) = (1., 5.);
/// Sparks a second at a welder's steadiest.
const SPARK_RATE: f64 = 110.;
/// The most sparks alive at once, across the garages.
const MAX_SPARKS: usize = 700;
/// Dust motes per work lamp: dense, as the owner asked on 2026-09-24.
const MOTES_PER_LAMP: usize = 60;
/// A mote's brightness in a lit beam most of the time: a quarter of the 0.5
/// it was first given, at the owner's word of 2026-09-24, so dust that is
/// not glinting is only just there. Under the rooms' bloom threshold (0.65)
/// either way, so a resting mote has no halo; the halo belongs to a glint.
const DUST_BRIGHTNESS: f32 = 0.125;
/// Its brightness at the height of a glint, when it catches the light: half
/// the 3 it was first given, at the owner's word of 2026-09-24.
const DUST_GLINT: f32 = 1.5;
/// A mote's half-width, metres: about a centimetre across.
const DUST_WIDTH: f32 = 0.005;
/// Glints: a mote's life is cut into slots this long, and it catches the
/// light in about one slot in `GLINT_ODDS`, rising and falling across it.
const GLINT_SLOT: f32 = 0.35;
const GLINT_ODDS: u64 = 18;
/// How fast a mote swirls, metres a second, on top of its drift.
const DUST_SWIRL: f32 = 0.09;
/// The arc light's colour, energy and reach.
const ARC_COLOUR: [f32; 3] = [0.7, 0.82, 1.0];
const ARC_ENERGY: f32 = 900.;
const ARC_RADIUS: f32 = 9.;

#[derive(Clone, Copy, Debug)]
struct Spark {
    position: [f32; 3],
    velocity: [f32; 3],
    age: f32,
    life: f32,
}

#[derive(Clone, Copy, Debug)]
struct Mote {
    lamp: usize,
    position: [f32; 3],
    drift: [f32; 3],
    /// Its own swirl's phase, so no two motes wander alike.
    phase: f32,
    /// Its own glints' seed.
    seed: u64,
    age: f32,
    life: f32,
}

/// **The bay's welder**: one, so never two garages at once.
#[derive(Clone, Copy, Debug, Default)]
struct Welder {
    /// The garage of the session under way, or `None` between sessions.
    garage: Option<usize>,
    /// When the session ends, or the rest before the next one does.
    session_until: f64,
    /// Within a session: whether the torch is burning, and until when.
    on: bool,
    until: f64,
    owed: f64,
    seed: u64,
}

/// A work lamp's beam, for its dust.
#[derive(Clone, Copy, Debug)]
struct Beam {
    light: usize,
    position: [f32; 3],
    direction: [f32; 3],
    /// The cone's half-width per metre along it.
    spread: f32,
}

/// **The bay's occasional clanks and hisses**, `DATABASE.MW2` items, the
/// owner's choice of 2026-09-24 over a room that only ever talks.
/// **Provisional, picked by measurement rather than by ear** (the owner is
/// to confirm them): 88 is one sharp full-band strike and a rattle after it,
/// 90 a broadband swell that decays like a pneumatic release, 121 a longer
/// such decay. The original lays 88 and 90 over the Starport's background.
pub const ACCENTS: [u32; 3] = [88, 90, 121];
/// The least and most time between accents, seconds.
const ACCENT_GAP: (f64, f64) = (45., 150.);

/// The sway clock's wrap. Every sway frequency in the shader is a whole
/// number of cycles in this period, so the wrap is seamless.
pub const SWAY_PERIOD: f64 = 600.;
/// The cables' sway at their lowest when nothing is happening, metres.
const CALM_SWAY: f32 = 0.12;
/// And at the height of a takeoff.
const TAKEOFF_SWAY: f32 = 0.45;

/// How long a takeoff lasts: the length of the original's takeoff movie's
/// sound, `MTO.SMK`, 181 frames at 15 per second.
pub const TAKEOFF_SECONDS: f64 = 12.07;
/// The least and most time between takeoffs, seconds.
const TAKEOFF_GAP: (f64, f64) = (300., 720.);
/// The least and most time between one lamp's flicker and the next.
const FLICKER_GAP: (f64, f64) = (20., 60.);
/// How strongly the camera rumbles at a takeoff's height, metres.
const RUMBLE: f32 = 0.035;

/// A lamp stuttering: which light, when it began, how long, and the seed of
/// its pattern.
#[derive(Clone, Copy, Debug)]
struct Flicker {
    light: usize,
    start: f64,
    length: f64,
    seed: u64,
}

/// A Dropship leaving, from its start.
#[derive(Clone, Copy, Debug)]
struct Takeoff {
    start: f64,
}

impl Takeoff {
    /// How much is happening, 0 to 1: a quick rise as the engines light, a
    /// hold, and a long settling as it climbs away.
    fn intensity(&self, time: f64) -> f32 {
        let t = time - self.start;
        if !(0. ..TAKEOFF_SECONDS).contains(&t) {
            return 0.;
        }
        let rise = smooth((t / 1.5) as f32);
        let settle = 1. - smooth(((t - 5.) / (TAKEOFF_SECONDS - 5.)) as f32);
        rise * settle
    }
    /// The glow through the clerestory, 0 to 1: it passes overhead in the
    /// middle of the climb.
    fn glow(&self, time: f64) -> f32 {
        let t = (time - self.start) as f32;
        let centre = 5.5;
        let width = 2.6;
        let x = (t - centre) / width;
        (-x * x).exp() * f32::from(u8::from((0. ..TAKEOFF_SECONDS as f32).contains(&t)))
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// The MechBay's lights, by the role the ambience gives them.
#[derive(Clone, Debug, Default)]
struct Roles {
    /// The work lamps' beams, for the dust in them.
    beams: Vec<Beam>,
    /// Work lamps that can flicker, with their fittings' glow.
    lamps: Vec<usize>,
    /// The catwalk chase, whose insets follow the lights.
    catwalk: Vec<usize>,
    /// The red sky through the clerestory, which the takeoff turns amber.
    sky: Vec<usize>,
}

impl Roles {
    fn of(manifest: &Manifest) -> Self {
        let mut roles = Self::default();
        for (i, light) in manifest.lights.iter().enumerate() {
            let name = light.name.as_str();
            let has = |part: &str| name.contains(part);
            if has("white work beam")
                || has("white shaft")
                || has("Deep left work beam")
                || has("Deep right work beam")
            {
                roles.lamps.push(i);
                let d = light.direction;
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
                let cone = light.cone_cos.unwrap_or(0.94).clamp(0.5, 0.999);
                roles.beams.push(Beam {
                    light: i,
                    position: light.position,
                    direction: d.map(|x| x / length),
                    spread: (1. - cone * cone).sqrt() / cone,
                });
            } else if has("Catwalk chase") {
                roles.catwalk.push(i);
            } else if has("Red sky through clerestory") {
                roles.sky.push(i);
            }
        }
        roles
    }
}

/// How far from a lamp its fitting's glow is taken to be, metres. The
/// fittings sit 0.2 to 0.6 m from their lights.
const LAMP_FITTING: f32 = 0.9;
/// And the catwalk's insets from their chase lights, about 1.1 m.
const CATWALK_INSET: f32 = 1.6;
/// The amber the takeoff's glow turns the sky lights.
const TAKEOFF_AMBER: [f32; 3] = [1.0, 0.55, 0.12];

/// The MechBay's ambience, stepped once a frame.
#[derive(Clone, Debug)]
pub struct Ambience {
    roles: Roles,
    lights: usize,
    sky_colour: Vec<[f32; 3]>,
    time: f64,
    rng: u64,
    flickers: Vec<Flicker>,
    next_flicker: f64,
    takeoff: Option<Takeoff>,
    next_takeoff: f64,
    next_accent: f64,
    garages: [Option<Garage>; 3],
    welder: Welder,
    sparks: Vec<Spark>,
    motes: Vec<Mote>,
    /// `MERCS_SHELL_WELDING=on`: no welder rests.
    always_welding: bool,
    reduced_flicker: bool,
    still: bool,
}

impl Ambience {
    /// For a room whose manifest is `manifest`, seeded by `seed`. The first
    /// takeoff comes at `MERCS_SHELL_TAKEOFF` seconds when that is set.
    pub fn new(manifest: &Manifest, seed: u64) -> Self {
        let still = matches!(
            std::env::var("MERCS_SHELL_AMBIENCE").as_deref(),
            Ok("off" | "0" | "none")
        );
        let first = std::env::var("MERCS_SHELL_TAKEOFF")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok());
        let mut ambience = Self::with(
            manifest,
            seed,
            still || std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1"),
            first,
        );
        ambience.reduced_flicker =
            std::env::var("MERCS_SHELL_REDUCED_FLICKER").as_deref() == Ok("1");
        if std::env::var("MERCS_SHELL_REVIEW_MOTION").as_deref() == Ok("mechbay") {
            ambience.next_flicker = 1.3;
        }
        ambience.always_welding = std::env::var("MERCS_SHELL_WELDING").as_deref() == Ok("on");
        ambience
    }

    fn with(manifest: &Manifest, seed: u64, still: bool, first_takeoff: Option<f64>) -> Self {
        let roles = Roles::of(manifest);
        let sky_colour = roles
            .sky
            .iter()
            .map(|&i| manifest.lights[i].colour)
            .collect();
        let mut ambience = Self {
            roles,
            lights: manifest.lights.len(),
            sky_colour,
            time: 0.,
            rng: seed | 1,
            flickers: Vec::new(),
            next_flicker: 0.,
            takeoff: None,
            next_takeoff: 0.,
            next_accent: 0.,
            garages: [None; 3],
            welder: Welder::default(),
            sparks: Vec::new(),
            motes: Vec::new(),
            always_welding: false,
            reduced_flicker: false,
            still,
        };
        ambience.welder.session_until = ambience.between(SESSION_REST);
        ambience.next_accent = ambience.between(ACCENT_GAP);
        ambience.next_flicker = ambience.between(FLICKER_GAP);
        ambience.next_takeoff = first_takeoff.unwrap_or_else(|| ambience.between(TAKEOFF_GAP));
        ambience
    }

    /// xorshift64*: cheap, and the same sequence for the same seed.
    fn next(&mut self) -> u64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn between(&mut self, (lo, hi): (f64, f64)) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// **The garages this frame**, A, B and C; `None` where the room has
    /// none to weld in.
    pub fn set_garages(&mut self, garages: [Option<Garage>; 3]) {
        self.garages = garages;
    }

    /// Advance by `dt` seconds and say what the room looks like now.
    pub fn step(&mut self, dt: f64) -> Frame {
        let mut frame = Frame {
            tweaks: vec![LightTweak::default(); self.lights],
            ..Frame::default()
        };
        for &i in &self.roles.catwalk {
            frame.tweaks[i].emitter = CATWALK_INSET;
            frame.tweaks[i].follow = true;
        }
        for &i in &self.roles.lamps {
            frame.tweaks[i].emitter = LAMP_FITTING;
        }
        if self.still {
            return frame;
        }
        self.time += dt.clamp(0., 0.25);
        let time = self.time;

        // A takeoff, and the next one.
        if self.takeoff.is_none() && time >= self.next_takeoff {
            self.takeoff = Some(Takeoff { start: time });
            frame.takeoff_began = true;
        }
        let (intensity, glow) = self
            .takeoff
            .map_or((0., 0.), |t| (t.intensity(time), t.glow(time)));
        if self
            .takeoff
            .is_some_and(|t| time - t.start >= TAKEOFF_SECONDS)
        {
            self.takeoff = None;
            self.next_takeoff = time + self.between(TAKEOFF_GAP);
        }

        // An accent now and then, but not over a takeoff.
        if time >= self.next_accent {
            if self.takeoff.is_none() {
                frame.accent = Some(ACCENTS[(self.next() % ACCENTS.len() as u64) as usize]);
            }
            self.next_accent = time + self.between(ACCENT_GAP);
        }

        // Keep the same ageing fixture for the whole visit.
        let mut due = time >= self.next_flicker;
        if intensity > 0.2 && self.unit() < f64::from(intensity) * dt * 3. {
            due = true;
        }
        if due && !self.reduced_flicker && self.flickers.is_empty() && !self.roles.lamps.is_empty()
        {
            let light = self.roles.lamps[0];
            frame.ballast = self.takeoff.is_none();
            let length = self.between((0.96, 1.4));
            let seed = self.next();
            self.flickers.push(Flicker {
                light,
                start: time,
                length,
                seed,
            });
            if time >= self.next_flicker {
                self.next_flicker = time + self.between(FLICKER_GAP);
            }
        }
        self.flickers.retain(|f| time - f.start < f.length);
        for f in &self.flickers {
            let gain = stutter(f.seed, time - f.start, f.length);
            frame.tweaks[f.light].energy *= gain;
            frame.tweaks[f.light].emission *= gain;
        }

        // The sky turns amber and brightens as the Dropship passes over.
        for (k, &i) in self.roles.sky.iter().enumerate() {
            let from = self.sky_colour[k];
            frame.tweaks[i].colour = (glow > 0.)
                .then(|| std::array::from_fn(|c| from[c] + (TAKEOFF_AMBER[c] - from[c]) * glow));
            frame.tweaks[i].energy *= 1. + 1.5 * glow;
        }

        // A lamp's gain now, for its dust.
        let gain: Vec<f32> = frame.tweaks.iter().map(|t| t.energy).collect();
        if !self.reduced_flicker {
            self.weld(time, dt as f32, &mut frame);
        }
        self.dust(dt as f32, &gain, &mut frame);

        frame.shader = [
            (time % SWAY_PERIOD) as f32,
            CALM_SWAY + (TAKEOFF_SWAY - CALM_SWAY) * intensity,
            intensity,
            glow,
        ];
        frame.shake = rumble(time, RUMBLE * intensity);
        frame.exposure = -0.12 * intensity;
        frame
    }
}

impl Ambience {
    /// **The welder**: sessions in garage B or C, one at a time, each a run
    /// of bursts, with long quiet between. The torch sprays sparks and lights
    /// an arc while its garage allows; the sparks fall, bounce and die.
    fn weld(&mut self, time: f64, dt: f32, frame: &mut Frame) {
        let mut welder = self.welder;
        let occupied: Vec<usize> = WELDING_GARAGES
            .iter()
            .copied()
            .filter(|&g| self.garages[g].is_some())
            .collect();
        let workable =
            |g: usize, garages: &[Option<Garage>; 3]| garages[g].is_some_and(|x| x.working);
        // A session ends with its time, or with its garage emptied.
        if let Some(g) = welder.garage {
            let over = !self.always_welding && time >= welder.session_until;
            if over || self.garages[g].is_none() {
                welder.garage = None;
                welder.on = false;
                welder.session_until = time + self.between(SESSION_REST);
            }
        }
        // Held on, a session moves to the other garage when the lab takes
        // its own Mech.
        if self.always_welding {
            if let Some(g) = welder.garage.filter(|&g| !workable(g, &self.garages)) {
                if let Some(&other) = occupied
                    .iter()
                    .find(|&&o| o != g && workable(o, &self.garages))
                {
                    welder.garage = Some(other);
                }
            }
        }
        if welder.garage.is_none() && (self.always_welding || time >= welder.session_until) {
            if occupied.is_empty() {
                welder.session_until = time + 5.;
            } else {
                let preferred: Vec<usize> = occupied
                    .iter()
                    .copied()
                    .filter(|&g| workable(g, &self.garages))
                    .collect();
                let from = if preferred.is_empty() {
                    &occupied
                } else {
                    &preferred
                };
                welder.garage = Some(from[(self.next() % from.len() as u64) as usize]);
                welder.session_until = time + self.between(SESSION);
                welder.on = true;
                welder.until = time + self.between(BURST);
                welder.seed = self.next();
            }
        }
        if welder.garage.is_some() && time >= welder.until {
            welder.on = !welder.on;
            welder.until = time + self.between(if welder.on { BURST } else { BURST_GAP });
            welder.seed = self.next();
        }
        let garage = welder
            .garage
            .and_then(|g| self.garages[g])
            .filter(|g| g.working);
        if let (Some(garage), true) = (garage, welder.on) {
            // The torch sputters: twelve times a second it is steady,
            // catching or out.
            let step = (time * 12.) as u64;
            let mut h = welder.seed ^ step.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            h ^= h >> 29;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let sputter: f32 = match (h >> 7) % 6 {
                0 => 0.,
                1 | 2 => 0.45,
                _ => 1.,
            };
            welder.owed += SPARK_RATE * f64::from(sputter) * f64::from(dt);
            while welder.owed >= 1. && self.sparks.len() < MAX_SPARKS {
                welder.owed -= 1.;
                let spray = self.unit() as f32 * 2.3 + 1.;
                let side: [f32; 3] = std::array::from_fn(|_| (self.unit() as f32 * 2. - 1.) * 1.6);
                let lift = self.unit() as f32 * 2.2 + 0.2;
                let life = self.unit() as f32 * 0.8 + 0.35;
                self.sparks.push(Spark {
                    position: garage.point,
                    velocity: [
                        garage.outward[0] * spray + side[0],
                        garage.outward[1] * spray + side[1],
                        garage.outward[2] * spray + side[2] + lift,
                    ],
                    age: 0.,
                    life,
                });
            }
            if sputter > 0. {
                let flicker = 0.6 + 0.4 * self.unit() as f32;
                let at = std::array::from_fn(|i| garage.point[i] + garage.outward[i] * 0.4);
                frame.lights.push(point_light(
                    at,
                    ARC_COLOUR,
                    ARC_ENERGY * sputter * flicker,
                    ARC_RADIUS,
                ));
            }
        } else {
            welder.owed = 0.;
        }
        self.welder = welder;
        for s in &mut self.sparks {
            s.age += dt;
            s.velocity[2] -= 9.81 * dt;
            for i in 0..3 {
                s.position[i] += s.velocity[i] * dt;
            }
            // The floor: a spark bounces low and skids.
            if s.position[2] < 0.02 && s.velocity[2] < 0. {
                s.position[2] = 0.02;
                s.velocity[2] *= -0.3;
                s.velocity[0] *= 0.55;
                s.velocity[1] *= 0.55;
            }
        }
        self.sparks.retain(|s| s.age < s.life);
        for s in &self.sparks {
            // White-hot at the torch, orange as it cools.
            let heat = (1. - s.age / s.life).clamp(0., 1.);
            let hot = heat * heat;
            let colour = [
                1.0 * (2.5 + 13.5 * hot),
                0.32 * 2.5 + (0.85 * 16. - 0.32 * 2.5) * hot,
                0.05 * 2.5 + (0.55 * 16. - 0.05 * 2.5) * hot,
            ];
            frame.particles.push(Particle {
                position: s.position,
                velocity: s.velocity,
                colour,
                width: 0.012,
            });
        }
    }

    /// The dust in the work lamps' beams: each mote drifts, fades in and
    /// out over its life, and is as bright as its lamp is now.
    fn dust(&mut self, dt: f32, gain: &[f32], frame: &mut Frame) {
        let wanted = self.roles.beams.len() * MOTES_PER_LAMP;
        while self.motes.len() < wanted {
            let lamp = self.motes.len() / MOTES_PER_LAMP;
            let mote = self.mote(lamp, true);
            self.motes.push(mote);
        }
        for i in 0..self.motes.len() {
            let m = &mut self.motes[i];
            m.age += dt;
            // Air stirring: a slow swirl of its own on top of the drift.
            let a = m.age * 0.7 + m.phase;
            let swirl = [
                DUST_SWIRL * a.sin(),
                DUST_SWIRL * (a * 1.3 + 1.1).cos(),
                0.4 * DUST_SWIRL * (a * 0.8 + 2.3).sin(),
            ];
            for ((p, drift), swirl) in m.position.iter_mut().zip(m.drift).zip(swirl) {
                *p += (drift + swirl) * dt;
            }
            if m.age >= m.life {
                let lamp = m.lamp;
                self.motes[i] = self.mote(lamp, false);
            }
        }
        for m in &self.motes {
            let beam = self.roles.beams[m.lamp];
            let fade = (std::f32::consts::PI * m.age / m.life).sin().max(0.);
            let shine = DUST_BRIGHTNESS + (DUST_GLINT - DUST_BRIGHTNESS) * glint(m.seed, m.age);
            let bright = shine * fade * gain.get(beam.light).copied().unwrap_or(1.);
            if bright <= 0. {
                continue;
            }
            frame.particles.push(Particle {
                position: m.position,
                velocity: [0.; 3],
                colour: [bright, 0.9 * bright, 0.75 * bright],
                width: DUST_WIDTH,
            });
        }
    }

    /// A new mote somewhere in lamp `lamp`'s beam; `anywhere_in_life` for
    /// the first ones, so the room does not open with every mote fading in.
    fn mote(&mut self, lamp: usize, anywhere_in_life: bool) -> Mote {
        let beam = self.roles.beams[lamp];
        let along = 3. + self.unit() as f32 * 13.;
        let d = beam.direction;
        // Two directions across the beam.
        let helper = if d[2].abs() < 0.9 {
            [0., 0., 1.]
        } else {
            [1., 0., 0.]
        };
        let a = normalise(cross(d, helper));
        let b = cross(d, a);
        let angle = self.unit() as f32 * std::f32::consts::TAU;
        let radius = (self.unit() as f32).sqrt() * along * beam.spread * 0.85;
        let position = std::array::from_fn(|i| {
            beam.position[i] + d[i] * along + (a[i] * angle.cos() + b[i] * angle.sin()) * radius
        });
        let drift = std::array::from_fn(|i| {
            (self.unit() as f32 * 2. - 1.) * if i == 2 { 0.05 } else { 0.12 }
        });
        let life = 6. + self.unit() as f32 * 6.;
        let phase = self.unit() as f32 * std::f32::consts::TAU;
        let seed = self.next();
        Mote {
            lamp,
            position,
            drift,
            phase,
            seed,
            age: if anywhere_in_life {
                self.unit() as f32 * life
            } else {
                0.
            },
            life,
        }
    }
}

/// **A mote's glint at `age`**, 0 to 1: now and then, for a moment, it turns
/// to catch the light, as real dust does. Its life is cut into
/// [`GLINT_SLOT`]s and about one in [`GLINT_ODDS`] is a glint, which rises
/// and falls across its slot.
fn glint(seed: u64, age: f32) -> f32 {
    let slot = (age / GLINT_SLOT) as u64;
    let mut h = seed ^ slot.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    if h % GLINT_ODDS != 0 {
        return 0.;
    }
    let x = (age / GLINT_SLOT).fract();
    let s = (std::f32::consts::PI * x).sin();
    s * s
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalise(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    a.map(|x| x / l)
}

/// A flickering lamp's gain at `t` seconds into a flicker `length` long:
/// dips and catches, drawn from the flicker's own seed, always ending lit.
fn stutter(seed: u64, t: f64, length: f64) -> f32 {
    if t >= length {
        return 1.;
    }
    // One soft local dip, followed by a smaller recovery sag.
    let x = (t / length) as f32;
    let sag = |at: f32, width: f32| (1. - ((x - at) / width).abs()).clamp(0., 1.).powi(2);
    let depth = 0.36 + (seed % 10) as f32 * 0.02;
    1. - depth * sag(0.26, 0.26) - 0.17 * sag(0.63, 0.32)
}

/// A rumble of `strength` metres: three incommensurate shakes on each axis,
/// so it never visibly repeats.
fn rumble(time: f64, strength: f32) -> [f32; 3] {
    if strength <= 0. {
        return [0.; 3];
    }
    let t = time as f32;
    let axis = |a: f32, b: f32, c: f32| {
        strength * (0.5 * (a * t).sin() + 0.3 * (b * t + 1.3).sin() + 0.2 * (c * t + 2.1).sin())
    };
    [
        axis(71., 113., 167.),
        axis(83., 131., 157.),
        0.6 * axis(97., 139., 181.),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/shell-environments/mechbay/runtime/scene.json");
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// **All eighteen cables are found**, each once, in the batch the table
    /// names, and nothing else is marked.
    #[test]
    fn every_cable_is_found_in_the_package() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/shell-environments/mechbay/runtime");
        let mut found = 0;
        for batch in ["room-near", "room-far", "floor-near", "floor-far"] {
            let bytes = std::fs::read(root.join(format!("{batch}.swm"))).unwrap();
            let mut mesh = Mesh::decode(&bytes).unwrap();
            let before: Vec<u32> = mesh.vertices.iter().map(|v| v.section).collect();
            let cables = tag_cables(batch, &mut mesh);
            let wanted = CABLES.iter().filter(|(b, _, _)| *b == batch).count();
            assert_eq!(cables, wanted, "{batch}");
            let tagged = mesh
                .vertices
                .iter()
                .filter(|v| v.section == CABLE_SECTION)
                .count();
            // Each cable is 534 to 716 vertices once welded.
            assert!(
                (534 * wanted..=716 * wanted).contains(&tagged),
                "{batch}: {tagged}"
            );
            for (v, was) in mesh.vertices.iter().zip(before) {
                assert!(v.section == CABLE_SECTION || v.section == was);
            }
            mesh.validate().unwrap();
            found += cables;
        }
        assert_eq!(found, 18);
    }

    /// The lights' roles, by name: 38 work lamps, 13 catwalk lights and the
    /// four sky lights.
    #[test]
    fn the_lights_take_their_roles() {
        let roles = Roles::of(&manifest());
        assert_eq!(
            (roles.lamps.len(), roles.catwalk.len(), roles.sky.len()),
            (38, 13, 4)
        );
    }

    /// **A takeoff rises, holds and settles to nothing**, its glow passes
    /// once, and the next one waits at least five minutes.
    #[test]
    fn a_takeoff_plays_out_and_settles() {
        let m = manifest();
        let mut a = Ambience::with(&m, 7, false, Some(2.));
        let mut began = 0;
        let mut peak: f32 = 0.;
        let mut peak_glow: f32 = 0.;
        let mut last = Frame::default();
        for _ in 0..(20 * 60) {
            last = a.step(1. / 60.);
            began += usize::from(last.takeoff_began);
            peak = peak.max(last.shader[2]);
            peak_glow = peak_glow.max(last.shader[3]);
        }
        assert_eq!(began, 1);
        let _ = last.accent;
        assert!(peak > 0.9 && peak_glow > 0.9, "{peak} {peak_glow}");
        assert_eq!(last.shader[2], 0., "settled");
        assert_eq!(last.shake, [0.; 3]);
        assert!(a.next_takeoff - a.time >= TAKEOFF_GAP.0 - 10.);
    }

    /// **Lamps flicker, rarely, and always come back.** Over ten calm minutes
    /// some lamp flickers, it is never more than a few seconds of the ten
    /// minutes, and every lamp ends lit.
    #[test]
    fn lamps_flicker_rarely_and_recover() {
        let m = manifest();
        let mut a = Ambience::with(&m, 11, false, Some(1e9));
        let (mut dim, mut frames) = (0, 0);
        for _ in 0..(600 * 60) {
            let f = a.step(1. / 60.);
            frames += 1;
            if f.tweaks.iter().any(|t| t.energy < 0.99) {
                dim += 1;
            }
        }
        assert!(dim > 0, "something flickered");
        assert!(dim * 20 < frames, "rarely: {dim} of {frames}");
        // With no new flicker due, the running ones end within their 1.4 s
        // and every lamp is lit.
        a.next_flicker = f64::INFINITY;
        let f = (0..180).map(|_| a.step(1. / 60.)).last().unwrap();
        assert!(f.tweaks.iter().all(|t| t.energy == 1.), "all lit again");
    }

    /// Held still, nothing moves: no sway, no flicker, no takeoff.
    #[test]
    fn held_still_nothing_moves() {
        let m = manifest();
        let mut a = Ambience::with(&m, 3, true, Some(0.));
        for _ in 0..600 {
            let f = a.step(0.1);
            assert_eq!(f.shader, [0.; 4]);
            assert!(!f.takeoff_began);
            assert!(f.particles.is_empty() && f.lights.is_empty());
            assert!(
                f.tweaks
                    .iter()
                    .all(|t| t.energy == 1. && t.colour.is_none())
            );
        }
    }

    fn garage(working: bool) -> Option<Garage> {
        Some(Garage {
            point: [-16., 15., 4.],
            outward: [0.35, -0.94, 0.],
            working,
        })
    }

    /// **One welder, in garage B or C, never both.** With both workable,
    /// over twenty minutes there is never more than one arc, both garages
    /// get sessions, the torch is out most of the time, and no spark sinks
    /// below the floor.
    #[test]
    fn one_welder_works_b_or_c_in_sessions() {
        let m = manifest();
        let mut a = Ambience::with(&m, 5, false, Some(1e9));
        let at = |y: f32| Garage {
            point: [-16., y, 4.],
            outward: [0.35, 0.94, 0.],
            working: true,
        };
        a.set_garages([Some(at(-1.)), Some(at(17.)), Some(at(31.))]);
        let (mut lit, mut frames) = (0, 0);
        let mut seen = [false; 3];
        for _ in 0..(20 * 60 * 60) {
            let f = a.step(1. / 60.);
            frames += 1;
            assert!(f.lights.len() <= 1, "one arc at most");
            if let Some(light) = f.lights.first() {
                lit += 1;
                let y = light[1];
                let g = [-1., 17., 31.]
                    .iter()
                    .position(|&gy| (y - gy).abs() < 2.)
                    .unwrap();
                seen[g] = true;
            }
            assert!(f.particles.iter().all(|p| p.position[2] >= 0.0));
        }
        assert_eq!(seen, [false, true, true], "B and C, never A");
        assert!(
            lit * 3 < frames,
            "quiet most of the time: {lit} of {frames}"
        );
    }

    /// **Garage A is never welded**, even alone.
    #[test]
    fn garage_a_is_never_welded() {
        let m = manifest();
        let mut a = Ambience::with(&m, 6, false, Some(1e9));
        a.always_welding = true;
        a.set_garages([garage(true), None, None]);
        for _ in 0..(120 * 60) {
            let f = a.step(1. / 60.);
            assert!(f.lights.is_empty());
            assert!(f.particles.iter().all(|p| p.velocity == [0.; 3]));
        }
    }

    /// **Held in session, the welder still stops and starts**, and a garage
    /// the lab takes goes quiet within two seconds.
    #[test]
    fn held_on_it_still_pauses_and_the_lab_stops_it() {
        let m = manifest();
        let mut a = Ambience::with(&m, 8, false, Some(1e9));
        a.always_welding = true;
        a.set_garages([None, garage(true), None]);
        let (mut on, mut off) = (0, 0);
        for _ in 0..(120 * 60) {
            let f = a.step(1. / 60.);
            if f.lights.is_empty() {
                off += 1;
            } else {
                on += 1;
            }
        }
        assert!(on > 60 * 60 / 2 && off > 60 * 10, "{on} {off}");
        a.set_garages([None, garage(false), None]);
        for i in 0..(30 * 60) {
            let f = a.step(1. / 60.);
            if i > 120 {
                assert!(f.particles.iter().all(|p| p.velocity == [0.; 3]));
                assert!(f.lights.is_empty());
            }
        }
    }

    /// **Dust fills every work lamp's beam**, ten motes to a lamp, and each
    /// is inside its lamp's cone.
    #[test]
    fn dust_drifts_in_every_beam() {
        let m = manifest();
        let mut a = Ambience::with(&m, 9, false, Some(1e9));
        let f = a.step(1. / 60.);
        assert_eq!(a.motes.len(), 38 * MOTES_PER_LAMP);
        for mote in &a.motes {
            let beam = a.roles.beams[mote.lamp];
            let to: [f32; 3] = std::array::from_fn(|i| mote.position[i] - beam.position[i]);
            let along: f32 = (0..3).map(|i| to[i] * beam.direction[i]).sum();
            let length = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            assert!(along > 2.5 && along / length > 0.9, "{along} {length}");
        }
        assert!(
            f.particles
                .iter()
                .all(|p| p.colour.iter().all(|c| c.is_finite()))
        );
    }

    /// **Dust glints only momentarily.** Over a minute a mote is at more
    /// than half a glint for well under a tenth of the time, but most motes
    /// glint at least once, and a glint is over within a slot.
    #[test]
    fn dust_glints_now_and_then() {
        let (mut glinted, mut high, mut samples) = (0, 0, 0);
        for seed in 0..200u64 {
            let mut any = false;
            for step in 0..600 {
                let g = glint(seed.wrapping_mul(0x1234_5678_9ABC_DEF1), step as f32 * 0.1);
                samples += 1;
                if g > 0.5 {
                    high += 1;
                    any = true;
                }
            }
            glinted += usize::from(any);
        }
        assert!(high * 10 < samples, "{high} of {samples}");
        assert!(glinted > 100, "{glinted} of 200");
        assert_eq!(glint(7, 0.0), 0.);
    }

    /// A flicker ends lit however it began.
    #[test]
    fn a_stutter_ends_lit() {
        for seed in 0..50 {
            assert_eq!(stutter(seed, 1.0, 1.0), 1.);
            assert_eq!(stutter(seed, 5.0, 1.0), 1.);
        }
    }
}
