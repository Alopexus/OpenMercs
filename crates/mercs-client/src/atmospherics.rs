//! **Enhanced's atmospherics** (the four touches' change 4; the owner,
//! 2026-11-01): dust, smoke and weather in the world, on the plume pass
//! the debris and the map's plumes draw on (`plumes.wgsl`), so their cost
//! is the billboards' fill and nothing more. Built in the owner's order,
//! each slice flown on its own: footfalls and jets first, then damage smoke,
//! then weather by biome.
//!
//! **Footfalls**: each foot the planted walk sets down (`RULE` 83's
//! Planted, [`crate::mech_gait::Gaits::take_footholds`]) kicks a low puff
//! and skirt of dust in the ground's own colour (the floor image's mean, as
//! the debris's), larger for a heavier Mech and a running one; none in the
//! water, where the wading's splash stands, and none past [`FAR`] from the
//! player.
//!
//! **Jets**: a Mech whose jets fire ([`mercs_sim::mech::MechState::jets_firing`])
//! leaves a trail of exhaust smoke behind it ([`EXHAUST_SECONDS`] a puff,
//! rising and spreading as it thins); within [`WASH_REACH`] of the ground
//! the jets kick dust up under it; lifting off blows a ring of dust out
//! along the ground, and coming down blows another and kicks up dust. **Each
//! leg's jet burns a directed flame** (the owner, after his flight of
//! 2026-11-02: "directed thruster jet plumes out the back of the mech while
//! active"), from two nozzles on the back of its torso, turning and tilting
//! with the torso as it is drawn ([`Marks::nozzles`]; the owner: "connect
//! them to the back of the torso and have them stay with it as it
//! rotates"), down and back ([`THRUSTER_WAY`]). A hovercraft has
//! them low under its stern, pointing back ([`HULL_WAY`]). And under Enhanced the
//! original's jet card at each leg's fire origin, effect `0x19`, is left
//! undrawn ([`Atmospherics::hides`], the owner: "disable the original's
//! jump jet smoke cards in enhanced mode").
//!
//! **Damage smoke**: a living Mech's section whose structure is hit, or
//! whose armour is under [`SMOKE_ARMOUR`] of its own, trails grey smoke from
//! where it stands on the model (the middle of the parts its tag names,
//! [`section_marks`]), thicker the worse it is; a lost section trails
//! darker, heavier smoke from its stump on what remains (the joint on the
//! section it hung from, [`Hurt::out`]) and, now and then at random, throws
//! a burst of sparks out of it, away from the body (the owner, after his
//! flight of 2026-11-02: the smoke "a little bit less thick", the sparks
//! pointed "in a direction that makes sense", from "remaining geometry of
//! the mech", much less often and "somewhat random").
//! A wreck's own fire and smoke are the debris's. **An overheating Mech
//! vents a pale haze** from its centre torso's top, from [`VENT_FROM`] heat
//! and fullest at the overheat threshold. **All of it rides the Mech as it
//! is drawn**: each point is carried by its part's pose and the Mech's
//! placement, its pitch included ([`Placing`]), so a smoking torso twists
//! with the torso and a Mech fallen on losing a leg smokes and sparks where
//! it lies (the owner, 2026-11-02).
//!
//! **Weather by biome** ([`Weather`], from the map's dressing biome and
//! whether its light is a night's): specks in the air round the eye, each
//! placed by the clock and its number alone and held in the world (a box
//! [`Specks::side`] across about the eye, wrapped, so they drift with the
//! wind and not with the camera, and thin out towards its edge): blowing
//! sand low over a desert and finer dust above it, falling snow on ice, ash
//! falling and embers rising on burnt forest, a few pale motes on grass and
//! rock; and **at night, banks of low mist** in the ground's hollows round
//! the eye ([`MIST_CELL`]), none on a desert. A map with no biome has none,
//! and nor does a mission in space, whose dressing biome may be ice
//! ([`weather_of`]). [`WEATHER_LEVER`] names a biome for a review.
//!
//! **Presentation only**: read from the simulation's state after each step,
//! nothing written back, every puff placed by the clock and its tick, so
//! nothing simulated moves. Enhanced only ([`chosen`]): Classic draws the
//! original's world. Every size here is chosen by eye, not measured.

use std::collections::HashMap;

use mercs_assets::chassis_model::ChassisModel;
use mercs_dressing::biome::Biome;
use mercs_render::device::{Plume, PlumeKind};

use crate::dressing::splinters::unit;
use crate::mech_gait::Walker;
use mercs_sim::projectiles::{LEFT_LEG, RIGHT_LEG};

/// `MERCS_ATMOSPHERICS=off` leaves them all out; a list of `footfalls`,
/// `jets`, `damage`, `heat` and `weather` leaves those out.
pub const LEVER: &str = "MERCS_ATMOSPHERICS";

/// `MERCS_WEATHER=<biome>[,night]` (`desert`, `ice`, `grassland`, `rock`,
/// `burnt`) gives the flight that biome's weather whatever the map's, for a
/// review; `none` gives none.
pub const WEATHER_LEVER: &str = "MERCS_WEATHER";

/// Simulation ticks a second.
const STEPS_PER_SECOND: f64 = 181.0;
/// Nothing is kicked up further than this from the player, world units:
/// 600 m, where a footfall's dust is a few pixels.
pub const FAR: f64 = 60_000.0;
/// How long a kick of dust and a ring are held: the plume shader's dust
/// lives 2.6 s (`DUST_LIFE`, longer for a wide one) and its ring 0.9 s.
const KICK_SECONDS: f64 = 4.0;
const RING_SECONDS: f64 = 1.0;
/// The most of each held; the oldest go first.
const MAX_KICKS: usize = 96;
const MAX_RINGS: usize = 24;
const MAX_PUFFS: usize = 768;

/// **A footfall's dust**: across, world units, as a Mech of this many tons
/// sets a foot down walking, and how much more running adds; its column's
/// height a share of that.
const FOOT_WIDTH: (f32, f32) = (120.0, 2.4);
const FOOT_RUN: f32 = 0.6;
const FOOT_HEIGHT: f32 = 0.3;

/// **The jets**: within this of the ground (world units, 15 m) they kick
/// dust up under the Mech, every [`WASH_EVERY`] ticks, the nearer the
/// wider.
pub const WASH_REACH: f32 = 1_500.0;
const WASH_EVERY: i32 = 9;
const WASH_WIDTH: (f32, f32) = (260.0, 4.0);
/// A Mech this far over the ground is in the air: the wading's measure.
pub const AIRBORNE: f32 = 150.0;
/// The ring blown out on lifting off and on coming down: across, by tons.
const LIFT_RING: (f32, f32) = (700.0, 9.0);
const LAND_RING: (f32, f32) = (600.0, 8.0);
/// A landing's dust, across by tons; its column a share of it.
const LAND_KICK: (f32, f32) = (300.0, 4.0);

/// **The exhaust**: a puff every [`EXHAUST_EVERY`] ticks while the jets
/// fire, at this height over the feet by tons (the jets sit in the legs
/// and the back), living [`EXHAUST_SECONDS`]; across from its start to its
/// end, rising so many units a second, at its thickest so many thousandths
/// of cover, in a pale grey.
const EXHAUST_EVERY: i32 = 3;
const EXHAUST_HEIGHT: (f32, f32) = (250.0, 4.0);
pub const EXHAUST_SECONDS: f64 = 2.2;
const EXHAUST_ACROSS: (f64, f64) = (140.0, 700.0);
const EXHAUST_RISE: f64 = 120.0;
const EXHAUST_COVER: f64 = 0.45;
const EXHAUST_GREY: [u8; 3] = [196, 192, 186];
/// How far the wind carries a puff of exhaust, units a second.
const EXHAUST_DRIFT: f64 = 90.0;

/// **A jet's flame** (`PlumeKind::Streak`, a brand's flame): this long and
/// this thick at its nozzle, world units, by tons, white-yellow at the
/// nozzle cooling to orange-red at its tail.
const THRUSTER_LENGTH: (f32, f32) = (260.0, 3.0);
const THRUSTER_THICKNESS: (f32, f32) = (50.0, 0.6);
/// **Which way a flame points**, in the torso's own axes (`[ahead, up]`):
/// the way it "flies" is up and ahead, so the flame trails down and back
/// out of the torso's back.
pub const THRUSTER_WAY: [f32; 2] = [0.55, 1.0];
/// **The same on a hovercraft**, in its hull's axes: straight back. The
/// Pegasus has a single jet, whose push is under
/// its weight on `sig2scn1` (0.0148 against 0.0237 units a tick a tick): it
/// slides over the ground on it and never leaves it, so a flame pointed
/// down from under its hull would burn in the ground.
pub const HULL_WAY: [f32; 2] = [1.0, 0.0];
/// How far over its hull's foot a hovercraft's flames leave its stern where
/// the archive authors no place for them: half a flame's thickness.
const STERN_HEIGHT: f32 = 35.0;

/// **Damage smoke**: a section smokes once its structure is hit or its
/// armour is under this share of its own; a puff every [`SMOKE_EVERY`]
/// ticks, a lost section's every [`LOST_EVERY`]; each living
/// [`SMOKE_SECONDS`] (a lost section's [`LOST_SECONDS`]), in a mid grey (a
/// lost section's near black).
pub const SMOKE_ARMOUR: f32 = 0.25;
const SMOKE_EVERY: i32 = 8;
const LOST_EVERY: i32 = 6;
pub const SMOKE_SECONDS: f64 = 2.6;
pub const LOST_SECONDS: f64 = 2.8;
const SMOKE_GREY: [u8; 3] = [118, 116, 112];
const LOST_GREY: [u8; 3] = [52, 50, 48];
const SMOKE_RISE: f64 = 200.0;
const SMOKE_DRIFT: f64 = 140.0;
/// **A lost section's sparks**: a burst at random, once every
/// [`SPARK_MEAN_SECONDS`] on the mean, of a muzzle's hot orange sparks
/// (`PlumeKind::Gauss` with its height below zero, `plumes.wgsl`'s
/// `MUZZLE_SPARKS`) thrown out of the stump in a cone [`SPARK_CONE`] wide
/// about the way out from the body, as fast as [`SPARK_WIDTH`] gives,
/// falling; held [`SPARK_SECONDS`], their longest life.
/// [`SPARK_LEVER`]`=<seconds>` sets the mean apart.
pub const SPARK_MEAN_SECONDS: f64 = 2.5;
pub const SPARK_LEVER: &str = "MERCS_SPARK_EVERY";
const SPARK_CONE: f32 = 0.45;
const SPARK_WIDTH: f32 = 70.0;
const SPARK_SECONDS: f64 = 1.0;
const MAX_SPARKS: usize = 64;

/// **The heat's haze**: from this much heat, fullest at the overheat
/// threshold (`mercs_sim::heat::OVERHEAT_THRESHOLD`, 80); a puff every
/// [`VENT_EVERY`] ticks at its least, every 4 at its fullest, living
/// [`VENT_SECONDS`], a pale near white, thin.
pub const VENT_FROM: f32 = 60.0;
const VENT_EVERY: i32 = 12;
pub const VENT_SECONDS: f64 = 1.4;
const VENT_WHITE: [u8; 3] = [222, 222, 216];

/// **Steam off the water round a hot Mech cooling in it** (ADR 0218; the
/// owner, 2026-11-23: "steam rising from the water if a mech is cooling
/// it's heatsinks within the water"): puffs from the waterline round its
/// legs, more of them, thicker and wider the hotter it is and the more of
/// its heat the water takes (`mercs_sim::water_cooling`), from
/// [`STEAM_FROM`] heat to its fullest at the overheat threshold; one every
/// [`STEAM_EVERY`]'s first ticks at its least and its second at its
/// fullest, living [`STEAM_SECONDS`] and more, white. Presentation only:
/// it changes no heat.
///
/// **The owner's pick (2026-11-25)**: from [`STEAM_FROM`] heat, thick
/// [`STEAM_THICK`], high 1; drawn unless `MERCS_WATER_STEAM=off`, and
/// `from=<heat>,thick=<n>,high=<n>,own=<n>,ring=<n>,sparse=<n>` moves where it starts
/// and scales how thick it is and how high it rises. A player's own Mech's is
/// [`STEAM_OWN`] as thick (`own=`) and starts [`STEAM_RING`] as far out
/// (`ring=`; his words: "The steam shouldn't be visible inside
/// the cockpit, but beyond the canopy it should be visible. perhaps make it
/// thinner from your own mech."); a puff nearer the eye than the plumes'
/// `NEAR_FADE` is not drawn at all. **His pick of the seat's rows (2026-11-25,
/// row 4)**: his own at 0.7, its ring at 3; at 0.45 and 1, as first built,
/// none of it was drawn from the cockpit.
pub const STEAM_LEVER: &str = "MERCS_WATER_STEAM";
pub const STEAM_FROM: f32 = 40.0;
const STEAM_EVERY: (f32, f32) = (7.0, 2.5);
const STEAM_SECONDS: f64 = 2.6;
/// How thick the steam is: the owner's pick of his rows (0.5, 1 and 2).
pub const STEAM_THICK: f32 = 0.75;
/// A player's own Mech's steam against another's.
pub const STEAM_OWN: f32 = 0.7;
/// How far out from a player's own Mech its steam starts, against
/// another's: from the seat a puff nearer the eye than the plumes'
/// `NEAR_FADE` is not drawn, and the ring round another Mech's legs lies
/// under the pilot's own eye.
pub const STEAM_RING: f32 = 3.0;
/// **A player's own Mech's steam in fewer, thicker puffs**: one puff in
/// this many, each this many times the cover. From the seat his own steam
/// is a veil over the view with no shape of its own, and what it costs is
/// the pixels its puffs cover (the GTX 960: 5.0 ms a frame at its fullest
/// with one in one, 2.1 with one in two, 1.7 with one in three). **The
/// owner's pick (2026-11-25)**: one in two.
pub const STEAM_SPARSE: f32 = 2.0;
const STEAM_WHITE: [u8; 3] = [246, 248, 248];

/// [`STEAM_LEVER`]'s numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteamTune {
    pub from: f32,
    pub thick: f32,
    pub high: f32,
    /// The player's own Mech's against another's ([`STEAM_OWN`]).
    pub own: f32,
    /// The player's own Mech's ring against another's ([`STEAM_RING`]).
    pub ring: f32,
    /// The player's own Mech's puffs: one in this many ([`STEAM_SPARSE`]).
    pub sparse: f32,
}

impl SteamTune {
    /// From the lever's word: `off`, no steam (`thick` 0); unset or `on`,
    /// the numbers above; a name it does not know or a number it cannot
    /// read is left as it was.
    #[must_use]
    pub fn parse(word: Option<&str>) -> Self {
        let mut tune = Self {
            from: STEAM_FROM,
            thick: STEAM_THICK,
            high: 1.0,
            own: STEAM_OWN,
            ring: STEAM_RING,
            sparse: STEAM_SPARSE,
        };
        let word = word.unwrap_or_default().trim();
        if word.eq_ignore_ascii_case("off") {
            tune.thick = 0.0;
            return tune;
        }
        for entry in word.split(',') {
            let Some((name, number)) = entry.split_once('=') else {
                continue;
            };
            let Some(number) = number
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0)
            else {
                continue;
            };
            match name.trim() {
                "from" => tune.from = number,
                "thick" => tune.thick = number,
                "high" => tune.high = number,
                "own" => tune.own = number,
                "ring" => tune.ring = number,
                "sparse" => tune.sparse = number.clamp(1.0, 8.0),
                _ => {}
            }
        }
        tune
    }
}

/// **An instrument for timing the steam** (`MERCS_WATER_STEAM_STRESS=<share>`,
/// 0 to 1): every Mech stood in water steams at that share whatever its heat
/// and its cooling, so a run that cannot make a Mech hot (the GTX 960's
/// census) draws the steam at its fullest. Unset, or with the steam off,
/// the heat decides.
pub const STEAM_STRESS_LEVER: &str = "MERCS_WATER_STEAM_STRESS";

/// [`STEAM_STRESS_LEVER`]'s share, read once.
#[must_use]
pub fn steam_stress() -> Option<f32> {
    static STRESS: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *STRESS.get_or_init(|| stress_of(std::env::var(STEAM_STRESS_LEVER).ok().as_deref()))
}

/// [`STEAM_STRESS_LEVER`]'s word as a share: a number, held to 0 to 1.
fn stress_of(word: Option<&str>) -> Option<f32> {
    word.and_then(|word| word.trim().parse::<f32>().ok())
        .filter(|share| share.is_finite())
        .map(|share| share.clamp(0.0, 1.0))
}

/// The run's steam, read once.
#[must_use]
pub fn steam_tune() -> SteamTune {
    static TUNE: std::sync::OnceLock<SteamTune> = std::sync::OnceLock::new();
    *TUNE.get_or_init(|| SteamTune::parse(std::env::var(STEAM_LEVER).ok().as_deref()))
}

/// **How much a Mech steams**, 0 to 1: how far its heat is from
/// `tune.from` toward the overheat threshold, times the share of its
/// cooling the water gives it against the most it can
/// (`mercs_sim::water_cooling::MOST`, at 2 m deep).
#[must_use]
pub fn steam_share(heat: f32, cooling: f32, tune: &SteamTune) -> f32 {
    if tune.thick <= 0.0 {
        return 0.0;
    }
    let full = mercs_sim::heat::OVERHEAT_THRESHOLD;
    let hot = ((heat - tune.from) / (full - tune.from).max(1.0)).clamp(0.0, 1.0);
    hot * (cooling / mercs_sim::water_cooling::MOST).clamp(0.0, 1.0)
}

/// **The skate's sparks and light** (ADR 0122, round four's item 4; the
/// owner, 2026-11-02, of the skate: "All we're lacking now is the occasional
/// sparks and lighting from the feet during the skate"): while the walk
/// drags a Mech's planted feet along the ground (`GaitFrame::skating`), each
/// dragged sole throws a burst of hot sparks now and then (a muzzle's,
/// `PlumeKind::Gauss` with its height below zero), none below
/// [`SCRAPE_FROM`] units a second, up to [`SCRAPE_RATE`] a second at
/// [`SCRAPE_FULL`] and faster; back along the drag and up, in a cone
/// [`SCRAPE_CONE`] wide, faster and larger the faster the drag
/// ([`SCRAPE_WIDTH`]). One flickering warm light between the soles while
/// they scrape, brighter for a moment at each burst; the nearest
/// [`SCRAPE_LIGHTS`] skating Mechs lit. None in the water.
/// `MERCS_SKATE_SPARKS=off` leaves them out (the control).
pub const SKATE_LEVER: &str = "MERCS_SKATE_SPARKS";
const SCRAPE_FROM: f64 = 400.0;
const SCRAPE_FULL: f64 = 2_800.0;
const SCRAPE_RATE: f64 = 5.0;
const SCRAPE_WIDTH: (f32, f32) = (55.0, 65.0);
const SCRAPE_CONE: f32 = 0.5;
/// The burst's way: back along the drag and this much up.
const SCRAPE_RISE: f64 = 0.6;
const MAX_SCRAPES: usize = 64;
const SCRAPE_LIGHTS: usize = 2;
/// The light: so far, so strong at its steadiest, warm, a burst's flash
/// this much more for [`SCRAPE_FLASH_SECONDS`]; this high over the soles.
const SCRAPE_LIGHT_REACH: f32 = 1_400.0;
const SCRAPE_LIGHT: f32 = 0.9;
const SCRAPE_FLASH: f32 = 1.4;
const SCRAPE_FLASH_SECONDS: f64 = 0.12;
const SCRAPE_WARM: [f32; 3] = [1.0, 0.6, 0.26];
const SCRAPE_LIGHT_HIGH: f64 = 60.0;

/// Whether [`SKATE_LEVER`] leaves the skate's sparks out.
fn skate_sparks_off() -> bool {
    std::env::var(SKATE_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **A Mech skating**, as its walk drew it at the last frame: each dragged
/// sole's middle (world units), and its speed across the ground (units a
/// second, x and z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skate {
    pub soles: [Option<[f64; 3]>; 2],
    pub velocity: [f64; 2],
}

impl Skate {
    /// How hard it scrapes, 0 to 1: nothing below [`SCRAPE_FROM`], fullest
    /// from [`SCRAPE_FULL`].
    fn share(&self) -> f64 {
        let speed = self.velocity[0].hypot(self.velocity[1]);
        ((speed - SCRAPE_FROM) / (SCRAPE_FULL - SCRAPE_FROM)).clamp(0.0, 1.0)
    }

    /// The way its sparks are thrown: back along the drag and up.
    fn way(&self) -> [f64; 3] {
        let speed = self.velocity[0].hypot(self.velocity[1]).max(1e-9);
        let back = [
            -self.velocity[0] / speed,
            SCRAPE_RISE,
            -self.velocity[1] / speed,
        ];
        let length = (back[0] * back[0] + back[1] * back[1] + back[2] * back[2]).sqrt();
        back.map(|c| c / length)
    }
}

/// **A burst of sparks off a dragged sole**: where, which way, when, how
/// wide (the shader's speed and size), and whose.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scrape {
    at: [f64; 3],
    way: [f64; 3],
    tick: i32,
    width: f32,
    who: Walker,
}

/// Whether Enhanced's atmospherics are drawn: not under Classic's look,
/// nor with [`LEVER`] at `off`.
#[must_use]
pub fn chosen(presentation: &mercs_campaign::ruleset::Presentation) -> bool {
    !crate::dressing::classic_look(presentation)
        && !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// Which kinds [`LEVER`] leaves out.
fn left_out(kind: &str) -> bool {
    std::env::var(LEVER).is_ok_and(|v| {
        v.split(',')
            .any(|part| part.trim().eq_ignore_ascii_case(kind))
    })
}

/// A kick of dust: the ground it rises from, the tick, across and high.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Kick {
    at: [f64; 3],
    tick: i32,
    width: f32,
    height: f32,
}

/// A ring of dust blown out along the ground: where, when, how far.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ring {
    at: [f64; 3],
    tick: i32,
    width: f32,
}

/// One puff of smoke: where it left the Mech, when, and what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Puff {
    at: [f64; 3],
    tick: i32,
    look: Look,
}

/// **What a puff of smoke is**, which decides how it lives ([`Look::shape`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    /// The jets' exhaust.
    Exhaust,
    /// A damaged section's smoke, by how bad, 0 to 1.
    Damage(f32),
    /// A lost section's.
    Lost,
    /// An overheating Mech's haze, by how far over, 0 to 1.
    Vent(f32),
    /// Steam off the water round a cooling Mech, by how much, 0 to 1; and
    /// whether it is the player's own Mech's.
    Steam(f32, bool),
}

/// **How a puff lives**: seconds; across at its start and its end; risen
/// so many units a second; its cover at its thickest; its colour; carried
/// by the wind so many units a second.
struct Shape {
    seconds: f64,
    across: (f64, f64),
    rise: f64,
    cover: f64,
    colour: [u8; 3],
    drift: f64,
}

impl Look {
    fn shape(self) -> Shape {
        match self {
            Look::Exhaust => Shape {
                seconds: EXHAUST_SECONDS,
                across: EXHAUST_ACROSS,
                rise: EXHAUST_RISE,
                cover: EXHAUST_COVER,
                colour: EXHAUST_GREY,
                drift: EXHAUST_DRIFT,
            },
            Look::Damage(share) => Shape {
                seconds: SMOKE_SECONDS,
                across: (100.0, 360.0 + 320.0 * f64::from(share)),
                rise: SMOKE_RISE,
                cover: 0.1 + 0.17 * f64::from(share),
                colour: SMOKE_GREY,
                drift: SMOKE_DRIFT,
            },
            Look::Lost => Shape {
                seconds: LOST_SECONDS,
                across: (120.0, 600.0),
                rise: SMOKE_RISE * 1.15,
                cover: 0.34,
                colour: LOST_GREY,
                drift: SMOKE_DRIFT,
            },
            Look::Vent(share) => Shape {
                seconds: VENT_SECONDS,
                across: (160.0, 520.0),
                rise: SMOKE_RISE * 1.6,
                cover: 0.1 + 0.15 * f64::from(share),
                colour: VENT_WHITE,
                drift: SMOKE_DRIFT * 1.2,
            },
            Look::Steam(share, own) => {
                let tune = steam_tune();
                let share = f64::from(share);
                let own = if own {
                    f64::from(tune.own) * f64::from(tune.sparse)
                } else {
                    1.0
                };
                Shape {
                    seconds: STEAM_SECONDS * (0.7 + 0.5 * share) * f64::from(tune.high).sqrt(),
                    across: (200.0, 650.0 + 550.0 * share),
                    rise: SMOKE_RISE * 1.5 * f64::from(tune.high),
                    cover: ((0.16 + 0.28 * share) * f64::from(tune.thick) * own).min(0.7),
                    colour: STEAM_WHITE,
                    drift: SMOKE_DRIFT * 1.5,
                }
            }
        }
    }
}

/// **A damaged section as a step leaves it**: where it is (world units),
/// how bad, 0 to 1 ([`hurt_share`]), and whether it is lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hurt {
    pub at: [f64; 3],
    pub share: f32,
    pub lost: bool,
    /// **A lost section's way out of its stump**, a unit vector: `at` is
    /// then the stump, on the section it hung from ([`stump`]), and its
    /// sparks are thrown this way; `None` for a section still there.
    pub out: Option<[f64; 3]>,
}

/// **The section each hangs from**, by the simulation's index (head, the
/// left, centre and right torsos, the arms, the legs): the head, the side
/// torsos and the legs from the centre torso, each arm from its own side
/// torso.
pub const HUNG_FROM: [usize; 8] = [2, 2, 2, 2, 1, 3, 2, 2];
/// How far from the middle of the section a lost one hung from towards its
/// own middle its stump is: about the joint, on what remains.
pub const STUMP_SHARE: f32 = 0.45;

/// **Where lost section `s`'s stump is** as `at` places the Mech's parts,
/// and the way out of it (towards where the section was, a unit vector),
/// from `marks`; `None` where either section has no parts.
#[must_use]
pub fn stump(marks: &Marks, s: usize, at: Placing<'_>) -> Option<([f64; 3], [f64; 3])> {
    let lost = marks.section(s, at)?;
    let from = marks.section(*HUNG_FROM.get(s)?, at)?;
    let way: [f64; 3] = std::array::from_fn(|k| lost[k] - from[k]);
    let length = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
    (length > 1.0).then(|| {
        (
            std::array::from_fn(|k| from[k] + way[k] * f64::from(STUMP_SHARE)),
            way.map(|c| c / length),
        )
    })
}

/// **How badly a section smokes**, from its armour's and its structure's
/// shares of its own: `None` while its structure is whole and its armour
/// over [`SMOKE_ARMOUR`]; from 0.4 as its structure is first hit to 1 as it
/// goes; below that, armour thinning to nothing, up to 0.4.
#[must_use]
pub fn hurt_share(armour: f32, internal: f32) -> Option<f32> {
    if internal < 1.0 {
        Some(0.4 + 0.6 * (1.0 - internal.clamp(0.0, 1.0)))
    } else if armour < SMOKE_ARMOUR {
        Some(0.4 * (1.0 - armour.max(0.0) / SMOKE_ARMOUR))
    } else {
        None
    }
}

/// **How far over the haze's start a Mech's heat is**, 0 to 1: nothing at
/// [`VENT_FROM`], fullest at the overheat threshold.
#[must_use]
pub fn vent_share(heat: f32) -> f32 {
    let full = mercs_sim::heat::OVERHEAT_THRESHOLD;
    ((heat - VENT_FROM) / (full - VENT_FROM)).clamp(0.0, 1.0)
}

/// **One part of a section**: the part (its index in the model), the
/// middle of its faces in the model's axes, and its corners' count, its
/// weight in the section's middle.
pub type Piece = (usize, [f32; 3], f32);

/// **Where a chassis's sections are on its model**, part by part, so a
/// Mech's pose and placement carry them as they carry its faces (the
/// owner, 2026-11-02: the smoke and sparks stayed where a fallen Mech had
/// stood): each of the eight sections' parts, the haze's point on the
/// torso's upper part (the one that twists) over its top, and the jets'
/// two nozzles on that part's back, a third of its width apart either side
/// and under half its height (the owner: "connect them to the back of the
/// torso and have them stay with it as it rotates"). **A body with
/// no parts tagged as legs** (a hovercraft, an Elemental) has an aerial or a
/// visor for its highest part, so its nozzles are where the archive authors
/// its legs' fire origins (the original's jet card stands there), carried by
/// its largest part; a hovercraft that authors none has them low on its
/// stern. The model's axes are
/// the world's about its origin: `+Y` up, facing `+Z`, `+X` the Mech's
/// left. No chassis has side-torso parts (their tag is the centre torso's,
/// as the doll's silhouette finds), so a side torso is a point on the
/// torso's upper part halfway from the centre torso's middle to its own
/// arm's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Marks {
    pub pieces: [Vec<Piece>; 8],
    pub vent: Option<(usize, [f32; 3])>,
    pub nozzles: Option<(usize, [[f32; 3]; 2])>,
    /// Whether it is a hovercraft, its nozzles under its stern.
    pub hull: bool,
}

impl Marks {
    /// The way the jets' flames point, in the axes of the part they are on.
    #[must_use]
    pub fn thrust(&self) -> [f32; 2] {
        if self.hull { HULL_WAY } else { THRUSTER_WAY }
    }
}

/// **Where a point of a part is drawn**, world units: the part's pose and
/// the Mech's placement, as the world draws its faces.
pub type Placing<'a> = &'a dyn Fn(usize, [f32; 3]) -> [f64; 3];

impl Marks {
    /// **Section `s`'s middle as `at` places it**: its parts' middles, each
    /// carried by its own part, weighted by their corners.
    #[must_use]
    pub fn section(&self, s: usize, at: Placing<'_>) -> Option<[f64; 3]> {
        let pieces = self.pieces.get(s)?;
        let total: f32 = pieces.iter().map(|p| p.2).sum();
        (total > 0.0).then(|| {
            let mut sum = [0.0f64; 3];
            for &(part, middle, weight) in pieces {
                let placed = at(part, middle);
                for k in 0..3 {
                    sum[k] += placed[k] * f64::from(weight);
                }
            }
            sum.map(|c| c / f64::from(total))
        })
    }
}

/// A section's middle at rest: its pieces' middles, weighted.
fn rest_middle(pieces: &[Piece]) -> Option<[f32; 3]> {
    let total: f32 = pieces.iter().map(|p| p.2).sum();
    (total > 0.0)
        .then(|| std::array::from_fn(|k| pieces.iter().map(|p| p.1[k] * p.2).sum::<f32>() / total))
}

/// [`Marks`] read from `chassis`'s `model`, by its tagged parts.
#[must_use]
pub fn section_marks(chassis: &str, model: &ChassisModel) -> Marks {
    let mut pieces: [Vec<Piece>; 8] = Default::default();
    // The centre torso's parts' bounds, for its upper part's back and top.
    let mut bounds: Vec<(usize, [f32; 3], [f32; 3])> = Vec::new();
    for (index, (part, section)) in model
        .part_nodes
        .iter()
        .zip(&model.part_sections)
        .enumerate()
    {
        let Some(section) = section.map(usize::from).filter(|s| *s < 8) else {
            continue;
        };
        let (mut sum, mut n) = ([0.0f64; 3], 0usize);
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in model.triangles.get(part.triangles.clone()).unwrap_or(&[]) {
            for v in t {
                for (k, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                    sum[k] += f64::from(c);
                    low[k] = low[k].min(c);
                    high[k] = high[k].max(c);
                }
                n += 1;
            }
        }
        if n == 0 {
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let middle = sum.map(|c| (c / n as f64) as f32);
        #[allow(clippy::cast_precision_loss)]
        pieces[section].push((index, middle, n as f32));
        if section == 2 {
            bounds.push((index, low, high));
        }
    }
    // The torso's upper part: the centre torso's part standing highest.
    let upper = bounds
        .iter()
        .copied()
        .max_by(|a, b| (a.1[1] + a.2[1]).total_cmp(&(b.1[1] + b.2[1])));
    let centre = rest_middle(&pieces[2]);
    // The side torsos (1, 3) beside their arms (4, 5), as the doll's: a
    // point on the torso's upper part.
    for (side, arm) in [(1, 4), (3, 5)] {
        if pieces[side].is_empty()
            && let (Some((part, ..)), Some(centre), Some(arm)) =
                (upper, centre, rest_middle(&pieces[arm]))
        {
            let point = [(centre[0] + arm[0]) * 0.5, centre[1], centre[2]];
            pieces[side].push((part, point, 1.0));
        }
    }
    let vent = upper.map(|(part, low, high)| {
        (
            part,
            [(low[0] + high[0]) * 0.5, high[1], (low[2] + high[2]) * 0.5],
        )
    });
    let hull = mercs_sim::hover_strafe::is_hover_chassis(chassis);
    // The body: the centre torso's part of the most corners.
    let largest = pieces[2].iter().max_by(|a, b| a.2.total_cmp(&b.2));
    let body = largest.and_then(|(part, ..)| bounds.iter().find(|b| b.0 == *part));
    let legless = pieces[LEFT_LEG].is_empty() && pieces[RIGHT_LEG].is_empty();
    let authored = body.filter(|_| legless).and_then(|&(part, ..)| {
        let [left, right] = [LEFT_LEG, RIGHT_LEG].map(|leg| model.fire_origins[leg]);
        Some((part, [left?, right?]))
    });
    let on_stern = body.filter(|_| hull).map(|&(part, low, high)| {
        let (middle, across) = ((low[0] + high[0]) * 0.5, (high[0] - low[0]) * 0.1);
        let at = |x: f32| [x, low[1] + STERN_HEIGHT, low[2]];
        (part, [at(middle - across), at(middle + across)])
    });
    let on_back = upper.map(|(part, low, high)| {
        let (middle, across) = ((low[0] + high[0]) * 0.5, (high[0] - low[0]) / 3.0);
        let y = low[1] + (high[1] - low[1]) * 0.45;
        (
            part,
            [[middle - across, y, low[2]], [middle + across, y, low[2]]],
        )
    });
    Marks {
        pieces,
        vent,
        nozzles: authored.or(on_stern).or(on_back),
        hull,
    }
}

/// **A flight's weather**: its map's biome, whether its light is a night's,
/// and whether its specks are drawn: not where the mission's own rain,
/// snow or ash falls ([`authored_fall`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weather {
    pub biome: Biome,
    pub night: bool,
    pub specks: bool,
}

/// **The weather of `scene`**, whose light is a night's or not and which is
/// in `space` or not: its dressing biome's, or what [`WEATHER_LEVER`]
/// names; `None` for a map with no biome, and **`None` in space** (the
/// owner, 2026-11-02: spa1, spa2 and spa3 snowed, their dressing biome being
/// ice; `space` is the space sky's own test, `sky_space::is_space`, low
/// gravity under a black sky). **Where the mission authors its own fall
/// the specks give way** (the owner, 2026-11-02: Enhanced's near-field pass
/// draws the mission's rain, snow and ash, `falls::modern`, and his choice
/// was that it alone be the weather there; the night's mist stays): a
/// second snow on three IVA maps, sand blowing through two MCC maps' ash and
/// motes in three WOL maps' rain are not drawn. A review's lever draws its
/// specks whatever the mission's fall, in space too.
#[must_use]
pub fn weather_of(scene: &str, night: bool, space: bool) -> Option<Weather> {
    match std::env::var(WEATHER_LEVER) {
        Ok(word) => weather_named(&word, night),
        Err(_) if space => None,
        Err(_) => mercs_dressing::biome::for_scene(scene).map(|biome| Weather {
            biome,
            night,
            specks: !authored_fall(scene),
        }),
    }
}

/// **Whether `scene`'s mission has its own rain, snow or ash**: the
/// weather table's fall at a rate above nothing (ADR 0047 decision 24, as
/// the near-field pass reads it).
#[must_use]
pub fn authored_fall(scene: &str) -> bool {
    mercs_texgen::weather::for_scene(scene)
        .is_some_and(|row| row.fall != mercs_texgen::weather::Fall::None && row.fall_rate > 0.0)
}

/// What a [`WEATHER_LEVER`] word says: a biome, and `night` after a comma
/// for a night whatever the map's light.
fn weather_named(word: &str, night: bool) -> Option<Weather> {
    let mut parts = word.split(',').map(|p| p.trim().to_ascii_lowercase());
    let name = parts.next()?;
    let night = night || parts.any(|p| p == "night");
    let biome = Biome::ALL
        .into_iter()
        .find(|b| b.name() == name || (name == "burnt" && *b == Biome::BurntForest))?;
    Some(Weather {
        biome,
        night,
        specks: true,
    })
}

/// **One kind of speck in the air** round the eye: how many; the box they
/// are held in, world units across; how fast they fall (less than zero
/// rises) and how fast the wind carries them, units a second; how far they
/// sway; across, least and most; their cover and colour; and, for sand, how
/// high a band over the ground they keep, from [`LOW_LIFT`] over it (`None`
/// the whole box).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Specks {
    pub count: u32,
    pub side: f64,
    pub fall: f64,
    pub drift: f64,
    pub sway: f64,
    pub across: (f32, f32),
    pub cover: f32,
    pub colour: [u8; 3],
    pub low: Option<f64>,
}

/// **Each biome's specks** (the owner's plan: blowing sand and dust on
/// desert, snow on ice, ash and embers on burnt forest), chosen by eye.
#[must_use]
pub fn specks_of(biome: Biome) -> &'static [Specks] {
    const SAND: Specks = Specks {
        count: 500,
        side: 2_400.0,
        fall: 0.0,
        drift: 700.0,
        sway: 60.0,
        across: (14.0, 26.0),
        cover: 0.5,
        colour: [214, 190, 150],
        low: Some(500.0),
    };
    const DUST: Specks = Specks {
        count: 200,
        side: 2_400.0,
        fall: 10.0,
        drift: 450.0,
        sway: 120.0,
        across: (40.0, 80.0),
        cover: 0.12,
        colour: [224, 204, 170],
        low: None,
    };
    const SNOW: Specks = Specks {
        count: 900,
        side: 2_400.0,
        fall: 120.0,
        drift: 180.0,
        sway: 40.0,
        across: (18.0, 32.0),
        cover: 0.9,
        colour: [240, 244, 250],
        low: None,
    };
    const ASH: Specks = Specks {
        count: 600,
        side: 2_400.0,
        fall: 40.0,
        drift: 120.0,
        sway: 50.0,
        across: (12.0, 22.0),
        cover: 0.7,
        colour: [70, 68, 66],
        low: None,
    };
    const EMBERS: Specks = Specks {
        count: 80,
        side: 2_400.0,
        fall: -60.0,
        drift: 150.0,
        sway: 70.0,
        across: (8.0, 14.0),
        cover: 1.0,
        colour: [255, 140, 50],
        low: None,
    };
    const MOTES: Specks = Specks {
        count: 200,
        side: 2_000.0,
        fall: 10.0,
        drift: 80.0,
        sway: 40.0,
        across: (6.0, 12.0),
        cover: 0.3,
        colour: [235, 230, 210],
        low: None,
    };
    match biome {
        Biome::Desert => &[SAND, DUST],
        Biome::Ice => &[SNOW],
        Biome::BurntForest => &[ASH, EMBERS],
        Biome::Grassland | Biome::Rock => &[MOTES],
    }
}

/// **The night's mist**: the ground about the eye in cells this wide, a
/// bank in [`MIST_SHARE`] of them out to [`MIST_REACH`], where its ground
/// lies in a hollow or on the flat: no higher than [`MIST_RISE`] over the
/// ground [`MIST_SPAN`] round it (not a roof, not a knoll) and no higher
/// than [`MIST_CLIMB`] over the ground under the eye (not up a
/// hill); each
/// bank [`MIST_PUFFS`] wide, thin puffs [`MIST_ACROSS`] across, low on the
/// ground and swaying slowly, in a pale grey-blue the night's light dims.
pub const MIST_CELL: f64 = 8_000.0;
/// **How far over the ground under the eye a low kind's band starts**:
/// 1 m. Self-test stills of the desert's sand on bet1 showed none of a band
/// from the ground to 3 m over it and some of one to 8 m, so the drawn
/// ground under the chase camera stood over the support's there; the band
/// is lifted rather than measured against the drawn ground.
pub const LOW_LIFT: f64 = 100.0;
const MIST_SHARE: f64 = 0.5;
const MIST_REACH: f64 = 25_000.0;
const MIST_SPAN: f64 = 6_000.0;
const MIST_RISE: f64 = 100.0;
const MIST_CLIMB: f64 = 1_500.0;
const MIST_PUFFS: u32 = 4;
const MIST_ACROSS: (f32, f32) = (2_500.0, 4_500.0);
const MIST_COVER: f32 = 0.22;
/// The most cells' floors held before they are asked again.
const MIST_FLOORS_HELD: usize = 4_096;
const MIST_GREY: [u8; 3] = [180, 186, 196];
const MIST_SWAY: f64 = 300.0;

/// `v` wrapped into `[-side / 2, side / 2)`.
fn wrap(v: f64, side: f64) -> f64 {
    v - side * (v / side + 0.5).floor()
}

/// **The specks of one kind at `seconds`**, about `eye`, `under_eye` the
/// ground's height under the eye (sand keeps low over it), `wind` the props' wind,
/// `salt` this kind's own numbers. Each speck's place is its number's in a
/// box held in the world, carried by the fall, the wind and its sway, and
/// wrapped into the box round the eye; it thins out towards the box's edge,
/// so nothing pops in as it wraps.
fn specks(
    kind: &Specks,
    eye: [f64; 3],
    under_eye: f64,
    seconds: f64,
    wind: [f32; 2],
    salt: u32,
) -> impl Iterator<Item = Plume> + '_ {
    let (side, half) = (kind.side, kind.side * 0.5);
    let wind = wind.map(f64::from);
    (0..kind.count).filter_map(move |n| {
        let r = |channel: u32| unit(salt, n, channel);
        let phase = r(3) * std::f64::consts::TAU;
        let sway = (seconds * 0.7 + phase).sin() * kind.sway;
        let x = r(0) * side + wind[0] * kind.drift * seconds + sway;
        let z = r(2) * side
            + wind[1] * kind.drift * seconds
            + (seconds * 0.6 + phase).cos() * kind.sway;
        let (dx, dz) = (wrap(x - eye[0], side), wrap(z - eye[2], side));
        let dy = match kind.low {
            Some(low) => {
                under_eye + LOW_LIFT + r(1) * low + (seconds * 2.3 + phase).sin() * 20.0 - eye[1]
            }
            None => wrap(r(1) * side - kind.fall * seconds - eye[1], side),
        };
        // Thinned by how near the box's edge it is: along the ground only
        // for a kind kept low over it, whose height is not the box's.
        let across_ground = (dx * dx + dz * dz).sqrt();
        let reach = if kind.low.is_some() {
            across_ground
        } else {
            across_ground.max(dy.abs())
        } / half;
        if reach >= 1.0 {
            return None;
        }
        let thin = 1.0 - reach.powi(4);
        #[allow(clippy::cast_possible_truncation)]
        let across = kind.across.0 + (kind.across.1 - kind.across.0) * r(4) as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(Plume {
            base: [dx as f32, dy as f32, dz as f32],
            width: across,
            height: (f64::from(kind.cover) * thin * 1_000.0) as f32,
            kind: PlumeKind::Puff(kind.colour),
            seed: salt ^ n,
        })
    })
}

/// **The night's mist about `eye`** at `seconds`: a bank in some of the
/// cells round it, where the ground (`ground(x, z)`) lies in a hollow or on
/// the flat ([`MIST_CELL`]), each cell's floor asked once and kept in
/// `floors`, swaying slowly.
fn mist(
    eye: [f64; 3],
    under_eye: f64,
    seconds: f64,
    ground: &dyn Fn(f64, f64) -> f64,
    floors: &mut HashMap<(i64, i64), Option<f64>>,
) -> Vec<Plume> {
    let mut out = Vec::new();
    #[allow(clippy::cast_possible_truncation)]
    let span = (MIST_REACH / MIST_CELL).ceil() as i64;
    #[allow(clippy::cast_possible_truncation)]
    let (cx, cz) = (
        (eye[0] / MIST_CELL).floor() as i64,
        (eye[2] / MIST_CELL).floor() as i64,
    );
    for i in -span..=span {
        for k in -span..=span {
            let (gx, gz) = (cx + i, cz + k);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let cell =
                (gx as u32).wrapping_mul(0x9E37_79B9) ^ (gz as u32).wrapping_mul(0x85EB_CA6B);
            let r = |channel: u32| unit(cell, 0x0315_7000, channel);
            if r(0) >= MIST_SHARE {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let (x, z) = (
                (gx as f64 + r(1)) * MIST_CELL,
                (gz as f64 + r(2)) * MIST_CELL,
            );
            if (x - eye[0]).hypot(z - eye[2]) > MIST_REACH {
                continue;
            }
            let floor = *floors.entry((gx, gz)).or_insert_with(|| {
                let floor = ground(x, z);
                let around = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                    .map(|(a, b)| ground(x + a * MIST_SPAN, z + b * MIST_SPAN));
                let mean = around.iter().sum::<f64>() / 4.0;
                (floor <= mean + MIST_RISE).then_some(floor)
            });
            let Some(floor) = floor.filter(|f| *f <= under_eye + MIST_CLIMB) else {
                continue;
            };
            for n in 0..MIST_PUFFS {
                let p = |channel: u32| unit(cell, n, channel);
                let phase = p(3) * std::f64::consts::TAU;
                let (bx, bz) = (
                    x + (p(0) - 0.5) * MIST_CELL * 0.6 + (seconds * 0.05 + phase).sin() * MIST_SWAY,
                    z + (p(1) - 0.5) * MIST_CELL * 0.6 + (seconds * 0.04 + phase).cos() * MIST_SWAY,
                );
                #[allow(clippy::cast_possible_truncation)]
                let across = MIST_ACROSS.0 + (MIST_ACROSS.1 - MIST_ACROSS.0) * p(2) as f32;
                #[allow(clippy::cast_possible_truncation)]
                out.push(Plume {
                    base: [
                        (bx - eye[0]) as f32,
                        (floor + f64::from(across) * 0.1 - eye[1]) as f32,
                        (bz - eye[2]) as f32,
                    ],
                    width: across,
                    height: MIST_COVER * 1_000.0,
                    kind: PlumeKind::Puff(MIST_GREY),
                    seed: cell ^ n,
                });
            }
        }
    }
    out
}

/// One Mech's jets as the last step left them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Jets {
    firing: bool,
    airborne: bool,
}

/// **One Mech as a step leaves it**, for [`Atmospherics::observe`].
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub who: Walker,
    /// The feet's place, and the ground under them.
    pub at: [f64; 3],
    pub ground: f64,
    pub tons: f32,
    /// How much of a run its gait is, 0 walking to 1 running.
    pub run: f32,
    pub firing: bool,
    /// Whether its feet are in the water (the wading's).
    pub wading: bool,
    /// The footholds its walk set down since the last step, each with the
    /// ground under it and whether it is in the water.
    pub footfalls: Vec<([f64; 3], f64, bool)>,
    /// Its damaged sections.
    pub hurt: Vec<Hurt>,
    /// Where its haze rises, and how far over its start its heat is
    /// ([`vent_share`]).
    pub vent: Option<([f64; 3], f32)>,
    /// Where the water stands round it (its place at the water's level)
    /// and how much it steams ([`steam_share`]), while it cools in it.
    pub steam: Option<([f64; 3], f32)>,
    /// Its jets' nozzles, on the back of its torso as it is drawn
    /// ([`Marks::nozzles`]), and the way their flames point (a unit vector,
    /// [`THRUSTER_WAY`] carried as the torso is).
    pub nozzles: [[f64; 3]; 2],
    pub thrust: [f64; 3],
    /// Whether they are under a hull ([`Marks::hull`]): its exhaust leaves
    /// from them, not from a Mech's height.
    pub hull: bool,
    /// Its feet dragged along the ground by its jets, if they are
    /// ([`Skate`]).
    pub skate: Option<Skate>,
}

/// One Mech's jets burning this step: their nozzles, their way and its tons.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Flame {
    who: Walker,
    nozzles: [[f64; 3]; 2],
    way: [f64; 3],
    tons: f32,
}

/// **The atmospherics of a flight**: whether they are drawn, and the
/// dust, rings, puffs and sparks held.
#[derive(Debug, Default)]
pub struct Atmospherics {
    on: bool,
    footfalls: bool,
    jets: bool,
    damage: bool,
    heat: bool,
    /// The flight's weather, where it has one and it is drawn.
    weather: Option<Weather>,
    /// Each mist cell's floor, where it holds a bank ([`mist`]), asked once.
    mist_floors: std::cell::RefCell<HashMap<(i64, i64), Option<f64>>>,
    kicks: Vec<Kick>,
    rings: Vec<Ring>,
    puffs: Vec<Puff>,
    /// Each burst of sparks: where, which way out, when.
    sparks: Vec<([f64; 3], [f64; 3], i32)>,
    /// Whether the skate's sparks and light are drawn (not under
    /// [`SKATE_LEVER`]`=off`), the bursts off the dragged soles held, and
    /// the skating Mechs lit this step: whose, between its soles, how hard.
    skating: bool,
    scrapes: Vec<Scrape>,
    scraping: Vec<(Walker, [f64; 3], f32)>,
    /// The bursts thrown and the steps a skate was lit this flight, for a
    /// self-test's line ([`Self::scraped`]).
    thrown: u64,
    lit_steps: u64,
    /// The jets burning at the last step, for their flames.
    flames: Vec<Flame>,
    states: HashMap<Walker, Jets>,
    /// Each chassis's [`Marks`], read once.
    marks: HashMap<String, std::rc::Rc<Marks>>,
}

impl Atmospherics {
    #[must_use]
    pub fn new(on: bool) -> Self {
        let kind = |name: &str| on && !left_out(name);
        let (footfalls, jets, damage, heat) = (
            kind("footfalls"),
            kind("jets"),
            kind("damage"),
            kind("heat"),
        );
        if on {
            let word = |on: bool| if on { "on" } else { "off" };
            println!(
                "atmospherics: footfalls {}, jets {}, damage smoke {}, heat haze {} ({LEVER}=off leaves them out)",
                word(footfalls),
                word(jets),
                word(damage),
                word(heat)
            );
        }
        let skating = on && !skate_sparks_off();
        if on {
            println!(
                "atmospherics: the skate's sparks and light {} ({SKATE_LEVER}=off leaves them out)",
                if skating { "on" } else { "off" }
            );
        }
        Self {
            on,
            footfalls,
            jets,
            damage,
            heat,
            skating,
            ..Self::default()
        }
    }

    /// **Whether effect `index`'s card is left undrawn** on the GPU world:
    /// the original's jump-jet card (`0x19`, at each leg's fire origin) while
    /// the jets' flames, exhaust and wash are drawn in its place.
    #[must_use]
    pub fn hides(&self, index: usize, gpu_world: bool) -> bool {
        #[allow(clippy::cast_sign_loss)]
        let jet_card = mercs_sim::audio::JUMP_JET_EFFECT as usize;
        gpu_world && self.on && self.jets && index == jet_card
    }

    /// **The flight's weather** ([`weather_of`]), drawn unless left out.
    pub fn set_weather(&mut self, weather: Option<Weather>) {
        self.weather = weather.filter(|_| self.on && !left_out("weather"));
        if self.on {
            match self.weather {
                Some(w) => println!(
                    "atmospherics: weather {}{}{} ({WEATHER_LEVER}=<biome>[,night] for another)",
                    w.biome.name(),
                    if w.night { " at night, its mist" } else { "" },
                    if w.specks {
                        ""
                    } else {
                        "; its specks give way to the mission's own fall"
                    }
                ),
                None => println!("atmospherics: no weather"),
            }
        }
    }

    /// `chassis`'s [`Marks`], read from `model` the first time.
    pub fn marks(&mut self, chassis: &str, model: &ChassisModel) -> std::rc::Rc<Marks> {
        std::rc::Rc::clone(
            self.marks
                .entry(chassis.to_ascii_lowercase())
                .or_insert_with(|| std::rc::Rc::new(section_marks(chassis, model))),
        )
    }

    /// **What a step left**: each Mech's footfalls, jets, damage and heat,
    /// at `tick`, the player's feet at `player`. Mechs not seen are let go.
    pub fn observe(&mut self, seen: &[Seen], player: [f64; 3], tick: i32) {
        if !self.on {
            return;
        }
        self.flames.clear();
        self.scraping.clear();
        for mech in seen {
            let near = (mech.at[0] - player[0]).hypot(mech.at[2] - player[2]) < FAR;
            if near {
                self.smoke(mech, tick);
            }
            if self.skating && near && !mech.wading {
                self.scrape(mech, tick);
            }
            if self.jets && near && mech.firing {
                self.flames.push(Flame {
                    who: mech.who,
                    nozzles: mech.nozzles,
                    way: mech.thrust,
                    tons: mech.tons,
                });
            }
            if self.footfalls && near {
                for &(at, ground, wading) in &mech.footfalls {
                    if wading {
                        continue;
                    }
                    let width = (FOOT_WIDTH.0 + FOOT_WIDTH.1 * mech.tons)
                        * (1.0 + FOOT_RUN * mech.run.clamp(0.0, 1.0));
                    self.kicks.push(Kick {
                        at: [at[0], ground, at[2]],
                        tick,
                        width,
                        height: width * FOOT_HEIGHT,
                    });
                }
            }
            let was = self.states.get(&mech.who).copied().unwrap_or_default();
            #[allow(clippy::cast_possible_truncation)]
            let over = (mech.at[1] - mech.ground) as f32;
            let now = Jets {
                firing: mech.firing,
                airborne: over > AIRBORNE,
            };
            self.states.insert(mech.who, now);
            if !self.jets || !near {
                continue;
            }
            let ground = [mech.at[0], mech.ground, mech.at[2]];
            let tons = mech.tons;
            if now.firing && !was.firing && !was.airborne && !mech.wading {
                self.rings.push(Ring {
                    at: ground,
                    tick,
                    width: LIFT_RING.0 + LIFT_RING.1 * tons,
                });
            }
            if was.airborne && !now.airborne && !mech.wading {
                self.rings.push(Ring {
                    at: ground,
                    tick,
                    width: LAND_RING.0 + LAND_RING.1 * tons,
                });
                let width = LAND_KICK.0 + LAND_KICK.1 * tons;
                self.kicks.push(Kick {
                    at: ground,
                    tick,
                    width,
                    height: width * FOOT_HEIGHT,
                });
            }
            if now.firing && over < WASH_REACH && !mech.wading && tick % WASH_EVERY == 0 {
                let width = (WASH_WIDTH.0 + WASH_WIDTH.1 * tons) * (1.0 - over / WASH_REACH);
                self.kicks.push(Kick {
                    at: ground,
                    tick,
                    width: width.max(0.0),
                    height: width.max(0.0) * FOOT_HEIGHT,
                });
            }
            if now.firing && tick % EXHAUST_EVERY == 0 {
                let rise = f64::from(EXHAUST_HEIGHT.0 + EXHAUST_HEIGHT.1 * tons);
                let [left, right] = mech.nozzles;
                self.puffs.push(Puff {
                    at: if mech.hull {
                        std::array::from_fn(|k| (left[k] + right[k]) * 0.5)
                    } else {
                        [mech.at[0], mech.at[1] + rise, mech.at[2]]
                    },
                    tick,
                    look: Look::Exhaust,
                });
            }
        }
        self.states
            .retain(|who, _| seen.iter().any(|mech| mech.who == *who));
        let age = |then: i32| f64::from(tick - then) / STEPS_PER_SECOND;
        self.kicks.retain(|k| age(k.tick) < KICK_SECONDS);
        self.rings.retain(|r| age(r.tick) < RING_SECONDS);
        self.puffs.retain(|p| age(p.tick) < p.look.shape().seconds);
        self.sparks
            .retain(|&(_, _, then)| age(then) < SPARK_SECONDS);
        self.scrapes.retain(|s| age(s.tick) < SPARK_SECONDS);
        trim(&mut self.kicks, MAX_KICKS);
        trim(&mut self.rings, MAX_RINGS);
        trim(&mut self.puffs, MAX_PUFFS);
        trim(&mut self.sparks, MAX_SPARKS);
        trim(&mut self.scrapes, MAX_SCRAPES);
        // The nearest few skating Mechs lit.
        let apart = |at: [f64; 3]| (at[0] - player[0]).hypot(at[2] - player[2]);
        self.scraping
            .sort_by(|a, b| apart(a.1).total_cmp(&apart(b.1)));
        self.scraping.truncate(SCRAPE_LIGHTS);
        self.lit_steps += u64::from(!self.scraping.is_empty());
    }

    /// The skate's bursts thrown and the steps it was lit, this flight.
    #[must_use]
    pub fn scraped(&self) -> (u64, u64) {
        (self.thrown, self.lit_steps)
    }

    /// **One skating Mech's sparks** at `tick` (ADR 0122): from each dragged
    /// sole a burst at random, more often the faster it is dragged; and its
    /// light's place and strength for the step.
    fn scrape(&mut self, mech: &Seen, tick: i32) {
        let Some(skate) = mech.skate else {
            return;
        };
        let share = skate.share();
        let soles: Vec<[f64; 3]> = skate.soles.iter().flatten().copied().collect();
        if share <= 0.0 || soles.is_empty() {
            return;
        }
        let way = skate.way();
        #[allow(clippy::cast_possible_truncation)]
        let width = SCRAPE_WIDTH.0 + SCRAPE_WIDTH.1 * share as f32;
        for (k, sole) in (0u32..).zip(skate.soles) {
            let Some(at) = sole else {
                continue;
            };
            #[allow(clippy::cast_sign_loss)]
            let draw = unit(tick as u32, number_of(mech.who) ^ (k + 1), 0x05CA_7000);
            if draw < SCRAPE_RATE * share / STEPS_PER_SECOND {
                self.scrapes.push(Scrape {
                    at,
                    way,
                    tick,
                    width,
                    who: mech.who,
                });
                self.thrown += 1;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let n = soles.len() as f64;
        let middle = std::array::from_fn(|i| soles.iter().map(|s| s[i]).sum::<f64>() / n);
        #[allow(clippy::cast_possible_truncation)]
        self.scraping.push((mech.who, middle, share as f32));
    }

    /// **The skate's lights** at `now` (ticks, ADR 0122): one between each
    /// lit skating Mech's dragged soles, flickering, brighter for a moment
    /// at each burst of sparks.
    #[must_use]
    pub fn lights(&self, now: i32, falloff: bool) -> Vec<mercs_render::raster::PointLight> {
        let seconds = f64::from(now) / STEPS_PER_SECOND;
        self.scraping
            .iter()
            .map(|&(who, at, share)| {
                let seed = number_of(who) ^ 0x05CA_7111;
                let flicker = crate::debris::erratic(seed, seconds);
                #[allow(clippy::cast_possible_truncation)]
                let flash = self
                    .scrapes
                    .iter()
                    .filter(|s| s.who == who)
                    .map(|s| f64::from(now - s.tick) / STEPS_PER_SECOND)
                    .filter(|&age| age >= 0.0)
                    .fold(0.0f64, |most, age| {
                        most.max(1.0 - age / SCRAPE_FLASH_SECONDS)
                    }) as f32;
                let strength = share * (SCRAPE_LIGHT * flicker * flicker + SCRAPE_FLASH * flash);
                #[allow(clippy::cast_possible_truncation)]
                mercs_render::raster::PointLight {
                    position: mercs_render::math::Vec3::new(
                        at[0] as f32,
                        (at[1] + SCRAPE_LIGHT_HIGH) as f32,
                        at[2] as f32,
                    ),
                    radius: SCRAPE_LIGHT_REACH,
                    colour: SCRAPE_WARM.map(|c| c * strength),
                    falloff,
                }
            })
            .collect()
    }

    /// **One Mech's damage smoke and heat haze** at `tick`: a puff from each
    /// damaged section on its own beat (staggered by section, so a Mech's
    /// smokes do not all leave together), a lost section's sparks, and the
    /// haze, more often the hotter it is.
    fn smoke(&mut self, mech: &Seen, tick: i32) {
        if self.damage {
            for (k, hurt) in (0i32..).zip(&mech.hurt) {
                let every = if hurt.lost { LOST_EVERY } else { SMOKE_EVERY };
                if (tick + k * 3).rem_euclid(every) == 0 {
                    self.puffs.push(Puff {
                        at: hurt.at,
                        tick,
                        look: if hurt.lost {
                            Look::Lost
                        } else {
                            Look::Damage(hurt.share)
                        },
                    });
                }
                // A burst at random, the Mech's and the section's own
                // numbers drawn afresh each tick.
                #[allow(clippy::cast_sign_loss)]
                let draw = unit(tick as u32, number_of(mech.who) ^ k as u32, 0x05BA_4000);
                if let Some(out) = hurt.out.filter(|_| draw < spark_chance()) {
                    self.sparks.push((hurt.at, out, tick));
                }
            }
        }
        if self.heat
            && let Some((at, share)) = mech.vent.filter(|(_, share)| *share > 0.0)
        {
            #[allow(clippy::cast_possible_truncation)]
            let every = (VENT_EVERY as f32 - 8.0 * share).round().max(4.0) as i32;
            if tick.rem_euclid(every) == 0 {
                self.puffs.push(Puff {
                    at,
                    tick,
                    look: Look::Vent(share),
                });
            }
        }
        // Steam off the water round its legs while it cools in it.
        if self.heat
            && let Some((at, share)) = mech.steam.filter(|(_, share)| *share > 0.0)
        {
            let tune = steam_tune();
            let sparse = if mech.who == Walker::Player {
                tune.sparse
            } else {
                1.0
            };
            #[allow(clippy::cast_possible_truncation)]
            let every = ((STEAM_EVERY.0 - (STEAM_EVERY.0 - STEAM_EVERY.1) * share)
                / tune.thick.clamp(0.25, 4.0)
                * sparse)
                .round()
                .max(2.0) as i32;
            if tick.rem_euclid(every) == 0 {
                // Somewhere round its legs: 1.5 m out for the lightest, 4 m
                // for an Atlas; the player's own by its ring.
                let ring = if mech.who == Walker::Player {
                    f64::from(tune.ring)
                } else {
                    1.0
                };
                #[allow(clippy::cast_sign_loss)]
                let (turn, out) = (
                    unit(tick as u32, number_of(mech.who), 0x57EA_4001) * std::f64::consts::TAU,
                    unit(tick as u32, number_of(mech.who), 0x57EA_4002).sqrt()
                        * (150.0 + 2.6 * f64::from(mech.tons))
                        * ring,
                );
                self.puffs.push(Puff {
                    at: [at[0] + out * turn.cos(), at[1], at[2] + out * turn.sin()],
                    tick,
                    look: Look::Steam(share, mech.who == Walker::Player),
                });
            }
        }
    }

    /// **The plumes about `eye`** at `now` (ticks): the night's mist under
    /// everything, the rings under the dust, the smoke over it, the
    /// weather's specks last; in the ground's colour `soil`, the smoke and
    /// the specks carried along `wind` (a unit vector or zero), `under_eye` the
    /// ground's height under the eye and `ground` the ground's under a place.
    #[must_use]
    pub fn plumes(
        &self,
        eye: [f64; 3],
        now: f64,
        soil: [u8; 3],
        wind: [f32; 2],
        under_eye: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Vec<Plume> {
        if !self.on {
            return Vec::new();
        }
        #[allow(clippy::cast_possible_truncation)]
        let about = |at: [f64; 3]| std::array::from_fn(|i| (at[i] - eye[i]) as f32);
        let seconds = now / STEPS_PER_SECOND;
        let mut out = Vec::with_capacity(self.rings.len() + self.kicks.len() + self.puffs.len());
        if let Some(weather) = self.weather
            && weather.night
            && weather.biome != Biome::Desert
        {
            let mut floors = self.mist_floors.borrow_mut();
            if floors.len() > MIST_FLOORS_HELD {
                floors.clear();
            }
            out.extend(mist(eye, under_eye, seconds, ground, &mut floors));
        }
        #[allow(clippy::cast_sign_loss)]
        for ring in &self.rings {
            out.push(Plume {
                base: about(ring.at),
                width: ring.width,
                height: 0.0,
                kind: PlumeKind::Shock(soil),
                seed: ring.tick as u32,
            });
        }
        #[allow(clippy::cast_sign_loss)]
        for kick in self.kicks.iter().filter(|k| k.width > 0.0) {
            out.push(Plume {
                base: about(kick.at),
                width: kick.width,
                height: kick.height,
                kind: PlumeKind::Dust(soil, 0),
                seed: kick.tick as u32,
            });
        }
        for puff in &self.puffs {
            let age = (now - f64::from(puff.tick)) / STEPS_PER_SECOND;
            let Some(mut plume) = smoke(puff, age) else {
                continue;
            };
            plume.base = about(plume_at(puff, age, wind));
            out.push(plume);
        }
        // A lost section's sparks: a muzzle's (a Gauss strike's height
        // below zero), thrown out of the stump.
        #[allow(clippy::cast_sign_loss)]
        for &(at, way, tick) in &self.sparks {
            let (bearing, climb) = crate::debris::bearing_climb(way);
            out.push(Plume {
                base: about(at),
                width: SPARK_WIDTH,
                height: -SPARK_CONE,
                kind: PlumeKind::Gauss {
                    bearing,
                    climb,
                    again: 0,
                },
                seed: tick as u32,
            });
        }
        // The skate's sparks off the dragged soles (ADR 0122): a muzzle's,
        // back along the drag.
        #[allow(clippy::cast_sign_loss)]
        for scrape in &self.scrapes {
            let (bearing, climb) = crate::debris::bearing_climb(scrape.way);
            out.push(Plume {
                base: about(scrape.at),
                width: scrape.width,
                height: -SCRAPE_CONE,
                kind: PlumeKind::Gauss {
                    bearing,
                    climb,
                    again: 0,
                },
                seed: scrape.tick as u32,
            });
        }
        // Each burning jet's flame, from its leg's fire origin down and back.
        for flame in &self.flames {
            out.extend(thrusters(flame).map(|(at, plume)| Plume {
                base: about(at),
                ..plume
            }));
        }
        // The weather's specks, each kind its own numbers.
        if let Some(weather) = self.weather.filter(|w| w.specks) {
            for (k, kind) in (0u32..).zip(specks_of(weather.biome)) {
                out.extend(specks(kind, eye, under_eye, seconds, wind, 0x0A7A_0000 + k));
            }
        }
        out
    }

    /// How many of each are held: kicks, rings and puffs.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn held(&self) -> (usize, usize, usize) {
        (self.kicks.len(), self.rings.len(), self.puffs.len())
    }
}

/// Where a puff is `age` seconds after it left the Mech: risen and carried
/// along the wind, at its look's pace.
fn plume_at(puff: &Puff, age: f64, wind: [f32; 2]) -> [f64; 3] {
    let shape = puff.look.shape();
    [
        puff.at[0] + f64::from(wind[0]) * shape.drift * age,
        puff.at[1] + shape.rise * age,
        puff.at[2] + f64::from(wind[1]) * shape.drift * age,
    ]
}

/// **A puff `age` seconds old**: across, swelling from its start to its
/// end; its cover, thickest a fifth of the way through its life and
/// thinning to nothing; `None` before it left or once it is gone. Its base
/// is placed by the caller ([`plume_at`]).
fn smoke(puff: &Puff, age: f64) -> Option<Plume> {
    let shape = puff.look.shape();
    let share = age / shape.seconds;
    if !(0.0..1.0).contains(&share) {
        return None;
    }
    let across = shape.across.0 + (shape.across.1 - shape.across.0) * share.sqrt();
    let rise = (share / 0.2).min(1.0);
    let cover = shape.cover * rise * (1.0 - share) * (1.0 - share);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(Plume {
        base: [0.0; 3],
        width: across as f32,
        height: (cover * 1_000.0) as f32,
        kind: PlumeKind::Puff(shape.colour),
        seed: puff.tick as u32,
    })
}

/// **A Mech's two jet flames**, each where it starts (world units) and its
/// streak: as long and thick as its tons give, its way the flame's own
/// (up and ahead of the torso, [`THRUSTER_WAY`]) so the flame trails down
/// and back, flickering by the Mech's and the nozzle's own number.
fn thrusters(flame: &Flame) -> [([f64; 3], Plume); 2] {
    let (bearing, climb) = crate::debris::bearing_climb(flame.way);
    let number = number_of(flame.who);
    [0u32, 1].map(|leg| {
        (
            flame.nozzles[leg as usize],
            Plume {
                base: [0.0; 3],
                width: THRUSTER_LENGTH.0 + THRUSTER_LENGTH.1 * flame.tons,
                height: THRUSTER_THICKNESS.0 + THRUSTER_THICKNESS.1 * flame.tons,
                kind: PlumeKind::Streak { bearing, climb },
                seed: 0x7E70_0000 ^ number ^ leg,
            },
        )
    })
}

/// A Mech's own number, for its flames' flicker and its sparks' draws.
#[allow(clippy::cast_possible_truncation)]
fn number_of(who: Walker) -> u32 {
    match who {
        Walker::Player => 0x0005_EED0,
        Walker::Actor(index) => (index as u32) << 4,
    }
}

/// The chance a lost section throws a burst on a given tick:
/// [`SPARK_MEAN_SECONDS`] apart on the mean, or what [`SPARK_LEVER`] says.
fn spark_chance() -> f64 {
    static MEAN: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let mean = *MEAN.get_or_init(|| spark_mean(std::env::var(SPARK_LEVER).ok().as_deref()));
    1.0 / (mean * STEPS_PER_SECOND)
}

/// The mean seconds between a lost section's bursts a [`SPARK_LEVER`] word
/// says: a number over a twentieth of a second, else the default.
fn spark_mean(word: Option<&str>) -> f64 {
    word.and_then(|w| w.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.05)
        .unwrap_or(SPARK_MEAN_SECONDS)
}

/// Keep the newest `most`.
fn trim<T>(held: &mut Vec<T>, most: usize) {
    let excess = held.len().saturating_sub(most);
    held.drain(..excess);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The steam by heat and by the water's share**: none under its
    /// start or out of the water, all of it at the overheat threshold in
    /// 2 m of water, half in water that gives half its cooling; the lever
    /// moves its start and scales it, and `off` draws none.
    #[test]
    fn steam_is_by_heat_and_by_the_waters_share() {
        // Unset or on: the owner's pick.
        let tune = SteamTune::parse(None);
        assert_eq!(
            (tune.from, tune.thick, tune.high, tune.own, tune.ring),
            (STEAM_FROM, STEAM_THICK, 1.0, STEAM_OWN, STEAM_RING)
        );
        assert_eq!(SteamTune::parse(Some("ring=2.5")).ring, 2.5);
        assert_eq!(tune.sparse, STEAM_SPARSE);
        assert_eq!(SteamTune::parse(Some("sparse=3")).sparse, 3.0);
        assert_eq!(SteamTune::parse(Some("sparse=0.5")).sparse, 1.0);
        assert_eq!(SteamTune::parse(Some("own=0.25")).own, 0.25);
        assert_eq!(SteamTune::parse(Some("on")), tune);
        let most = mercs_sim::water_cooling::MOST;
        let full = mercs_sim::heat::OVERHEAT_THRESHOLD;
        assert_eq!(steam_share(STEAM_FROM, most, &tune), 0.0);
        assert_eq!(steam_share(full, 0.0, &tune), 0.0);
        assert_eq!(steam_share(full + 20.0, most, &tune), 1.0);
        assert!((steam_share(full, most * 0.5, &tune) - 0.5).abs() < 1e-6);
        let midway = steam_share((STEAM_FROM + full) / 2.0, most, &tune);
        assert!((midway - 0.5).abs() < 1e-6);
        let moved = SteamTune::parse(Some("from=60, thick=2,high=0.5,what=1"));
        assert_eq!((moved.from, moved.thick, moved.high), (60.0, 2.0, 0.5));
        assert_eq!(steam_share(60.0, most, &moved), 0.0);
        let off = SteamTune::parse(Some(" OFF "));
        assert_eq!(steam_share(full, most, &off), 0.0);
        // The timing instrument's word.
        assert_eq!(stress_of(None), None);
        assert_eq!(stress_of(Some("on")), None);
        assert_eq!(stress_of(Some(" 0.5 ")), Some(0.5));
        assert_eq!(stress_of(Some("3")), Some(1.0));
    }

    /// **A Mech cooling in the water steams round its legs**: puffs at the
    /// waterline within its reach, more of them the hotter it is, none
    /// when it does not steam; the player's own thinner than another's.
    #[test]
    fn a_cooling_mech_steams_at_the_waterline() {
        let puffs = |share: Option<f32>| {
            let mut air = on();
            let mut seen = mech(Walker::Player, 0.0, false);
            seen.steam = share.map(|share| ([1_000.0, 430.0, 2_000.0], share));
            for tick in 0..181 {
                air.observe(std::slice::from_ref(&seen), [1_000.0, 500.0, 2_000.0], tick);
            }
            air.puffs
                .iter()
                .filter(|puff| matches!(puff.look, Look::Steam(_, true)))
                .map(|puff| puff.at)
                .collect::<Vec<_>>()
        };
        assert!(puffs(None).is_empty());
        let (faint, full) = (puffs(Some(0.1)), puffs(Some(1.0)));
        assert!(
            !faint.is_empty() && full.len() > 2 * faint.len(),
            "{} {}",
            faint.len(),
            full.len()
        );
        let own = Look::Steam(1.0, true).shape().cover;
        let other = Look::Steam(1.0, false).shape().cover;
        assert!(
            (own - other * f64::from(STEAM_OWN) * f64::from(STEAM_SPARSE)).abs() < 1e-9,
            "{own} {other}"
        );
        // The player's own within its ring, some of it past another's.
        let reach = 150.0 + 2.6 * 50.0;
        let mut farthest = 0.0_f64;
        for at in &full {
            assert_eq!(at[1], 430.0);
            let out = (at[0] - 1_000.0).hypot(at[2] - 2_000.0);
            assert!(out <= reach * f64::from(STEAM_RING) + 1e-6, "{out}");
            farthest = farthest.max(out);
        }
        assert!(farthest > reach, "{farthest}");
        // Another Mech's within its own reach.
        let mut air = on();
        let mut other = mech(Walker::Actor(3), 0.0, false);
        other.steam = Some(([1_000.0, 430.0, 2_000.0], 1.0));
        for tick in 0..181 {
            air.observe(
                std::slice::from_ref(&other),
                [1_000.0, 500.0, 2_000.0],
                tick,
            );
        }
        let others: Vec<_> = air
            .puffs
            .iter()
            .filter(|puff| matches!(puff.look, Look::Steam(_, false)))
            .collect();
        assert!(!others.is_empty());
        for puff in others {
            let out = (puff.at[0] - 1_000.0).hypot(puff.at[2] - 2_000.0);
            assert!(out <= reach + 1e-6, "{out}");
        }
    }

    fn mech(who: Walker, over: f64, firing: bool) -> Seen {
        Seen {
            who,
            at: [1_000.0, 500.0 + over, 2_000.0],
            ground: 500.0,
            tons: 50.0,
            run: 0.0,
            firing,
            wading: false,
            footfalls: Vec::new(),
            hurt: Vec::new(),
            vent: None,
            steam: None,
            nozzles: [
                [960.0, 800.0 + over, 2_000.0],
                [1_040.0, 800.0 + over, 2_000.0],
            ],
            thrust: [0.0, 0.0, 1.0],
            hull: false,
            skate: None,
        }
    }

    /// A hull's exhaust leaves from between its nozzles, a Mech's from over
    /// its feet.
    #[test]
    fn a_hulls_exhaust_leaves_from_its_nozzles() {
        let from = |hull: bool| {
            let mut a = on();
            let mut seen = mech(Walker::Player, 0.0, true);
            seen.nozzles = [[960.0, 516.0, 1_574.0], [1_040.0, 516.0, 1_574.0]];
            seen.hull = hull;
            a.observe(&[seen], [0.0; 3], EXHAUST_EVERY);
            a.puffs[0].at
        };
        assert_eq!(from(true), [1_000.0, 516.0, 1_574.0]);
        assert_eq!(from(false), [1_000.0, 950.0, 2_000.0]);
    }

    /// **The jets burn two flames** while they fire and not after: two
    /// streaks at the nozzles, as long as the Mech's tons give, along the
    /// way they are handed (up and ahead, so the flame trails down and
    /// back); and the original's jet card is left undrawn on the GPU world
    /// while the jets are drawn, and only that card.
    #[test]
    fn the_jets_burn_a_flame_from_each_nozzle_and_hide_the_card() {
        let mut a = on();
        let who = Walker::Actor(2);
        let flat = |_: f64, _: f64| 0.0;
        let streaks = |a: &Atmospherics| -> Vec<Plume> {
            a.plumes([0.0; 3], 0.0, [0; 3], [0.0; 2], 0.0, &flat)
                .into_iter()
                .filter(|p| matches!(p.kind, PlumeKind::Streak { .. }))
                .collect()
        };
        let mut burning = mech(who, 2_000.0, true);
        let length = (0.55f64 * 0.55 + 1.0).sqrt();
        burning.thrust = [0.55 / length, 1.0 / length, 0.0];
        a.observe(std::slice::from_ref(&burning), [0.0; 3], 3);
        let flames = streaks(&a);
        assert_eq!(flames.len(), 2);
        assert_eq!(flames[0].base, [960.0, 2_800.0, 2_000.0]);
        assert_eq!(flames[1].base, [1_040.0, 2_800.0, 2_000.0]);
        assert_eq!(flames[0].width, 260.0 + 3.0 * 50.0);
        let PlumeKind::Streak { bearing, climb } = flames[0].kind else {
            unreachable!()
        };
        // The way up and along +X: bearing 0, climbing.
        assert!(!(16..=4_080).contains(&bearing), "{bearing}");
        assert!(climb > 600, "up: {climb}");
        assert_ne!(flames[0].seed, flames[1].seed, "each its own flicker");
        a.observe(&[mech(who, 2_000.0, false)], [0.0; 3], 4);
        assert!(streaks(&a).is_empty(), "out with the jets");
        // The card.
        let card = 0x19;
        assert!(a.hides(card, true));
        assert!(!a.hides(card, false), "the CPU stage keeps it");
        assert!(!a.hides(13, true), "only the jets' card");
        let no_jets = Atmospherics {
            jets: false,
            ..on()
        };
        assert!(!no_jets.hides(card, true));
        assert!(!Atmospherics::new(false).hides(card, true));
    }

    fn on() -> Atmospherics {
        Atmospherics {
            on: true,
            footfalls: true,
            jets: true,
            damage: true,
            heat: true,
            ..Atmospherics::default()
        }
    }

    /// A foot set down kicks dust on the ground under it, larger for a
    /// heavier Mech and a running one; none in the water; none far off;
    /// none when off.
    #[test]
    fn a_footfall_kicks_dust_by_weight_and_pace() {
        let mut a = on();
        let mut walking = mech(Walker::Player, 0.0, false);
        walking.footfalls = vec![([1_100.0, 520.0, 2_000.0], 505.0, false)];
        a.observe(std::slice::from_ref(&walking), [0.0; 3], 100);
        assert_eq!(a.kicks.len(), 1);
        assert_eq!(a.kicks[0].at, [1_100.0, 505.0, 2_000.0]);
        assert_eq!(a.kicks[0].width, 120.0 + 2.4 * 50.0);
        let walked = a.kicks[0].width;
        let mut running = walking.clone();
        running.run = 1.0;
        running.tons = 100.0;
        a.observe(&[running], [0.0; 3], 101);
        assert!(a.kicks[1].width > walked * 2.0);
        let mut wading = walking.clone();
        wading.footfalls[0].2 = true;
        a.observe(&[wading], [0.0; 3], 102);
        a.observe(std::slice::from_ref(&walking), [FAR * 2.0, 0.0, 0.0], 103);
        assert_eq!(a.kicks.len(), 2, "none in the water, none far off");
        let mut off = Atmospherics::new(false);
        off.observe(&[walking], [0.0; 3], 104);
        assert_eq!(off.held(), (0, 0, 0));
    }

    /// Lifting off rings the ground; while the jets fire near it they kick
    /// dust and trail exhaust; high up only the exhaust; coming down rings
    /// and kicks; and every puff has gone [`EXHAUST_SECONDS`] after it left.
    #[test]
    fn the_jets_ring_wash_trail_and_land() {
        let mut a = on();
        let who = Walker::Actor(3);
        a.observe(&[mech(who, 0.0, false)], [0.0; 3], 0);
        assert_eq!(a.held(), (0, 0, 0), "standing");
        // Lifting off.
        a.observe(&[mech(who, 0.0, true)], [0.0; 3], 9);
        assert_eq!(a.rings.len(), 1);
        assert_eq!(a.rings[0].width, LIFT_RING.0 + LIFT_RING.1 * 50.0);
        assert_eq!(a.kicks.len(), 1, "the jets' wash on the ground");
        assert_eq!(a.puffs.len(), 1);
        // High in the air: exhaust, no wash, no new ring.
        for tick in 10..200 {
            a.observe(&[mech(who, 4_000.0, true)], [0.0; 3], tick);
        }
        assert_eq!((a.rings.len(), a.kicks.len()), (0, 1), "the ring let go");
        assert!(a.puffs.len() > 50);
        // Coming down.
        a.observe(&[mech(who, 0.0, false)], [0.0; 3], 200);
        assert_eq!(a.rings.len(), 1);
        assert_eq!(a.rings[0].width, LAND_RING.0 + LAND_RING.1 * 50.0);
        // The exhaust is gone once the last puff has lived its time.
        #[allow(clippy::cast_possible_truncation)]
        let gone = 199 + (EXHAUST_SECONDS * STEPS_PER_SECOND).ceil() as i32 + 1;
        a.observe(&[mech(who, 0.0, false)], [0.0; 3], gone);
        assert!(a.puffs.is_empty());
    }

    /// A puff swells, rises and thins to nothing over its life, each look
    /// its own; a lost section's is darker and thicker than a damaged one's.
    #[test]
    fn a_puff_swells_rises_and_thins() {
        let puff = |look: Look| Puff {
            at: [0.0, 1_000.0, 0.0],
            tick: 0,
            look,
        };
        for look in [
            Look::Exhaust,
            Look::Damage(0.5),
            Look::Lost,
            Look::Vent(1.0),
        ] {
            let seconds = look.shape().seconds;
            let early = smoke(&puff(look), seconds * 0.1).unwrap();
            let late = smoke(&puff(look), seconds * 0.8).unwrap();
            assert!(late.width > early.width, "{look:?}");
            assert!(late.height < early.height, "{look:?}");
            assert!(plume_at(&puff(look), 1.0, [1.0, 0.0])[1] > 1_000.0);
            assert!(plume_at(&puff(look), 1.0, [1.0, 0.0])[0] > 0.0, "the wind");
            assert!(smoke(&puff(look), seconds).is_none(), "{look:?} gone");
            assert!(smoke(&puff(look), -0.1).is_none(), "not before it left");
        }
        let at = |look| smoke(&puff(look), 0.6).unwrap();
        assert!(at(Look::Lost).height > at(Look::Damage(1.0)).height);
        let grey = |p: Plume| match p.kind {
            PlumeKind::Puff(c) => c[0],
            _ => panic!("a puff"),
        };
        assert!(grey(at(Look::Lost)) < grey(at(Look::Damage(1.0))));
    }

    /// A section smokes once its structure is hit or its armour is thin,
    /// the worse the more; a whole one does not.
    #[test]
    fn a_section_smokes_by_how_bad_it_is() {
        // The sparks' lever: a mean in seconds, a twentieth at the least.
        assert_eq!(spark_mean(None), SPARK_MEAN_SECONDS);
        assert_eq!(spark_mean(Some(" 0.2 ")), 0.2);
        assert_eq!(spark_mean(Some("0.01")), SPARK_MEAN_SECONDS);
        assert_eq!(spark_mean(Some("often")), SPARK_MEAN_SECONDS);
        assert_eq!(hurt_share(1.0, 1.0), None);
        assert_eq!(hurt_share(SMOKE_ARMOUR, 1.0), None);
        assert!((hurt_share(0.2, 1.0).unwrap() - 0.08).abs() < 1e-6);
        assert_eq!(hurt_share(0.0, 1.0), Some(0.4));
        assert!((hurt_share(0.0, 0.5).unwrap() - 0.7).abs() < 1e-6);
        assert_eq!(hurt_share(0.0, 0.0), Some(1.0));
        assert_eq!(vent_share(59.0), 0.0);
        assert_eq!(vent_share(70.0), 0.5);
        assert_eq!(vent_share(80.0), 1.0);
        assert_eq!(vent_share(95.0), 1.0);
    }

    /// Over a second, a damaged section puffs on its beat, a lost one more
    /// often, and the haze at its fullest every four ticks; over a minute
    /// the lost one throws its bursts of sparks at random, about one every
    /// [`SPARK_MEAN_SECONDS`], out along its way, and a lost section with no
    /// way throws none; none of it with `damage` and `heat` left out, or far
    /// off.
    #[test]
    fn damage_smokes_lost_sections_spark_and_heat_vents() {
        let way = [0.6, -0.8, 0.0];
        let mut hurt = mech(Walker::Actor(1), 0.0, false);
        hurt.hurt = vec![
            Hurt {
                at: [1_000.0, 900.0, 2_000.0],
                share: 0.5,
                lost: false,
                out: None,
            },
            Hurt {
                at: [1_100.0, 900.0, 2_000.0],
                share: 1.0,
                lost: true,
                out: Some(way),
            },
        ];
        hurt.vent = Some(([1_000.0, 1_200.0, 2_000.0], 1.0));
        let mut a = on();
        for tick in 0..181 {
            a.observe(std::slice::from_ref(&hurt), [0.0; 3], tick);
        }
        let count = |f: fn(&Look) -> bool| a.puffs.iter().filter(|p| f(&p.look)).count();
        let damage = count(|l| matches!(l, Look::Damage(_)));
        let lost = count(|l| matches!(l, Look::Lost));
        let vents = count(|l| matches!(l, Look::Vent(_)));
        assert!((22..=23).contains(&damage), "{damage}");
        assert!((29..=31).contains(&lost), "{lost}");
        assert!((45..=46).contains(&vents), "{vents}");
        // A minute of sparks: about 24 bursts, at no fixed beat.
        let mut a = on();
        let mut bursts = Vec::new();
        for tick in 0..181 * 60 {
            a.observe(std::slice::from_ref(&hurt), [0.0; 3], tick);
            for spark in a.sparks.iter().filter(|s| s.2 == tick) {
                assert_eq!((spark.0, spark.1), ([1_100.0, 900.0, 2_000.0], way));
                bursts.push(tick);
            }
        }
        assert!((12..=40).contains(&bursts.len()), "{}", bursts.len());
        let gaps: std::collections::BTreeSet<i32> =
            bursts.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.len() > bursts.len() / 2, "at random: {gaps:?}");
        let mut no_way = hurt.clone();
        no_way.hurt[1].out = None;
        let mut a = on();
        for tick in 0..181 * 20 {
            a.observe(std::slice::from_ref(&no_way), [0.0; 3], tick);
        }
        assert!(a.sparks.is_empty());
        let mut quiet = Atmospherics {
            damage: false,
            heat: false,
            ..on()
        };
        quiet.observe(std::slice::from_ref(&hurt), [0.0; 3], 0);
        let mut far = on();
        far.observe(&[hurt], [FAR * 2.0, 0.0, 0.0], 0);
        assert_eq!((quiet.puffs.len(), far.puffs.len()), (0, 0));
    }

    /// **A lost section's stump is on what it hung from**: an arm's between
    /// its side torso and where it was, nearer the torso, its way out
    /// towards where the arm was; a leg's and the head's from the centre
    /// torso; none where a section has no parts. **And it rides the Mech as
    /// placed**: toppled a quarter turn onto its face, as a Mech that lost a
    /// leg falls, the stump and its way turn with it.
    #[test]
    fn a_lost_sections_stump_is_on_what_it_hung_from_and_falls_with_it() {
        let mut marks = Marks::default();
        for (s, middle) in [
            (2, [0.0, 700.0, 0.0]),
            (1, [-130.0, 730.0, 0.0]),
            (4, [-260.0, 780.0, 0.0]),
            (6, [-180.0, 240.0, 0.0]),
        ] {
            marks.pieces[s].push((s, middle, 1.0));
        }
        let rest = |_: usize, p: [f32; 3]| p.map(f64::from);
        let (at, way) = stump(&marks, 4, &rest).unwrap();
        assert!((at[0] + 130.0 + 130.0 * f64::from(STUMP_SHARE)).abs() < 1e-3);
        assert!(way[0] < -0.9 && way[1] > 0.0, "{way:?}");
        let (at, way) = stump(&marks, 6, &rest).unwrap();
        assert!(
            at[1] < 700.0 && at[1] > 240.0,
            "between the hip and the knee"
        );
        assert!(way[1] < -0.9, "down: {way:?}");
        assert_eq!(stump(&marks, 5, &rest), None, "no right arm on this model");
        assert_eq!(stump(&marks, 0, &rest), None, "no head");
        // Pitched a quarter turn about the feet: up becomes ahead.
        let fallen = |_: usize, p: [f32; 3]| [p[0], -p[2], p[1]].map(f64::from);
        let (down, way_down) = stump(&marks, 6, &fallen).unwrap();
        assert!((down[1] + at[2]).abs() < 1e-3 && (down[2] - at[1]).abs() < 1e-3);
        assert!((way_down[2] - way[1]).abs() < 1e-6, "the way turns with it");
    }

    /// **The sections stand where the model has them**, on three chassis:
    /// the head over the centre torso, the legs under it, the arms and the
    /// side torsos to either side, each side torso between the centre and
    /// its own arm, the haze rising from the torso's top, and the jets'
    /// nozzles behind the torso's middle, one either side of it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_sections_stand_where_the_model_has_them() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let rest = |_: usize, p: [f32; 3]| p.map(f64::from);
        for chassis in ["isjenner", "commando", "timbrwlf"] {
            let model = mercs_assets::chassis_model::geometry(&bytes, chassis, 1);
            let marks = section_marks(chassis, &model);
            let at = |s: usize| {
                marks
                    .section(s, &rest)
                    .unwrap_or_else(|| panic!("{chassis} {s}"))
            };
            println!(
                "{chassis}: {:?}, vent {:?}, nozzles {:?}",
                (0..8).map(at).collect::<Vec<_>>(),
                marks.vent,
                marks.nozzles
            );
            let centre = at(2);
            for leg in [6, 7] {
                assert!(at(leg)[1] < centre[1], "{chassis}: a leg under the torso");
            }
            let (left, right) = (at(4)[0] - centre[0], at(5)[0] - centre[0]);
            assert!(left * right < 0.0, "{chassis}: the arms either side");
            for (side, arm) in [(1, 4), (3, 5)] {
                let (s, a) = (at(side)[0] - centre[0], at(arm)[0] - centre[0]);
                assert!(
                    s * a > 0.0 && s.abs() < a.abs(),
                    "{chassis}: {side} by {arm}"
                );
            }
            let vent = marks.vent.unwrap().1;
            assert!(
                f64::from(vent[1]) > centre[1],
                "{chassis}: the haze over the torso"
            );
            let [left, right] = marks.nozzles.unwrap().1.map(|p| p.map(f64::from));
            assert!(
                left[2] < centre[2] && right[2] < centre[2],
                "{chassis}: behind"
            );
            assert!(
                (left[0] - centre[0]) * (right[0] - centre[0]) < 0.0,
                "{chassis}: either side"
            );
        }
    }

    /// **The jets of a body with no leg sections push from its own place for
    /// them, not from its highest part**, which on the Pegasus is an aerial,
    /// on an Elemental its visor and on the hover truck its cargo box. The
    /// three are all the archive's own spawns fit with jets.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_jets_of_a_body_without_leg_sections_are_not_on_its_highest_part() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let read = |chassis: &str| {
            let model = mercs_assets::chassis_model::geometry(&bytes, chassis, 1);
            let marks = section_marks(chassis, &model);
            (model, marks)
        };
        let mut legless: Vec<String> = mercs_assets::mission_runtime::spawnable_mechs(&bytes)
            .iter()
            .filter(|m| m.jump > 0)
            .map(|m| m.chassis.to_ascii_lowercase())
            .filter(|name| {
                let (model, marks) = read(name);
                !model.triangles.is_empty() && marks.pieces[LEFT_LEG].is_empty()
            })
            .collect();
        legless.sort();
        legless.dedup();
        assert_eq!(legless, ["bodyarmr", "pegasus", "vehiclei"]);
        // Where the archive authors the legs' fire origins, the original's
        // own jet cards' place: under the hull's stern, behind its skirt
        // (which is 55 high at its foot), and on the Elemental's back.
        for (chassis, on, way, y, z) in [
            ("pegasus", "PS1_MAIN", HULL_WAY, 71.0, -426.0),
            ("bodyarmr", "BA1_HEAD", THRUSTER_WAY, 144.0, -31.0),
        ] {
            let (model, marks) = read(chassis);
            let (part, nozzles) = marks.nozzles.unwrap();
            assert_eq!(model.part_names[part], on, "{chassis}: {nozzles:?}");
            let authored = [LEFT_LEG, RIGHT_LEG].map(|leg| model.fire_origins[leg].unwrap());
            assert_eq!(nozzles, authored, "{chassis}");
            assert!(
                nozzles[0][0] * nozzles[1][0] < 0.0,
                "{chassis}: either side"
            );
            for [_, up, ahead] in nozzles {
                assert!((up - y).abs() < 1.0 && (ahead - z).abs() < 1.0, "{chassis}");
            }
            assert_eq!(marks.thrust(), way, "{chassis}");
        }
        // It authors none: low on its stern, its hull 137 to 315 high.
        let (model, marks) = read("vehiclei");
        let (part, nozzles) = marks.nozzles.unwrap();
        assert_eq!(model.part_names[part], "VI1_MAIN");
        assert!(nozzles[0][0] < 0.0 && nozzles[1][0] > 0.0);
        for [_, y, z] in nozzles {
            assert!(
                (y - 172.0).abs() < 1.0 && (z + 655.0).abs() < 1.0,
                "{y}, {z}"
            );
        }
        assert_eq!(marks.thrust(), HULL_WAY);
    }

    /// The lever's words: a biome, `burnt` for burnt forest, `night` after
    /// a comma; anything else none. A review's specks are drawn whatever
    /// the map's fall.
    #[test]
    fn the_weather_lever_names_a_biome_and_night() {
        let named = |w: &str| weather_named(w, false);
        assert_eq!(
            named("ice"),
            Some(Weather {
                biome: Biome::Ice,
                night: false,
                specks: true,
            })
        );
        assert_eq!(named(" Burnt , night").unwrap().biome, Biome::BurntForest);
        assert!(named("grassland,night").unwrap().night);
        assert!(
            weather_named("rock", true).unwrap().night,
            "the map's night"
        );
        assert_eq!(named("none"), None);
        assert_eq!(named("lunar"), None);
    }

    fn weathered(biome: Biome, night: bool) -> Atmospherics {
        Atmospherics {
            weather: Some(Weather {
                biome,
                night,
                specks: true,
            }),
            ..on()
        }
    }

    /// **Where the mission's own rain, snow or ash falls, the specks give
    /// way** and the night's mist stays: the three snowing IVA maps, the two
    /// ash MCC maps and the three rainy WOL maps fall, their dry siblings
    /// do not; a map that falls draws no speck; and with no lever set, the
    /// weather of a map that falls says so.
    #[test]
    fn the_specks_give_way_to_the_missions_own_fall() {
        for scene in [
            "iva1scn1", "iva2scn1", "iva4scn1", "mcc3scn1", "mcc6scn1", "wol1scn1", "wol2scn1",
            "wol4scn1",
        ] {
            assert!(authored_fall(scene), "{scene} falls");
        }
        for scene in ["iva3scn1", "iva5scn1", "mcc1scn1", "wol3scn1", "bet1scn1"] {
            assert!(!authored_fall(scene), "{scene} is dry");
        }
        let flat = |_: f64, _: f64| 0.0;
        let mut falling = weathered(Biome::Ice, true);
        falling.weather = falling.weather.map(|w| Weather { specks: false, ..w });
        let plumes = falling.plumes([0.0, 900.0, 0.0], 0.0, [0; 3], [0.0; 2], 0.0, &flat);
        assert!(!plumes.is_empty(), "the mist stays");
        assert!(
            plumes.iter().all(|p| p.width >= MIST_ACROSS.0),
            "no speck, only the mist"
        );
        if std::env::var(WEATHER_LEVER).is_err() {
            assert_eq!(
                weather_of("iva1scn1", false, false).map(|w| w.specks),
                Some(false)
            );
            assert_eq!(
                weather_of("iva3scn1", false, false).map(|w| w.specks),
                Some(true)
            );
            // Space has no weather, though its dressing biome is ice.
            assert_eq!(
                mercs_dressing::biome::for_scene("spa1scn1"),
                Some(Biome::Ice)
            );
            assert_eq!(weather_of("spa1scn1", false, true), None);
        }
    }

    /// **The specks are held in the world**: every biome's stay inside the
    /// box round the eye and thin out towards its edge; moved by less than
    /// the box, the eye sees the same specks it still holds where they
    /// were; and as time goes on snow falls, embers rise and sand blows
    /// along the wind, low over the ground under the eye.
    #[test]
    fn the_specks_are_held_in_the_world_and_drift() {
        let flat = |_: f64, _: f64| 0.0;
        let eye = [10_000.0, 900.0, -20_000.0];
        for biome in Biome::ALL {
            let plumes = weathered(biome, false).plumes(eye, 0.0, [0; 3], [1.0, 0.0], 0.0, &flat);
            let kinds = specks_of(biome);
            let most = kinds.iter().map(|k| k.count as usize).sum::<usize>();
            assert!(plumes.len() > most / 3 && plumes.len() <= most, "{biome:?}");
            let side = kinds.iter().map(|k| k.side).fold(0.0, f64::max) as f32;
            for p in &plumes {
                assert!(p.base.iter().all(|c| c.abs() <= side * 0.5), "{biome:?}");
            }
        }
        // The same speck, seen from an eye 5 m along: where it was, in the
        // world's tiling of the box.
        let side = specks_of(Biome::Ice)[0].side;
        let world = |eye: [f64; 3]| -> HashMap<u32, [f64; 3]> {
            weathered(Biome::Ice, false)
                .plumes(eye, 100.0, [0; 3], [0.0; 2], 0.0, &flat)
                .into_iter()
                .map(|p| {
                    (
                        p.seed,
                        std::array::from_fn(|i| f64::from(p.base[i]) + eye[i]),
                    )
                })
                .collect()
        };
        let (here, there) = (world(eye), world([eye[0] + 500.0, eye[1], eye[2]]));
        let shared: Vec<_> = here.keys().filter(|s| there.contains_key(s)).collect();
        assert!(shared.len() > 100);
        for s in shared {
            let (a, b) = (here[s], there[s]);
            assert!(
                (0..3).all(|i| wrap(a[i] - b[i], side).abs() < 1.0),
                "{a:?} {b:?}"
            );
        }
        // A quarter second on, every speck seen both times has moved by
        // so much on the mean: snow falls, embers rise, sand blows along
        // the wind.
        let moved = |biome: Biome, kind: usize| {
            let kind = &specks_of(biome)[kind];
            let at = |seconds: f64| -> HashMap<u32, [f64; 3]> {
                specks(kind, eye, 0.0, seconds, [1.0, 0.0], 7)
                    .map(|p| (p.seed, p.base.map(f64::from)))
                    .collect()
            };
            let (a, b) = (at(0.0), at(0.25));
            let shared: Vec<_> = a.keys().filter(|s| b.contains_key(s)).collect();
            assert!(!shared.is_empty(), "{biome:?}");
            #[allow(clippy::cast_precision_loss)]
            let n = shared.len() as f64;
            let mean = |i: usize| {
                shared
                    .iter()
                    .map(|s| wrap(b[*s][i] - a[*s][i], kind.side))
                    .sum::<f64>()
                    / n
            };
            [mean(0), mean(1)]
        };
        assert!(moved(Biome::Ice, 0)[1] < 0.0, "snow falls");
        assert!(moved(Biome::BurntForest, 1)[1] > 0.0, "embers rise");
        assert!(
            moved(Biome::Desert, 0)[0] > 100.0,
            "sand blows along the wind"
        );
        let sand = specks(&specks_of(Biome::Desert)[0], eye, 0.0, 3.0, [1.0, 0.0], 1);
        assert!(
            sand.into_iter()
                .all(|p| f64::from(p.base[1]) + eye[1] < LOW_LIFT + 500.0 + 30.0),
            "low"
        );
    }

    /// **The night's mist lies in the hollows**: none by day, none on a
    /// desert, none where the ground stands high over the ground under the eye; on low
    /// ground banks round the eye, the same as the eye moves.
    #[test]
    fn the_nights_mist_lies_in_the_hollows() {
        let eye = [0.0, 900.0, 0.0];
        let low = |_: f64, _: f64| -200.0;
        let high = |_: f64, _: f64| 2_000.0;
        let mists = |a: &Atmospherics, eye: [f64; 3], ground: &dyn Fn(f64, f64) -> f64| {
            a.plumes(eye, 0.0, [0; 3], [0.0; 2], 0.0, ground)
                .into_iter()
                .filter(|p| p.width >= MIST_ACROSS.0)
                .collect::<Vec<_>>()
        };
        assert!(
            mists(&weathered(Biome::Grassland, false), eye, &low).is_empty(),
            "day"
        );
        assert!(
            mists(&weathered(Biome::Desert, true), eye, &low).is_empty(),
            "desert"
        );
        assert!(
            mists(&weathered(Biome::Rock, true), eye, &high).is_empty(),
            "high"
        );
        let night = weathered(Biome::Grassland, true);
        let banks = mists(&night, eye, &low);
        assert!(banks.len() >= 3 * 6, "{}", banks.len());
        let at = |p: &Plume, eye: [f64; 3]| {
            [f64::from(p.base[0]) + eye[0], f64::from(p.base[2]) + eye[2]]
        };
        let moved = [300.0, 900.0, 0.0];
        let again = mists(&night, moved, &low);
        let first = banks.iter().find(|p| {
            let [x, z] = at(p, eye);
            x.hypot(z) < 15_000.0
        });
        let first = first.expect("a bank near the eye");
        let [x, z] = at(first, eye);
        assert!(
            again.iter().any(|p| {
                let [a, b] = at(p, moved);
                (a - x).abs() < 1.0 && (b - z).abs() < 1.0
            }),
            "held in the world"
        );
    }

    /// A Mech skating at `speed` along +z, both feet dragged.
    fn skater(who: Walker, speed: f64) -> Seen {
        Seen {
            skate: Some(Skate {
                soles: [
                    Some([900.0, 500.0, 2_000.0]),
                    Some([1_100.0, 500.0, 2_000.0]),
                ],
                velocity: [0.0, speed],
            }),
            ..mech(who, 0.0, true)
        }
    }

    /// Skate `seen` for `seconds` from tick 1,000: the bursts thrown.
    fn skate_for(a: &mut Atmospherics, seen: &[Seen], seconds: f64) -> usize {
        let mut thrown = 0;
        #[allow(clippy::cast_possible_truncation)]
        for tick in 1_000..1_000 + (seconds * STEPS_PER_SECOND) as i32 {
            let before = a.scrapes.len();
            a.observe(seen, [1_000.0, 500.0, 2_000.0], tick);
            thrown += a.scrapes.len().saturating_sub(before);
        }
        thrown
    }

    /// **A skating Mech's soles throw sparks** (ADR 0122): now and then,
    /// more the faster it is dragged, none below the least speed; from the
    /// soles, back along the drag and up; a muzzle's sparks (a Gauss plume
    /// with its height below zero); none in the water, none when off.
    #[test]
    fn a_skating_mechs_soles_throw_sparks_by_speed() {
        let mut a = Atmospherics {
            skating: true,
            ..on()
        };
        assert_eq!(skate_for(&mut a, &[skater(Walker::Player, 300.0)], 4.0), 0);
        let slow = skate_for(&mut a, &[skater(Walker::Player, 1_200.0)], 4.0);
        let fast = skate_for(&mut a, &[skater(Walker::Player, 3_000.0)], 4.0);
        // At the most SCRAPE_RATE a second a sole: about 40 in 4 s.
        assert!((25..=60).contains(&fast), "fast {fast}");
        assert!(
            slow > 0 && slow * 2 < fast,
            "slow {slow} against fast {fast}"
        );
        let scrape = *a.scrapes.last().expect("a burst held");
        assert!(scrape.at[1] == 500.0 && (scrape.at[0] == 900.0 || scrape.at[0] == 1_100.0));
        assert!(
            scrape.way[2] < -0.7 && scrape.way[1] > 0.3,
            "{:?}",
            scrape.way
        );
        let plumes = a.plumes([0.0; 3], 1_700.0, [0; 3], [0.0; 2], 0.0, &|_, _| 0.0);
        assert!(
            plumes
                .iter()
                .any(|p| matches!(p.kind, PlumeKind::Gauss { .. })
                    && p.height < 0.0
                    && p.width > SCRAPE_WIDTH.0)
        );
        // In the water, or not skating, or off: none.
        let mut wet = skater(Walker::Player, 3_000.0);
        wet.wading = true;
        let mut b = Atmospherics {
            skating: true,
            ..on()
        };
        assert_eq!(skate_for(&mut b, &[wet], 4.0), 0);
        assert_eq!(
            skate_for(&mut b, &[mech(Walker::Player, 0.0, true)], 4.0),
            0
        );
        let mut off = on();
        assert_eq!(
            skate_for(&mut off, &[skater(Walker::Player, 3_000.0)], 4.0),
            0
        );
        assert!(off.lights(2_000, true).is_empty());
    }

    /// **The skate's light**: one between the dragged soles while they
    /// scrape, flickering and flashing at a burst, warm; the nearest two
    /// skating Mechs lit, none when the skate stops.
    #[test]
    fn the_skate_lights_the_soles_the_nearest_two() {
        let mut a = Atmospherics {
            skating: true,
            ..on()
        };
        let mut far = skater(Walker::Actor(3), 3_000.0);
        far.skate = far.skate.map(|s| Skate {
            soles: s.soles.map(|p| p.map(|p| [p[0] + 9_000.0, p[1], p[2]])),
            ..s
        });
        let seen = [
            skater(Walker::Player, 3_000.0),
            far,
            skater(Walker::Actor(5), 2_000.0),
        ];
        let mut strengths = Vec::new();
        for tick in 1_000..1_400 {
            a.observe(&seen, [1_000.0, 500.0, 2_000.0], tick);
            let lights = a.lights(tick, true);
            assert_eq!(lights.len(), SCRAPE_LIGHTS);
            assert!(lights.iter().all(|l| (l.position.x - 1_000.0).abs() < 1.0));
            assert!(lights.iter().all(|l| l.colour[0] > l.colour[2]));
            strengths.push(lights[0].colour[0]);
        }
        let (least, most) = strengths
            .iter()
            .fold((f32::MAX, 0.0f32), |(l, m), &s| (l.min(s), m.max(s)));
        assert!(
            least > 0.0 && most > 2.0 * least,
            "a flicker: {least} to {most}"
        );
        a.observe(
            &[mech(Walker::Player, 0.0, true)],
            [1_000.0, 500.0, 2_000.0],
            1_400,
        );
        assert!(a.lights(1_400, true).is_empty());
    }
}
