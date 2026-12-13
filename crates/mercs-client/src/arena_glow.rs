//! **sol1's and sol4's lasers and beacons glowing, under Enhanced** (wave 5,
//! E6; the owner on stage 9's sol1 read: "For enhanced, Perhaps we can apply
//! a more modern lighting technique to achieve a similar effect that looks
//! substantially better").
//!
//! What both builds draw (the stage 9 read, `docs/behavior/face-tasks.md`
//! and `mercs_render::palette_shade`): six `S_1LASER` beams on sol1 (five on
//! sol4), each a 225 m spike of three class 0 faces in palette entry 11, at
//! full colour on looping path tasks; four `S_1LIGHT` beacons on sol1 (three
//! on sol4), each one face whose face task holds it black for 24 ticks and
//! at entry 63 for 24. Nothing in either build glows round them or lights
//! anything with them.
//!
//! **Under Enhanced, a departure**: each beam and each lit beacon is drawn
//! at its entry whatever the light (as Classic draws it,
//! `crate::palette_world`), with a soft halo facing the eye along the beam
//! or round the beacon (`mercs_render::halo`), and **casts red light** on
//! the arena: [`BEAM_LIGHTS`] point lights along the part of each beam
//! below the world's top and one at each beacon while it is lit, under the
//! flight's light law (ADR 0052's falloff under Enhanced), so the floor,
//! the walls, the columns and the Mechs take the light as the beams sweep
//! and the beacons blink. The lights follow the frame's own (projectiles
//! and effects first), so a full frame drops the arena's before a weapon's.
//! Classic keeps the original's: no halo, no light.
//!
//! **E7** (the owner on stage 9's Q1-Q3, Enhanced only): the beacons much
//! stronger, a wider brighter halo with a faint bloom and a stronger, wider
//! red light, still switching with the blink ([`BeaconLook`],
//! `MERCS_ARENA_BEACON=<scale>`, 1 = E6's); **all four shown**: the four are
//! placed unrotated, so their one face is turned one way and the back-face
//! test (both builds') keeps only the two whose face is towards the arena;
//! the halo is now drawn from either side and a beacon seen from behind is
//! turned to the eye where it is drawn ([`Arena::face_beacons`],
//! `MERCS_ARENA_BEACON_SIDES=one` the control); and **sol1's billboard at
//! its own colours whatever the light** ([`billboard_glows`], on the face's
//! channel, `MERCS_ARENA_BILLBOARD=lit` the control).
//!
//! Found by the two models' names, which only sol1's and sol4's areas place
//! (E6's census): `MERCS_ARENA_GLOW=off` draws them as the rest of
//! Enhanced's class 0 faces, in their colour and lit, with no halo and no
//! light (the control). Drawing only: nothing in the simulation reads a
//! light or a halo, so no rule and no recording sees it.

use std::ops::Range;

use mercs_app::world::MissionWorld;
use mercs_render::halo::{Halo, Shape};
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, PointLight};
use mercs_sim::mission_runtime::MissionRuntime;

/// `MERCS_ARENA_GLOW`: `off` draws sol1's and sol4's beams and beacons
/// with no halo and no light, lit as Enhanced's other class 0 faces.
pub const LEVER: &str = "MERCS_ARENA_GLOW";

/// The beams' model.
pub const BEAM_MODEL: &str = "S_1LASER";
/// The beacons' model.
pub const BEACON_MODEL: &str = "S_1LIGHT";

/// Point lights along each beam.
pub const BEAM_LIGHTS: usize = 2;
/// How far a beam's light reaches, world units (80 m).
pub const BEAM_LIGHT_RADIUS: f32 = 8_000.0;
/// A beam's light's strength over its colour (the original's scale, one the
/// full intensity).
pub const BEAM_LIGHT_STRENGTH: f32 = 0.9;
/// How far a lit beacon's light reaches at E6's strength (120 m).
pub const BEACON_LIGHT_RADIUS: f32 = 12_000.0;
/// A lit beacon's light's strength over its colour at E6's strength.
pub const BEACON_LIGHT_STRENGTH: f32 = 1.2;

/// A beam's bright core: its reach either side, alpha, least pixels.
const BEAM_CORE: (f32, f32, f32) = (40.0, 0.9, 1.0);
/// A beam's halo.
const BEAM_HALO: (f32, f32, f32) = (250.0, 0.4, 4.0);
/// A lit beacon's core at E6's strength.
const BEACON_CORE: (f32, f32, f32) = (250.0, 0.85, 2.0);
/// A lit beacon's halo at E6's strength.
const BEACON_HALO: (f32, f32, f32) = (1_000.0, 0.45, 6.0);

/// `MERCS_ARENA_BEACON=<scale>`: **the corner beacons' strength** over E6's
/// as built (wave 5, E7; the owner on stage 9's Q1: "the beacons need to be
/// much stronger still"); `e6` or `1` is E6's. Their halo and their light
/// grow together ([`BeaconLook::at`]); they still switch with the blink.
pub const BEACON_LEVER: &str = "MERCS_ARENA_BEACON";
/// The strengths of E7's comparison sheet: E6's as built and three
/// stronger steps, the last unmistakably strong.
pub const BEACON_STEPS: [f32; 4] = [1.0, 2.0, 3.5, 6.0];
/// The default strength: the sheet's strongest step, the owner's pick from
/// it ("Strength 6").
pub const DEFAULT_BEACON_SCALE: f32 = BEACON_STEPS[3];
/// The most the lever takes.
const MOST_BEACON_SCALE: f32 = 12.0;

/// `MERCS_ARENA_BEACON_SIDES`: `one` shows a beacon's face and halo only
/// from the side its face is turned to, as both builds and E6 (two of the
/// four from inside the arena); anything else, the default, shows all four
/// from either side (wave 5, E7; the owner on stage 9's Q2: "yes, enhanced
/// only").
pub const SIDES_LEVER: &str = "MERCS_ARENA_BEACON_SIDES";

/// How much nearer the eye a beacon's halo is drawn where the beacons are
/// shown from either side (see [`Arena::halos`]), world units: 40 m, the
/// least of E7's trials (0, 20 and 40 m) at which both beacons of a wall
/// show over its top from the floor (at 20 m one of the pair stayed hidden).
pub const BEACON_PULL: f32 = 4_000.0;
/// `MERCS_ARENA_BEACON_PULL=<metres>`: that pull, for a trial.
pub const PULL_LEVER: &str = "MERCS_ARENA_BEACON_PULL";

/// The pull a `MERCS_ARENA_BEACON_PULL` word names, world units.
#[must_use]
pub fn beacon_pull(value: Option<&str>) -> f32 {
    value
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|m| m.is_finite() && *m >= 0.0)
        .map_or(BEACON_PULL, |metres| (metres * 100.0).min(10_000.0))
}

/// `MERCS_ARENA_BILLBOARD`: `lit` lights sol1's billboard by the arena's
/// light as before E7; anything else, the default, draws it at its own
/// colours whatever the light under Enhanced (wave 5, E7; the owner on
/// stage 9's Q3: "Yes").
pub const BILLBOARD_LEVER: &str = "MERCS_ARENA_BILLBOARD";

/// `MERCS_ARENA_BEACON_BLINK`: `together` blinks sol1's four beacons (and
/// sol4's three, E8b) in step at the original's pace, as both builds do (the
/// control); a list of
/// intervals (`3,5,4,7`, ticks a step) sets each beacon's pace in face
/// order; anything else, or nothing, [`BLINK_INTERVALS`] (wave 5, E8; the
/// owner on stage 10's Q6: "I would prefer if the beacons were out of sync
/// and that some blink slower than the others. it's a bit much right now").
pub const BLINK_LEVER: &str = "MERCS_ARENA_BEACON_BLINK";

/// **Each of sol1's beacons' pace under Enhanced**, ticks a step of its
/// sixteen (eight dark, eight lit), in the order of their faces (`SOL1ARE1`
/// to `SOL1ARE4`): the first at the original's 3 (3.8 blinks a second), the
/// others slower (2.3, 2.8 and 1.6), diagonal neighbours unlike.
pub const BLINK_INTERVALS: [i32; 4] = [3, 5, 4, 7];

/// **And each one's phase**, ticks added to the clock it reads, so that no
/// two start together: from the first tick they light at 24, 11, 19 and 9.
pub const BLINK_PHASES: [i32; 4] = [0, 29, 13, 47];

/// The resources whose beacons blink apart: sol1's four areas (E8) and
/// sol4's three (E8b; the owner on E8's Q4, "Probably yes"). sol4's
/// `SOL4ARE2` to `SOL4ARE4` carry the very tasks of `SOL1ARE2` to
/// `SOL1ARE4` (the same nodes, text and interval, both archives), and its
/// three beacons take [`BLINK_INTERVALS`] and [`BLINK_PHASES`] in their
/// face order as sol1's four do: one at the original's pace, two slower.
pub const APART_RESOURCES: [&str; 2] = ["SOL1ARE", "SOL4ARE"];

/// `MERCS_ARENA_BEACON_APART=sol1`: sol1's beacons alone blink out of step,
/// sol4's three in step at the original's pace, as E8 left them (the
/// control); anything else, or nothing, both arenas' (E8b).
pub const APART_LEVER: &str = "MERCS_ARENA_BEACON_APART";

/// The resources whose beacons blink apart for an [`APART_LEVER`] word.
#[must_use]
pub fn apart_resources(word: Option<&str>) -> &'static [&'static str] {
    if word.is_some_and(|w| w.trim().eq_ignore_ascii_case("sol1")) {
        &APART_RESOURCES[..1]
    } else {
        &APART_RESOURCES
    }
}

/// The intervals a [`BLINK_LEVER`] word asks for: `None` for `together`
/// (the original's, in step), else a list of at least one interval of 1 to
/// 60 ticks, or [`BLINK_INTERVALS`].
#[must_use]
pub fn blink_intervals(value: Option<&str>) -> Option<Vec<i32>> {
    let Some(word) = value.map(|v| v.trim().to_ascii_lowercase()) else {
        return Some(BLINK_INTERVALS.to_vec());
    };
    if matches!(
        word.as_str(),
        "together" | "original" | "classic" | "e7" | "step" | "off"
    ) {
        return None;
    }
    let listed: Vec<i32> = word
        .split(',')
        .filter_map(|w| w.trim().parse::<i32>().ok())
        .filter(|i| (1..=60).contains(i))
        .collect();
    if listed.is_empty() || listed.len() != word.split(',').count() {
        return Some(BLINK_INTERVALS.to_vec());
    }
    Some(listed)
}

/// **How strongly a lit beacon glows** at a strength over E6's (wave 5,
/// E7): its halo, its core, a faint wide bloom beyond the halo, and its red
/// light. At `1` exactly E6's (a 10 m halo at 0.45, a 2.5 m core at 0.85,
/// no bloom, 1.2 of its colour to 120 m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeaconLook {
    /// The strength over E6's it was made at.
    pub scale: f32,
    /// The light's reach, world units, and its strength over its colour.
    pub light_radius: f32,
    pub light_strength: f32,
    /// Reach, alpha and least pixels of the halo, the core and the bloom.
    halo: (f32, f32, f32),
    core: (f32, f32, f32),
    bloom: Option<(f32, f32, f32)>,
    /// How far the core's colour is taken towards white (E6's half way):
    /// against sol1's red fog a red halo barely shows, so a stronger beacon
    /// reads by a whiter, wider core.
    core_white: f32,
}

impl Default for BeaconLook {
    fn default() -> Self {
        Self::at(1.0)
    }
}

impl BeaconLook {
    /// **The look at `scale` over E6's.** The light's strength grows with
    /// the scale and its reach a little slower, so the stronger steps reach
    /// across the floor from the walls' tops (a light 59 m up reaches the
    /// floor only within its radius, and ADR 0052's falloff weighs it down
    /// to nothing there); the halo grows wider and more opaque, the core
    /// whiter, and above E6's a faint bloom three halos wide.
    #[must_use]
    pub fn at(scale: f32) -> Self {
        let s = if scale.is_finite() {
            scale.clamp(f32::EPSILON, MOST_BEACON_SCALE)
        } else {
            1.0
        };
        let (halo_reach, halo_alpha, halo_least) = BEACON_HALO;
        let (core_reach, core_alpha, core_least) = BEACON_CORE;
        let halo = (
            halo_reach * s.powf(0.8),
            (halo_alpha + 0.1 * (s - 1.0)).clamp(0.05, 0.85),
            halo_least * s.sqrt(),
        );
        let core = (
            core_reach * s.powf(0.7),
            (core_alpha + 0.03 * (s - 1.0)).clamp(0.05, 1.0),
            core_least * s.sqrt(),
        );
        let bloom = (s > 1.0).then(|| (halo.0 * 3.0, (0.05 * (s - 1.0)).min(0.3), halo.2 * 3.0));
        Self {
            scale: s,
            light_radius: BEACON_LIGHT_RADIUS * s.powf(0.6),
            light_strength: BEACON_LIGHT_STRENGTH * s,
            halo,
            core,
            bloom,
            core_white: (0.5 + 0.1 * (s - 1.0)).clamp(0.0, 0.85),
        }
    }

    /// The look `MERCS_ARENA_BEACON` asks for: a number, `e6` (E6's), or
    /// [`DEFAULT_BEACON_SCALE`] when it is unset or says nothing this reads.
    #[must_use]
    pub fn from_lever(value: Option<&str>) -> Self {
        Self::at(beacon_scale(value))
    }
}

/// The strength a `MERCS_ARENA_BEACON` word names.
#[must_use]
pub fn beacon_scale(value: Option<&str>) -> f32 {
    let Some(word) = value.map(|v| v.trim().to_ascii_lowercase()) else {
        return DEFAULT_BEACON_SCALE;
    };
    if word == "e6" {
        return 1.0;
    }
    match word.parse::<f32>() {
        Ok(scale) if scale.is_finite() && scale > 0.0 => scale.min(MOST_BEACON_SCALE),
        _ => DEFAULT_BEACON_SCALE,
    }
}

/// Whether a `MERCS_ARENA_BEACON_SIDES` word shows the beacons from either
/// side (anything but `one`).
#[must_use]
pub fn both_sides(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "one" | "front" | "e6" | "original"
        )
    })
}

/// **Whether sol1's billboard is drawn at its own colours whatever the
/// light** (wave 5, E7): Enhanced's images (Classic's hold it so already,
/// `world_repair::full_colour`), the arena's glow on (`MERCS_ARENA_GLOW`),
/// the palette faces not the stand-in, and `MERCS_ARENA_BILLBOARD` not
/// `lit`.
#[must_use]
pub fn billboard_glows(classic_images: bool) -> bool {
    // Read once: the stage asks every frame.
    static WORDS: std::sync::OnceLock<[Option<String>; 3]> = std::sync::OnceLock::new();
    let [glow, palette_faces, billboard] = WORDS.get_or_init(|| {
        [LEVER, crate::palette_world::LEVER, BILLBOARD_LEVER].map(|name| std::env::var(name).ok())
    });
    billboard_wanted(
        classic_images,
        glow.as_deref(),
        palette_faces.as_deref(),
        billboard.as_deref(),
    )
}

/// [`billboard_glows`] from its levers' words.
fn billboard_wanted(
    classic_images: bool,
    glow: Option<&str>,
    palette_faces: Option<&str>,
    billboard: Option<&str>,
) -> bool {
    let lit = billboard.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "lit" | "off" | "0" | "false" | "e6"
        )
    });
    !classic_images && lever_on(glow) && !crate::palette_world::lever_standin(palette_faces) && !lit
}

/// Whether the lever leaves the glow on.
#[must_use]
pub fn lever_on(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "none" | "false" | "classic"
        )
    })
}

/// Whether the flight glows: Enhanced's look, the lever not `off`, and the
/// world's class 0 faces in their palette colour.
#[must_use]
pub fn wanted(classic: bool, standin: bool) -> bool {
    !classic && !standin && lever_on(std::env::var(LEVER).ok().as_deref())
}

/// **The placements of the beams' and the beacons' models** in `closure`,
/// `(resource upper-cased, authored key) -> model`, as `mercs_app::world`
/// keys a placement's faces.
#[must_use]
pub fn placed_models(
    archive: &[u8],
    closure: &mercs_assets::mission_runtime::Closure,
) -> Vec<((String, i16), String)> {
    let Ok(polys) = mercs_formats::prj_directory::parse_group(archive, "POLY") else {
        return Vec::new();
    };
    let wanted: std::collections::HashMap<u16, String> = polys
        .symbols
        .iter()
        .filter(|s| {
            s.name.eq_ignore_ascii_case(BEAM_MODEL) || s.name.eq_ignore_ascii_case(BEACON_MODEL)
        })
        .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
        .collect();
    let mut found = Vec::new();
    for resource in &mercs_assets::scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            let Ok(id) = u16::try_from(placement.record.geometry_id) else {
                continue;
            };
            if let Some(model) = wanted.get(&id) {
                found.push((
                    (
                        resource.name.to_ascii_uppercase(),
                        placement.record.authored_instance_key,
                    ),
                    model.clone(),
                ));
            }
        }
    }
    found
}

/// One beam: its faces and the path task that carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Beam {
    faces: Range<usize>,
    task: Option<usize>,
}

/// One beacon: its face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Beacon {
    face: usize,
}

/// **The mission's beams and beacons**, empty where none is placed or the
/// flight does not glow.
#[derive(Debug, Clone, Default)]
pub struct Arena {
    beams: Vec<Beam>,
    beacons: Vec<Beacon>,
    /// The highest point of every other world face: a beam's lights stay
    /// below it, where there is something to light.
    top: f32,
    /// How strongly a lit beacon glows (E7), and whether a beacon is shown
    /// from either side.
    beacon: BeaconLook,
    both_sides: bool,
    /// How much nearer the eye a beacon's halo is drawn where the beacons
    /// are shown from either side, world units (E7).
    pull: f32,
    /// The beacons blinking out of step (E8): face, interval, phase.
    blink: Vec<(usize, i32, i32)>,
}

impl Arena {
    /// **Find the beams and beacons** among the placements `models` names,
    /// `(resource upper-cased, authored key) -> model`, in `world`.
    #[must_use]
    pub fn find(world: &MissionWorld, models: &[((String, i16), String)]) -> Self {
        let mut arena = Self::default();
        for (pair, model) in models {
            let Some(range) = world.placement_faces.get(pair).cloned() else {
                continue;
            };
            if range.is_empty() {
                continue;
            }
            if model.eq_ignore_ascii_case(BEAM_MODEL) {
                let task = world
                    .path_tasks
                    .iter()
                    .position(|task| task.resource == pair.0 && task.subtree.contains(&pair.1));
                arena.beams.push(Beam { faces: range, task });
            } else if model.eq_ignore_ascii_case(BEACON_MODEL) {
                arena.beacons.extend(range.map(|face| Beacon { face }));
            }
        }
        arena.beams.sort_by_key(|beam| beam.faces.start);
        arena.beacons.sort_by_key(|beacon| beacon.face);
        let top = world
            .faces
            .iter()
            .enumerate()
            .filter(|(index, _)| !arena.glowing(*index))
            .flat_map(|(_, face)| face.live_positions().iter().map(|p| p.y))
            .fold(f32::NEG_INFINITY, f32::max);
        arena.top = top;
        arena
    }

    /// **The beacons' strength and sides** (E7): `look` for every lit
    /// beacon, and shown from either side where `both_sides`.
    #[must_use]
    pub fn with_beacons(mut self, look: BeaconLook, both_sides: bool) -> Self {
        self.beacon = look;
        self.both_sides = both_sides;
        self.pull = BEACON_PULL;
        self
    }

    /// The pull a beacon's halo takes towards the eye (`MERCS_ARENA_BEACON_PULL`).
    #[must_use]
    pub fn with_pull(mut self, pull: f32) -> Self {
        self.pull = pull;
        self
    }

    /// **sol1's beacons out of step** (E8, Enhanced; the owner's Q6 of
    /// stage 10), **and sol4's** (E8b): each beacon whose face task one of
    /// `resources` ([`APART_RESOURCES`], [`apart_resources`]) carries is
    /// retimed in `world` to its own interval from `intervals` (in face
    /// order, the list repeated where it is shorter) and its phase from
    /// [`BLINK_PHASES`], so its face, its halo and its light, which all read
    /// the task's word, blink on their own clock. `None` (`together`) leaves
    /// every task as both builds run it, in step.
    pub fn retime_beacons(
        &mut self,
        world: &mut MissionWorld,
        intervals: Option<&[i32]>,
        resources: &[&str],
    ) {
        self.blink.clear();
        let Some(intervals) = intervals.filter(|list| !list.is_empty()) else {
            return;
        };
        let apart: Vec<usize> = self
            .beacons
            .iter()
            .map(|beacon| beacon.face)
            .filter(|&face| {
                world.face_tasks.task_of(face).is_some_and(|task| {
                    resources
                        .iter()
                        .any(|resource| task.resource.starts_with(resource))
                })
            })
            .collect();
        for (k, face) in apart.into_iter().enumerate() {
            let interval = intervals[k % intervals.len()];
            let phase = BLINK_PHASES[k % BLINK_PHASES.len()];
            if world.face_tasks.retime(face, interval, phase) {
                self.blink.push((face, interval, phase));
            }
        }
    }

    /// **A beacon seen from behind, turned to the eye** (E7, Enhanced, the
    /// owner's Q2): of `faces`, each that is a beacon's face (as `world`
    /// holds it; a beacon never moves) and whose back is towards `eye` is
    /// drawn with its winding reversed, so the stage's back-face test keeps
    /// it. Nothing changes where the beacons are shown from one side.
    pub fn face_beacons(&self, world: &MissionWorld, faces: &mut [Face], eye: Vec3) {
        if !self.both_sides || self.beacons.is_empty() {
            return;
        }
        let beacons: Vec<&Face> = self
            .beacons
            .iter()
            .filter_map(|beacon| world.faces.get(beacon.face))
            .collect();
        for face in faces.iter_mut().filter(|face| face.palette_word.is_some()) {
            let live = face.live_positions();
            if live.len() < 3 || !beacons.iter().any(|b| b.live_positions() == live) {
                continue;
            }
            let normal = face
                .normal()
                .unwrap_or_else(|| mercs_render::device::winding_normal(live[0], live[1], live[2]));
            if normal.dot(live[0].minus(eye)) >= 0.0 {
                *face = reversed(face);
            }
        }
    }

    /// Whether world face `index` is a beam's or a beacon's.
    #[must_use]
    pub fn glowing(&self, index: usize) -> bool {
        self.beams.iter().any(|beam| beam.faces.contains(&index))
            || self.beacons.iter().any(|beacon| beacon.face == index)
    }

    /// Whether there is anything to glow.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.beams.is_empty() && self.beacons.is_empty()
    }

    /// **Each beam as it stands this tick**: from its base to its tip, and
    /// its colour; none for a beam its task has not posed.
    fn beams_now(
        &self,
        world: &MissionWorld,
        runtime: &MissionRuntime,
    ) -> Vec<(Vec3, Vec3, [u8; 3])> {
        let mut out = Vec::with_capacity(self.beams.len());
        for beam in &self.beams {
            let carried = match beam.task.and_then(|task| runtime.path_tasks.get(task)) {
                Some(task) if task.unposed => continue,
                Some(task) => Some(crate::incline::path(task, &runtime.support)),
                None => None,
            };
            let mut corners: Vec<Vec3> = Vec::new();
            let mut colour = [0u8; 3];
            for face in &world.faces[beam.faces.clone()] {
                colour = face.albedo;
                for p in face.live_positions() {
                    let p = carried.map_or(*p, |rigid| {
                        let [x, y, z] =
                            rigid.apply([f64::from(p.x), f64::from(p.y), f64::from(p.z)]);
                        Vec3::new(x as f32, y as f32, z as f32)
                    });
                    if !corners.iter().any(|q| q.minus(p).dot(q.minus(p)) < 1.0) {
                        corners.push(p);
                    }
                }
            }
            if let Some((base, tip)) = spike_axis(&corners) {
                out.push((base, tip, colour));
            }
        }
        out
    }

    /// **Each lit beacon this tick**: its face's centre, normal and first
    /// corner, and the colour its face task gives it at `tick` (a beacon is
    /// lit where that is not black).
    fn beacons_now(
        &self,
        world: &MissionWorld,
        tick: i32,
        palette: &[[u8; 3]; 256],
    ) -> Vec<(Vec3, Vec3, Vec3, [u8; 3])> {
        let mut out = Vec::new();
        for beacon in &self.beacons {
            let Some(face) = world.faces.get(beacon.face) else {
                continue;
            };
            let word = if crate::face_tasks::wanted() {
                world.face_tasks.word(beacon.face, tick)
            } else {
                None
            }
            .or_else(|| world.palette_faces.word(beacon.face));
            let Some(entry) = word.and_then(mercs_render::palette_shade::entry_in_full_light)
            else {
                continue;
            };
            let colour = palette[usize::from(entry)];
            if colour == [0, 0, 0] {
                continue;
            }
            let live = face.live_positions();
            if live.len() < 3 {
                continue;
            }
            let normal = face
                .normal()
                .unwrap_or_else(|| mercs_render::device::winding_normal(live[0], live[1], live[2]));
            let n = live.len() as f32;
            let centre = live.iter().fold(Vec3::new(0.0, 0.0, 0.0), |sum, p| {
                Vec3::new(sum.x + p.x / n, sum.y + p.y / n, sum.z + p.z / n)
            });
            out.push((centre, normal, live[0], colour));
        }
        out
    }

    /// **The arena's point lights this tick**: [`BEAM_LIGHTS`] along each
    /// beam's part below the world's top, and one at each lit beacon.
    #[must_use]
    pub fn lights(
        &self,
        world: &MissionWorld,
        runtime: &MissionRuntime,
        palette: &[[u8; 3]; 256],
        falloff: bool,
    ) -> Vec<PointLight> {
        let mut lights = Vec::new();
        let scale =
            |colour: [u8; 3], strength: f32| colour.map(|c| f32::from(c) / 255.0 * strength);
        for (base, tip, colour) in self.beams_now(world, runtime) {
            for at in points_below(base, tip, self.top, BEAM_LIGHTS) {
                lights.push(PointLight {
                    position: at,
                    radius: BEAM_LIGHT_RADIUS,
                    colour: scale(colour, BEAM_LIGHT_STRENGTH),
                    falloff,
                });
            }
        }
        for (centre, _, _, colour) in self.beacons_now(world, runtime.tick, palette) {
            lights.push(PointLight {
                position: centre,
                radius: self.beacon.light_radius,
                colour: scale(colour, self.beacon.light_strength),
                falloff,
            });
        }
        lights
    }

    /// **The halos this tick, seen from `eye`**: a core and a halo along
    /// each beam, and round each lit beacon whose face is towards the eye.
    #[must_use]
    pub fn halos(
        &self,
        world: &MissionWorld,
        runtime: &MissionRuntime,
        palette: &[[u8; 3]; 256],
        eye: Vec3,
    ) -> Vec<Halo> {
        let mut halos = Vec::new();
        let halo = |shape, colour, (reach, alpha, least_pixels): (f32, f32, f32)| Halo {
            shape,
            reach,
            colour,
            alpha,
            least_pixels,
        };
        for (base, tip, colour) in self.beams_now(world, runtime) {
            let shape = Shape::Line {
                from: base,
                to: tip,
            };
            halos.push(halo(shape, colour, BEAM_HALO));
            halos.push(halo(shape, lightened(colour), BEAM_CORE));
        }
        let look = self.beacon;
        for (centre, normal, first, colour) in self.beacons_now(world, runtime.tick, palette) {
            // As the face itself: seen from behind, culled, unless the
            // beacons are shown from either side (E7).
            if !self.both_sides && normal.dot(first.minus(eye)) >= 0.0 {
                continue;
            }
            // **Seen from inside the arena** (E7): each beacon stands on a
            // corner's wall top, behind the wall's inner edge and over the
            // roof's grating as seen from anywhere under the roof, so a halo
            // at it is hidden there in every view a pilot has. Where the
            // beacons are shown from either side its halo is drawn
            // `self.pull` nearer the eye along the line of sight, at the
            // same place on the screen and the same size there, so it
            // shows over the wall's top at the corner.
            let (at, shrink) = pulled(centre, eye, if self.both_sides { self.pull } else { 0.0 });
            let shape = Shape::Point { at };
            let sized = |(reach, alpha, least): (f32, f32, f32)| (reach * shrink, alpha, least);
            if let Some(bloom) = look.bloom {
                halos.push(halo(shape, colour, sized(bloom)));
            }
            halos.push(halo(shape, colour, sized(look.halo)));
            halos.push(halo(
                shape,
                towards_white(colour, look.core_white),
                sized(look.core),
            ));
        }
        halos
    }

    /// One line for the load log.
    #[must_use]
    pub fn describe(&self, world: &MissionWorld, wanted: bool) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let beacons: Vec<String> = self
            .beacons
            .iter()
            .filter_map(|beacon| {
                let face = world.faces.get(beacon.face)?;
                let live = face.live_positions();
                let n = live.len().max(1) as f32;
                let [x, y, z] = live.iter().fold([0.0f32; 3], |sum, p| {
                    [sum[0] + p.x / n, sum[1] + p.y / n, sum[2] + p.z / n]
                });
                // Which way its face is turned: towards the arena's middle
                // (the world's vertical axis) or away (E7's read).
                let normal = face.normal().map(Vec3::normalised);
                let turned = normal.map_or(String::new(), |m| {
                    format!(
                        ", normal ({:.2}, {:.2}, {:.2}) {}",
                        m.x,
                        m.y,
                        m.z,
                        if m.x * -x + m.z * -z > 0.0 {
                            "facing in"
                        } else {
                            "facing out"
                        }
                    )
                });
                Some(format!(
                    "face {} at ({x:.0}, {y:.0}, {z:.0}){turned}{}",
                    beacon.face,
                    if world.face_tasks.covers(beacon.face) {
                        ", blinking"
                    } else {
                        ""
                    }
                ))
            })
            .collect();
        let look = self.beacon;
        let blink = if self.blink.is_empty() {
            String::new()
        } else {
            format!(
                "; blinking out of step (E8, E8b): {} ({BLINK_LEVER}=together blinks them in step, \
                 {APART_LEVER}=sol1 sol4's)",
                self.blink
                    .iter()
                    .map(|(face, interval, phase)| format!(
                        "face {face} every {interval} ticks a step from +{phase}"
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        Some(format!(
            "arena glow: {} beams ({BEAM_MODEL}) and {} beacons ({BEACON_MODEL}: {}) {}{blink}; {LEVER}=off draws them lit, with no halo or light",
            self.beams.len(),
            self.beacons.len(),
            beacons.join("; "),
            if wanted {
                format!(
                    "glowing at their entry, with halos and {} lights a beam below {:.0} and one a lit beacon (Enhanced); the beacons at {:.2} of E6's strength (halo {:.0}, light {:.2} of their colour to {:.0}; {BEACON_LEVER}), shown {} ({SIDES_LEVER})",
                    BEAM_LIGHTS,
                    self.top,
                    look.scale,
                    look.halo.0,
                    look.light_strength,
                    look.light_radius,
                    if self.both_sides {
                        "from either side"
                    } else {
                        "from the side they face"
                    }
                )
            } else {
                "drawn as the other class 0 faces".to_owned()
            }
        ))
    }
}

/// Half way to white: a core's colour.
fn lightened(colour: [u8; 3]) -> [u8; 3] {
    colour.map(|c| c + (255 - c) / 2)
}

/// **`at` brought `pull` nearer `eye`** along the line between them (at
/// most half way), and the factor that keeps a size there the size it was
/// on the screen; `at` and one where `pull` is none.
fn pulled(at: Vec3, eye: Vec3, pull: f32) -> (Vec3, f32) {
    let to_eye = eye.minus(at);
    let distance = to_eye.dot(to_eye).sqrt();
    if pull.is_nan() || pull <= 0.0 || !distance.is_finite() || distance <= f32::EPSILON {
        return (at, 1.0);
    }
    let pull = pull.min(distance * 0.5);
    let k = pull / distance;
    (
        Vec3::new(
            at.x + to_eye.x * k,
            at.y + to_eye.y * k,
            at.z + to_eye.z * k,
        ),
        (distance - pull) / distance,
    )
}

/// `colour` taken `k` of the way to white (`0.5` is [`lightened`]).
fn towards_white(colour: [u8; 3], k: f32) -> [u8; 3] {
    colour.map(|c| c + (f32::from(255 - c) * k.clamp(0.0, 1.0)) as u8)
}

/// **`face` with its winding reversed**: its corners (and their texels) in
/// the opposite order, and the corners its normal is taken from mapped and
/// swapped, so it faces the other way at the same place.
fn reversed(face: &Face) -> Face {
    let n = face.live_positions().len();
    let mut out = *face;
    for i in 0..n {
        out.positions[i] = face.positions[n - 1 - i];
        out.texels[i] = face.texels[n - 1 - i];
    }
    let [a, b, c] = face.normal_corners.map(usize::from);
    out.normal_corners = if a.max(b).max(c) < n {
        // Corner `i` is now at `n - 1 - i`; the same three corners taken
        // in the other order turn the normal round.
        [n - 1 - a, n - 1 - c, n - 1 - b].map(|i| i as u8)
    } else {
        [0, 1, 2]
    };
    out
}

/// **A spike's axis**: from the middle of its base to its tip, the corner
/// furthest from all the others; `None` for fewer than two corners.
fn spike_axis(corners: &[Vec3]) -> Option<(Vec3, Vec3)> {
    if corners.len() < 2 {
        return None;
    }
    let spread = |p: Vec3| -> f32 {
        corners
            .iter()
            .map(|q| {
                let d = q.minus(p);
                d.dot(d).sqrt()
            })
            .sum()
    };
    let (tip_at, tip) = corners
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| spread(a.1).total_cmp(&spread(b.1)))?;
    let rest: Vec<Vec3> = corners
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != tip_at)
        .map(|(_, p)| *p)
        .collect();
    let n = rest.len() as f32;
    let base = rest.iter().fold(Vec3::new(0.0, 0.0, 0.0), |sum, p| {
        Vec3::new(sum.x + p.x, sum.y + p.y, sum.z + p.z)
    });
    Some((Vec3::new(base.x / n, base.y / n, base.z / n), tip))
}

/// **`count` points along `from` to `to`**, evenly over its part between
/// the ground (`y` zero) and `top`, each in the middle of its share; none
/// where no part is.
fn points_below(from: Vec3, to: Vec3, top: f32, count: usize) -> Vec<Vec3> {
    let along = to.minus(from);
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for (bound, below) in [(0.0f32, false), (top, true)] {
        // Keep the part where y <= top (below) or y >= 0.
        let y0 = from.y - bound;
        let dy = along.y;
        if dy.abs() < f32::EPSILON {
            if (below && y0 > 0.0) || (!below && y0 < 0.0) {
                return Vec::new();
            }
            continue;
        }
        let t = -y0 / dy;
        let entering = if below { dy < 0.0 } else { dy > 0.0 };
        if entering {
            low = low.max(t);
        } else {
            high = high.min(t);
        }
    }
    if !(top.is_finite()) || high <= low || count == 0 {
        return Vec::new();
    }
    (0..count)
        .map(|k| {
            let t = low + (high - low) * (k as f32 + 0.5) / count as f32;
            Vec3::new(
                from.x + along.x * t,
                from.y + along.y * t,
                from.z + along.z * t,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spike_s_axis_runs_from_its_base_to_its_tip() {
        let corners = [
            Vec3::new(-20.0, 0.0, 0.0),
            Vec3::new(20.0, 0.0, 0.0),
            Vec3::new(0.0, 35.0, 0.0),
            Vec3::new(0.0, 10.0, 22_500.0),
        ];
        let (base, tip) = spike_axis(&corners).expect("an axis");
        assert_eq!(tip, Vec3::new(0.0, 10.0, 22_500.0));
        assert!((base.y - 35.0 / 3.0).abs() < 1e-3 && base.x.abs() < 1e-3);
    }

    /// A vertical beam from the floor to 226 m in an arena 90 m tall: its
    /// lights go in the two halves of the part below 90 m.
    #[test]
    fn a_beam_s_lights_stay_below_the_world_s_top() {
        let lights = points_below(
            Vec3::new(0.0, 50.0, 0.0),
            Vec3::new(0.0, 22_600.0, 0.0),
            9_000.0,
            2,
        );
        assert_eq!(lights.len(), 2);
        assert!(
            (lights[0].y - (50.0 + 8_950.0 * 0.25)).abs() < 1.0,
            "{lights:?}"
        );
        assert!(
            (lights[1].y - (50.0 + 8_950.0 * 0.75)).abs() < 1.0,
            "{lights:?}"
        );
        // A beam wholly above the top: none.
        assert!(
            points_below(
                Vec3::new(0.0, 10_000.0, 0.0),
                Vec3::new(0.0, 20_000.0, 0.0),
                9_000.0,
                2
            )
            .is_empty()
        );
        // A level beam below it: along all of it.
        let level = points_below(
            Vec3::new(0.0, 4_000.0, 0.0),
            Vec3::new(1_000.0, 4_000.0, 0.0),
            9_000.0,
            2,
        );
        assert_eq!(
            level,
            vec![
                Vec3::new(250.0, 4_000.0, 0.0),
                Vec3::new(750.0, 4_000.0, 0.0)
            ]
        );
    }

    #[test]
    fn the_lever_s_words() {
        assert!(lever_on(None) && lever_on(Some("on")));
        assert!(!lever_on(Some("off")) && !lever_on(Some(" OFF ")));
    }

    #[test]
    fn a_core_is_half_way_to_white() {
        assert_eq!(lightened([252, 12, 12]), [253, 133, 133]);
        for c in [[252, 12, 12], [184, 36, 24], [0, 0, 0], [255, 255, 255]] {
            assert_eq!(towards_white(c, 0.5), lightened(c));
        }
        assert_eq!(BeaconLook::at(1.0).core_white, 0.5);
    }

    /// E7: at 1 the beacons are exactly E6's; each step of the sheet is
    /// stronger and wider than the last; the default is the sheet's
    /// strongest, the owner's pick.
    #[test]
    fn the_beacons_strength_grows_from_e6_s() {
        let e6 = BeaconLook::at(1.0);
        assert_eq!(e6, BeaconLook::default());
        assert_eq!(
            (
                e6.light_radius,
                e6.light_strength,
                e6.halo,
                e6.core,
                e6.bloom
            ),
            (
                BEACON_LIGHT_RADIUS,
                BEACON_LIGHT_STRENGTH,
                BEACON_HALO,
                BEACON_CORE,
                None
            )
        );
        for pair in BEACON_STEPS.windows(2) {
            let (a, b) = (BeaconLook::at(pair[0]), BeaconLook::at(pair[1]));
            assert!(b.light_radius > a.light_radius && b.light_strength > a.light_strength);
            assert!(b.halo.0 > a.halo.0 && b.halo.1 >= a.halo.1 && b.core.0 > a.core.0);
            assert!(b.bloom.is_some());
        }
        assert_eq!(DEFAULT_BEACON_SCALE, BEACON_STEPS[BEACON_STEPS.len() - 1]);
        assert_eq!(beacon_scale(None), DEFAULT_BEACON_SCALE);
        assert_eq!(beacon_scale(Some("e6")), 1.0);
        assert_eq!(beacon_scale(Some(" 6 ")), 6.0);
        assert_eq!(beacon_scale(Some("loud")), DEFAULT_BEACON_SCALE);
        assert_eq!(beacon_scale(Some("-2")), DEFAULT_BEACON_SCALE);
        assert_eq!(beacon_scale(Some("99")), MOST_BEACON_SCALE);
    }

    #[test]
    fn the_sides_and_billboard_levers_words() {
        assert!(both_sides(None) && both_sides(Some("both")));
        assert!(!both_sides(Some("one")) && !both_sides(Some(" E6 ")));
        // Enhanced's images, nothing set: it glows.
        assert!(billboard_wanted(false, None, None, None));
        // Classic's images hold it already; each control turns it off.
        assert!(!billboard_wanted(true, None, None, None));
        assert!(!billboard_wanted(false, Some("off"), None, None));
        assert!(!billboard_wanted(false, None, Some("standin"), None));
        assert!(!billboard_wanted(false, None, None, Some("lit")));
        assert!(billboard_wanted(false, None, None, Some("glow")));
    }

    fn beacon_face() -> Face {
        Face::triangle(
            [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(100.0, 0.0, 0.0),
                Vec3::new(0.0, 100.0, 0.0),
            ],
            [184, 36, 24],
        )
    }

    /// A pulled halo stands nearer the eye on the same line and keeps its
    /// size on the screen; none, or a pull past half way, is bounded.
    #[test]
    fn a_pulled_halo_keeps_its_place_and_size_on_the_screen() {
        let (at, eye) = (Vec3::new(0.0, 0.0, 10_000.0), Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(pulled(at, eye, 0.0), (at, 1.0));
        let (near, k) = pulled(at, eye, 2_000.0);
        assert_eq!(near, Vec3::new(0.0, 0.0, 8_000.0));
        assert!((k - 0.8).abs() < 1e-6);
        assert_eq!(pulled(at, eye, 9_000.0).0, Vec3::new(0.0, 0.0, 5_000.0));
        assert_eq!(beacon_pull(None), BEACON_PULL);
        assert_eq!(beacon_pull(Some("0")), 0.0);
        assert_eq!(beacon_pull(Some("35")), 3_500.0);
    }

    /// A reversed face stands where it stood and faces the other way.
    #[test]
    fn a_reversed_face_faces_the_other_way() {
        let face = beacon_face();
        let back = reversed(&face);
        let (n, m) = (face.normal().unwrap(), back.normal().unwrap());
        assert!((n.dot(m) + n.dot(n)).abs() < 1e-3, "{n:?} {m:?}");
        let mut a: Vec<_> = face
            .live_positions()
            .iter()
            .map(|p| [p.x, p.y, p.z])
            .collect();
        let mut b: Vec<_> = back
            .live_positions()
            .iter()
            .map(|p| [p.x, p.y, p.z])
            .collect();
        a.sort_by(|p, q| p.partial_cmp(q).unwrap());
        b.sort_by(|p, q| p.partial_cmp(q).unwrap());
        assert_eq!(a, b);
        // A face with authored normal corners turns round too.
        let mut quad = face;
        quad.positions[3] = Vec3::new(100.0, 100.0, 0.0);
        quad.positions.swap(2, 3);
        quad.corners = 4;
        quad.normal_corners = [1, 2, 3];
        let turned = reversed(&quad);
        assert!(quad.normal().unwrap().dot(turned.normal().unwrap()) < 0.0);
    }

    /// E7: a beacon seen from behind is turned to the eye where the
    /// beacons are shown from either side; one seen from the front, any
    /// other face, and the one-sided look are left as they are.
    #[test]
    fn a_beacon_seen_from_behind_is_turned_to_the_eye() {
        let mut world = MissionWorld::default();
        let mut beacon = beacon_face();
        beacon.palette_word = Some(0x3F0);
        world.faces = vec![beacon];
        let normal = beacon.normal().unwrap();
        let front = Vec3::new(normal.x * 500.0, normal.y * 500.0, normal.z * 500.0);
        let behind = Vec3::new(-front.x, -front.y, -front.z);
        let arena = Arena {
            beacons: vec![Beacon { face: 0 }],
            ..Arena::default()
        }
        .with_beacons(BeaconLook::default(), true);
        let mut other = beacon_face();
        other.positions[0] = Vec3::new(1.0, 0.0, 0.0);
        other.palette_word = Some(0x00B0);

        let mut faces = [beacon, other];
        arena.face_beacons(&world, &mut faces, front);
        assert_eq!(faces, [beacon, other], "seen from the front, as it is");

        arena.face_beacons(&world, &mut faces, behind);
        assert_eq!(faces[0], reversed(&beacon), "seen from behind, turned");
        assert_eq!(faces[1], other, "another face, as it is");
        let turned = faces[0].normal().unwrap();
        assert!(turned.dot(faces[0].positions[0].minus(behind)) < 0.0);

        let one_sided = arena.clone().with_beacons(BeaconLook::default(), false);
        let mut faces = [beacon];
        one_sided.face_beacons(&world, &mut faces, behind);
        assert_eq!(faces, [beacon]);
    }

    /// The blink lever's words: apart by default, `together` the original's,
    /// a list of intervals for a trial, nonsense the default.
    #[test]
    fn the_blink_levers_words() {
        assert_eq!(blink_intervals(None), Some(BLINK_INTERVALS.to_vec()));
        assert_eq!(blink_intervals(Some(" Together ")), None);
        assert_eq!(blink_intervals(Some("original")), None);
        assert_eq!(blink_intervals(Some("3,6,9")), Some(vec![3, 6, 9]));
        assert_eq!(blink_intervals(Some("3,x")), Some(BLINK_INTERVALS.to_vec()));
        assert_eq!(blink_intervals(Some("0")), Some(BLINK_INTERVALS.to_vec()));
    }

    /// A world with sol1's four beacon tasks (faces 10 to 13, as both
    /// archives author them) and one of sol4's (face 14).
    fn world_with_beacons() -> MissionWorld {
        world_with(&[
            ("SOL1ARE1", 6i16),
            ("SOL1ARE2", 1),
            ("SOL1ARE3", 2),
            ("SOL1ARE4", 0),
            ("SOL4ARE2", 1),
        ])
    }

    /// A world with the beacon tasks of `places` (faces from 10), each as
    /// both archives author sol1's and sol4's: `0` eight times then `63`
    /// eight times, every 3 ticks.
    fn world_with(places: &[(&str, i16)]) -> MissionWorld {
        let task = |key: i16| {
            let text = format!("{key};0,0,0,0,0,0,0,0,63,63,63,63,63,63,63,63");
            let mut body = 1i16.to_le_bytes().to_vec();
            body.extend_from_slice(&3i16.to_le_bytes());
            body.extend_from_slice(&0i16.to_le_bytes());
            body.extend_from_slice(text.as_bytes());
            body.push(0);
            let mut chunk = b"TSK\0".to_vec();
            chunk.extend_from_slice(&(8 + body.len() as u32).to_le_bytes());
            chunk.extend(body);
            let mut content = b"BWD\0".to_vec();
            content.extend_from_slice(&(12 + chunk.len() as u32).to_le_bytes());
            content.extend_from_slice(&0x1000u32.to_le_bytes());
            content.extend(chunk);
            content
        };
        let mut world = MissionWorld::default();
        let mut closure = Vec::new();
        for (k, (resource, key)) in places.iter().enumerate() {
            world
                .placement_faces
                .insert(((*resource).to_owned(), *key), 10 + k..11 + k);
            closure.push(((*resource).to_owned(), task(*key)));
        }
        world.face_tasks = mercs_app::face_tasks::FaceTasks::bind(&closure, &world.placement_faces);
        world
    }

    /// Whether face `index` is lit (entry 63) on `tick`.
    fn lit(world: &MissionWorld, index: usize, tick: i32) -> bool {
        world.face_tasks.word(index, tick) == Some(0x3F0)
    }

    /// **sol1's beacons out of step** (E8): as authored all four switch
    /// together, 30 times a second between them; retimed, none lights with
    /// another from the start, three are slower, each is still lit half the
    /// time, and they switch 21 times a second between them. sol4's beacon
    /// and `together` keep the original's blink.
    #[test]
    fn sol1s_beacons_blink_out_of_step() {
        let switches = |world: &MissionWorld| {
            (1..181 * 20)
                .map(|t| {
                    (10..14)
                        .filter(|&f| lit(world, f, t) != lit(world, f, t - 1))
                        .count()
                })
                .sum::<usize>()
        };
        let mut arena = Arena {
            beacons: (10..15).map(|face| Beacon { face }).collect(),
            ..Arena::default()
        };
        let mut world = world_with_beacons();
        let together = switches(&world);
        assert!((0..2_000).all(|t| (10..15).all(|f| lit(&world, f, t) == lit(&world, 10, t))));
        let e8 = apart_resources(Some("sol1"));
        arena.retime_beacons(&mut world, None, &APART_RESOURCES);
        assert!(arena.blink.is_empty());
        arena.retime_beacons(&mut world, blink_intervals(None).as_deref(), e8);
        assert_eq!(
            arena.blink,
            vec![(10, 3, 0), (11, 5, 29), (12, 4, 13), (13, 7, 47)]
        );
        // sol4's keeps the original's under E8's lever.
        assert!((0..2_000).all(|t| lit(&world, 14, t) == ((t / 3) % 16 >= 8)));
        // They light first at 24, 11, 19 and 9.
        let first: Vec<i32> = (10..14)
            .map(|f| (0..200).find(|&t| lit(&world, f, t)).unwrap())
            .collect();
        assert_eq!(first, vec![24, 11, 19, 9]);
        for f in 10..14 {
            let on = (0..181 * 60).filter(|&t| lit(&world, f, t)).count();
            assert!((on as f32 / (181.0 * 60.0) - 0.5).abs() < 0.01, "{f}: {on}");
        }
        let apart = switches(&world);
        // 20 s: together 4 x 2 / 48 ticks; apart 2 x (1/48 + 1/80 + 1/64 + 1/112).
        assert_eq!(together, 4 * 150);
        assert!((apart as f32 / 20.0 - 21.0).abs() < 1.0, "{apart}");
    }

    /// **sol4's three beacons out of step** (E8b): as authored all three
    /// read one frame; by default each takes sol1's pace and phase in its
    /// face order (one at the original's 3 ticks a step, two slower), none
    /// lights with another from the start and each is still lit half the
    /// time; `MERCS_ARENA_BEACON_APART=sol1` (E8's) and `together` keep the
    /// original's.
    #[test]
    fn sol4s_beacons_blink_out_of_step() {
        let places = [("SOL4ARE2", 1i16), ("SOL4ARE3", 2), ("SOL4ARE4", 0)];
        let mut arena = Arena {
            beacons: (10..13).map(|face| Beacon { face }).collect(),
            ..Arena::default()
        };
        let original = |world: &MissionWorld| {
            (0..2_000).all(|t| (10..13).all(|f| lit(world, f, t) == ((t / 3) % 16 >= 8)))
        };
        let mut world = world_with(&places);
        assert!(original(&world));
        arena.retime_beacons(
            &mut world,
            blink_intervals(None).as_deref(),
            apart_resources(Some(" SOL1 ")),
        );
        assert!(arena.blink.is_empty());
        assert!(original(&world));
        arena.retime_beacons(&mut world, None, apart_resources(None));
        assert!(arena.blink.is_empty() && original(&world));
        arena.retime_beacons(
            &mut world,
            blink_intervals(None).as_deref(),
            apart_resources(None),
        );
        assert_eq!(arena.blink, vec![(10, 3, 0), (11, 5, 29), (12, 4, 13)]);
        let first: Vec<i32> = (10..13)
            .map(|f| (0..200).find(|&t| lit(&world, f, t)).unwrap())
            .collect();
        assert_eq!(first, vec![24, 11, 19]);
        for f in 10..13 {
            let on = (0..181 * 60).filter(|&t| lit(&world, f, t)).count();
            assert!((on as f32 / (181.0 * 60.0) - 0.5).abs() < 0.01, "{f}: {on}");
        }
        assert_eq!(apart_resources(None), &APART_RESOURCES);
        assert_eq!(apart_resources(Some("both")), &APART_RESOURCES);
    }
}
