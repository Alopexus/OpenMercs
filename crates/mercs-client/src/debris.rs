//! **Enhanced debris** (item 13 of the remaining tasks; the owner's
//! question round of 2026-10-26, the design review).
//!
//! Both originals answer a ballistic round's landing, a missile's, a
//! wreck's burning pop and a static object's end with a burst of small
//! authored cards, effect index [`BURST_INDEX`], tumbling and bouncing and
//! shedding smoke (`docs/behavior/effect-records.md`, "The burst, and the
//! debris mover"). Classic keeps them. Under Enhanced the cards and their
//! trails are not drawn, and each card the simulation throws is answered
//! here by pieces of what was struck ("The thing, broken"), lit as the
//! world's props are, through the dressing's instanced draw: they fly at the
//! map's gravity, bounce once, come to rest, lie [`LIE_SECONDS`] and sink
//! away over [`SINK_SECONDS`] ("Settle, then fade").
//!
//! **Presentation only** (the owner: "Presentation"): the simulation runs
//! its cards exactly as before, their throws and bounces and smoke drawing
//! from its streams as both originals' do, and nothing here is read back.
//! A piece is placed by its card's spawn, its number and the clock alone
//! ([`Throw::piece`]), as item 10's splinters are, so nothing is stepped.
//! **A throw out of the player's sight** for
//! [`crate::dressing::splinters::UNSEEN_SECONDS`] is culled for good (Q10).
//!
//! **First step**: every card is answered by clods and stones in the
//! ground's own colour (the floor image's mean, which a remade recipe's
//! albedo is scaled to), wherever it was thrown; and a burst on the ground
//! throws up soil and dust and leaves a blast mark (the owner, v2: "a
//! blast mark decal could be left on the ground where the impact
//! occured"), both on item 9's plume pass ([`Debris::plumes`]).
//!
//! **Second step: armour off a Mech.** A burst inside a Mech's body
//! ([`Surface::Armour`], which the client finds by place, so a burning
//! wreck's pops count too) throws shards of plate instead, in its paint
//! scheme's colours and bare steel, scorched dark off a wreck, flung away
//! from the body and down to the ground under it, with a spray of sparks;
//! no dust and no mark.
//!
//! **Third step: buildings and vehicles.** A burst a shot landed on
//! scenery with throws chips of the object's own two main colours (its
//! faces' images by area, [`face_colours`]) and a puff of dust in them;
//! and a static object's removal ([`Surface::Rubble`]) throws chunks from
//! across its box, raises a cloud of dust sized to it, and leaves a blast
//! mark at its foot sized to it.
//!
//! **Fourth step: a Mech's parts and a wreck's pieces lie on.** The
//! simulation finishes a thrown part ten seconds after its throw; under
//! Enhanced one that comes to the end of its time lying still is kept as
//! a copy ([`Ghost`]), drawn where it lay until [`GHOST_SECONDS`] after
//! its throw and sinking away over [`SINK_SECONDS`] (the owner: "they can
//! persist just as presentation details for a bit longer before fading
//! under our new rules"). One shot apart, or still in the air, goes as
//! before. And scorch marks (the owner: "a few scorch marks on the
//! terrain where the chunks come to rest ... and definitely a large one at
//! the position where the mech exploded"): a small one where a thrown part
//! first comes to rest, a large one under a Mech that dies on the ground.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::OnceLock;

use mercs_render::device::{
    Device, InstanceBatch, Plume, PlumeKind, ResidentInstance, ResidentWorldFrame, Wind,
};
use mercs_render::math::Mat4;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::dressing::splinters::{MeshParts, about, matrix, slerp, times, unit};
use crate::hardware::Hardware;
use crate::hardware::instanced::{InstancedMesh, about_eye};

pub mod chunks;
pub mod columns;
pub mod craters;
pub mod flash;
pub mod holes;
pub mod hull;
pub mod pops;
use chunks::Blowout;

/// The lever: `cards` keeps both originals' cards under Enhanced.
pub const LEVER: &str = "MERCS_DEBRIS";
/// The burst's effect index: every index-11 effect is one of a burst's
/// cards, flying or lying.
pub const BURST_INDEX: usize = 11;
/// The pieces answering one card.
pub const PIECES_PER_CARD: u32 = 6;
/// How long a piece lies once down, and how long it takes to sink away.
pub const LIE_SECONDS: f64 = 25.0;
pub const SINK_SECONDS: f64 = 3.0;
/// The most throws held; the oldest goes first.
pub const MAX_THROWS: usize = 400;
/// How long a blast mark lies and fades (`plumes.wgsl`'s `MARK_LIE` and
/// `MARK_FADE`).
pub const MARK_SECONDS: f64 = 65.0;
/// The most blast marks held; the oldest goes first.
pub const MAX_MARKS: usize = 64;
/// A burst's dust, across and high, and its blast mark across, world units.
const DUST_WIDTH: f32 = 300.0;
const DUST_HEIGHT: f32 = 350.0;
/// The puff of smoke where a burst strikes a Mech, across and high, and
/// its grey (sRGB).
const PUFF_WIDTH: f32 = 260.0;
const PUFF_HEIGHT: f32 = 240.0;
/// The flash where a burst strikes a Mech: so many short, thick streaks
/// out from the hit, white-hot for [`FLASH_SECONDS`].
const FLASH_STREAKS: u32 = 7;
const FLASH_SECONDS: f64 = 0.08;
const PUFF_GREY: [u8; 3] = [112, 110, 106];
const MARK_WIDTH: f32 = 320.0;
/// The chips answering one card that struck a building.
pub const CHIPS_PER_CARD: u32 = 4;
/// **The explosions Enhanced draws in place of the cards** (the owner:
/// "The explosion cards themselves can also be replaced", lit particles):
/// each effect index, its fireball across and its smoke's rise (world
/// units), whether it is electric, and how many burning brands it throws.
/// The death's (13), the missile's (3), the PPC's (6), the torpedo's (34),
/// Arrow IV's (35), an ammunition bin's or a thrown part's (7), and the
/// nuke's (22, [`NUKE_INDEX`]).
pub const EXPLOSIONS: [(usize, f32, f32, bool, u32); 7] = [
    (13, 1_400.0, 2_500.0, false, 28),
    (3, 350.0, 500.0, false, 6),
    (6, 450.0, 250.0, true, 0),
    (34, 500.0, 800.0, false, 10),
    (35, 700.0, 1_000.0, false, 16),
    (7, 500.0, 700.0, false, 14),
    (NUKE_INDEX, 10_000.0, 35_000.0, false, 30),
];
/// **The nuke** (effect 22, the scripted `cNUKE`; the owner: "a large
/// fireball and mushroom cloud", at the kill sweep's scale, its cloud
/// lingering about a minute, the original's white-out kept): its fireball
/// 100 m across, as the sweep's reach, rising into a cap whose top reaches
/// 350 m, drawn in [`NUKE_PARTS`] plumes (`plumes.wgsl`'s `NUKE_*`), held
/// [`NUKE_SECONDS`]. Its scorch ([`NUKE_MARKS`]) a mark `.0` across at the
/// middle and `.3` of `.1` across round it, `.2` out, each on its own
/// slope; its light a flash
/// [`NUKE_FLASH_LIGHT`] strong over [`NUKE_FLASH_SECONDS`], then the
/// fireball's dying away over [`NUKE_FIRE_SECONDS`], reaching
/// [`NUKE_LIGHT_REACH`]; its shake dying away over [`NUKE_SHAKE_SECONDS`].
pub const NUKE_INDEX: usize = 22;
const NUKE_PARTS: u8 = 16;
const NUKE_SECONDS: f64 = 62.0;
const NUKE_MARKS: (f32, f32, f64, u32) = (6_000.0, 5_000.0, 4_000.0, 6);
const NUKE_FLASH_LIGHT: f32 = 8.0;
const NUKE_FLASH_SECONDS: f64 = 0.8;
const NUKE_FIRE_SECONDS: f64 = 6.0;
const NUKE_LIGHT_REACH: f32 = 40_000.0;
const NUKE_SHAKE_SECONDS: f64 = 2.5;
/// **An autocannon's shell bursting** (the owner: "Shell burst by
/// calibre"): by the round's damage, an AC/2's (2) to an AC/20's (20), its
/// fireball across and its burning brands; plain, Ultra and LB-X alike, as
/// their records' damage is. Its smoke rises [`SHELL_RISE`] times its width;
/// its sparks are one plume of hot ones (an explosion's sparks alone, not
/// electric). Below an AC/20's no shockwave.
const SHELLS: [(f32, f32, u32); 4] = [
    (2.0, 150.0, 0),
    (5.0, 200.0, 0),
    (10.0, 300.0, 0),
    (20.0, 450.0, 4),
];
const SHELL_RISE: f32 = 1.6;
/// **A Gauss slug's strike** (the owner: "Heavy kinetic hit", then "a lot
/// of sparks at the impact point"): the round of a Gauss rifle, weapon type
/// [`GAUSS_TYPE`] (the catalog's `GAUSS` and `cGAUSS`; a test pins it).
/// Keyed on the type, not the damage: the balance pass (`RULE` 96, ADR
/// 0176) puts the AC/10s at the Gauss's 15 a round. No fire: a flash [`GAUSS_WIDTH`] across and a cone of sparks and
/// fragments thrown on along its line, [`GAUSS_CONE`] wide, with
/// more plumes of sparks all round ([`GAUSS_SPARK_PLUMES`] as flown,
/// [`GAUSS_SPARKS_LEVER`]); dust off what it struck ([`GAUSS_DUST`] across
/// and high as flown, [`GAUSS_DUST_LEVER`]); [`GAUSS_THROWS`] times a
/// burst's pieces; a gouge of marks along its line ([`GAUSS_GOUGE`] across,
/// [`GAUSS_GOUGE_STEP`] apart); a white-blue flash of light.
const GAUSS_TYPE: i32 = 7;
const GAUSS_WIDTH: f32 = 400.0;
const GAUSS_CONE: f32 = 0.35;
const GAUSS_SPARK_PLUMES: u32 = 5;
const GAUSS_DUST: [f32; 2] = [450.0, 800.0];
const GAUSS_THROWS: u32 = 3;
const GAUSS_GOUGE: [f32; 3] = [380.0, 300.0, 220.0];
const GAUSS_GOUGE_STEP: f64 = 120.0;
const GAUSS_LIGHT_SECONDS: f64 = 0.15;
/// How near the step's impact a burst's first card is for the impact to be
/// the round that threw it.
const ROUND_REACH: f64 = 200.0;

/// Whether a ballistic round of `weapon_type` is a Gauss slug.
fn is_gauss(weapon_type: i32) -> bool {
    weapon_type == GAUSS_TYPE
}

/// **`MERCS_GAUSS_SPARKS`** (ADR 0239's third part; the owner after flying
/// build `wr4-1-4600bbff`: "Sparks get a little reduction and we'll mend the
/// dust"): how many further plumes of sparks a Gauss strike throws all round,
/// each 45 streaks (`plumes.wgsl`'s 48 puffs less its `GAUSS_FLASH` 3), named
/// by the streaks: `flown` or `225` the five he flew, `180` four, `90` two;
/// unset or anything else `135`, three. Their reach, speed and colour are
/// as they were. Under `MERCS_IMPACT_SPARKS=off` the five as before (not
/// drawn).
pub const GAUSS_SPARKS_LEVER: &str = "MERCS_GAUSS_SPARKS";

/// [`GAUSS_SPARKS_LEVER`]'s further plumes for its value.
fn gauss_sparks_from(value: Option<&str>) -> u32 {
    match value.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("flown") || v == "225" => GAUSS_SPARK_PLUMES,
        Some("180") => 4,
        Some("90") => 2,
        _ => GAUSS_SPARK_PLUMES_NOW,
    }
}

/// The further plumes of sparks a Gauss strike throws by default: 135
/// streaks.
const GAUSS_SPARK_PLUMES_NOW: u32 = 3;

/// [`GAUSS_SPARKS_LEVER`] read once, and said.
fn gauss_sparks() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| {
        let n = gauss_sparks_from(std::env::var(GAUSS_SPARKS_LEVER).ok().as_deref());
        println!(
            "impacts: a Gauss strike's further sparks {} streaks ({GAUSS_SPARKS_LEVER}: flown 225, 180, 135, 90)",
            n * 45
        );
        n
    })
}

/// **`MERCS_GAUSS_DUST`** (ADR 0239's third part, the owner: "we'll mend
/// the dust"): `flown`, a Gauss strike's dust as build `wr4-1-4600bbff`
/// drew it (drawn over its flash, standing straight up from the ground under
/// the hit, the map's soil colour whatever it struck, a column
/// [`GAUSS_DUST`] across and high). Unset or anything else, mended
/// ([`GaussDust::MENDED`]): drawn under the flash and its sparks, off the
/// surface struck along its normal and bending up as it hangs (the dust's
/// way of ADR 0239), from a face or a sheet the hit itself, in the colour of
/// what it struck as the building's puff and the chunks' dust take it, and
/// a lower body of [`GaussDust::MENDED`]'s plumes, each its own puffs. Two
/// to eight numbers `width,height,...` (centimetres, a pair a plume, at most
/// four) set the mended body's plumes.
pub const GAUSS_DUST_LEVER: &str = "MERCS_GAUSS_DUST";

/// The most plumes a mended Gauss dust is made of.
const GAUSS_DUST_MOST: usize = 4;

/// A Gauss strike's dust, by [`GAUSS_DUST_LEVER`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GaussDust {
    /// As flown.
    Flown,
    /// Mended: its plumes, each this many centimetres across and high (the
    /// first `plumes` of them).
    Mended {
        sizes: [[f32; 2]; GAUSS_DUST_MOST],
        plumes: usize,
    },
}

impl GaussDust {
    /// The mended dust's body by default (lane gauss's sheets, 2026-12-07):
    /// a low dense plume and a wider, taller one over it, so the body widens
    /// and thins as it rises, to about 6 m where the flown column stood 8 m.
    pub const MENDED: Self = Self::Mended {
        sizes: [[400.0, 350.0], [550.0, 600.0], [0.0; 2], [0.0; 2]],
        plumes: 2,
    };

    fn from(value: Option<&str>) -> Self {
        let Some(value) = value.map(str::trim) else {
            return Self::MENDED;
        };
        if value.eq_ignore_ascii_case("flown") {
            return Self::Flown;
        }
        let n: Vec<f32> = value
            .split(',')
            .map(|v| v.trim().parse().unwrap_or(0.0))
            .collect();
        if n.is_empty()
            || n.len() % 2 != 0
            || n.len() > 2 * GAUSS_DUST_MOST
            || n.iter().any(|&v| !(v > 0.0 && v.is_finite()))
        {
            return Self::MENDED;
        }
        let mut sizes = [[0.0; 2]; GAUSS_DUST_MOST];
        for (size, pair) in sizes.iter_mut().zip(n.chunks(2)) {
            *size = [pair[0], pair[1]];
        }
        Self::Mended {
            sizes,
            plumes: n.len() / 2,
        }
    }
}

/// [`GAUSS_DUST_LEVER`] read once, and said.
fn gauss_dust() -> GaussDust {
    static DUST: OnceLock<GaussDust> = OnceLock::new();
    *DUST.get_or_init(|| {
        let dust = GaussDust::from(std::env::var(GAUSS_DUST_LEVER).ok().as_deref());
        match dust {
            GaussDust::Flown => println!(
                "impacts: a Gauss strike's dust as flown in wr4-1 ({GAUSS_DUST_LEVER}=flown)"
            ),
            GaussDust::Mended { sizes, plumes } => println!(
                "impacts: a Gauss strike's dust mended: under its flash, off the surface struck, in its colour, plumes {:?} cm across and high ({GAUSS_DUST_LEVER}=flown as flown)",
                &sizes[..plumes]
            ),
        }
        dust
    })
}

/// **A Gauss slug's strike** on a [`Blast`]: the way its fragments go on,
/// and the colour of the face or sheet it struck (`None`: the ground, or a
/// Mech's hull).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussStrike {
    pub way: [f64; 3],
    pub face: Option<[u8; 3]>,
}

/// A shell doing `damage`: its fireball across and its brands, the
/// largest calibre it reaches.
fn shell(damage: f32) -> (f32, u32) {
    SHELLS
        .iter()
        .rev()
        .find(|(least, ..)| damage >= least - 0.5)
        .or(SHELLS.first())
        .map(|&(_, width, brands)| (width, brands))
        .unwrap_or((150.0, 0))
}

/// **The way a Gauss slug's fragments go on** from its line of travel
/// `d`: on along it, glancing up off what it struck.
fn glancing(d: [f64; 3]) -> [f64; 3] {
    let v = [d[0], d[1].abs() * 0.5 + 0.25, d[2]];
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|c| c / l)
}

/// **[`glancing`] off a surface whose normal is `n`** (ADR 0239): on along
/// the line's run across the surface, its way into it turned out and
/// halved, and a quarter out; with `n` the world's up, [`glancing`] itself.
fn glancing_off(d: [f64; 3], n: Option<[f64; 3]>) -> [f64; 3] {
    let Some(n) = n else {
        return glancing(d);
    };
    let into = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
    let out = into.abs() * 0.5 + 0.25;
    let v: [f64; 3] = std::array::from_fn(|i| d[i] - into * n[i] + out * n[i]);
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|c| c / l)
}

/// **`MERCS_IMPACT_NORMAL=off`** (ADR 0239; the owner's flown checklist of
/// 2026-12-06: "Weapon impact sites should display their effects relative
/// to the normal facing of the surface that they hit, rather than straight
/// up. This should also carry for the small shockwave from the impact point
/// as well."): every effect of a shot's impact drawn about the world's up,
/// and the plumes' shader the text it was, as before. Unset or anything
/// else, under Enhanced: what a shot struck gives its surface's normal
/// ([`impact_normal`]), and the impact's throws, dust, sparks, flash, fire,
/// ring and scorch take it as their up ([`turn_up`], `plumes.wgsl` under
/// [`crate::hardware::plumes::tilted`]). Presentation only: the
/// simulation's event is as it was. The lever is
/// [`crate::hardware::plumes::IMPACT_NORMAL_LEVER`], read where the plumes'
/// shader reads it (which the shell examples build without this module).
#[must_use]
pub fn along_normal() -> bool {
    crate::hardware::plumes::impact_normal_on()
}

/// A normal this near the world's up (about a degree) is the world's up:
/// level ground draws as it did, to the byte.
const LEVEL: f64 = 0.9998;
/// A normal facing further down than this (an overhang's underside) is
/// not turned to: its impact draws about the world's up, as before.
const UNDERSIDE: f64 = -0.5;
/// How near a shot's impact a card is for the card to be that shot's
/// (`debris_surface`'s reach in `main.rs`).
const STRUCK_REACH: f64 = 100.0;
/// How far on into a piece of scenery its face is looked for (30 m).
const STRUCK_ON: f64 = 3_000.0;
/// How far off a struck plate its shards and sparks start, along its normal
/// (ADR 0239's fourth part: the hull's own face, 5 cm).
const PLATE_OFF: f64 = 5.0;

/// **The normal of the surface a shot struck** (ADR 0239), facing back
/// along the shot, or `None` where the world's up stands for it: level
/// ground, a Mech's hull or a thrown part (no surface the client can ask),
/// an overhang's underside. The ground (`GROUND_TARGET`): the support's
/// own face under the point (the relief's triangle, or a polygon's;
/// `SupportSurface::normal_at`). A piece of scenery (a structure's box, a
/// remade terrain sheet, an archive face set): the face the shot's line
/// enters from a metre before the point, by the simulation's own segment test
/// (`projectiles::segment_hit_indexed`, which steps nothing).
#[must_use]
pub fn impact_normal(
    runtime: &MissionRuntime,
    impact: &mercs_sim::projectiles::Impact,
) -> Option<[f64; 3]> {
    use mercs_sim::mission_runtime::{SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
    use mercs_sim::movement::Vector3;
    let (p, d) = (impact.position, impact.direction);
    let n = if impact.target == mercs_sim::projectiles::GROUND_TARGET {
        runtime.support.normal_at(p.x, p.z, p.y)?
    } else if (SCENERY_TARGET_BASE..THROWN_PART_TARGET_BASE).contains(&impact.target) {
        let target = runtime
            .scenery
            .get((impact.target - SCENERY_TARGET_BASE) as usize)?;
        let along = |k: f32| Vector3 {
            x: p.x + d.x * k,
            y: p.y + d.y * k,
            z: p.z + d.z * k,
        };
        // (On into the piece well past the point: a target's broad-phase
        // sphere encloses its model, not its box, so a box's corner can lie
        // outside it, and a line no longer than the face's metre would be
        // turned away at the sphere.)
        mercs_sim::projectiles::segment_hit_indexed(
            along(-STRUCK_REACH as f32),
            along(STRUCK_ON as f32),
            target,
            &runtime.scenery_polygons,
            &runtime.scenery_grids,
        )?
        .normal
    } else {
        return None;
    };
    let mut n = [f64::from(n.x), f64::from(n.y), f64::from(n.z)];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l.is_nan() || l <= 1e-6 {
        return None;
    }
    n = n.map(|c| c / l);
    // Facing back along the shot.
    if n[0] * f64::from(d.x) + n[1] * f64::from(d.y) + n[2] * f64::from(d.z) > 0.0 {
        n = n.map(|c| -c);
    }
    (UNDERSIDE..LEVEL).contains(&n[1]).then_some(n)
}

/// [`impact_normal`] of the step's impact nearest `at` within
/// [`STRUCK_REACH`]: where a card stands, the shot that placed it.
fn struck_normal(runtime: &MissionRuntime, at: [f64; 3]) -> Option<[f64; 3]> {
    impact_normal(runtime, nearest_impact(&runtime.step_impacts, at)?.1)
}

/// The impact of `impacts` (a step's) nearest `at` within
/// [`STRUCK_REACH`], and its place among them.
fn nearest_impact(
    impacts: &[mercs_sim::projectiles::Impact],
    at: [f64; 3],
) -> Option<(usize, &mercs_sim::projectiles::Impact)> {
    let gap = |i: &mercs_sim::projectiles::Impact| {
        let p = i.position;
        (f64::from(p.x) - at[0]).powi(2)
            + (f64::from(p.y) - at[1]).powi(2)
            + (f64::from(p.z) - at[2]).powi(2)
    };
    impacts
        .iter()
        .enumerate()
        .filter(|(_, i)| gap(i) < STRUCK_REACH * STRUCK_REACH)
        .min_by(|(_, a), (_, b)| gap(a).total_cmp(&gap(b)))
}

/// **A hull's normal as an impact's** ([`impact_normal`]'s last test):
/// `None` where the world's up stands for it (within a degree of up, or an
/// underside facing more than 30 degrees down).
fn hull_normal(n: [f64; 3]) -> Option<[f64; 3]> {
    (UNDERSIDE..LEVEL).contains(&n[1]).then_some(n)
}

/// The hull's answer ([`Debris::hull`]) for the impact of `impacts` nearest
/// a card at `at`, if that impact has one: none with `hulls` empty
/// (`MERCS_IMPACT_HULL=off`, Classic), every card where it was.
fn on_hull(
    impacts: &[mercs_sim::projectiles::Impact],
    hulls: &[Option<hull::Hit>],
    at: [f64; 3],
) -> Option<hull::Hit> {
    if hulls.is_empty() {
        return None;
    }
    let (k, _) = nearest_impact(impacts, at)?;
    hulls.get(k).copied().flatten()
}

/// **Where a card at `at` is drawn, and about what normal** (ADR 0239): the
/// card's place and [`struck_normal`] (`normals` on); but where the step's
/// impact nearest it struck a drawn actor and the client answered it on the
/// hull ([`Debris::hull`], [`hull::answer`]), the hull's place and normal,
/// and the hull's answer.
fn struck_place(
    runtime: &MissionRuntime,
    hulls: &[Option<hull::Hit>],
    normals: bool,
    at: [f64; 3],
) -> ([f64; 3], Option<[f64; 3]>, Option<hull::Hit>) {
    if let Some(hit) = on_hull(&runtime.step_impacts, hulls, at) {
        return (
            hit.drawn(hull::lift()),
            normals.then(|| hull_normal(hit.normal)).flatten(),
            Some(hit),
        );
    }
    (
        at,
        normals.then(|| struck_normal(runtime, at)).flatten(),
        None,
    )
}

/// **`v` turned as the world's up is turned to `n`** (ADR 0239): the
/// shortest turn, which leaves a way across both alone; `v` itself with no
/// `n`. `plumes.wgsl`'s `impact_turn` is the same turn.
#[must_use]
pub fn turn_up(n: Option<[f64; 3]>, v: [f64; 3]) -> [f64; 3] {
    let Some([a, b, c]) = n else {
        return v;
    };
    let h = 1.0 / (1.0 + b).max(0.05);
    [
        (1.0 - a * a * h) * v[0] + a * v[1] - a * c * h * v[2],
        -a * v[0] + b * v[1] - c * v[2],
        -a * c * h * v[0] + c * v[1] + (1.0 - c * c * h) * v[2],
    ]
}

/// **A normal in two octahedral fields of `bits` bits each** (ADR 0239):
/// the upper half's `(x, z)` over the sum of its sizes, the lower half
/// folded out; each field `1` to `2^bits - 1`, so `0` is no normal.
/// `plumes.wgsl`'s `impact_turn` reads them back.
#[must_use]
pub fn octahedral(n: [f64; 3], bits: u32) -> [u32; 2] {
    let s = (n[0].abs() + n[1].abs() + n[2].abs()).max(1e-9);
    let (x, y, z) = (n[0] / s, n[1] / s, n[2] / s);
    let sign = |v: f64| if v >= 0.0 { 1.0 } else { -1.0 };
    let o = if y >= 0.0 {
        [x, z]
    } else {
        [(1.0 - z.abs()) * sign(x), (1.0 - x.abs()) * sign(z)]
    };
    let half = f64::from((1u32 << (bits - 1)) - 1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    o.map(|c| (c.clamp(-1.0, 1.0) * half + half).round() as u32 + 1)
}

/// **A seed with its impact's normal** in its top byte (four bits a field,
/// [`octahedral`]): a dust's, a hit's or an explosion's, whose seed is a
/// tick under 2^24 (`plumes.wgsl` masks it off).
#[must_use]
pub fn seed_with(seed: u32, n: Option<[f64; 3]>) -> u32 {
    n.map_or(seed, |n| {
        let [u, v] = octahedral(n, 4);
        (seed & 0x00FF_FFFF) | u << 24 | v << 28
    })
}

/// **A further plume's seed and number** (ADR 0239's second part, the
/// owner, 2026-12-07: "I would like to fix those four weapon effects drawing
/// issues too"): a shell's sparks, a PPC's second and third sparks, a Gauss
/// slug's further sparks and its dust are each another plume from the same
/// tick as their blast's own. `plumes.wgsl` reads a plume's seed as the tick
/// it starts at, so each was given its tick XORed with `salt` for puffs of
/// its own, and started 30 s to hours away from its tick: never drawn.
/// Under `MERCS_IMPACT_SPARKS` (`on`) its seed is its tick and its own puffs
/// come from `again` (`k`, in the kind byte, `plumes::sparked`); `off`, as
/// before.
#[must_use]
pub fn further(on: bool, tick: u32, salt: u32, k: u8) -> (u32, u8) {
    if on { (tick, k) } else { (tick ^ salt, 0) }
}

/// The four further plumes [`further`] numbers, for
/// `MERCS_IMPACT_SPARKS_TRACE`.
#[derive(Clone, Copy)]
enum Further {
    ShellSparks,
    PpcSparks,
    GaussSparks,
    GaussDust,
}

/// **`MERCS_IMPACT_SPARKS_TRACE=1`** (a diagnostic): each view, the four
/// further plumes handed to the plumes' pass and how many of them the
/// shader draws, by its own reading of their seed (`plumes.wgsl`: the age
/// `clock - f32(seed) / TICKS_PER_SECOND`, the seed's low 24 bits where the
/// impacts' normal is on for an explosion or a dust; alive from 0 to its
/// longest life, [`FURTHER_LIFE`]).
#[derive(Default)]
struct Tally {
    /// Handed and alive, a [`Further`] each.
    counts: [[u32; 2]; 4],
}

/// The longest life the shader gives each [`Further`]'s puffs, seconds:
/// `SPARK_LIFE.y`, `SPARK_LIFE.y`, `GAUSS_SPARK_LIFE.y`, and `DUST_LIFE`
/// times a [`GAUSS_DUST`] cloud's `clamp(w / DUST_WIDE, 1, 3)`.
const FURTHER_LIFE: [f32; 4] = [0.75, 0.75, 0.9, 3.9];

/// The shader's reading of a plume's age at `tick`, seconds, to the bit.
#[allow(clippy::cast_precision_loss)]
fn shader_age(plume: &Plume, tick: i32) -> f32 {
    let masked = match plume.kind {
        PlumeKind::Explosion { .. } | PlumeKind::Dust(..) => {
            crate::hardware::plumes::impact_normal_on()
        }
        _ => false,
    };
    let seed = if masked {
        plume.seed & 0x00FF_FFFF
    } else {
        plume.seed
    };
    tick as f32 / 181.0 - seed as f32 / 181.0
}

impl Tally {
    fn count(&mut self, which: Further, plume: &Plume, tick: i32) {
        if !trace_sparks() {
            return;
        }
        let age = shader_age(plume, tick);
        let counts = &mut self.counts[which as usize];
        counts[0] += 1;
        counts[1] += u32::from((0.0..FURTHER_LIFE[which as usize]).contains(&age));
    }

    fn say(&self, tick: i32, on: bool) {
        if !trace_sparks() || self.counts.iter().all(|c| c[0] == 0) {
            return;
        }
        let [s, p, g, d] = self.counts;
        println!(
            "impact sparks: tick {tick}: shell sparks {}/{} drawn, PPC's further sparks {}/{}, Gauss's further sparks {}/{}, Gauss's dust {}/{} (MERCS_IMPACT_SPARKS {})",
            s[1],
            s[0],
            p[1],
            p[0],
            g[1],
            g[0],
            d[1],
            d[0],
            if on { "on" } else { "off" }
        );
    }
}

/// **`MERCS_GAUSS_ECHO`** (ADR 0239's fifth part, the owner after flying
/// `sig2scn1`: "when fired into a destructable structure, the sparks effect
/// does not appear"): a Gauss round's strike is drawn from the round's own
/// impact when no burst card answered it (the effect pool, 32 cards of the
/// burst's index each living 10 s, had none free, or the card was dropped:
/// not the first at its place, or its Mech destroyed by the very round).
/// Unset or anything but `off`, on; `off`, the strike drawn only from a
/// burst card, as before. Read once.
pub const GAUSS_ECHO_LEVER: &str = "MERCS_GAUSS_ECHO";

/// **`MERCS_IMPACT_ECHO`** (ADR 0239's sixth part, the owner on being told the
/// full effect pool swallowed other weapons' pictures as it had the Gauss's:
/// "Yes, same fix as the gauss."): a laser's or a machine gun's hit, and an
/// autocannon's shell, are drawn from the round's own impact when no card
/// answered it (a laser's or a gun's card refused by the crowd test, the
/// index's slots or the pool; a shell's burst card not placed, or dropped
/// for burnt armour). Unset or anything but `off`, on; `off`, the pictures
/// drawn only from a card, as before. The Gauss has its own
/// ([`GAUSS_ECHO_LEVER`]). Read once.
pub const IMPACT_ECHO_LEVER: &str = "MERCS_IMPACT_ECHO";

/// The most echoed hits a step draws of one family (a laser's size, the
/// machine gun's): a stream of a machine gun's rounds on one spot is a dozen
/// impacts in a step at most, and the cards it would have had are as many; the
/// cap keeps a flood from filling the held hits ([`MAX_HITS`]) in a moment.
const ECHO_HITS_A_STEP: usize = 6;

/// Whether [`IMPACT_ECHO_LEVER`] is on (unless `off`).
fn impact_echo() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var(IMPACT_ECHO_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// Whether `MERCS_IMPACT_CENSUS=1`, read once: one line a step impact, with
/// whether a card of its own effect was placed for it (the full pool swallows
/// the pictures keyed on a card).
fn impact_census() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("MERCS_IMPACT_CENSUS").is_ok_and(|v| v.trim() == "1"))
}

/// Whether [`GAUSS_ECHO_LEVER`] is on (unless `off`).
fn gauss_echo() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var(GAUSS_ECHO_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// Whether `MERCS_IMPACT_SPARKS_TRACE=1`, read once.
fn trace_sparks() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("MERCS_IMPACT_SPARKS_TRACE").is_ok_and(|v| v.trim() == "1"))
}

/// **A ring's, a scorch's or a sear's height with its impact's normal**
/// (eleven bits a field, [`octahedral`]): their height is unused (0), so a
/// height over a half is a normal.
#[must_use]
pub fn height_with(n: Option<[f64; 3]>) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    n.map_or(0.0, |n| {
        let [u, v] = octahedral(n, 11);
        (u << 11 | v) as f32
    })
}

/// A way as a streak's bearing (4,096ths of a turn) and climb (1,024ths of
/// a quarter turn).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn bearing_climb(d: [f64; 3]) -> (u16, i16) {
    let bearing = d[2].atan2(d[0]).rem_euclid(std::f64::consts::TAU);
    let climb = d[1].clamp(-1.0, 1.0).asin();
    (
        (bearing / std::f64::consts::TAU * 4_096.0) as u16 & 0xFFF,
        (climb / std::f64::consts::FRAC_PI_2 * 1_024.0) as i16,
    )
}
/// **A burning wreck's pop** (its missile-impact card within
/// [`POP_REACH`] of a wreck still burning): a flare, not an explosion,
/// the wreck's own fire burning on ([`Debris::plumes`]).
const POP: (f32, f32, bool, u32) = (150.0, 250.0, false, 2);
/// **A stomped car's blast** (the city uplift, the owner's "small
/// explosion"): between a wreck's pop and a missile's, a few brands.
const STOMP_BLAST: (f32, f32, bool, u32) = (260.0, 420.0, false, 4);
const POP_REACH: f32 = 700.0;
/// A burning wreck's fire, across and high, and how long it dies down
/// over at the end of its burn.
const WRECK_FIRE: [f32; 2] = [850.0, 1_900.0];
const WRECK_FIRE_DYING: f32 = 1.5;
const WRECK_FIRE_CATCHING: f32 = 2.0;
/// **`MERCS_WRECK_FIRE=shrink`**: the wreck's fire as it was before ADR
/// 0118, dying down to nothing over its burn's last [`WRECK_FIRE_DYING`]
/// seconds and gone, its smoke too, the tick its wreck stops burning.
/// Unset, the fire **goes out** (the owner, 2026-11-02: "Debris flames
/// shouldn't shrink away"): full size to the end, its flames no longer
/// born from the burn's end ([`PlumeKind::FireOut`]), its smoke born on a
/// little and every puff living out its life, its light fading with the
/// flames. The brands' small ground fires round a wreck go out the same
/// way ([`GroundFire`], ADR 0122), and `shrink` brings back theirs too.
pub const WRECK_FIRE_LEVER: &str = "MERCS_WRECK_FIRE";
/// The shader's `FIRE_GUTTER` and `FIRE_SMOULDER` (`plumes.wgsl`): the
/// flames thin out over the second before the burn's end, the smoke is
/// born on for this long after it; and the longest a flame and a puff of
/// the fire's smoke live (`FLAME_LIFE.y`, `FIRE_SMOKE_LIFE.y`).
const FIRE_GUTTER: f32 = 1.0;
const FIRE_SMOULDER: f32 = 2.5;
const FLAME_LONGEST: f32 = 1.3;
const FIRE_SMOKE_LONGEST: f32 = 6.0;
/// The out tick rides in the fire's kind word only from this long before
/// the burn's end: earlier the plume is the plain fire, byte for byte.
const FIRE_OUT_AHEAD: f32 = 2.0 * FIRE_GUTTER;
/// A released wreck's burn (no `of`) is its fire's when it is within this
/// of it, world units across the ground: a released burn stays put.
const FIRE_MATCH_REACH: f64 = 100.0;
/// A wreck's fire's seed by the wreck it burns on, as before ADR 0118.
const WRECK_FIRE_SEED: u32 = 0x00F1_8E00;

/// **A wreck's fire** (ADR 0118), kept by the client past its wreck's burn
/// until its last smoke is done.
#[derive(Debug, Clone, Copy, PartialEq)]
struct WreckFire {
    /// The wreck it burns on (`Wreck::of`), `None` once released.
    of: Option<u32>,
    /// The ground under it, as last seen burning.
    at: [f64; 3],
    /// How far it had caught, 0 to 1, as last seen burning.
    caught: f32,
    /// The tick its burn ends: ahead while it burns, its wreck's ticks
    /// left; once it has gone, the tick it went.
    out: i32,
    /// Whether its wreck has stopped burning.
    gone: bool,
    /// Its plume's seed, from its wreck at first sight.
    seed: u32,
}

/// **A fire going out at tick `out`** (ADR 0118): the tick its last smoke
/// is done, past which it is dropped.
#[allow(clippy::cast_possible_truncation)]
fn out_done(out: i32) -> i32 {
    out + ((FIRE_SMOULDER + FIRE_SMOKE_LONGEST) * STEPS_PER_SECOND as f32).ceil() as i32 + 1
}

/// Its plume's kind at `tick`: the plain fire until [`FIRE_OUT_AHEAD`]
/// before its end, then going out.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn out_kind(out: i32, tick: i32) -> PlumeKind {
    let ahead = (FIRE_OUT_AHEAD * STEPS_PER_SECOND as f32).round() as i32;
    if tick >= out - ahead {
        PlumeKind::FireOut(out.max(1) as u32)
    } else {
        PlumeKind::Fire
    }
}

/// Its light's share at `tick`: full until [`FIRE_GUTTER`] before its end,
/// nothing once its last flame is out, as the shader's glow.
#[allow(clippy::cast_precision_loss)]
fn out_light(out: i32, tick: i32) -> f32 {
    let s = (tick - out) as f32 / STEPS_PER_SECOND as f32;
    let k = ((s + FIRE_GUTTER) / (FIRE_GUTTER + FLAME_LONGEST)).clamp(0.0, 1.0);
    1.0 - k * k * (3.0 - 2.0 * k)
}

impl WreckFire {
    /// The tick its last smoke is done, past which it is dropped.
    fn done(&self) -> i32 {
        out_done(self.out)
    }

    /// Its plume's kind at `tick` ([`out_kind`]).
    fn kind(&self, tick: i32) -> PlumeKind {
        out_kind(self.out, tick)
    }

    /// Its light's share at `tick` ([`out_light`]).
    fn light(&self, tick: i32) -> f32 {
        self.caught * out_light(self.out, tick)
    }
}

/// **A brand's ground fire going out** (ADR 0122; the owner, 2026-11-02:
/// "all of the little chunk fires that blow off the main wreck are still
/// shrinking rather than going out"): [`Blast::ground_fire`]'s fire, in
/// ticks, catching over [`GROUND_FIRE_EASE`] and then full size until it
/// goes out as a wreck's fire does ([`out_kind`]). Drawn from its blast
/// while the blast is held; one still burning or smoking when its blast
/// is let go is kept on its own (`Debris::ground_fires`) until its last
/// smoke is done. Under [`WRECK_FIRE_LEVER`]`=shrink` the fires shrink
/// away as before.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GroundFire {
    /// The ground where its brand came down.
    at: [f64; 3],
    width: f32,
    height: f32,
    /// The tick it catches (its brand lands) and the tick it goes out.
    lit: i32,
    out: i32,
    /// Its plume's seed (as before: its blast's tick and its brand).
    seed: u32,
    /// Its blast's tick, for its light's flicker and count.
    from: i32,
    /// Whether its blast is a main one, whose first few fires light the
    /// ground ([`GROUND_FIRE_LIGHTS`]).
    main: bool,
}

impl GroundFire {
    /// Whether it is drawn at `tick`: from its catching until its last
    /// smoke is done.
    fn drawn(&self, tick: i32) -> bool {
        (self.lit..=out_done(self.out)).contains(&tick)
    }

    /// How far it has caught at `tick`, 0 to 1: its size's share.
    #[allow(clippy::cast_possible_truncation)]
    fn caught(&self, tick: i32) -> f32 {
        (f64::from(tick - self.lit) / STEPS_PER_SECOND / GROUND_FIRE_EASE).clamp(0.0, 1.0) as f32
    }

    fn plume(&self, tick: i32, base: [f32; 3]) -> Plume {
        let caught = self.caught(tick);
        Plume {
            base,
            width: self.width * caught,
            height: self.height * caught,
            kind: out_kind(self.out, tick),
            seed: self.seed,
        }
    }

    /// Its light's share at `tick`: catching, then full until it goes out.
    fn light(&self, tick: i32) -> f32 {
        self.caught(tick) * out_light(self.out, tick)
    }
}

/// **Keep the wrecks' fires** (ADR 0118) by the burns the simulation holds
/// this step at `tick`, each its wreck, the ground under it, its ticks left
/// and its ticks burnt: a burn takes its fire by its wreck, a released one
/// (no wreck) by place; a burn with no fire starts one; a fire whose burn
/// has gone goes out then, and is dropped once its last smoke is done.
fn keep_fires(fires: &mut Vec<WreckFire>, burns: &[(Option<u32>, [f64; 3], i32, i32)], tick: i32) {
    let mut seen = vec![false; fires.len()];
    let mut taken = vec![None; burns.len()];
    // By wreck first, then the released by place.
    for (b, &(of, ..)) in burns.iter().enumerate() {
        if of.is_some() {
            taken[b] = (0..fires.len()).find(|&i| !seen[i] && !fires[i].gone && fires[i].of == of);
            if let Some(i) = taken[b] {
                seen[i] = true;
            }
        }
    }
    for (b, &(of, at, ..)) in burns.iter().enumerate() {
        if of.is_none() {
            let reach = |i: usize| (fires[i].at[0] - at[0]).hypot(fires[i].at[2] - at[2]);
            taken[b] = (0..fires.len())
                .filter(|&i| !seen[i] && !fires[i].gone && reach(i) <= FIRE_MATCH_REACH)
                .min_by(|&i, &j| reach(i).total_cmp(&reach(j)));
            if let Some(i) = taken[b] {
                seen[i] = true;
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let caught =
        |burnt: i32| (burnt as f32 / STEPS_PER_SECOND as f32 / WRECK_FIRE_CATCHING).min(1.0);
    for (i, fire) in fires.iter_mut().enumerate() {
        if !seen[i] && !fire.gone {
            fire.gone = true;
            fire.out = fire.out.min(tick);
        }
    }
    for (b, &(of, at, left, burnt)) in burns.iter().enumerate() {
        let fire = WreckFire {
            of,
            at,
            caught: caught(burnt),
            out: tick + left,
            gone: false,
            seed: of.unwrap_or(0) ^ WRECK_FIRE_SEED,
        };
        match taken[b] {
            Some(i) => {
                fires[i] = WreckFire {
                    seed: fires[i].seed,
                    ..fire
                };
            }
            None => fires.push(fire),
        }
    }
    fires.retain(|f| !f.gone || tick <= f.done());
}

/// Whether [`WRECK_FIRE_LEVER`] asks for the fire as before (`shrink`),
/// said once when the debris is on.
fn wreck_fire_shrinks(on: bool) -> bool {
    let shrinks =
        std::env::var(WRECK_FIRE_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("shrink"));
    if on {
        println!(
            "debris: a wreck's fire and the brands' ground fires {} ({WRECK_FIRE_LEVER}=shrink for the fires dying down)",
            if shrinks {
                "die down at their burns' ends, as before"
            } else {
                "go out at their burns' ends"
            }
        );
    }
    shrinks
}

/// **`MERCS_FIRE_END=shrink`** (ADR 0122, part three): the flamers' and
/// infernos' fires ([`FlamerFire`]) and the map's burning trees, shrubs and
/// street wrecks (`dressing.rs`) dying down at their ends as before.
/// Unset, they **go out** as a wreck's fire does ([`out_kind`]): full size
/// to the end, their smoke living on. Apart from [`WRECK_FIRE_LEVER`], so
/// the wreck's and the brands' fires go out either way.
pub const FIRE_END_LEVER: &str = "MERCS_FIRE_END";

/// Whether [`FIRE_END_LEVER`] asks for the fires as before (`shrink`),
/// said once when `say` names what reads it.
pub(crate) fn fire_end_shrinks(say: Option<&str>) -> bool {
    let shrinks =
        std::env::var(FIRE_END_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("shrink"));
    if let Some(what) = say {
        println!(
            "{what} {} ({FIRE_END_LEVER}=shrink for the fires dying down)",
            if shrinks {
                "die down at their ends, as before"
            } else {
                "go out at their ends"
            }
        );
    }
    shrinks
}

/// **`MERCS_FLAMER_AT=feet`** (ADR 0122's amendment of 2026-11-05): a
/// flamer's or an inferno's fire on a Mech drawn on the ground under the
/// Mech's feet, as before (and as both originals place its card: the
/// spawner sets it at the struck actor's origin). Unset, it burns where
/// the shot struck the Mech ([`on_mech`]), riding the Mech as it walks and
/// turns, and its smoke and the Mech's smoulder rise from there.
///
/// **Classic too** (the owner, 2026-11-05): Classic's card for such a fire
/// is drawn at the same struck place, riding the Mech
/// ([`Debris::flamer_on_mech`]), and this lever brings back the card at the
/// feet under Classic as well. The damage pulse stays at the feet under
/// both: it is the simulation's, the original's.
pub const FLAMER_AT_LEVER: &str = "MERCS_FLAMER_AT";

/// Whether [`FLAMER_AT_LEVER`] asks for the fires under the feet, said
/// once: of Enhanced's fires when `on`, else of Classic's cards.
fn flamer_at_feet(on: bool) -> bool {
    let feet = std::env::var(FLAMER_AT_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("feet"));
    let place = if feet {
        "on the ground under its feet, as before"
    } else {
        "where the shot struck it"
    };
    if on {
        println!(
            "debris: a flamer's fire on a Mech burns {place} ({FLAMER_AT_LEVER}=feet for the ground under it)"
        );
    } else {
        println!(
            "debris: a flamer's card on a Mech is drawn {place} ({FLAMER_AT_LEVER}=feet for the ground under it)"
        );
    }
    feet
}

/// **The Mech a shot source's handle names** (as the simulation's
/// `follow` finds it, and every pilot of a net game's copy beside): its
/// actor's index, where it has one, and its state.
fn struck_mech(
    runtime: &MissionRuntime,
    anchor: u32,
) -> Option<(Option<usize>, &mercs_sim::mech::MechState)> {
    if let Some(p) = (0..runtime.pilots.len()).find(|&p| runtime.shot_source(p) == anchor) {
        let pilot = &runtime.pilots[p];
        return Some((pilot.actor_index, &pilot.mech));
    }
    let i = (0..runtime.ai.len()).find(|&i| runtime.ai_shot_source(i) == anchor)?;
    Some((Some(runtime.ai[i].actor_index), &runtime.ai[i].mech))
}

/// The handle a flamer's fire on a Mech rides and its struck place in
/// that Mech's frame, unless `feet` ([`FLAMER_AT_LEVER`]`=feet`).
fn flamer_struck(effect: &mercs_sim::effects::Effect, feet: bool) -> Option<(u32, [f64; 3])> {
    if effect.index != FLAMER_FIRE || feet {
        return None;
    }
    let (anchor, local) = effect.anchor.zip(effect.struck_place)?;
    Some((anchor, [local.x, local.y, local.z].map(f64::from)))
}

/// **Where on its Mech a fire burns now**: `local`, the struck place in the
/// Mech's own frame (`Effect::struck_place`), placed by where the Mech the
/// handle `anchor` names stands and faces now. `None` once no Mech has it.
fn on_mech(runtime: &MissionRuntime, anchor: u32, local: [f64; 3]) -> Option<[f64; 3]> {
    let (_, mech) = struck_mech(runtime, anchor)?;
    #[allow(clippy::cast_possible_truncation)]
    let local = mercs_sim::movement::Vector3 {
        x: local[0] as f32,
        y: local[1] as f32,
        z: local[2] as f32,
    };
    let at = mercs_sim::effects::out_of_body(local, mech.position, mech.heading_degrees);
    Some([at.x, at.y, at.z].map(f64::from))
}

/// **A flamer's or an inferno's fire going out** (ADR 0122, part three):
/// effect 10's card in place, catching over [`FLAMER_FIRE_EASE`] and then
/// full size until its card's end, going out there as a wreck's fire does
/// ([`out_kind`]), kept past the card until its last smoke is done.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FlamerFire {
    /// Its card's generation: the fire's seed, and how it is known again.
    seed: u32,
    /// Where it burns: the ground under it, or (with [`Self::on`]) its
    /// place on its Mech, as last seen.
    at: [f64; 3],
    /// Where on its Mech it burns, in the Mech's own frame
    /// (`Effect::struck_place`): it rides there, burning and smoking, while
    /// the Mech is held. `None` on the ground, a building, or under
    /// [`FLAMER_AT_LEVER`]`=feet`.
    on: Option<[f64; 3]>,
    /// The tick it caught and the tick its card ends (once gone, the tick
    /// it went).
    lit: i32,
    out: i32,
    /// Whether its card has gone.
    gone: bool,
    /// The Mech its card rides (`Effect::anchor`, a shot source's handle),
    /// `None` on the ground or a building.
    anchor: Option<u32>,
}

/// **A Mech's smoulder after its flamers' fires go out** (ADR 0122, part
/// three's amendment; the owner, 2026-11-04: "The flamer's fire on a mech
/// can keep smoking for a little while after it goes out"): from the tick
/// the last fire riding a Mech goes out, a grey puff
/// ([`MECH_SMOULDER_GREY`], covering [`MECH_SMOULDER_COVER`]) left every
/// [`TRAIL_STEP`] for [`MECH_SMOULDER_SECONDS`] where the Mech then is,
/// each thinner than the last, to nothing; each rising
/// [`MECH_SMOULDER_RISE`] a second and swelling as it thins over
/// [`TRAIL_SECONDS`] (the brands' smoke). **From where its last fire
/// burnt on it** (ADR 0122's amendment of 2026-11-05: the fire rides the
/// place the shot struck, [`FlamerFire::on`], and its own smoke rises
/// there); [`MECH_SMOULDER_HIGH`] of its hit box's height up where that
/// fire had no place (under [`FLAMER_AT_LEVER`]`=feet` its smoke rose from
/// the ground under the Mech inside its body, hidden by it). A fire caught
/// on it again stops the puffs until that one goes out. None under
/// [`FIRE_END_LEVER`]`=shrink`. (Tuned by its stills: the brands' [`MURK`]
/// at [`TRAIL_COVER`] from 0.8 of the box changed some 500 pixels by 20
/// against an arena's dark wall, unseen.)
#[derive(Debug, Clone, PartialEq)]
struct MechSmoulder {
    anchor: u32,
    /// The tick its last fire went out, `None` while one still burns.
    out: Option<i32>,
    /// Where on the Mech that last fire burnt ([`FlamerFire::on`]).
    on: Option<[f64; 3]>,
    /// The tick its last puff was left.
    last: Option<i32>,
    /// Each puff's tick, place and cover at its thickest.
    puffs: std::collections::VecDeque<(i32, [f64; 3], f64)>,
}
const MECH_SMOULDER_SECONDS: f64 = 4.0;
const MECH_SMOULDER_HIGH: f64 = 1.0;
/// A smoulder's grey (sRGB): the strike puff's, seen against a dark wall
/// as against the sky.
const MECH_SMOULDER_GREY: [u8; 3] = PUFF_GREY;
const MECH_SMOULDER_COVER: f64 = 1.0;
const MECH_SMOULDER_RISE: f64 = 140.0;
/// A smoulder's new puff across, world units, swelling to
/// [`MECH_SMOULDER_SWELL`] times that.
const MECH_SMOULDER_SIZE: f64 = 160.0;
const MECH_SMOULDER_SWELL: f64 = 4.0;

/// **Keep the Mechs' smoulders** (ADR 0122, part three's amendment) by the
/// flamers' fires kept at `tick`: a Mech whose fires have all gone out
/// smoulders from the latest going out, one with a fire burning does not;
/// each smouldering one leaves a puff where `place` says its Mech is,
/// given where on it that last fire burnt (`None`: none left). Puffs past [`TRAIL_SECONDS`] are let go, and a
/// smoulder done with none left.
#[allow(clippy::cast_possible_truncation)]
fn keep_smoulders(
    smoulders: &mut Vec<MechSmoulder>,
    fires: &[FlamerFire],
    tick: i32,
    place: impl Fn(u32, Option<[f64; 3]>) -> Option<[f64; 3]>,
) {
    let lasts = (MECH_SMOULDER_SECONDS * STEPS_PER_SECOND).round() as i32;
    let step = (TRAIL_STEP * STEPS_PER_SECOND).round() as i32;
    let life = (TRAIL_SECONDS * STEPS_PER_SECOND).ceil() as i32;
    for anchor in fires.iter().filter_map(|f| f.anchor) {
        if !smoulders.iter().any(|s| s.anchor == anchor) {
            smoulders.push(MechSmoulder {
                anchor,
                out: None,
                on: None,
                last: None,
                puffs: std::collections::VecDeque::new(),
            });
        }
    }
    for smoulder in smoulders.iter_mut() {
        let mut riding = fires
            .iter()
            .filter(|f| f.anchor == Some(smoulder.anchor))
            .peekable();
        // Once its fires are let go, the last going out stands.
        if riding.peek().is_some() {
            let last = riding.try_fold(None::<&FlamerFire>, |last, f| {
                f.gone.then_some(Some(match last {
                    Some(l) if l.out >= f.out => l,
                    _ => f,
                }))
            });
            smoulder.out = last.flatten().map(|f| f.out);
            smoulder.on = last.flatten().and_then(|f| f.on);
        }
        if let Some(out) = smoulder.out
            && (out..out + lasts).contains(&tick)
            && smoulder.last.is_none_or(|last| tick - last >= step)
            && let Some(at) = place(smoulder.anchor, smoulder.on)
        {
            let thinning = 1.0 - f64::from(tick - out) / f64::from(lasts);
            smoulder
                .puffs
                .push_back((tick, at, MECH_SMOULDER_COVER * thinning));
            smoulder.last = Some(tick);
        }
        while smoulder
            .puffs
            .front()
            .is_some_and(|&(left, ..)| tick - left > life)
        {
            smoulder.puffs.pop_front();
        }
    }
    smoulders.retain(|s| !s.puffs.is_empty() || s.out.is_none_or(|out| tick < out + lasts));
}

/// **Where a smouldering Mech leaves its puff**: on the Mech the shot
/// source `anchor` names ([`struck_mech`]), where its last fire burnt on it
/// (`on`, [`on_mech`]); where that had no place, [`MECH_SMOULDER_HIGH`] of
/// its hit box's height over its feet (its body origin's, where no box was
/// measured).
fn smoulder_place(runtime: &MissionRuntime, anchor: u32, on: Option<[f64; 3]>) -> Option<[f64; 3]> {
    if let Some(local) = on {
        return on_mech(runtime, anchor, local);
    }
    let (index, mech) = struck_mech(runtime, anchor)?;
    let feet = mech.position;
    let high = index
        .and_then(|i| runtime.actor_volumes.get(i).copied().flatten())
        .map_or(mech.classic_origin().y - feet.y, |v| {
            v.centre.y + v.half_extents.y
        });
    Some([
        f64::from(feet.x),
        f64::from(feet.y) + MECH_SMOULDER_HIGH * f64::from(high.max(0.0)),
        f64::from(feet.z),
    ])
}

/// A smoulder's puff left at `left` with `cover` at its thickest, at
/// `now`: its place, across and cover; `None` once it has thinned away.
fn smoulder_puff(left: i32, at: [f64; 3], cover: f64, now: i32) -> Option<([f64; 3], f64, f64)> {
    let age = f64::from(now - left) / STEPS_PER_SECOND;
    let share = age / TRAIL_SECONDS;
    if !(0.0..1.0).contains(&share) {
        return None;
    }
    let cover = cover * (age / 0.1).min(1.0) * (1.0 - share).powf(1.5);
    Some((
        [at[0], at[1] + MECH_SMOULDER_RISE * age, at[2]],
        MECH_SMOULDER_SIZE * (1.0 + (MECH_SMOULDER_SWELL - 1.0) * share.sqrt()),
        cover,
    ))
}

impl FlamerFire {
    /// How far it has caught at `tick`, 0 to 1: its size's share.
    #[allow(clippy::cast_precision_loss)]
    fn caught(&self, tick: i32) -> f32 {
        ((tick - self.lit) as f32 / STEPS_PER_SECOND as f32 / FLAMER_FIRE_EASE).clamp(0.0, 1.0)
    }

    /// Its light's share at `tick`: catching, then full until it goes out.
    fn light(&self, tick: i32) -> f32 {
        self.caught(tick) * out_light(self.out, tick)
    }
}

/// A flamer's card live this step: its generation, where it burns (the
/// ground under it, or its place on its Mech), its ticks burnt and its
/// ticks left, the Mech it rides and where on it ([`FlamerFire::on`]).
type FlamerCard = (u32, [f64; 3], i32, i32, Option<u32>, Option<[f64; 3]>);

/// **Keep the flamers' fires** by the cards live this step at `tick`
/// ([`FlamerCard`]): a card takes its fire by its generation, or starts
/// one; a fire whose card has gone goes out then, and is dropped once its
/// last smoke is done.
fn keep_flamer_fires(fires: &mut Vec<FlamerFire>, cards: &[FlamerCard], tick: i32) {
    for fire in fires.iter_mut() {
        if !fire.gone && !cards.iter().any(|&(seed, ..)| seed == fire.seed) {
            fire.gone = true;
            fire.out = fire.out.min(tick);
        }
    }
    for &(seed, at, burnt, left, anchor, on) in cards {
        match fires.iter_mut().find(|f| !f.gone && f.seed == seed) {
            Some(fire) => {
                fire.at = at;
                fire.out = tick + left;
            }
            None => fires.push(FlamerFire {
                seed,
                at,
                on,
                lit: tick - burnt,
                out: tick + left,
                gone: false,
                anchor,
            }),
        }
    }
    fires.retain(|f| !f.gone || tick <= out_done(f.out));
    // The most kept: the oldest gone out go first.
    let mut excess = fires.len().saturating_sub(MAX_FLAMER_FIRES);
    fires.retain(|f| {
        let dropped = excess > 0 && f.gone;
        excess -= usize::from(dropped);
        !dropped
    });
}

/// **The flamers' fires on a Mech ride it** (ADR 0122's amendment of
/// 2026-11-05), burning or gone out with their smoke still rising: each
/// with a place on its Mech ([`FlamerFire::on`]) is put where `place` says
/// that place is now, and stays where it was last seen once the Mech is
/// not held. The ground's fires stay put.
fn ride_flamer_fires(fires: &mut [FlamerFire], place: impl Fn(u32, [f64; 3]) -> Option<[f64; 3]>) {
    for fire in fires {
        if let (Some(anchor), Some(local)) = (fire.anchor, fire.on)
            && let Some(at) = place(anchor, local)
        {
            fire.at = at;
        }
    }
}

/// **A map's fire going out** (ADR 0122, part three): a burning tree's,
/// shrub's or street wreck's flames, caught at tick `caught` and dying down
/// by `out_seconds` (`dressing::breakage::BURN_OUT` at its pace): full size
/// from its catching (`grown`, 0 to 1, as before) until then, going out
/// there as a wreck's fire does. Its size's share, its plume's kind and its
/// light's share at `tick`; `None` once its last smoke is done.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn map_fire_out(
    caught: i32,
    out_seconds: f64,
    grown: f64,
    tick: i32,
) -> Option<(f64, PlumeKind, f32)> {
    let out = caught + (out_seconds * STEPS_PER_SECOND).round() as i32;
    (tick <= out_done(out)).then(|| {
        (
            grown,
            out_kind(out, tick),
            grown as f32 * out_light(out, tick),
        )
    })
}
/// How long an explosion lasts at its widest scale (`plumes.wgsl`): its
/// smoke's latest start and longest life, three times over.
const EXPLOSION_SECONDS: f64 = (0.5 + 6.5) * 3.0;
/// **A flamer's or an inferno's fire** (effect 10, its card "impact,
/// flamer and inferno", 905 ticks; the owner's rework: the flamer "a stream
/// of lit fire particles"): under Enhanced item 9's lit fire in place of
/// the card, [`FLAMER_FIRE_SIZE`] across and high, catching over its first
/// [`FLAMER_FIRE_EASE`] seconds and dying down over its last, with a
/// flickering light.
pub const FLAMER_FIRE: usize = 10;
const FLAMER_FIRE_SIZE: [f32; 2] = [350.0, 650.0];
const FLAMER_FIRE_EASE: f32 = 0.6;
/// The most of them lighting the ground at once (a flamer's stream lays
/// several).
const FLAMER_FIRE_LIGHTS: usize = 3;
/// The most flamers' fires drawn at once (ADR 0122, part three): a
/// flamer's stream on the ground lays a fire a blob, each burning one
/// legacy second (`mercs_sim::effects::UNANCHORED_FIRE_TICKS`) and then
/// smoking for some nine more, so a long stream keeps many; past this the
/// oldest gone out are let go.
const MAX_FLAMER_FIRES: usize = 96;
/// The most explosions held; the oldest goes first.
pub const MAX_BLASTS: usize = 64;
/// How long a brand's ember glows on the ground.
const EMBER_SECONDS: f64 = 8.0;
/// **The smoke trailing a brand or a thrown part** (the owner, the
/// explosion's video: "a bit more thick murkey smoke that follows the
/// thrown fireballs and chunks"): a puff left every [`TRAIL_STEP`] seconds
/// where it was, swelling and thinning away over [`TRAIL_SECONDS`]; for
/// [`SMOULDER_SECONDS`] after it comes down, from where it lies. Murky
/// ([`MURK`], sRGB), covering [`TRAIL_COVER`] at its thickest.
const TRAIL_STEP: f64 = 0.06;
const TRAIL_SECONDS: f64 = 2.5;
const SMOULDER_SECONDS: f64 = 3.0;
const MURK: [u8; 3] = [58, 54, 50];
const TRAIL_COVER: f64 = 0.6;
/// **A Mech's death plays out** (the owner: "the central explosion needs
/// to be a bit more spectacular and drawn out (the original animated card
/// plays out over a few seconds)"): after the first, secondary bursts
/// this many seconds later, each this share of its width.
const SECONDARIES: [(f64, f32); 4] = [(0.35, 0.6), (0.8, 0.5), (1.3, 0.55), (2.0, 0.4)];
/// **The explosion's light** (the owner: "do away with the yellow
/// lighting card against the ground ... replace it with proper lighting.
/// A very bright flash at the start"): the flash this strong for
/// [`FLASH_LIGHT_SECONDS`], then the fireball's light dying away; warm, or
/// blue-white for a PPC; reaching three and a half times the fireball's
/// width, within these.
const FLASH_LIGHT: f32 = 4.0;
/// A PPC's light holds on longer, and flickers harder: its fire's decay in
/// seconds, and its flicker raised to this power.
const ELECTRIC_LIGHT_SECONDS: f64 = 1.2;
const ELECTRIC_FLICKER: f32 = 2.0;
/// A PPC's flash's light fades over this long, and it draws this many
/// plumes, its own and its further sparks' (`plumes.wgsl`'s SPARK_PUFFS).
const PPC_FLASH_SECONDS: f64 = 0.5;
const PPC_SPARK_PLUMES: u32 = 3;
/// A PPC on the ground leaves a scorch this wide, and its sear (a blue-
/// white edge) this many times wider.
const PPC_MARK: f32 = 260.0;
const SEAR_SHARE: f32 = 2.0;
const FLASH_LIGHT_SECONDS: f64 = 0.15;
const FIRE_LIGHT: f32 = 1.5;
const LIGHT_WARM: [f32; 3] = [1.0, 0.6, 0.25];
const LIGHT_ELECTRIC: [f32; 3] = [0.55, 0.7, 1.0];
const LIGHT_REACH: [f32; 2] = [1_500.0, 6_000.0];

/// **An erratic flicker** (the owner, the explosion's video v2: "the
/// lighting from the explosions should be a bit more erratic and
/// flickering different brightnesses"): two quick sines at the source's
/// own phase and a jitter stepped [`FLICKER_STEPS`] times a second, so the
/// light jumps between brightnesses rather than swaying; about 0.25 to 1.3.
const FLICKER_STEPS: f64 = 25.0;

#[must_use]
pub fn erratic(seed: u32, seconds: f64) -> f32 {
    let phase = unit(seed, 0, 61) * std::f64::consts::TAU;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (seconds.max(0.0) * FLICKER_STEPS) as u32;
    let jitter = unit(seed ^ step.wrapping_mul(0x9E37_79B9), 1, 62) - 0.5;
    #[allow(clippy::cast_possible_truncation)]
    let flicker = (0.6
        + 0.2 * (seconds * 23.0 + phase).sin()
        + 0.12 * (seconds * 41.0 + 2.0 * phase).sin()
        + 0.7 * jitter)
        .clamp(0.25, 1.3) as f32;
    flicker
}

/// **The explosion's shake** (the owner: "For observers close to the
/// explosion, adding a camera shake to the explosion would probably be a
/// nice touch (perhaps not for VR though)"): at full strength within
/// [`SHAKE_NEAR`] fireball widths of the blast, nothing beyond
/// [`SHAKE_FAR`]; the strongest turn and shift of the eye a full shake
/// gives, dying away over [`SHAKE_SECONDS`]. Off with `MERCS_EXPLOSION_SHAKE=off`
/// and never in a headset (`Client::placement` adds it, the headset's
/// frames do not).
pub const SHAKE_LEVER: &str = "MERCS_EXPLOSION_SHAKE";
/// **`MERCS_REFUSED_IMPACTS=hidden`**: an impact whose card the effect pool
/// refused draws nothing, as before (the owner's report of checklist 23:
/// the missiles that "just simply disappear"). Otherwise, under Enhanced,
/// each is answered by its explosion ([`Blast::echo`]).
pub const REFUSED_LEVER: &str = "MERCS_REFUSED_IMPACTS";
const SHAKE_NEAR: f64 = 1.4;
const SHAKE_FAR: f64 = 6.0;
const SHAKE_DEGREES: f32 = 2.5;
const SHAKE_SHIFT: f32 = 12.0;
const SHAKE_SECONDS: f64 = 0.35;

/// **Fires where brands land** (item 13, the owner's go for the round of
/// four): one brand in [`GROUND_FIRE_SHARE`] starts a small fire where it
/// comes down (item 9's fire, 1.2 to 2.2 m across), burning 5 to 10 s,
/// catching and dying down over [`GROUND_FIRE_EASE`]; the main blast's
/// first [`GROUND_FIRE_LIGHTS`] each light the ground round them.
const GROUND_FIRE_SHARE: f64 = 0.3;
const GROUND_FIRE_EASE: f64 = 0.8;
const GROUND_FIRE_LIGHTS: usize = 4;
/// The most ground fires kept past their blasts (ADR 0122); the oldest go
/// first.
const MAX_GROUND_FIRES: usize = 96;
/// **The shockwave**: a ring of dust racing out along the ground to this
/// many times the fireball's width, for a blast within this many of its
/// widths of the ground.
const SHOCK_REACH: f32 = 4.0;
const SHOCK_HIGH: f64 = 0.8;
/// **A stomped vehicle's ring of dust** (the owner, 2026-10-28: "a small
/// smoke/dust shockwave that expands out from any vehicle that is stomped
/// on"): racing out to this many world units across, the shockwave's
/// SHOCK_LIFE (0.9 s, `plumes.wgsl`); its blast's own is 10 m.
const STOMP_SHOCK: f32 = 900.0;
/// How long a stomp's ring is kept, seconds: past its life in the shader.
const STOMP_SHOCK_KEPT: f64 = 1.2;
/// **The spark shower**: so many hot sparks a brand, flung fast and
/// burning out in a quarter to three quarters of a second.
const SPARKS_PER_BRAND: u32 = 2;

/// **`MERCS_DEBRIS_COST_OFF`**: a measuring lever, a list of `trails`,
/// `flames`, `blasts`, `fires`, `dust`, `marks`, `pieces` and `chunks` (a
/// heavy hit's chunks and their dust, [`chunks`]) left out, to
/// find what the debris's cost is spent on. Empty: everything drawn.
/// `pieces` is a throw's meshes, its flash streaks and its sparks; `shards`
/// leaves out the meshes alone and `streaks` the streaks and sparks alone
/// (the Mali lane's third session).
fn cost_off() -> &'static str {
    static OFF: OnceLock<String> = OnceLock::new();
    OFF.get_or_init(|| std::env::var("MERCS_DEBRIS_COST_OFF").unwrap_or_default())
}

/// **`MERCS_TRAIL_STEP=<seconds>`** (the M2's cost, 2026-10-28: the trails
/// were about 15 ms of a heavy fight's 47): a puff left every so many
/// seconds rather than [`TRAIL_STEP`]'s, 0.03 to 0.5, each covering what
/// the puffs it stands for covered together ([`trail_cover`]), so the
/// trail's density holds and only its grain changes. Unset, as before.
fn trail_step() -> f64 {
    static STEP: OnceLock<f64> = OnceLock::new();
    *STEP.get_or_init(|| {
        std::env::var("MERCS_TRAIL_STEP")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map_or(TRAIL_STEP, |v| v.clamp(0.03, 0.5))
    })
}

/// **`MERCS_TRAIL_FLOOR=<cover>`** (the same): a puff thinner than this, 0
/// to 0.2, is left out. The oldest puffs are the widest and the thinnest:
/// past 90% of [`TRAIL_SECONDS`] they are under 2% and about a sixth of
/// the trails' area on the screen. Unset, 0: every puff drawn.
fn trail_floor() -> f64 {
    static FLOOR: OnceLock<f64> = OnceLock::new();
    *FLOOR.get_or_init(|| {
        std::env::var("MERCS_TRAIL_FLOOR")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map_or(0.0, |v| v.clamp(0.0, 0.2))
    })
}

/// **`MERCS_TRAIL_SPACING=<share>[,<cap>]`** (the owner's choice of the
/// M2's trails, 2026-10-28): a puff left once its source has gone
/// `share` of a new puff's width from the last one, or `cap` seconds
/// (0.24 unset) have passed, on [`TRAIL_STEP`]'s grid from the source's
/// first moment, each covering what the grid's puffs it stands for covered
/// together ([`trail_cover`]). A fast fragment keeps a puff every step, as
/// before; a slow one, or a part smouldering where it lies, leaves far
/// fewer, where time's spacing ([`trail_step`]) beaded the fast trails
/// into dots. Unset: the time's spacing.
fn trail_spacing() -> Option<(f64, f64)> {
    static SPACING: OnceLock<Option<(f64, f64)>> = OnceLock::new();
    *SPACING.get_or_init(|| {
        let value = std::env::var("MERCS_TRAIL_SPACING").ok()?;
        let mut parts = value.split(',').map(|v| v.trim().parse::<f64>().ok());
        let share = parts.next().flatten().filter(|v| v.is_finite())?;
        let cap = parts
            .next()
            .flatten()
            .filter(|v| v.is_finite())
            .unwrap_or(0.24);
        Some((share.clamp(0.05, 2.0), cap.clamp(TRAIL_STEP, 1.0)))
    })
}

/// **Where a distance-spaced trail leaves its puffs** ([`trail_spacing`]):
/// of the grid's places so far, oldest first, the indices of those that
/// leave one and how many of the grid's puffs each stands for. `width` is
/// a new puff's; `at(k)` the source at grid step `k`, `None` when nothing
/// stood there.
fn spaced(
    steps: u32,
    width: f64,
    (share, cap): (f64, f64),
    at: impl Fn(u32) -> Option<[f64; 3]>,
) -> Vec<(u32, u32)> {
    let mut kept = Vec::new();
    let mut last: Option<(u32, [f64; 3])> = None;
    let mut standing = 0u32;
    let reach = share * width;
    let cap_steps = cap / TRAIL_STEP - 1e-9;
    for k in 0..steps {
        let Some(p) = at(k) else {
            continue;
        };
        standing += 1;
        let leaves = last.is_none_or(|(at_k, q)| {
            let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            d >= reach || f64::from(k - at_k) >= cap_steps
        });
        if leaves {
            kept.push((k, standing));
            last = Some((k, p));
            standing = 0;
        }
    }
    kept
}

/// **A trail's puff's cover at `age`**: [`TRAIL_COVER`]'s swell and fade,
/// standing for `standing` of [`TRAIL_STEP`]'s puffs (`1 − (1 − c)^n`,
/// what `n` such puffs over one another cover); `None` under
/// [`trail_floor`]. Standing for one, the cover as before.
fn trail_cover(age: f64, standing: f64) -> Option<f64> {
    let share = age / TRAIL_SECONDS;
    let one = TRAIL_COVER * (age / 0.1).min(1.0) * (1.0 - share).max(0.0).powf(1.5);
    #[allow(clippy::float_cmp)]
    let cover = if standing == 1.0 {
        one
    } else {
        1.0 - (1.0 - one).powf(standing)
    };
    (cover >= trail_floor()).then_some(cover)
}

/// **A trail's puffs** at `seconds`, from a path `at(time)` (`None`
/// where there was nothing then): each puff's place, across and cover,
/// newest first.
fn trail(
    seconds: f64,
    size: f64,
    at: impl Fn(f64) -> Option<[f64; 3]>,
) -> Vec<([f64; 3], f64, f64)> {
    let mut puffs = Vec::new();
    let puff = |left: f64, standing: f64, p: [f64; 3]| {
        let age = seconds - left;
        let share = age / TRAIL_SECONDS;
        trail_cover(age, standing).map(|cover| {
            (
                [p[0], p[1] + 60.0 * age, p[2]],
                size * (1.5 + 7.0 * share.sqrt()),
                cover,
            )
        })
    };
    if let Some(spacing) = trail_spacing() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = (seconds / TRAIL_STEP).floor() as u32 + 1;
        let left = |k: u32| f64::from(k) * TRAIL_STEP;
        let kept = spaced(steps, size * 1.5, spacing, |k| at(left(k)));
        for &(k, standing) in kept.iter().rev() {
            if seconds - left(k) >= TRAIL_SECONDS {
                break;
            }
            if let Some(p) = at(left(k))
                && let Some(made) = puff(left(k), f64::from(standing), p)
            {
                puffs.push(made);
            }
        }
        return puffs;
    }
    let step = trail_step();
    let newest = (seconds / step).floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = (TRAIL_SECONDS / step) as u32;
    for k in 0..count {
        let left = (newest - f64::from(k)) * step;
        let age = seconds - left;
        if left < 0.0 || age >= TRAIL_SECONDS {
            break;
        }
        let Some(p) = at(left) else {
            continue;
        };
        if let Some(made) = puff(left, step / TRAIL_STEP, p) {
            puffs.push(made);
        }
    }
    puffs
}

/// **Past [`MAX_BLASTS`] the oldest explosions go first, but never a
/// nuke**: its own sweep's kills raise more than the most held within
/// seconds (gra1scn1's raised 64 by 15 s).
fn make_room(blasts: &mut Vec<Blast>) {
    let mut excess = blasts.len().saturating_sub(MAX_BLASTS);
    // The refused impacts' echoes first, then any but a nuke.
    for echoes_only in [true, false] {
        blasts.retain(|blast| {
            let goes = excess > 0 && !blast.nuke && (blast.echo || !echoes_only);
            excess -= usize::from(goes);
            !goes
        });
    }
}

/// **Whether an impact the effect pool refused is drawn** under the debris
/// `on` ([`REFUSED_LEVER`]), said once.
fn refused_drawn(on: bool) -> bool {
    if !on {
        return false;
    }
    let drawn =
        !std::env::var(REFUSED_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("hidden"));
    if drawn {
        println!(
            "debris: an impact whose card the effect pool refused (a fourth within 5 m, or no free slot) still explodes, without brands, light or shake ({REFUSED_LEVER}=hidden for none)"
        );
    } else {
        println!(
            "debris: an impact whose card the effect pool refused draws nothing, as before ({REFUSED_LEVER}=hidden)"
        );
    }
    drawn
}

/// **Whether a missile's card at `p` is a burning wreck's pop**: a wreck
/// still burning within [`POP_REACH`] of it.
fn burning_wreck_near(runtime: &MissionRuntime, p: mercs_sim::movement::Vector3) -> bool {
    runtime.effects.wrecks().iter().any(|wreck| {
        wreck.remaining_ticks > 0
            && (wreck.position.x - p.x).hypot(wreck.position.z - p.z) < POP_REACH
    })
}

/// **The step's impacts whose terminal effect the pool refused**: each
/// impact of an explosion's index ([`explosion_of`]) that no new card of
/// that index stands at (within a unit: the spawner places a card at the
/// impact's own point), the cards `placed` matched one to one, so two
/// impacts at one point with one card between them leave one refused.
#[must_use]
pub fn refused_impacts<'a>(
    impacts: &'a [mercs_sim::projectiles::Impact],
    placed: &[(usize, mercs_sim::movement::Vector3)],
) -> Vec<&'a mercs_sim::projectiles::Impact> {
    let mut taken = vec![false; placed.len()];
    let mut refused = Vec::new();
    for impact in impacts {
        if impact.impact_effect < 0 {
            continue;
        }
        #[allow(clippy::cast_sign_loss)]
        let index = (impact.impact_effect & 0xFF) as usize;
        if explosion_of(index).is_none() {
            continue;
        }
        let p = impact.position;
        let card = placed.iter().enumerate().position(|(k, &(of, at))| {
            !taken[k]
                && of == index
                && (at.x - p.x).powi(2) + (at.y - p.y).powi(2) + (at.z - p.z).powi(2) < 1.0
        });
        match card {
            Some(k) => taken[k] = true,
            None => refused.push(impact),
        }
    }
    refused
}

/// **Which of the step's impacts a card of their own effect answers** (a
/// new card of the impact's index within a unit of its point: the spawner
/// places a card at the impact's own point), the cards `placed` matched one
/// to one. A burst's impacts (its cards stand a burst's reach about) are
/// left to their own match: `false`.
#[must_use]
pub fn matched_cards(
    impacts: &[mercs_sim::projectiles::Impact],
    placed: &[(usize, mercs_sim::movement::Vector3)],
) -> Vec<bool> {
    let mut taken = vec![false; placed.len()];
    impacts
        .iter()
        .map(|impact| {
            if impact.impact_effect < 0 {
                return false;
            }
            #[allow(clippy::cast_sign_loss)]
            let index = (impact.impact_effect & 0xFF) as usize;
            if index == BURST_INDEX {
                return false;
            }
            let p = impact.position;
            let card = placed.iter().enumerate().position(|(k, &(of, at))| {
                !taken[k]
                    && of == index
                    && (at.x - p.x).powi(2) + (at.y - p.y).powi(2) + (at.z - p.z).powi(2) < 1.0
            });
            card.is_some_and(|k| {
                taken[k] = true;
                true
            })
        })
        .collect()
}

/// The explosion Enhanced draws for effect `index`, if it draws one: its
/// width, height, whether electric, and its brands.
#[must_use]
pub fn explosion_of(index: usize) -> Option<(f32, f32, bool, u32)> {
    EXPLOSIONS
        .iter()
        .find(|(i, ..)| *i == index)
        .map(|&(_, width, height, electric, brands)| (width, height, electric, brands))
}

/// **An explosion drawn**: where, the ground under it, its fireball across
/// and its smoke's rise, whether electric or a nuke, its burning brands, the fall,
/// when, and whether the player has seen it lately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    pub at: [f64; 3],
    pub ground: f64,
    pub width: f32,
    pub height: f32,
    pub electric: bool,
    pub nuke: bool,
    /// An autocannon's shell, its sparks drawn with it.
    pub shell: bool,
    /// A Gauss slug's strike: the way its fragments go on, what it struck.
    pub gauss: Option<GaussStrike>,
    pub brands: u32,
    pub gravity: f64,
    pub tick: i32,
    pub seen: i32,
    pub culled: bool,
    /// **When and where each brand lands** (round six, [`Blast::settle`]):
    /// the seconds its fall takes to meet the ground and that ground's
    /// height, brand by brand; `None`, every brand on `ground` (as before,
    /// `MERCS_DEBRIS_REST=hit`).
    pub lands: Option<[[f64; 2]; MOST_BRANDS]>,
    /// **An impact the effect pool refused, drawn all the same**
    /// ([`REFUSED_LEVER`]): no card stands behind it, so it throws no
    /// brands, gives no light and shakes nothing, and past the most held it
    /// goes before any explosion a card raised.
    pub echo: bool,
    /// **The normal of the surface its shot struck** (ADR 0239,
    /// [`impact_normal`]): its fire, sparks, brands, light and ring about
    /// it; `None`, about the world's up.
    pub normal: Option<[f64; 3]>,
}

/// The most brands an explosion throws (the nuke's).
pub const MOST_BRANDS: usize = 32;

impl Blast {
    /// **Each brand lands where its fall meets the ground** (round six;
    /// the owner: the fire motes "find the correct floor position when
    /// falling to the ground"): `height(x, z, over)`, the highest surface
    /// under `(x, z)` no higher than `over`, 4 m over the explosion, along
    /// its fall ([`meet`]), not the ground under the explosion for every
    /// brand.
    pub fn settle(&mut self, height: impl Fn(f64, f64, f64) -> f64) {
        let over = self.at[1].max(self.ground) + REST_OVER;
        let mut lands = [[0.0, self.ground]; MOST_BRANDS];
        for n in 0..self.brands.min(MOST_BRANDS as u32) {
            let (v, ..) = self.flight_from(n, self.ground);
            lands[n as usize] = meet(self.gravity, self.ground, self.at, v, 0.0, &|x, z| {
                height(x, z, over)
            });
        }
        self.lands = Some(lands);
    }

    /// When and on what ground brand `n` lands, where [`Self::settle`]
    /// found it.
    fn landing(&self, n: u32) -> Option<[f64; 2]> {
        self.lands.and_then(|lands| lands.get(n as usize).copied())
    }

    /// The ground brand `n` lands on.
    fn land(&self, n: u32) -> f64 {
        self.landing(n).map_or(self.ground, |[_, ground]| ground)
    }

    /// **Brand `n` `seconds` after the explosion**: its ember (the stone
    /// mesh's rows, and its glow) and, while it flies, its flame trailing
    /// back along its way (a [`PlumeKind::Streak`]: where its head is,
    /// its length and thickness, and its way); `None` once the ember is
    /// out. Part of the explosion's own fire, not a piece of
    /// what was struck: thrown hard up and out with the fireball's scale,
    /// falling at the map's gravity, its ember cooling where it lands.
    /// **Brand `n`'s flight**: its velocity, when it lands, its ember's
    /// size, and where it is `seconds` after the explosion (down where it
    /// landed after).
    fn flight(&self, n: u32) -> ([f64; 3], f64, f64) {
        let (v, landed, size) = self.flight_from(n, self.ground);
        match self.landing(n) {
            Some([when, _]) => (v, when, size),
            None => (v, landed, size),
        }
    }

    /// [`Self::flight`] down to `ground`.
    fn flight_from(&self, n: u32, ground: f64) -> ([f64; 3], f64, f64) {
        #[allow(clippy::cast_sign_loss)]
        let r = |channel: u32| unit(self.tick as u32 ^ 0xB4A7_0000, n, channel);
        let scale = (f64::from(self.width) / 350.0).sqrt().clamp(1.0, 2.2);
        let bearing = r(1) * std::f64::consts::TAU;
        let rise = 0.25 + 0.7 * r(2);
        let flat = (1.0 - rise * rise).sqrt();
        let speed = (700.0 + 1_300.0 * r(3)) * scale;
        // Up and out about the surface struck (ADR 0239).
        let v = turn_up(
            self.normal,
            [bearing.cos() * flat, rise, bearing.sin() * flat].map(|c| c * speed),
        );
        let landed = fall_seconds(self.gravity, self.at[1], v[1], ground);
        (v, landed, (6.0 + 8.0 * r(4)) * scale)
    }

    /// Where a brand flying at `v` is `seconds` after the explosion, down
    /// where it landed (at `landed` seconds) after.
    fn flown(&self, v: [f64; 3], landed: f64, seconds: f64) -> [f64; 3] {
        let (g, t) = (self.gravity, seconds.min(landed));
        let y = self.at[1] + v[1] * t - 0.5 * g * t * t;
        [
            self.at[0] + v[0] * t,
            // Where it lands found (round six): on that ground once down;
            // as before, never under the ground under the explosion.
            if self.lands.is_some() {
                y
            } else {
                y.max(self.ground)
            },
            self.at[2] + v[2] * t,
        ]
    }

    /// **Brand `n`'s ground fire**, if it starts one, `seconds` after the
    /// explosion: where (on the ground it landed on), across and high, and
    /// how much of it is burning (catching and dying down); `None` when it
    /// starts none, or before or after it burns.
    #[must_use]
    pub fn ground_fire(&self, n: u32, seconds: f64) -> Option<([f64; 3], f32, f32, f32)> {
        #[allow(clippy::cast_sign_loss)]
        let r = |channel: u32| unit(self.tick as u32 ^ 0x0F12_E000, n, channel);
        if r(1) >= GROUND_FIRE_SHARE || seconds < 0.0 {
            return None;
        }
        let (v, landed, _) = self.flight(n);
        let burns = 5.0 + 5.0 * r(2);
        let t = seconds - landed;
        if !(0.0..burns).contains(&t) {
            return None;
        }
        let burning = (t / GROUND_FIRE_EASE)
            .min((burns - t) / GROUND_FIRE_EASE)
            .min(1.0);
        let at = self.flown(v, landed, landed);
        #[allow(clippy::cast_possible_truncation)]
        Some((
            [at[0], self.land(n), at[2]],
            (120.0 + 100.0 * r(3)) as f32,
            (300.0 + 250.0 * r(4)) as f32,
            burning as f32,
        ))
    }

    /// **Brand `n`'s ground fire going out** (ADR 0122), if it starts one:
    /// [`Self::ground_fire`]'s, in ticks, with its seed ([`GroundFire`]).
    fn ground_fire_out(&self, n: u32) -> Option<GroundFire> {
        #[allow(clippy::cast_sign_loss)]
        let r = |channel: u32| unit(self.tick as u32 ^ 0x0F12_E000, n, channel);
        if r(1) >= GROUND_FIRE_SHARE {
            return None;
        }
        let (v, landed, _) = self.flight(n);
        let burns = 5.0 + 5.0 * r(2);
        let at = self.flown(v, landed, landed);
        #[allow(clippy::cast_possible_truncation)]
        let ticks = |seconds: f64| self.tick + (seconds * STEPS_PER_SECOND).round() as i32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(GroundFire {
            at: [at[0], self.land(n), at[2]],
            width: (120.0 + 100.0 * r(3)) as f32,
            height: (300.0 + 250.0 * r(4)) as f32,
            lit: ticks(landed),
            out: ticks(landed + burns),
            seed: self.tick as u32 ^ n << 4,
            from: self.tick,
            main: self.brands >= 6,
        })
    }

    /// Its brands' ground fires going out ([`Self::ground_fire_out`]).
    fn ground_fires_out(&self) -> impl Iterator<Item = GroundFire> + '_ {
        (0..self.brands).filter_map(|n| self.ground_fire_out(n))
    }

    /// **Spark `n` of the shower** `seconds` after the explosion: the
    /// streak mesh's rows along its flight and its glow; `None` once out.
    #[must_use]
    pub fn spark(&self, n: u32, seconds: f64) -> Option<([[f64; 4]; 3], f32)> {
        #[allow(clippy::cast_sign_loss)]
        let r = |channel: u32| unit(self.tick as u32 ^ 0x5DA2_0000, n, channel);
        let lasts = 0.25 + 0.5 * r(1);
        if !(0.0..lasts).contains(&seconds) {
            return None;
        }
        let scale = (f64::from(self.width) / 350.0).sqrt().clamp(1.0, 2.2);
        let bearing = r(2) * std::f64::consts::TAU;
        let rise = -0.1 + 1.0 * r(3);
        let flat = (1.0 - rise * rise).max(0.0).sqrt();
        let speed = (1_500.0 + 2_000.0 * r(4)) * scale;
        let v0 = [bearing.cos() * flat, rise, bearing.sin() * flat].map(|c| c * speed);
        let g = self.gravity;
        let at = [
            self.at[0] + v0[0] * seconds,
            self.at[1] + v0[1] * seconds - 0.5 * g * seconds * seconds,
            self.at[2] + v0[2] * seconds,
        ];
        let v = [v0[0], v0[1] - g * seconds, v0[2]];
        let pace = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        let d = v.map(|c| c / pace);
        let x = {
            let c = [d[1], -d[0], 0.0];
            let l = (c[0] * c[0] + c[1] * c[1]).sqrt().max(1e-9);
            [c[0] / l, c[1] / l, 0.0]
        };
        let z = [
            x[1] * d[2] - x[2] * d[1],
            x[2] * d[0] - x[0] * d[2],
            x[0] * d[1] - x[1] * d[0],
        ];
        let length = (pace * 0.03).clamp(15.0, 90.0);
        let rows = std::array::from_fn(|i| [x[i] * 2.5, d[i] * length, z[i] * 2.5, at[i]]);
        #[allow(clippy::cast_possible_truncation)]
        let glow = (6.0 * (1.0 - seconds / lasts)) as f32;
        Some((rows, glow))
    }

    /// **Brand `n`'s smoke** `seconds` after the explosion: thick and
    /// murky where it has flown, and smouldering a while where it lies
    /// ([`trail`]).
    #[must_use]
    pub fn brand_smoke(&self, n: u32, seconds: f64) -> Vec<([f64; 3], f64, f64)> {
        if seconds < 0.0 {
            return Vec::new();
        }
        let (v, landed, size) = self.flight(n);
        trail(seconds, size * 2.0, |t| {
            (t <= landed + SMOULDER_SECONDS).then(|| self.flown(v, landed, t))
        })
    }

    /// **The explosion's light** `seconds` after it, at the clock's
    /// `clock` seconds: the flash, then the fireball's dying away; `None`
    /// once out or before it.
    #[must_use]
    pub fn light(&self, seconds: f64, falloff: bool) -> Option<mercs_render::raster::PointLight> {
        if seconds < 0.0 {
            return None;
        }
        if self.gauss.is_some() {
            // A hard white-blue flash, no fire behind it.
            let s = seconds / GAUSS_LIGHT_SECONDS;
            if s >= 1.0 {
                return None;
            }
            #[allow(clippy::cast_possible_truncation)]
            return Some(mercs_render::raster::PointLight {
                position: mercs_render::math::Vec3::new(
                    self.at[0] as f32,
                    (self.at[1] + 100.0) as f32,
                    self.at[2] as f32,
                ),
                radius: LIGHT_REACH[0],
                colour: LIGHT_ELECTRIC.map(|c| c * 3.0 * (1.0 - s as f32)),
                falloff,
            });
        }
        if self.nuke {
            // Blinding, then the fireball's light rising with it and
            // flickering as it dies away.
            let s = (seconds / NUKE_FLASH_SECONDS).min(1.0);
            #[allow(clippy::cast_sign_loss)]
            let flicker = erratic(self.tick as u32, seconds).sqrt();
            #[allow(clippy::cast_possible_truncation)]
            let strength = NUKE_FLASH_LIGHT * ((1.0 - s) * (1.0 - s)) as f32
                + FIRE_LIGHT * 2.0 * (-seconds / NUKE_FIRE_SECONDS).exp() as f32 * flicker;
            if strength < 0.02 {
                return None;
            }
            let rise = 1.0 - (-seconds / 9.0).exp();
            #[allow(clippy::cast_possible_truncation)]
            return Some(mercs_render::raster::PointLight {
                position: mercs_render::math::Vec3::new(
                    self.at[0] as f32,
                    (self.at[1]
                        + f64::from(self.width) * 0.35 * (1.0 - rise)
                        + f64::from(self.height) * 0.8 * rise) as f32,
                    self.at[2] as f32,
                ),
                radius: NUKE_LIGHT_REACH,
                colour: LIGHT_WARM.map(|c| c * strength),
                falloff,
            });
        }
        let scale = (f64::from(self.width) / 350.0).sqrt().clamp(1.0, 3.0);
        // A PPC's flash fades over half a second, as its flash's puffs do
        // (`plumes.wgsl`'s PPC_FLASH_LIFE), stronger than a fire's.
        let flash = if self.electric {
            let s = (seconds / PPC_FLASH_SECONDS).min(1.0);
            1.4 * (1.0 - s) * (1.0 - s)
        } else {
            (1.0 - seconds / FLASH_LIGHT_SECONDS).max(0.0)
        };
        // The flash steady, the fire behind it flickering; a PPC's
        // holding on longer and flickering harder (the owner, the impacts'
        // video: "a longer flickering blue light").
        let (decay, flicker) = if self.electric {
            #[allow(clippy::cast_sign_loss)]
            let f = erratic(self.tick as u32, seconds).powf(ELECTRIC_FLICKER) * 1.4;
            (ELECTRIC_LIGHT_SECONDS, f)
        } else {
            #[allow(clippy::cast_sign_loss)]
            (0.5 * scale, erratic(self.tick as u32, seconds))
        };
        #[allow(clippy::cast_possible_truncation)]
        let strength =
            FLASH_LIGHT * flash as f32 + FIRE_LIGHT * (-seconds / decay).exp() as f32 * flicker;
        if strength < 0.02 {
            return None;
        }
        let colour = if self.electric {
            LIGHT_ELECTRIC
        } else {
            LIGHT_WARM
        };
        // Over the fireball's middle, out from the surface struck (ADR 0239).
        let out = turn_up(self.normal, [0.0, f64::from(self.width) * 0.3, 0.0]);
        #[allow(clippy::cast_possible_truncation)]
        Some(mercs_render::raster::PointLight {
            position: mercs_render::math::Vec3::new(
                (self.at[0] + out[0]) as f32,
                (self.at[1] + out[1]) as f32,
                (self.at[2] + out[2]) as f32,
            ),
            radius: (self.width * 3.5).clamp(LIGHT_REACH[0], LIGHT_REACH[1]),
            colour: colour.map(|c| c * strength),
            falloff,
        })
    }

    #[must_use]
    #[allow(clippy::type_complexity)]
    pub fn brand(
        &self,
        n: u32,
        seconds: f64,
    ) -> Option<(
        ([[f64; 4]; 3], f32),
        Option<([f64; 3], f32, f32, PlumeKind)>,
    )> {
        if seconds < 0.0 {
            return None;
        }
        #[allow(clippy::cast_sign_loss)]
        let r = |channel: u32| unit(self.tick as u32 ^ 0xB4A7_0000, n, channel);
        let (v, landed, size) = self.flight(n);
        let g = self.gravity;
        let t = seconds.min(landed);
        let at = self.flown(v, landed, seconds);
        let flying = seconds < landed;
        // Burning while it flies, an ember cooling once down: hot enough to
        // glow orange-yellow, not so hot it whitens.
        let glow = if flying {
            2.5 * (-seconds / 2.0).exp() + 1.5
        } else {
            1.5 * (-(seconds - landed) / (EMBER_SECONDS / 3.0)).exp()
        };
        if !flying && seconds - landed > EMBER_SECONDS {
            return None;
        }
        let m = matrix(about(
            [r(5) - 0.5, r(6) - 0.5, r(7) - 0.5],
            r(8) * 6.0 + t * 8.0,
        ));
        let ember =
            std::array::from_fn(|i| [m[i][0] * size, m[i][1] * size, m[i][2] * size, at[i]]);
        #[allow(clippy::cast_possible_truncation)]
        let ember = (ember, glow as f32);
        if !flying {
            return Some((ember, None));
        }
        // The flame: from the ember back along its way, as long as a tenth
        // of a second's flight, a little thicker than the ember, dying
        // down as the brand cools.
        let u = [v[0], v[1] - g * t, v[2]];
        let pace = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-9);
        let bearing = u[2].atan2(u[0]).rem_euclid(std::f64::consts::TAU);
        let climb = (u[1] / pace).clamp(-1.0, 1.0).asin();
        let cooling = (glow / 4.0).clamp(0.3, 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let flame = (
            at,
            (pace * 0.1).clamp(40.0, 300.0) as f32,
            (size * 2.5 * cooling) as f32,
            PlumeKind::Streak {
                bearing: ((bearing / std::f64::consts::TAU * 4096.0) as u16) & 0xFFF,
                climb: (climb / std::f64::consts::FRAC_PI_2 * 1024.0) as i16,
            },
        );
        Some((ember, Some(flame)))
    }
}

/// How long after its throw a thrown part's copy lies before it sinks
/// away, and the most copies held.
pub const GHOST_SECONDS: f64 = 25.0;
pub const MAX_GHOSTS: usize = 128;
/// A part let go with no more than this many ticks left ran out its
/// time; one let go with more was shot apart.
const RAN_OUT: i32 = 5;
/// The fewest and most chunks a static object's removal throws.
pub const RUBBLE: [u32; 2] = [24, 120];
/// A building's colours where its faces say nothing (sRGB).
pub const CONCRETE: [u8; 3] = [128, 124, 116];
/// How far over the ground a burst may be and still be on it (1.5 m).
const ON_GROUND: f64 = 150.0;
/// A death this far over the ground or less (a Mech's middle, a vehicle's)
/// blasts and lights the cover under it.
const DEATH_OVER_COVER: f64 = 1_200.0;
/// A shell's burst this wide or wider has a crater of its own (an AC/10's
/// and an AC/20's, [`SHELLS`]); a narrower one clears the cover as a
/// crater this share of its width in radius would.
const SHELL_CRATERS: f32 = 300.0;
const SHELL_CLEAR: f64 = 0.4;
/// The soil where the floor's image says nothing (sRGB).
const SOIL: [u8; 3] = [120, 100, 78];
/// How far off a throw is still drawn, world units (300 m).
const REACH: f64 = 30_000.0;
/// The fall at one gravity, world units a second squared (9.8 m/s²).
const GRAVITY: f64 = 980.0;
const STEPS_PER_SECOND: f64 = 181.0;
/// The stone meshes' variants, then the plates', then the spark's streak.
const STONES: u32 = 4;
const PLATES: u32 = 2;
const STREAK: u32 = STONES + PLATES;
/// The shards and sparks answering one card that struck a Mech.
pub const SHARDS_PER_CARD: u32 = 3;
pub const SPARKS_PER_CARD: u32 = 5;
/// Bare steel, where a shard shows no paint (sRGB).
const STEEL: [f32; 3] = [0.47, 0.48, 0.5];
/// A shard's paint where the Mech has no scheme (sRGB).
pub const PLAIN_PAINT: [u8; 3] = [104, 108, 96];
/// How long a plate takes to settle flat once still.
const SETTLE_SECONDS: f64 = 0.2;
/// What the device's set is held under when no dressing holds it.
const KEY: u64 = 0xDEB4_15C0_0000_0013;

/// Whether Enhanced's pieces stand in for the cards: not under Classic's
/// look, nor with [`LEVER`] at `cards`.
#[must_use]
pub fn chosen(presentation: &mercs_campaign::ruleset::Presentation) -> bool {
    !crate::dressing::classic_look(presentation)
        && !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("cards"))
}

/// **`surface` struck at `at`**, a Mech's armour (stood on `feet`) facing
/// away from its body's middle there; any other as it is.
#[must_use]
pub fn away_from(surface: Surface, feet: [f64; 3], at: [f64; 3]) -> Surface {
    match surface {
        Surface::Armour {
            paint,
            trim,
            burnt,
            away,
        } => {
            let (dx, dz) = (at[0] - feet[0], at[2] - feet[2]);
            let across = dx.hypot(dz);
            Surface::Armour {
                paint,
                trim,
                burnt,
                away: if across > 1.0 {
                    [dx / across, dz / across]
                } else {
                    away
                },
            }
        }
        other => other,
    }
}

/// **What a burst struck**, as the client finds it by place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Surface {
    /// The ground: clods and stones of it.
    Ground,
    /// **A Mech's armour**: its paint and a second colour of its scheme
    /// (sRGB), whether it is a wreck (scorched), and the way along the
    /// ground from its body's middle to the hit (a unit vector).
    Armour {
        paint: [u8; 3],
        trim: [u8; 3],
        burnt: bool,
        away: [f64; 2],
    },
    /// **A building's or a vehicle's face**: the object's two main colours
    /// by area (sRGB).
    Building { colours: [[u8; 3]; 2] },
    /// **A static object blown up**: its colours and its box's half
    /// extents, the throw's `at` the box's middle.
    Rubble {
        colours: [[u8; 3]; 2],
        half: [f64; 3],
    },
    /// **The ground's cover blasted clear** (ADR 0209 section 11): scraps
    /// of leaf and stalk in the leaves' colour there (sRGB, `0..1`), so
    /// many, from within `reach` of the throw's `at` on the ground.
    Cover {
        leaf: [f32; 3],
        reach: f64,
        count: u32,
    },
}

/// **One card's answer**: the card's spawn (its generation), the tick it
/// was seen, where it was thrown from, what it struck, the ground under it
/// and its colour (sRGB, `0..1`), the fall, whether it is its burst's first
/// card on the ground (which throws the dust), and whether the player has
/// seen it lately. Each piece's rest ([`Throw::settle`]): when its first
/// fall comes down, the ground it meets, the ground its bounce ends on and
/// how long that lasts, four a piece; none, every piece on `ground` (as
/// before round six, `MERCS_DEBRIS_REST=hit`).
#[derive(Debug, Clone, PartialEq)]
pub struct Throw {
    pub seed: u32,
    pub tick: i32,
    pub at: [f64; 3],
    pub surface: Surface,
    pub ground: f64,
    pub rests: Vec<[f64; 4]>,
    pub soil: [f32; 3],
    pub gravity: f64,
    pub dust: bool,
    pub seen: i32,
    pub culled: bool,
    /// **The normal of the surface its shot struck** (ADR 0239): its pieces
    /// thrown up and out about it, and its dust; `None`, the world's up.
    pub normal: Option<[f64; 3]>,
}

/// **A thrown part's recent places**, for its smoke ([`Debris::plumes`]).
#[derive(Debug, Clone, PartialEq)]
struct PartTrail {
    owner: u32,
    node: i32,
    radius: f32,
    rest: Option<i32>,
    /// Each puff's tick, place and how many of the grid's puffs it stands
    /// for ([`trail_cover`]).
    places: std::collections::VecDeque<(i32, [f64; 3], f64)>,
    /// Under [`trail_spacing`]: the last place a puff was left, and the
    /// grid's steps since.
    last: Option<(i32, [f64; 3])>,
    waiting: u32,
}

/// **A thrown part kept** after the simulation let it go: the part as it
/// lay, the tick it was thrown, and whether the player has seen it lately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ghost {
    pub part: mercs_sim::effects::ThrownPart,
    pub thrown: i32,
    pub seen: i32,
    pub culled: bool,
}

impl Ghost {
    /// **The part as drawn `tick`**: where it lay, sunk by as much of its
    /// size as the sinking has gone; `None` once sunk away.
    #[must_use]
    pub fn drawn(&self, tick: i32) -> Option<mercs_sim::effects::ThrownPart> {
        let seconds = f64::from(tick - self.thrown) / STEPS_PER_SECOND;
        let sunk = ((seconds - GHOST_SECONDS) / SINK_SECONDS).max(0.0);
        if sunk >= 1.0 || self.culled {
            return None;
        }
        let mut part = self.part;
        #[allow(clippy::cast_possible_truncation)]
        {
            part.position.y -= (sunk * f64::from(part.radius) * 2.0) as f32;
        }
        Some(part)
    }
}

/// **A blast mark** on the ground: where, the ground's rise along `x` and
/// `z` under it, when, and whether the player has seen it lately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub at: [f64; 3],
    pub width: f32,
    pub slope: [f64; 2],
    pub tick: i32,
    pub seen: i32,
    pub culled: bool,
    /// **A face too steep for its slope** (ADR 0239): the normal it lies
    /// on instead, an impact's on a face over [`STEEP`]; `None`, its slope.
    pub normal: Option<[f64; 3]>,
}

/// A mark lies on its slope up to this steep (its twelve bits hold 64
/// degrees); on a steeper face it struck, on the face's normal (ADR 0239).
const STEEP: f64 = 0.5;

/// Whether a thing last seen at `seen`, and seen now (`in_view`) or not at
/// `tick`, has gone unseen too long.
fn unseen_too_long(seen: &mut i32, in_view: bool, tick: i32) -> bool {
    if in_view {
        *seen = tick;
    }
    f64::from(tick - *seen) / STEPS_PER_SECOND > crate::dressing::splinters::UNSEEN_SECONDS
}

/// A piece's colour from an object's two (sRGB `0..1`): the first most
/// often, shaded by `shade` (both draws in `0..1`). The owner preferred
/// these, the building's own and dark, to a share of a broken wall's
/// concrete grey (buildings v2, declined; ADR 0104).
#[allow(clippy::cast_possible_truncation)]
fn material(colours: [[u8; 3]; 2], pick: f64, shade: f64) -> [f32; 3] {
    let colour = if pick < 0.7 { colours[0] } else { colours[1] };
    let shade = (0.7 + 0.4 * shade) as f32;
    colour.map(|c| f32::from(c) / 255.0 * shade)
}

/// **`MERCS_SHEET_DUST=off`**: a piece of scenery with no static behind it
/// (a terrain sheet made anew, an archive terrain mesh or face set) gives
/// its dust, chips and puffs [`CONCRETE`]'s grey, as before. Unset or
/// anything else: the colours of the faces its placement draws in the
/// archive, by their images' means (the owner's word for the Gauss rifle's
/// dust, that it be mended; ADR 0239's fourth part).
pub const SHEET_DUST_LEVER: &str = "MERCS_SHEET_DUST";

/// Whether a sheet's dust takes its own colours ([`SHEET_DUST_LEVER`]).
/// Said once.
#[must_use]
pub fn sheet_dust_coloured() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(SHEET_DUST_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        if on {
            println!(
                "debris: a sheet's or a terrain face's dust and chips in its placement's own colours ({SHEET_DUST_LEVER}=off for the grey)"
            );
        } else {
            println!("debris: a sheet's or a terrain face's dust and chips grey, as before ({SHEET_DUST_LEVER}=off)");
        }
        on
    })
}

/// **The faces the placement of scenery piece `index` draws** in the
/// archive (`MissionWorld::scenery_keys`, `placement_faces`): a sheet's
/// colours where it has no static ([`SHEET_DUST_LEVER`]); none where the
/// world names no placement for it. A remade sheet's further chunks
/// ([`sheet_owner`]) are its placement's.
#[must_use]
pub fn placement_faces<'a>(
    world: &'a mercs_app::world::MissionWorld,
    scenery: &[mercs_sim::projectiles::Target],
    index: usize,
) -> &'a [mercs_render::raster::Face] {
    let index = sheet_owner(scenery, world.scenery_keys.len(), index).unwrap_or(index);
    world
        .scenery_keys
        .get(index)
        .and_then(|key| world.placement_faces.get(key))
        .and_then(|range| world.faces.get(range.clone()))
        .unwrap_or_default()
}

/// **The piece of the world's scenery a remade sheet's chunk stands for**
/// (`mercs_app::sheet_collision::install`): a sheet's first chunk takes its
/// original's place among the world's `keyed` pieces; its further chunks
/// follow every piece there is, their polygons appended after the first's,
/// sheet by sheet. So a piece past the keyed ones is the chunk of the keyed
/// piece whose polygons start last at or before its own. `index` itself if
/// keyed; `None` for a piece with no polygons.
#[must_use]
pub fn sheet_owner(
    scenery: &[mercs_sim::projectiles::Target],
    keyed: usize,
    index: usize,
) -> Option<usize> {
    if index < keyed {
        return Some(index);
    }
    let start = scenery.get(index)?.polygons?.start;
    scenery
        .iter()
        .take(keyed)
        .enumerate()
        .filter_map(|(k, piece)| Some((k, piece.polygons?.start)))
        .filter(|(_, s)| *s <= start)
        .max_by_key(|(_, s)| *s)
        .map(|(k, _)| k)
}

/// **The statics' colours, remembered**: each static's two main colours
/// by its handle, and each image's mean by its index; and each piece of
/// scenery with no static's by its index ([`SHEET_DUST_LEVER`]).
#[derive(Debug, Default)]
pub struct Colours {
    pub statics: std::collections::HashMap<u16, [[u8; 3]; 2]>,
    pub means: std::collections::HashMap<usize, Option<[u8; 3]>>,
    pub sheets: std::collections::HashMap<usize, [[u8; 3]; 2]>,
}

/// **An object's two main colours**, by the area of the faces wearing
/// them: each face's image's mean (`means` holds them by image), or its
/// own albedo where it has none; colours a sixteenth of a step apart are
/// one. [`CONCRETE`] where there are no faces.
pub fn face_colours<'a>(
    faces: impl Iterator<Item = &'a mercs_render::raster::Face>,
    images: &[mercs_render::texture::Texture],
    means: &mut std::collections::HashMap<usize, Option<[u8; 3]>>,
) -> [[u8; 3]; 2] {
    let mut areas: BTreeMap<[u8; 3], (f64, [f64; 3])> = BTreeMap::new();
    for face in faces {
        let colour = face
            .image
            .and_then(|i| {
                *means
                    .entry(i)
                    .or_insert_with(|| images.get(i).and_then(mean_colour))
            })
            .unwrap_or(face.albedo);
        let p = &face.positions;
        let mut area = 0.0;
        for k in 1..face.corners.saturating_sub(1) {
            let less = |u: mercs_render::math::Vec3, w: mercs_render::math::Vec3| {
                mercs_render::math::Vec3::new(u.x - w.x, u.y - w.y, u.z - w.z)
            };
            let (a, b) = (less(p[k], p[0]), less(p[k + 1], p[0]));
            let c = a.cross(b);
            area += 0.5 * f64::from(c.dot(c).sqrt());
        }
        let bucket = colour.map(|c| c >> 4);
        let entry = areas.entry(bucket).or_default();
        entry.0 += area;
        for (sum, c) in entry.1.iter_mut().zip(colour) {
            *sum += area * f64::from(c);
        }
    }
    let mut ranked: Vec<(f64, [f64; 3])> = areas.into_values().filter(|(a, _)| *a > 0.0).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mean = |(area, sum): &(f64, [f64; 3])| sum.map(|s| (s / area).round() as u8);
    match ranked.as_slice() {
        [] => [CONCRETE; 2],
        [one] => [mean(one); 2],
        [one, two, ..] => [mean(one), mean(two)],
    }
}

/// **The mean colour of an image**, over its texels that are drawn at all.
#[must_use]
pub fn mean_colour(texture: &mercs_render::texture::Texture) -> Option<[u8; 3]> {
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for texel in texture.texels.iter().filter(|t| t[3] > 0) {
        for (s, c) in sum.iter_mut().zip(texel) {
            *s += u64::from(*c);
        }
        count += 1;
    }
    #[allow(clippy::cast_possible_truncation)]
    (count > 0).then(|| sum.map(|s| (s / count) as u8))
}

/// **The mean colour of an image as it is drawn**: [`mean_colour`]'s where
/// that is one; and of an image that carries no alpha
/// ([`mercs_render::texture::Texture::carries_alpha`]: a record of mode 0
/// leaves the channel unset, so every texel's alpha reads zero and the image
/// is drawn opaque) the mean over every texel. `GRASS00` and `ASPHALT0` are
/// such floors (bet1scn1 to bet5scn1, dou1scn1, the arenas): to
/// [`mean_colour`] they have no colour at all, and dou1scn1's mountains made
/// anew drew with no cover and none of the mountains' look for it (the
/// owner's checklist 30: "dou1scn1 still needs to have it's mountains updated
/// to use the updated 'ground on mountains' technique"). The sheets' cover
/// reads this one; the debris' soil and the low cover's ground keep
/// [`mean_colour`], whose `None` there is the look approved on bet1scn1.
#[must_use]
pub fn mean_colour_drawn(texture: &mercs_render::texture::Texture) -> Option<[u8; 3]> {
    if let Some(mean) = mean_colour(texture) {
        return Some(mean);
    }
    if texture.carries_alpha() || texture.texels.is_empty() {
        return None;
    }
    let mut sum = [0u64; 3];
    for texel in &texture.texels {
        for (s, c) in sum.iter_mut().zip(texel) {
            *s += u64::from(*c);
        }
    }
    let count = texture.texels.len() as u64;
    #[allow(clippy::cast_possible_truncation)]
    Some(sum.map(|s| (s / count) as u8))
}

/// **A piece as drawn, for the rest's census** ([`Debris::census`]): what
/// threw it (`clod`, `shard`, `chip`, `rubble`, or a chunk's class), the
/// throw's or the blowout's place among those held and the piece's, where
/// it was thrown from, the ground it was given to rest on, the seconds
/// since, and its placing.
#[derive(Debug, Clone, PartialEq)]
pub struct Censused {
    pub kind: String,
    pub source: usize,
    pub n: u32,
    pub at: [f64; 3],
    pub ground: f64,
    pub seconds: f64,
    pub placed: Placed,
}

/// A piece placed: its mesh (of [`meshes`]), its transform's top three rows
/// and its colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub mesh: u32,
    pub rows: [[f64; 4]; 3],
    pub tint: [f32; 3],
}

impl Throw {
    /// The player's view at `tick`, as item 10's bursts.
    pub fn look(&mut self, in_view: bool, tick: i32) {
        if !self.culled {
            self.culled = unseen_too_long(&mut self.seen, in_view, tick);
        }
    }

    /// Whether every piece has sunk away, `seconds` after the throw.
    #[must_use]
    pub fn over(&self, seconds: f64) -> bool {
        let high = match self.surface {
            Surface::Rubble { half, .. } => self.at[1] + half[1] - self.ground,
            _ => self.at[1] - self.ground,
        };
        let longest =
            2.0 * 1_500.0 / self.gravity + 1.0 + (2.0 * high.max(0.0) / self.gravity).sqrt();
        seconds > longest + LIE_SECONDS + SINK_SECONDS
    }

    /// How many pieces it throws.
    #[must_use]
    pub fn pieces(&self) -> u32 {
        match self.surface {
            Surface::Ground => PIECES_PER_CARD,
            Surface::Cover { count, .. } => count,
            Surface::Armour { burnt: true, .. } => 1,
            Surface::Armour { .. } => SHARDS_PER_CARD,
            Surface::Building { .. } => CHIPS_PER_CARD,
            Surface::Rubble { half, .. } => {
                // One a twenty cubic metres of its box, within RUBBLE.
                let cubic_metres = 8.0 * half[0] * half[1] * half[2] / 1.0e6;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let count = (cubic_metres / 20.0) as u32;
                count.clamp(RUBBLE[0], RUBBLE[1])
            }
        }
    }

    /// How many sparks it throws.
    #[must_use]
    pub fn sparks(&self) -> u32 {
        match self.surface {
            Surface::Armour { burnt: true, .. } => 2,
            Surface::Armour { .. } => SPARKS_PER_CARD,
            _ => 0,
        }
    }

    /// **Piece `n` placed `seconds` after the throw**, or `None` once it
    /// has sunk away: off the ground a clod of earth or a stone, thrown up
    /// and outward; off a Mech a shard of its plate, flung away from its
    /// body; tumbling, bouncing once where it meets the ground and lying
    /// still.
    #[must_use]
    pub fn piece(&self, n: u32, seconds: f64) -> Option<Placed> {
        let (start, v, size, mesh, tint, plate) = self.launch(n);
        let (first, ground, settle, stop) = match self.rests.get(n as usize) {
            Some(&[first, ground, settle, stop]) => (Some(first), ground, settle, Some(stop)),
            None => (None, self.ground, self.ground, None),
        };
        Fall {
            seed: self.seed,
            gravity: self.gravity,
            ground,
            settle,
            lie: LIE_SECONDS,
            first,
            stop,
        }
        .flown(n, seconds, size, start, v, mesh, tint, plate)
    }

    /// **Piece `n`'s launch**: where from, its velocity, its size across
    /// and its resting lift over the ground, its mesh, its colour, and
    /// whether it is a plate that settles flat.
    #[allow(clippy::type_complexity)]
    fn launch(&self, n: u32) -> ([f64; 3], [f64; 3], (f64, f64), u32, [f32; 3], bool) {
        let r = |channel: u32| unit(self.seed, n, channel);
        match self.surface {
            Surface::Ground => {
                let stone = r(0) < 0.4;
                // Across, 10 to 60 cm, most of them small.
                let size = 10.0 + 50.0 * r(1) * r(1);
                let spin = r(2) * std::f64::consts::TAU;
                let rise = 0.5 + 0.45 * r(3);
                let flat = (1.0 - rise * rise).sqrt();
                let speed = 400.0 + 700.0 * r(4);
                // Up and out about the surface struck (ADR 0239).
                let v = turn_up(
                    self.normal,
                    [spin.cos() * flat, rise, spin.sin() * flat].map(|c| c * speed),
                );
                let start = match self.normal {
                    None => [
                        self.at[0] + spin.cos() * 15.0,
                        self.at[1] + 10.0 + 20.0 * r(5),
                        self.at[2] + spin.sin() * 15.0,
                    ],
                    n => {
                        let off = turn_up(
                            n,
                            [spin.cos() * 15.0, 10.0 + 20.0 * r(5), spin.sin() * 15.0],
                        );
                        [0, 1, 2].map(|i| self.at[i] + off[i])
                    }
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mesh = ((r(14) * f64::from(STONES)) as u32).min(STONES - 1);
                // A clod the soil's colour, fresh soil a little darker; a
                // stone the soil's taken most of the way to its own grey.
                #[allow(clippy::cast_possible_truncation)]
                let tint = if stone {
                    let grey =
                        0.2126 * self.soil[0] + 0.7152 * self.soil[1] + 0.0722 * self.soil[2];
                    let shade = (0.85 + 0.35 * r(15)) as f32;
                    self.soil.map(|c| (c + (grey - c) * 0.6) * shade)
                } else {
                    let shade = (0.65 + 0.4 * r(15)) as f32;
                    self.soil.map(|c| c * shade)
                };
                // Down where it meets the ground, a third sunk in it.
                (start, v, (size, size * 0.3), mesh, tint, false)
            }
            Surface::Cover { leaf, reach, .. } => {
                // Scraps of leaf and stalk, 12 to 45 cm, from anywhere in
                // the clearing, thrown outward and up, tumbling, and lying
                // flat where they come down.
                let size = 12.0 + 33.0 * r(1) * r(1);
                let spin = r(2) * std::f64::consts::TAU;
                let out = reach * 0.8 * r(5).sqrt();
                let rise = 0.35 + 0.5 * r(3);
                let flat = (1.0 - rise * rise).sqrt();
                let speed = 350.0 + 650.0 * r(4);
                let v = [spin.cos() * flat, rise, spin.sin() * flat].map(|c| c * speed);
                let start = [
                    self.at[0] + spin.cos() * out,
                    self.at[1] + 10.0 + 40.0 * r(6),
                    self.at[2] + spin.sin() * out,
                ];
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mesh = STONES + ((r(14) * f64::from(PLATES)) as u32).min(PLATES - 1);
                // The leaves' colour, lighter and darker; some of it singed.
                #[allow(clippy::cast_possible_truncation)]
                let shade = (0.6 + 0.7 * r(15)) as f32 * if r(17) < 0.2 { 0.35 } else { 1.0 };
                (
                    start,
                    v,
                    (size, size * 0.05),
                    mesh,
                    leaf.map(|c| c * shade),
                    true,
                )
            }
            Surface::Building { colours } => {
                // Chips of its face, 8 to 38 cm, knocked up and out.
                let size = 8.0 + 30.0 * r(1) * r(1);
                let spin = r(2) * std::f64::consts::TAU;
                let rise = 0.3 + 0.6 * r(3);
                let flat = (1.0 - rise * rise).sqrt();
                let speed = 300.0 + 600.0 * r(4);
                // Up and out about the face struck (ADR 0239).
                let v = turn_up(
                    self.normal,
                    [spin.cos() * flat, rise, spin.sin() * flat].map(|c| c * speed),
                );
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mesh = ((r(14) * f64::from(STONES)) as u32).min(STONES - 1);
                let tint = material(colours, r(0), r(15));
                (self.at, v, (size, size * 0.3), mesh, tint, false)
            }
            Surface::Rubble { colours, half } => {
                // Chunks from anywhere in its upper two thirds, a share of
                // its narrower side across, thrown out from its middle and
                // up.
                let base = (half[0].min(half[2]) * 0.12).clamp(25.0, 120.0);
                let size = base * (0.4 + 1.0 * r(1) * r(1));
                let start = [
                    self.at[0] + (2.0 * r(2) - 1.0) * half[0] * 0.9,
                    self.at[1] + (r(3) * 1.33 - 0.33) * half[1],
                    self.at[2] + (2.0 * r(5) - 1.0) * half[2] * 0.9,
                ];
                let out = [start[0] - self.at[0], start[2] - self.at[2]];
                let length = out[0].hypot(out[1]).max(1.0);
                let speed = 300.0 + 700.0 * r(4);
                let v = [
                    out[0] / length * speed,
                    200.0 + 500.0 * r(6),
                    out[1] / length * speed,
                ];
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mesh = ((r(14) * f64::from(STONES)) as u32).min(STONES - 1);
                let mut tint = material(colours, r(0), r(15));
                // Some of it burnt.
                if r(17) < 0.15 {
                    tint = tint.map(|c| c * 0.3);
                }
                (start, v, (size, size * 0.3), mesh, tint, false)
            }
            Surface::Armour {
                paint,
                trim,
                burnt,
                away,
            } => {
                // Across, 12 to 45 cm, most of them small.
                let size = 12.0 + 33.0 * r(1) * r(1);
                // Away from the body, fanned to either side, and up a
                // little; 3 to 9 m/s.
                let bearing = away[1].atan2(away[0]) + (r(2) - 0.5) * 2.2;
                let rise = 0.1 + 0.6 * r(3);
                let flat = (1.0 - rise * rise).sqrt();
                let speed = 300.0 + 600.0 * r(4);
                // Where the hit is drawn on the drawn hull (ADR 0239's
                // fourth part), off its plate: up and out about its normal,
                // as a face's chips are, from just off it.
                let (start, v) = match self.normal {
                    None => (
                        self.at,
                        [bearing.cos() * flat, rise, bearing.sin() * flat].map(|c| c * speed),
                    ),
                    n @ Some(normal) => {
                        let spin = r(2) * std::f64::consts::TAU;
                        let rise = 0.3 + 0.6 * r(3);
                        let flat = (1.0 - rise * rise).sqrt();
                        (
                            std::array::from_fn(|i| self.at[i] + normal[i] * PLATE_OFF),
                            turn_up(
                                n,
                                [spin.cos() * flat, rise, spin.sin() * flat].map(|c| c * speed),
                            ),
                        )
                    }
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mesh = STONES + ((r(14) * f64::from(PLATES)) as u32).min(PLATES - 1);
                // Its paint, its scheme's second colour, or bare steel;
                // scorched dark off a wreck.
                #[allow(clippy::cast_possible_truncation)]
                let shade = (0.8 + 0.35 * r(15)) as f32;
                let colour = if r(0) < 0.4 {
                    paint.map(|c| f32::from(c) / 255.0)
                } else if r(0) < 0.6 {
                    trim.map(|c| f32::from(c) / 255.0)
                } else {
                    STEEL
                };
                let scorch = if burnt { 0.35 } else { 1.0 };
                let tint = colour.map(|c| c * shade * scorch);
                // Down flat on the ground.
                (start, v, (size, size * 0.05), mesh, tint, true)
            }
        }
    }

    /// **Each piece rests on the ground where it comes down** (round six;
    /// the owner: dirt "comes to rest hovering above terrain relief"):
    /// `height(x, z, over)`, the highest surface under `(x, z)` no higher
    /// than `over`, where its first fall meets it and where its bounce ends
    /// ([`Fall::rests`]), not the ground under the hit for every piece.
    /// Off the ground up to 4 m over the hit (a rise, or a roof it flies
    /// onto), and off a relief tile or a terrain sheet, which `on_ground`
    /// says (their surface is a [`Surface::Building`]'s); off a building, a
    /// Mech or rubble under where it was thrown from (never onto a roof).
    pub fn settle(&mut self, on_ground: bool, height: impl Fn(f64, f64, f64) -> f64) {
        let over = match self.surface {
            Surface::Ground | Surface::Cover { .. } => self.at[1] + REST_OVER,
            _ if on_ground => self.at[1] + REST_OVER,
            Surface::Rubble { half, .. } => self.at[1] + half[1],
            Surface::Armour { .. } | Surface::Building { .. } => self.at[1],
        };
        self.rests = (0..self.pieces())
            .map(|n| {
                let (start, v, (_, lift), ..) = self.launch(n);
                Fall::rests(self.gravity, self.ground, start, v, lift, |x, z| {
                    height(x, z, over)
                })
            })
            .collect();
    }
}

/// **How a piece falls**: its throw's seed, the fall, the ground its first
/// fall comes down on, the ground its bounce ends on, where it comes to
/// rest (the same as `ground` before round six), how long it lies there
/// before sinking away, when its first fall comes down, and how long its
/// bounce lasts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub seed: u32,
    pub gravity: f64,
    pub ground: f64,
    pub settle: f64,
    pub lie: f64,
    /// When its first fall comes down ([`meet`]); `None`, where a fall
    /// from `start` reaches `ground` on its way down (as before round six).
    pub first: Option<f64>,
    /// How long its bounce lasts, where the ground ends it early
    /// ([`Self::rests`]); `None`, to its own end.
    pub stop: Option<f64>,
}

/// A piece's bounce: this share of the speed it lands at, up, and this share
/// of its speed along.
const BOUNCE_UP: f64 = 0.3;
const BOUNCE_ALONG: f64 = 0.45;
/// The steps a bounce is followed in where the ground at its end stands
/// higher than it rises ([`Fall::rests`]).
const BOUNCE_STEPS: u32 = 8;

/// The seconds a fall from `start` rising at `rise` takes down to `rest`,
/// at `gravity`.
fn fall_seconds(gravity: f64, start: f64, rise: f64, rest: f64) -> f64 {
    (rise + (rise * rise + 2.0 * gravity * (start - rest).max(0.0)).sqrt()) / gravity
}

/// **The `MERCS_DEBRIS_REST` lever** (round six): `hit` rests every piece
/// of a throw, and every brand of an explosion, on the ground under the hit
/// as before; anything else, each where it comes down.
pub const REST_LEVER: &str = "MERCS_DEBRIS_REST";

/// Whether [`REST_LEVER`] asks for the rest as before.
#[must_use]
pub fn rest_at_hit() -> bool {
    std::env::var(REST_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("hit"))
}

/// The rest's rule in words, for the console.
#[must_use]
pub fn rest_word() -> &'static str {
    if rest_at_hit() {
        "on the ground under the hit, as before (MERCS_DEBRIS_REST=hit)"
    } else {
        "each where it comes down (MERCS_DEBRIS_REST=hit for the ground under the hit)"
    }
}

/// **The rest's cost**, for the census: the time the steps spent
/// settling their new throws and explosions, in all and at the most in one
/// step (nanoseconds).
static SETTLED: [std::sync::atomic::AtomicU64; 2] = [
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
];

fn settled(tally: &[std::sync::atomic::AtomicU64; 2], took: std::time::Duration) {
    use std::sync::atomic::Ordering::Relaxed;
    let nanos = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
    tally[0].fetch_add(nanos, Relaxed);
    tally[1].fetch_max(nanos, Relaxed);
}

/// A tally in milliseconds: in all, and the most in one step.
fn spent(tally: &[std::sync::atomic::AtomicU64; 2]) -> (f64, f64) {
    use std::sync::atomic::Ordering::Relaxed;
    #[allow(clippy::cast_precision_loss)]
    let ms = |k: usize| tally[k].load(Relaxed) as f64 / 1e6;
    (ms(0), ms(1))
}

/// [`SETTLED`] in milliseconds: in all, and the most in one step.
#[must_use]
pub fn settle_cost() -> (f64, f64) {
    spent(&SETTLED)
}

/// **The heavy hits' chunks' settling**, as [`SETTLED`] (they were not timed
/// before 2026-12-23).
static CHUNKS_SETTLED: [std::sync::atomic::AtomicU64; 2] = [
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
];

/// [`CHUNKS_SETTLED`] in milliseconds: in all, and the most in one step.
#[must_use]
pub fn chunk_settle_cost() -> (f64, f64) {
    spent(&CHUNKS_SETTLED)
}

/// A march's step along a fall, seconds, and how far below the ground
/// under the hit a fall is followed (world units, 300 m: off a valley's rim
/// to its floor; 50 m before 2026-12-23, where a longer fall ended in the
/// air).
const MEET_STEP: f64 = 0.08;
const MEET_DEPTH: f64 = 30_000.0;
/// Ground this far over the ground under the hit, where a fall never over it
/// would come down, is a bank the fall went into (world units).
const INTO_A_BANK: f64 = 10.0;

/// How far over a hit on the ground, a relief tile or a terrain sheet what it
/// throws may still come to rest (a rise of ground, or a low roof it flies
/// onto), world units.
const REST_OVER: f64 = 400.0;

/// A hit this far under the relief or more is under it (a tunnel, a pit the
/// relief runs over), world units.
const UNDER_RELIEF: f64 = 100.0;

/// **The ground a piece thrown from `at` may rest on**, under `(x, z)` with
/// what it rests on no higher than `over` (2026-12-23; the owner: chunks
/// "float well above the terrain relief still, instead of settling upon the
/// surface of the terrain relief"): the highest surface no higher than
/// `over`, as [`mercs_sim::support::SupportSurface::height_below`] answers
/// it, except that **the relief is solid**. Where the relief itself stands
/// higher than `over` the piece has met its slope, and rests on it.
///
/// Without that a piece thrown up a slope found nothing under `over`, and
/// `height_below` answers nothing with the floor plane at `y = 0`: in a
/// valley of the relief, up to 79 m over the ground (measured), on a hill
/// under it. What a shot (ADR 0210) and an actor (ADR 0212) over a
/// basin had met before it.
///
/// A hit under the relief (a tunnel) keeps what lies under `over` there.
fn rest_ground(
    support: &mercs_sim::support::SupportSurface,
    at: [f64; 3],
) -> impl Fn(f64, f64, f64) -> f64 + '_ {
    #[allow(clippy::cast_possible_truncation)]
    let relief = move |x: f64, z: f64| support.relief()?.height_at(x as f32, z as f32);
    let open = at[1]
        >= f64::from(relief(at[0], at[2]).unwrap_or(mercs_sim::support::GROUND_PLANE))
            - UNDER_RELIEF;
    move |x, z, over| {
        #[allow(clippy::cast_possible_truncation)]
        let over = over as f32;
        #[allow(clippy::cast_possible_truncation)]
        let below = support.height_below(x as f32, z as f32, over);
        // (`below` higher than asked is the plane, standing for nothing.)
        let ground = relief(x, z)
            .filter(|relief| *relief > over && (open || below > over))
            .unwrap_or(below);
        f64::from(ground)
    }
}

/// Whether the shot of the step's that struck at `at` struck the ground: the
/// ground's own test, a tile of the relief or a terrain sheet
/// ([`craters::struck`]), which are scenery to the simulation.
fn struck_ground(runtime: &MissionRuntime, at: [f64; 3]) -> bool {
    nearest_impact(&runtime.step_impacts, at)
        .is_some_and(|(_, impact)| craters::struck(runtime, impact) != craters::Struck::Else)
}

/// **When and on what ground a fall from `start` at `v` first comes
/// down**, `lift` over it (`height(x, z)` under it), at `gravity`: marched
/// along the fall a [`MEET_STEP`] at a time and halved ten times between
/// the last step over the ground and the first under it, so a fall that
/// strikes a rise (rising or falling) or drops past the ground under the
/// hit (`ground`) comes down where it meets what is there. A fall never
/// over the ground it is thrown from comes down as before, on `ground`; but
/// where that is inside a bank ([`INTO_A_BANK`]) it goes nowhere, and lies
/// where it was thrown from (2026-12-23: with the relief solid a brand
/// thrown into a hillside came down inside the hill). One meeting nothing,
/// [`MEET_DEPTH`] under it.
fn meet(
    gravity: f64,
    ground: f64,
    start: [f64; 3],
    v: [f64; 3],
    lift: f64,
    height: &impl Fn(f64, f64) -> f64,
) -> [f64; 2] {
    let at = |t: f64| {
        let h = height(start[0] + v[0] * t, start[2] + v[2] * t);
        (start[1] + v[1] * t - 0.5 * gravity * t * t - lift - h, h)
    };
    let floor = ground - MEET_DEPTH;
    let end = fall_seconds(gravity, start[1], v[1], floor + lift);
    // Counted only once the fall has been over the ground: a piece thrown
    // from a little under its own resting height is not down at once.
    let mut over_once = at(0.0).0 > 0.0;
    let (mut before, mut t) = (0.0, MEET_STEP.min(end));
    let mut met = loop {
        let (over, h) = at(t);
        if over <= 0.0 && over_once {
            break h;
        }
        if over > 0.0 {
            over_once = true;
            before = t;
        }
        if t >= end {
            return if over_once {
                [end, floor]
            } else {
                let down = fall_seconds(gravity, start[1], v[1], ground + lift);
                if at(down).1 > ground + lift.max(INTO_A_BANK) {
                    [0.0, at(0.0).1]
                } else {
                    [down, ground]
                }
            };
        }
        t = (t + MEET_STEP).min(end);
    };
    let mut after = t;
    for _ in 0..10 {
        let middle = 0.5 * (before + after);
        let (over, h) = at(middle);
        if over <= 0.0 {
            after = middle;
            met = h;
        } else {
            before = middle;
        }
    }
    [after, met]
}

impl Fall {
    /// **Where a piece comes to rest** (round six): when its first fall
    /// from `start` at `v` comes down and on what ground, `lift` over it
    /// ([`meet`]), the ground its bounce ends on, each `height(x, z)` where
    /// it is then, and how long the bounce lasts: to its own end, or, where
    /// the ground there stands higher than the bounce rises (2026-12-23: a
    /// cliff's face, now the relief is solid), until it meets that ground,
    /// so a piece does not climb it.
    #[must_use]
    pub fn rests(
        gravity: f64,
        ground: f64,
        start: [f64; 3],
        v: [f64; 3],
        lift: f64,
        height: impl Fn(f64, f64) -> f64,
    ) -> [f64; 4] {
        let [first, met] = meet(gravity, ground, start, v, lift, &height);
        let up = BOUNCE_UP * (gravity * first - v[1]).abs();
        let second = 2.0 * up / gravity;
        let under = |s: f64| {
            let t = first + BOUNCE_ALONG * s;
            height(start[0] + v[0] * t, start[2] + v[2] * t)
        };
        let end = under(second);
        if end - met <= 0.5 * up * up / gravity {
            return [first, met, end, second];
        }
        let over = |s: f64| met + up * s - 0.5 * gravity * s * s - under(s);
        let (mut before, mut after) = (0.0, second);
        for k in 1..BOUNCE_STEPS {
            let s = second * f64::from(k) / f64::from(BOUNCE_STEPS);
            if over(s) < 0.0 {
                after = s;
                break;
            }
            before = s;
        }
        for _ in 0..10 {
            let middle = 0.5 * (before + after);
            if over(middle) < 0.0 {
                after = middle;
            } else {
                before = middle;
            }
        }
        [first, met, under(before), before]
    }

    /// **A piece's flight** from `start` at `v`, `size` across and resting
    /// `lift` over the ground: falling at the throw's gravity, bouncing
    /// once, lying `lie` seconds and sinking away; a `plate` settling flat
    /// once still.
    #[allow(clippy::too_many_arguments)]
    pub fn flown(
        &self,
        n: u32,
        seconds: f64,
        (size, lift): (f64, f64),
        start: [f64; 3],
        v: [f64; 3],
        mesh: u32,
        tint: [f32; 3],
        plate: bool,
    ) -> Option<Placed> {
        let r = |channel: u32| unit(self.seed, n, channel);
        let g = self.gravity;
        let rest = self.ground + lift;
        let first = self
            .first
            .unwrap_or_else(|| fall_seconds(g, start[1], v[1], rest));
        // One bounce: a third of the speed it landed at, up, and less than
        // half its way along; from the ground it came down on to the
        // ground it ends on.
        let up = BOUNCE_UP * (g * first - v[1]).abs();
        let whole = 2.0 * up / g;
        let second = self.stop.map_or(whole, |stop| stop.min(whole));
        let along = BOUNCE_ALONG;
        // (Ended early it is still in the air of its own arc.)
        let arc = if second < whole {
            up * second - 0.5 * g * second * second
        } else {
            0.0
        };
        let step = self.settle - self.ground - arc;
        let t = seconds.max(0.0);
        let landed = [start[0] + v[0] * first, rest, start[2] + v[2] * first];
        let at = if t < first {
            [
                start[0] + v[0] * t,
                start[1] + v[1] * t - 0.5 * g * t * t,
                start[2] + v[2] * t,
            ]
        } else {
            let s = (t - first).min(second);
            let gone = if second > 0.0 { s / second } else { 1.0 };
            [
                landed[0] + v[0] * along * s,
                rest + up * s - 0.5 * g * s * s + step * gone,
                landed[2] + v[2] * along * s,
            ]
        };
        // Sunk away after lying.
        let still = first + second;
        let sunk = ((t - still - self.lie) / SINK_SECONDS).max(0.0);
        if sunk >= 1.0 {
            return None;
        }
        // Its tumble, slower through the bounce, stopped once still.
        let rate = 4.0 + 8.0 * r(6);
        let angle = rate * t.min(first) + 0.5 * rate * (t - first).clamp(0.0, second);
        let axis = [r(7) - 0.5, r(8) - 0.5, r(9) - 0.5];
        let turned = about([r(10) - 0.5, r(11) - 0.5, r(12) - 0.5], r(13) * 6.0);
        let mut turn = times(about(axis, angle), turned);
        if plate && t > still {
            let flat = about([0.0, 1.0, 0.0], r(16) * std::f64::consts::TAU);
            turn = slerp(turn, flat, ((t - still) / SETTLE_SECONDS).min(1.0));
        }
        let m = matrix(turn);
        let rows = std::array::from_fn(|i| {
            [
                m[i][0] * size,
                m[i][1] * size,
                m[i][2] * size,
                at[i] - if i == 1 { sunk * size } else { 0.0 },
            ]
        });
        Some(Placed { mesh, rows, tint })
    }
}

impl Throw {
    /// **The flash's streak `n` `seconds` after the throw**, as the streak
    /// mesh's rows and its glow; `None` once out, or for a throw that is
    /// not its burst's first on a Mech: short thick streaks out from the
    /// hit, 40 to 70 cm, white-hot and gone in [`FLASH_SECONDS`].
    #[must_use]
    pub fn flash(&self, n: u32, seconds: f64) -> Option<([[f64; 4]; 3], f32)> {
        if !self.dust
            || !matches!(self.surface, Surface::Armour { .. })
            || !(0.0..FLASH_SECONDS).contains(&seconds)
        {
            return None;
        }
        let r = |channel: u32| unit(self.seed ^ 0x0F1A_5000, n, channel);
        let d = {
            let v = [r(1) - 0.5, r(2) - 0.5, r(3) - 0.5];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            v.map(|c| c / l)
        };
        let x = {
            let c = [d[1], -d[0], 0.0];
            let l = (c[0] * c[0] + c[1] * c[1]).sqrt().max(1e-9);
            [c[0] / l, c[1] / l, 0.0]
        };
        let z = [
            x[1] * d[2] - x[2] * d[1],
            x[2] * d[0] - x[0] * d[2],
            x[0] * d[1] - x[1] * d[0],
        ];
        let grown = (seconds / FLASH_SECONDS).sqrt();
        let length = (40.0 + 30.0 * r(4)) * (0.5 + 0.5 * grown);
        let thick = 8.0;
        let rows = std::array::from_fn(|i| [x[i] * thick, d[i] * length, z[i] * thick, self.at[i]]);
        #[allow(clippy::cast_possible_truncation)]
        let glow = (20.0 * (1.0 - seconds / FLASH_SECONDS)) as f32;
        Some((rows, glow))
    }

    /// **Spark `n` `seconds` after the throw**, as the streak mesh's rows
    /// (a streak along its flight, 20 to 40 cm) and its glow; `None` once
    /// out: thrown off the struck plate fast, burning out in a quarter to
    /// half a second.
    #[must_use]
    pub fn spark(&self, n: u32, seconds: f64) -> Option<([[f64; 4]; 3], f32)> {
        let Surface::Armour { away, .. } = self.surface else {
            return None;
        };
        let r = |channel: u32| unit(self.seed ^ 0x5A5A_0000, n, channel);
        let lasts = 0.25 + 0.25 * r(1);
        if !(0.0..lasts).contains(&seconds) {
            return None;
        }
        let bearing = away[1].atan2(away[0]) + (r(2) - 0.5) * 2.8;
        let rise = -0.2 + 0.9 * r(3);
        let flat = (1.0 - rise * rise).sqrt();
        let speed = 900.0 + 900.0 * r(4);
        // Off the plate's face where the hit is drawn on the drawn hull
        // (ADR 0239's fourth part): about its normal, a wider cone than the
        // shards', from just off it.
        let (from, thrown) = match self.normal {
            None => (
                self.at,
                [bearing.cos() * flat, rise, bearing.sin() * flat].map(|c| c * speed),
            ),
            n @ Some(normal) => {
                let spin = r(2) * std::f64::consts::TAU;
                let rise = 0.15 + 0.8 * r(3);
                let flat = (1.0 - rise * rise).sqrt();
                (
                    std::array::from_fn(|i| self.at[i] + normal[i] * PLATE_OFF),
                    turn_up(
                        n,
                        [spin.cos() * flat, rise, spin.sin() * flat].map(|c| c * speed),
                    ),
                )
            }
        };
        let mut v = thrown;
        v[1] -= self.gravity * seconds;
        let at = [
            from[0] + v[0] * seconds,
            from[1] + thrown[1] * seconds - 0.5 * self.gravity * seconds * seconds,
            from[2] + v[2] * seconds,
        ];
        let length = 20.0 + 20.0 * r(5);
        let d = {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            v.map(|c| c / l)
        };
        let x = {
            let c = [d[1], -d[0], 0.0];
            let l = (c[0] * c[0] + c[1] * c[1]).sqrt().max(1e-9);
            [c[0] / l, c[1] / l, 0.0]
        };
        let z = [
            x[1] * d[2] - x[2] * d[1],
            x[2] * d[0] - x[0] * d[2],
            x[0] * d[1] - x[1] * d[0],
        ];
        let thick = 2.0;
        let rows = std::array::from_fn(|i| [x[i] * thick, d[i] * length, z[i] * thick, at[i]]);
        #[allow(clippy::cast_possible_truncation)]
        let glow = (8.0 * (1.0 - seconds / lasts)) as f32;
        Some((rows, glow))
    }
}

/// **The pieces' meshes**: [`STONES`] stones, each a jittered icosahedron
/// one unit across and squashed a little; [`PLATES`] shards of plate, a
/// jagged slab one unit across lying in `x` and `z`; and the spark's
/// streak, one unit long up `y`; all flat-shaded.
pub fn meshes() -> &'static [MeshParts] {
    static MESHES: OnceLock<Vec<MeshParts>> = OnceLock::new();
    MESHES.get_or_init(|| {
        (0..STONES)
            .map(stone_mesh)
            .chain((0..PLATES).map(plate_mesh))
            .chain([streak_mesh()])
            .collect()
    })
}

/// Flat-shaded faces of a closed solid: each triangle wound outward from
/// `middle`, with its own normal.
fn faceted(triangles: &[[[f64; 3]; 3]], middle: [f64; 3]) -> MeshParts {
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for &[a, b, c] in triangles {
        let (e1, e2) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let centre = [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0 - middle[i]);
        let outward = n[0] * centre[0] + n[1] * centre[1] + n[2] * centre[2] >= 0.0;
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        let n = n.map(|v| (if outward { v } else { -v }) / length);
        #[allow(clippy::cast_possible_truncation)]
        let first = positions.len() as u32;
        #[allow(clippy::cast_possible_truncation)]
        {
            positions.extend([a, b, c].map(|p| p.map(|v| v as f32)));
            normals.extend([n.map(|v| v as f32); 3]);
        }
        uvs.extend([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        if outward {
            indices.extend([first, first + 1, first + 2]);
        } else {
            indices.extend([first, first + 2, first + 1]);
        }
    }
    (positions, normals, uvs, indices)
}

/// A shard of plate: six corners round its middle at jagged reaches, a
/// tenth of a unit thick.
fn plate_mesh(variant: u32) -> MeshParts {
    const CORNERS: u32 = 6;
    const HALF: f64 = 0.04;
    let rim: Vec<[f64; 2]> = (0..CORNERS)
        .map(|k| {
            let angle = std::f64::consts::TAU * (f64::from(k) + 0.6 * (unit(variant, k, 41) - 0.5))
                / f64::from(CORNERS);
            let reach = 0.5 * (0.45 + 0.55 * unit(variant, k, 42));
            [angle.cos() * reach, angle.sin() * reach]
        })
        .collect();
    let mut triangles = Vec::new();
    for k in 0..rim.len() {
        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
        triangles.push([[0.0, HALF, 0.0], [a[0], HALF, a[1]], [b[0], HALF, b[1]]]);
        triangles.push([[0.0, -HALF, 0.0], [b[0], -HALF, b[1]], [a[0], -HALF, a[1]]]);
        triangles.push([[a[0], HALF, a[1]], [a[0], -HALF, a[1]], [b[0], -HALF, b[1]]]);
        triangles.push([[a[0], HALF, a[1]], [b[0], -HALF, b[1]], [b[0], HALF, b[1]]]);
    }
    faceted(&triangles, [0.0; 3])
}

/// The spark's streak: a square stick one unit long up `y`, a unit across
/// (its rows thin it).
fn streak_mesh() -> MeshParts {
    let corner = |x: f64, y: f64, z: f64| [x * 0.5, y, z * 0.5];
    let mut triangles = Vec::new();
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .into_iter()
        .zip([(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)])
    {
        triangles.push([
            corner(a.0, 0.0, a.1),
            corner(b.0, 0.0, b.1),
            corner(b.0, 1.0, b.1),
        ]);
        triangles.push([
            corner(a.0, 0.0, a.1),
            corner(b.0, 1.0, b.1),
            corner(a.0, 1.0, a.1),
        ]);
    }
    faceted(&triangles, [0.0, 0.5, 0.0])
}

fn stone_mesh(variant: u32) -> MeshParts {
    let t = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let corners: [[f64; 3]; 12] = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    const FACES: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let squash = 0.6 + 0.25 * unit(variant, 0, 1);
    let corners: Vec<[f64; 3]> = corners
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let length = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
            #[allow(clippy::cast_possible_truncation)]
            let reach = 0.5 * (0.7 + 0.5 * unit(variant, k as u32 + 1, 2)) / length;
            [c[0] * reach, c[1] * reach * squash, c[2] * reach]
        })
        .collect();
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for face in FACES {
        let [a, b, c] = face.map(|k| corners[k]);
        let (e1, e2) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let mut n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        // Outward: away from the middle.
        let middle = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
        let outward = n[0] * middle[0] + n[1] * middle[1] + n[2] * middle[2] >= 0.0;
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        n = n.map(|v| (if outward { v } else { -v }) / length);
        #[allow(clippy::cast_possible_truncation)]
        let first = positions.len() as u32;
        #[allow(clippy::cast_possible_truncation)]
        {
            positions.extend([a, b, c].map(|p| p.map(|v| v as f32)));
            normals.extend([n.map(|v| v as f32); 3]);
        }
        uvs.extend([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        if outward {
            indices.extend([first, first + 1, first + 2]);
        } else {
            indices.extend([first, first + 2, first + 1]);
        }
    }
    (positions, normals, uvs, indices)
}

/// The pieces' meshes as the device takes them, in the white material.
pub fn instanced_meshes() -> Vec<InstancedMesh<'static>> {
    meshes()
        .iter()
        .map(|(positions, normals, uvs, indices)| InstancedMesh {
            positions,
            normals,
            uvs,
            sway: &[],
            indices,
            material: u32::MAX,
            morph: None,
            ground: 0.0,
        })
        .collect()
}

/// **The debris of a mission**: whether Enhanced's pieces are on, the
/// newest card answered, the throws, and where the meshes start in the
/// device's set.
#[derive(Debug, Default)]
pub struct Debris {
    on: bool,
    /// **A shot's impact drawn along the normal of what it struck** (ADR
    /// 0239): `on` and not `MERCS_IMPACT_NORMAL=off` ([`along_normal`]).
    normals: bool,
    /// Whether explosions shake the cockpit's view ([`SHAKE_LEVER`]).
    shakes: bool,
    /// Whether an impact the effect pool refused is drawn as an explosion
    /// all the same ([`REFUSED_LEVER`], [`Blast::echo`]).
    refused_drawn: bool,
    /// Whether a Gauss round no burst card answered is drawn from its
    /// impact ([`GAUSS_ECHO_LEVER`]).
    gauss_echo: bool,
    /// Whether a laser's or machine gun's hit and an autocannon's shell no
    /// card answered are drawn from their impact ([`IMPACT_ECHO_LEVER`]).
    impact_echo: bool,
    /// Whether a burning wreck's pops are drawn at its flying parts and then
    /// on the ground under it ([`pops::LEVER`], ADR 0254).
    wreck_pops: bool,
    soil: [u8; 3],
    newest: Option<u32>,
    throws: RefCell<Vec<Throw>>,
    marks: RefCell<Vec<Mark>>,
    /// The scenery already answered as blown up.
    removed: std::collections::BTreeSet<usize>,
    /// The explosions drawn.
    blasts: RefCell<Vec<Blast>>,
    /// **The vehicles stomped**, each the ground under it and the tick, for
    /// a ring of dust ([`Self::stomp_dust`]).
    stomps: RefCell<Vec<([f64; 3], i32)>>,
    /// The tick the last observation saw, for [`Self::plumes`].
    clock: Cell<i32>,
    /// The wrecks' fires drawn: the ground under each, its size's share
    /// (catching, and under [`WRECK_FIRE_LEVER`]`=shrink` dying down at the
    /// end), its seed, its plume's kind and its light's share.
    fires: Vec<([f64; 3], f32, u32, PlumeKind, f32)>,
    /// **The wrecks' fires kept** past their burns (ADR 0118), unless
    /// `shrinks`.
    wreck_fires: Vec<WreckFire>,
    /// [`WRECK_FIRE_LEVER`]`=shrink`: the fire as before ADR 0118, and the
    /// brands' ground fires as before ADR 0122.
    shrinks: bool,
    /// **The brands' ground fires kept** past their blasts (ADR 0122),
    /// unless `shrinks`: each still burning or smoking when its blast was
    /// let go, until its last smoke is done.
    ground_fires: Vec<GroundFire>,
    /// **The flamers' and infernos' fires drawn** (effect 10,
    /// [`FLAMER_FIRE`]): each where it burns, its size's share (catching,
    /// and under [`FIRE_END_LEVER`]`=shrink` dying down at the end), its
    /// seed, its plume's kind and its light's share.
    flamer_fires: Vec<([f64; 3], f32, u32, PlumeKind, f32)>,
    /// **The flamers' fires kept** past their cards (ADR 0122, part
    /// three), unless `fires_shrink`.
    flamer_kept: Vec<FlamerFire>,
    /// **The Mechs smouldering** after their flamers' fires went out (ADR
    /// 0122, part three's amendment), unless `fires_shrink`.
    smoulders: Vec<MechSmoulder>,
    /// [`FIRE_END_LEVER`]`=shrink`: the flamers' fires as before.
    fires_shrink: bool,
    /// [`FLAMER_AT_LEVER`]`=feet`: a flamer's fire on a Mech on the ground
    /// under its feet, as before.
    flamer_at_feet: bool,
    /// The thrown parts' recent places, for their smoke: each part (its
    /// owner and node), when it came to rest, and its places, newest last.
    part_trails: Vec<PartTrail>,
    /// The thrown parts as the last step left them, and the copies kept.
    parts: Vec<mercs_sim::effects::ThrownPart>,
    ghosts: RefCell<Vec<Ghost>>,
    /// The actors already seen dead (the player as `usize::MAX` where it
    /// is drawn outside the actor list).
    dead: std::collections::BTreeSet<usize>,
    base: Cell<Option<u32>>,
    reported: Cell<bool>,
    /// The lasers' and machine guns' hits ([`HITS`]), and their scorches
    /// and pocks, held apart from the marks so a burst of fire does not
    /// push the larger ones out.
    hits: RefCell<Vec<Hit>>,
    pocks: RefCell<Vec<Mark>>,
    /// The large, medium and small lasers' beam colours (sRGB), their bolts'
    /// own palette entries through the display palette; the client sets
    /// them each step.
    pub laser_colours: [[u8; 3]; 3],
    /// **The heavy hits' chunks** (ADR 0118's second part,
    /// [`chunks`]): whether they are thrown (not under
    /// [`chunks::LEVER`]`=off`), the blowouts held, and the tick whose
    /// impacts were last answered.
    chunks: bool,
    blowouts: RefCell<Vec<Blowout>>,
    impacts_tick: Option<i32>,
    /// **The craters heavy hits press into the drawn ground** (ADR 0125,
    /// [`craters`]): whether they are pressed (not under
    /// [`craters::LEVER`]`=off`), the mission's, and the tick whose impacts
    /// were last answered.
    craters_on: bool,
    craters: craters::Craters,
    craters_tick: Option<i32>,
    /// **The holes heavy hits blow in buildings' drawn faces** (ADR 0125's
    /// building holes, [`holes`]): whether they are blown (not under
    /// [`holes::LEVER`]`=off`), the mission's, and the tick whose impacts
    /// were last answered.
    holes_on: bool,
    holes: holes::Holes,
    holes_tick: Option<i32>,
    /// Whether the stress's holes were stamped ([`holes::STRESS_LEVER`]).
    holes_stressed: bool,
    /// **[`REST_LEVER`]`=hit`**: every piece, chunk and brand rests on the
    /// ground under its hit, as before round six.
    rest_at_hit: bool,
    /// **The smoke rising from the craters and the holes** (ADR 0152,
    /// [`columns`]): whether they smoke (not under
    /// [`columns::LEVER`]`=off`), and the mission's columns.
    columns_on: bool,
    columns: columns::Columns,
    /// Whether the stress's columns were made ([`columns::STRESS_LEVER`]).
    columns_stressed: bool,
    /// The props' wind (a direction in world `x`, `z`), the columns'
    /// lean; the client sets it each step.
    pub wind: [f32; 2],
    /// **What struck the ground's cover** since [`Self::take_cover`] was
    /// last asked (ADR 0209 sections 11 and 12): the craters, the lasers'
    /// hits on the ground and the deaths, for the foliage to clear and
    /// light.
    cover: Vec<crate::dressing::wear::Strike>,
    /// **A hit on a hull drawn on the hull** (ADR 0239's fourth part,
    /// [`hull`]): `on` and not [`hull::LEVER`]`=off`.
    hull_on: bool,
    /// **The step's impacts on drawn actors, on their drawn hulls**, by
    /// the step's impacts' order (`runtime.step_impacts`); the client sets
    /// them before each [`Self::observe`] ([`hull::answer`]). Empty, every
    /// impact as before.
    pub hull: Vec<Option<hull::Hit>>,
    /// **A short flash of light at a laser's and a machine gun's hit** (ADR
    /// 0255, [`flash`]): which hits flash ([`flash::LEVER`], all unless
    /// `off` or `ground`), the look, and the flashes still alive.
    flash: flash::Choice,
    /// **The destruction flash** ([`flash::DESTRUCTION_LEVER`]): its look
    /// where it is on, and the Mechs' destructions' flashes still alive.
    destruction: Option<flash::Look>,
    /// Its fade seen ([`flash::seen_share`]; not under a flown look).
    destruction_seen: bool,
    /// **The radiating light** ([`flash::DESTRUCTION_LEVER`]`=radiate`): its
    /// look where it is on (with the flash).
    radiate: Option<flash::Radiate>,
    /// **The pulses** ([`flash::DESTRUCTION_LEVER`]`=pulse` or
    /// `pulse-radiate`): their look where they are on; and the last
    /// destruction's place, own seed and tons (the dial's "Again").
    pulse: Option<flash::Pulse>,
    last_death: Option<([f64; 3], u64, i32)>,
    deaths: Vec<flash::Flash>,
    flash_table: flash::Table,
    flashes: Vec<flash::Flash>,
}

/// **A laser's or a machine gun's hit** (the owner: "Lasers, Machine guns
/// and AMS"): where, the ground under it, its width, the laser's size (0
/// large to 2 small, or none for a round), its colour, and when.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub at: [f64; 3],
    pub ground: f64,
    pub width: f32,
    pub laser: Option<usize>,
    pub colour: [u8; 3],
    pub tick: i32,
    /// The normal of the surface its shot struck (ADR 0239); `None`, the
    /// world's up.
    pub normal: Option<[f64; 3]>,
}

/// **The hits Enhanced draws in place of the cards**: each effect index,
/// its hit's width, its scorch's or pock's across on the ground (world
/// units), and the laser's size. A laser's (0 large, 1 medium, 2 small) a
/// glowing burn in its beam's colour, molten sparks, a wisp of smoke and a
/// small scorch; a machine gun's or an AMS's (5) quick ticks of sparks, a
/// small kick of dust off the ground and a pock (`plumes.wgsl`'s `HIT_*`).
pub const HITS: [(usize, f32, f32, Option<usize>); 4] = [
    (0, 150.0, 120.0, Some(0)),
    (1, 110.0, 90.0, Some(1)),
    (2, 80.0, 70.0, Some(2)),
    (5, 80.0, 60.0, None),
];
/// A hit's plume lasts no longer than this; the most held, and the most
/// pocks, the oldest going first.
const HIT_SECONDS: f64 = 3.0;
const MAX_HITS: usize = 192;
const MAX_POCKS: usize = 96;
/// A beam's colour before the client has set one: a laser red.
pub const LASER_RED: [u8; 3] = [255, 60, 40];

/// The hit Enhanced draws for effect `index`, if it draws one.
#[must_use]
pub fn hit_of(index: usize) -> Option<(f32, f32, Option<usize>)> {
    HITS.iter()
        .find(|(i, ..)| *i == index)
        .map(|&(_, width, scorch, laser)| (width, scorch, laser))
}

impl Debris {
    #[must_use]
    pub fn new(on: bool) -> Self {
        if on {
            println!(
                "debris: Enhanced's pieces stand in for the burst's cards ({LEVER}=cards keeps the cards)"
            );
            println!(
                "debris: the pieces, chunks and burning brands rest {}",
                rest_word()
            );
        }
        if on {
            println!(
                "debris: an impact no card answers is drawn from the impact: Gauss {} ({GAUSS_ECHO_LEVER}), lasers', machine guns' hits and autocannons' shells {} ({IMPACT_ECHO_LEVER}); the simulation's pool is not changed",
                if gauss_echo() { "on" } else { "off" },
                if impact_echo() { "on" } else { "off" },
            );
        }
        if on {
            println!(
                "debris: a burning wreck's pops are drawn at its flying parts and then on the ground under it {} ({}=fixed for where the simulation put them, at the hips); the burn's place and damage are not changed",
                if pops::chosen() { "(on)" } else { "(off)" },
                pops::LEVER,
            );
        }
        Self {
            on,
            normals: on && along_normal(),
            shakes: !std::env::var(SHAKE_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off")),
            refused_drawn: refused_drawn(on),
            gauss_echo: gauss_echo(),
            impact_echo: impact_echo(),
            wreck_pops: on && pops::chosen(),
            shrinks: wreck_fire_shrinks(on),
            fires_shrink: fire_end_shrinks(
                on.then_some("debris: the flamers' and infernos' fires"),
            ),
            flamer_at_feet: flamer_at_feet(on),
            ground_fires: Vec::new(),
            chunks: on && {
                let chosen = chunks::chosen();
                if !chosen {
                    println!(
                        "debris: no chunks out of the ground and buildings ({}=off)",
                        chunks::LEVER
                    );
                }
                chosen
            },
            craters_on: on && {
                let chosen = craters::chosen();
                if !chosen {
                    println!(
                        "debris: no craters in the drawn ground ({}=off)",
                        craters::LEVER
                    );
                }
                chosen
            },
            craters: {
                let look = craters::Look::from_env();
                if on && craters::chosen() {
                    println!(
                        "debris: craters pressed into the drawn ground where heavy hits land (ADR 0125; {}=off for none): radius x{}, depth x{} ({}, {}), scorch {}, bend x{}, cavity {} ({}, {}, {}), missiles x{} ({}), dirt in the bowl {} ({}=off for the indent)",
                        craters::LEVER,
                        look.size,
                        look.depth,
                        craters::SIZE_LEVER,
                        craters::DEPTH_LEVER,
                        look.scorch,
                        look.bend,
                        look.cavity,
                        craters::SCORCH_LEVER,
                        craters::BEND_LEVER,
                        craters::CAVITY_LEVER,
                        look.missiles,
                        craters::MISSILES_LEVER,
                        look.dirt,
                        craters::DIRT_LEVER,
                    );
                }
                craters::Craters::new(look)
            },
            holes_on: on && {
                let chosen = holes::chosen();
                if !chosen {
                    println!(
                        "debris: no holes in buildings' drawn faces ({}=off)",
                        holes::LEVER
                    );
                }
                chosen
            },
            holes: {
                let look = holes::Look::from_env();
                if on && holes::chosen() {
                    println!(
                        "debris: holes blown in buildings' drawn faces where heavy hits land (ADR 0125; {}=off for none): radius x{}, depth x{} ({}, {}), scorch {} ({})",
                        holes::LEVER,
                        look.size,
                        look.depth,
                        holes::SIZE_LEVER,
                        holes::DEPTH_LEVER,
                        look.scorch,
                        holes::SCORCH_LEVER,
                    );
                }
                holes::Holes::new(look)
            },
            columns_on: on && columns::announced(),
            columns: columns::Columns::new(columns::Choice::from_env()),
            soil: SOIL,
            laser_colours: [LASER_RED; 3],
            rest_at_hit: rest_at_hit(),
            hull_on: on && hull::chosen(),
            flash: if on {
                let chosen = flash::Choice::from_env();
                if chosen != flash::Choice::Off {
                    let (table, unknown) = flash::Table::from_env();
                    println!(
                        "debris: a flash of light at a weapon's hit ({}={}; ADR 0255): {} ({}; {}=flown for the flown look, lasers and machine guns only; soft|bright|clamped the earlier looks; {}), merged within {}, at most {} a frame, ranked under every other light; {}=off for none",
                        flash::LEVER,
                        if chosen == flash::Choice::All {
                            "all"
                        } else {
                            "ground: none for a hit on a Mech"
                        },
                        match table.kind {
                            flash::Kind::Classes => "by weapon class, clamped",
                            flash::Kind::Flown(word) => word,
                        },
                        table.summary(),
                        flash::LOOK_LEVER,
                        table.tune_line(),
                        flash::MERGE_REACH,
                        flash::MOST_OFFERED,
                        flash::LEVER,
                    );
                    if !unknown.is_empty() {
                        println!(
                            "debris: {} not understood: {unknown:?} ([class.]strength, reach, life, hold, glow, surface; classes large, medium, small, round, ppc, gauss, cannon, lrm, srm, heavy)",
                            flash::TUNE_LEVER
                        );
                    }
                }
                chosen
            } else {
                flash::Choice::Off
            },
            flash_table: flash::Table::from_env().0,
            destruction_seen: flash::destruction_seen(),
            destruction: (on && flash::destruction_on()).then(|| {
                let (look, unknown) = flash::destruction_from_env();
                println!(
                    "debris: a white-hot flash at a Mech the moment it is destroyed ({}=on; ADR 0255): peak {}, reach {}, full {} s and gone by {} s ({})",
                    flash::DESTRUCTION_LEVER,
                    look.peak,
                    look.reach,
                    look.hold,
                    look.life,
                    look.tune_line_for(flash::DESTRUCTION_TUNE_LEVER),
                );
                if !unknown.is_empty() {
                    println!(
                        "debris: {} not understood: {unknown:?} (strength, reach, life, hold, glow, surface)",
                        flash::DESTRUCTION_TUNE_LEVER
                    );
                }
                look
            }),
            radiate: on
                .then(flash::radiate_from_env)
                .flatten()
                .map(|(look, unknown)| {
                    println!(
                        "debris: a front of light radiating from a Mech's destruction ({}={}; ADR 0255's fourth amendment): {} ({} lights on the front)",
                        flash::DESTRUCTION_LEVER,
                        flash::RADIATE_WORD,
                        look.tune_line(),
                        look.lights,
                    );
                    if !unknown.is_empty() {
                        println!(
                            "debris: {} not understood: {unknown:?} (speed, radius, band, strength, life, lights)",
                            flash::RADIATE_TUNE_LEVER
                        );
                    }
                    look
                }),
            pulse: on.then(flash::pulse_from_env).flatten().map(|(look, unknown)| {
                println!(
                    "debris: the destruction flash as rapid pulses, seeded by each destruction ({}=pulse or pulse-radiate; ADR 0255's fifth amendment): {}",
                    flash::DESTRUCTION_LEVER,
                    look.tune_line(),
                );
                if !unknown.is_empty() {
                    println!(
                        "debris: {} not understood: {unknown:?} (fewest, most, shortest, longest, weakest, strongest, weight, rate, dip, seed, tons)",
                        flash::PULSE_TUNE_LEVER
                    );
                }
                look
            }),
            ..Self::default()
        }
    }

    /// Whether a hit on a hull is drawn on the hull ([`hull::chosen`]),
    /// under Enhanced's debris.
    #[must_use]
    pub fn hull_on(&self) -> bool {
        self.hull_on
    }

    /// **The craters the ground draws** (ADR 0125): none under Classic,
    /// `MERCS_CRATERS=off` or before the first heavy hit on the ground.
    #[must_use]
    pub fn craters(&self) -> &[mercs_render::device::TerrainCrater] {
        self.craters.drawn()
    }

    /// **The holes the world's faces draw** (ADR 0125's building holes):
    /// none under Classic, `MERCS_HOLES=off` or before the first heavy hit
    /// on a building.
    #[must_use]
    pub fn holes(&self) -> &[mercs_render::device::WallHole] {
        self.holes.drawn()
    }

    /// **The ground's colour**, from the floor's image (`None` keeps
    /// [`SOIL`]).
    #[must_use]
    pub fn with_ground(mut self, floor: Option<&mercs_render::texture::Texture>) -> Self {
        if let Some(soil) = floor.and_then(mean_colour) {
            self.soil = soil;
            if self.on {
                println!("debris: the ground's colour {soil:?}, the floor image's mean");
            }
        }
        self
    }

    /// The ground's colour (sRGB): the floor image's mean, or [`SOIL`].
    #[must_use]
    pub fn soil(&self) -> [u8; 3] {
        self.soil
    }

    /// **Whether the burst's cards and their trails are left undrawn**:
    /// the pieces are on and the GPU world draws them (`gpu_world`). The
    /// CPU stage draws no pieces, so it keeps the cards.
    #[must_use]
    pub fn replaces_cards(&self, gpu_world: bool) -> bool {
        self.on && gpu_world
    }

    /// **Where a flamer's or an inferno's fire on a Mech burns now**: the
    /// place the stream struck it (`Effect::struck_place`) on the Mech the
    /// card rides (`Effect::anchor`), placed by where that Mech stands and
    /// faces now ([`on_mech`]). `None` for any other effect, off a Mech,
    /// once no Mech has its handle, and under [`FLAMER_AT_LEVER`]`=feet`,
    /// where the card is drawn at its own position (the Mech's feet, as
    /// the original sets it).
    ///
    /// Both presets draw the fire here (ADR 0122's amendments of
    /// 2026-11-05): Enhanced's flames and Classic's card
    /// (`Client::world_seen`). The damage pulse is the simulation's and
    /// stays at the card's own position, the feet.
    #[must_use]
    pub fn flamer_on_mech(
        &self,
        runtime: &MissionRuntime,
        effect: &mercs_sim::effects::Effect,
    ) -> Option<[f64; 3]> {
        let (anchor, local) = flamer_struck(effect, self.flamer_at_feet)?;
        on_mech(runtime, anchor, local)
    }

    /// **Whether effect `index`'s card is left undrawn**: a burst's, or an
    /// explosion's ([`EXPLOSIONS`]), where the pieces stand in
    /// ([`Self::replaces_cards`]).
    #[must_use]
    pub fn hides(&self, index: usize, gpu_world: bool) -> bool {
        self.replaces_cards(gpu_world)
            && (index == BURST_INDEX
                || index == FLAMER_FIRE
                || explosion_of(index).is_some()
                || hit_of(index).is_some())
    }

    /// **The explosions drawn**, for a review (a probe prints where each
    /// stands).
    #[cfg(test)]
    #[must_use]
    pub fn drawn_blasts(&self) -> Vec<Blast> {
        self.blasts.borrow().clone()
    }

    /// What struck the ground's cover since this was last asked.
    pub fn take_cover(&mut self) -> Vec<crate::dressing::wear::Strike> {
        std::mem::take(&mut self.cover)
    }

    /// **The cover's pieces thrown aside** where a blast cleared it (ADR
    /// 0209 section 11; the owner: "throwing pieces of foilage aside when
    /// blasted by missile or autocannon fire"): each clearing's scraps of
    /// leaf, as the throws' pieces fly, tumble and lie. Presentation only.
    pub fn throw_cover(
        &mut self,
        runtime: &MissionRuntime,
        thrown: &[crate::dressing::wear::Thrown],
    ) {
        if !self.on || thrown.is_empty() {
            return;
        }
        let gravity = GRAVITY * f64::from(runtime.effects.debris_gravity().1.multiplier());
        let soil = self.soil.map(|c| f32::from(c) / 255.0);
        let throws = self.throws.get_mut();
        for scraps in thrown {
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let seed = (scraps.tick as u32).wrapping_mul(0x9E37_79B9)
                ^ (scraps.at[0] as i64 as u32).wrapping_mul(0x85EB_CA6B)
                ^ (scraps.at[2] as i64 as u32)
                ^ 0x1EAF_0000;
            let mut throw = Throw {
                seed,
                tick: scraps.tick,
                at: scraps.at,
                surface: Surface::Cover {
                    leaf: scraps.leaf,
                    reach: scraps.reach,
                    count: scraps.count,
                },
                ground: scraps.at[1],
                rests: Vec::new(),
                soil,
                gravity,
                dust: false,
                seen: scraps.tick,
                culled: false,
                normal: None,
            };
            // Each rests where it comes down, as the step's other pieces
            // (not under `MERCS_DEBRIS_REST=hit`).
            if !self.rest_at_hit {
                throw.settle(true, rest_ground(&runtime.support, throw.at));
            }
            throws.push(throw);
        }
        let excess = throws.len().saturating_sub(MAX_THROWS);
        throws.drain(..excess);
    }

    /// **The explosions as the trees feel them**
    /// (`dressing::blast_push`): each one held, where and when it went off
    /// and its fireball across.
    #[must_use]
    pub fn tree_blasts(&self) -> Vec<crate::dressing::blast_push::Blast> {
        self.blasts
            .borrow()
            .iter()
            .map(|blast| crate::dressing::blast_push::Blast {
                at: blast.at,
                tick: blast.tick,
                width: blast.width,
            })
            .collect()
    }

    /// **A stomped car blown up** at `at` on `tick` (the city uplift;
    /// presentation only): a small blast on the ground under it, its light
    /// and shake as any blast's. Nothing with the debris off.
    pub fn stomp_blast(&self, runtime: &MissionRuntime, at: [f64; 3], tick: i32) {
        if !self.on {
            return;
        }
        let gravity = GRAVITY * f64::from(runtime.effects.debris_gravity().1.multiplier());
        #[allow(clippy::cast_possible_truncation)]
        let ground = f64::from(runtime.support.height_below(
            at[0] as f32,
            at[2] as f32,
            at[1] as f32 + 200.0,
        ));
        let (width, height, electric, brands) = STOMP_BLAST;
        self.blasts.borrow_mut().push(Blast {
            at: [at[0], ground + 80.0, at[2]],
            ground,
            width,
            height,
            electric,
            nuke: false,
            shell: false,
            gauss: None,
            brands,
            gravity,
            tick,
            seen: tick,
            culled: false,
            lands: None,
            echo: false,
            normal: None,
        });
    }

    /// **A vehicle stomped** at `at` on `tick` (the city uplift; looks
    /// only): a ring of dust out along the ground under it. Nothing with the
    /// debris off.
    pub fn stomp_dust(&self, runtime: &MissionRuntime, at: [f64; 3], tick: i32) {
        if !self.on {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let ground = f64::from(runtime.support.height_below(
            at[0] as f32,
            at[2] as f32,
            at[1] as f32 + 200.0,
        ));
        self.stomps
            .borrow_mut()
            .push(([at[0], ground, at[2]], tick));
    }

    /// **Answer every card the simulation has thrown since the last call**,
    /// each by a throw from where it is, of what `surface` says is there;
    /// and every piece of scenery removed since, by its rubble, in the
    /// colours `scenery` gives it. A heavy hit on a building blows a hole
    /// in the drawn face `meet` finds on the shot's line through the hit
    /// ([`holes::answer`]): along `way` through `at`, from `before` back to
    /// `after` on (world units).
    pub fn observe(
        &mut self,
        runtime: &MissionRuntime,
        surface: impl Fn([f64; 3]) -> Surface,
        scenery: impl Fn(usize) -> [[u8; 3]; 2],
        wet: impl Fn([f64; 3]) -> bool,
        meet: impl Fn([f64; 3], [f64; 3], f64, f64) -> Option<holes::Met>,
    ) {
        if !self.on {
            return;
        }
        let gravity = GRAVITY * f64::from(runtime.effects.debris_gravity().1.multiplier());
        let tick = runtime.tick;
        // A burning wreck's pops (ADR 0254): where they are drawn.
        let wreck_pops = self.wreck_pops;
        let height_under = |x: f32, z: f32, y: f32| runtime.support.height_below(x, z, y);
        // A clock run back (a mission begun again) keeps no fire.
        if tick < self.clock.get() {
            self.wreck_fires.clear();
            self.flamer_kept.clear();
            self.smoulders.clear();
            self.blowouts.get_mut().clear();
            self.impacts_tick = None;
            self.craters.clear();
            self.craters_tick = None;
            self.holes.clear();
            self.holes_tick = None;
            self.columns.clear();
        }
        self.clock.set(tick);
        let soil = self.soil.map(|c| f32::from(c) / 255.0);
        let throws = self.throws.get_mut();
        let marks = self.marks.get_mut();
        // A mark `width` across at `at`, on the ground's slope over its
        // own reach.
        let mark = |at: [f64; 3], width: f32| {
            // (The relief solid as for the pieces, so a wide mark in a valley
            // does not lean up to the floor plane.)
            let under = rest_ground(&runtime.support, at);
            let height = |dx: f64, dz: f64| under(at[0] + dx, at[2] + dz, at[1] + 300.0);
            let reach = f64::from(width) * 0.5;
            Mark {
                at,
                width,
                slope: [
                    (height(reach, 0.0) - height(-reach, 0.0)) / (2.0 * reach),
                    (height(0.0, reach) - height(0.0, -reach)) / (2.0 * reach),
                ],
                tick,
                seen: tick,
                culled: false,
                normal: None,
            }
        };
        // **A shot's mark** (ADR 0239): on its slope as [`mark`] lays it,
        // or on the face the shot struck where that is steeper than a slope
        // holds ([`STEEP`]), at the hit itself (`hit`) rather than the
        // ground under it.
        let normals = self.normals;
        let struck_at = |at: [f64; 3]| normals.then(|| struck_normal(runtime, at)).flatten();
        // **On the drawn hull** (ADR 0239's fourth part): a card whose shot
        // struck a drawn actor, at its place on the hull and about its
        // normal; any other as `struck_at` answers it. (Kept for the
        // review's print; the client sets them again before each step.)
        let hulls = std::mem::take(&mut self.hull);
        let drawn_at = |at: [f64; 3]| struck_place(runtime, &hulls, normals, at);
        let shot_mark = |under: [f64; 3], hit: [f64; 3], width: f32, n: Option<[f64; 3]>| match n
            .filter(|n| n[1] < STEEP)
        {
            Some(n) => Mark {
                at: hit,
                slope: [0.0, 0.0],
                normal: Some(n),
                ..mark(hit, width)
            },
            None => mark(under, width),
        };
        // A heavy hit's chunks (ADR 0118's second part), once a step.
        if self.chunks && self.impacts_tick != Some(tick) {
            self.impacts_tick = Some(tick);
            let started = std::time::Instant::now();
            chunks::answer(
                self.blowouts.get_mut(),
                runtime,
                soil,
                gravity,
                &scenery,
                &wet,
                !self.rest_at_hit,
                self.normals,
            );
            settled(&CHUNKS_SETTLED, started.elapsed());
        }
        // A heavy hit's crater in the drawn ground (ADR 0125), once a step.
        if self.craters_on && self.craters_tick != Some(tick) {
            // The stress's craters (a cost run's instrument), at the first
            // step.
            let stress = craters::stress_count();
            if self.craters_tick.is_none()
                && stress > 0
                && let Some(pilot) = runtime.pilots.first()
            {
                let me = pilot.mech.position;
                let centre = craters::stress_at().unwrap_or([f64::from(me.x), f64::from(me.z)]);
                #[allow(clippy::cast_possible_truncation)]
                let height = |x: f64, z: f64| {
                    runtime
                        .support
                        .height_below(x as f32, z as f32, me.y + 30_000.0)
                };
                let stamped = if craters::stress_mixed() {
                    craters::stress_mix(stress, centre, self.craters.look, height)
                } else {
                    craters::stress(stress, centre, self.craters.look, height)
                };
                for crater in stamped {
                    self.craters.add(crater);
                }
                println!(
                    "debris: {} craters stamped about ({:.0}, {:.0}) ({}={stress})",
                    self.craters.drawn().len(),
                    centre[0],
                    centre[1],
                    craters::STRESS_LEVER
                );
            }
            self.craters_tick = Some(tick);
            craters::answer(&mut self.craters, runtime, &wet);
        }
        // A heavy hit's hole in a building's drawn face (ADR 0125), once a
        // step.
        if self.holes_on && self.holes_tick != Some(tick) {
            // The stress's holes (a cost run's instrument), at the first
            // step: where a fan of lines from the player's eye meets the
            // drawn faces ahead.
            let stress = holes::stress_count();
            if !self.holes_stressed
                && stress > 0
                && tick >= holes::stress_tick()
                && let Some(pilot) = runtime.pilots.first()
            {
                let me = pilot.mech.position;
                let eye = [f64::from(me.x), f64::from(me.y) + 800.0, f64::from(me.z)];
                // Ahead is `(sin, cos)` of the heading in world `x`, `z`.
                let (sin, cos) = f64::from(pilot.mech.heading_degrees).to_radians().sin_cos();
                let heading = cos.atan2(sin);
                let class = holes::stress_class();
                for (k, way) in holes::stress_lines(stress, heading).into_iter().enumerate() {
                    if let Some(met) = meet(eye, way, 0.0, 30_000.0) {
                        #[allow(clippy::cast_possible_truncation)]
                        let seed = (k as u32).wrapping_mul(0x9E37_79B9) ^ 0x00B0_5000;
                        self.holes.add(holes::Hole::new(
                            class,
                            self.holes.look,
                            met,
                            usize::MAX,
                            seed,
                            0,
                        ));
                    }
                }
                self.holes_stressed = true;
                println!(
                    "debris: {} holes stamped ahead of the player at tick {tick} ({}={stress}, {:?})",
                    self.holes.drawn().len(),
                    holes::STRESS_LEVER,
                    class,
                );
            }
            self.holes_tick = Some(tick);
            holes::answer(&mut self.holes, runtime, &wet, &meet);
        }
        // Their smoke (ADR 0152): a column over every crater but an LRM's
        // and out of every hole made this step.
        let (fresh_craters, fresh_holes) = (self.craters.take_fresh(), self.holes.take_fresh());
        for crater in &fresh_craters {
            self.cover.push(crate::dressing::wear::Strike {
                at: [crater.at[0], f64::from(crater.height), crater.at[1]],
                what: crate::dressing::wear::Struck::Crater {
                    radius: f64::from(crater.radius),
                },
                tick,
            });
        }
        if self.columns_on {
            let choice = self.columns.choice;
            // The stress's columns (a cost run's instrument), at the first
            // step: ahead of the player, no crater under them.
            let stress = columns::stress_count();
            if !self.columns_stressed
                && stress > 0
                && let Some(pilot) = runtime.pilots.first()
            {
                self.columns_stressed = true;
                let me = pilot.mech.position;
                // Ahead is `(sin, cos)` of the heading in world `x`, `z`.
                let (sin, cos) = f64::from(pilot.mech.heading_degrees).to_radians().sin_cos();
                let places =
                    columns::stress_places(stress, [f64::from(me.x), f64::from(me.z)], [sin, cos]);
                for (k, [x, z]) in places.into_iter().enumerate() {
                    #[allow(clippy::cast_possible_truncation)]
                    let y = runtime
                        .support
                        .height_below(x as f32, z as f32, me.y + 30_000.0);
                    #[allow(clippy::cast_possible_truncation)]
                    let seed = (k as u32).wrapping_mul(0x9E37_79B9) ^ 0x0053_7000;
                    self.columns.add(
                        columns::Column::crater([x, f64::from(y), z], seed, tick, choice),
                        tick,
                    );
                }
                println!(
                    "debris: {} smoke columns made ahead of the player at tick {tick} ({}={stress}, aged {} s)",
                    self.columns.smoking(tick),
                    columns::STRESS_LEVER,
                    choice.aged,
                );
            }
            for crater in fresh_craters.iter().filter(|c| columns::smokes(c.class)) {
                let at = [crater.at[0], f64::from(crater.height), crater.at[1]];
                self.columns
                    .add(columns::Column::crater(at, crater.seed, tick, choice), tick);
            }
            for hole in &fresh_holes {
                self.columns.add(
                    columns::Column::hole(
                        hole.at,
                        hole.normal,
                        hole.piece,
                        hole.seed,
                        tick,
                        choice,
                    ),
                    tick,
                );
            }
        }
        let blowouts = self.blowouts.get_mut();
        // A static object blown up: rubble from its box.
        for &index in &runtime.scenery_removed {
            if !self.removed.insert(index) {
                continue;
            }
            // Its holes go with it (ADR 0125), and their smoke (ADR 0152).
            self.holes.remove_piece(index);
            self.columns.remove_piece(index);
            let Some(piece) = runtime.scenery.get(index) else {
                continue;
            };
            let (min, max) = (piece.min, piece.max);
            let at = [
                f64::from(min.x + max.x) * 0.5,
                f64::from(min.y + max.y) * 0.5,
                f64::from(min.z + max.z) * 0.5,
            ];
            let half = [
                f64::from(max.x - min.x) * 0.5,
                f64::from(max.y - min.y) * 0.5,
                f64::from(max.z - min.z) * 0.5,
            ];
            #[allow(clippy::cast_possible_truncation)]
            let ground = f64::from(
                runtime
                    .support
                    .height_below(at[0] as f32, at[2] as f32, max.y),
            );
            #[allow(clippy::cast_possible_truncation)]
            let width = (2.2 * half[0].max(half[2])).clamp(320.0, 2_500.0) as f32;
            marks.push(mark([at[0], ground, at[2]], width));
            #[allow(clippy::cast_possible_truncation)]
            throws.push(Throw {
                seed: (index as u32).wrapping_mul(0x9E37_79B9) ^ tick as u32,
                tick,
                at,
                surface: Surface::Rubble {
                    colours: scenery(index),
                    half,
                },
                ground,
                soil,
                gravity,
                dust: true,
                seen: tick,
                culled: false,
                rests: Vec::new(),
                normal: None,
            });
        }
        // An explosion's card: drawn as one instead; a burning wreck's pop
        // as a flare.
        let blasts = self.blasts.get_mut();
        // The step's new explosion cards, by index and place, for the
        // impacts the pool refused (below).
        let mut placed: Vec<(usize, mercs_sim::movement::Vector3)> = Vec::new();
        for effect in runtime.effects.live() {
            if self
                .newest
                .is_some_and(|newest| effect.generation <= newest)
            {
                continue;
            }
            let Some(mut explosion) = explosion_of(effect.index) else {
                continue;
            };
            placed.push((effect.index, effect.position));
            let p = effect.position;
            let pop = effect.index == 3 && burning_wreck_near(runtime, p);
            if pop {
                explosion = POP;
            }
            let (width, height, electric, brands) = explosion;
            let at = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
            // The surface a shot struck there (ADR 0239), on a drawn hull
            // where it struck one; a wreck's pop has none, and a death and
            // a nuke stay where they are.
            let (at, normal) = if pop {
                // Drawn at a flying part, or on the ground under the wreck,
                // not at the hips (ADR 0254); a missile's card at an impact
                // is not a wreck's pop and stays.
                let moved = wreck_pops
                    .then(|| pops::place(runtime, effect, POP_REACH, height_under))
                    .flatten();
                (moved.map_or(at, |(moved, _)| moved), None)
            } else if effect.index == 13 || effect.index == NUKE_INDEX {
                (at, struck_at(at))
            } else {
                let (at, normal, _) = drawn_at(at);
                (at, normal)
            };
            #[allow(clippy::cast_possible_truncation)]
            let ground = f64::from(runtime.support.height_below(
                at[0] as f32,
                at[2] as f32,
                at[1] as f32 + 200.0,
            ));
            // A PPC on the ground scorches it (its sear drawn with it,
            // `Self::plumes`).
            if electric && at[1] - ground < ON_GROUND {
                marks.push(shot_mark([at[0], ground, at[2]], at, PPC_MARK, normal));
            }
            // A nuke scorches the ground wide, in patches each lying on its
            // own slope.
            let nuke = effect.index == NUKE_INDEX;
            if nuke {
                let (middle, each, out, round) = NUKE_MARKS;
                marks.push(mark([at[0], ground, at[2]], middle));
                for k in 0..round {
                    let turn = f64::from(k) / f64::from(round) * std::f64::consts::TAU + 0.4;
                    let (x, z) = (at[0] + turn.cos() * out, at[2] + turn.sin() * out);
                    let y = rest_ground(&runtime.support, at)(x, z, f64::from(p.y) + 5_000.0);
                    marks.push(mark([x, y, z], each));
                }
            }
            blasts.push(Blast {
                at,
                ground,
                width,
                height,
                electric,
                nuke,
                shell: false,
                gauss: None,
                brands,
                gravity,
                tick,
                seen: tick,
                culled: false,
                lands: None,
                echo: false,
                normal,
            });
            // A death in the cover blasts it clear and lights it.
            if effect.index == 13 && at[1] - ground < DEATH_OVER_COVER {
                self.cover.push(crate::dressing::wear::Strike {
                    at: [at[0], ground, at[2]],
                    what: crate::dressing::wear::Struck::Death {
                        width: f64::from(width),
                    },
                    tick,
                });
            }
            // A death plays out: secondary bursts about the first, later.
            if effect.index == 13 {
                for (k, &(delay, share)) in SECONDARIES.iter().enumerate() {
                    #[allow(clippy::cast_possible_truncation)]
                    let k = k as u32;
                    #[allow(clippy::cast_sign_loss)]
                    let r = |channel: u32| unit(tick as u32 ^ 0x5EC0_0000, k, channel);
                    let reach = f64::from(width) * 0.35;
                    #[allow(clippy::cast_possible_truncation)]
                    let later = tick + (delay * STEPS_PER_SECOND).round() as i32;
                    blasts.push(Blast {
                        at: [
                            at[0] + (2.0 * r(1) - 1.0) * reach,
                            at[1] + f64::from(width) * (0.1 + 0.3 * r(2)),
                            at[2] + (2.0 * r(3) - 1.0) * reach,
                        ],
                        ground,
                        width: width * share,
                        height: height * 0.6,
                        electric: false,
                        nuke: false,
                        shell: false,
                        gauss: None,
                        brands: 4,
                        gravity,
                        tick: later,
                        seen: tick,
                        culled: false,
                        lands: None,
                        echo: false,
                        normal: None,
                    });
                }
            }
        }
        // **An impact the pool refused still explodes** (the owner's report
        // of checklist 23: "some LRMs are not exploding upon reaching their
        // target, rather they just simply disappear"). The spawner refuses a
        // fourth card of an index within 5 m and a card with no free slot
        // of its index, so a salvo of fifteen on one target places three
        // and the rest strike unseen. Each impact of an explosion's index
        // with no new card at its point is answered by the same explosion,
        // marked an echo: no brands, no light, no shake, and the first to
        // go past the most held ([`REFUSED_LEVER`]`=hidden` for none).
        if self.refused_drawn {
            for impact in refused_impacts(&runtime.step_impacts, &placed) {
                // On the drawn hull where it struck one (ADR 0239's fourth
                // part).
                let on_hull = runtime
                    .step_impacts
                    .iter()
                    .position(|i| std::ptr::eq(i, impact))
                    .and_then(|k| hulls.get(k).copied().flatten());
                let index = (impact.impact_effect & 0xFF) as usize;
                if !runtime.effects.can_spawn(index) {
                    continue;
                }
                let Some(explosion) = explosion_of(index) else {
                    continue;
                };
                let p = impact.position;
                let (width, height, electric, _) = if index == 3 && burning_wreck_near(runtime, p) {
                    POP
                } else {
                    explosion
                };
                let (at, normal) = match on_hull {
                    Some(hit) => (
                        hit.drawn(hull::lift()),
                        normals.then(|| hull_normal(hit.normal)).flatten(),
                    ),
                    None => (
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        normals.then(|| impact_normal(runtime, impact)).flatten(),
                    ),
                };
                #[allow(clippy::cast_possible_truncation)]
                let ground = f64::from(runtime.support.height_below(
                    at[0] as f32,
                    at[2] as f32,
                    at[1] as f32 + 200.0,
                ));
                blasts.push(Blast {
                    at,
                    ground,
                    width,
                    height,
                    electric,
                    nuke: false,
                    shell: false,
                    gauss: None,
                    brands: 0,
                    gravity,
                    tick,
                    seen: tick,
                    culled: false,
                    lands: None,
                    echo: true,
                    normal,
                });
            }
        }
        // The flamers' and infernos' fires.
        self.flamer_fires.clear();
        let mut cards = Vec::new();
        for effect in runtime.effects.live().filter(|e| e.index == FLAMER_FIRE) {
            // On a Mech, where the shot struck it (ADR 0122's amendment of
            // 2026-11-05), unless `MERCS_FLAMER_AT=feet`; else the ground
            // under its card (a Mech's feet, as the original sets it).
            let on = flamer_struck(effect, self.flamer_at_feet);
            let p = effect.position;
            let at = on
                .and_then(|(anchor, local)| on_mech(runtime, anchor, local))
                .unwrap_or_else(|| {
                    let ground = runtime.support.height_below(p.x, p.z, p.y + 200.0);
                    [f64::from(p.x), f64::from(ground), f64::from(p.z)]
                });
            // A fire new this step on the ground lights the cover there.
            if on.is_none() && self.newest.is_none_or(|newest| effect.generation > newest) {
                self.cover.push(crate::dressing::wear::Strike {
                    at,
                    what: crate::dressing::wear::Struck::Flamer,
                    tick,
                });
            }
            if self.fires_shrink {
                // As before ADR 0122's part three: catching, dying down
                // over its card's last moments, gone with its card.
                #[allow(clippy::cast_precision_loss)]
                let (lit, left) = (
                    effect.elapsed_ticks() as f32 / STEPS_PER_SECOND as f32,
                    effect.remaining_ticks as f32 / STEPS_PER_SECOND as f32,
                );
                let burning = (lit.min(left) / FLAMER_FIRE_EASE).min(1.0);
                self.flamer_fires
                    .push((at, burning, effect.generation, PlumeKind::Fire, burning));
            } else {
                cards.push((
                    effect.generation,
                    at,
                    effect.elapsed_ticks(),
                    effect.remaining_ticks,
                    effect.anchor,
                    on.map(|(_, local)| local),
                ));
            }
        }
        if !self.fires_shrink {
            // Catching, then going out at its card's end, kept until its
            // last smoke is done.
            keep_flamer_fires(&mut self.flamer_kept, &cards, tick);
            // One on a Mech rides it, its smoke too once it is out.
            ride_flamer_fires(&mut self.flamer_kept, |anchor, local| {
                on_mech(runtime, anchor, local)
            });
            // A Mech its fires rode smoulders a while after the last goes
            // out, from where that one burnt on it, where the Mech is.
            keep_smoulders(
                &mut self.smoulders,
                &self.flamer_kept,
                tick,
                |anchor, on| smoulder_place(runtime, anchor, on),
            );
            for fire in &self.flamer_kept {
                self.flamer_fires.push((
                    fire.at,
                    fire.caught(tick),
                    fire.seed,
                    out_kind(fire.out, tick),
                    fire.light(tick),
                ));
            }
        }
        // The wrecks burning, for their fires.
        self.fires.clear();
        let burns: Vec<_> = runtime
            .effects
            .wrecks()
            .iter()
            .filter(|wreck| wreck.remaining_ticks > 0)
            .map(|wreck| {
                let p = wreck.position;
                let ground = runtime.support.height_below(p.x, p.z, p.y + 200.0);
                (
                    wreck.of,
                    [f64::from(p.x), f64::from(ground), f64::from(p.z)],
                    wreck.remaining_ticks,
                    mercs_sim::effects::WRECK_BURN_TICKS - wreck.remaining_ticks,
                )
            })
            .collect();
        if self.shrinks {
            // Before ADR 0118: catching over its first seconds, dying down
            // over its last, gone with its burn.
            #[allow(clippy::cast_precision_loss)]
            for &(of, at, left, burnt) in &burns {
                let left = left as f32 / STEPS_PER_SECOND as f32;
                let lit = burnt as f32 / STEPS_PER_SECOND as f32;
                let burning = (left / WRECK_FIRE_DYING)
                    .min(lit / WRECK_FIRE_CATCHING)
                    .min(1.0);
                let seed = of.unwrap_or(0) ^ WRECK_FIRE_SEED;
                self.fires
                    .push((at, burning, seed, PlumeKind::Fire, burning));
            }
        } else {
            // Catching over its first seconds; going out at its burn's
            // end, kept until its last smoke is done.
            keep_fires(&mut self.wreck_fires, &burns, tick);
            for fire in &self.wreck_fires {
                self.fires.push((
                    fire.at,
                    fire.caught,
                    fire.seed,
                    fire.kind(tick),
                    fire.light(tick),
                ));
            }
        }
        // A blast's ground fires still burning or smoking when it is let go
        // are kept on their own until their last smoke is done (ADR 0122).
        let shrinks = self.shrinks;
        let ground_fires = &mut self.ground_fires;
        ground_fires.retain(|fire| fire.drawn(tick));
        blasts.retain(|blast| {
            let lasts = if blast.nuke {
                NUKE_SECONDS
            } else {
                EXPLOSION_SECONDS
            };
            let kept = !blast.culled && f64::from(tick - blast.tick) / STEPS_PER_SECOND < lasts;
            if !kept && !blast.culled && !shrinks {
                ground_fires.extend(blast.ground_fires_out().filter(|fire| fire.drawn(tick)));
            }
            kept
        });
        let excess = ground_fires.len().saturating_sub(MAX_GROUND_FIRES);
        ground_fires.drain(..excess);
        make_room(blasts);
        // A burst's cards are spawned together at one point: the first of
        // them on the ground throws the dust and leaves the mark.
        let mut last: Option<[f64; 3]> = None;
        // (The step's Gauss impacts a burst card matched, and those it
        // answered with a strike: [`GAUSS_ECHO_LEVER`] draws the rest.)
        let mut carded: Vec<*const mercs_sim::projectiles::Impact> = Vec::new();
        let mut answered: Vec<*const mercs_sim::projectiles::Impact> = Vec::new();
        for effect in runtime.effects.live() {
            if effect.index != BURST_INDEX
                || self
                    .newest
                    .is_some_and(|newest| effect.generation <= newest)
            {
                continue;
            }
            let p = effect.position;
            let card = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
            let first = last.is_none_or(|l| (0..3).any(|i| (l[i] - card[i]).abs() > 100.0));
            last = Some(card);
            // The ground's or a face's normal there (ADR 0239); a Mech's
            // hull keeps the world's up, unless the shot is drawn on the
            // drawn hull (its fourth part): there, about its normal, of the
            // struck actor's armour.
            let (at, found, on_hull) = drawn_at(card);
            // A wreck's own pop (ADR 0254): the burst's pieces fly from a
            // flying part or the ground under the wreck, not from the hips.
            // What it struck stays what the hips struck (burnt armour: no
            // dust, no mark), so the pop looks as before, where it is drawn.
            let moved = wreck_pops
                .then(|| pops::place(runtime, effect, POP_REACH, height_under))
                .flatten();
            let struck = on_hull
                .and_then(|hit| hit.surface)
                .unwrap_or_else(|| surface(card));
            let normal = (on_hull.is_some()
                || matches!(struck, Surface::Ground | Surface::Building { .. }))
            .then_some(found)
            .flatten();
            let wreck_pop = moved.is_some();
            let at = moved.map_or(at, |(moved, _)| moved);
            #[allow(clippy::cast_possible_truncation)]
            let ground = f64::from(runtime.support.height_below(
                at[0] as f32,
                at[2] as f32,
                at[1] as f32 + 200.0,
            ));
            let on_ground = struck == Surface::Ground && at[1] - ground < ON_GROUND;
            // Dust off the ground, a puff of smoke off a Mech; none off a
            // burst in the air.
            // (A wreck's own pops throw neither: its fire burns on.)
            let burnt = matches!(struck, Surface::Armour { burnt: true, .. });
            // (Where a heavy hit's chunks raise their own dust, not this.)
            let dust = first
                && !burnt
                && !wreck_pop
                && (on_ground || struck != Surface::Ground)
                && !blowouts.iter().any(|b| {
                    b.tick == tick
                        && b.dust
                        && (b.at[0] - at[0]).hypot(b.at[2] - at[2]) < ROUND_REACH
                        && (b.at[1] - at[1]).abs() < ROUND_REACH
                });
            if first && on_ground && !wreck_pop {
                marks.push(shot_mark([at[0], ground, at[2]], at, MARK_WIDTH, normal));
            }
            throws.push(Throw {
                seed: effect.generation,
                tick,
                at,
                surface: struck,
                ground,
                soil,
                gravity,
                dust,
                seen: tick,
                culled: false,
                rests: Vec::new(),
                normal,
            });
            // The round that threw it, the step's impact there: an
            // autocannon's shell bursts, a Gauss slug strikes.
            let round = runtime.step_impacts.iter().find(|i| {
                let p = i.position;
                #[allow(clippy::cast_possible_wrap)]
                let ballistic = i.impact_effect == BURST_INDEX as i32;
                ballistic
                    && (f64::from(p.x) - card[0]).hypot(f64::from(p.z) - card[2]) < ROUND_REACH
                    && (f64::from(p.y) - card[1]).abs() < ROUND_REACH
            });
            if let Some(r) = round {
                carded.push(std::ptr::from_ref(r));
            }
            let Some(round) = round.filter(|_| first && !burnt) else {
                continue;
            };
            answered.push(std::ptr::from_ref(round));
            let blast = Blast {
                at,
                ground,
                width: 0.0,
                height: 0.0,
                electric: false,
                nuke: false,
                shell: false,
                gauss: None,
                brands: 0,
                gravity,
                tick,
                seen: tick,
                culled: false,
                lands: None,
                echo: false,
                normal,
            };
            if is_gauss(round.weapon_type) {
                let d = round.direction;
                let line = [f64::from(d.x), f64::from(d.y), f64::from(d.z)];
                // (The face's or the sheet's colour, as its building's puff
                // and its chunks' dust take it.)
                let face = match struck {
                    Surface::Building { colours } | Surface::Rubble { colours, .. } => {
                        Some(colours[0])
                    }
                    _ => None,
                };
                if trace_sparks() {
                    println!(
                        "gauss strike: tick {tick} at ({:.0}, {:.0}, {:.0}), ground {ground:.0}, normal {normal:?}, struck {struck:?}",
                        at[0], at[1], at[2]
                    );
                }
                blasts.push(Blast {
                    width: GAUSS_WIDTH,
                    height: GAUSS_WIDTH,
                    gauss: Some(GaussStrike {
                        way: glancing_off(line, normal),
                        face,
                    }),
                    ..blast
                });
                // A heavier kick: more pieces of what it struck.
                for k in 1..GAUSS_THROWS {
                    throws.push(Throw {
                        seed: effect.generation ^ k.wrapping_mul(0x6A55_0000),
                        tick,
                        at,
                        surface: struck,
                        ground,
                        soil,
                        gravity,
                        dust: false,
                        seen: tick,
                        culled: false,
                        rests: Vec::new(),
                        normal,
                    });
                }
                // A gouge along its line on the ground.
                let flat = line[0].hypot(line[2]).max(1e-9);
                if on_ground {
                    for (k, &width) in GAUSS_GOUGE.iter().enumerate() {
                        #[allow(clippy::cast_precision_loss)]
                        let out = GAUSS_GOUGE_STEP * k as f64;
                        let (x, z) = (at[0] + line[0] / flat * out, at[2] + line[2] / flat * out);
                        let y = rest_ground(&runtime.support, at)(x, z, f64::from(p.y) + 300.0);
                        marks.push(mark([x, y, z], width));
                    }
                }
            } else {
                let (width, brands) = shell(round.damage);
                // A small calibre's burst leaves no crater (`chunks::Class`
                // begins at an AC/10's): it clears the cover itself.
                if on_ground && width < SHELL_CRATERS {
                    self.cover.push(crate::dressing::wear::Strike {
                        at: [at[0], ground, at[2]],
                        what: crate::dressing::wear::Struck::Crater {
                            radius: f64::from(width) * SHELL_CLEAR,
                        },
                        tick,
                    });
                }
                blasts.push(Blast {
                    width,
                    height: width * SHELL_RISE,
                    shell: true,
                    brands,
                    ..blast
                });
            }
        }
        // **A Gauss round's strike no burst card answered still strikes**
        // (the owner after flying `sig2scn1`: "when fired into a destructable
        // structure, the sparks effect does not appear. it does when firing
        // at a mech or terrain"; ADR 0239's fifth part). The strike above is
        // drawn from a fresh burst card, and the pool has 32 cards of the
        // burst's index, each living 10 s: with all 32 live `EffectPool::burst`
        // places none and the hit is scored unseen; and a card whose Mech the
        // round destroyed is dropped as burnt armour. Each of the step's Gauss
        // impacts no strike answered is drawn from the impact itself, as the
        // refused explosions are above: the flash, the sparks and the dust
        // at the drawn hull or the surface struck, and the pieces and the
        // gouge a card's strike throws. [`GAUSS_ECHO_LEVER`]`=off` draws
        // none.
        // (The step's new cards of every other index, each answering one
        // impact at its point: a laser's or a machine gun's hit has no
        // other picture than its card's.)
        let placed: Vec<(usize, mercs_sim::movement::Vector3)> = runtime
            .effects
            .live()
            .filter(|e| self.newest.is_none_or(|newest| e.generation > newest))
            .map(|e| (e.index, e.position))
            .collect();
        let card_for = matched_cards(&runtime.step_impacts, &placed);
        // The impacts this step's echoes drew, for the census.
        let mut echoed: Vec<*const mercs_sim::projectiles::Impact> = Vec::new();
        if self.gauss_echo || self.impact_echo {
            for (k, impact) in runtime.step_impacts.iter().enumerate() {
                #[allow(clippy::cast_possible_wrap)]
                let burst = impact.impact_effect == BURST_INDEX as i32;
                let gauss = is_gauss(impact.weapon_type);
                // (The Gauss's echo is [`GAUSS_ECHO_LEVER`]'s; every other
                // ballistic round bursts as a shell, [`IMPACT_ECHO_LEVER`]'s.)
                if impact.shot_down
                    || !burst
                    || (gauss && !self.gauss_echo)
                    || (!gauss && !self.impact_echo)
                {
                    continue;
                }
                let ptr = std::ptr::from_ref(impact);
                if answered.contains(&ptr) {
                    continue;
                }
                echoed.push(ptr);
                let carded = carded.contains(&ptr);
                let p = impact.position;
                let on_hull = hulls.get(k).copied().flatten();
                let (at, normal) = match on_hull {
                    Some(hit) => (
                        hit.drawn(hull::lift()),
                        normals.then(|| hull_normal(hit.normal)).flatten(),
                    ),
                    None => (
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        normals.then(|| impact_normal(runtime, impact)).flatten(),
                    ),
                };
                #[allow(clippy::cast_possible_truncation)]
                let ground = f64::from(runtime.support.height_below(
                    at[0] as f32,
                    at[2] as f32,
                    at[1] as f32 + 200.0,
                ));
                let struck = on_hull
                    .and_then(|hit| hit.surface)
                    .unwrap_or_else(|| surface(at));
                let burnt = matches!(struck, Surface::Armour { burnt: true, .. });
                let on_ground = struck == Surface::Ground && at[1] - ground < ON_GROUND;
                let face = match struck {
                    Surface::Building { colours } | Surface::Rubble { colours, .. } => {
                        Some(colours[0])
                    }
                    _ => None,
                };
                let d = impact.direction;
                let line = [f64::from(d.x), f64::from(d.y), f64::from(d.z)];
                if trace_sparks() {
                    println!(
                        "{} (echo, {}): tick {tick} at ({:.0}, {:.0}, {:.0}), ground {ground:.0}, normal {normal:?}, struck {struck:?}",
                        if gauss { "gauss strike" } else { "shell burst" },
                        if carded {
                            "its card dropped"
                        } else {
                            "no card"
                        },
                        at[0],
                        at[1],
                        at[2]
                    );
                }
                // A shell's burst as its card gives it (the calibre's
                // fireball, its brands, its sparks); the Gauss's strike.
                let (width, height, shell_burst, brands, gauss_strike) = if gauss {
                    (
                        GAUSS_WIDTH,
                        GAUSS_WIDTH,
                        false,
                        0,
                        Some(GaussStrike {
                            way: glancing_off(line, normal),
                            face,
                        }),
                    )
                } else {
                    let (width, brands) = shell(impact.damage);
                    (width, width * SHELL_RISE, true, brands, None)
                };
                blasts.push(Blast {
                    at,
                    ground,
                    width,
                    height,
                    electric: false,
                    nuke: false,
                    shell: shell_burst,
                    gauss: gauss_strike,
                    brands,
                    gravity,
                    tick,
                    seen: tick,
                    culled: false,
                    lands: None,
                    echo: false,
                    normal,
                });
                // What a card's strike throws besides: the ordinary card's
                // own throw (with its dust) when no card made one, and a
                // heavier kick of pieces and the gouge; none off a Mech
                // already destroyed (its card's strike is dropped for it).
                if burnt {
                    continue;
                }
                #[allow(clippy::cast_sign_loss)]
                let seed = (tick as u32).wrapping_mul(0x9E37_79B9) ^ (k as u32).wrapping_add(1);
                let first = if carded { 1 } else { 0 };
                // A shell's card throws one piece; a slug's, its heavier kick.
                for j in first..(if gauss { GAUSS_THROWS } else { 1 }) {
                    let dust = j == 0
                        && (on_ground || struck != Surface::Ground)
                        && !blowouts.iter().any(|b| {
                            b.tick == tick
                                && b.dust
                                && (b.at[0] - at[0]).hypot(b.at[2] - at[2]) < ROUND_REACH
                                && (b.at[1] - at[1]).abs() < ROUND_REACH
                        });
                    throws.push(Throw {
                        seed: seed ^ j.wrapping_mul(0x6A55_0000),
                        tick,
                        at,
                        surface: struck,
                        ground,
                        soil,
                        gravity,
                        dust,
                        seen: tick,
                        culled: false,
                        rests: Vec::new(),
                        normal,
                    });
                }
                if !gauss {
                    // A small calibre's burst leaves no crater: it clears the
                    // cover itself, as its card's does.
                    if on_ground && !carded {
                        marks.push(shot_mark([at[0], ground, at[2]], at, MARK_WIDTH, normal));
                    }
                    if on_ground && width < SHELL_CRATERS {
                        self.cover.push(crate::dressing::wear::Strike {
                            at: [at[0], ground, at[2]],
                            what: crate::dressing::wear::Struck::Crater {
                                radius: f64::from(width) * SHELL_CLEAR,
                            },
                            tick,
                        });
                    }
                    continue;
                }
                if on_ground {
                    if !carded {
                        marks.push(shot_mark([at[0], ground, at[2]], at, MARK_WIDTH, normal));
                    }
                    let flat = line[0].hypot(line[2]).max(1e-9);
                    for (j, &width) in GAUSS_GOUGE.iter().enumerate() {
                        #[allow(clippy::cast_precision_loss)]
                        let out = GAUSS_GOUGE_STEP * j as f64;
                        let (x, z) = (at[0] + line[0] / flat * out, at[2] + line[2] / flat * out);
                        let y = rest_ground(&runtime.support, at)(x, z, f64::from(p.y) + 300.0);
                        marks.push(mark([x, y, z], width));
                    }
                }
            }
        }
        // A laser's or a machine gun's hit: its plume, and its scorch or
        // pock on the ground.
        let hits = self.hits.get_mut();
        let pocks = self.pocks.get_mut();
        // Each hit to draw: its effect's index, where it struck, its normal.
        let mut to_draw: Vec<(usize, [f64; 3], Option<[f64; 3]>)> = Vec::new();
        for effect in runtime.effects.live() {
            if self
                .newest
                .is_some_and(|newest| effect.generation <= newest)
                || hit_of(effect.index).is_none()
            {
                continue;
            }
            let p = effect.position;
            // The surface the shot struck (ADR 0239), on a drawn hull where
            // it struck one (its fourth part).
            let (at, normal, _) = drawn_at([f64::from(p.x), f64::from(p.y), f64::from(p.z)]);
            to_draw.push((effect.index, at, normal));
        }
        // **A laser's or a machine gun's hit no card answered** ([`IMPACT_ECHO_LEVER`]):
        // the card was refused (the crowd test, the index's slots, the pool),
        // so the impact itself draws the same hit, on the same surface (the
        // drawn hull's, the face's or the ground's), at most
        // [`ECHO_HITS_A_STEP`] of a family a step.
        let mut hit_echoed = vec![false; runtime.step_impacts.len()];
        if self.impact_echo {
            let mut a_step = [0usize; HITS.len()];
            for (k, impact) in runtime.step_impacts.iter().enumerate() {
                if impact.impact_effect < 0 || impact.shot_down || card_for[k] {
                    continue;
                }
                #[allow(clippy::cast_sign_loss)]
                let index = (impact.impact_effect & 0xFF) as usize;
                let Some(family) = HITS.iter().position(|(i, ..)| *i == index) else {
                    continue;
                };
                if a_step[family] >= ECHO_HITS_A_STEP {
                    continue;
                }
                a_step[family] += 1;
                hit_echoed[k] = true;
                let p = impact.position;
                let (at, normal) = match hulls.get(k).copied().flatten() {
                    Some(hit) => (
                        hit.drawn(hull::lift()),
                        normals.then(|| hull_normal(hit.normal)).flatten(),
                    ),
                    None => (
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        normals.then(|| impact_normal(runtime, impact)).flatten(),
                    ),
                };
                if trace_sparks() {
                    println!(
                        "hit (echo, effect {index}): tick {tick} at ({:.0}, {:.0}, {:.0}), normal {normal:?}",
                        at[0], at[1], at[2]
                    );
                }
                to_draw.push((index, at, normal));
            }
        }
        for (index, at, normal) in to_draw {
            let Some((width, scorch, laser)) = hit_of(index) else {
                continue;
            };
            #[allow(clippy::cast_possible_truncation)]
            let ground = f64::from(runtime.support.height_below(
                at[0] as f32,
                at[2] as f32,
                at[1] as f32 + 200.0,
            ));
            if at[1] - ground < ON_GROUND {
                pocks.push(shot_mark([at[0], ground, at[2]], at, scorch, normal));
                // A laser on the ground lights the cover there.
                if let Some(size) = laser {
                    self.cover.push(crate::dressing::wear::Strike {
                        at: [at[0], ground, at[2]],
                        what: crate::dressing::wear::Struck::Laser { size },
                        tick,
                    });
                }
            }
            hits.push(Hit {
                at,
                ground,
                width,
                laser,
                colour: laser.map_or(self.soil, |size| self.laser_colours[size]),
                tick,
                normal,
            });
            // Its flash of light (ADR 0255); none for a hit on a Mech's armour
            // under `ground`.
            if self.flash != flash::Choice::Off {
                let on_mech = matches!(surface(at), Surface::Armour { .. });
                let flashes = self.flash == flash::Choice::All || !on_mech;
                if trace_sparks() {
                    println!(
                        "impact flash: tick {tick} {} hit at ({:.0}, {:.0}, {:.0}) ground {ground:.0} on {} {}",
                        match laser {
                            Some(0) => "a large laser's",
                            Some(1) => "a medium laser's",
                            Some(_) => "a small laser's",
                            None => "a round's",
                        },
                        at[0],
                        at[1],
                        at[2],
                        if on_mech { "a Mech" } else { "the world" },
                        if flashes { "flashes" } else { "no flash" },
                    );
                }
                if flashes
                    && let Some(flash) = flash::of_class(
                        &self.flash_table,
                        flash::Class::of_laser(laser),
                        at,
                        normal,
                        laser.map_or(flash::ROUND_COLOUR, |size| {
                            self.laser_colours[size].map(|c| f32::from(c) / 255.0)
                        }),
                        tick,
                    )
                {
                    self.flashes.push(flash);
                }
            }
        }
        // **The other weapons' hits' flashes** (ADR 0255's third amendment;
        // the owner: "a light flash for PPC, Gauss, LRM and other weapon
        // impacts as well"): each step impact of a PPC, a Gauss, an
        // autocannon, a missile, a torpedo or an Arrow IV, whether its card
        // was drawn or refused, flashes in its class's colour where it
        // struck (on the drawn hull where it struck one); none for a shot an
        // anti-missile system brought down. Not under a flown look.
        if self.flash != flash::Choice::Off && self.flash_table.other_weapons() {
            for (k, impact) in runtime.step_impacts.iter().enumerate() {
                if impact.impact_effect < 0 || impact.shot_down {
                    continue;
                }
                #[allow(clippy::cast_sign_loss)]
                let index = (impact.impact_effect & 0xFF) as usize;
                let Some(class) = flash::Class::of_impact(index, impact.weapon_type, impact.damage)
                else {
                    continue;
                };
                let p = impact.position;
                let (at, normal) = match hulls.get(k).copied().flatten() {
                    Some(hit) => (
                        hit.drawn(hull::lift()),
                        normals.then(|| hull_normal(hit.normal)).flatten(),
                    ),
                    None => (
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        normals.then(|| impact_normal(runtime, impact)).flatten(),
                    ),
                };
                if self.flash == flash::Choice::Ground
                    && matches!(surface(at), Surface::Armour { .. })
                {
                    continue;
                }
                if trace_sparks() {
                    println!(
                        "impact flash: tick {tick} {} hit (effect {index}, weapon type {}, damage {:.1}) at ({:.0}, {:.0}, {:.0})",
                        class.word(),
                        impact.weapon_type,
                        impact.damage,
                        at[0],
                        at[1],
                        at[2],
                    );
                }
                if let Some(flash) =
                    flash::of_class(&self.flash_table, class, at, normal, class.colour(), tick)
                {
                    self.flashes.push(flash);
                }
            }
        }
        let life = self.flash_table.longest_life();
        self.flashes
            .retain(|f| f.tick <= tick && f64::from(tick - f.tick) / STEPS_PER_SECOND < life);
        let flash_life = self.destruction.map_or(0.0, |look| look.life);
        let radiate_life = self.radiate.map_or(0.0, |look| look.life);
        self.deaths.retain(|f| {
            // Under the pulses, their whole, or the front leaving from the last.
            let life = f.pulse.map_or(flash_life.max(radiate_life), |p| {
                p.total.max(p.release() + radiate_life)
            });
            f.tick <= tick && f64::from(tick - f.tick) / STEPS_PER_SECOND < life
        });
        hits.retain(|hit| f64::from(tick - hit.tick) / STEPS_PER_SECOND < HIT_SECONDS);
        let excess = hits.len().saturating_sub(MAX_HITS);
        hits.drain(..excess);
        pocks.retain(|pock| {
            !pock.culled && f64::from(tick - pock.tick) / STEPS_PER_SECOND < MARK_SECONDS
        });
        let excess = pocks.len().saturating_sub(MAX_POCKS);
        pocks.drain(..excess);
        // **`MERCS_IMPACT_CENSUS=1`** (lane wr6 gauss-strike): one line a
        // step impact, whether a card of its own effect was placed at its
        // point this step (a burst's within [`ROUND_REACH`]; any other
        // within a unit, each card answering one impact), so the census
        // says which weapons' pictures the full pool swallowed, and for a
        // Gauss round whether its strike was drawn.
        if impact_census() {
            let live = |index: usize| runtime.effects.live().filter(move |e| e.index == index);
            for (k, impact) in runtime.step_impacts.iter().enumerate() {
                if impact.impact_effect < 0 {
                    continue;
                }
                #[allow(clippy::cast_sign_loss)]
                let index = (impact.impact_effect & 0xFF) as usize;
                let p = impact.position;
                let ptr = std::ptr::from_ref(impact);
                let burst = index == BURST_INDEX;
                let card = if burst {
                    carded.contains(&ptr)
                } else {
                    card_for[k]
                };
                let echo = echoed.contains(&ptr) || hit_echoed[k];
                // Drawn before this lane's echoes: a card's picture (a burst
                // card's only where its blast was drawn).
                let before = if burst { answered.contains(&ptr) } else { card };
                let drawn = is_gauss(impact.weapon_type) && (before || echo);
                // Why no card, as the pool leaves it: its index's cards
                // within the crowd radius, its live cards, its slots.
                let crowd = live(index)
                    .filter(|e| {
                        (e.position.x - p.x).hypot(e.position.z - p.z)
                            < mercs_sim::effects::CROWD_RADIUS
                    })
                    .count();
                println!(
                    "impact census: tick {tick} weapon {} effect {index} source {} target {} card {} gauss_strike {} shot_down {} picture {} echo {} crowd {crowd} live {} slots {}",
                    impact.weapon_type,
                    impact.source,
                    impact.target,
                    u8::from(card),
                    u8::from(drawn),
                    u8::from(impact.shot_down),
                    u8::from(before || echo),
                    u8::from(echo),
                    live(index).count(),
                    runtime.effects.bound_slots(index),
                );
            }
        }
        if let Some(newest) = runtime.effects.live().map(|e| e.generation).max() {
            self.newest = Some(self.newest.map_or(newest, |n| n.max(newest)));
        }
        // Round six: the step's new pieces and brands each rest where they
        // come down (not under `MERCS_DEBRIS_REST=hit`).
        if !self.rest_at_hit {
            let started = std::time::Instant::now();
            for throw in throws.iter_mut().filter(|t| t.rests.is_empty()) {
                // (A Mech's shard flies off its hull, whatever it stands on.)
                let on_ground = matches!(throw.surface, Surface::Building { .. })
                    && struck_ground(runtime, throw.at);
                throw.settle(on_ground, rest_ground(&runtime.support, throw.at));
            }
            for blast in blasts.iter_mut().filter(|b| b.lands.is_none()) {
                blast.settle(rest_ground(&runtime.support, blast.at));
            }
            settled(&SETTLED, started.elapsed());
        }
        throws.retain(|throw| {
            !throw.culled && !throw.over(f64::from(tick - throw.tick) / STEPS_PER_SECOND)
        });
        let excess = throws.len().saturating_sub(MAX_THROWS);
        throws.drain(..excess);
        blowouts.retain(|b| !b.culled && !b.over(f64::from(tick - b.tick) / STEPS_PER_SECOND));
        let excess = blowouts.len().saturating_sub(chunks::MAX_BLOWOUTS);
        blowouts.drain(..excess);
        marks.retain(|mark| {
            !mark.culled && f64::from(tick - mark.tick) / STEPS_PER_SECOND < MARK_SECONDS
        });
        // A scorch mark where a thrown part first comes to rest, about
        // three times its radius across.
        for part in runtime.effects.parts() {
            let was_moving = self
                .parts
                .iter()
                .find(|last| last.owner == part.owner && last.node == part.node)
                .is_some_and(|last| last.mover.is_some());
            if was_moving && part.mover.is_none() {
                let p = part.position;
                let ground = f64::from(runtime.support.height_below(p.x, p.z, p.y + 100.0));
                let width = (part.radius * 3.0).clamp(100.0, 350.0);
                marks.push(mark([f64::from(p.x), ground, f64::from(p.z)], width));
            }
        }
        // A large one under a Mech that dies on the ground, half again its
        // clearance and more across.
        let pilots = runtime
            .pilots
            .iter()
            .map(|pilot| (pilot.actor_index.unwrap_or(usize::MAX), &pilot.mech));
        let ai = runtime
            .ai
            .iter()
            .map(|actor| (actor.actor_index, &actor.mech));
        for (key, mech) in pilots.chain(ai) {
            if !mech.destroyed || !self.dead.insert(key) {
                continue;
            }
            let p = mech.position;
            // **The destruction flash** (ADR 0255's second amendment), at the
            // Mech's middle the step it is first seen destroyed.
            if let Some(look) = self.destruction {
                let middle = (mech.classic_origin().y - p.y).max(300.0);
                let at = [f64::from(p.x), f64::from(p.y + middle), f64::from(p.z)];
                let mut death = flash::of_death(look, at, tick);
                // **The pulses** (the fifth amendment): their pattern picked
                // once, here, from the Mech's place, its actor and the tick.
                if let Some(pulse) = self.pulse {
                    let own = flash::seed_of(
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        key as u64,
                        tick,
                    );
                    let pattern = pulse.pattern(own, mech.spec.tonnage);
                    println!(
                        "destruction pulses: tick {tick} actor {key} {} ({}='seed={},tons={}' replays it)",
                        pattern.summary(),
                        flash::PULSE_TUNE_LEVER,
                        pattern.seed,
                        pattern.tons,
                    );
                    self.last_death = Some((at, own, mech.spec.tonnage));
                    death.pulse = Some(pattern);
                }
                self.deaths.push(death);
                if trace_sparks() {
                    println!(
                        "destruction flash: tick {tick} actor {key} at ({:.0}, {:.0}, {:.0})",
                        p.x,
                        p.y + middle,
                        p.z
                    );
                }
            }
            let ground = f64::from(runtime.support.height_below(p.x, p.z, p.y + 100.0));
            if f64::from(p.y) - ground > ON_GROUND {
                continue;
            }
            let clearance = (mech.classic_origin().y - p.y).max(300.0);
            let width = (clearance * 1.6).clamp(700.0, 1_400.0);
            marks.push(mark([f64::from(p.x), ground, f64::from(p.z)], width));
        }
        let excess = marks.len().saturating_sub(MAX_MARKS);
        marks.drain(..excess);
        // The thrown parts' places, every step a trail's puff is left,
        // while they fly and a while after.
        #[allow(clippy::cast_possible_truncation)]
        let every = (trail_spacing().map_or_else(trail_step, |_| TRAIL_STEP) * STEPS_PER_SECOND)
            .round() as i32;
        for part in runtime.effects.parts() {
            let p = part.position;
            let at = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
            let index = match self
                .part_trails
                .iter()
                .position(|t| t.owner == part.owner && t.node == part.node)
            {
                Some(index) => index,
                None => {
                    self.part_trails.push(PartTrail {
                        owner: part.owner,
                        node: part.node,
                        radius: part.radius,
                        rest: None,
                        places: std::collections::VecDeque::new(),
                        last: None,
                        waiting: 0,
                    });
                    self.part_trails.len() - 1
                }
            };
            let trail = &mut self.part_trails[index];
            if part.mover.is_none() && trail.rest.is_none() {
                trail.rest = Some(tick);
            }
            let smouldering = trail
                .rest
                .is_none_or(|rest| f64::from(tick - rest) / STEPS_PER_SECOND < SMOULDER_SECONDS);
            if smouldering && tick % every == 0 {
                match trail_spacing() {
                    None => trail
                        .places
                        .push_back((tick, at, trail_step() / TRAIL_STEP)),
                    Some((share, cap)) => {
                        // As `spaced` leaves a brand's: a new puff's width
                        // is the part's radius by 0.8.
                        trail.waiting += 1;
                        let reach = share * f64::from(trail.radius) * 0.8;
                        let leaves = trail.last.is_none_or(|(left, q)| {
                            let d = ((at[0] - q[0]).powi(2)
                                + (at[1] - q[1]).powi(2)
                                + (at[2] - q[2]).powi(2))
                            .sqrt();
                            d >= reach || f64::from(tick - left) / STEPS_PER_SECOND >= cap - 1e-9
                        });
                        if leaves {
                            trail.places.push_back((tick, at, f64::from(trail.waiting)));
                            trail.last = Some((tick, at));
                            trail.waiting = 0;
                        }
                    }
                }
            }
        }
        for trail in &mut self.part_trails {
            while trail
                .places
                .front()
                .is_some_and(|(at, _, _)| f64::from(tick - at) / STEPS_PER_SECOND >= TRAIL_SECONDS)
            {
                trail.places.pop_front();
            }
        }
        self.part_trails.retain(|trail| {
            !trail.places.is_empty()
                || runtime
                    .effects
                    .parts()
                    .iter()
                    .any(|p| p.owner == trail.owner && p.node == trail.node)
        });
        // The parts the simulation let go this step: kept where one that ran
        // out its time lies still.
        let parts = runtime.effects.parts();
        let ghosts = self.ghosts.get_mut();
        for gone in self.parts.iter().filter(|last| {
            !parts
                .iter()
                .any(|part| part.owner == last.owner && part.node == last.node)
        }) {
            if gone.remaining_ticks <= RAN_OUT && gone.mover.is_none() {
                let lived = mercs_sim::effects::THROWN_PART_LIFETIME_TICKS - gone.remaining_ticks;
                ghosts.push(Ghost {
                    part: *gone,
                    thrown: tick - lived,
                    seen: tick,
                    culled: false,
                });
            }
        }
        self.parts.clear();
        self.parts.extend_from_slice(parts);
        ghosts.retain(|ghost| ghost.drawn(tick).is_some());
        let excess = ghosts.len().saturating_sub(MAX_GHOSTS);
        ghosts.drain(..excess);
        self.hull = hulls;
    }

    /// **The thrown parts' copies to draw** at `tick`, beside the
    /// simulation's own.
    #[must_use]
    pub fn ghosts(&self, tick: i32) -> Vec<mercs_sim::effects::ThrownPart> {
        self.ghosts
            .borrow()
            .iter()
            .filter_map(|ghost| ghost.drawn(tick))
            .collect()
    }

    /// **The plumes the debris draws this view** (item 9's pass): the
    /// blast marks, to be drawn first, and the bursts' dust; about `eye`.
    #[must_use]
    pub fn plumes(&self, eye: [f64; 3]) -> (Vec<Plume>, Vec<Plume>) {
        let (mut marks, mut dust) = (vec![], vec![]);
        if !self.on {
            return (marks, dust);
        }
        #[allow(clippy::cast_possible_truncation)]
        let about = |at: [f64; 3]| std::array::from_fn(|i| (at[i] - eye[i]) as f32);
        #[allow(clippy::cast_sign_loss)]
        for mark in self.marks.borrow().iter().filter(|m| !m.culled) {
            marks.push(Plume {
                base: about(mark.at),
                width: mark.width,
                // On a face too steep for its slope, the face's normal (ADR
                // 0239).
                height: height_with(mark.normal),
                #[allow(clippy::cast_possible_truncation)]
                kind: PlumeKind::Mark(mark.slope.map(|s| (s * 1000.0).round() as i16)),
                seed: mark.tick as u32,
            });
        }
        let soil = self.soil;
        #[allow(clippy::cast_sign_loss)]
        for throw in self.throws.borrow().iter().filter(|t| t.dust && !t.culled) {
            dust.push(match throw.surface {
                // Off the surface struck, about its normal (ADR 0239): from
                // the hit itself, which lies on it.
                Surface::Ground if throw.normal.is_some() => Plume {
                    base: about(throw.at),
                    width: DUST_WIDTH,
                    height: DUST_HEIGHT,
                    kind: PlumeKind::Dust(soil, 0),
                    seed: seed_with(throw.tick as u32, throw.normal),
                },
                Surface::Ground | Surface::Cover { .. } => Plume {
                    base: about([throw.at[0], throw.ground, throw.at[2]]),
                    width: DUST_WIDTH,
                    height: DUST_HEIGHT,
                    kind: PlumeKind::Dust(soil, 0),
                    seed: throw.tick as u32,
                },
                // Off the plate about its normal where the hit is drawn on
                // the drawn hull (ADR 0239's fourth part).
                Surface::Armour { .. } => Plume {
                    base: about(throw.at),
                    width: PUFF_WIDTH,
                    height: PUFF_HEIGHT,
                    kind: PlumeKind::Dust(PUFF_GREY, 0),
                    seed: seed_with(throw.tick as u32, throw.normal),
                },
                Surface::Building { colours } => Plume {
                    base: about(throw.at),
                    width: PUFF_WIDTH,
                    height: PUFF_HEIGHT,
                    kind: PlumeKind::Dust(colours[0], 0),
                    seed: seed_with(throw.tick as u32, throw.normal),
                },
                // A cloud as wide as the object and as high, which the
                // shader keeps up longer the wider it is.
                #[allow(clippy::cast_possible_truncation)]
                Surface::Rubble { colours, half } => Plume {
                    base: about([throw.at[0], throw.ground, throw.at[2]]),
                    width: (2.4 * half[0].max(half[2])).clamp(300.0, 3_000.0) as f32,
                    height: (2.4 * half[1]).clamp(300.0, 3_000.0) as f32,
                    kind: PlumeKind::Dust(colours[0], 0),
                    seed: throw.tick as u32,
                },
            });
        }
        // A heavy hit's dust (ADR 0118's chunks), one a cluster, in the
        // ground's colour or the building's: higher than wide off the
        // ground, a wider puff off a face.
        if !cost_off().contains("chunks") {
            #[allow(clippy::cast_sign_loss)]
            for b in self
                .blowouts
                .borrow()
                .iter()
                .filter(|b| b.dust && !b.culled)
            {
                let width = b.class.law().dust;
                dust.push(match b.stuff {
                    chunks::Stuff::Ground(_) => Plume {
                        base: about(b.at),
                        width,
                        height: width * 1.15,
                        kind: PlumeKind::Dust(soil, 0),
                        seed: seed_with(b.tick as u32, b.normal),
                    },
                    chunks::Stuff::Building(colours) => Plume {
                        base: about(b.at),
                        width: width * 0.8,
                        height: width * 0.75,
                        kind: PlumeKind::Dust(colours[0], 0),
                        seed: seed_with(b.tick as u32, b.normal),
                    },
                });
            }
        }
        // A flamer's or an inferno's fire, catching and going out at its
        // card's end (ADR 0122's part three; dying down under
        // `MERCS_FIRE_END=shrink`).
        for &(at, size, seed, kind, _) in &self.flamer_fires {
            dust.push(Plume {
                base: about(at),
                width: FLAMER_FIRE_SIZE[0] * size,
                height: FLAMER_FIRE_SIZE[1] * size,
                kind,
                seed: seed ^ 0x0F1A_0000,
            });
        }
        // A burning wreck's fire (item 9's), going out at its burn's end
        // (ADR 0118; dying down under `MERCS_WRECK_FIRE=shrink`).
        for &(at, size, seed, kind, _) in &self.fires {
            dust.push(Plume {
                base: about(at),
                width: WRECK_FIRE[0] * size,
                height: WRECK_FIRE[1] * size,
                kind,
                seed,
            });
        }
        // A PPC's sear round its scorch, among the one-billboard run.
        for blast in self
            .blasts
            .borrow()
            .iter()
            .filter(|b| b.electric && !b.culled)
        {
            if blast.at[1] - blast.ground < ON_GROUND {
                // On the surface struck, in its plane (ADR 0239).
                let base = match blast.normal {
                    Some(_) => blast.at,
                    None => [blast.at[0], blast.ground, blast.at[2]],
                };
                #[allow(clippy::cast_sign_loss)]
                marks.push(Plume {
                    base: about(base),
                    width: PPC_MARK * SEAR_SHARE,
                    height: height_with(blast.normal),
                    kind: PlumeKind::Sear,
                    seed: blast.tick as u32,
                });
            }
        }
        // The smoke trailing the brands and the thrown parts.
        let puff = |at: [f64; 3], across: f64, cover: f64, seed: u32| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Plume {
                base: about(at),
                width: across as f32,
                height: (cover * 1_000.0) as f32,
                kind: PlumeKind::Puff(MURK),
                seed,
            }
        };
        for blast in self.blasts.borrow().iter().filter(|b| !b.culled) {
            let seconds = f64::from(self.clock.get() - blast.tick) / STEPS_PER_SECOND;
            for n in 0..blast.brands {
                #[allow(clippy::cast_sign_loss)]
                for (k, (at, across, cover)) in
                    blast.brand_smoke(n, seconds).into_iter().enumerate()
                {
                    #[allow(clippy::cast_possible_truncation)]
                    marks.push(puff(
                        at,
                        across,
                        cover,
                        blast.tick as u32 ^ n << 8 ^ k as u32,
                    ));
                }
            }
        }
        // A Mech smouldering after its flamers' fires went out.
        for smoulder in &self.smoulders {
            let now = self.clock.get();
            for &(left, at, thickest) in &smoulder.puffs {
                if let Some((at, across, cover)) = smoulder_puff(left, at, thickest, now) {
                    #[allow(clippy::cast_sign_loss)]
                    marks.push(Plume {
                        kind: PlumeKind::Puff(MECH_SMOULDER_GREY),
                        ..puff(at, across, cover, left as u32 ^ smoulder.anchor << 12)
                    });
                }
            }
        }
        // The smoke rising from the craters and the holes (ADR 0152).
        self.columns
            .puffs(self.clock.get(), self.wind, |at, across, cover, seed| {
                marks.push(Plume {
                    kind: PlumeKind::Puff(PUFF_GREY),
                    ..puff(at, across, cover, seed)
                });
            });
        for trail in &self.part_trails {
            let now = self.clock.get();
            for &(left, at, standing) in &trail.places {
                let age = f64::from(now - left) / STEPS_PER_SECOND;
                let share = age / TRAIL_SECONDS;
                let Some(cover) = trail_cover(age, standing) else {
                    continue;
                };
                let across = f64::from(trail.radius) * (0.8 + 3.0 * share.sqrt());
                #[allow(clippy::cast_sign_loss)]
                marks.push(puff(
                    [at[0], at[1] + 60.0 * age, at[2]],
                    across,
                    cover,
                    left as u32 ^ trail.node as u32,
                ));
            }
        }
        // The stomped vehicles' rings of dust, the spent let go.
        let now = self.clock.get();
        let mut stomps = self.stomps.borrow_mut();
        stomps.retain(|&(_, tick)| f64::from(now - tick) / STEPS_PER_SECOND < STOMP_SHOCK_KEPT);
        for &(at, tick) in stomps.iter() {
            #[allow(clippy::cast_sign_loss)]
            dust.push(Plume {
                base: about(at),
                width: STOMP_SHOCK,
                height: 0.0,
                kind: PlumeKind::Shock(self.soil),
                seed: tick as u32,
            });
        }
        drop(stomps);
        // The fires the brands started where they came down, and the
        // shockwave of a blast near the ground (laid under the rest).
        let soil = self.soil;
        for blast in self.blasts.borrow().iter().filter(|b| !b.culled) {
            let seconds = f64::from(self.clock.get() - blast.tick) / STEPS_PER_SECOND;
            if self.shrinks {
                for n in 0..blast.brands {
                    if let Some((at, width, height, burning)) = blast.ground_fire(n, seconds) {
                        #[allow(clippy::cast_sign_loss)]
                        dust.push(Plume {
                            base: about(at),
                            width: width * burning,
                            height: height * burning,
                            kind: PlumeKind::Fire,
                            seed: blast.tick as u32 ^ n << 4,
                        });
                    }
                }
            } else {
                // Going out (ADR 0122), as a wreck's fire does.
                for fire in blast.ground_fires_out().filter(|f| f.drawn(now)) {
                    dust.push(fire.plume(now, about(fire.at)));
                }
            }
            let small_shell = blast.shell && blast.width < SHELLS[3].1;
            // A blast on a surface its shot struck rings out in that
            // surface's plane from the hit (ADR 0239: the owner, "This should
            // also carry for the small shockwave"), a wall's or a slope's;
            // else on the ground under it, as before.
            let (base, near) = match blast.normal {
                Some(_) => (blast.at, true),
                None => (
                    [blast.at[0], blast.ground, blast.at[2]],
                    blast.at[1] - blast.ground < f64::from(blast.width) * SHOCK_HIGH,
                ),
            };
            if near && seconds >= 0.0 && !small_shell {
                // (Among the rest: the marks and puffs before it are drawn
                // one billboard each, `hardware::plumes::single_run`.)
                #[allow(clippy::cast_sign_loss)]
                dust.push(Plume {
                    base: about(base),
                    width: blast.width * SHOCK_REACH,
                    height: height_with(blast.normal),
                    kind: PlumeKind::Shock(soil),
                    seed: blast.tick as u32,
                });
            }
        }
        // The ground fires kept past their blasts, going out.
        for fire in self.ground_fires.iter().filter(|f| f.drawn(now)) {
            dust.push(fire.plume(now, about(fire.at)));
        }
        // The explosions' burning brands' flames, while they fly.
        for blast in self.blasts.borrow().iter().filter(|b| !b.culled) {
            let seconds = f64::from(self.clock.get() - blast.tick) / STEPS_PER_SECOND;
            for n in 0..blast.brands {
                if let Some((_, Some((head, length, thick, kind)))) = blast.brand(n, seconds) {
                    #[allow(clippy::cast_sign_loss)]
                    dust.push(Plume {
                        base: about(head),
                        width: length,
                        height: thick,
                        kind,
                        seed: blast.tick as u32 ^ n,
                    });
                }
            }
        }
        let sparks = crate::hardware::plumes::impact_sparks_on();
        let mut tally = Tally::default();
        #[allow(clippy::cast_sign_loss)]
        for blast in self.blasts.borrow().iter().filter(|b| !b.culled) {
            // A nuke's fireball, cap, stem and surge, each part its own
            // plume.
            if blast.nuke {
                for part in 0..NUKE_PARTS {
                    dust.push(Plume {
                        base: about([blast.at[0], blast.ground, blast.at[2]]),
                        width: blast.width,
                        height: blast.height,
                        kind: PlumeKind::Nuke { part, soil },
                        seed: blast.tick as u32,
                    });
                }
                continue;
            }
            // A Gauss slug's flash and its cone of sparks and fragments,
            // more sparks all round, and a heavier kick of dust off the
            // ground.
            // (Each further plume of an effect from its tick, numbered, under
            // `MERCS_IMPACT_SPARKS`; `off`, its tick XORed as before, never
            // drawn: [`further`].)
            if let Some(strike) = blast.gauss {
                let (bearing, climb) = bearing_climb(strike.way);
                // Its dust (ADR 0239's third part, `MERCS_GAUSS_DUST`):
                // mended, drawn before its flash and sparks, which add their
                // light over it (one pass, no sort: drawn after, its cover
                // darkened the flash's middle); off the surface struck along
                // its normal, from the hit itself where it struck a face; in
                // the colour of what it struck.
                let chosen = gauss_dust();
                let mended = match &chosen {
                    GaussDust::Mended { sizes, plumes } if sparks => Some(&sizes[..*plumes]),
                    _ => None,
                };
                if let Some(sizes) = mended
                    && (blast.at[1] - blast.ground < ON_GROUND || strike.face.is_some())
                {
                    let base = if blast.normal.is_some() || strike.face.is_some() {
                        blast.at
                    } else {
                        [blast.at[0], blast.ground, blast.at[2]]
                    };
                    for (again, &[width, height]) in (1u8..).zip(sizes) {
                        let plume = Plume {
                            base: about(base),
                            width,
                            height,
                            kind: PlumeKind::Dust(strike.face.unwrap_or(soil), again),
                            seed: seed_with(blast.tick as u32, blast.normal),
                        };
                        tally.count(Further::GaussDust, &plume, now);
                        dust.push(plume);
                    }
                }
                // (Its further sparks, `MERCS_GAUSS_SPARKS`; under
                // `MERCS_IMPACT_SPARKS=off` the five, not drawn, as before.)
                let further_sparks = if sparks {
                    gauss_sparks()
                } else {
                    GAUSS_SPARK_PLUMES
                };
                for k in 0..=further_sparks {
                    #[allow(clippy::cast_possible_truncation)]
                    let (seed, again) = further(
                        sparks,
                        blast.tick as u32,
                        k.wrapping_mul(0x9E37_79B9),
                        k as u8,
                    );
                    let plume = Plume {
                        base: about(blast.at),
                        width: blast.width,
                        height: if k == 0 { GAUSS_CONE } else { 1.0 },
                        kind: PlumeKind::Gauss {
                            bearing,
                            climb,
                            again,
                        },
                        seed,
                    };
                    if k > 0 {
                        tally.count(Further::GaussSparks, &plume, now);
                    }
                    dust.push(plume);
                }
                // As flown (`MERCS_GAUSS_DUST=flown`), or not drawn as before
                // (`MERCS_IMPACT_SPARKS=off`): over the flash, straight up
                // from the ground under the hit, in the soil's colour.
                if mended.is_none() && blast.at[1] - blast.ground < ON_GROUND {
                    let (seed, again) = further(sparks, blast.tick as u32, 0x6A55, 1);
                    let plume = Plume {
                        base: about([blast.at[0], blast.ground, blast.at[2]]),
                        width: GAUSS_DUST[0],
                        height: GAUSS_DUST[1],
                        kind: PlumeKind::Dust(soil, again),
                        seed,
                    };
                    tally.count(Further::GaussDust, &plume, now);
                    dust.push(plume);
                }
                continue;
            }
            dust.push(Plume {
                base: about(blast.at),
                width: blast.width,
                height: blast.height,
                kind: PlumeKind::Explosion {
                    electric: blast.electric,
                    sparks_only: false,
                    again: 0,
                },
                // About the surface struck (ADR 0239).
                seed: seed_with(blast.tick as u32, blast.normal),
            });
            // A PPC's further sparks (the owner: "a large number of white
            // sparks out from the impact point").
            if blast.electric {
                for k in 1..PPC_SPARK_PLUMES {
                    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                    let (seed, again) = further(
                        sparks,
                        blast.tick as u32,
                        k.wrapping_mul(0x9E37_79B9),
                        k as u8,
                    );
                    let plume = Plume {
                        base: about(blast.at),
                        width: blast.width,
                        height: blast.height,
                        kind: PlumeKind::Explosion {
                            electric: true,
                            sparks_only: true,
                            again,
                        },
                        seed: seed_with(seed, blast.normal),
                    };
                    tally.count(Further::PpcSparks, &plume, now);
                    dust.push(plume);
                }
            }
            // A shell's hot sparks.
            if blast.shell {
                let (seed, again) = further(sparks, blast.tick as u32, 0x5E11, 1);
                let plume = Plume {
                    base: about(blast.at),
                    width: blast.width,
                    height: blast.height,
                    kind: PlumeKind::Explosion {
                        electric: false,
                        sparks_only: true,
                        again,
                    },
                    seed: seed_with(seed, blast.normal),
                };
                tally.count(Further::ShellSparks, &plume, now);
                dust.push(plume);
            }
        }
        tally.say(now, sparks);
        // The lasers' and machine guns' hits, and their scorches and pocks.
        #[allow(clippy::cast_sign_loss)]
        for pock in self.pocks.borrow().iter() {
            marks.push(Plume {
                base: about(pock.at),
                width: pock.width,
                height: height_with(pock.normal),
                #[allow(clippy::cast_possible_truncation)]
                kind: PlumeKind::Mark(pock.slope.map(|s| (s * 1000.0).round() as i16)),
                seed: pock.tick as u32,
            });
        }
        #[allow(clippy::cast_sign_loss, clippy::cast_precision_loss)]
        for hit in self.hits.borrow().iter() {
            dust.push(Plume {
                base: about(hit.at),
                width: hit.width,
                // A laser's size and one; a round's 0 on the ground, -1 in
                // the air (no dust).
                height: hit.laser.map_or(
                    if hit.at[1] - hit.ground < ON_GROUND {
                        0.0
                    } else {
                        -1.0
                    },
                    |size| (size + 1) as f32,
                ),
                kind: PlumeKind::Hit(hit.colour),
                // About the surface struck (ADR 0239).
                seed: seed_with(hit.tick as u32, hit.normal),
            });
        }
        // `MERCS_DEBRIS_COST_OFF` (a measuring lever): the named kinds left
        // out, to find what the debris's cost is spent on.
        let off = cost_off();
        let kept = |p: &Plume| match p.kind {
            PlumeKind::Puff(_) => !off.contains("trails"),
            PlumeKind::Streak { .. } => !off.contains("flames"),
            PlumeKind::Explosion { .. }
            | PlumeKind::Nuke { .. }
            | PlumeKind::Gauss { .. }
            | PlumeKind::Hit(_) => !off.contains("blasts"),
            PlumeKind::Fire | PlumeKind::FireOut(_) => !off.contains("fires"),
            PlumeKind::Dust(..) | PlumeKind::Shock(_) => !off.contains("dust"),
            PlumeKind::Mark(_) => !off.contains("marks"),
            _ => true,
        };
        marks.retain(kept);
        dust.retain(kept);
        (marks, dust)
    }

    /// **The debris's lights** (the owner: "proper lighting"): each
    /// explosion's flash and fireball, and each burning wreck's fire,
    /// flickering as item 9's fires do.
    #[must_use]
    pub fn lights(&self, falloff: bool) -> Vec<mercs_render::raster::PointLight> {
        if !self.on {
            return Vec::new();
        }
        let now = self.clock.get();
        let mut lights: Vec<_> = self
            .blasts
            .borrow()
            .iter()
            .filter(|blast| !blast.echo)
            .filter_map(|blast| {
                blast.light(f64::from(now - blast.tick) / STEPS_PER_SECOND, falloff)
            })
            .collect();
        // A main blast's first few ground fires, shrinking away as before
        // ADR 0122 under `MERCS_WRECK_FIRE=shrink`.
        for blast in self
            .blasts
            .borrow()
            .iter()
            .filter(|b| self.shrinks && b.brands >= 6 && !b.culled)
        {
            let seconds = f64::from(now - blast.tick) / STEPS_PER_SECOND;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for (at, _, height, burning) in (0..blast.brands)
                .filter_map(|n| blast.ground_fire(n, seconds))
                .take(GROUND_FIRE_LIGHTS)
            {
                lights.push(crate::plumes::fire_light(
                    mercs_render::math::Vec3::new(
                        at[0] as f32,
                        at[1] as f32 + height * 0.3,
                        at[2] as f32,
                    ),
                    blast.tick as u32,
                    seconds as f32,
                    falloff,
                    0.45 * burning * erratic(blast.tick as u32 ^ 0x6F, seconds),
                ));
            }
        }
        // Going out (ADR 0122): a main blast's first few ground fires still
        // lit, its blast's held or kept past it, the light fading with the
        // flames.
        if !self.shrinks {
            let blasts = self.blasts.borrow();
            let held = blasts
                .iter()
                .filter(|b| b.brands >= 6 && !b.culled)
                .flat_map(Blast::ground_fires_out);
            let mut counted: Vec<(i32, usize)> = Vec::new();
            for fire in held.chain(self.ground_fires.iter().copied()) {
                let share = fire.light(now);
                if !fire.main || !fire.drawn(now) || share <= 0.0 {
                    continue;
                }
                let count = match counted.iter_mut().find(|(from, _)| *from == fire.from) {
                    Some((_, count)) => count,
                    None => {
                        counted.push((fire.from, 0));
                        &mut counted.last_mut().expect("just pushed").1
                    }
                };
                if *count >= GROUND_FIRE_LIGHTS {
                    continue;
                }
                *count += 1;
                let seconds = f64::from(now - fire.from) / STEPS_PER_SECOND;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                lights.push(crate::plumes::fire_light(
                    mercs_render::math::Vec3::new(
                        fire.at[0] as f32,
                        fire.at[1] as f32 + fire.height * 0.3,
                        fire.at[2] as f32,
                    ),
                    fire.from as u32,
                    seconds as f32,
                    falloff,
                    0.45 * share * erratic(fire.from as u32 ^ 0x6F, seconds),
                ));
            }
        }
        // The flamers' fires, the nearest few by the list's order.
        #[allow(clippy::cast_possible_truncation)]
        // One gone out gives no light while its last smoke rises.
        for &(at, _, seed, _, burning) in self
            .flamer_fires
            .iter()
            .filter(|&&(.., kind, share)| share > 0.0 || !matches!(kind, PlumeKind::FireOut(_)))
            .take(FLAMER_FIRE_LIGHTS)
        {
            let seconds = f64::from(now) / STEPS_PER_SECOND;
            lights.push(crate::plumes::fire_light(
                mercs_render::math::Vec3::new(at[0] as f32, at[1] as f32 + 150.0, at[2] as f32),
                seed,
                seconds as f32,
                falloff,
                burning * 0.8 * erratic(seed ^ 0x0F1A_0000, seconds),
            ));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        for &(at, _, seed, kind, share) in &self.fires {
            // A fire gone out gives no light while its last smoke rises.
            if share <= 0.0 && matches!(kind, PlumeKind::FireOut(_)) {
                continue;
            }
            let seconds = f64::from(now) / STEPS_PER_SECOND;
            lights.push(crate::plumes::fire_light(
                mercs_render::math::Vec3::new(at[0] as f32, at[1] as f32 + 250.0, at[2] as f32),
                seed ^ WRECK_FIRE_SEED,
                seconds as f32,
                falloff,
                share * 1.4 * erratic(seed, seconds),
            ));
        }
        // **The destruction flash** (ADR 0255's second amendment): among the
        // debris's lights, so ranked as any other and never behind an
        // impact's flash (offered after the rest).
        if let Some(look) = self.destruction
            && !crate::graphics_settings::reduce_flashing()
        {
            lights.extend(flash::lights(
                &self.deaths,
                now,
                STEPS_PER_SECOND,
                &flash::Table::destruction(look, self.destruction_seen),
                falloff,
            ));
        }
        lights
    }

    /// **The radiating light's lights** (ADR 0255's fourth amendment,
    /// [`flash::radiate_lights`]): the fronts' lights about the destructions
    /// still alive, for the frame's list beside [`Self::lights`]; not among
    /// the lights that may cast the blast's shadows (a caster moving along
    /// the front each frame would swing them). None unless asked, under
    /// Classic or the box.
    #[must_use]
    pub fn radiate_lights(&self, falloff: bool) -> Vec<mercs_render::raster::PointLight> {
        match self.radiate {
            Some(look) if self.on && !crate::graphics_settings::reduce_flashing() => {
                flash::radiate_lights(
                    &self.deaths,
                    self.clock.get(),
                    STEPS_PER_SECOND,
                    look,
                    falloff,
                )
            }
            _ => Vec::new(),
        }
    }

    /// **The lasers' and machine guns' hits' flashes of light** (ADR 0255,
    /// [`flash`]), merged, for the places the frame's other lights leave
    /// (`light_pick::after_the_rest`). None off, under Classic or the box.
    #[must_use]
    pub fn flash_lights(&self, falloff: bool) -> Vec<mercs_render::raster::PointLight> {
        if !self.on
            || self.flash == flash::Choice::Off
            || crate::graphics_settings::reduce_flashing()
        {
            return Vec::new();
        }
        flash::lights(
            &self.flashes,
            self.clock.get(),
            STEPS_PER_SECOND,
            &self.flash_table,
            falloff,
        )
    }

    /// **The flashes' glows** seen from `eye` (world units; [`flash::glows`]),
    /// drawn as the beacons' glows are and again into the bloom's glow. None
    /// off, under Classic or the box, or with the look's glow 0.
    #[must_use]
    pub fn flash_glows(&self, falloff: bool, eye: [f64; 3]) -> Vec<mercs_render::halo::Halo> {
        if !self.on || crate::graphics_settings::reduce_flashing() {
            return Vec::new();
        }
        let mut glows = if self.flash == flash::Choice::Off {
            Vec::new()
        } else {
            flash::glows(
                &self.flashes,
                self.clock.get(),
                STEPS_PER_SECOND,
                &self.flash_table,
                falloff,
                eye,
            )
        };
        if let Some(look) = self.destruction {
            glows.extend(flash::glows(
                &self.deaths,
                self.clock.get(),
                STEPS_PER_SECOND,
                &flash::Table::destruction(look, self.destruction_seen),
                falloff,
                eye,
            ));
        }
        glows
    }

    /// **The destruction flash's look**, where it is on (the dial's second
    /// group), for the destructions from now on and the live flashes' light.
    pub fn set_destruction_look(&mut self, look: Option<flash::Look>) {
        if self.destruction.is_some() {
            self.destruction = look.or(self.destruction);
        }
    }

    /// **The radiating light's look**, where it is on (the dial's third
    /// group), for the live fronts and those to come.
    pub fn set_radiate_look(&mut self, look: Option<flash::Radiate>) {
        if self.radiate.is_some() {
            self.radiate = look.or(self.radiate);
        }
    }

    /// **The pulses' look**, where they are on (the dial's fourth group),
    /// for the destructions from now on.
    pub fn set_pulse_look(&mut self, look: Option<flash::Pulse>) {
        if self.pulse.is_some() {
            self.pulse = look.or(self.pulse);
        }
    }

    /// The death-card camera can also review the actual pulse and its bloom.
    /// This affects only the self-test still, never the mission's actors.
    pub fn stage_death_pulse(&mut self, at: [f64; 3]) {
        if let (Some(look), Some(pulse)) = (self.destruction, self.pulse) {
            // Frame zero has zero envelope. Sample the first pulse at 66 ms.
            let pattern = pulse.pattern(flash::seed_of(at, 1, self.clock.get()), 40);
            println!(
                "selftest: destruction pulse at {at:?}, {}",
                pattern.summary()
            );
            self.deaths.push(flash::Flash {
                pulse: Some(pattern),
                ..flash::of_death(look, at, self.clock.get() - 12)
            });
        }
    }

    /// **The last destruction's flash once more** (the dial's "Again"), from
    /// now, its pulses picked again under the look turned (a forced seed or
    /// tons, else the destruction's own): a picture only, nothing of the
    /// simulation's.
    pub fn again(&mut self) {
        let (Some(look), Some(pulse), Some((at, own, tons))) =
            (self.destruction, self.pulse, self.last_death)
        else {
            return;
        };
        let now = self.clock.get();
        let pattern = pulse.pattern(own, tons);
        println!(
            "destruction pulses again: tick {now} {} ({}='seed={},tons={}' replays it)",
            pattern.summary(),
            flash::PULSE_TUNE_LEVER,
            pattern.seed,
            pattern.tons
        );
        self.deaths.push(flash::Flash {
            pulse: Some(pattern),
            ..flash::of_death(look, at, now)
        });
    }

    /// **The dial's table** for the hits from now on, and the live flashes'
    /// light.
    pub fn set_flash_table(&mut self, table: flash::Table) {
        self.flash_table = table;
    }

    /// **The shake at `eye`** now: each explosion's, by how near, summed
    /// and held to one full shake; the eye's turn (pitch, yaw, degrees)
    /// and shift (world units). Nothing when off.
    #[must_use]
    pub fn shake(&self, eye: [f64; 3]) -> (f32, f32, [f32; 3]) {
        if !self.on || !self.shakes {
            return (0.0, 0.0, [0.0; 3]);
        }
        let now = self.clock.get();
        let mut total = [0.0_f64; 5];
        for blast in self.blasts.borrow().iter().filter(|b| !b.echo) {
            let seconds = f64::from(now - blast.tick) / STEPS_PER_SECOND;
            // A nuke's a long rumble.
            let dying = if blast.nuke {
                NUKE_SHAKE_SECONDS
            } else {
                SHAKE_SECONDS
            };
            if !(0.0..dying * 5.0).contains(&seconds) {
                continue;
            }
            let width = f64::from(blast.width);
            let d = (0..3)
                .map(|i| (blast.at[i] - eye[i]).powi(2))
                .sum::<f64>()
                .sqrt()
                / width;
            let near = 1.0 - ((d - SHAKE_NEAR) / (SHAKE_FAR - SHAKE_NEAR)).clamp(0.0, 1.0);
            // A small blast shakes less.
            let weight = (width / 1_400.0).clamp(0.2, 1.0);
            let strength = near * weight * (-seconds / dying).exp();
            #[allow(clippy::cast_sign_loss)]
            let r = |channel: u32| unit(blast.tick as u32, 7, channel) * std::f64::consts::TAU;
            for (k, rate) in [47.0, 39.0, 53.0, 61.0, 43.0].into_iter().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                let k32 = k as u32;
                total[k] += strength * (seconds * rate + r(70 + k32)).sin();
            }
        }
        let held = total.map(|t| t.clamp(-1.0, 1.0));
        #[allow(clippy::cast_possible_truncation)]
        (
            held[0] as f32 * SHAKE_DEGREES,
            held[1] as f32 * SHAKE_DEGREES * 0.7,
            [
                held[2] as f32 * SHAKE_SHIFT,
                held[3] as f32 * SHAKE_SHIFT * 0.6,
                held[4] as f32 * SHAKE_SHIFT,
            ],
        )
    }

    /// The lasers' and machine guns' hits held.
    #[must_use]
    pub fn hits(&self) -> usize {
        self.hits.borrow().len()
    }

    /// The explosions held.
    #[must_use]
    pub fn blasts(&self) -> usize {
        self.blasts.borrow().len()
    }

    /// **The heavy hits' chunks held**, for the review: the blowouts, their
    /// chunks, and the dust they raise.
    #[must_use]
    pub fn chunks(&self) -> (usize, u32, usize) {
        let blowouts = self.blowouts.borrow();
        (
            blowouts.len(),
            blowouts.iter().map(Blowout::count).sum(),
            blowouts.iter().filter(|b| b.dust).count(),
        )
    }

    /// **What the throws held struck**: the ground's, the armour's, the
    /// buildings' and the rubble's, for the review.
    #[must_use]
    pub fn tally(&self) -> [usize; 4] {
        let mut tally = [0; 4];
        for throw in self.throws.borrow().iter() {
            tally[match throw.surface {
                Surface::Ground | Surface::Cover { .. } => 0,
                Surface::Armour { .. } => 1,
                Surface::Building { .. } => 2,
                Surface::Rubble { .. } => 3,
            }] += 1;
        }
        tally
    }

    /// **Every piece and chunk as drawn at `tick`**, for the rest's census
    /// (`probe::debris_rest`): what threw it, and where it is.
    #[must_use]
    pub fn census(&self, tick: i32) -> Vec<Censused> {
        let mut out = Vec::new();
        for (k, throw) in self.throws.borrow().iter().enumerate() {
            let seconds = f64::from(tick - throw.tick) / STEPS_PER_SECOND;
            let kind = match throw.surface {
                Surface::Ground => "clod",
                Surface::Cover { .. } => "leaf",
                Surface::Armour { .. } => "shard",
                Surface::Building { .. } => "chip",
                Surface::Rubble { .. } => "rubble",
            };
            for n in 0..throw.pieces() {
                if let Some(placed) = throw.piece(n, seconds) {
                    out.push(Censused {
                        kind: kind.to_owned(),
                        source: k,
                        n,
                        at: throw.at,
                        ground: throw.rests.get(n as usize).map_or(throw.ground, |r| r[2]),
                        seconds,
                        placed,
                    });
                }
            }
        }
        for (k, blowout) in self.blowouts.borrow().iter().enumerate() {
            let seconds = f64::from(tick - blowout.tick) / STEPS_PER_SECOND;
            for n in 0..blowout.count() {
                if let Some((placed, _)) = blowout.chunk(n, seconds) {
                    out.push(Censused {
                        kind: format!("chunk-{:?}", blowout.class),
                        source: k,
                        n,
                        at: blowout.at,
                        ground: blowout.settles[n as usize],
                        seconds,
                        placed,
                    });
                }
            }
        }
        // The burning brands (the fire motes) lying, their embers, and the
        // ground fires they start (a fire's base as a point).
        for (k, blast) in self.blasts.borrow().iter().enumerate() {
            let seconds = f64::from(tick - blast.tick) / STEPS_PER_SECOND;
            for n in 0..blast.brands {
                if let Some(((rows, _), None)) = blast.brand(n, seconds) {
                    out.push(Censused {
                        kind: "brand".to_owned(),
                        source: k,
                        n,
                        at: blast.at,
                        ground: blast.ground,
                        seconds,
                        placed: Placed {
                            mesh: 0,
                            rows,
                            tint: [0.0; 3],
                        },
                    });
                }
                if let Some((at, ..)) = blast.ground_fire(n, seconds) {
                    out.push(Censused {
                        kind: "brand-fire".to_owned(),
                        source: k,
                        n,
                        at: blast.at,
                        ground: blast.ground,
                        seconds,
                        placed: Placed {
                            mesh: 0,
                            rows: std::array::from_fn(|i| [0.0, 0.0, 0.0, at[i]]),
                            tint: [0.0; 3],
                        },
                    });
                }
            }
        }
        for fire in &self.ground_fires {
            out.push(Censused {
                kind: "brand-fire".to_owned(),
                source: usize::MAX,
                n: 0,
                at: fire.at,
                ground: fire.at[1],
                seconds: 0.0,
                placed: Placed {
                    mesh: 0,
                    rows: std::array::from_fn(|i| [0.0, 0.0, 0.0, fire.at[i]]),
                    tint: [0.0; 3],
                },
            });
        }
        out
    }

    /// The blast marks held.
    #[must_use]
    pub fn marks(&self) -> usize {
        self.marks.borrow().len()
    }

    /// How many throws are held.
    #[must_use]
    pub fn throws(&self) -> usize {
        self.throws.borrow().len()
    }

    /// **Put the meshes on `device`**: after the dressing's, when it holds
    /// its set (`Dressing::adopt` appends them), or alone.
    pub fn adopt(
        &self,
        device: &mut Hardware,
        dressing: Option<&crate::dressing::Dressing>,
        gpu_world: bool,
    ) {
        if !self.on || !gpu_world {
            return;
        }
        let key = device.instanced_key();
        if let Some(base) = dressing.and_then(|d| d.debris_base(key)) {
            self.base.set(Some(base));
            return;
        }
        if key == Some(KEY) {
            self.base.set(Some(0));
            return;
        }
        match device.upload_instanced_with(&instanced_meshes(), &[], KEY) {
            Ok(held) => {
                self.base.set(Some(0));
                if !self.reported.replace(true) {
                    println!("debris: {held} meshes on the device");
                }
            }
            Err(reason) => {
                self.base.set(None);
                println!("debris: the device refused the pieces ({reason}); none drawn");
            }
        }
    }

    /// **The player's view** at `tick`: a throw unseen too long is culled.
    pub fn saw(&self, view_projection: Mat4, eye: [f64; 3], tick: i32) {
        if !self.on {
            return;
        }
        let planes = crate::dressing::frustum(view_projection);
        for throw in self.throws.borrow_mut().iter_mut() {
            let low = [
                throw.at[0] - 1_500.0 - eye[0],
                throw.ground - 200.0 - eye[1],
                throw.at[2] - 1_500.0 - eye[2],
            ];
            let high = [
                throw.at[0] + 1_500.0 - eye[0],
                throw.at[1] + 1_000.0 - eye[1],
                throw.at[2] + 1_500.0 - eye[2],
            ];
            throw.look(!crate::dressing::outside(&planes, low, high), tick);
        }
        for blowout in self.blowouts.borrow_mut().iter_mut() {
            let low = [
                blowout.at[0] - 1_500.0 - eye[0],
                blowout.at[1] - 800.0 - eye[1],
                blowout.at[2] - 1_500.0 - eye[2],
            ];
            let high = [
                blowout.at[0] + 1_500.0 - eye[0],
                blowout.at[1] + 1_000.0 - eye[1],
                blowout.at[2] + 1_500.0 - eye[2],
            ];
            blowout.look(!crate::dressing::outside(&planes, low, high), tick);
        }
        for blast in self.blasts.borrow_mut().iter_mut() {
            let reach = f64::from(blast.width.max(blast.height));
            let low = [
                blast.at[0] - reach - eye[0],
                blast.at[1] - reach - eye[1],
                blast.at[2] - reach - eye[2],
            ];
            let high = [
                blast.at[0] + reach - eye[0],
                blast.at[1] + 2.0 * reach - eye[1],
                blast.at[2] + reach - eye[2],
            ];
            let in_view = !crate::dressing::outside(&planes, low, high);
            if !blast.culled {
                blast.culled = unseen_too_long(&mut blast.seen, in_view, tick);
            }
        }
        for ghost in self.ghosts.borrow_mut().iter_mut() {
            let p = ghost.part.position;
            let reach = f64::from(ghost.part.radius) + 100.0;
            let low = [
                f64::from(p.x) - reach - eye[0],
                f64::from(p.y) - reach - eye[1],
                f64::from(p.z) - reach - eye[2],
            ];
            let high = [
                f64::from(p.x) + reach - eye[0],
                f64::from(p.y) + reach - eye[1],
                f64::from(p.z) + reach - eye[2],
            ];
            let in_view = !crate::dressing::outside(&planes, low, high);
            if !ghost.culled {
                ghost.culled = unseen_too_long(&mut ghost.seen, in_view, tick);
            }
        }
        for mark in self.marks.borrow_mut().iter_mut() {
            let low = [
                mark.at[0] - 200.0 - eye[0],
                mark.at[1] - 100.0 - eye[1],
                mark.at[2] - 200.0 - eye[2],
            ];
            let high = [
                mark.at[0] + 200.0 - eye[0],
                mark.at[1] + 100.0 - eye[1],
                mark.at[2] + 200.0 - eye[2],
            ];
            let in_view = !crate::dressing::outside(&planes, low, high);
            if !mark.culled {
                mark.culled = unseen_too_long(&mut mark.seen, in_view, tick);
            }
        }
    }

    /// **Draw one view's pieces**: the world's `frame`, the view's eye, and
    /// the simulation's tick. Nothing until the meshes are on the device.
    pub fn draw(
        &self,
        device: &mut dyn Device,
        frame: &ResidentWorldFrame<'_>,
        view_eye: [f64; 3],
        tick: i32,
    ) {
        let Some(base) = self.base.get() else {
            return;
        };
        if !self.on || !device.holds_instances() || cost_off().contains("pieces") {
            return;
        }
        let mut batches: BTreeMap<u32, Vec<ResidentInstance>> = BTreeMap::new();
        let (streaks_off, shards_off) = (
            cost_off().contains("streaks"),
            cost_off().contains("shards"),
        );
        for throw in self.throws.borrow().iter() {
            let seconds = f64::from(tick - throw.tick) / STEPS_PER_SECOND;
            let d = [0, 1, 2].map(|i| throw.at[i] - view_eye[i]);
            if throw.culled
                || seconds < 0.0
                || (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > REACH
            {
                continue;
            }
            let streaks = if streaks_off { 0 } else { FLASH_STREAKS };
            let flashes = (0..streaks).filter_map(|n| throw.flash(n, seconds));
            let sparks = (0..if streaks_off { 0 } else { throw.sparks() })
                .filter_map(|n| throw.spark(n, seconds));
            for (rows, glow) in flashes.chain(sparks) {
                batches
                    .entry(base + STREAK)
                    .or_default()
                    .push(ResidentInstance {
                        rows: about_eye(rows, view_eye),
                        colour: [0.0, 0.0, 0.0, 1.0],
                        sway: [0.0, 0.0],
                        lod_right: [1.0, 0.0],
                        morph: 0.0,
                        keep: mercs_render::device::KEEP_ALL,
                        glow,
                    });
            }
            for n in 0..if shards_off { 0 } else { throw.pieces() } {
                let Some(placed) = throw.piece(n, seconds) else {
                    continue;
                };
                let [r, g, b] = placed.tint;
                batches
                    .entry(base + placed.mesh)
                    .or_default()
                    .push(ResidentInstance {
                        rows: about_eye(placed.rows, view_eye),
                        colour: [r, g, b, 1.0],
                        sway: [0.0, 0.0],
                        lod_right: [1.0, 0.0],
                        morph: 0.0,
                        keep: mercs_render::device::KEEP_ALL,
                        glow: 0.0,
                    });
            }
        }
        // A heavy hit's chunks (ADR 0118); a PPC's glowing as they cool.
        let chunks_off = cost_off().contains("chunks");
        for blowout in self.blowouts.borrow().iter() {
            let seconds = f64::from(tick - blowout.tick) / STEPS_PER_SECOND;
            let d = [0, 1, 2].map(|i| blowout.at[i] - view_eye[i]);
            if chunks_off
                || blowout.culled
                || seconds < 0.0
                || (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > REACH
            {
                continue;
            }
            for n in 0..blowout.count() {
                let Some((placed, glow)) = blowout.chunk(n, seconds) else {
                    continue;
                };
                let [r, g, b] = placed.tint;
                batches
                    .entry(base + placed.mesh)
                    .or_default()
                    .push(ResidentInstance {
                        rows: about_eye(placed.rows, view_eye),
                        colour: [r, g, b, 1.0],
                        sway: [0.0, 0.0],
                        lod_right: [1.0, 0.0],
                        morph: 0.0,
                        keep: mercs_render::device::KEEP_ALL,
                        glow,
                    });
            }
        }
        // The explosions' burning brands' embers (their flames are
        // plumes, [`Self::plumes`]).
        for blast in self.blasts.borrow().iter().filter(|b| !b.culled) {
            let seconds = f64::from(tick - blast.tick) / STEPS_PER_SECOND;
            for n in 0..blast.brands {
                let Some(((rows, glow), _)) = blast.brand(n, seconds) else {
                    continue;
                };
                batches.entry(base).or_default().push(ResidentInstance {
                    rows: about_eye(rows, view_eye),
                    colour: [0.05, 0.04, 0.035, 1.0],
                    sway: [0.0, 0.0],
                    lod_right: [1.0, 0.0],
                    morph: 0.0,
                    keep: mercs_render::device::KEEP_ALL,
                    glow,
                });
            }
            // The shower of sparks.
            for n in 0..blast.brands * SPARKS_PER_BRAND {
                let Some((rows, glow)) = blast.spark(n, seconds) else {
                    continue;
                };
                batches
                    .entry(base + STREAK)
                    .or_default()
                    .push(ResidentInstance {
                        rows: about_eye(rows, view_eye),
                        colour: [0.0, 0.0, 0.0, 1.0],
                        sway: [0.0, 0.0],
                        lod_right: [1.0, 0.0],
                        morph: 0.0,
                        keep: mercs_render::device::KEEP_ALL,
                        glow,
                    });
            }
        }
        let calls: Vec<InstanceBatch<'_>> = batches
            .iter()
            .map(|(mesh, instances)| InstanceBatch {
                mesh: *mesh,
                instances,
            })
            .collect();
        if !calls.is_empty() {
            device.draw_instances(frame, Wind::default(), &calls);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A floor image that carries no alpha has a colour as it is drawn**:
    /// a record of mode 0 leaves every texel's alpha zero (`GRASS00`,
    /// dou1scn1's floor) and [`mean_colour`] finds no texel to count; the
    /// drawn mean is over them all. An image that carries alpha and has none
    /// set is drawn nowhere and has no colour; and where [`mean_colour`] is
    /// one, the drawn mean is the same bytes.
    #[test]
    fn a_floor_without_alpha_has_a_drawn_mean() {
        let image = |mode_word: u16, texels: Vec<[u8; 4]>| mercs_render::texture::Texture {
            width: u16::try_from(texels.len()).expect("a few texels"),
            height: 1,
            mode_word,
            texels,
        };
        let unset = image(0, vec![[80, 100, 60, 0], [94, 112, 66, 0]]);
        assert_eq!(mean_colour(&unset), None);
        assert_eq!(mean_colour_drawn(&unset), Some([87, 106, 63]));
        let keyed_out = image(1, vec![[80, 100, 60, 0], [94, 112, 66, 0]]);
        assert_eq!(mean_colour_drawn(&keyed_out), None);
        let drawn = image(0, vec![[10, 20, 30, 255], [30, 40, 50, 255]]);
        assert_eq!(mean_colour_drawn(&drawn), mean_colour(&drawn));
        assert_eq!(mean_colour_drawn(&drawn), Some([20, 30, 40]));
        let partly = image(1, vec![[200, 0, 0, 0], [30, 40, 50, 255]]);
        assert_eq!(mean_colour_drawn(&partly), Some([30, 40, 50]));
        assert_eq!(mean_colour_drawn(&image(0, Vec::new())), None);
    }

    fn throw(gravity: f64) -> Throw {
        Throw {
            seed: 5,
            tick: 0,
            at: [0.0, 0.0, 0.0],
            surface: Surface::Ground,
            ground: 0.0,
            soil: [0.5, 0.4, 0.3],
            gravity,
            dust: true,
            seen: 0,
            culled: false,
            rests: Vec::new(),
            normal: None,
        }
    }

    /// **The world's up turns nothing, a normal turns up to it** (ADR
    /// 0239): `turn_up` with no normal is the vector to the bit; with one,
    /// the world's up goes to the normal, lengths and right angles kept;
    /// a throw off a wall leaves the wall; the Gauss's glance off the
    /// world's up is `glancing`'s.
    #[test]
    fn an_impacts_normal_turns_its_throw() {
        let v = [0.3, 0.7, -0.2];
        assert_eq!(turn_up(None, v), v);
        let wall: [f64; 3] = [0.0, 0.0, -1.0];
        let slope: [f64; 3] = [0.5, 0.866, 0.0];
        for n in [wall, slope, [-0.6, 0.48, 0.64]] {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let n = n.map(|c| c / l);
            let up = turn_up(Some(n), [0.0, 1.0, 0.0]);
            assert!(
                (0..3).all(|i| (up[i] - n[i]).abs() < 1e-9),
                "{up:?} for {n:?}"
            );
            let (a, b) = (
                turn_up(Some(n), [1.0, 0.0, 0.0]),
                turn_up(Some(n), [0.0, 0.0, 1.0]),
            );
            let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
            assert!((dot(a, a) - 1.0).abs() < 1e-9 && (dot(b, b) - 1.0).abs() < 1e-9);
            assert!(dot(a, b).abs() < 1e-9 && dot(a, n).abs() < 1e-9 && dot(b, n).abs() < 1e-9);
        }
        // Every piece of a burst on the wall leaves it (along -z), none
        // into it; on the slope, none into the slope.
        for (n, name) in [(wall, "wall"), (slope, "slope")] {
            let t = Throw {
                normal: Some(n),
                ..throw(GRAVITY)
            };
            for k in 0..PIECES_PER_CARD {
                let (_, v, ..) = t.launch(k);
                let out = v[0] * n[0] + v[1] * n[1] + v[2] * n[2];
                assert!(out > 0.0, "{name}: piece {k} goes into it: {v:?}");
            }
        }
        let line = [0.6, -0.8, 0.0];
        assert_eq!(glancing_off(line, None), glancing(line));
        let off_up = glancing_off(line, Some([0.0, 1.0, 0.0]));
        assert!((0..3).all(|i| (off_up[i] - glancing(line)[i]).abs() < 1e-12));
        let off_wall = glancing_off([0.0, 0.0, 1.0], Some(wall));
        assert!(off_wall[2] < 0.0, "off the wall: {off_wall:?}");
    }

    /// **The shader reads the packed normal back** (ADR 0239): the
    /// octahedral fields read back as `plumes.wgsl`'s `impact_turn` reads them give the
    /// normal within the fields' step, and the world's up is no field.
    #[test]
    fn the_packed_normal_reads_back() {
        let read = |[u, v]: [u32; 2], bits: u32| {
            let half = f64::from((1u32 << (bits - 1)) - 1);
            let o = [u, v].map(|f| (f64::from(f) - 1.0 - half) / half);
            let mut n = [o[0], 1.0 - o[0].abs() - o[1].abs(), o[1]];
            if n[1] < 0.0 {
                let sign = |c: f64| if c >= 0.0 { 1.0 } else { -1.0 };
                n = [
                    (1.0 - o[1].abs()) * sign(o[0]),
                    n[1],
                    (1.0 - o[0].abs()) * sign(o[1]),
                ];
            }
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            n.map(|c| c / l)
        };
        for n in [
            [0.0, 1.0, 0.0],
            [0.6427, 0.766, 0.0],
            [0.0, 0.17, -0.985],
            [-0.7, 0.1, 0.7],
            [0.3, -0.4, 0.866],
        ] {
            let l: f64 = n.iter().map(|c| c * c).sum::<f64>().sqrt();
            let n = n.map(|c| c / l);
            for (bits, within) in [(4, 0.15), (11, 0.002)] {
                let back = read(octahedral(n, bits), bits);
                let off: f64 = (0..3).map(|i| (back[i] - n[i]).powi(2)).sum::<f64>().sqrt();
                assert!(off < within, "{n:?} in {bits} bits read back {back:?}");
            }
        }
        // The world's up is the middle of each field, exactly.
        assert_eq!(octahedral([0.0, 1.0, 0.0], 4), [8, 8]);
        assert_eq!(octahedral([0.0, 1.0, 0.0], 11), [1024, 1024]);
    }

    /// **No normal, the plumes' bytes as before** (ADR 0239): a seed and a
    /// height carry a normal only when there is one; the world's up is
    /// none.
    #[test]
    fn no_normal_leaves_the_plumes_as_they_were() {
        assert_eq!(seed_with(1234, None), 1234);
        assert_eq!(height_with(None).to_bits(), 0.0f32.to_bits());
        let wall = seed_with(1234, Some([0.0, 0.0, -1.0]));
        assert_eq!(wall & 0xFF_FFFF, 1234);
        assert_ne!(wall >> 24, 0);
        assert!(height_with(Some([0.0, 0.0, -1.0])) > 0.5);
    }

    /// **The four further plumes** (ADR 0239's second part): `off`, their
    /// seeds as before, which the shader reads as a start 30 s or more from
    /// their tick at every tick of a mission's first hours, so no puff of
    /// theirs is ever alive while their blast is kept; `on`, their tick, alive
    /// from it for their life, numbered for puffs of their own.
    #[test]
    fn the_further_plumes_start_at_their_tick_only_under_the_lever() {
        let salts = [0x5E11, 0x9E37_79B9, 0x9E37_79B9_u32.wrapping_mul(2), 0x6A55];
        let plume = |seed: u32| Plume {
            base: [0.0; 3],
            width: 1.0,
            height: 1.0,
            kind: PlumeKind::Gauss {
                bearing: 0,
                climb: 0,
                again: 0,
            },
            seed,
        };
        for tick in (1..2_000_000).step_by(997) {
            for (n, &salt) in salts.iter().enumerate() {
                let (seed, again) = further(false, tick, salt, 1);
                assert_eq!((seed, again), (tick ^ salt, 0));
                // The shader's age, the seed's low 24 bits or all of it:
                // never within the longest life (3.9 s) of its own tick,
                // nor of the 20 s after it the blast is kept at most.
                for masked in [seed & 0xFF_FFFF, seed] {
                    for later in [0, 181 * 20] {
                        #[allow(clippy::cast_possible_wrap)]
                        let age = shader_age(&plume(masked), (tick + later) as i32);
                        assert!(!(0.0..4.0).contains(&age), "{n}: tick {tick}, age {age}");
                    }
                }
                let (seed, again) = further(true, tick, salt, 3);
                assert_eq!((seed, again), (tick, 3));
                #[allow(clippy::cast_possible_wrap)]
                let age = shader_age(&plume(seed), tick as i32);
                assert_eq!(age, 0.0);
            }
        }
        assert_eq!(FURTHER_LIFE, [0.75, 0.75, 0.9, 3.9]);
        let shader = crate::hardware::plumes::SHADER;
        assert!(shader.contains("const SPARK_LIFE: vec2<f32> = vec2<f32>(0.25, 0.75);"));
        assert!(shader.contains("const GAUSS_SPARK_LIFE: vec2<f32> = vec2<f32>(0.3, 0.9);"));
        assert!(shader.contains("const DUST_LIFE: f32 = 2.6;"));
        assert!(shader.contains("const DUST_WIDE: f32 = 300.0;"));
        assert!(shader.contains("const TICKS_PER_SECOND: f32 = 181.0;"));
        assert_eq!(GAUSS_DUST[0] / 300.0, 1.5);
    }

    /// **A Gauss strike's levers** (ADR 0239's third part): the further
    /// sparks named by their streaks, 45 a plume (`plumes.wgsl`'s puffs less
    /// its flash's), 135 unless told; the dust mended unless `flown`, three
    /// numbers its body.
    #[test]
    fn the_gauss_levers_read_their_values() {
        for (value, plumes) in [
            (None, 3),
            (Some("flown"), 5),
            (Some(" 225 "), 5),
            (Some("180"), 4),
            (Some("135"), 3),
            (Some("90"), 2),
            (Some("lots"), 3),
        ] {
            assert_eq!(gauss_sparks_from(value), plumes, "{value:?}");
        }
        let shader = crate::hardware::plumes::SHADER;
        assert!(shader.contains("const PUFFS: u32 = 48u;"));
        assert!(shader.contains("const GAUSS_FLASH: u32 = 3u;"));
        assert_eq!(GaussDust::from(None), GaussDust::MENDED);
        assert_eq!(GaussDust::from(Some("Flown")), GaussDust::Flown);
        assert_eq!(
            GaussDust::from(Some("600, 500, 300,250")),
            GaussDust::Mended {
                sizes: [[600.0, 500.0], [300.0, 250.0], [0.0; 2], [0.0; 2]],
                plumes: 2
            }
        );
        for bad in ["on", "600,500,3", "1,1,1,1,1,1,1,1,1,1", "0,500", "600,x"] {
            assert_eq!(GaussDust::from(Some(bad)), GaussDust::MENDED, "{bad}");
        }
    }

    /// **A Gauss strike's dust mended** (the levers at their defaults): its
    /// plumes before the strike's flash and sparks in the pass's order, from
    /// the hit on a face, carrying the face's normal and its colour; three
    /// further plumes of sparks.
    #[test]
    fn a_gauss_strikes_dust_lies_under_its_flash_off_the_face_in_its_colour() {
        let debris = Debris::new(true);
        let wall = [0.0, 0.17, -0.985];
        let l: f64 = wall.iter().map(|c| c * c).sum::<f64>().sqrt();
        let wall = wall.map(|c| c / l);
        let grey = [90, 92, 95];
        debris.blasts.borrow_mut().push(Blast {
            at: [100.0, 900.0, 200.0],
            ground: 0.0,
            width: GAUSS_WIDTH,
            height: GAUSS_WIDTH,
            electric: false,
            nuke: false,
            shell: false,
            gauss: Some(GaussStrike {
                way: [0.0, 0.5, 0.866],
                face: Some(grey),
            }),
            brands: 0,
            gravity: GRAVITY,
            tick: 0,
            seen: 0,
            culled: false,
            lands: None,
            echo: false,
            normal: Some(wall),
        });
        let (_, dust) = debris.plumes([0.0; 3]);
        let kinds: Vec<_> = dust.iter().map(|p| p.kind).collect();
        let first_gauss = kinds
            .iter()
            .position(|k| matches!(k, PlumeKind::Gauss { .. }))
            .expect("the strike's flash");
        let dusts: Vec<_> = dust
            .iter()
            .enumerate()
            .filter(|(_, p)| matches!(p.kind, PlumeKind::Dust(..)))
            .collect();
        assert_eq!(dusts.len(), 2);
        for (i, p) in dusts {
            assert!(i < first_gauss, "the dust is drawn before the flash");
            assert!(matches!(p.kind, PlumeKind::Dust(c, _) if c == grey));
            assert_eq!(p.seed, seed_with(0, Some(wall)));
            assert_eq!(p.base, [100.0, 900.0, 200.0]);
        }
        let gauss = kinds
            .iter()
            .filter(|k| matches!(k, PlumeKind::Gauss { .. }))
            .count();
        assert_eq!(gauss, 1 + 3);
    }

    #[test]
    fn a_piece_flies_up_lands_and_lies_still_then_sinks_away() {
        let t = throw(GRAVITY);
        for n in 0..PIECES_PER_CARD {
            let early = t.piece(n, 0.15).expect("flying");
            assert!(early.rows[1][3] > 20.0, "thrown up: {early:?}");
            let down = t.piece(n, 10.0).expect("lying");
            let later = t.piece(n, 20.0).expect("lying");
            assert_eq!(down, later, "still once down");
            assert!(down.rows[1][3] < 20.0, "on the ground: {down:?}");
            assert!(t.piece(n, 60.0).is_none(), "sunk away");
        }
        assert!(!t.over(20.0) && t.over(60.0));
    }

    /// A slope rising along `x` (a fifth: 20 cm a metre), the ground the
    /// rests are found on.
    fn slope(x: f64, _: f64, _: f64) -> f64 {
        0.2 * x
    }

    /// **Round six**: on a slope each piece rests on the ground where it
    /// lies, its lowest drawn corner never far over it, where before every
    /// piece lay on the ground under the hit, those thrown downhill over
    /// the ground by as much as a metre.
    #[test]
    fn a_piece_rests_on_the_slope_where_it_lies() {
        let lowest = |placed: &Placed| {
            let (positions, ..) = &meshes()[placed.mesh as usize];
            positions
                .iter()
                .map(|p| {
                    let w: [f64; 3] = std::array::from_fn(|i| {
                        let r = placed.rows[i];
                        r[0] * f64::from(p[0])
                            + r[1] * f64::from(p[1])
                            + r[2] * f64::from(p[2])
                            + r[3]
                    });
                    w[1] - slope(w[0], w[2], 0.0)
                })
                .fold(f64::MAX, f64::min)
        };
        let before = throw(GRAVITY);
        let mut after = throw(GRAVITY);
        after.settle(false, slope);
        let (mut worst_before, mut worst_after) = (f64::MIN, f64::MIN);
        for n in 0..PIECES_PER_CARD {
            let old = before.piece(n, 10.0).expect("lying");
            let new = after.piece(n, 10.0).expect("lying");
            let [_, _, settle, _] = after.rests[n as usize];
            assert!(
                (new.rows[1][3]
                    - settle
                    - new.rows[0][0].hypot(new.rows[1][0]).hypot(new.rows[2][0]) * 0.3)
                    .abs()
                    < 1e-6,
                "piece {n} rests its lift over the ground it lies on"
            );
            assert!(
                (settle - slope(new.rows[0][3], new.rows[2][3], 0.0)).abs() < 1e-6,
                "piece {n}: the ground under it"
            );
            worst_before = worst_before.max(lowest(&old));
            worst_after = worst_after.max(lowest(&new));
            // Still once down, and flown as before until it lands.
            assert_eq!(new, after.piece(n, 20.0).expect("lying"));
        }
        assert!(
            worst_before > 50.0,
            "before, a piece over the slope: {worst_before}"
        );
        assert!(worst_after < 5.0, "after, none over it: {worst_after}");
    }

    /// **A valley of the relief under the floor plane**: its floor 20 m
    /// down, its side from `x` = 6,400 rising by `rise` a unit to the plane.
    struct Valley {
        rise: f64,
    }

    impl Valley {
        fn height(&self, x: f64) -> f64 {
            (-2_000.0 + (x - 6_400.0).max(0.0) * self.rise).min(-1.0)
        }
    }

    impl mercs_sim::relief::ReliefSource for Valley {
        fn tile_heights(&self, tx: i64, _: i64) -> Vec<f64> {
            use mercs_sim::relief::{TILE_SIZE, TILE_STEP, TILE_VERTICES};
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
            (0..TILE_VERTICES * TILE_VERTICES)
                .map(|k| {
                    let i = (k % TILE_VERTICES) as i64;
                    self.height((tx * TILE_SIZE + i * TILE_STEP) as f64)
                })
                .collect()
        }

        fn bound(&self) -> f64 {
            2_000.0
        }
    }

    /// Every piece lying ten seconds after an ER PPC's bolt (or an AC/20's
    /// shell, its burst's cards and its brands) strikes `on` that valley's
    /// relief at each `x` of `places`: its kind, where it lies, and the
    /// height it was given to rest on.
    fn thrown_in_the_valley(
        rise: f64,
        places: &[f64],
        shell: bool,
    ) -> Vec<(String, [f64; 3], f64)> {
        use mercs_sim::mission_runtime::SCENERY_TARGET_BASE;
        use mercs_sim::movement::Vector3;
        let mut lying = Vec::new();
        for (k, &x) in places.iter().enumerate() {
            let mut runtime = crate::net_puppet::tests::copy_for_relief();
            runtime.support = mercs_sim::support::SupportSurface::new(Vec::new(), Vec::new());
            assert!(runtime.install_relief(std::sync::Arc::new(Valley { rise })));
            #[allow(clippy::cast_possible_truncation)]
            let at = Vector3 {
                x: x as f32,
                y: Valley { rise }.height(x) as f32,
                z: 3_000.0,
            };
            runtime.build_relief_ahead(at, 3_000.0);
            // Under Enhanced's relief the shot strikes the relief's tile, a
            // piece of scenery, not the ground's own test.
            let tile = runtime
                .scenery
                .iter()
                .enumerate()
                .position(|(index, piece)| {
                    runtime.relief.as_ref().is_some_and(|r| r.is_relief(index))
                        && (piece.min.x..=piece.max.x).contains(&at.x)
                        && (piece.min.z..=piece.max.z).contains(&at.z)
                })
                .expect("a tile of the relief under the hit");
            runtime.effects = mercs_sim::effects::EffectPool::bind([BURST_INDEX; 32]);
            runtime.tick = 100 + 7 * i32::try_from(k).expect("few");
            let (weapon_type, impact_effect, damage) =
                if shell { (5, 11, 20.0) } else { (3, 6, 15.0) };
            if shell {
                for _ in 0..4 {
                    runtime.effects.spawn(BURST_INDEX as i32, at, None);
                }
            }
            runtime.step_impacts.push(mercs_sim::projectiles::Impact {
                target: SCENERY_TARGET_BASE + u32::try_from(tile).expect("few"),
                source: 0,
                impact_effect,
                damage,
                heat_payload: 0.0,
                position: at,
                direction: Vector3 {
                    x: 0.95,
                    y: -0.3,
                    z: 0.0,
                },
                weapon_type,
                arrival: false,
                shot_down: false,
                entry: 0,
            });
            let mut debris = Debris::new(true);
            debris.observe(
                &runtime,
                |_| Surface::Building {
                    colours: [[120, 118, 112]; 2],
                },
                |_| [[0; 3]; 2],
                |_| false,
                |_, _, _, _| None,
            );
            for piece in debris.census(runtime.tick + 1_810) {
                let rows = piece.placed.rows;
                lying.push((
                    piece.kind,
                    [rows[0][3], rows[1][3], rows[2][3]],
                    piece.ground,
                ));
            }
        }
        lying
    }

    /// **What a shot throws off a valley's relief lies on the relief**
    /// (2026-12-23; the owner, flying the Warhawk's ER PPCs: debris chunks
    /// "float well above the terrain relief still, instead of settling upon
    /// the surface"): where the relief stands higher than the surfaces a
    /// piece may rest on, and under the floor plane, the piece was given the
    /// plane, 20 m up in the air here.
    #[test]
    fn what_a_shot_throws_in_a_valley_lies_on_the_relief() {
        for (rise, shell) in [(0.3, false), (0.3, true), (3.0, false), (3.0, true)] {
            // The level floor, the side's foot, and up it.
            let places = [2_000.0, 5_900.0, 6_300.0, 6_500.0, 6_700.0];
            let lying = thrown_in_the_valley(rise, &places, shell);
            assert!(lying.len() >= 30, "{} lying", lying.len());
            for (kind, at, given) in lying {
                let ground = Valley { rise }.height(at[0]);
                // (The relief's triangles between its 4 m corners stand up
                // to a metre off the valley's own line at its foot.)
                let slack = 40.0 + 0.5 * 400.0 * rise;
                assert!(
                    (at[1] - ground).abs() < slack,
                    "{kind}, the side rising {rise}: at {at:?}, given {given:.0}, the ground {ground:.0}"
                );
            }
        }
    }

    /// **Where the relief does not stand over a piece it rests exactly where
    /// it did** (2026-12-23): on level ground, on a building's roof, on a
    /// terrain sheet, and off a building never on its roof, `rest_ground`
    /// answers as `height_below` does, and so does the whole fall.
    #[test]
    fn a_piece_on_the_flat_a_roof_or_a_sheet_rests_where_it_did() {
        use mercs_sim::movement::Vector3;
        use mercs_sim::support::{SupportBox, SupportSurface};
        let p = |x: f32, y: f32, z: f32| Vector3 { x, y, z };
        // A roof 10 m up over the origin; a sheet beyond it rising by a
        // fifth; the floor plane round them, and a relief that is flat there.
        let roof = SupportBox {
            min_x: -1_500.0,
            max_x: 1_500.0,
            min_z: -1_500.0,
            max_z: 1_500.0,
            top: 1_000.0,
        };
        let sheet = vec![
            [
                p(5_000.0, 0.0, -5_000.0),
                p(5_000.0, 0.0, 5_000.0),
                p(15_000.0, 2_000.0, -5_000.0),
            ],
            [
                p(15_000.0, 2_000.0, -5_000.0),
                p(5_000.0, 0.0, 5_000.0),
                p(15_000.0, 2_000.0, 5_000.0),
            ],
        ];
        struct Flat;
        impl mercs_sim::relief::ReliefSource for Flat {
            fn tile_heights(&self, _: i64, _: i64) -> Vec<f64> {
                use mercs_sim::relief::TILE_VERTICES;
                vec![0.0; TILE_VERTICES * TILE_VERTICES]
            }
            fn bound(&self) -> f64 {
                1.0
            }
        }
        let mut support = SupportSurface::new(vec![roof], sheet);
        support.set_relief(Some(mercs_sim::relief::ReliefField::new(
            std::sync::Arc::new(Flat),
        )));
        #[allow(clippy::cast_possible_truncation)]
        let below =
            |x: f64, z: f64, y: f64| f64::from(support.height_below(x as f32, z as f32, y as f32));
        let ground = Surface::Ground;
        let wall = Surface::Building {
            colours: [CONCRETE; 2],
        };
        let mut on = [0; 3];
        for (at, surface, on_ground) in [
            ([-9_000.0, 0.0, 0.0], ground, false),
            ([0.0, 1_000.0, 0.0], ground, false),
            ([1_510.0, 900.0, 0.0], wall, false),
            ([10_000.0, 1_000.0, 0.0], ground, false),
            ([10_000.0, 1_000.0, 0.0], wall, true),
        ] {
            let mut before = Throw {
                at,
                surface,
                ground: below(at[0], at[2], at[1]),
                ..throw(GRAVITY)
            };
            let mut after = before.clone();
            before.settle(on_ground, below);
            after.settle(on_ground, rest_ground(&support, at));
            assert_eq!(before.rests, after.rests, "off {at:?}");
            for n in 0..after.pieces() {
                let [.., settle, _] = after.rests[n as usize];
                let rows = after.piece(n, 10.0).expect("lying").rows;
                let here = below(rows[0][3], rows[2][3], settle + 1.0);
                assert!(
                    (settle - here).abs() < 0.5,
                    "{n} off {at:?}: {settle} {here}"
                );
                on[0] += usize::from(settle == 0.0);
                on[1] += usize::from((settle - 1_000.0).abs() < 1e-3 && at[0] < 1_000.0);
                on[2] += usize::from(settle != 0.0 && at[0] > 5_000.0);
                assert!(at[0] != 1_510.0 || settle == 0.0, "off a wall, on its roof");
            }
        }
        assert!(
            on.iter().all(|&n| n >= 6),
            "the plane, the roof, the sheet: {on:?}"
        );
    }

    /// **A piece bouncing into a cliff stops at it** (2026-12-23): the relief
    /// solid, a bounce ending inside a 15 m cliff would lie on top of it.
    #[test]
    fn a_bounce_does_not_climb_a_cliff() {
        // Down on the level 1.2 s on at x = 720, its bounce along to 830.
        let (start, v) = ([0.0, 0.0, 0.0], [600.0, 600.0, 0.0]);
        let cliff = |x: f64, _: f64| ((x - 760.0) * 4.0).clamp(0.0, 1_500.0);
        let [first, met, settle, stop] = Fall::rests(GRAVITY, 0.0, start, v, 0.0, cliff);
        let up = BOUNCE_UP * (GRAVITY * first - v[1]).abs();
        assert!(
            met.abs() < 1e-9 && stop < 2.0 * up / GRAVITY,
            "{met} {stop}"
        );
        assert!(
            (0.0..=0.5 * up * up / GRAVITY).contains(&settle),
            "{settle}"
        );
        let fall = Fall {
            seed: 1,
            gravity: GRAVITY,
            ground: met,
            settle,
            lie: LIE_SECONDS,
            first: Some(first),
            stop: Some(stop),
        };
        let flown = |t: f64| {
            let placed = fall.flown(0, t, (30.0, 0.0), start, v, 0, [0.0; 3], false);
            placed.expect("lying").rows
        };
        let lying = flown(5.0);
        assert!((lying[1][3] - settle).abs() < 1e-6 && lying == flown(9.0));
        assert!((cliff(lying[0][3], 0.0) - settle).abs() < 1.0);
        // Its arc runs into its rest without a jump.
        let near = flown(first + stop - 1e-4);
        assert!((near[1][3] - settle).abs() < 0.1, "{} {settle}", near[1][3]);
        // The level: the whole bounce, as before.
        let [_, _, flat, whole] = Fall::rests(GRAVITY, 0.0, start, v, 0.0, |_, _| 0.0);
        assert!(flat == 0.0 && (whole - 2.0 * up / GRAVITY).abs() < 1e-9);
    }

    /// **Round six**: a fall meets a rise it crosses, and a drop past the
    /// ground under the hit, where they are.
    #[test]
    fn a_fall_meets_what_is_there() {
        let (start, v) = ([0.0, 0.0, 0.0], [600.0, 600.0, 0.0]);
        let [_, flat] = meet(GRAVITY, 0.0, start, v, 0.0, &|_, _| 0.0);
        assert!(flat.abs() < 1e-9);
        // A wall 1 m high from 2 m on: met on top of it.
        let [_, wall] = meet(GRAVITY, 0.0, start, v, 0.0, &|x, _| {
            if x > 200.0 { 100.0 } else { 0.0 }
        });
        assert!((wall - 100.0).abs() < 1e-9, "{wall}");
        // A drop of 3 m from 2 m on: met at the foot.
        let [_, drop] = meet(GRAVITY, 0.0, start, v, 0.0, &|x, _| {
            if x > 200.0 { -300.0 } else { 0.0 }
        });
        assert!((drop + 300.0).abs() < 1e-9, "{drop}");
        // A bank rising steeply from 1 m on: struck on the way up.
        let bank = |x: f64, _: f64| ((x - 100.0) * 2.0).max(0.0);
        let [when, met] = meet(GRAVITY, 0.0, start, v, 0.0, &bank);
        assert!((0.25..0.3).contains(&when) && met > 100.0, "{when} {met}");
        // Thrown into a slope steeper than its climb: it goes nowhere; a
        // hop lower than its own lift over the level, as before.
        let [when, met] = meet(GRAVITY, 0.0, start, v, 0.0, &|x, _| 2.0 * x);
        assert!(when == 0.0 && met == 0.0, "{when} {met}");
        let hop = [300.0, 90.0, 0.0];
        let [when, met] = meet(GRAVITY, 0.0, start, hop, 11.0, &|_, _| 0.0);
        assert!(
            met == 0.0 && (when - 180.0 / GRAVITY).abs() < 1e-9,
            "{when}"
        );
        // Nothing under it: 300 m down.
        let [_, none] = meet(GRAVITY, 0.0, start, v, 0.0, &|_, _| -1.0e9);
        assert!((none + MEET_DEPTH).abs() < 1e-9);
    }

    /// **Round six**: an explosion's brands land on the slope where each
    /// comes down, their embers and ground fires there.
    #[test]
    fn a_brand_lands_on_the_slope_where_it_comes_down() {
        let mut blast = main_blast(0);
        blast.at[1] = 100.0;
        let before = blast;
        blast.settle(slope);
        let mut moved = 0;
        for n in 0..blast.brands {
            let (_, landed, _) = blast.flight(n);
            let ((rows, _), flame) = blast.brand(n, landed + 0.5).expect("an ember");
            assert!(flame.is_none(), "brand {n} down");
            let under = slope(rows[0][3], rows[2][3], 0.0);
            assert!(
                (rows[1][3] - under).abs() < 3.0,
                "brand {n}: {} over {under}",
                rows[1][3]
            );
            let (_, old_landed, _) = before.flight(n);
            let ((old, _), _) = before.brand(n, old_landed + 0.5).expect("an ember");
            moved += usize::from((old[1][3] - rows[1][3]).abs() > 100.0);
            if let Some((at, ..)) = blast.ground_fire(n, landed + 1.0) {
                assert!(
                    (at[1] - slope(at[0], at[2], 0.0)).abs() < 3.0,
                    "brand {n}'s fire"
                );
            }
        }
        assert!(moved > 0, "some brands land elsewhere than before");
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_throw_flies_longer_in_low_gravity_and_is_culled_unseen() {
        // a_low_gravity_throw_flies_longer
        {
            let (one, station) = (throw(GRAVITY), throw(GRAVITY * 0.3));
            let height = |t: &Throw| t.piece(0, 1.0).expect("placed").rows[1][3];
            assert!(
                height(&station) > height(&one),
                "a_low_gravity_throw_flies_longer"
            );
        }
        // a_throw_unseen_too_long_is_culled
        {
            let mut t = throw(GRAVITY);
            t.look(false, 14 * 181);
            assert!(!t.culled, "a_throw_unseen_too_long_is_culled");
            t.look(false, 16 * 181);
            assert!(t.culled, "a_throw_unseen_too_long_is_culled");
        }
    }

    #[test]
    fn a_shard_and_a_spark_off_a_plate_on_the_hull_leave_its_face() {
        // A plate facing +z where the hit is drawn on the drawn hull (ADR
        // 0239's fourth part): every shard and spark leaves the face, though
        // the body's way `away` is -x.
        let armour = Surface::Armour {
            paint: [200, 0, 0],
            trim: [0, 200, 0],
            burnt: false,
            away: [-1.0, 0.0],
        };
        let t = Throw {
            at: [0.0, 600.0, 0.0],
            surface: armour,
            normal: Some([0.0, 0.0, 1.0]),
            ..throw(GRAVITY)
        };
        for n in 0..t.pieces() {
            let early = t.piece(n, 0.05).expect("flying");
            assert!(early.rows[2][3] > PLATE_OFF, "off the face: {early:?}");
        }
        for n in 0..t.sparks() {
            let (rows, _) = t.spark(n, 0.05).expect("burning");
            assert!(rows[2][3] > PLATE_OFF, "off the face: {rows:?}");
        }
        // Without a normal, as before: away from the body.
        let before = Throw {
            normal: None,
            ..t.clone()
        };
        for n in 0..before.pieces() {
            assert!(before.piece(n, 0.1).expect("flying").rows[0][3] < 0.0);
        }
    }

    fn impact_at(target: u32, at: [f32; 3]) -> mercs_sim::projectiles::Impact {
        mercs_sim::projectiles::Impact {
            target,
            source: 0,
            impact_effect: BURST_INDEX as i32,
            damage: 20.0,
            heat_payload: 0.0,
            position: mercs_sim::movement::Vector3 {
                x: at[0],
                y: at[1],
                z: at[2],
            },
            direction: mercs_sim::movement::Vector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
            weapon_type: 5,
            arrival: false,
            shot_down: false,
            entry: 0,
        }
    }

    #[test]
    fn a_card_is_drawn_on_the_hull_only_where_its_impact_was_answered() {
        let impacts = [
            impact_at(mercs_sim::projectiles::GROUND_TARGET, [0.0, 0.0, 0.0]),
            impact_at(0x205, [1_000.0, 700.0, 500.0]),
        ];
        let hit = hull::Hit {
            at: [1_000.0, 690.0, 370.0],
            normal: [0.0, 0.0, 1.0],
            how: hull::How::Ray,
            surface: None,
        };
        let hulls = [None, Some(hit)];
        // A card at the second impact's place, on the hull; at the first
        // (the ground), none.
        assert_eq!(
            on_hull(&impacts, &hulls, [1_000.0, 700.0, 520.0]),
            Some(hit)
        );
        assert_eq!(on_hull(&impacts, &hulls, [10.0, 0.0, 0.0]), None);
        // Far from both, none.
        assert_eq!(on_hull(&impacts, &hulls, [5_000.0, 0.0, 0.0]), None);
        // The lever off (no answers): every card where it was.
        assert_eq!(on_hull(&impacts, &[], [1_000.0, 700.0, 520.0]), None);
    }

    #[test]
    fn a_shard_flies_off_a_mech_lies_flat_and_its_sparks_burn_out() {
        let t = Throw {
            at: [0.0, 600.0, 0.0],
            surface: Surface::Armour {
                paint: [200, 0, 0],
                trim: [0, 200, 0],
                burnt: false,
                away: [1.0, 0.0],
            },
            ..throw(GRAVITY)
        };
        assert_eq!((t.pieces(), t.sparks()), (SHARDS_PER_CARD, SPARKS_PER_CARD));
        for n in 0..t.pieces() {
            let early = t.piece(n, 0.1).expect("flying");
            assert!(early.rows[0][3] > 0.0, "away from the body: {early:?}");
            let down = t.piece(n, 10.0).expect("lying");
            assert!(down.rows[1][3] < 5.0, "on the ground: {down:?}");
            // Flat: its own up is the world's.
            let up = down.rows[1][1] / (0..3).map(|i| down.rows[i][1].powi(2)).sum::<f64>().sqrt();
            assert!(up > 0.999, "{down:?}");
        }
        let (_, glow) = t.spark(0, 0.05).expect("burning");
        assert!(glow > 1.0);
        assert!(t.spark(0, 0.6).is_none());
        assert!(
            throw(GRAVITY).spark(0, 0.05).is_none(),
            "no sparks off the ground"
        );
    }

    #[test]
    fn a_sheet_takes_its_placements_own_faces_colours() {
        let brown = |albedo| {
            mercs_render::raster::Face::triangle(
                [
                    mercs_render::math::Vec3::new(0.0, 0.0, 0.0),
                    mercs_render::math::Vec3::new(500.0, 0.0, 0.0),
                    mercs_render::math::Vec3::new(0.0, 500.0, 0.0),
                ],
                albedo,
            )
        };
        let world = mercs_app::world::MissionWorld {
            faces: vec![
                brown([20, 20, 200]),
                brown([150, 90, 50]),
                brown([150, 90, 50]),
            ],
            scenery_keys: vec![("TL1SIGWA".to_owned(), 3)],
            placement_faces: std::collections::HashMap::from([(("TL1SIGWA".to_owned(), 3), 1..3)]),
            ..mercs_app::world::MissionWorld::default()
        };
        let mut means = std::collections::HashMap::new();
        let colours = face_colours(placement_faces(&world, &[], 0).iter(), &[], &mut means);
        assert_eq!(colours[0], [150, 90, 50], "{colours:?}");
        // A piece the world names no placement for: the grey.
        assert!(placement_faces(&world, &[], 1).is_empty());
        assert_eq!(
            face_colours(placement_faces(&world, &[], 1).iter(), &[], &mut means),
            [CONCRETE; 2]
        );
    }

    #[test]
    fn a_remade_sheets_further_chunk_is_its_placements() {
        let piece = |start: Option<u32>| mercs_sim::projectiles::Target {
            polygons: start.map(|start| mercs_sim::projectiles::PolygonRange { start, count: 10 }),
            ..mercs_sim::projectiles::Target::cube(0, mercs_sim::movement::Vector3::default(), 1.0)
        };
        // Keyed: a box, an archive mesh at 0, sheet A's first chunk at 100,
        // sheet B's at 300; then A's chunks at 110 and 120, B's at 310.
        let scenery = [
            piece(None),
            piece(Some(0)),
            piece(Some(100)),
            piece(Some(300)),
            piece(Some(110)),
            piece(Some(120)),
            piece(Some(310)),
        ];
        let owners: Vec<_> = (0..7).map(|i| sheet_owner(&scenery, 4, i)).collect();
        assert_eq!(
            owners,
            [
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(2),
                Some(2),
                Some(3)
            ]
        );
    }

    #[test]
    fn an_objects_colours_are_its_largest_faces() {
        use mercs_render::math::Vec3;
        use mercs_render::raster::Face;
        let square = |size: f32, albedo| {
            [
                Face::triangle(
                    [
                        Vec3::new(0.0, 0.0, 0.0),
                        Vec3::new(size, 0.0, 0.0),
                        Vec3::new(0.0, size, 0.0),
                    ],
                    albedo,
                ),
                Face::triangle(
                    [
                        Vec3::new(size, 0.0, 0.0),
                        Vec3::new(size, size, 0.0),
                        Vec3::new(0.0, size, 0.0),
                    ],
                    albedo,
                ),
            ]
        };
        let faces: Vec<Face> = square(1.0, [200, 0, 0])
            .into_iter()
            .chain(square(3.0, [0, 0, 200]))
            .chain(square(2.0, [0, 200, 0]))
            .collect();
        let mut means = std::collections::HashMap::new();
        assert_eq!(
            face_colours(faces.iter(), &[], &mut means),
            [[0, 0, 200], [0, 200, 0]]
        );
        assert_eq!(face_colours([].iter(), &[], &mut means), [CONCRETE; 2]);
    }

    #[test]
    fn the_flicker_jumps_between_brightnesses() {
        let seen: Vec<f32> = (0..200).map(|k| erratic(7, f64::from(k) * 0.01)).collect();
        assert!(seen.iter().all(|f| (0.25..=1.3).contains(f)));
        let (low, high) = seen
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), f| (l.min(*f), h.max(*f)));
        assert!(high - low > 0.5, "{low} to {high}");
        assert_ne!(erratic(7, 0.5), erratic(8, 0.5), "each its own");
    }

    #[test]
    fn the_stones_close_and_face_outward() {
        for (positions, normals, _, indices) in &meshes()[..STONES as usize] {
            assert_eq!(indices.len(), 60);
            for (p, n) in positions.iter().zip(normals) {
                assert!(p[0] * n[0] + p[1] * n[1] + p[2] * n[2] > 0.0);
                assert!(p.iter().all(|c| c.abs() <= 0.6));
            }
        }
    }

    fn blast(index: usize, tick: i32) -> Blast {
        let (width, height, electric, brands) = explosion_of(index).expect("an explosion");
        Blast {
            at: [0.0; 3],
            ground: 0.0,
            width,
            height,
            electric,
            nuke: index == NUKE_INDEX,
            shell: false,
            gauss: None,
            brands,
            gravity: GRAVITY,
            tick,
            seen: tick,
            culled: false,
            lands: None,
            echo: false,
            normal: None,
        }
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_nuke_is_the_sweeps_explosion_kept_and_lit() {
        // the_nuke_is_an_explosion_at_the_sweeps_scale
        // The nuke's card is hidden under Enhanced, as the other explosions',
        // and its fireball is the kill sweep's 100 m.
        {
            let (width, height, electric, _) = explosion_of(NUKE_INDEX).expect("the nuke's");
            assert!(
                (width - 10_000.0).abs() < 1.0 && height > width && !electric,
                "the_nuke_is_an_explosion_at_the_sweeps_scale"
            );
        }
        // the_nuke_outlasts_the_explosions_its_sweep_raises
        // Past the most held the oldest go, but never the nuke, though it is
        // the oldest of all.
        {
            let mut blasts = vec![blast(NUKE_INDEX, 0)];
            blasts.extend((1..=MAX_BLASTS as i32 + 5).map(|tick| blast(13, tick)));
            make_room(&mut blasts);
            assert_eq!(
                blasts.len(),
                MAX_BLASTS,
                "the_nuke_outlasts_the_explosions_its_sweep_raises"
            );
            assert!(
                blasts[0].nuke,
                "the_nuke_outlasts_the_explosions_its_sweep_raises: the nuke is kept"
            );
            assert_eq!(
                blasts[1].tick, 7,
                "the_nuke_outlasts_the_explosions_its_sweep_raises: the six oldest others went"
            );
        }
        // the_nukes_light_flashes_rises_and_dies_away
        // The nuke's light: blinding at first, the fireball's after, rising
        // with it, out within its minute.
        {
            let nuke = blast(NUKE_INDEX, 0);
            let first = nuke.light(0.0, true).expect("the flash");
            let later = nuke.light(10.0, true).expect("the fire");
            assert!(
                first.colour[0] > 3.0 * later.colour[0],
                "the_nukes_light_flashes_rises_and_dies_away"
            );
            assert!(
                later.position.y > first.position.y + 10_000.0,
                "the_nukes_light_flashes_rises_and_dies_away"
            );
            assert!(
                nuke.light(NUKE_SECONDS, true).is_none(),
                "the_nukes_light_flashes_rises_and_dies_away"
            );
        }
    }

    /// **A refused impact's echo goes before any explosion a card raised**,
    /// though younger: the cards' explosions (a death's lingering smoke)
    /// are kept as they were before the echoes came.
    #[test]
    fn the_echoes_go_first_past_the_most_held() {
        let mut blasts: Vec<Blast> = (0..MAX_BLASTS as i32).map(|tick| blast(13, tick)).collect();
        blasts.extend((100..110).map(|tick| Blast {
            echo: true,
            ..blast(3, tick)
        }));
        blasts.push(blast(3, 200));
        make_room(&mut blasts);
        assert_eq!(blasts.len(), MAX_BLASTS);
        assert_eq!(
            blasts.iter().filter(|b| b.echo).count(),
            0,
            "every echo went"
        );
        assert_eq!(blasts[0].tick, 1, "then the oldest card's");
        assert_eq!(blasts.last().map(|b| b.tick), Some(200));
    }

    fn impact(code: i32, at: [f32; 3]) -> mercs_sim::projectiles::Impact {
        mercs_sim::projectiles::Impact {
            target: 1,
            source: 2,
            impact_effect: code,
            damage: 1.0,
            heat_payload: 0.0,
            position: mercs_sim::movement::Vector3 {
                x: at[0],
                y: at[1],
                z: at[2],
            },
            direction: mercs_sim::movement::Vector3::default(),
            weapon_type: 4,
            arrival: false,
            shot_down: false,
            entry: 0,
        }
    }

    /// **The refused impacts are those with no card at their point**, one
    /// card answering one impact: of three missile impacts at one point
    /// with one card there, two are refused; one elsewhere with its own
    /// card is not; a laser's (no explosion) never is; nor is one whose
    /// card is of another index.
    #[test]
    fn an_impact_with_no_card_at_its_point_was_refused() {
        let v = |x: f32, y: f32, z: f32| mercs_sim::movement::Vector3 { x, y, z };
        let impacts = [
            impact(3, [0.0, 100.0, 0.0]),
            impact(3, [0.0, 100.0, 0.0]),
            impact(3, [0.0, 100.0, 0.0]),
            impact(3, [900.0, 100.0, 0.0]),
            impact(1, [0.0, 100.0, 0.0]),
            impact(6, [0.0, 100.0, 0.0]),
            impact(-1, [0.0, 100.0, 0.0]),
        ];
        let placed = [(3, v(0.0, 100.0, 0.0)), (3, v(900.0, 100.0, 0.2))];
        let refused = refused_impacts(&impacts, &placed);
        let codes: Vec<(i32, f32)> = refused
            .iter()
            .map(|i| (i.impact_effect, i.position.x))
            .collect();
        assert_eq!(codes, vec![(3, 0.0), (3, 0.0), (6, 0.0)]);
        // With every card there, none.
        let all = [
            (3, v(0.0, 100.0, 0.0)),
            (3, v(0.0, 100.0, 0.0)),
            (3, v(0.0, 100.0, 0.0)),
            (3, v(900.0, 100.0, 0.0)),
            (6, v(0.0, 100.0, 0.0)),
        ];
        assert!(refused_impacts(&impacts, &all).is_empty());
    }

    /// **An impact's picture is drawn though the pool had no card for it**
    /// (ADR 0239's fifth and sixth parts, the owner after flying `sig2scn1`
    /// and told the full pool swallowed the others': "Yes, same fix as the
    /// gauss."): every card of the burst's index live, a Gauss slug's, an
    /// autocannon shell's and a medium laser's and a machine gun's impacts
    /// place none, and each draws its picture from the impact with its lever
    /// on ([`GAUSS_ECHO_LEVER`], [`IMPACT_ECHO_LEVER`]: the default) and none
    /// with it off, as before; a round of another kind than the Gauss's draws
    /// no strike, and the echoes of one family a step stop at
    /// [`ECHO_HITS_A_STEP`].
    #[test]
    fn an_impact_with_a_full_pool_draws_its_picture_with_the_echo_on() {
        use mercs_sim::movement::Vector3;
        let at = Vector3 {
            x: 5_000.0,
            y: 800.0,
            z: 5_000.0,
        };
        // (strikes, shell bursts, hits, a hit at the impact) of one impact
        // of `weapon_type` and effect `effect` (`n` of them) under the levers.
        let drawn =
            |gauss_echo: bool, impact_echo: bool, weapon_type: i32, effect: i32, n: usize| {
                let mut runtime = crate::net_puppet::tests::copy();
                runtime.effects = mercs_sim::effects::EffectPool::bind(std::iter::repeat_n(
                    BURST_INDEX,
                    mercs_sim::effects::BURST_SLOTS_SHIPPED,
                ));
                // The pool full of cards a long way from the impact.
                let far = Vector3 {
                    x: -20_000.0,
                    y: 0.0,
                    z: -20_000.0,
                };
                for _ in 0..mercs_sim::effects::BURST_SLOTS_SHIPPED {
                    runtime.effects.spawn(BURST_INDEX as i32, far, None);
                }
                assert_eq!(
                    runtime.effects.live().count(),
                    runtime.effects.bound_slots(BURST_INDEX),
                    "every card of the burst's index is live"
                );
                runtime.tick = 100;
                for _ in 0..n {
                    runtime.step_impacts.push(mercs_sim::projectiles::Impact {
                        target: 1,
                        source: 0,
                        impact_effect: effect,
                        damage: 15.0,
                        heat_payload: 0.0,
                        position: at,
                        direction: Vector3 {
                            x: 0.0,
                            y: 0.0,
                            z: 1.0,
                        },
                        weapon_type,
                        arrival: false,
                        shot_down: false,
                        entry: 0,
                    });
                }
                let mut debris = Debris::new(true);
                debris.gauss_echo = gauss_echo;
                debris.impact_echo = impact_echo;
                debris.observe(
                    &runtime,
                    |_| Surface::Building {
                        colours: [[120, 118, 112]; 2],
                    },
                    |_| [[0; 3]; 2],
                    |_| false,
                    |_, _, _, _| None,
                );
                let blasts = debris.blasts.borrow();
                let near = |p: [f64; 3]| (p[0] - 5_000.0).hypot(p[2] - 5_000.0) < 1.0;
                let hits = debris.hits.borrow();
                (
                    blasts.iter().filter(|b| b.gauss.is_some()).count(),
                    blasts.iter().filter(|b| b.shell && near(b.at)).count(),
                    hits.len(),
                    hits.iter().all(|h| near(h.at)),
                )
            };
        #[allow(clippy::cast_possible_wrap)]
        let burst = BURST_INDEX as i32;
        // The Gauss: its own lever alone.
        assert_eq!(drawn(true, false, GAUSS_TYPE, burst, 1), (1, 0, 0, true));
        assert_eq!(drawn(false, true, GAUSS_TYPE, burst, 1), (0, 0, 0, true));
        // An autocannon's shell: the impact lever alone; no strike.
        assert_eq!(drawn(false, true, 5, burst, 1), (0, 1, 0, true), "a shell");
        assert_eq!(
            drawn(true, false, 5, burst, 1),
            (0, 0, 0, true),
            "shell off"
        );
        // A medium laser's and a machine gun's hit.
        assert_eq!(drawn(false, true, 1, 1, 1), (0, 0, 1, true), "a laser");
        assert_eq!(drawn(true, false, 1, 1, 1), (0, 0, 0, true), "laser off");
        assert_eq!(drawn(false, true, 5, 5, 1), (0, 0, 1, true), "a gun");
        // A flood stops at the cap a family a step.
        assert_eq!(drawn(false, true, 5, 5, 20).2, ECHO_HITS_A_STEP, "capped");
    }

    /// **A burning wreck's pop is drawn at a flying part, then on the ground
    /// under the wreck** (ADR 0254; the owner: "after a Mech dies and falls,
    /// the explosions keep popping in the air where its body was"; the
    /// picture only): the wreck burns at its hips, three parts fly, and a
    /// pop spawned at the hips is drawn on one of the parts, the same one on
    /// two runs; with none flying it is drawn on the ground under the
    /// simulation's own jitter; `MERCS_WRECK_POPS=fixed`'s picture, and a
    /// missile's card at an impact beside the wreck, stay where the
    /// simulation put them; and the burn, the wreck's place and the card's
    /// place the simulation holds are what they were.
    #[test]
    #[allow(clippy::cast_possible_wrap, clippy::float_cmp)]
    fn a_wrecks_pop_is_drawn_at_a_part_while_they_fly_and_on_the_ground_after() {
        use mercs_sim::movement::Vector3;
        let v = |x: f32, y: f32, z: f32| Vector3 { x, y, z };
        let (hips, pop) = (v(2_000.0, 700.0, 3_000.0), v(2_180.0, 700.0, 2_870.0));
        let parts = [
            v(2_900.0, 1_600.0, 3_400.0),
            v(1_300.0, 2_300.0, 2_600.0),
            v(2_100.0, 900.0, 4_200.0),
        ];
        // The blast's place for a wreck with `flying` parts thrown, the
        // lever `on` or not, and a missile's impact `beside` the wreck.
        let drawn = |flying: bool, on: bool, beside: bool| {
            let mut runtime = crate::net_puppet::tests::copy();
            runtime.effects = mercs_sim::effects::EffectPool::bind(
                [3, 3, 3]
                    .into_iter()
                    .chain(std::iter::repeat_n(BURST_INDEX, 12)),
            );
            runtime.effects.ignite(hips, Some(7), None);
            if flying {
                for (node, at) in parts.iter().enumerate() {
                    assert!(runtime.effects.throw_part(
                        1,
                        2,
                        node as i32,
                        Some(node),
                        *at,
                        0.0,
                        100.0
                    ));
                }
            }
            runtime.tick = 50;
            runtime.effects.spawn(3, pop, None);
            if beside {
                // A missile's impact and its card, a few hundred off.
                let at = v(2_400.0, 300.0, 3_100.0);
                runtime.effects.spawn(3, at, None);
                runtime.step_impacts.push(mercs_sim::projectiles::Impact {
                    target: 1,
                    source: 0,
                    impact_effect: 3,
                    damage: 15.0,
                    heat_payload: 0.0,
                    position: at,
                    direction: v(0.0, 0.0, 1.0),
                    weapon_type: 4,
                    arrival: false,
                    shot_down: false,
                    entry: 0,
                });
            }
            let mut debris = Debris::new(true);
            debris.wreck_pops = on;
            debris.observe(
                &runtime,
                |_| Surface::Ground,
                |_| [[0; 3]; 2],
                |_| false,
                |_, _, _, _| None,
            );
            // The simulation's own: the burn where it was, the card too.
            assert_eq!(runtime.effects.wrecks()[0].position, hips);
            assert!(
                runtime
                    .effects
                    .live()
                    .any(|e| e.index == 3 && e.position == pop)
            );
            let ground = runtime.support.height_below(pop.x, pop.z, pop.y + 200.0);
            let blasts = debris.blasts.borrow();
            let at = |p: Vector3| {
                blasts
                    .iter()
                    .find(|b| (b.at[0] - f64::from(p.x)).abs() < 1.0 && b.width == 150.0)
                    .map(|b| b.at)
            };
            let moved = blasts
                .iter()
                .filter(|b| b.width == 150.0 && (b.at[1] - f64::from(pop.y)).abs() > 1.0)
                .map(|b| b.at)
                .collect::<Vec<_>>();
            (
                at(pop),
                moved,
                at(v(2_400.0, 300.0, 3_100.0)),
                f64::from(ground),
            )
        };
        let part_at = |p: [f64; 3]| {
            parts
                .iter()
                .any(|q| p == [f64::from(q.x), f64::from(q.y), f64::from(q.z)])
        };
        // Parts fly: the pop is on one of them, and the same on a second run.
        let (_, first, _, _) = drawn(true, true, false);
        assert_eq!(first.len(), 1, "one pop drawn, off the hips");
        assert!(part_at(first[0]), "on a part: {:?}", first[0]);
        assert_eq!(drawn(true, true, false).1, first, "the same on two runs");
        // None flies: on the ground under the card's own x and z.
        let (_, landed, _, ground) = drawn(false, true, false);
        assert_eq!(
            landed,
            vec![[f64::from(pop.x), ground + pops::LIFT, f64::from(pop.z)]]
        );
        // The lever for before, and a missile's card beside the wreck.
        let (fixed, moved, _, _) = drawn(true, false, false);
        assert!(moved.is_empty(), "fixed: where the simulation put it");
        assert_eq!(fixed.map(|p| p[1]), Some(f64::from(pop.y)));
        let (_, _, missile, _) = drawn(true, true, true);
        assert_eq!(missile.map(|p| p[1]), Some(300.0), "a missile's stays");
    }

    /// **The Gauss strike is keyed on the weapon's type, under every pace**:
    /// among the ballistic classes (impact 11) as each pace mounts them, the
    /// Gauss rifles alone strike, and every other round bursts as a shell
    /// of its calibre. Under the balance pass (`RULE` 96) the AC/10s do the
    /// Gauss's 15 a round, which the old key on damage would have struck
    /// like a slug; they burst as AC/10s, and the AC/20s at 28 as AC/20s.
    /// The range pass (`RULE` 103) keeps the balance pass's guns.
    #[test]
    fn the_gauss_rifles_alone_strike_among_the_ballistics_under_every_pace() {
        use mercs_sim::weapons::{WeaponPace, paced};
        for pace in [
            WeaponPace::Recovered,
            WeaponPace::Retimed,
            WeaponPace::Rebalanced,
            WeaponPace::Ranged,
        ] {
            let (mut gauss, mut at_fifteen) = (Vec::new(), Vec::new());
            for (index, record) in
                (0..).map_while(|i| mercs_sim::weapon_catalog::entry_at(i).map(|r| (i, r)))
            {
                let class = paced(record.class, Some(index), pace);
                #[allow(clippy::cast_possible_wrap)]
                if class.impact_effect != BURST_INDEX as i32 {
                    continue;
                }
                if is_gauss(class.weapon_type) {
                    gauss.push(record.name);
                    continue;
                }
                if (class.damage_per_projectile - 15.0).abs() < 0.01 {
                    at_fifteen.push(record.name);
                }
                // A shell of its recovered calibre.
                let calibre = record.class.damage_per_projectile;
                assert_eq!(
                    shell(class.damage_per_projectile),
                    shell(calibre),
                    "{pace:?}: {}",
                    record.name
                );
            }
            assert_eq!(gauss, ["cGAUSS", "GAUSS"], "{pace:?}");
            if pace.lays_the_balance_pass() {
                assert_eq!(
                    at_fifteen,
                    ["cLBAC10", "cuAC10", "AC10", "LBAC10"],
                    "the AC/10s do the Gauss's damage"
                );
            } else {
                assert!(at_fifteen.is_empty(), "{pace:?}: {at_fifteen:?}");
            }
        }
    }

    /// A shell's fireball by its calibre, an AC/2's to an AC/20's, and the
    /// balance pass's AC/10 (15) and AC/20 (28) as their calibres.
    #[test]
    fn a_shell_bursts_by_its_calibre() {
        assert_eq!(shell(2.0), (150.0, 0));
        assert_eq!(shell(5.0), (200.0, 0));
        assert_eq!(shell(10.0), (300.0, 0));
        assert_eq!(shell(20.0), (450.0, 4));
        assert_eq!(shell(15.0), (300.0, 0));
        assert_eq!(shell(28.0), (450.0, 4));
    }

    /// One burn as [`keep_fires`] reads it: its wreck, where, its ticks
    /// left and burnt.
    fn burn(of: Option<u32>, x: f64, left: i32) -> (Option<u32>, [f64; 3], i32, i32) {
        let burnt = mercs_sim::effects::WRECK_BURN_TICKS - left;
        (of, [x, 0.0, 0.0], left, burnt)
    }

    /// **A wreck's fire goes out rather than shrinking** (ADR 0118): it
    /// catches, holds full size to its burn's end, goes out the tick its
    /// burn goes, keeps its place, size and seed while its last smoke
    /// rises, and is dropped once that is done.
    #[test]
    fn a_wrecks_fire_is_kept_past_its_burn_until_its_smoke_is_done() {
        let burn_ticks = mercs_sim::effects::WRECK_BURN_TICKS;
        let mut fires = Vec::new();
        keep_fires(&mut fires, &[burn(Some(7), 10.0, burn_ticks)], 100);
        assert_eq!(fires.len(), 1);
        assert_eq!(fires[0].caught, 0.0, "catching");
        assert_eq!(fires[0].out, 100 + burn_ticks);
        assert_eq!(fires[0].seed, 7 ^ WRECK_FIRE_SEED);
        // Burning, then near its end: full size, never dying down.
        keep_fires(&mut fires, &[burn(Some(7), 12.0, burn_ticks - 900)], 1_000);
        assert_eq!((fires[0].caught, fires[0].at[0]), (1.0, 12.0));
        assert_eq!(fires[0].kind(1_000), PlumeKind::Fire);
        let end = 100 + burn_ticks;
        keep_fires(&mut fires, &[burn(Some(7), 12.0, 1)], end - 1);
        assert_eq!(fires[0].caught, 1.0, "full size to the end");
        assert_eq!(fires[0].kind(end - 1), PlumeKind::FireOut(end as u32));
        // Its burn gone: out at that tick, kept where it was.
        keep_fires(&mut fires, &[], end);
        assert_eq!(fires.len(), 1);
        assert!(fires[0].gone);
        assert_eq!(
            (fires[0].out, fires[0].at[0], fires[0].caught),
            (end, 12.0, 1.0)
        );
        let done = fires[0].done();
        assert!(
            done - end >= 1_538,
            "the smoulder and a fire's smoke's longest life"
        );
        keep_fires(&mut fires, &[], done);
        assert_eq!(fires.len(), 1, "its last smoke still rising");
        keep_fires(&mut fires, &[], done + 1);
        assert!(fires.is_empty(), "dropped once its smoke is done");
    }

    /// **The plume is the plain fire mid-burn**, its kind changing only
    /// within [`FIRE_OUT_AHEAD`] of its end, and its light full until the
    /// flames thin, out once the last flame is.
    #[test]
    fn a_wrecks_fire_is_the_plain_fire_mid_burn_and_its_light_follows_the_flames() {
        let fire = WreckFire {
            of: Some(3),
            at: [0.0; 3],
            caught: 1.0,
            out: 5_000,
            gone: false,
            seed: 3 ^ WRECK_FIRE_SEED,
        };
        assert_eq!(fire.kind(5_000 - 363), PlumeKind::Fire);
        assert_eq!(fire.kind(5_000 - 362), PlumeKind::FireOut(5_000));
        assert_eq!(fire.kind(6_000), PlumeKind::FireOut(5_000));
        assert_eq!(fire.light(4_000), 1.0);
        assert_eq!(fire.light(5_000 - 181), 1.0, "full until the gutter");
        let mid = fire.light(5_000 + 27);
        assert!(mid > 0.2 && mid < 0.8, "{mid}");
        assert_eq!(fire.light(5_000 + 236), 0.0, "out with the last flame");
        // The kind word: the out tick over the fire's kind.
        let mut bytes = Vec::new();
        crate::hardware::plumes::plume_bytes(
            &Plume {
                base: [0.0; 3],
                width: 1.0,
                height: 1.0,
                kind: fire.kind(5_000),
                seed: fire.seed,
            },
            &mut bytes,
        );
        assert_eq!(
            u32::from_le_bytes(bytes[20..24].try_into().unwrap()),
            1 | 5_000 << 8
        );
    }

    /// **A released burn keeps its fire by place**, a new burn on the same
    /// wreck after one went out starts a fire of its own, and two burns
    /// keep two fires.
    #[test]
    fn a_released_burn_keeps_its_fire_and_a_new_burn_starts_one() {
        let mut fires = Vec::new();
        keep_fires(
            &mut fires,
            &[burn(Some(1), 0.0, 1_000), burn(Some(2), 5_000.0, 1_000)],
            10,
        );
        assert_eq!(fires.len(), 2);
        // Wreck 1 seated again by a regeneration: its burn let go of.
        keep_fires(
            &mut fires,
            &[burn(None, 0.0, 999), burn(Some(2), 5_000.0, 999)],
            11,
        );
        assert_eq!(fires.len(), 2);
        assert_eq!((fires[0].of, fires[0].seed), (None, 1 ^ WRECK_FIRE_SEED));
        assert!(!fires[0].gone);
        // Both burns out, then wreck 2 burning again.
        keep_fires(&mut fires, &[], 1_011);
        assert!(
            fires.iter().all(|f| f.gone && f.out == 1_010),
            "out when its burn was to end"
        );
        keep_fires(&mut fires, &[burn(Some(2), 6_000.0, 1_810)], 1_200);
        assert_eq!(fires.len(), 3);
        assert!(!fires[2].gone && fires[2].at[0] == 6_000.0);
        assert!(
            fires[1].gone && fires[1].at[0] == 5_000.0,
            "the old fire stays out"
        );
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_going_out_is_the_shaders_and_the_wreck_fires() {
        // the_going_out_times_are_the_shaders
        // **The shader's going-out times are these**: `plumes.wgsl` and this
        // file name the same gutter, smoulder and lives.
        {
            let shader = crate::hardware::plumes::SHADER;
            assert!(
                shader.contains(&format!("const FIRE_GUTTER: f32 = {FIRE_GUTTER:?};")),
                "the_going_out_times_are_the_shaders"
            );
            assert!(
                shader.contains(&format!("const FIRE_SMOULDER: f32 = {FIRE_SMOULDER:?};")),
                "the_going_out_times_are_the_shaders"
            );
            assert!(
                shader.contains(&format!(
                    "const FLAME_LIFE: vec2<f32> = vec2<f32>(0.7, {FLAME_LONGEST:?});"
                )),
                "the_going_out_times_are_the_shaders"
            );
            assert!(
                shader.contains(&format!(
                    "const FIRE_SMOKE_LIFE: vec2<f32> = vec2<f32>(4.0, {FIRE_SMOKE_LONGEST:?});"
                )),
                "the_going_out_times_are_the_shaders"
            );
        }
        // the_going_out_is_the_wreck_fires
        // The wreck's fire's going out, now shared, as ADR 0118 had it.
        {
            assert_eq!(
                out_kind(5_000, 5_000 - 363),
                PlumeKind::Fire,
                "the_going_out_is_the_wreck_fires"
            );
            assert_eq!(
                out_kind(5_000, 5_000 - 362),
                PlumeKind::FireOut(5_000),
                "the_going_out_is_the_wreck_fires"
            );
            assert!(
                (out_light(5_000, 5_000 - 181) - 1.0).abs() < 1e-6,
                "the_going_out_is_the_wreck_fires"
            );
            assert!(
                out_light(5_000, 5_000 + 236) == 0.0,
                "the_going_out_is_the_wreck_fires"
            );
        }
    }

    /// The main blast (the most brands), at a tick of its own.
    fn main_blast(tick: i32) -> Blast {
        let &(index, ..) = EXPLOSIONS.iter().max_by_key(|e| e.4).expect("explosions");
        blast(index, tick)
    }

    /// **A brand's ground fire goes out** (ADR 0122): the same fire as the
    /// shrinking one (place, size, seed, its catching and its burn), full
    /// size where the old one shrank, going out at its burn's end and
    /// drawn until its last smoke is done.
    #[test]
    #[allow(clippy::cast_sign_loss, clippy::cast_precision_loss)]
    fn a_brands_ground_fire_goes_out_where_it_shrank() {
        let blast = main_blast(1_000);
        let mut seen = 0;
        for n in 0..blast.brands {
            let old = |tick: i32| blast.ground_fire(n, f64::from(tick - 1_000) / STEPS_PER_SECOND);
            let Some(fire) = blast.ground_fire_out(n) else {
                assert!(
                    (0..20_000).all(|t| old(t).is_none()),
                    "brand {n} starts none"
                );
                continue;
            };
            seen += 1;
            assert!(fire.main && fire.from == 1_000);
            assert_eq!(fire.seed, 1_000 ^ n << 4);
            // Burning when the old one burns, at its place and size.
            let mid = (fire.lit + fire.out) / 2;
            let (at, width, height, burning) = old(mid).expect("burning mid-way");
            assert!((burning - 1.0).abs() < 1e-6);
            assert_eq!((at, width, height), (fire.at, fire.width, fire.height));
            assert_eq!(fire.plume(mid, [0.0; 3]).width, width);
            assert_eq!(fire.plume(mid, [0.0; 3]).kind, PlumeKind::Fire);
            assert!(old(fire.lit - 2).is_none() && old(fire.lit + 2).is_some());
            assert!(old(fire.out - 2).is_some() && old(fire.out + 2).is_none());
            // Catching as before.
            let early = fire.lit + 36;
            let (_, _, _, catching) = old(early).expect("catching");
            assert!((fire.caught(early) - catching).abs() < 0.02);
            // Full size where the old one dies down, going out.
            let late = fire.out - 36;
            assert!(old(late).expect("dying").3 < 0.5);
            let plume = fire.plume(late, [0.0; 3]);
            assert_eq!((plume.width, plume.height), (fire.width, fire.height));
            assert_eq!(plume.kind, PlumeKind::FireOut(fire.out as u32));
            assert!((fire.light(fire.out - 200) - 1.0).abs() < 1e-6 && fire.light(late) < 1.0);
            // Kept past its burn, unlit once its last flame is out, until
            // its last smoke is done.
            let after = fire.out + (FLAME_LONGEST * STEPS_PER_SECOND as f32) as i32 + 1;
            assert!(fire.drawn(after) && fire.light(after) == 0.0);
            assert_eq!(fire.plume(after, [0.0; 3]).width, fire.width);
            assert!(fire.drawn(out_done(fire.out)) && !fire.drawn(out_done(fire.out) + 1));
            assert!(!fire.drawn(fire.lit - 1));
        }
        assert!(seen > 0, "the main blast starts a ground fire");
    }

    /// A blast's ground fires outlast it: the latest is still smoking when
    /// its blast is let go, so it is kept on its own.
    #[test]
    fn a_ground_fire_can_outlast_its_blast() {
        let latest = (0..400)
            .flat_map(|k| {
                let blast = main_blast(k * 97);
                blast
                    .ground_fires_out()
                    .map(|f| out_done(f.out) - k * 97)
                    .collect::<Vec<_>>()
            })
            .max()
            .expect("ground fires");
        #[allow(clippy::cast_possible_truncation)]
        let held = (EXPLOSION_SECONDS * STEPS_PER_SECOND) as i32;
        assert!(latest > held, "{latest} ticks against the blast's {held}");
    }

    /// **A flamer's fire goes out at its card's end** (ADR 0122, part
    /// three): catching as before, full size to its card's last tick,
    /// kept where it was once its card has gone and dropped once its last
    /// smoke is done; a card cut short goes out the tick it went.
    #[test]
    fn a_flamers_fire_goes_out_at_its_cards_end() {
        let card = |seed: u32, x: f64, burnt: i32, left: i32| {
            (seed, [x, 0.0, 0.0], burnt, left, None, None)
        };
        let mut fires = Vec::new();
        keep_flamer_fires(&mut fires, &[card(40, 5.0, 0, 905)], 100);
        assert_eq!(fires.len(), 1);
        let fire = fires[0];
        assert_eq!((fire.lit, fire.out, fire.seed), (100, 1_005, 40));
        assert_eq!(fire.caught(100), 0.0, "catching");
        assert!((fire.caught(100 + 54) - 0.5).abs() < 0.01);
        // Burning, then at its card's last tick: full size, never dying
        // down, and going out.
        keep_flamer_fires(&mut fires, &[card(40, 6.0, 500, 405)], 600);
        assert_eq!((fires[0].caught(600), fires[0].at[0]), (1.0, 6.0));
        assert_eq!(out_kind(fires[0].out, 600), PlumeKind::Fire);
        keep_flamer_fires(&mut fires, &[card(40, 6.0, 904, 1)], 1_004);
        assert_eq!(fires[0].caught(1_004), 1.0, "full size to the end");
        assert_eq!(out_kind(fires[0].out, 1_004), PlumeKind::FireOut(1_005));
        assert!((fires[0].light(1_005 - 200) - 1.0).abs() < 1e-6);
        // Its card gone: out, kept where it was, unlit once the last flame
        // is out, until its last smoke is done.
        keep_flamer_fires(&mut fires, &[], 1_005);
        assert!(fires[0].gone);
        assert_eq!((fires[0].out, fires[0].at[0]), (1_005, 6.0));
        assert_eq!(fires[0].light(1_005 + 236), 0.0);
        keep_flamer_fires(&mut fires, &[], out_done(1_005));
        assert_eq!(fires.len(), 1, "its last smoke still rising");
        keep_flamer_fires(&mut fires, &[], out_done(1_005) + 1);
        assert!(fires.is_empty(), "dropped once its smoke is done");
        // A card cut short goes out when it goes; another card is another
        // fire.
        keep_flamer_fires(
            &mut fires,
            &[card(41, 0.0, 0, 905), card(42, 9.0, 0, 905)],
            2_000,
        );
        keep_flamer_fires(&mut fires, &[card(42, 9.0, 300, 605)], 2_300);
        assert_eq!(fires.len(), 2);
        assert!(fires[0].gone && fires[0].out == 2_300);
        assert!(!fires[1].gone && fires[1].out == 2_905);
        // A long stream keeps at most so many, the oldest gone out going
        // first.
        let mut fires = Vec::new();
        for k in 0..200 {
            #[allow(clippy::cast_sign_loss)]
            keep_flamer_fires(&mut fires, &[card(k as u32, 0.0, 724, 181)], k * 10);
        }
        assert_eq!(fires.len(), MAX_FLAMER_FIRES);
        assert_eq!(fires.last().map(|f| (f.seed, f.gone)), Some((199, false)));
        assert!(fires[..MAX_FLAMER_FIRES - 1].iter().all(|f| f.gone));
        assert_eq!(fires[0].seed, 199 - 95);
    }

    /// **A flamer's fire on a Mech rides where it struck** (ADR 0122's
    /// amendment of 2026-11-05): put at its place on the Mech each step,
    /// burning and gone out alike, last seen once the Mech is not held; a
    /// ground fire stays put; the Mech's smoulder rises from that place.
    #[test]
    fn a_flamers_fire_on_a_mech_rides_where_it_struck() {
        let struck = [120.0, 600.0, -80.0];
        let card = |seed: u32, left: i32, anchor: Option<u32>, on: Option<[f64; 3]>| {
            (seed, [0.0; 3], 0, left, anchor, on)
        };
        let mut fires = Vec::new();
        keep_flamer_fires(
            &mut fires,
            &[
                card(40, 905, Some(7), Some(struck)),
                card(41, 181, None, None),
            ],
            100,
        );
        // Mech 7 walks along x.
        let place = |x: f64| {
            move |a: u32, local: [f64; 3]| (a == 7).then_some([x + local[0], local[1], local[2]])
        };
        ride_flamer_fires(&mut fires, place(1_000.0));
        assert_eq!(fires[0].at, [1_120.0, 600.0, -80.0]);
        assert_eq!(fires[1].at, [0.0; 3], "the ground's stays put");
        // Gone out, its smoke still rides; the Mech let go, last seen.
        keep_flamer_fires(&mut fires, &[], 1_005);
        ride_flamer_fires(&mut fires, place(2_000.0));
        assert!(fires[0].gone);
        assert_eq!(fires[0].at[0], 2_120.0);
        ride_flamer_fires(&mut fires, |_, _| None);
        assert_eq!(fires[0].at[0], 2_120.0);
        // The smoulder from the fire's place on the Mech.
        let mut smoulders = Vec::new();
        keep_smoulders(&mut smoulders, &fires, 1_005, |a, on| {
            (a == 7).then_some(on.unwrap_or([0.0; 3]))
        });
        assert_eq!(smoulders[0].on, Some(struck));
        assert_eq!(smoulders[0].puffs.back().map(|p| p.1), Some(struck));
    }

    /// **A Mech smoulders after its flamers' fires go out** (ADR 0122,
    /// part three's amendment): nothing while one burns on it; from the
    /// last going out a puff a [`TRAIL_STEP`] where the Mech then is, each
    /// thinner, for [`MECH_SMOULDER_SECONDS`]; each rising, swelling and
    /// thinning away; a fire caught again stops them; none for the ground.
    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_mechs_flamer_fire_smoulders_after_it_goes_out() {
        let card = |seed: u32, burnt: i32, left: i32, anchor: Option<u32>| {
            (seed, [0.0; 3], burnt, left, anchor, None)
        };
        let walking = |tick: i32| [f64::from(tick), 900.0, 0.0];
        let place =
            |tick: i32| move |a: u32, _: Option<[f64; 3]>| (a == 7).then_some(walking(tick));
        let (mut fires, mut smoulders) = (Vec::new(), Vec::new());
        let step =
            |fires: &mut Vec<FlamerFire>, smoulders: &mut Vec<MechSmoulder>, cards: &[_], tick| {
                keep_flamer_fires(fires, cards, tick);
                keep_smoulders(smoulders, fires, tick, place(tick));
            };
        // Two fires on Mech 7, one on the ground.
        let cards = [
            card(40, 0, 905, Some(7)),
            card(41, 0, 1_000, Some(7)),
            card(50, 0, 181, None),
        ];
        step(&mut fires, &mut smoulders, &cards, 100);
        assert_eq!(smoulders.len(), 1, "the Mech's alone");
        assert_eq!((smoulders[0].anchor, smoulders[0].out), (7, None));
        // One gone out, one burning on: no smoulder yet.
        step(
            &mut fires,
            &mut smoulders,
            &[card(41, 910, 90, Some(7))],
            1_010,
        );
        assert_eq!(smoulders[0].out, None);
        assert!(smoulders[0].puffs.is_empty());
        // The last gone: smouldering from its going out, riding the Mech.
        let lasts = (MECH_SMOULDER_SECONDS * STEPS_PER_SECOND).round() as i32;
        let gap = (TRAIL_STEP * STEPS_PER_SECOND).round() as i32;
        let mut left = Vec::new();
        for tick in (1_100..1_100 + lasts + 10).step_by(3) {
            step(&mut fires, &mut smoulders, &[], tick);
            if let Some(&(at_tick, at, cover)) = smoulders[0].puffs.back()
                && left.last().is_none_or(|&(t, _, _)| t != at_tick)
            {
                left.push((at_tick, at, cover));
            }
        }
        assert_eq!(smoulders[0].out, Some(1_100));
        assert_eq!(left[0].0, 1_100);
        assert!(
            left.windows(2)
                .all(|w| w[1].0 - w[0].0 >= gap && w[1].2 < w[0].2),
            "spaced, thinning"
        );
        assert!(
            left.iter().all(|&(t, at, _)| at == walking(t)),
            "where the Mech was"
        );
        assert!(
            left.last()
                .is_some_and(|&(t, _, c)| t < 1_100 + lasts && c < 0.02),
            "to nothing"
        );
        assert!((left[0].2 - MECH_SMOULDER_COVER).abs() < 1e-9);
        // Each puff rises, swells and thins away.
        let (t0, at0, c0) = left[0];
        assert_eq!(smoulder_puff(t0, at0, c0, t0).map(|p| p.2), Some(0.0));
        let a = smoulder_puff(t0, at0, c0, t0 + 18).expect("young");
        let b = smoulder_puff(t0, at0, c0, t0 + 300).expect("old");
        assert!(b.0[1] > a.0[1] && b.1 > a.1 && b.2 < a.2);
        assert_eq!(smoulder_puff(t0, at0, c0, t0 + 453), None);
        // Let go once its last puff has thinned away.
        let end = 1_100 + lasts + (TRAIL_SECONDS * STEPS_PER_SECOND).ceil() as i32 + 2;
        step(&mut fires, &mut smoulders, &[], end);
        assert!(smoulders.is_empty());
        // A fire caught again stops the puffs until it goes out.
        step(
            &mut fires,
            &mut smoulders,
            &[card(60, 0, 300, Some(7))],
            3_000,
        );
        step(&mut fires, &mut smoulders, &[], 3_100);
        assert_eq!(smoulders[0].out, Some(3_100));
        step(
            &mut fires,
            &mut smoulders,
            &[card(61, 0, 300, Some(7))],
            3_150,
        );
        let before = smoulders[0].puffs.len();
        step(
            &mut fires,
            &mut smoulders,
            &[card(61, 60, 240, Some(7))],
            3_210,
        );
        assert_eq!((smoulders[0].out, smoulders[0].puffs.len()), (None, before));
    }

    /// **A dozen hits in a moment are one flash, ranked under a fire** (ADR
    /// 0255): a machine gun's twelve rounds on one spot over three steps,
    /// none offered with the lever off; with it on, one light at their
    /// middle, held to the cap, gone after a tenth of a second; and offered
    /// after the frame's other lights, it takes only a place they left, the
    /// fire keeping its own.
    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn a_dozen_hits_flash_as_one_light_ranked_under_a_fire() {
        use crate::light_pick::{Tagged, after_the_rest};
        use mercs_render::math::Vec3;
        // On and all by default since the owner's flight of 2026-12-09 ("On
        // and all"); `off` the flown build's none.
        assert_eq!(flash::Choice::of(None), flash::Choice::All);
        assert_eq!(flash::Choice::of(Some(" OFF ")), flash::Choice::Off);
        assert_eq!(flash::Choice::of(Some("ground")), flash::Choice::Ground);
        assert_eq!(flash::Choice::of(Some(" ALL ")), flash::Choice::All);
        // The look: four times `bright` by default (a stand-in for his
        // dialled number); the tune's line read back is the look it shows.
        assert_eq!(flash::Look::of(None), flash::DEFAULT);
        assert!((flash::DEFAULT.strength() - 4.0).abs() < 1e-6);
        assert_eq!(flash::Look::of(Some("soft")), flash::SOFT);
        // The tune's keys: `glow` and `surface` since the second amendment
        // (`glow=3` was this row's key not understood before it).
        let (tuned, unknown) = flash::DEFAULT
            .tuned("strength=20, reach=30,life=0.25,hold=0.2,glow=3,surface=all,shape=2");
        assert_eq!(unknown, ["shape=2"]);
        assert!((tuned.peak - 60.0).abs() < 1e-4 && (tuned.reach - 3_000.0).abs() < 1e-3);
        assert!((tuned.life - 0.25).abs() < 1e-9 && (tuned.hold - 0.05).abs() < 1e-9);
        assert!((tuned.glow - 300.0).abs() < 1e-3 && tuned.surface == f32::INFINITY);
        let line = tuned.tune_line_for(flash::TUNE_LEVER);
        let text = line
            .strip_prefix(&format!("{}='", flash::TUNE_LEVER))
            .and_then(|t| t.strip_suffix('\''))
            .expect("the line sets the tune lever");
        assert_eq!(flash::DEFAULT.tuned(text), (tuned, Vec::new()));
        assert!(flash::share(tuned, 0.049) == 1.0 && flash::share(tuned, 0.25) == 0.0);
        assert!((flash::share(tuned, 0.15) - 0.5).abs() < 1e-5);
        let mut debris = Debris::new(true);
        debris.flash = flash::Choice::Off;
        debris.flash_table = flash::Table::flown(flash::SOFT);
        let flashes: Vec<flash::Flash> = (0..12)
            .map(|k| {
                flash::of_hit(
                    flash::SOFT,
                    [f64::from(k) * 40.0, 1_000.0, 5_000.0],
                    None,
                    None,
                    [255; 3],
                    100 + k % 3,
                )
            })
            .collect();
        debris.flashes.clone_from(&flashes);
        debris.clock.set(103);
        assert!(debris.flash_lights(true).is_empty(), "off: none offered");
        debris.flash = flash::Choice::All;
        let lit = debris.flash_lights(true);
        assert_eq!(lit.len(), 1, "a dozen in a moment are one light");
        let top = lit[0].colour.iter().copied().fold(0.0f32, f32::max);
        assert!(
            (top - flash::CAP * flash::SOFT.peak).abs() < 1e-4,
            "held to the cap: {top}"
        );
        assert!((lit[0].position.x - 220.0).abs() < 1.0 && lit[0].radius == flash::SOFT.reach);
        assert!(debris.flash_lights(false).is_empty(), "none under the box");
        // **The second amendment**: `soft` has no glow; `clamped` is the
        // first amendment's default; under the default the surfaces take one
        // and a half times `bright` and the glow, nearer the eye than the
        // strike, goes from the beam's red toward white as the strength
        // rises from 1 to 4, 10 and 20.
        let eye = [220.0, 1_200.0, 0.0];
        assert!(debris.flash_glows(true, eye).is_empty(), "soft: no glow");
        assert_eq!(
            flash::Look::of(Some("clamped")),
            flash::Look {
                glow: 0.0,
                surface: f32::INFINITY,
                ..flash::DEFAULT
            }
        );
        assert!(flash::CLAMPED.surface_share() == 1.0 && flash::SOFT.surface_share() == 1.0);
        let at = |strength: f32| {
            let look = flash::Look {
                peak: strength * flash::BRIGHT.peak,
                ..flash::DEFAULT
            };
            let hit = flash::of_hit(
                look,
                [0.0, 1_000.0, 5_000.0],
                None,
                Some(1),
                [240, 40, 20],
                100,
            );
            let table = flash::Table::flown(look);
            let lights = flash::lights(&[hit], 100, STEPS_PER_SECOND, &table, true);
            let glows = flash::glows(&[hit], 100, STEPS_PER_SECOND, &table, true, eye);
            assert!(flash::glows(&[hit], 100, STEPS_PER_SECOND, &table, false, eye).is_empty());
            assert_eq!((lights.len(), glows.len()), (1, 1));
            (lights[0].colour[0], glows[0])
        };
        let glows: Vec<(f32, mercs_render::halo::Halo)> =
            [1.0, 4.0, 10.0, 20.0].into_iter().map(at).collect();
        // A medium laser: 0.8 of the peak, held at 1.5 times `bright`.
        assert!((glows[0].0 - 0.8 * flash::BRIGHT.peak).abs() < 1e-4);
        for (light, _) in &glows[1..] {
            assert!((light - 0.8 * flash::SURFACE * flash::BRIGHT.peak).abs() < 1e-4);
        }
        assert!(glows[0].1.alpha < 1.0 && glows[1..].iter().all(|(_, g)| g.alpha == 1.0));
        assert!(
            glows[1].1.colour[0] > 2 * glows[1].1.colour[1],
            "the beam's red"
        );
        for pair in glows.windows(2) {
            let (a, b) = (pair[0].1.colour, pair[1].1.colour);
            assert!(
                a[0] <= b[0] && a[1] < b[1] && a[2] < b[2],
                "{a:?} then {b:?}"
            );
        }
        assert!(glows[3].1.colour.iter().all(|&c| c > 180), "toward white");
        let mercs_render::halo::Shape::Point { at: placed } = glows[1].1.shape else {
            panic!("a point's glow")
        };
        assert!(
            (f64::from(placed.z) - (5_000.0 - flash::GLOW_TOWARD_EYE * f64::from(flash::GLOW)))
                .abs()
                < 40.0,
            "nearer the eye: {placed:?}"
        );
        debris.clock.set(100 + 21);
        assert!(
            debris.flash_lights(true).is_empty(),
            "gone within a tenth of a second"
        );
        // The frame's other lights: a fire among 31 others, then a 32nd.
        debris.clock.set(103);
        let light = |x: f32, strength: f32, radius: f32| Tagged {
            light: mercs_render::raster::PointLight {
                position: Vec3::new(x, 1_000.0, 5_000.0),
                radius,
                colour: [strength; 3],
                falloff: true,
            },
            own: false,
            beam: false,
        };
        let fire = light(300.0, 0.05, 20_000.0);
        let mut rest: Vec<Tagged> = vec![fire];
        rest.extend((1..31).map(|k| light(9_000.0 + k as f32, 0.02, 2_000.0)));
        let eye = Vec3::new(0.0, 1_200.0, 0.0);
        let forwards = [Vec3::new(0.0, 0.0, 1.0)];
        let picked = after_the_rest(rest.clone(), debris.flash_lights(true), eye, &forwards, 32);
        assert_eq!(picked.len(), 32, "the flash takes the place left");
        assert!(
            picked[..31]
                .iter()
                .zip(&rest)
                .all(|(a, b)| a.light == b.light)
        );
        assert!(
            picked[31].light.radius == flash::SOFT.reach,
            "after the fire"
        );
        rest.push(light(9_100.0, 0.02, 2_000.0));
        let full = after_the_rest(rest.clone(), debris.flash_lights(true), eye, &forwards, 32);
        assert_eq!(full.len(), 32, "no place left: no flash");
        assert!(
            full.iter().zip(&rest).all(|(a, b)| a.light == b.light),
            "the fire keeps its place"
        );
        // **The destruction flash** (the second amendment's second part):
        // a Mech's destruction is a light among the
        // debris's own (so ranked as any other, ahead of the impacts'
        // flashes), white-hot, with a white glow, gone after its life;
        // `radiate` adds the front.
        use flash::Destruction as Asked;
        assert_eq!(Asked::of(None), Asked::PulseRadiate);
        assert_eq!(Asked::of(Some("off")), Asked::Off);
        assert_eq!(Asked::of(Some(" ON ")), Asked::Flash);
        assert_eq!(Asked::of(Some("Radiate")), Asked::Radiate);
        assert_eq!(Asked::of(Some("pulse")), Asked::Pulse);
        assert_eq!(Asked::of(Some("pulse-radiate")), Asked::PulseRadiate);
        assert!(Asked::PulseRadiate.radiates() && !Asked::Pulse.radiates());
        assert!(Asked::Pulse.pulses() && !Asked::Radiate.pulses() && !Asked::Flash.pulses());
        assert_eq!(Asked::of(Some("1")), Asked::Off);
        assert!(debris.destruction.is_some() && debris.deaths.is_empty());
        assert!(debris.pulse.is_some() && debris.radiate.is_some());
        let classic = Debris::new(false);
        assert!(
            classic.destruction.is_none() && classic.pulse.is_none() && classic.radiate.is_none()
        );
        // Isolate the steady light for the lifetime and colour checks below.
        debris.pulse = None;
        debris.radiate = None;
        debris.destruction = Some(flash::DESTRUCTION);
        debris.deaths.push(flash::of_death(
            flash::DESTRUCTION,
            [0.0, 1_500.0, 6_000.0],
            103,
        ));
        let lit = debris.lights(true);
        let death = lit
            .iter()
            .find(|l| l.radius == flash::DESTRUCTION.reach)
            .expect("the destruction's light");
        assert!((death.colour[0] - flash::DESTRUCTION.peak).abs() < 1e-3);
        assert!(death.colour[2] > 0.7 * death.colour[0], "white-hot");
        let glows = debris.flash_glows(true, [0.0, 1_500.0, 0.0]);
        assert!(
            glows
                .iter()
                .any(|g| g.reach == flash::DESTRUCTION.glow && g.colour.iter().all(|&c| c > 200))
        );
        #[allow(clippy::cast_possible_truncation)]
        let gone = 103 + (flash::DESTRUCTION.life * STEPS_PER_SECOND).ceil() as i32;
        debris.clock.set(gone);
        assert!(
            debris
                .lights(true)
                .iter()
                .all(|l| l.radius != flash::DESTRUCTION.reach)
        );
        // **The radiating light** (the fourth amendment; `radiate` alone): a
        // front of lights on a circle about the wreck's middle, its radius
        // growing at the look's speed, each reaching the band or half the
        // radius and standing a third of its reach over the middle, dimming
        // as it goes, gone by its life; none under the box; one light whose
        // reach grows with `lights=1` (the disc).
        let r = flash::RADIATE;
        let death = debris.deaths[0];
        #[allow(clippy::cast_possible_truncation)]
        let after = |s: f64| 103 + (s * STEPS_PER_SECOND).round() as i32;
        let front = |s: f64| flash::radiate_lights(&[death], after(s), STEPS_PER_SECOND, r, true);
        let (near, far) = (front(0.25), front(0.6));
        assert_eq!((near.len(), far.len()), (r.lights, r.lights));
        let out = |l: &mercs_render::raster::PointLight| {
            f64::from(l.position.x).hypot(f64::from(l.position.z) - death.at[2])
        };
        let at = |s: f64| f64::from(r.front(f64::from(after(s) - 103) / STEPS_PER_SECOND));
        let high = |l: &mercs_render::raster::PointLight| {
            (f64::from(l.position.y) - death.at[1] - f64::from(l.radius) / 3.0).abs() < 1.0
        };
        assert!(near.iter().all(|l| (out(l) - at(0.25)).abs() < 1.0
            && l.radius == r.band.max(r.front(0.25) * 0.5)
            && high(l)));
        assert!(
            far.iter()
                .all(|l| (out(l) - at(0.6)).abs() < 1.0 && l.radius > r.band && high(l))
        );
        assert!(far[0].colour[0] < 0.5 * near[0].colour[0] && near[0].colour[0] < r.peak);
        assert!(front(r.life + 0.01).is_empty());
        assert!(
            flash::radiate_lights(&[death], after(0.25), STEPS_PER_SECOND, r, false).is_empty()
        );
        let disc = flash::Radiate { lights: 1, ..r };
        let one = flash::radiate_lights(&[death], after(0.25), STEPS_PER_SECOND, disc, true);
        assert!(one.len() == 1 && (f64::from(one[0].radius - r.band) - at(0.25)).abs() < 1.0);
        debris.radiate = Some(r);
        debris.clock.set(after(0.6));
        assert_eq!(debris.radiate_lights(true), far);
        assert!(
            debris
                .lights(true)
                .iter()
                .all(|l| l.radius != far[0].radius)
        );
        let (tuned, unknown) =
            r.tuned("speed=60,radius=40,band=10,strength=4,life=1.5,lights=1,glow=2");
        assert_eq!(unknown, ["glow=2"]);
        assert_eq!(
            flash::RADIATE
                .tuned(
                    tuned
                        .tune_line()
                        .split_once('=')
                        .unwrap()
                        .1
                        .trim_matches('\'')
                )
                .0,
            tuned
        );
        // The dial's panel lays out and paints headless, starting from the
        // launch's looks (`MERCS_FLASH_DIAL_PNG` writes it).
        let mut dial = flash::Dial::new(
            flash::Table::classes(),
            Some(flash::DESTRUCTION),
            Some(flash::RADIATE),
            Some(flash::PULSE),
        );
        let mut host = crate::ui::UiHost::new();
        let _ = host.run((1280, 1024), |context| flash::dial(context, &mut dial));
        let (paint, run) = host.run((1280, 1024), |context| flash::dial(context, &mut dial));
        assert!(run.triangles > 0 && dial.table == flash::Table::classes());
        assert_eq!(dial.death_look(), Some(flash::DESTRUCTION));
        assert_eq!(dial.radiate_look(), Some(flash::RADIATE));
        assert_eq!(dial.pulse_look(), Some(flash::PULSE));
        assert!(!dial.take_again());
        let mut layer = mercs_render::raster::Framebuffer::new(1280, 1024);
        layer.clear_transparent();
        assert!(paint.paint(&mut layer).written > 10_000, "the panel paints");
        if let Ok(path) = std::env::var("MERCS_FLASH_DIAL_PNG") {
            let bytes: Vec<u8> = layer.colour.iter().flatten().copied().collect();
            image::save_buffer(path, &bytes, 1280, 1024, image::ColorType::Rgba8).expect("written");
        }
    }

    /// **The destruction flash's pulses** (ADR 0255's fifth amendment,
    /// 2026-12-12; the owner: "pulse several times rapidly ... determined
    /// from a seed derived from the mech's position on the map at the time
    /// of its destruction to keep it deterministic"): one place to the
    /// metre, actor and tick give one pattern, a metre, an actor or a tick
    /// apart another; over a thousand seeds on the lightest and the heaviest
    /// Mech the count, the length and the strengths hold their ranges, rise
    /// to the last, and the heavier leans to more and stronger; the curve's
    /// full-depth dips come no more than the rate cap's three a second, a
    /// faster pulse dipping to the cap's `dip` as seen; the light follows
    /// the curve; the front leaves from the last pulse; the tune's line
    /// reads back.
    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn a_destruction_pulses_by_its_seed() {
        use flash::{PULSE, Pattern};
        let at = [12_310.0, 450.0, -8_020.0];
        let seed = flash::seed_of(at, 7, 5_000);
        let one = PULSE.pattern(seed, 85);
        assert_eq!(one, PULSE.pattern(flash::seed_of(at, 7, 5_000), 85));
        // Within the metre, the same; a metre, an actor or a tick apart, not.
        assert_eq!(flash::seed_of([12_330.0, 450.0, -8_020.0], 7, 5_000), seed);
        for other in [
            flash::seed_of([12_410.0, 450.0, -8_020.0], 7, 5_000),
            flash::seed_of(at, 8, 5_000),
            flash::seed_of(at, 7, 5_001),
        ] {
            assert_ne!(other, seed);
            assert_ne!(PULSE.pattern(other, 85), one);
        }
        // A forced seed and tons win over the destruction's own.
        let forced = flash::Pulse {
            seed: 42,
            tons: 30,
            ..PULSE
        };
        assert_eq!(forced.pattern(seed, 85), Pattern::of(PULSE, 42, 30));
        let peak = flash::DESTRUCTION.peak;
        let mut counts = [0usize; 2];
        let mut strengths = [0.0f32; 2];
        for (m, tons) in [flash::LIGHTEST, flash::HEAVIEST].into_iter().enumerate() {
            for s in 0..1_000u64 {
                let p = PULSE.pattern(flash::seed_of(at, s, 100), tons);
                let n = p.count;
                assert!((PULSE.fewest..=PULSE.most).contains(&n), "{p:?}");
                assert!((PULSE.shortest..=PULSE.longest).contains(&p.total), "{p:?}");
                assert!(p.strengths[..n].windows(2).all(|w| w[0] <= w[1]));
                assert!(
                    p.strengths[..n]
                        .iter()
                        .all(|s| (PULSE.weakest..=PULSE.strongest).contains(s))
                );
                assert!(p.starts[0] == 0.0 && p.starts[..n].windows(2).all(|w| w[0] < w[1]));
                assert!(p.release() < p.total && p.deep[0]);
                counts[m] += n;
                strengths[m] += p.strengths[..n].iter().sum::<f32>() / n as f32;
                // The curve sampled every quarter millisecond: none before
                // or after; each pulse whole after its rise, the last the
                // brightest; the dip before each pulse, as seen (the
                // middle's light in times a lit surface's full light),
                // full-depth (about dark) or the cap's `dip`.
                let curve = |t: f64| p.share(t, peak);
                assert!(curve(-0.001) == 0.0 && curve(p.total) == 0.0);
                let samples: Vec<(f64, f32)> = (0..=(p.total * 4_000.0) as usize)
                    .map(|i| (i as f64 / 4_000.0, curve(i as f64 / 4_000.0)))
                    .collect();
                let top = samples.iter().map(|s| s.1).fold(0.0f32, f32::max);
                assert!((top - p.strengths[n - 1]).abs() < 1e-4);
                let mut full = vec![0.0];
                for k in 1..n {
                    let before = p.starts[k - 1] + flash::PULSE_RISE;
                    let low = samples
                        .iter()
                        .filter(|(t, _)| *t > before && *t <= p.starts[k])
                        .map(|s| s.1)
                        .fold(f32::INFINITY, f32::min);
                    let seen = low * peak;
                    if seen < 0.5 * (flash::DARK + PULSE.dip) {
                        assert!(p.deep[k] && seen >= flash::DARK - 1e-3);
                        full.push(p.starts[k]);
                    } else {
                        assert!(!p.deep[k] && (PULSE.dip - 1e-3..1.5 * PULSE.dip).contains(&seen));
                    }
                    let end = if k + 1 < n { p.starts[k + 1] } else { p.total };
                    let rise = flash::PULSE_RISE.min(0.25 * (end - p.starts[k]));
                    assert!((curve(p.starts[k] + rise + 1e-6) - p.strengths[k]).abs() < 1e-3);
                }
                for &t in &full {
                    let within = full.iter().filter(|&&u| u >= t && u < t + 1.0).count();
                    assert!(within as f64 <= PULSE.rate, "{p:?}");
                }
            }
        }
        assert!(
            counts[0] < counts[1],
            "a heavier Mech more pulses: {counts:?}"
        );
        assert!(strengths[0] < strengths[1], "and stronger: {strengths:?}");
        // The light follows the curve; the front leaves from the last pulse.
        let mut debris = Debris::new(true);
        debris.destruction = Some(flash::DESTRUCTION);
        debris.pulse = Some(PULSE);
        let death = flash::Flash {
            pulse: Some(one),
            ..flash::of_death(flash::DESTRUCTION, [0.0, 1_500.0, 6_000.0], 100)
        };
        debris.deaths.push(death);
        #[allow(clippy::cast_possible_truncation)]
        let after = |s: f64| 100 + (s * STEPS_PER_SECOND).round() as i32;
        let last = one.release() + 0.02;
        debris.clock.set(after(last));
        let lit = debris.lights(true);
        let light = lit
            .iter()
            .find(|l| l.radius == flash::DESTRUCTION.reach)
            .expect("the pulse's light");
        let seconds = f64::from(after(last) - 100) / STEPS_PER_SECOND;
        assert!((light.colour[0] - peak * one.share(seconds, peak)).abs() < 1e-2);
        let r = flash::RADIATE;
        let front = |s: f64| flash::radiate_lights(&[death], after(s), STEPS_PER_SECOND, r, true);
        assert!(front(one.release() - 0.01).is_empty());
        assert_eq!(front(one.release() + 0.2).len(), r.lights);
        let (tuned, unknown) =
            PULSE.tuned("fewest=3,most=2,longest=1.2,rate=0,seed=99,tons=35,x=1");
        assert_eq!(unknown, ["x=1"]);
        assert!(tuned.most == 3 && tuned.seed == 99 && tuned.rate == 0.0 && tuned.tons == 35);
        let line = tuned.tune_line();
        assert_eq!(
            PULSE
                .tuned(line.split_once('=').unwrap().1.trim_matches('\''))
                .0,
            tuned
        );
    }

    /// **The flash by weapon class** (ADR 0255's third amendment, 2026-12-10;
    /// the owner: the blue large lasers "a slightly greater impact glow than
    /// the green", the smalls "slightly lesser", "The clamped result seemed
    /// better", "ER Large laser needs surface 8.0", and "a light flash for
    /// PPC, Gauss, LRM and other weapon impacts as well"): by default every
    /// class clamped, the larges over the mediums over the smalls, the other
    /// weapons classed by their impact; `flown` the one look on the lasers
    /// and rounds alone; the tune by class, its line read back; an LRM 20's
    /// missiles one light, lit while their fireballs burn; at most
    /// [`flash::MOST_OFFERED`] lights however many groups.
    #[test]
    fn each_weapon_class_flashes_by_its_own_look() {
        use flash::{Class, Table};
        let classes = Table::classes();
        assert_eq!(Table::of(None, None), (classes, Vec::new()));
        assert_eq!(Table::of(Some("anything"), None).0, classes);
        let look = |class| classes.get(class).expect("a look").look;
        let (large, medium, small) = (look(Class::Large), look(Class::Medium), look(Class::Small));
        assert!(large.peak > medium.peak && medium.peak > small.peak);
        assert!(large.reach > medium.reach && medium.reach > small.reach);
        assert!((large.surface - 8.0).abs() < 1e-6 && (large.strength() - 8.0).abs() < 1e-5);
        // The mediums as the flown clamped medium (four times at 0.8).
        assert!((medium.peak - 0.8 * flash::CLAMPED.peak).abs() < 1e-4);
        assert!(flash::WEAPONS.iter().all(|&c| {
            let l = look(c);
            l.glow == 0.0 && l.surface_share() == 1.0
        }));
        assert!(classes.other_weapons() && (classes.longest_life() - 0.9).abs() < 1e-9);
        // The other weapons by their impact: effect, weapon type, damage.
        for (effect, weapon, damage, class) in [
            (11, 7, 15.0, Some(Class::Gauss)),
            (11, 3, 20.0, Some(Class::Cannon)),
            (6, 6, 10.0, Some(Class::Ppc)),
            (3, 9, 1.0, Some(Class::Lrm)),
            (3, 10, 2.0, Some(Class::Srm)),
            (35, 12, 20.0, Some(Class::Heavy)),
            (1, 1, 5.0, None),
            (5, 5, 0.5, None),
            (13, 0, 0.0, None),
        ] {
            assert_eq!(
                Class::of_impact(effect, weapon, damage),
                class,
                "{effect} {weapon}"
            );
        }
        // `flown`: one look for the lasers and rounds at their old shares,
        // nothing else; a hit's flash the flown build's to the bit.
        let (flown, _) = Table::of(Some(" Flown "), None);
        assert_eq!(flown, Table::flown(flash::DEFAULT));
        assert!(!flown.other_weapons() && flown.get(Class::Ppc).is_none());
        let old = flash::of_hit(
            flash::DEFAULT,
            [1.0, 2.0, 3.0],
            None,
            Some(1),
            [40, 220, 60],
            7,
        );
        let new = flash::of_class(
            &flown,
            Class::Medium,
            [1.0, 2.0, 3.0],
            None,
            [40.0 / 255.0, 220.0 / 255.0, 60.0 / 255.0],
            7,
        );
        assert_eq!(Some(old), new);
        assert_eq!(
            Table::of(Some("clamped"), None)
                .0
                .get(Class::Large)
                .map(|e| e.look),
            Some(flash::CLAMPED)
        );
        // The tune by class; a pair without one over every class.
        let (tuned, unknown) = Table::of(
            None,
            Some("large.strength=10, ppc.reach=30,strength=5,laser.hold=1"),
        );
        assert_eq!(unknown, ["laser.hold=1"]);
        assert!((tuned.get(Class::Large).expect("large").look.strength() - 10.0).abs() < 1e-5);
        assert!((tuned.get(Class::Medium).expect("medium").look.strength() - 5.0).abs() < 1e-5);
        assert!((tuned.get(Class::Ppc).expect("ppc").look.reach - 3_000.0).abs() < 1e-3);
        let read_back = |table: Table| {
            let line = table.tune_line();
            let (word, rest) = match line.split_once(' ') {
                Some((look, tune)) => (
                    look.split_once('=').map(|(_, w)| w.to_owned()),
                    tune.to_owned(),
                ),
                None => (None, line.clone()),
            };
            let text = rest
                .strip_prefix(&format!("{}='", flash::TUNE_LEVER))
                .and_then(|t| t.strip_suffix('\''))
                .expect("the line sets the tune lever")
                .to_owned();
            (Table::of(word.as_deref(), Some(&text)).0.tune_line(), line)
        };
        assert_eq!(classes.tune_line(), format!("{}=''", flash::TUNE_LEVER));
        let (again, line) = read_back(tuned);
        assert_eq!(again, line);
        let (flown_tuned, _) = Table::of(Some("flown"), Some("large.strength=6"));
        let (again, line) = read_back(flown_tuned);
        assert!(
            line.starts_with("MERCS_IMPACT_FLASH_LOOK=flown ")
                && line.contains("large.strength=6.00")
        );
        assert_eq!(again, line);
        // An LRM 20 landing within a few metres: one light, held to the cap,
        // still lit half a second on while its fireballs burn, gone by 0.9 s.
        let volley: Vec<flash::Flash> = (0..20)
            .filter_map(|k| {
                flash::of_class(
                    &classes,
                    Class::Lrm,
                    [f64::from(k % 5) * 150.0, 0.0, f64::from(k / 5) * 150.0],
                    None,
                    Class::Lrm.colour(),
                    100 + k / 4,
                )
            })
            .collect();
        assert_eq!(volley.len(), 20);
        let lit = flash::lights(&volley, 105, STEPS_PER_SECOND, &classes, true);
        assert_eq!(lit.len(), 1, "a volley is one light");
        let lrm = look(Class::Lrm);
        let top = lit[0].colour.iter().copied().fold(0.0f32, f32::max);
        assert!((top - flash::CAP * lrm.peak).abs() < 1e-3 && lit[0].radius == lrm.reach);
        #[allow(clippy::cast_possible_truncation)]
        let at = |seconds: f64| 105 + (seconds * STEPS_PER_SECOND).round() as i32;
        assert_eq!(
            flash::lights(&volley, at(0.5), STEPS_PER_SECOND, &classes, true).len(),
            1
        );
        assert!(flash::lights(&volley, at(0.92), STEPS_PER_SECOND, &classes, true).is_empty());
        // Twelve volleys far apart: the newest eight.
        let far: Vec<flash::Flash> = (0..12)
            .filter_map(|k| {
                flash::of_class(
                    &classes,
                    Class::Srm,
                    [f64::from(k) * 5_000.0, 0.0, 0.0],
                    None,
                    Class::Srm.colour(),
                    100,
                )
            })
            .collect();
        assert_eq!(
            flash::lights(&far, 101, STEPS_PER_SECOND, &classes, true).len(),
            flash::MOST_OFFERED
        );
        // The destruction flash: brighter than its first stand-in, whole at
        // once, then down; gone by his dial's 0.4 s (the fourth amendment;
        // the third's 0.15 s, whole a third of it, is the same shape: the
        // dial kept the hold's share as he turned the life).
        let d = flash::DESTRUCTION;
        assert!(d.peak > flash::DESTRUCTION_FLOWN.peak && d.reach > flash::DESTRUCTION_FLOWN.reach);
        assert!(flash::seen_share(d, 0.0) == 1.0 && flash::seen_share(d, d.hold - 1e-6) == 1.0);
        assert!((d.life - 0.4).abs() < 1e-9 && flash::seen_share(d, d.life) == 0.0);
        let before = flash::DESTRUCTION_BEFORE;
        assert!((before.life - before.hold - 0.1).abs() < 1e-9);
        assert!((d.hold / d.life - before.hold / before.life).abs() < 1e-9);
        // Its fade seen: the strongest channel down to the clamp's 1 by the
        // end, half way (geometrically) at the middle; a straight fade is
        // still at half the peak there.
        let at = |x: f64| d.hold + x * (d.life - d.hold);
        assert!((flash::seen_share(d, at(0.999)) * d.peak - 1.0).abs() < 0.02);
        assert!((flash::seen_share(d, at(0.5)) - d.peak.recip().sqrt()).abs() < 1e-3);
        assert!((flash::share(d, at(0.5)) - 0.5).abs() < 1e-3);
        let death = flash::of_death(d, [0.0, 0.0, 0.0], 100);
        #[allow(clippy::cast_possible_truncation)]
        let mid = 100 + (at(0.5) * STEPS_PER_SECOND).round() as i32;
        let lit = |seen| {
            flash::lights(
                &[death],
                mid,
                STEPS_PER_SECOND,
                &flash::Table::destruction(d, seen),
                true,
            )[0]
            .colour[0]
        };
        assert!(
            lit(true) < 0.5 * lit(false),
            "seen under straight at the middle"
        );
    }
}
