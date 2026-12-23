//! **Engine fire and smoke for the DropShips and the aerospace fighters**
//! (ADR 0249; the owner, flying the uplift's fourth checklist, 2026-12-07:
//! "I'd like to add engine fire and smoke effects under the dropship's
//! engines as they come into land (same goes for other scenes featuring
//! dropships that land vertically or take off vertically)", and of
//! buz1scn1: "the engines of aerotech fighters that are in the air (engine
//! fire and smoke trails). And the aerotech fighters on the mesa that take
//! off one after the other can turn on their engines and afterburners as
//! they each go to take off along the runway as well").
//!
//! **What burns where** ([`MODELS`]): one small table of each craft model's
//! nozzles, in its own frame (a path task's node frame, whose `z` the
//! placement mirrors against the archive's, or an actor's chassis axes),
//! metres: where each nozzle stands, the way its exhaust leaves and its
//! radius. Found from the geometry (`notes\wr6-fx-engines.md`, the sheets
//! `imports\remake\world\world-remake-6\fx-engines\points`): the hollow
//! thruster bells under the ovaloid DropShips, the engine parts' rear faces
//! of the aerodyne DropShip and the fighters.
//!
//! **How hard they burn**, read from the craft's motion alone, each step:
//! - **A DropShip that lands or lifts vertically** ([`Build::Lander`]): its
//!   flames point down along the thrust, strongest lifting or coming down
//!   near the ground, hovering at half; once it stops on the ground they die
//!   down over a second or two and stop. Smoke rolls off the flames, and
//!   within [`WASH_REACH`] of the ground dust and smoke are thrown out along
//!   it in the ground's colour, with a ring of dust; one light a ship on the
//!   ground under it, through the frame's light picker.
//! - **A jet** ([`Build::Jet`]: a fighter, the aerodyne DropShips, the
//!   carrier): engines off while it has not moved (parked), idling while it
//!   taxis or hangs still in the air, at full with the **afterburner** (a
//!   longer, brighter flame) through a take-off roll and [`BURN_AFTER`]
//!   seconds of the climb after it leaves the ground, then cruising; a thin
//!   smoke trail behind it that lives a few seconds (none in space).
//!
//! **Presentation only**: read from the simulation's state after each step,
//! nothing written back, every puff placed by the clock, so no recording
//! moves. Enhanced only ([`chosen`]): Classic draws the original's picture.
//! [`LEVER`]`=off` leaves it all out; [`TUNE_LEVER`] scales the flames, the
//! smoke, the ground's dust and the light for a look without a build.

use std::collections::{HashMap, HashSet};

use mercs_render::device::{Plume, PlumeKind};
use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;
use mercs_sim::path_motion::Rigid;

use crate::dressing::splinters::unit;

/// `MERCS_ENGINE_FX=off` leaves the engines' fire and smoke out.
pub const LEVER: &str = "MERCS_ENGINE_FX";
/// `MERCS_ENGINE_FX_TUNE=flame=<x>,smoke=<x>,dust=<x>,light=<x>,ground=<x>`
/// scales the flames' length, the smoke's amount, the ground's dust, the light
/// and the extra smoke under a DropShip near the ground (`ground=0` is the
/// smoke as first flown).
pub const TUNE_LEVER: &str = "MERCS_ENGINE_FX_TUNE";
/// `MERCS_ENGINE_FX_TRACE=1` prints, from the client's step, every craft the
/// engines could see: once a second, and on the tick any of them changes
/// whether it is posed, held unseen, destroyed, drawn or burning (item 26's
/// instrument). With [`LEVER`]`=off` it still lists them, none burning.
pub const TRACE_LEVER: &str = "MERCS_ENGINE_FX_TRACE";

/// Whether [`TRACE_LEVER`] asks for the trace.
#[must_use]
pub fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| !matches!(v.trim(), "" | "0")))
}

/// Simulation ticks a second.
const STEPS_PER_SECOND: f64 = 181.0;
/// World units a metre.
const M: f64 = 100.0;

/// **One nozzle**, metres, in its model's own frame: where it stands, the
/// way its exhaust leaves (a unit vector), and its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nozzle {
    pub at: [f32; 3],
    pub out: [f32; 3],
    pub radius: f32,
}

/// Which frame a model's nozzles are given in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// A path task's node frame (`MovingPlacement::carried` times the
    /// placement's baked frame).
    Node,
    /// An AI actor's chassis axes (`MechState::body_point`).
    Chassis,
}

/// How a craft's engines are worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// An ovaloid DropShip that comes down and lifts on its tail.
    Lander,
    /// A craft that flies on its rear engines: a fighter, an aerodyne
    /// DropShip, the carrier.
    Jet,
}

/// **One craft model's engines**: the POLY or chassis names that draw it,
/// the frame, how it flies, and its nozzles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    pub names: &'static [&'static str],
    pub frame: Frame,
    pub build: Build,
    pub nozzles: &'static [Nozzle],
}

const DOWN: [f32; 3] = [0.0, -1.0, 0.0];
/// Rearward in chassis axes (the nose is `+z`).
const BACK: [f32; 3] = [0.0, 0.0, -1.0];
/// Rearward in a path task's node frame, whose `z` is mirrored (the nose
/// is `-z`).
const AFT: [f32; 3] = [0.0, 0.0, 1.0];

const fn n(at: [f32; 3], out: [f32; 3], radius: f32) -> Nozzle {
    Nozzle { at, out, radius }
}

/// **The engine table** (ADR 0249, its table; each model's sheet marks and
/// numbers these points). Path tasks' models by POLY name, actors' by
/// chassis.
pub const MODELS: &[Model] = &[
    // The tall ovaloid DropShip (rec2's four, big1's, buz1's): the four
    // thruster bells under its base.
    Model {
        names: &["V_BDROPE"],
        frame: Frame::Node,
        build: Build::Lander,
        nozzles: &[
            n([-18.18, 0.0, -4.28], DOWN, 6.0),
            n([-3.97, 0.0, -18.46], DOWN, 6.0),
            n([-2.90, 0.0, 10.79], DOWN, 6.0),
            n([12.18, 0.0, -3.26], DOWN, 6.0),
        ],
    },
    // The spherical DropShip (mcc1's, mcc4's and mcc7's, wol1's two): nine
    // bells, one in the middle and eight round it.
    Model {
        names: &["V_BDROPC"],
        frame: Frame::Node,
        build: Build::Lander,
        nozzles: &[
            n([-1.89, 0.0, -2.95], DOWN, 4.5),
            n([-17.13, 0.0, -2.95], DOWN, 4.0),
            n([-12.57, 0.0, -14.34], DOWN, 4.0),
            n([-12.93, 0.0, 7.58], DOWN, 4.0),
            n([-2.04, 0.0, 12.30], DOWN, 4.0),
            n([-1.53, 0.0, -18.42], DOWN, 4.0),
            n([9.36, 0.0, -13.99], DOWN, 4.0),
            n([9.00, 0.0, 7.94], DOWN, 4.0),
            n([13.15, 0.0, -2.95], DOWN, 4.0),
        ],
    },
    // The carrier (rec2's, dom1's, dou1's): the two nozzles in its tail.
    Model {
        names: &["S_1CRIER"],
        frame: Frame::Node,
        build: Build::Jet,
        nozzles: &[
            n([-3.91, 9.18, -54.77], BACK, 2.8),
            n([3.95, 9.18, -54.77], BACK, 2.8),
        ],
    },
    // The aerodyne DropShip (sig3's pirate, sig1's, iva3's ...: one mesh):
    // the two halves of its rear plate and its two lower pods.
    Model {
        names: &["DROPZ", "DROPA"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-7.8, 13.0, -39.46], BACK, 5.0),
            n([7.8, 13.0, -39.46], BACK, 5.0),
            n([-16.4, 6.4, -37.10], BACK, 3.5),
            n([16.4, 6.4, -37.10], BACK, 3.5),
        ],
    },
    // The fighters flown as actors.
    Model {
        names: &["AIRCRFTC", "AIRCRFTQ"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[n([0.0, 2.78, -11.72], BACK, 1.1)],
    },
    Model {
        names: &["STINGRAB", "STINGRAY"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-1.0, 2.1, -10.67], BACK, 1.0),
            n([1.0, 2.1, -10.67], BACK, 1.0),
        ],
    },
    Model {
        names: &["STUKA"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-6.3, 0.2, -10.61], BACK, 0.6),
            n([6.3, 0.2, -10.61], BACK, 0.6),
        ],
    },
    Model {
        names: &["SHILONEA", "SHILONE"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-1.6, 1.2, -7.36], BACK, 1.0),
            n([1.6, 1.2, -7.36], BACK, 1.0),
        ],
    },
    Model {
        names: &["CHIPPEWB", "CHIPPEWA", "REIVER"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-2.2, 1.2, -7.36], BACK, 1.1),
            n([2.2, 1.2, -7.36], BACK, 1.1),
        ],
    },
    // The other three a hired aerotech pilot may fly (ADR 0322): the grilles
    // in the back of the Slayer's wings; the two small ones have none, so the
    // back plate between their fins.
    Model {
        names: &["SLAYER"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-5.6, 1.13, -12.02], BACK, 0.65),
            n([5.6, 1.13, -12.02], BACK, 0.65),
        ],
    },
    Model {
        names: &["THRUSH"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-0.6, 0.27, -3.73], BACK, 0.3),
            n([0.6, 0.27, -3.73], BACK, 0.3),
        ],
    },
    Model {
        names: &["SHOLAGAR"],
        frame: Frame::Chassis,
        build: Build::Jet,
        nozzles: &[
            n([-0.5, 0.36, -3.91], BACK, 0.35),
            n([0.5, 0.36, -3.91], BACK, 0.35),
        ],
    },
    // The fighters flown by path tasks (buz1's six Stingrays on the mesa).
    Model {
        names: &["S_1STING"],
        frame: Frame::Node,
        build: Build::Jet,
        nozzles: &[
            n([-1.0, 2.1, 10.67], AFT, 1.0),
            n([1.0, 2.1, 10.67], AFT, 1.0),
        ],
    },
    Model {
        names: &["S_1CHIPE"],
        frame: Frame::Node,
        build: Build::Jet,
        nozzles: &[
            n([-2.2, 1.2, 7.36], AFT, 1.1),
            n([2.2, 1.2, 7.36], AFT, 1.1),
        ],
    },
    Model {
        names: &["V_BAEROA"],
        frame: Frame::Node,
        build: Build::Jet,
        nozzles: &[n([-0.4, 2.7, -10.4], BACK, 1.2)],
    },
];

/// The model `name` draws in `frame`, if it has engines here.
#[must_use]
pub fn model_named(name: &str, frame: Frame) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.frame == frame && m.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

// ---- The look (chosen by eye; the owner's to pick through the tune lever) ----

/// **A lander's flame**: so many nozzle radii long at full, never reaching
/// further than the ground under it and [`LANDER_PAST_GROUND`] metres.
const LANDER_LENGTH: f32 = 4.5;
const LANDER_PAST_GROUND: f64 = 3.0;
/// Its level hovering still in the air, and lifting; coming down, from
/// [`LANDER_DESCENT`] to full as it nears the ground within [`NEAR`] metres.
const LANDER_HOVER: f32 = 0.5;
const LANDER_DESCENT: f32 = 0.6;
const NEAR: f64 = 80.0;
/// **A jet's flame**: nozzle radii long cruising and under the afterburner;
/// its level idling (taxiing, or hanging still in the air) and cruising.
const JET_LENGTH: f32 = 4.0;
const BURNER_LENGTH: f32 = 9.0;
const JET_IDLE: f32 = 0.35;
const JET_CRUISE: f32 = 0.8;
/// A jet on the ground this fast, metres a second, is on its take-off roll.
const ROLL_SPEED: f64 = 15.0;
/// **Seconds the afterburner burns after a craft leaves the ground.**
pub const BURN_AFTER: f64 = 8.0;
/// Over the ground less than this, metres (its lowest nozzle), a craft is on
/// it.
const ON_GROUND: f64 = 4.0;
/// Moving faster than this, metres a second, a craft is moving; a step
/// further than [`JUMP`] metres is a placement, not a move.
const MOVING: f64 = 0.5;
const JUMP: f64 = 20.0;
/// How fast the level follows its aim: seconds to rise, and to die down.
const RISE_SECONDS: f64 = 0.25;
const FALL_SECONDS: f64 = 0.5;

/// **The ground's wash under a lander**: within this many metres of the
/// ground its exhaust throws dust and smoke out along it, a puff every
/// [`WASH_EVERY`] ticks and a ring every [`RING_EVERY`].
pub const WASH_REACH: f64 = 70.0;
const WASH_EVERY: i32 = 8;
const RING_EVERY: i32 = 70;
/// A lander's exhaust smoke, a puff every so many ticks; a jet's trail.
const EXHAUST_EVERY: i32 = 8;
const TRAIL_EVERY: i32 = 6;
/// Nothing is spawned further than this from the player, metres; no flame
/// drawn further than [`DRAW_FAR`] from the eye.
const SPAWN_FAR: f64 = 4_000.0;
const DRAW_FAR: f64 = 6_000.0;
/// **The extra smoke of a DropShip near the ground** (ADR 0249's section of
/// 2026-12-08: the owner, "a bit more smoke for the dropships when they're
/// closer to the ground or just starting to take off"): in full while its
/// lowest nozzle is within [`GROUND_FULL`] metres of the ground, fading by a
/// smooth step to nothing at [`GROUND_FADE`] (above that the smoke is exactly
/// what it was), by how hard the engines burn. In full the exhaust's puffs
/// are [`GROW_ACROSS`] wider, live [`GROW_LIFE`] longer and cover
/// [`GROW_COVER`] more, and a grey smoke is thrown out along the ground, a
/// chance every [`BILLOW_EVERY`] ticks.
pub const GROUND_FULL: f64 = 10.0;
pub const GROUND_FADE: f64 = 60.0;
const GROW_ACROSS: f64 = 0.6;
const GROW_LIFE: f64 = 0.6;
const GROW_COVER: f64 = 0.5;
const BILLOW_EVERY: i32 = 4;

/// The most puffs and rings held; the oldest go first.
const MAX_PUFFS: usize = 1_200;
const MAX_RINGS: usize = 24;

/// **The light under a lander**: so many metres over the ground, reaching a
/// box so many metres to each side (a light reaches the floor only from
/// under its own reach), warm, at full when the engines are.
const LIGHT_UP: f64 = 8.0;
const LIGHT_REACH: f32 = 55.0;
const LIGHT_COLOUR: [f32; 3] = [1.0, 0.55, 0.2];
/// Within this many metres of the ground a lander lights it.
const LIGHT_HIGH: f64 = 140.0;

/// **The tuning** [`TUNE_LEVER`] reads: each a scale, 1 the committed look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tune {
    pub flame: f32,
    pub smoke: f32,
    pub dust: f32,
    pub light: f32,
    /// The extra smoke near the ground; 0 is the smoke as first flown.
    pub ground: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            flame: 1.0,
            smoke: 1.0,
            dust: 1.0,
            light: 1.0,
            ground: 1.0,
        }
    }
}

impl Tune {
    /// `flame=<x>,smoke=<x>,dust=<x>,light=<x>,ground=<x>`, each 0 to 4; an unknown or
    /// bad word leaves its default.
    #[must_use]
    pub fn parse(text: Option<&str>) -> Self {
        let mut tune = Self::default();
        for part in text.unwrap_or("").split(',') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let Ok(value) = value.trim().parse::<f32>() else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let value = value.clamp(0.0, 4.0);
            match key.trim().to_ascii_lowercase().as_str() {
                "flame" => tune.flame = value,
                "smoke" => tune.smoke = value,
                "dust" => tune.dust = value,
                "light" => tune.light = value,
                "ground" => tune.ground = value,
                _ => {}
            }
        }
        tune
    }
}

/// Whether the engines' fire and smoke are drawn: not under Classic's look,
/// nor with [`LEVER`] at `off`.
#[must_use]
pub fn chosen(presentation: &mercs_campaign::ruleset::Presentation) -> bool {
    !crate::dressing::classic_look(presentation) && !lever_off(std::env::var(LEVER).ok().as_deref())
}

fn lever_off(word: Option<&str>) -> bool {
    word.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "none"
        )
    })
}

/// **Which craft a flight has**: a path task's, or an AI actor's by its
/// actor index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Who {
    Task(usize),
    Actor(usize),
}

impl Who {
    #[allow(clippy::cast_possible_truncation)]
    fn number(self) -> u32 {
        match self {
            Who::Task(i) => 0x7A5C_0000 ^ (i as u32),
            Who::Actor(i) => 0x0AC7_0000 ^ (i as u32),
        }
    }
}

/// **One craft as a step leaves it**: who, its model, its own frame placed in
/// the world (world units), and the ground under its lowest nozzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub who: Who,
    pub model: &'static Model,
    pub place: Rigid,
    pub ground: f64,
}

/// One craft's engines as the last step left them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Craft {
    model: &'static Model,
    place: Rigid,
    ground: f64,
    /// Its origin at the last step, and that step.
    last: [f64; 3],
    tick: i32,
    /// Its smoothed velocity, metres a second.
    velocity: [f64; 3],
    /// How hard the engines burn, 0 to 1, and the afterburner's share.
    level: f32,
    burner: f32,
    /// Whether its engines have been lit (it has moved or been in the air).
    lit: bool,
    /// The last tick it was on its take-off roll.
    rolled: Option<i32>,
    /// Its lowest nozzle's height over the ground, metres.
    over: f64,
    /// Seen at the last step.
    seen: bool,
}

/// One puff of smoke or dust: where it left, its velocity (world units a
/// second, slowing by its look's drag), when, and what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Puff {
    at: [f64; 3],
    velocity: [f64; 3],
    tick: i32,
    look: Look,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    /// A lander's exhaust smoke, its nozzle radius (metres) and how much
    /// grown near the ground (0 as first flown).
    Exhaust(f32, f32),
    /// Dust and smoke thrown out along the ground, by how strongly.
    Wash(f32),
    /// A jet's trail, its nozzle radius (metres).
    Trail(f32),
    /// Grey smoke thrown out along the ground under a lander near it, by how
    /// much (the ground factor).
    Billow(f32),
}

struct Shape {
    seconds: f64,
    /// Across at its start and its end, world units.
    across: (f64, f64),
    /// Seconds its throw takes to slow (its velocity's drag).
    drag: f64,
    rise: f64,
    cover: f64,
    soil: bool,
    grey: [u8; 3],
}

impl Look {
    fn shape(self) -> Shape {
        match self {
            Look::Exhaust(r, g) => {
                let g = f64::from(g);
                Shape {
                    seconds: 4.0 * (1.0 + GROW_LIFE * g),
                    across: (
                        f64::from(r) * 1.6 * M * (1.0 + 0.5 * GROW_ACROSS * g),
                        f64::from(r) * 6.0 * M * (1.0 + GROW_ACROSS * g),
                    ),
                    drag: 0.6,
                    rise: 2.5 * M,
                    cover: (0.35 * (1.0 + GROW_COVER * g)).min(0.9),
                    soil: false,
                    grey: [176, 170, 162],
                }
            }
            Look::Billow(g) => Shape {
                seconds: 5.0,
                across: (14.0 * M, 52.0 * M),
                drag: 1.4,
                rise: 3.0 * M,
                cover: (0.42 * f64::from(g)).min(0.55),
                soil: false,
                grey: [176, 170, 162],
            },
            Look::Wash(s) => Shape {
                seconds: 3.5,
                across: (10.0 * M, 42.0 * M),
                drag: 1.2,
                rise: 1.5 * M,
                cover: 0.5 * f64::from(s),
                soil: true,
                grey: [0; 3],
            },
            Look::Trail(r) => Shape {
                seconds: 2.8,
                across: (f64::from(r) * 1.3 * M, f64::from(r) * 4.5 * M),
                drag: 0.3,
                rise: 0.6 * M,
                cover: 0.3,
                soil: false,
                grey: [206, 204, 198],
            },
        }
    }
}

/// **The engines' fire and smoke of a flight.**
#[derive(Debug, Default)]
pub struct EngineFx {
    on: bool,
    /// In space: no smoke.
    space: bool,
    tune: Tune,
    /// Each path task's model, by its place in the world's tasks.
    tasks: Vec<Option<&'static Model>>,
    craft: HashMap<Who, Craft>,
    puffs: Vec<Puff>,
    rings: Vec<([f64; 3], i32, f32)>,
    /// Steps a flame was drawn, and the most craft burning at once, for a
    /// self-test's line.
    burning_steps: u64,
    most_burning: usize,
    /// [`TRACE_LEVER`]'s memory: each craft's states at its last line.
    traced: HashMap<Who, [bool; 5]>,
    /// **The craft destroyed**, latched on the step each was first handed
    /// over as dead (item 26): never seen again, whatever its wreck does
    /// after.
    dead: HashSet<Who>,
}

impl EngineFx {
    /// **A craft's engines as the last step left them**, for the trace: how
    /// hard they burn, whether lit, and its lowest nozzle's height over the
    /// ground (metres); `None` for a craft not seen.
    #[must_use]
    pub fn state_of(&self, who: Who) -> Option<(f32, bool, f64)> {
        self.craft.get(&who).map(|c| (c.level, c.lit, c.over))
    }

    /// Whether the trace's states for `who` changed since its last line,
    /// remembering them.
    pub fn trace_changed(&mut self, who: Who, states: [bool; 5]) -> bool {
        self.traced.insert(who, states) != Some(states)
    }

    /// **A flight's engines**: `on` as [`chosen`] says, each path task's
    /// model by the POLY name `poly_of` gives its node.
    #[must_use]
    pub fn new(on: bool, space: bool, tasks: Vec<Option<&'static Model>>) -> Self {
        Self {
            on,
            space,
            tune: Tune::parse(std::env::var(TUNE_LEVER).ok().as_deref()),
            tasks,
            ..Self::default()
        }
    }

    /// **The models of a mission's path tasks**, by the POLY name of each
    /// task's node in the archive.
    #[must_use]
    pub fn task_models(
        archive: &[u8],
        closure: &[(String, Vec<u8>)],
        world: &mercs_app::world::MissionWorld,
    ) -> Vec<Option<&'static Model>> {
        if world.path_tasks.is_empty() {
            return Vec::new();
        }
        let Ok(group) = mercs_formats::prj_directory::parse_group(archive, "POLY") else {
            return vec![None; world.path_tasks.len()];
        };
        let names: HashMap<u16, &str> = group
            .symbols
            .iter()
            .map(|s| (s.resource_id, s.name.as_str()))
            .collect();
        let mut by_node: HashMap<(String, i16), &str> = HashMap::new();
        for resource in mercs_assets::scene::resolve_closure(closure) {
            let Some(resolution) = &resource.resolution else {
                continue;
            };
            for placement in &resolution.placements {
                let record = &placement.record;
                if let Some(name) = u16::try_from(record.geometry_id)
                    .ok()
                    .and_then(|id| names.get(&id))
                {
                    by_node.insert(
                        (
                            resource.name.to_ascii_uppercase(),
                            record.authored_instance_key,
                        ),
                        name,
                    );
                }
            }
        }
        world
            .path_tasks
            .iter()
            .map(|task| {
                by_node
                    .get(&(task.resource.to_ascii_uppercase(), task.key))
                    .and_then(|name| model_named(name, Frame::Node))
            })
            .collect()
    }

    /// Whether they are drawn.
    #[must_use]
    pub fn on(&self) -> bool {
        self.on
    }

    /// Path task `index`'s model, if it has engines.
    #[must_use]
    pub fn task_model(&self, index: usize) -> Option<&'static Model> {
        self.tasks.get(index).copied().flatten()
    }

    /// The load log's line.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for model in self.tasks.iter().flatten() {
            match counts.iter_mut().find(|(n, _)| *n == model.names[0]) {
                Some((_, c)) => *c += 1,
                None => counts.push((model.names[0], 1)),
            }
        }
        let tasks: Vec<String> = counts.iter().map(|(n, c)| format!("{c} {n}")).collect();
        format!(
            "engine fx: {} (path tasks with engines: {}; actors by chassis; tune flame {} smoke {} dust {} light {} ground {} (extra smoke under a DropShip within {GROUND_FADE} m of the ground, 0 = as first flown); {LEVER}=off leaves them out, {TUNE_LEVER} scales them)",
            if self.on { "on" } else { "off" },
            if tasks.is_empty() {
                "none".to_owned()
            } else {
                tasks.join(", ")
            },
            self.tune.flame,
            self.tune.smoke,
            self.tune.dust,
            self.tune.light,
            self.tune.ground,
        )
    }

    /// Steps a flame burned and the most craft burning at once, this flight.
    #[must_use]
    pub fn burned(&self) -> (u64, usize) {
        (self.burning_steps, self.most_burning)
    }

    /// **What a step left**: each craft seen at `tick` (the world draws
    /// it), each destroyed at or before it (`dead`), the player at `player`.
    /// Craft not seen are let go: no flame, light, smoke or wash of theirs
    /// from this step, the puffs already thrown left to clear. **A dead craft
    /// is latched** (item 26): its engines stop on the step it is first
    /// handed over and it is never seen again, though a caller hand it over
    /// as seen later (a wreck keeps changing after its death).
    pub fn observe(&mut self, seen: &[Seen], dead: &[Who], player: [f64; 3], tick: i32) {
        if !self.on {
            return;
        }
        for who in dead {
            self.dead.insert(*who);
        }
        for craft in self.craft.values_mut() {
            craft.seen = false;
        }
        for s in seen {
            if self.dead.contains(&s.who) {
                continue;
            }
            let origin = s.place.apply([0.0; 3]);
            let lowest = s
                .model
                .nozzles
                .iter()
                .map(|n| s.place.apply(n.at.map(|c| f64::from(c) * M))[1])
                .fold(f64::INFINITY, f64::min);
            let over = (lowest - s.ground) / M;
            let craft = self.craft.entry(s.who).or_insert(Craft {
                model: s.model,
                place: s.place,
                ground: s.ground,
                last: origin,
                tick,
                velocity: [0.0; 3],
                level: 0.0,
                burner: 0.0,
                lit: false,
                rolled: None,
                over,
                seen: true,
            });
            let steps = f64::from((tick - craft.tick).max(1));
            let moved: [f64; 3] = std::array::from_fn(|i| (origin[i] - craft.last[i]) / M);
            let far = moved.iter().map(|d| d * d).sum::<f64>().sqrt() > JUMP * steps;
            let velocity: [f64; 3] = if far || tick == craft.tick {
                [0.0; 3]
            } else {
                moved.map(|d| d / steps * STEPS_PER_SECOND)
            };
            let ease = (steps / 18.0).min(1.0);
            if far {
                craft.velocity = [0.0; 3];
            } else {
                for (smooth, now) in craft.velocity.iter_mut().zip(velocity) {
                    *smooth += (now - *smooth) * ease;
                }
            }
            craft.model = s.model;
            craft.place = s.place;
            craft.ground = s.ground;
            craft.last = origin;
            craft.tick = tick;
            craft.over = over;
            craft.seen = true;
            let v = craft.velocity;
            let speed = v.iter().map(|c| c * c).sum::<f64>().sqrt();
            let across = v[0].hypot(v[2]);
            let on_ground = over < ON_GROUND;
            let moving = speed > MOVING;
            if moving || !on_ground {
                craft.lit = true;
            }
            let (aim, burn) = match s.model.build {
                Build::Lander => {
                    let aim = if moving {
                        if v[1] > MOVING {
                            1.0
                        } else {
                            #[allow(clippy::cast_possible_truncation)]
                            let near = (1.0 - over / NEAR).clamp(0.0, 1.0) as f32;
                            LANDER_DESCENT + (1.0 - LANDER_DESCENT) * near
                        }
                    } else if on_ground {
                        0.0
                    } else {
                        LANDER_HOVER
                    };
                    (aim, 0.0)
                }
                Build::Jet => {
                    if on_ground && across >= ROLL_SPEED {
                        craft.rolled = Some(tick);
                    }
                    let after = craft
                        .rolled
                        .is_some_and(|t| f64::from(tick - t) / STEPS_PER_SECOND < BURN_AFTER);
                    if !craft.lit {
                        (0.0, 0.0)
                    } else if after {
                        (1.0, 1.0)
                    } else if on_ground || speed < 5.0 {
                        (JET_IDLE, 0.0)
                    } else {
                        (JET_CRUISE, 0.0)
                    }
                }
            };
            let follow = |now: f32, aim: f32| -> f32 {
                let seconds = if aim > now {
                    RISE_SECONDS
                } else {
                    FALL_SECONDS
                };
                #[allow(clippy::cast_possible_truncation)]
                let k = (1.0 - (-(steps / STEPS_PER_SECOND) / seconds).exp()) as f32;
                let next = now + (aim - now) * k;
                if aim == 0.0 && next < 0.02 { 0.0 } else { next }
            };
            craft.level = follow(craft.level, aim);
            craft.burner = follow(craft.burner, burn);
            // Smoke and dust, near the player.
            let near = (origin[0] - player[0]).hypot(origin[2] - player[2]) < SPAWN_FAR * M;
            if craft.level > 0.05 && near {
                let craft = *craft;
                self.spawn(s.who, &craft, tick);
            }
        }
        self.craft.retain(|_, c| c.seen);
        let burning = self.craft.values().filter(|c| c.level > 0.0).count();
        self.burning_steps += u64::from(burning > 0);
        self.most_burning = self.most_burning.max(burning);
        let age = |then: i32| f64::from(tick - then) / STEPS_PER_SECOND;
        self.puffs.retain(|p| age(p.tick) < p.look.shape().seconds);
        self.rings.retain(|r| age(r.1) < 1.0);
        let excess = self.puffs.len().saturating_sub(MAX_PUFFS);
        self.puffs.drain(..excess);
        let excess = self.rings.len().saturating_sub(MAX_RINGS);
        self.rings.drain(..excess);
    }

    /// One burning craft's smoke and dust at `tick`.
    fn spawn(&mut self, who: Who, craft: &Craft, tick: i32) {
        let number = who.number();
        #[allow(clippy::cast_sign_loss)]
        let draw = |k: u32| unit(tick as u32, number, k);
        let smoke = !self.space && self.tune.smoke > 0.0;
        let every = |base: i32, scale: f32| -> i32 {
            #[allow(clippy::cast_possible_truncation)]
            let e = (f64::from(base) / f64::from(scale.max(0.25))).round() as i32;
            e.max(2)
        };
        let nozzles = craft.model.nozzles;
        let world = |at: [f32; 3]| craft.place.apply(at.map(|c| f64::from(c) * M));
        let way = |n: &Nozzle| -> [f64; 3] {
            let a = world(n.at);
            let b = world([n.at[0] + n.out[0], n.at[1] + n.out[1], n.at[2] + n.out[2]]);
            std::array::from_fn(|i| (b[i] - a[i]) / M)
        };
        match craft.model.build {
            Build::Lander => {
                let grow = if smoke {
                    ground_grow(craft.over, craft.level, self.tune.ground)
                } else {
                    0.0
                };
                if smoke && tick.rem_euclid(every(EXHAUST_EVERY, self.tune.smoke)) == 0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let k = (draw(1) * nozzles.len() as f64) as usize % nozzles.len();
                    let nozzle = &nozzles[k];
                    let out = way(nozzle);
                    let length = f64::from(lander_length(nozzle, craft.level, self.tune))
                        .min((craft.over + LANDER_PAST_GROUND).max(0.0) * M);
                    let start = world(nozzle.at);
                    let at = std::array::from_fn(|i| start[i] + out[i] * length * 0.8);
                    let speed = 22.0 * M * f64::from(craft.level);
                    self.puffs.push(Puff {
                        at,
                        velocity: std::array::from_fn(|i| {
                            out[i] * speed + (draw(2 + i as u32) - 0.5) * 6.0 * M
                        }),
                        tick,
                        look: Look::Exhaust(nozzle.radius, grow),
                    });
                }
                // Near the ground, a grey smoke thrown out along it from the
                // nozzles: a chance each few ticks, by how grown the smoke is.
                if grow > 0.0 && tick.rem_euclid(BILLOW_EVERY) == 0 && draw(20) < f64::from(grow) {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let k = (draw(21) * nozzles.len() as f64) as usize % nozzles.len();
                    let nozzle = &nozzles[k];
                    let from = world(nozzle.at);
                    let centre = centre_of(craft);
                    let mut way = [from[0] - centre[0], from[2] - centre[2]];
                    let reach = way[0].hypot(way[1]);
                    if reach < 1.0 {
                        let turn = draw(22) * std::f64::consts::TAU;
                        way = [turn.cos(), turn.sin()];
                    } else {
                        way = [way[0] / reach, way[1] / reach];
                    }
                    let speed = (16.0 + 14.0 * draw(23)) * M;
                    self.puffs.push(Puff {
                        at: [from[0], craft.ground + 3.0 * M, from[2]],
                        velocity: [way[0] * speed, 0.0, way[1] * speed],
                        tick,
                        look: Look::Billow(grow),
                    });
                }
                if craft.over < WASH_REACH && self.tune.dust > 0.0 {
                    #[allow(clippy::cast_possible_truncation)]
                    let strength =
                        ((1.0 - craft.over / WASH_REACH) as f32 * craft.level * self.tune.dust)
                            .min(2.0);
                    let centre = centre_of(craft);
                    let ground = [centre[0], craft.ground, centre[2]];
                    if tick.rem_euclid(every(WASH_EVERY, self.tune.dust)) == 0 {
                        let turn = draw(7) * std::f64::consts::TAU;
                        let (s, c) = turn.sin_cos();
                        let from = 12.0 * M;
                        let speed = (12.0 + 26.0 * f64::from(strength)) * M;
                        self.puffs.push(Puff {
                            at: [
                                ground[0] + c * from,
                                ground[1] + 1.5 * M,
                                ground[2] + s * from,
                            ],
                            velocity: [c * speed, 0.0, s * speed],
                            tick,
                            look: Look::Wash(strength),
                        });
                    }
                    if tick.rem_euclid(RING_EVERY) == 0 && strength > 0.2 {
                        self.rings.push((ground, tick, strength));
                    }
                }
            }
            Build::Jet => {
                if smoke
                    && craft.level > JET_IDLE
                    && tick.rem_euclid(every(TRAIL_EVERY, self.tune.smoke)) == 0
                {
                    let k = usize::try_from(tick / TRAIL_EVERY).unwrap_or(0) % nozzles.len();
                    let nozzle = &nozzles[k];
                    let out = way(nozzle);
                    let start = world(nozzle.at);
                    let back = f64::from(nozzle.radius) * 2.0 * M;
                    self.puffs.push(Puff {
                        at: std::array::from_fn(|i| start[i] + out[i] * back),
                        velocity: [0.0; 3],
                        tick,
                        look: Look::Trail(nozzle.radius),
                    });
                }
            }
        }
    }

    /// **The plumes about `eye`** at `now` (ticks): the one-billboard puffs
    /// (to lead the pass), then the flames and rings; in the ground's colour
    /// `soil`, the smoke carried along `wind` (a unit vector or zero).
    #[must_use]
    pub fn plumes(
        &self,
        eye: [f64; 3],
        now: f64,
        soil: [u8; 3],
        wind: [f32; 2],
    ) -> (Vec<Plume>, Vec<Plume>) {
        if !self.on {
            return (Vec::new(), Vec::new());
        }
        #[allow(clippy::cast_possible_truncation)]
        let about = |at: [f64; 3]| std::array::from_fn(|i| (at[i] - eye[i]) as f32);
        let mut single = Vec::with_capacity(self.puffs.len());
        for puff in &self.puffs {
            let age = (now - f64::from(puff.tick)) / STEPS_PER_SECOND;
            let shape = puff.look.shape();
            let share = age / shape.seconds;
            if !(0.0..1.0).contains(&share) {
                continue;
            }
            let thrown = shape.drag * (1.0 - (-age / shape.drag).exp());
            let at = [
                puff.at[0] + puff.velocity[0] * thrown + f64::from(wind[0]) * 1.5 * M * age,
                puff.at[1] + puff.velocity[1] * thrown + shape.rise * age,
                puff.at[2] + puff.velocity[2] * thrown + f64::from(wind[1]) * 1.5 * M * age,
            ];
            let across = shape.across.0 + (shape.across.1 - shape.across.0) * share.sqrt();
            let rise = (share / 0.15).min(1.0);
            let cover = shape.cover * rise * (1.0 - share) * (1.0 - share);
            let colour = if shape.soil {
                soil.map(|c| {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let lighter = (f32::from(c) * 1.1 + 12.0).min(255.0) as u8;
                    lighter
                })
            } else {
                shape.grey
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            single.push(Plume {
                base: about(at),
                width: across as f32,
                height: (cover * 1_000.0) as f32,
                kind: PlumeKind::Puff(colour),
                seed: puff.tick as u32,
            });
        }
        let mut full = Vec::new();
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        for &(at, tick, strength) in &self.rings {
            full.push(Plume {
                base: about(at),
                width: (90.0 + 70.0 * f64::from(strength.min(1.0))) as f32 * 100.0,
                height: 0.0,
                kind: PlumeKind::Shock(soil),
                seed: tick as u32,
            });
        }
        for (who, craft) in &self.craft {
            if craft.level <= 0.0 {
                continue;
            }
            let origin = craft.place.apply([0.0; 3]);
            let far = (origin[0] - eye[0]).hypot(origin[2] - eye[2]) > DRAW_FAR * M;
            if far {
                continue;
            }
            for (k, nozzle) in (0u32..).zip(craft.model.nozzles) {
                let start = craft.place.apply(nozzle.at.map(|c| f64::from(c) * M));
                let tip = craft.place.apply(std::array::from_fn(|i| {
                    f64::from(nozzle.at[i] + nozzle.out[i]) * M
                }));
                let out: [f64; 3] = std::array::from_fn(|i| (tip[i] - start[i]) / M);
                let flies = out.map(|c| -c);
                let (bearing, climb) = crate::debris::bearing_climb(flies);
                let seed = who.number().rotate_left(8) ^ k;
                let (length, thick) = match craft.model.build {
                    Build::Lander => {
                        #[allow(clippy::cast_possible_truncation)]
                        let room = ((craft.over + LANDER_PAST_GROUND).max(0.5) * M) as f32;
                        (
                            lander_length(nozzle, craft.level, self.tune).min(room),
                            nozzle.radius * 100.0 * (0.55 + 0.45 * craft.level),
                        )
                    }
                    Build::Jet => {
                        let length = JET_LENGTH + (BURNER_LENGTH - JET_LENGTH) * craft.burner;
                        (
                            nozzle.radius * 100.0 * length * craft.level * self.tune.flame,
                            nozzle.radius
                                * 100.0
                                * (0.7 + 0.3 * craft.level)
                                * (1.0 + 0.25 * craft.burner),
                        )
                    }
                };
                if length < 10.0 {
                    continue;
                }
                full.push(Plume {
                    base: about(start),
                    width: length,
                    height: thick,
                    kind: PlumeKind::Streak { bearing, climb },
                    seed,
                });
                // The afterburner's hot core, within the flame.
                if craft.burner > 0.05 {
                    full.push(Plume {
                        base: about(start),
                        width: length * 0.55,
                        height: thick * 0.5 * craft.burner,
                        kind: PlumeKind::Streak { bearing, climb },
                        seed: seed ^ 0x00B0_0000,
                    });
                }
            }
        }
        (single, full)
    }

    /// **The light under each lander** at `now` (ticks): one a ship, near
    /// the ground under it, flickering, as strong as its engines burn.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn lights(&self, now: i32, falloff: bool) -> Vec<PointLight> {
        if !self.on || self.tune.light <= 0.0 {
            return Vec::new();
        }
        let seconds = f64::from(now) / STEPS_PER_SECOND;
        self.craft
            .iter()
            .filter(|(_, c)| {
                c.model.build == Build::Lander && c.level > 0.05 && c.over < LIGHT_HIGH
            })
            .map(|(who, c)| {
                let centre = centre_of(c);
                let flicker = crate::debris::erratic(who.number() ^ 0x11E7, seconds);
                let near = (1.0 - c.over / LIGHT_HIGH).clamp(0.0, 1.0) as f32;
                let strength =
                    c.level * (0.4 + 0.6 * near) * (0.8 + 0.2 * flicker) * self.tune.light;
                PointLight {
                    position: Vec3::new(
                        centre[0] as f32,
                        (c.ground + LIGHT_UP * M) as f32,
                        centre[2] as f32,
                    ),
                    radius: LIGHT_REACH * 100.0,
                    colour: LIGHT_COLOUR.map(|v| v * strength),
                    falloff,
                }
            })
            .collect()
    }

    /// How many puffs and rings are held, and the craft burning.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn held(&self) -> (usize, usize, usize) {
        (
            self.puffs.len(),
            self.rings.len(),
            self.craft.values().filter(|c| c.level > 0.0).count(),
        )
    }
}

/// **How grown a lander's smoke is** near the ground (0 as first flown, 1 in
/// full, more with a `ground` above 1): `over` metres up, its engines at
/// `level`; a smooth step from [`GROUND_FULL`] to [`GROUND_FADE`].
#[must_use]
pub fn ground_grow(over: f64, level: f32, ground: f32) -> f32 {
    let t = ((GROUND_FADE - over) / (GROUND_FADE - GROUND_FULL)).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation)]
    let step = (t * t * (3.0 - 2.0 * t)) as f32;
    step * level.min(1.0) * ground
}

/// A lander's flame length at `level`, world units, before the ground.
fn lander_length(nozzle: &Nozzle, level: f32, tune: Tune) -> f32 {
    nozzle.radius * 100.0 * LANDER_LENGTH * level * tune.flame
}

/// The middle of a craft's nozzles, world units.
fn centre_of(craft: &Craft) -> [f64; 3] {
    let nozzles = craft.model.nozzles;
    #[allow(clippy::cast_precision_loss)]
    let count = nozzles.len().max(1) as f64;
    let mut sum = [0.0; 3];
    for n in nozzles {
        let p = craft.place.apply(n.at.map(|c| f64::from(c) * M));
        for i in 0..3 {
            sum[i] += p[i];
        }
    }
    sum.map(|s| s / count)
}

/// **A chassis's frame placed as `body_point` places it**: the rigid
/// transform whose columns are where the body's axes go, given its
/// `body_point` of the origin and of each axis's unit point (world units).
#[must_use]
pub fn frame_of(body_point: impl Fn([f32; 3]) -> [f64; 3]) -> Rigid {
    let o = body_point([0.0; 3]);
    let x = body_point([1.0, 0.0, 0.0]);
    let y = body_point([0.0, 1.0, 0.0]);
    let z = body_point([0.0, 0.0, 1.0]);
    Rigid {
        rows: std::array::from_fn(|r| [x[r] - o[r], y[r] - o[r], z[r] - o[r], o[r]]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship() -> &'static Model {
        model_named("V_BDROPE", Frame::Node).unwrap()
    }

    fn at(y_m: f64) -> Rigid {
        let mut r = Rigid::IDENTITY;
        r.rows[1][3] = y_m * M;
        r
    }

    /// Flies a lander down from 60 m to the ground at 10 m a second, then
    /// holds it there, observing each tick; answers the flames drawn at
    /// 20 m, the lights then, and the flames two seconds after it settled.
    fn land(fx: &mut EngineFx) -> (usize, usize, usize, usize) {
        let mut tick = 0;
        let mut at20 = (0, 0);
        let mut y = 60.0;
        while y > 0.0 {
            let seen = [Seen {
                who: Who::Task(0),
                model: ship(),
                place: at(y),
                ground: 0.0,
            }];
            fx.observe(&seen, &[], [0.0; 3], tick);
            if (y - 20.0).abs() < 0.03 {
                let (_, full) = fx.plumes(
                    [0.0, 5_000.0, -20_000.0],
                    f64::from(tick),
                    [120; 3],
                    [0.0; 2],
                );
                at20 = (
                    full.iter()
                        .filter(|p| matches!(p.kind, PlumeKind::Streak { .. }))
                        .count(),
                    fx.lights(tick, true).len(),
                );
            }
            y -= 10.0 / STEPS_PER_SECOND;
            tick += 1;
        }
        let mut puffs = 0;
        for _ in 0..(2.5 * STEPS_PER_SECOND) as i32 {
            let seen = [Seen {
                who: Who::Task(0),
                model: ship(),
                place: at(0.0),
                ground: 0.0,
            }];
            fx.observe(&seen, &[], [0.0; 3], tick);
            puffs = puffs.max(fx.held().0);
            tick += 1;
        }
        let (_, full) = fx.plumes(
            [0.0, 5_000.0, -20_000.0],
            f64::from(tick),
            [120; 3],
            [0.0; 2],
        );
        let settled = full
            .iter()
            .filter(|p| matches!(p.kind, PlumeKind::Streak { .. }))
            .count();
        (at20.0, at20.1, settled, puffs)
    }

    /// **The effect spawns for a landing craft with the lever on, and not
    /// with it off or under Classic** (the brief's one test): a V_BDROPE
    /// coming down burns a flame at each of its four nozzles and lights the
    /// ground at 20 m, throws smoke and dust, and two seconds after it
    /// settles its engines have died; with the lever `off` or under Classic's
    /// look nothing is drawn or lit.
    #[test]
    fn a_landing_dropship_burns_only_under_enhanced_with_the_lever_on() {
        let mut fx = EngineFx::new(true, false, vec![Some(ship())]);
        let (flames, lights, settled, puffs) = land(&mut fx);
        assert_eq!(flames, 4, "a flame at each nozzle at 20 m");
        assert_eq!(lights, 1, "one light a ship");
        assert_eq!(settled, 0, "died down after it settled");
        assert!(puffs > 20, "smoke and dust thrown: {puffs}");
        // Off: the lever's word, or Classic's look, gives a flight with none.
        assert!(lever_off(Some(" OFF ")));
        assert!(!lever_off(Some("on")) && !lever_off(None));
        let classic = mercs_campaign::ruleset::Presentation::CLASSIC;
        assert!(!chosen(&classic));
        let mut off = EngineFx::new(false, false, vec![Some(ship())]);
        let (flames, lights, settled, puffs) = land(&mut off);
        assert_eq!((flames, lights, settled, puffs), (0, 0, 0, 0));
    }

    /// **A lander's smoke grows near the ground and is exactly the flown
    /// smoke above [`GROUND_FADE`]** (the owner, 2026-12-08: more smoke "when
    /// they're closer to the ground or just starting to take off"): a ship
    /// lifting at 1 m a second from `over` metres, three seconds, puffs held.
    #[test]
    fn a_landers_smoke_grows_near_the_ground_and_fades_to_the_flown_amount() {
        let held = |over: f64, ground: f32| -> Vec<Puff> {
            let mut fx = EngineFx::new(true, false, vec![Some(ship())]);
            fx.tune.ground = ground;
            for tick in 0..(3.0 * STEPS_PER_SECOND) as i32 {
                let y = over + f64::from(tick) / STEPS_PER_SECOND;
                let seen = [Seen {
                    who: Who::Task(0),
                    model: ship(),
                    place: at(y),
                    ground: 0.0,
                }];
                fx.observe(&seen, &[], [0.0; 3], tick);
            }
            fx.puffs
        };
        let billows = |p: &[Puff]| {
            p.iter()
                .filter(|p| matches!(p.look, Look::Billow(_)))
                .count()
        };
        let grown = |p: &[Puff]| {
            p.iter()
                .any(|p| matches!(p.look, Look::Exhaust(_, g) if g > 0.5))
        };
        let (low, low0, low2) = (held(1.0, 1.0), held(1.0, 0.0), held(1.0, 2.0));
        assert!(billows(&low) > 20 && grown(&low), "smoke at the ground");
        assert_eq!(billows(&low0), 0, "ground=0: none of it");
        assert!(
            low0.iter()
                .all(|p| matches!(p.look, Look::Exhaust(_, g) if g == 0.0)
                    || matches!(p.look, Look::Wash(_))),
            "ground=0: the flown puffs"
        );
        assert!(
            billows(&low2) > billows(&low),
            "twice the value, more smoke"
        );
        let mid = held(GROUND_FULL + 0.5 * (GROUND_FADE - GROUND_FULL), 1.0);
        assert!(
            billows(&mid) > 0 && billows(&mid) < billows(&low),
            "halfway up, less"
        );
        assert_eq!(
            held(GROUND_FADE + 1.0, 1.0),
            held(GROUND_FADE + 1.0, 0.0),
            "above the fade height: exactly the flown smoke"
        );
        assert_eq!(Tune::parse(Some("ground=2")).ground, 2.0);
        assert_eq!(Tune::parse(None).ground, 1.0);
    }

    /// The tuning lever's words.
    #[test]
    fn the_tune_lever_scales_each_part() {
        assert_eq!(Tune::parse(None), Tune::default());
        let t = Tune::parse(Some("flame=1.5, smoke=0,dust=9,what=2,light=x"));
        assert_eq!((t.flame, t.smoke, t.dust, t.light), (1.5, 0.0, 4.0, 1.0));
    }

    /// **A fighter on the runway**: no flame parked; idling as it taxis;
    /// the afterburner through its roll and after it leaves the ground, then
    /// cruising.
    #[test]
    fn a_fighter_lights_and_burns_through_its_take_off() {
        let model = model_named("S_1STING", Frame::Node).unwrap();
        let mut fx = EngineFx::new(true, false, vec![Some(model)]);
        let mut tick = 0;
        let mut x = 0.0;
        let mut y = 0.0;
        let mut step = |fx: &mut EngineFx, speed: f64, climb: f64, tick: &mut i32| {
            x += speed * M / STEPS_PER_SECOND;
            y += climb * M / STEPS_PER_SECOND;
            let mut r = Rigid::IDENTITY;
            r.rows[0][3] = x;
            r.rows[1][3] = y;
            fx.observe(
                &[Seen {
                    who: Who::Task(0),
                    model,
                    place: r,
                    ground: 0.0,
                }],
                &[],
                [x, y, 0.0],
                *tick,
            );
            *tick += 1;
        };
        let state = |fx: &EngineFx| {
            let c = fx.craft[&Who::Task(0)];
            (c.level, c.burner)
        };
        for _ in 0..181 {
            step(&mut fx, 0.0, 0.0, &mut tick);
        }
        assert_eq!(state(&fx), (0.0, 0.0), "parked: off");
        for _ in 0..362 {
            step(&mut fx, 7.0, 0.0, &mut tick);
        }
        let (level, burner) = state(&fx);
        assert!(
            (level - JET_IDLE).abs() < 0.02 && burner < 0.02,
            "taxiing: idle"
        );
        for _ in 0..362 {
            step(&mut fx, 50.0, 0.0, &mut tick);
        }
        assert!(state(&fx).1 > 0.95, "the roll: afterburner");
        for _ in 0..362 {
            step(&mut fx, 80.0, 10.0, &mut tick);
        }
        assert!(state(&fx).1 > 0.95, "climbing out: afterburner");
        for _ in 0..(STEPS_PER_SECOND * (BURN_AFTER + 2.0)) as i32 {
            step(&mut fx, 80.0, 10.0, &mut tick);
        }
        let (level, burner) = state(&fx);
        assert!(
            burner < 0.02 && (level - JET_CRUISE).abs() < 0.02,
            "cruising"
        );
    }

    /// **Every model's nozzles are sane**: unit ways, a radius, and no model
    /// named twice.
    #[test]
    fn the_engine_table_is_well_formed() {
        let mut names = std::collections::HashSet::new();
        for model in MODELS {
            assert!(!model.nozzles.is_empty());
            for n in model.nozzles {
                let len = n.out.iter().map(|c| c * c).sum::<f32>().sqrt();
                assert!((len - 1.0).abs() < 1e-4 && n.radius > 0.0);
            }
            for name in model.names {
                assert!(names.insert(*name), "{name} twice");
            }
        }
    }

    /// **Each of the eight fighters a hired aerotech pilot flies has
    /// engines** (ADR 0322), under the chassis the session seats him on.
    #[test]
    fn every_hired_fighter_has_nozzles() {
        for (name, stem) in mercs_campaign::hired_aerotech::FIGHTERS {
            let model = model_named(stem, Frame::Chassis);
            assert!(model.is_some_and(|m| m.build == Build::Jet), "{name}");
        }
    }

    /// **And each nozzle stands on the back of him**: looked at from behind,
    /// what is drawn at that place faces back and is no more than a metre
    /// from it, and the two are as far out on either side.
    #[test]
    #[ignore = "needs original MW2.PRJ (MERCS_PRJ)"]
    fn every_hired_fighters_nozzles_stand_on_his_back() {
        use mercs_assets::chassis_model::{NEAREST_DETAIL_LEVEL, geometry};
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        for (name, stem) in mercs_campaign::hired_aerotech::FIGHTERS {
            let drawn = geometry(&bytes, stem, NEAREST_DETAIL_LEVEL);
            let nozzles = model_named(stem, Frame::Chassis).unwrap().nozzles;
            assert!((nozzles[0].at[0] + nozzles[1].at[0]).abs() < 0.01, "{name}");
            for nozzle in nozzles {
                let [x, y, z] = nozzle.at.map(|c| c * 100.0);
                // The triangle met first, going forward at the nozzle's place.
                let met = drawn
                    .triangles
                    .iter()
                    .filter_map(|[a, b, c]| {
                        let u = [b.x - a.x, b.y - a.y, b.z - a.z];
                        let v = [c.x - a.x, c.y - a.y, c.z - a.z];
                        let across = u[0] * v[1] - u[1] * v[0];
                        let (px, py) = (x - a.x, y - a.y);
                        let s = (px * v[1] - py * v[0]) / across;
                        let t = (u[0] * py - u[1] * px) / across;
                        (across.abs() > 1.0 && s >= 0.0 && t >= 0.0 && s + t <= 1.0)
                            .then(|| (a.z + s * u[2] + t * v[2], across))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((face, across)) = met else {
                    panic!("{name}: nothing is drawn at {:?}", nozzle.at);
                };
                println!(
                    "{name}: {:?}, the plate at {:.2} m",
                    nozzle.at,
                    face / 100.0
                );
                assert!((face - z).abs() < 100.0, "{name}: {face} for {z}");
                assert!(across < 0.0, "{name}: the plate faces back");
            }
        }
    }

    /// **A craft handed over as dead stops at once, for good** (item 26's
    /// latch): a lander hovering 100 m up burns and lights; on the step it is
    /// first handed over as dead it draws no flame and no light and throws
    /// nothing more, and seen again after (a wreck a caller still places)
    /// it stays out. The control: another craft hovering beside it burns on.
    #[test]
    fn a_dead_craft_stops_burning_on_its_step_and_stays_out() {
        let mut fx = EngineFx::new(true, false, vec![Some(ship()), Some(ship())]);
        // The first 100 m up; the other 200 m up (too high to light the
        // ground) and 300 m along.
        let seen = |who: usize| {
            let mut place = at(if who == 0 { 100.0 } else { 200.0 });
            if who == 1 {
                place.rows[0][3] = 300.0 * M;
            }
            Seen {
                who: Who::Task(who),
                model: ship(),
                place,
                ground: 0.0,
            }
        };
        let streaks = |fx: &EngineFx, tick: i32| {
            let (_, full) = fx.plumes(
                [0.0, 5_000.0, -20_000.0],
                f64::from(tick),
                [120; 3],
                [0.0; 2],
            );
            full.iter()
                .filter(|p| matches!(p.kind, PlumeKind::Streak { .. }))
                .count()
        };
        let mut tick = 0;
        for _ in 0..181 {
            fx.observe(&[seen(0), seen(1)], &[], [0.0; 3], tick);
            tick += 1;
        }
        assert_eq!(streaks(&fx, tick), 8, "both hovering: four flames each");
        assert_eq!(
            fx.lights(tick, true).len(),
            1,
            "the lower one lights the ground"
        );
        // Dead, and still handed over as seen on the same step and after.
        fx.observe(&[seen(0), seen(1)], &[Who::Task(0)], [0.0; 3], tick);
        assert!(fx.state_of(Who::Task(0)).is_none(), "let go on its step");
        assert_eq!(streaks(&fx, tick), 4, "only the other's flames");
        assert_eq!(fx.lights(tick, true).len(), 0, "its light out");
        let death = tick;
        for _ in 0..181 {
            tick += 1;
            fx.observe(&[seen(0), seen(1)], &[], [0.0; 3], tick);
            assert!(fx.state_of(Who::Task(0)).is_none(), "latched");
        }
        assert_eq!(streaks(&fx, tick), 4);
        let later: Vec<&Puff> = fx.puffs.iter().filter(|p| p.tick > death).collect();
        assert!(!later.is_empty(), "the other still smokes");
        assert!(
            later.iter().all(|p| p.at[0] > 150.0 * M),
            "no new smoke from the dead one"
        );
        assert!(fx.state_of(Who::Task(1)).is_some_and(|(l, _, _)| l > 0.0));
    }

    /// **Rebel Evac's DropShip burns only while it is drawn** (item 26, the
    /// tester's report on `mcc4scn1`; `mcc7scn1` places the same craft):
    /// `MCC4ARE4` #1 waits 63 m up, unseen (G12), for 72,800 ticks, then
    /// lifts to 1,946 m and hangs there. Its engines burn nothing while the
    /// hold hides it; they burn once it is drawn and climbing (the control:
    /// the instrument sees them); and from the step its object is destroyed
    /// (as a hit that takes its last hit point, the task then stopping where
    /// it was) there is no flame, no light and no new smoke of it, for good.
    /// Before the fix the wreck's place burned at the hover's level for the
    /// rest of the mission.
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    #[allow(clippy::cast_possible_truncation)]
    fn rebel_evacs_dropship_burns_only_while_it_is_drawn() {
        use mercs_app::runner::Simulation;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        for scene in ["mcc4scn1", "mcc7scn1"] {
            let Some(crate::MissionBuild { mut client, .. }) = crate::build_mission(
                &bytes,
                &path,
                &[scene.to_owned()],
                None,
                None,
                crate::audio::SoundHost::null(&bytes),
            ) else {
                panic!("{scene} should build")
            };
            assert!(
                client.engine_fx.on(),
                "{scene}: the engines drawn (Enhanced)"
            );
            let index = client
                .world
                .path_tasks
                .iter()
                .position(|t| t.resource.eq_ignore_ascii_case("MCC4ARE4") && t.key == 1)
                .expect("the DropShip's task");
            let who = Who::Task(index);
            let idle = mercs_app::input::ActionState::default();
            let burning = |client: &crate::Client| {
                client
                    .engine_fx
                    .state_of(who)
                    .is_some_and(|(level, _, _)| level > 0.0)
            };
            // An eye 200 m east of where the ship waits, well within the
            // flames' reach.
            let streaks = |client: &crate::Client| {
                let (_, full) = client.engine_fx.plumes(
                    [-71_000.0, 6_300.0, -82_100.0],
                    f64::from(client.sim.runtime.tick),
                    [120; 3],
                    [0.0; 2],
                );
                full.iter()
                    .filter(|p| matches!(p.kind, PlumeKind::Streak { .. }))
                    .count()
            };
            // The wait: held unseen, no flame.
            for _ in 0..2_000 {
                Simulation::step(&mut client, &idle);
            }
            assert!(
                !burning(&client),
                "{scene}: no flame while the hold hides it"
            );
            assert_eq!(streaks(&client), 0, "{scene}: no streak while held");
            // The lift: drawn and burning (the control).
            while client.sim.runtime.tick < 74_000 {
                Simulation::step(&mut client, &idle);
            }
            assert!(
                mercs_app::held_craft::moving(&client.sim.runtime.path_tasks[index]),
                "{scene}: lifting by tick 74,000"
            );
            assert!(burning(&client), "{scene}: its engines burn as it lifts");
            assert_eq!(
                streaks(&client),
                9,
                "{scene}: a flame at each of its nine bells"
            );
            let lights = |client: &crate::Client| {
                client.engine_fx.lights(client.sim.runtime.tick, true).len()
            };
            assert_eq!(lights(&client), 1, "{scene}: it lights the ground under it");
            // The kill.
            let handles = client.sim.runtime.path_tasks[index].hidden_by.clone();
            let piece = (0..client.sim.runtime.scenery_statics.len())
                .find(|&i| {
                    client.sim.runtime.scenery_statics[i]
                        .is_some_and(|link| handles.contains(&link.handle))
                })
                .expect("the DropShip's static");
            assert!(client.sim.runtime.destroy_static_for_review(piece));
            Simulation::step(&mut client, &idle);
            assert!(!burning(&client), "{scene}: no flame from the step it died");
            assert_eq!(
                streaks(&client),
                0,
                "{scene}: no streak from the step it died"
            );
            assert_eq!(
                lights(&client),
                0,
                "{scene}: no light from the step it died"
            );
            let puffs = client.engine_fx.held().0;
            for _ in 0..(30.0 * STEPS_PER_SECOND) as i32 {
                Simulation::step(&mut client, &idle);
                assert!(!burning(&client), "{scene}: none after it died either");
            }
            assert_eq!(streaks(&client), 0, "{scene}: none 30 s on");
            assert_eq!(
                client.engine_fx.held().0,
                0,
                "{scene}: its smoke ({puffs} puffs at the death) gone, none new"
            );
        }
    }

    /// `frame_of` rebuilds a heading's turn and a placement's move.
    #[test]
    fn a_chassis_frame_is_rebuilt_from_body_points() {
        let (s, c) = 30f64.to_radians().sin_cos();
        let body = |p: [f32; 3]| {
            let p = p.map(f64::from);
            [
                10.0 + p[0] * c + p[2] * s,
                20.0 + p[1],
                30.0 - p[0] * s + p[2] * c,
            ]
        };
        let r = frame_of(body);
        let q = r.apply([1.0, 2.0, 3.0]);
        let want = body([1.0, 2.0, 3.0]);
        for i in 0..3 {
            assert!((q[i] - want[i]).abs() < 1e-9);
        }
    }
}
