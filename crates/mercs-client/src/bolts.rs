//! **The Enhanced bolts** (the projectiles' rework, after item 13's
//! impacts; the owner: "The lasers are mostly correct, but need to be
//! emissive and instead of the current colour sheet that weapon projectiles
//! apply to the terrain, for enhanced mode we should replace that with the
//! use of our proper lighting system to illuminate the scene").
//!
//! Under Enhanced, where the GPU world draws, a laser's bolt is drawn on
//! item 9's plume pass as a beam ([`PlumeKind::Beam`]: a white-hot core in a
//! halo of its colour and a faint glow round it) in place of the original's
//! flat-coloured box, and lights the scene round it with a point light of
//! its colour; the original's colour sheet under every projectile is left
//! out. Presentation only: the shots are the simulation's. `MERCS_BOLTS=original`
//! keeps the boxes and the sheet.

use mercs_render::device::{Plume, PlumeKind};
use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::light_pick::Tagged;
use mercs_sim::projectiles::Projectile;

/// The lever: `original` (or `classic`, `off`) keeps the original's boxes
/// and colour sheet under Enhanced.
pub const LEVER: &str = "MERCS_BOLTS";

/// A laser bolt's length, the original's box's (1,320 units,
/// `render_projectiles`), and its core's half-thickness by the laser's size,
/// large to small; its halo and its glow so many times the core.
const LENGTH: f32 = 1_320.0;
const CORE: [f32; 3] = [7.0, 5.0, 4.0];
/// A bolt's light: how far it reaches, and how strong over its colour.
const LIGHT_REACH: f32 = 2_500.0;
const LIGHT_STRENGTH: f32 = 1.2;
/// **A Gauss slug** (the owner: "The gauss slug is actually quite small in
/// battletech lore ... and is accelerated by the rifle at immense speed"):
/// its slug [`SLUG`] across, its streak no longer than [`SLUG_TRAIL`] behind
/// it (and no longer than it has flown); a cool white-blue light.
const SLUG: f32 = 8.0;
const SLUG_TRAIL: f32 = 16_000.0;
const SLUG_LIGHT: (f32, f32) = (1_500.0, 0.8);
const SLUG_COLOUR: [f32; 3] = [0.8, 0.9, 1.0];
/// **A PPC's bolt** (the owner's MechWarrior 5 screenshot: a thick
/// blue-white beam with jagged arcs round it): its beam [`PPC_THICK`] at
/// the core, trailing no further than [`PPC_TRAIL`] (and no further than it
/// has flown); a strong blue light at its head.
const PPC_THICK: f32 = 25.0;
const PPC_TRAIL: f32 = 12_000.0;
const PPC_LIGHT: (f32, f32) = (3_500.0, 1.6);
const PPC_COLOUR: [f32; 3] = [0.55, 0.72, 1.0];
/// **The PPC's plasma ball reaching out** (the owner: "as the energy ball
/// passess close to terrain or structures, it should arc bright tendrils
/// out towards the object ... these tendrils can also latch briefly to
/// mechs that it's passing"; then "About 15 m, Mechs 20 m"): a tendril to
/// the ground under it and to the nearest structure within [`ARC_REACH`],
/// and to each Mech within [`LATCH_REACH`], the nearest [`MOST_LATCHES`];
/// none in its first [`ARC_AFTER`] ticks, so it does not reach back to the
/// Mech that fired it or the ground at its feet.
pub const ARC_REACH: f32 = 1_500.0;
pub const LATCH_REACH: f32 = 2_000.0;
const MOST_LATCHES: usize = 2;
pub const ARC_AFTER: i32 = 15;
const ARC_THICK: f32 = 8.0;
/// **The arcs jump about** (the owner, seeing the first stills: "pseudo-
/// randomly jump around to different nearby points that it's latching on
/// to (sometimes the leg of the mech, sometimes the arm, sometimes the
/// ground a bit out to the left, then suddenly out to the right"): each
/// arc's point is drawn anew every [`JUMP_TICKS`], each arc on its own
/// beat: on the ground up to [`GROUND_JUMP`] from under the ball, on a
/// structure up to [`BOX_JUMP`] along its box from the nearest point, on a
/// Mech anywhere from its feet to its shoulders and up to [`MECH_JUMP`] to
/// either side (a leg, the torso, an arm).
const JUMP_TICKS: i32 = 10;
const GROUND_JUMP: f32 = 450.0;
const BOX_JUMP: f32 = 350.0;
const MECH_JUMP: f32 = 280.0;
pub const PPC_TYPE: i32 = 6;
pub const GAUSS_TYPE: i32 = 7;
/// **A ballistic round's tracer** (the owner's rework: "Hot tracer streaks
/// for autocannon shells and machine-gun rounds instead of the current
/// small geometry, sized by calibre"): weapon type 5, the machine guns',
/// the AMS's and every autocannon's, in place of the original's long box
/// (`8692`) and its tracer puff. By the round's damage, the least each
/// reaches: its core's half-thickness and its streak's length (no longer
/// than it has flown), world units; hot orange-yellow ([`TRACER`], sRGB).
/// An autocannon's (2 and up) carries a small warm light; a machine gun's
/// none, as they come too fast to share the world's handful.
const BALLISTIC_TYPE: i32 = 5;
/// **A flamer's blob of fire** (the owner's rework: "A stream of lit fire
/// particles instead of the original's flame tags"): weapon type 8, in
/// place of its sprite tags (`8941` to `8948`), growing from
/// [`JET_SIZE`]`.0` to `.1` across over its life; the stream's first blob
/// (the one that opened its firing cycle, as the original lights it)
/// carries a flickering warm light.
const FLAMER_TYPE: i32 = 8;
const JET_SIZE: (f32, f32) = (75.0, 270.0);
const JET_LIGHT: (f32, f32) = (2_000.0, 0.95);
const TRACERS: [(f32, f32, f32); 5] = [
    (0.0, 1.5, 450.0),
    (2.0, 2.5, 650.0),
    (5.0, 3.5, 800.0),
    (10.0, 5.0, 900.0),
    (20.0, 7.0, 1_050.0),
];
const TRACER: [u8; 3] = [255, 182, 84];
/// **Sparks from an autocannon's muzzle** (the owner, the tracers' stills:
/// "throw a few sparks on occasion from the weapon firing the AC rounds"):
/// a round of `d` damage throws a burst one time in `1 / (MUZZLE_SHARE.0 +
/// MUZZLE_SHARE.1 x d)`, the burst [`MUZZLE_WIDTH`]`.0 + .1 x d` across (its
/// sparks' speed), in a cone [`MUZZLE_CONE`] wide about the round's way.
const MUZZLE_SHARE: (f64, f64) = (0.25, 0.02);
const MUZZLE_WIDTH: (f32, f32) = (150.0, 6.0);
const MUZZLE_CONE: f32 = 0.35;
const MUZZLE_SECONDS: f32 = 1.0;

/// `MERCS_MUZZLE_SPARKS=always`: every autocannon round throws its sparks,
/// for a review.
fn muzzle_always() -> bool {
    static ALWAYS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ALWAYS.get_or_init(|| {
        std::env::var("MERCS_MUZZLE_SPARKS").is_ok_and(|v| v.trim().eq_ignore_ascii_case("always"))
    })
}
const TRACER_LIGHT: (f32, f32) = (1_200.0, 0.7);
const TRACER_COLOUR: [f32; 3] = [1.0, 0.7, 0.35];

/// **A shot drawn from a remade barrel** (`remake::Package::muzzles`; the
/// owner, 2026-11-16, of the Panther's PPC: "I want the shots to come from
/// the barrel"). The simulation fires from the archive's origin and keeps
/// it (ADR 0043); what is drawn of the shot is moved by
/// the drawn muzzle's offset from it, all of it at the muzzle and none from
/// this far along the flight on, smoothly between: its head eases onto the
/// simulation's shot over its first 30 m, its trail's tail stays at the
/// barrel until the trail lets go of it. Over 30 m the Panther's 0.88 m
/// bends the bolt by under 2 degrees.
pub const DRAWN_MUZZLE_EASE: f32 = 3_000.0;

/// `MERCS_DRAWN_MUZZLES=off`: every shot drawn from the simulation's origin,
/// as before the drawn muzzles (the before for a flight or a still).
#[must_use]
pub fn drawn_muzzles_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("MERCS_DRAWN_MUZZLES").is_ok_and(|v| {
            let v = v.trim();
            v.eq_ignore_ascii_case("off") || v == "0"
        })
    })
}

/// **Where a shot's drawn muzzle stands off the simulation's**, for each
/// live shot by its pool entry (the client's `Client::drawn_muzzle_shift`;
/// the entry names the weapon it left from, `ProjectilePool::launcher`, which
/// the shot itself does not carry): `None` for a shot
/// drawn where the simulation has it.
pub type DrawnShift<'a> = &'a dyn Fn(usize, &Projectile) -> Option<[f32; 3]>;

/// How much of a drawn muzzle's offset a point `along` a shot's flight
/// carries ([`DRAWN_MUZZLE_EASE`]).
fn eased(along: f32) -> f32 {
    let t = (along / DRAWN_MUZZLE_EASE).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// `at` moved by `shift` eased at `along`.
fn moved_by(at: [f32; 3], shift: Option<[f32; 3]>, along: f32) -> [f32; 3] {
    let e = shift.map_or(0.0, |_| eased(along));
    let s = shift.unwrap_or([0.0; 3]);
    std::array::from_fn(|i| at[i] + s[i] * e)
}

/// A shot's drawn shift, asked of `drawn` only while a point from `along`
/// on is still easing (so a shot past it costs no posing).
fn shift_from(
    entry: usize,
    shot: &Projectile,
    drawn: DrawnShift<'_>,
    along: f32,
) -> Option<[f32; 3]> {
    (along < DRAWN_MUZZLE_EASE)
        .then(|| drawn(entry, shot))
        .flatten()
}

/// Where a shot's head is drawn: at the simulation's, or moved by its drawn
/// muzzle's eased shift.
#[must_use]
pub fn drawn_head(entry: usize, shot: &Projectile, drawn: DrawnShift<'_>) -> [f32; 3] {
    let p = shot.position;
    let flown = flown(shot);
    moved_by(
        [p.x, p.y, p.z],
        shift_from(entry, shot, drawn, flown),
        flown,
    )
}

/// How far behind its drawn muzzle a shot that still reaches back to it
/// begins, inside the barrel, so that it leaves the bore while the barrel is
/// slid back (`crate::barrels`, 60 for a PPC) and is not seen thinning to
/// its end in front of it.
const INSIDE: f32 = 60.0;

/// **A shot's drawn head, length and way**: its head `ahead` of the shot,
/// moved by the eased shift, its tail `back` behind the shot along its way,
/// moved by the shift eased at the tail's place in the flight. A shot with a
/// drawn muzzle has nothing drawn behind it but the [`INSIDE`] of its barrel
/// (a laser's beam is longer than the shot has flown for its first 6.6 m).
#[must_use]
pub fn drawn_line(
    entry: usize,
    shot: &Projectile,
    (back, ahead): (f32, f32),
    drawn: DrawnShift<'_>,
) -> ([f32; 3], f32, [f32; 3]) {
    let way = way(shot);
    let p = [shot.position.x, shot.position.y, shot.position.z];
    let at = |by: f32| -> [f32; 3] { std::array::from_fn(|i| p[i] + way[i] * by) };
    let flown = flown(shot);
    let from = flown - back;
    let shift = shift_from(entry, shot, drawn, from);
    let head = moved_by(at(ahead), shift, flown + ahead);
    if shift.is_none() {
        return (head, back + ahead, way);
    }
    let from = if from <= 0.0 { -INSIDE } else { from };
    let tail = moved_by(at(from - flown), shift, from);
    let d: [f32; 3] = std::array::from_fn(|i| head[i] - tail[i]);
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if length < 1.0 {
        return (head, back + ahead, way);
    }
    (head, length, d.map(|c| c / length))
}

/// How far behind a shot its light reaches and how far ahead: a laser's beam
/// half of it either way, a PPC's and a Gauss slug's trail and a tracer as
/// far as it has flown, to its most.
#[must_use]
pub fn reach_of(shot: &Projectile) -> (f32, f32) {
    match shot.weapon_type {
        PPC_TYPE => (flown(shot).min(PPC_TRAIL), 0.0),
        GAUSS_TYPE => (flown(shot).min(SLUG_TRAIL), 0.0),
        BALLISTIC_TYPE => (flown(shot).min(tracer(shot.damage).1), 0.0),
        kind if laser(kind).is_some() => (LENGTH * 0.5, LENGTH * 0.5),
        _ => (0.0, 0.0),
    }
}

/// **A bolt leaving its barrel.** A PPC's beam and a Gauss slug's streak
/// fade to nothing at their tails, so for its first frames a bolt's first
/// metres could not be seen and it seemed to begin beside the barrel, over
/// the canopy or on the chest (measured 2026-12-23: the tail stood on the
/// muzzle to the unit, the light on it was nothing). While a bolt with a
/// drawn muzzle is this near, a beam [`LEAVING_THICK`] of its thickness and
/// as bright at the barrel as further out, runs from the bore along it, no
/// longer than [`LEAVING`]'s first, whole until its second and thinned away
/// by its third. It lies over the bolt's own light, so it has only
/// [`LEAVING_SHADE`] of its colour, the blue most: at 0.45 of the thickness
/// and the whole colour the muzzle was a plain white cone, wider than the
/// barrel, with the arcs lost in it.
const LEAVING: (f32, f32, f32) = (1_200.0, 1_500.0, 5_000.0);
const LEAVING_THICK: f32 = 0.25;
const LEAVING_SHADE: [f32; 3] = [0.3, 0.42, 0.6];

fn leaving(entry: usize, shot: &Projectile, eye: [f64; 3], drawn: DrawnShift<'_>) -> Option<Plume> {
    let flown = flown(shot);
    let (thick, colour) = match shot.weapon_type {
        PPC_TYPE => (PPC_THICK, PPC_COLOUR),
        GAUSS_TYPE => (SLUG, SLUG_COLOUR),
        _ => return None,
    };
    if flown >= LEAVING.2 {
        return None;
    }
    shift_from(entry, shot, drawn, 0.0)?;
    let (head, length, way) = drawn_line(entry, shot, reach_of(shot), drawn);
    let held = (length - INSIDE).clamp(0.0, LEAVING.0) + INSIDE;
    let t = ((flown - LEAVING.1) / (LEAVING.2 - LEAVING.1)).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(Plume {
        base: std::array::from_fn(|i| {
            (f64::from(head[i] - way[i] * (length - held)) - eye[i]) as f32
        }),
        width: held,
        height: thick * LEAVING_THICK * (1.0 - t * t * (3.0 - 2.0 * t)),
        kind: PlumeKind::Beam(std::array::from_fn(|i| {
            (colour[i] * LEAVING_SHADE[i] * 255.0) as u8
        })),
        seed: seed_of(way, shot),
    })
}

/// A round's tracer by its damage: its core and its length.
fn tracer(damage: f32) -> (f32, f32) {
    TRACERS
        .iter()
        .rev()
        .find(|(least, ..)| damage >= least - 0.5)
        .map_or((1.5, 450.0), |&(_, core, length)| (core, length))
}
/// **A missile** (the owner: "A bright exhaust flame, a smoke trail behind
/// each missile (LRM/SRM/streak, torpedo, Arrow IV) and a moving light"):
/// by its weapon type, an SRM's (3), an LRM's or streak's (4), a
/// torpedo's (9) or Arrow IV's (10): its flame's length and thickness back
/// from its tail, how far its tail is behind it, its smoke's size new and
/// spread, all world units. Its body is the original's model, kept.
const MISSILES: [(i32, [f32; 5]); 4] = [
    (3, [260.0, 20.0, 150.0, 27.0, 94.0]),
    (4, [220.0, 16.0, 150.0, 22.0, 85.0]),
    (9, [300.0, 24.0, 250.0, 29.0, 100.0]),
    (10, [450.0, 38.0, 400.0, 45.0, 157.0]),
];
/// A missile's light: reach and strength, and its colour.
const EXHAUST_LIGHT: (f32, f32) = (1_500.0, 0.9);
const EXHAUST_COLOUR: [f32; 3] = [1.0, 0.62, 0.3];
/// **A missile's smoke**: its path sampled every [`TRAIL_STEP`] ticks; each
/// puff thinning away over [`TRAIL_SECONDS`], laid [`TRAIL_SPACING`] of its
/// own size apart, light grey ([`SMOKE`], sRGB) covering [`TRAIL_COVER`] at
/// its thickest and drifting up [`TRAIL_RISE`] a second.
const TRAIL_STEP: i32 = 2;
const TRAIL_SECONDS: f32 = 0.8;
const TRAIL_SPACING: f32 = 0.6;
const SMOKE: [u8; 3] = [212, 210, 206];
const TRAIL_COVER: f32 = 0.55;
const TRAIL_RISE: f32 = 60.0;
/// The least gap between two puffs, so a long path holds a few hundred.
const TRAIL_GAP: f32 = 40.0;
/// The gap between a missile's rear cap and its flame's first puff (whose
/// own radius is added), world units.
const NOZZLE_GAP: f32 = 8.0;

/// Whether a shot of `weapon_type` is a missile Enhanced dresses.
#[must_use]
pub fn is_missile(weapon_type: i32) -> bool {
    missile(weapon_type).is_some()
}

/// **The faces of a missile's model behind its body** (the owner, the
/// missiles' stills: "a big black triangle behind the missile ... perhaps
/// it's geometry of the missile that we need to cull"): the original's own
/// flame, two crossed triangles reaching back from the body's rear cap
/// (`8798`'s faces 31 to 34, 2 m long). The body is the faces in the first
/// face's palette entry; a face starting at or past its rear end and
/// reaching beyond it is one, the cap itself kept. Model space (`+Z` its
/// length), as `faces` holds it.
#[must_use]
pub fn trailing_faces(faces: &[mercs_render::raster::Face], body: &[Option<u8>]) -> Vec<usize> {
    let Some(rear) = body_rear(faces, body) else {
        return Vec::new();
    };
    faces
        .iter()
        .enumerate()
        .filter(|(_, face)| {
            let zs = face.positions[..face.corners].iter().map(|p| p.z);
            let (low, high) = zs.fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(z), h.max(z)));
            low >= rear - 0.5 && high > rear + 0.5
        })
        .map(|(k, _)| k)
        .collect()
}

/// **A missile's colours under Enhanced** (the owner, asked whether the
/// missiles should be black, as palette entry 0 draws them in 120 of the
/// 122 palettes: "Gunmetal grey makes sense to me"): its body gunmetal,
/// its fins and other parts darker, its warhead (the body's front fifth)
/// lighter; sRGB, each face's in `faces`'s order. Then halved toward black
/// (the owner, the first gunmetal stills: "I would make them half way to
/// black from there").
pub const GUNMETAL: [u8; 3] = [46, 48, 52];
const GUNMETAL_DARK: [u8; 3] = [28, 30, 32];
const WARHEAD: [u8; 3] = [84, 86, 88];

/// **Each face's colour** of a missile's model under Enhanced (model space,
/// `+Z` toward its rear, as `faces` holds it): the body's faces (the first
/// face's palette entry) gunmetal, those wholly within its front fifth the
/// warhead's, every other face the darker grey.
#[must_use]
pub fn missile_colours(faces: &[mercs_render::raster::Face], body: &[Option<u8>]) -> Vec<[u8; 3]> {
    let first = body.first().copied().flatten();
    let zs = |face: &mercs_render::raster::Face| {
        face.positions[..face.corners]
            .iter()
            .map(|p| p.z)
            .fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(z), h.max(z)))
    };
    let (front, rear) = faces
        .iter()
        .zip(body)
        .filter(|(_, index)| **index == first)
        .map(|(face, _)| zs(face))
        .fold((f32::MAX, f32::MIN), |(l, h), (a, b)| (l.min(a), h.max(b)));
    let warhead = front + (rear - front) * 0.2;
    faces
        .iter()
        .zip(body)
        .map(|(face, index)| {
            if *index != first {
                GUNMETAL_DARK
            } else if zs(face).1 <= warhead {
                WARHEAD
            } else {
                GUNMETAL
            }
        })
        .collect()
}

/// **How far back a missile's body reaches** from the shot's position:
/// its rear cap, the farthest of the faces in the first face's palette
/// entry along the model's length (model space, as `faces` holds it; `None`
/// for a model with no faces).
#[must_use]
pub fn body_rear(faces: &[mercs_render::raster::Face], body: &[Option<u8>]) -> Option<f32> {
    let first = body.first().copied().flatten();
    let rear = faces
        .iter()
        .zip(body)
        .filter(|(_, index)| **index == first)
        .flat_map(|(face, _)| face.positions[..face.corners].iter().map(|p| p.z))
        .fold(f32::MIN, f32::max);
    (rear > f32::MIN).then_some(rear)
}

/// **Where a missile's flame and smoke start**, behind the shot's
/// position: just past its body's rear cap (`rear`, from its model; the
/// owner: "the flame starts inside of the missile geometry, when it should
/// be emitting just behind that geometry"), else its type's own guess.
fn nozzle(sizes: [f32; 5], rear: Option<f32>) -> f32 {
    rear.map_or(sizes[2], |rear| rear + NOZZLE_GAP + sizes[1])
}

/// A missile's sizes by its weapon type ([`MISSILES`]), `None` for another
/// shot.
fn missile(weapon_type: i32) -> Option<[f32; 5]> {
    MISSILES
        .iter()
        .find(|(kind, _)| *kind == weapon_type)
        .map(|(_, sizes)| *sizes)
}

/// Whether the lever leaves the bolts Enhanced's.
#[must_use]
pub fn lever_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(LEVER).is_ok_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "original" | "classic" | "off"
            )
        });
        if !on {
            println!("bolts: the original's boxes and colour sheet ({LEVER}=original)");
        }
        on
    })
}

/// **`MERCS_FLAMER_GLOW`: the colour sheet under a flamer's stream**
/// (the owner, 2026-11-05: "The flamer's ground lighting sheet in classic
/// is currently a teal rather than a flame yellow or orange").
///
/// The teal is the original's own: every projectile carries a ground glow
/// (the mark pool's kind 2, registered by the projectile creator at
/// `0x1006CC1F`) in its model's flat first face's palette entry, or, where
/// the model's first face is not flat-coloured (the creator's class-4 test
/// at `0x1006CB66`), the default colour word `0x404000` (`0x1005C555`),
/// which the eight-bit pack reads as no red and a quarter green and blue:
/// [`mercs_app::projectiles::DEFAULT_GLOW_COLOUR`]. The flamer's model is
/// an animated sprite, so its sheet takes the default. See
/// `docs/reverse-engineering/dynamic-lighting.md`, *The ground glows*.
///
/// So wherever the sheet is drawn (Classic, and Enhanced under
/// [`LEVER`]`=original`) a flamer's is [`FLAMER_GLOW`], a flame's
/// orange-yellow, his correction; `original` gives back the teal, and
/// `<r>,<g>,<b>` (0 to 255) another colour to try. Enhanced's own bolts
/// draw no sheet: a flamer's stream lights the ground with its warm light
/// ([`lights`]), already a flame's colour. Presentation only.
pub const FLAMER_GLOW_LEVER: &str = "MERCS_FLAMER_GLOW";

/// A flamer's sheet's colour by default (sRGB): a flame's orange, as strong
/// as the original's other sheets read (the lasers' entries run to 100 and
/// 116 a channel); a full `255, 140, 30` lit the ground under the stream a
/// blinding orange in the stills (ADR 0122's amendment, the sheets).
pub const FLAMER_GLOW: [u8; 3] = [176, 100, 24];

/// **The colour of the sheet under a flamer's shot** ([`FLAMER_GLOW_LEVER`]),
/// `None` for any other weapon type and under `original`, where the shot's
/// own (the original's) is drawn. Read and said once.
#[must_use]
pub fn flamer_glow(weapon_type: i32) -> Option<[u8; 3]> {
    static COLOUR: std::sync::OnceLock<Option<[u8; 3]>> = std::sync::OnceLock::new();
    if weapon_type != FLAMER_TYPE {
        return None;
    }
    *COLOUR.get_or_init(|| {
        let colour = flamer_glow_from(std::env::var(FLAMER_GLOW_LEVER).ok().as_deref());
        match colour {
            Some(c) => println!(
                "bolts: the sheet under a flamer's stream is {c:?}, a flame's ({FLAMER_GLOW_LEVER}=original for the original's teal)"
            ),
            None => println!(
                "bolts: the sheet under a flamer's stream is the original's teal ({FLAMER_GLOW_LEVER}=original)"
            ),
        }
        colour
    })
}

/// [`flamer_glow`]'s lever's word: unset (or unread) [`FLAMER_GLOW`],
/// `original` none, `<r>,<g>,<b>` that colour.
fn flamer_glow_from(word: Option<&str>) -> Option<[u8; 3]> {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Some(FLAMER_GLOW);
    };
    if word.eq_ignore_ascii_case("original") {
        return None;
    }
    let parts: Vec<u8> = word
        .split(',')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    Some(match parts[..] {
        [r, g, b] => [r, g, b],
        _ => FLAMER_GLOW,
    })
}

/// A laser's size from a projectile's weapon type: 0 large, 1 medium, 2
/// small; `None` for any other shot.
#[must_use]
pub fn laser(weapon_type: i32) -> Option<usize> {
    usize::try_from(weapon_type)
        .ok()
        .filter(|t| *t < CORE.len())
}

/// Whether a shot of `weapon_type` is a beam: a laser's or a PPC's, whose
/// light a night scene keeps its own (`light_pick::gathered`).
#[must_use]
pub fn beam(weapon_type: i32) -> bool {
    laser(weapon_type).is_some() || weapon_type == PPC_TYPE
}

/// Whether Enhanced draws a shot of `weapon_type` itself: a laser (0 to 2),
/// a PPC (6) or a Gauss slug (7).
#[must_use]
pub fn drawn(weapon_type: i32) -> bool {
    laser(weapon_type).is_some()
        || matches!(
            weapon_type,
            PPC_TYPE | GAUSS_TYPE | BALLISTIC_TYPE | FLAMER_TYPE
        )
}

/// How far a shot has flown: its speed over its ticks.
fn flown(shot: &Projectile) -> f32 {
    let v = shot.velocity;
    #[allow(clippy::cast_precision_loss)]
    let ticks = shot.elapsed_ticks.max(0) as f32;
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt() * ticks
}

/// A way and a phase in a plume's seed: a streak's bearing and climb in the
/// low 24 bits, the phase in the top 8.
fn seed_of(way: [f32; 3], shot: &Projectile) -> u32 {
    let (bearing, climb) = crate::debris::bearing_climb(way.map(f64::from));
    let phase = (shot.position.x.to_bits() ^ shot.position.z.to_bits()) & 0xFF;
    #[allow(clippy::cast_sign_loss)]
    let climb = u32::from(climb as u16) & 0xFFF;
    u32::from(bearing) | climb << 12 | phase << 24
}

/// The unit way a shot flies.
fn way(shot: &Projectile) -> [f32; 3] {
    let v = [shot.velocity.x, shot.velocity.y, shot.velocity.z];
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    v.map(|c| c / l)
}

/// **The shots' plumes** about `eye`: each laser's beam in its colour
/// (large, medium and small), its head half a bolt ahead of the shot, its
/// length back along its way; each PPC's bolt, plasma ball and tendrils;
/// each Gauss slug and its streak. A plume's way rides in its seed's low 24
/// bits (a streak's bearing and climb), a flicker's phase in its top 8. A
/// shot from a remade barrel is drawn from it (`drawn`,
/// [`DRAWN_MUZZLE_EASE`]), a bolt with its light at it ([`leaving`]).
#[must_use]
pub fn plumes(
    runtime: &MissionRuntime,
    colours: [[u8; 3]; 3],
    eye: [f64; 3],
    rear: &dyn Fn(usize) -> Option<f32>,
    drawn: DrawnShift<'_>,
) -> Vec<Plume> {
    let shots = runtime.projectiles.live_entries();
    let mut plumes: Vec<Plume> = shots
        .filter_map(|(entry, shot)| {
            let way = way(shot);
            // A flamer's blob of fire, growing and cooling over its life.
            if shot.weapon_type == FLAMER_TYPE {
                #[allow(clippy::cast_precision_loss)]
                let share = shot.elapsed_ticks.max(0) as f32
                    / (shot.elapsed_ticks + shot.remaining_ticks).max(1) as f32;
                let at = drawn_head(entry, shot, drawn).map(f64::from);
                #[allow(clippy::cast_possible_truncation)]
                return Some(Plume {
                    base: std::array::from_fn(|i| (at[i] - eye[i]) as f32),
                    width: JET_SIZE.0 + (JET_SIZE.1 - JET_SIZE.0) * share.sqrt(),
                    height: share,
                    kind: PlumeKind::Jet,
                    seed: seed_of(way, shot),
                });
            }
            // A ballistic round's tracer: back from where it is.
            if shot.weapon_type == BALLISTIC_TYPE {
                let (core, _) = tracer(shot.damage);
                let (head, length, way) = drawn_line(entry, shot, reach_of(shot), drawn);
                let head = head.map(f64::from);
                #[allow(clippy::cast_possible_truncation)]
                return Some(Plume {
                    base: std::array::from_fn(|i| (head[i] - eye[i]) as f32),
                    width: length.max(core * 4.0),
                    height: core,
                    kind: PlumeKind::Beam(TRACER),
                    seed: seed_of(way, shot),
                });
            }
            // A PPC's bolt or a Gauss slug: from where it is, its trail as
            // long as it has flown, to its most.
            if matches!(shot.weapon_type, PPC_TYPE | GAUSS_TYPE) {
                let ppc = shot.weapon_type == PPC_TYPE;
                let (head, width, way) = drawn_line(entry, shot, reach_of(shot), drawn);
                let head = head.map(f64::from);
                #[allow(clippy::cast_possible_truncation)]
                return Some(Plume {
                    base: std::array::from_fn(|i| (head[i] - eye[i]) as f32),
                    width,
                    height: if ppc { PPC_THICK } else { SLUG },
                    kind: PlumeKind::Bolt { ppc },
                    seed: seed_of(way, shot),
                });
            }
            let size = laser(shot.weapon_type)?;
            let (head, width, way) = drawn_line(entry, shot, reach_of(shot), drawn);
            let head = head.map(f64::from);
            #[allow(clippy::cast_possible_truncation)]
            Some(Plume {
                base: std::array::from_fn(|i| (head[i] - eye[i]) as f32),
                width,
                height: CORE[size],
                kind: PlumeKind::Beam(colours[size]),
                seed: seed_of(way, shot),
            })
        })
        .collect();
    plumes.extend(
        runtime
            .projectiles
            .live_entries()
            .filter_map(|(entry, shot)| leaving(entry, shot, eye, drawn)),
    );
    // The missiles' exhaust: a brand's flame back from the nozzle (the
    // owner: the first flame "would have looked correct if that geometry
    // wasn't there", the model's own flame faces, `trailing_faces`).
    for (slot, shot) in runtime.projectiles.live_entries() {
        let Some(sizes) = missile(shot.weapon_type) else {
            continue;
        };
        let [flame, thick, ..] = sizes;
        let tail = nozzle(sizes, rear(slot));
        let way = way(shot);
        let p = drawn_head(slot, shot, drawn);
        let nozzle: [f64; 3] = std::array::from_fn(|i| f64::from(p[i] - way[i] * tail));
        #[allow(clippy::cast_possible_truncation)]
        let base: [f32; 3] = std::array::from_fn(|i| (nozzle[i] - eye[i]) as f32);
        let (bearing, climb) = crate::debris::bearing_climb(way.map(f64::from));
        plumes.push(Plume {
            base,
            width: flame,
            height: thick,
            kind: PlumeKind::Streak { bearing, climb },
            seed: seed_of(way, shot),
        });
    }
    // The PPCs' plasma balls and what they reach for.
    for (slot, shot) in runtime.projectiles.live_entries() {
        if shot.weapon_type != PPC_TYPE {
            continue;
        }
        let p = shot.position;
        // From a remade barrel, where its bolt's head is drawn.
        let at = drawn_head(slot, shot, drawn);
        let ball = at.map(f64::from);
        let about = |at: [f64; 3]| -> [f32; 3] {
            #[allow(clippy::cast_possible_truncation)]
            std::array::from_fn(|i| (at[i] - eye[i]) as f32)
        };
        plumes.push(Plume {
            base: about(ball),
            width: 0.0,
            height: PPC_THICK,
            kind: PlumeKind::Globe,
            seed: seed_of(way(shot), shot),
        });
        if shot.elapsed_ticks < ARC_AFTER {
            continue;
        }
        #[allow(clippy::cast_possible_truncation)]
        for target in reached(runtime, [p.x, p.y, p.z], slot as u32) {
            let d = [target[0] - at[0], target[1] - at[1], target[2] - at[2]];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if length < 1.0 {
                continue;
            }
            plumes.push(Plume {
                base: about(ball),
                width: length,
                height: ARC_THICK,
                kind: PlumeKind::Arc,
                seed: seed_of(d.map(|c| c / length), shot),
            });
        }
    }
    plumes
}

/// **How close a PPC's ball passes the player's Mech** (the owner: "a small
/// static effect on the MFDs of the mech being passed"; then "Any PPC
/// passing close"): `1` at the body, falling to `0` at [`LATCH_REACH`],
/// the closest of the shots past their first [`ARC_AFTER`] ticks (so not
/// his own leaving its barrel); `0` with none near.
#[must_use]
pub fn passing(runtime: &MissionRuntime) -> f32 {
    let mech = &runtime.pilots[0].mech;
    let feet = mech.position;
    let clearance = (mech.classic_origin().y - feet.y).max(300.0);
    runtime
        .projectiles
        .live_entries()
        .map(|(_, shot)| shot)
        .filter(|shot| shot.weapon_type == PPC_TYPE && shot.elapsed_ticks >= ARC_AFTER)
        .map(|shot| {
            let p = shot.position;
            let y = p.y.clamp(feet.y, feet.y + 2.0 * clearance);
            let d = ((p.x - feet.x).powi(2) + (p.y - y).powi(2) + (p.z - feet.z).powi(2)).sqrt();
            (1.0 - d / LATCH_REACH).max(0.0)
        })
        .fold(0.0, f32::max)
}

/// **What a PPC's ball at `at` reaches for**: the ground under it and the
/// nearest structure's box within [`ARC_REACH`], and the nearest
/// [`MOST_LATCHES`] Mechs' bodies (from the feet to twice their clearance)
/// within [`LATCH_REACH`]; each a point jumping about on it, by the shot's
/// `salt` and the tick.
#[must_use]
pub fn reached(runtime: &MissionRuntime, at: [f32; 3], salt: u32) -> Vec<[f32; 3]> {
    // Arc `k`'s draw `channel` this beat, -1 to 1 (0 to 1 for `k`'s height).
    let draw = |k: u32, channel: u32| -> f32 {
        let beat = (runtime.tick + 3 * k as i32) / JUMP_TICKS;
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let r =
            crate::dressing::splinters::unit(salt ^ 0xA7C0_0000, beat as u32 ^ k << 24, channel);
        #[allow(clippy::cast_possible_truncation)]
        let r = r as f32;
        r
    };
    let mut points = Vec::new();
    let ground = runtime.support.height_below(at[0], at[2], at[1]);
    if at[1] - ground < ARC_REACH {
        let (x, z) = (
            at[0] + (2.0 * draw(0, 1) - 1.0) * GROUND_JUMP,
            at[2] + (2.0 * draw(0, 2) - 1.0) * GROUND_JUMP,
        );
        points.push([x, runtime.support.height_below(x, z, at[1]), z]);
    }
    let nearest_on = |min: [f32; 3], max: [f32; 3]| -> ([f32; 3], f32) {
        let q: [f32; 3] = std::array::from_fn(|i| at[i].clamp(min[i], max[i]));
        let d = (0..3).map(|i| (q[i] - at[i]).powi(2)).sum::<f32>().sqrt();
        (q, d)
    };
    if let Some((point, _)) = runtime
        .scenery
        .iter()
        .enumerate()
        .filter(|(index, _)| !runtime.scenery_removed.contains(index))
        .map(|(_, piece)| {
            nearest_on(
                [piece.min.x, piece.min.y, piece.min.z],
                [piece.max.x, piece.max.y, piece.max.z],
            )
        })
        .filter(|(_, d)| *d < ARC_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        // Along the box's face from the nearest point; the nearest point's
        // own axis kept, so it stays on the face.
        let moved: [f32; 3] =
            std::array::from_fn(|i| point[i] + (2.0 * draw(1, 3 + i as u32) - 1.0) * BOX_JUMP);
        let held = runtime
            .scenery
            .iter()
            .enumerate()
            .filter(|(index, _)| !runtime.scenery_removed.contains(index))
            .map(|(_, piece)| {
                (
                    [piece.min.x, piece.min.y, piece.min.z],
                    [piece.max.x, piece.max.y, piece.max.z],
                )
            })
            .find(|(min, max)| (0..3).all(|i| point[i] >= min[i] && point[i] <= max[i]));
        points.push(match held {
            Some((min, max)) => std::array::from_fn(|i| {
                if point[i] <= min[i] || point[i] >= max[i] {
                    point[i]
                } else {
                    moved[i].clamp(min[i], max[i])
                }
            }),
            None => point,
        });
    }
    let mut mechs: Vec<([f32; 3], f32, f32)> = std::iter::once(&runtime.pilots[0].mech)
        .chain(runtime.ai.iter().map(|actor| &actor.mech))
        .filter(|mech| !mech.destroyed)
        .map(|mech| {
            let feet = mech.position;
            let clearance = (mech.classic_origin().y - feet.y).max(300.0);
            let (_, d) = nearest_on(
                [feet.x, feet.y, feet.z],
                [feet.x, feet.y + 2.0 * clearance, feet.z],
            );
            ([feet.x, feet.y, feet.z], 2.0 * clearance, d)
        })
        .filter(|(_, _, d)| *d < LATCH_REACH)
        .collect();
    mechs.sort_by(|a, b| a.2.total_cmp(&b.2));
    // A leg, the torso or an arm: anywhere up the body, to either side.
    #[allow(clippy::cast_possible_truncation)]
    for (k, (feet, tall, _)) in mechs.into_iter().take(MOST_LATCHES).enumerate() {
        let k = 2 + k as u32;
        points.push([
            feet[0] + (2.0 * draw(k, 6) - 1.0) * MECH_JUMP,
            feet[1] + tall * (0.08 + 0.85 * draw(k, 7)),
            feet[2] + (2.0 * draw(k, 8) - 1.0) * MECH_JUMP,
        ]);
    }
    points
}

/// **The bolts' lights**, one per laser bolt in its colour, PPC bolt and
/// Gauss slug, nearest `near` first, so the world's handful of lights goes
/// to the bolts in view; each tagged as the player's where `own` fired it
/// (`MissionRuntime::player_shot_source`), for [`crate::light_pick`]. A
/// shot's from a remade barrel where its head is drawn (`drawn`).
#[must_use]
pub fn lights<'a>(
    shots: impl Iterator<Item = (usize, &'a Projectile)>,
    colours: [[u8; 3]; 3],
    near: [f32; 3],
    falloff: bool,
    own: u32,
    drawn: DrawnShift<'_>,
) -> Vec<Tagged> {
    let mut lights: Vec<(f32, Tagged)> = shots
        .filter_map(|(entry, shot)| {
            let ((reach, strength), colour) = match shot.weapon_type {
                PPC_TYPE => (PPC_LIGHT, PPC_COLOUR),
                GAUSS_TYPE => (SLUG_LIGHT, SLUG_COLOUR),
                kind if missile(kind).is_some() => (EXHAUST_LIGHT, EXHAUST_COLOUR),
                BALLISTIC_TYPE if shot.damage >= 1.5 => (TRACER_LIGHT, TRACER_COLOUR),
                BALLISTIC_TYPE => return None,
                FLAMER_TYPE if shot.carries_light => (JET_LIGHT, EXHAUST_COLOUR),
                FLAMER_TYPE => return None,
                kind => (
                    (LIGHT_REACH, LIGHT_STRENGTH),
                    colours[laser(kind)?].map(|c| f32::from(c) / 255.0),
                ),
            };
            let p = drawn_head(entry, shot, drawn);
            let d = (p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2) + (p[2] - near[2]).powi(2);
            Some((
                d,
                Tagged {
                    light: PointLight {
                        position: Vec3::new(p[0], p[1], p[2]),
                        radius: reach,
                        colour: colour.map(|c| c * strength),
                        falloff,
                    },
                    own: shot.source == own,
                    beam: beam(shot.weapon_type),
                },
            ))
        })
        .collect();
    lights.sort_by(|a, b| a.0.total_cmp(&b.0));
    lights.into_iter().map(|(_, light)| light).collect()
}

/// **The missiles' smoke trails** (the owner's missiles: "a smoke trail
/// behind each missile"): each missile's path, sampled as the simulation
/// steps, kept until its last puff has thinned away after it is gone; and
/// the autocannons' muzzle sparks, each burst where and when its round left
/// the barrel.
#[derive(Debug, Default)]
pub struct Trails {
    paths: Vec<Path>,
    /// The rounds seen leaving (their slot and firing tick), and when.
    fired: Vec<((usize, i32), i32)>,
    /// Each burst: the muzzle, the round's way, when, and its width.
    sparks: Vec<([f32; 3], [f32; 3], i32, f32)>,
}

/// One missile's path: which shot (its slot and the tick it was fired),
/// its smoke's sizes, and its points with the ticks they were passed.
#[derive(Debug)]
struct Path {
    shot: (usize, i32),
    smoke: [f32; 2],
    points: Vec<([f32; 3], i32)>,
    live: bool,
}

impl Trails {
    /// **One step**: each missile in flight adds where it is, every
    /// [`TRAIL_STEP`] ticks; points older than [`TRAIL_SECONDS`] go, and a
    /// path with none left and no missile is let go. A missile's path and a
    /// round's sparks start at the barrel its shot is drawn from (`drawn`).
    pub fn step(
        &mut self,
        runtime: &MissionRuntime,
        rear: &dyn Fn(usize) -> Option<f32>,
        drawn: DrawnShift<'_>,
    ) {
        let tick = runtime.tick;
        for path in &mut self.paths {
            path.live = false;
        }
        for (slot, shot) in runtime.projectiles.live_entries() {
            let Some(sizes) = missile(shot.weapon_type) else {
                continue;
            };
            let [_, _, _, new, spread] = sizes;
            let tail = nozzle(sizes, rear(slot));
            let key = (slot, tick - shot.elapsed_ticks);
            let way = way(shot);
            let p = drawn_head(slot, shot, drawn);
            let at = std::array::from_fn(|i| p[i] - way[i] * tail);
            match self.paths.iter_mut().find(|path| path.shot == key) {
                Some(path) => {
                    path.live = true;
                    if path
                        .points
                        .last()
                        .is_none_or(|(_, t)| tick - t >= TRAIL_STEP)
                    {
                        path.points.push((at, tick));
                    }
                }
                None => self.paths.push(Path {
                    shot: key,
                    smoke: [new, spread],
                    points: vec![(at, tick)],
                    live: true,
                }),
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        let oldest = tick - (TRAIL_SECONDS * crate::scene::TICKS_PER_SECOND) as i32;
        for path in &mut self.paths {
            path.points.retain(|(_, t)| *t >= oldest);
        }
        self.paths
            .retain(|path| path.live || !path.points.is_empty());
        // An autocannon's round just fired throws sparks now and then.
        for (slot, shot) in runtime.projectiles.live_entries() {
            if shot.weapon_type != BALLISTIC_TYPE || shot.damage < 1.5 || shot.elapsed_ticks > 2 {
                continue;
            }
            let key = (slot, tick - shot.elapsed_ticks);
            if self.fired.iter().any(|(seen, _)| *seen == key) {
                continue;
            }
            self.fired.push((key, tick));
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let draw = crate::dressing::splinters::unit(key.0 as u32, key.1 as u32, 0x5A);
            if !muzzle_always() && draw >= MUZZLE_SHARE.0 + MUZZLE_SHARE.1 * f64::from(shot.damage)
            {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let back = shot.elapsed_ticks as f32;
            let v = shot.velocity;
            let p = shot.position;
            let muzzle = [p.x - v.x * back, p.y - v.y * back, p.z - v.z * back];
            self.sparks.push((
                moved_by(muzzle, drawn(slot, shot), 0.0),
                way(shot),
                key.1,
                MUZZLE_WIDTH.0 + MUZZLE_WIDTH.1 * shot.damage,
            ));
        }
        #[allow(clippy::cast_possible_truncation)]
        let gone = tick - (MUZZLE_SECONDS * crate::scene::TICKS_PER_SECOND) as i32;
        self.fired.retain(|(_, seen)| *seen >= gone);
        self.sparks.retain(|(_, _, fired, _)| *fired >= gone);
    }

    /// **The puffs** at `tick` about `eye`, laid along each path between
    /// its points, each its own size's [`TRAIL_SPACING`] from the last:
    /// small and thick at the nozzle, spread and thinning behind it.
    #[must_use]
    pub fn plumes(&self, tick: i32, eye: [f64; 3]) -> Vec<Plume> {
        let mut puffs = Vec::new();
        #[allow(clippy::cast_sign_loss)]
        for &(at, way, fired, width) in &self.sparks {
            let (bearing, climb) = crate::debris::bearing_climb(way.map(f64::from));
            puffs.push(Plume {
                base: std::array::from_fn(|i| (f64::from(at[i]) - eye[i]) as f32),
                width,
                height: -MUZZLE_CONE,
                kind: PlumeKind::Gauss {
                    bearing,
                    climb,
                    again: 0,
                },
                seed: fired as u32,
            });
        }
        for (n, path) in self.paths.iter().enumerate() {
            for pair in path.points.windows(2) {
                let ((a, ta), (b, tb)) = (pair[0], pair[1]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let mut along = 0.0;
                while along < length {
                    let u = along / length;
                    #[allow(clippy::cast_precision_loss)]
                    let passed = ta as f32 + (tb - ta) as f32 * u;
                    #[allow(clippy::cast_precision_loss)]
                    let age = (tick as f32 - passed) / crate::scene::TICKS_PER_SECOND;
                    let s = (age / TRAIL_SECONDS).clamp(0.0, 1.0);
                    let size = path.smoke[0] + (path.smoke[1] - path.smoke[0]) * s.sqrt();
                    let cover = TRAIL_COVER * (age / 0.05).clamp(0.0, 1.0) * (1.0 - s).powf(1.5);
                    if cover > 0.01 {
                        let at = [
                            f64::from(a[0] + d[0] * u),
                            f64::from(a[1] + d[1] * u + TRAIL_RISE * age),
                            f64::from(a[2] + d[2] * u),
                        ];
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        puffs.push(Plume {
                            base: std::array::from_fn(|i| (at[i] - eye[i]) as f32),
                            width: size,
                            height: cover * 1000.0,
                            kind: PlumeKind::Puff(SMOKE),
                            seed: (n as u32) << 16 ^ passed as u32,
                        });
                    }
                    along += (size * TRAIL_SPACING).max(TRAIL_GAP);
                }
            }
        }
        puffs
    }

    /// The paths held, for the review.
    #[must_use]
    pub fn paths(&self) -> usize {
        self.paths.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracer_grows_with_its_calibre() {
        let sizes: Vec<_> = [1.0, 2.0, 5.0, 10.0, 20.0].map(tracer).to_vec();
        assert!(sizes.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1));
        assert!(drawn(BALLISTIC_TYPE));
    }

    #[test]
    fn a_flamer_s_sheet_is_a_flame_s_colour_unless_the_original_s() {
        assert_eq!(flamer_glow_from(None), Some(FLAMER_GLOW));
        assert_eq!(flamer_glow_from(Some(" ")), Some(FLAMER_GLOW));
        assert_eq!(flamer_glow_from(Some("Original")), None);
        assert_eq!(flamer_glow_from(Some("200, 90,10")), Some([200, 90, 10]));
        assert_eq!(flamer_glow_from(Some("200,90")), Some(FLAMER_GLOW));
        // The flame's colour is warm: red over green over blue, nothing
        // like the original's default (no red, a quarter green and blue).
        let [r, g, b] = FLAMER_GLOW;
        assert!(r > g && g > b);
        assert_eq!(
            mercs_app::projectiles::DEFAULT_GLOW_COLOUR,
            [0x00, 0x40, 0x40]
        );
        assert_eq!(flamer_glow(BALLISTIC_TYPE), None);
    }

    /// A PPC fired along `z` from the origin at 100 a tick, `ticks` in.
    fn ppc(ticks: i32) -> Projectile {
        use mercs_sim::movement::Vector3;
        let at = |z: f32| Vector3 { x: 0.0, y: 0.0, z };
        #[allow(clippy::cast_precision_loss)]
        Projectile {
            position: at(100.0 * ticks as f32),
            velocity: at(100.0),
            acceleration: at(0.0),
            elapsed_ticks: ticks,
            remaining_ticks: 100,
            damage: 10.0,
            heat_payload: 0.0,
            source: 1,
            target: None,
            impact_effect: -1,
            weapon_type: PPC_TYPE,
            streak: false,
            carries_light: true,
            moved: at(0.0),
            trail_ticks: 0,
            trail_start: at(0.0),
            ordnance_camera: false,
            arrived: None,
        }
    }

    /// **A PPC from a drawn barrel is drawn from it** (the owner,
    /// 2026-11-16): fired, its ball at the drawn muzzle; its trail's tail
    /// held there while the trail reaches back to it, the head easing onto
    /// the simulation's shot by [`DRAWN_MUZZLE_EASE`]; once the trail has
    /// let go of the barrel and eased, drawn as the simulation's, without
    /// asking for the shift. The control, a shot with no drawn muzzle, is
    /// drawn from the simulation's origin throughout.
    #[test]
    fn a_shot_from_a_drawn_barrel_leaves_the_barrel_and_joins_its_line() {
        let shift = [-62.7, -2.5, -61.5];
        let from = |_: usize, _: &Projectile| Some(shift);
        let none = |_: usize, _: &Projectile| None;
        let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.01);
        let tail = |(head, width, way): ([f32; 3], f32, [f32; 3])| -> [f32; 3] {
            std::array::from_fn(|i| head[i] - way[i] * width)
        };
        // Fired: the ball at the barrel.
        let fired = ppc(0);
        assert!(close(drawn_head(0, &fired, &from), shift));
        assert!(close(drawn_head(0, &fired, &none), [0.0; 3]));
        // 10 m out: the tail at the barrel, the head part way onto the line.
        let out = ppc(10);
        let bolt = drawn_line(0, &out, reach_of(&out), &from);
        let bore = [shift[0], shift[1], shift[2] - INSIDE];
        assert!(close(tail(bolt), bore));
        let e = eased(1_000.0);
        assert!(e > 0.0 && e < 1.0);
        assert!(close(
            bolt.0,
            [shift[0] * e, shift[1] * e, 1_000.0 + shift[2] * e]
        ));
        assert!(close(
            tail(drawn_line(0, &out, reach_of(&out), &none)),
            [0.0; 3]
        ));
        // 40 m out: the head on the simulation's shot, the tail at the barrel.
        let on = ppc(40);
        let bolt = drawn_line(0, &on, reach_of(&on), &from);
        assert!(close(bolt.0, [0.0, 0.0, 4_000.0]));
        assert!(close(tail(bolt), bore));
        // 200 m out, its 120 m trail let go 80 m ago: the simulation's.
        let far = ppc(200);
        let asked =
            |_: usize, _: &Projectile| -> Option<[f32; 3]> { panic!("asked past the ease") };
        let bolt = drawn_line(0, &far, reach_of(&far), &asked);
        assert_eq!(bolt, drawn_line(0, &far, reach_of(&far), &none));
        assert!(close(tail(bolt), [0.0, 0.0, 20_000.0 - PPC_TRAIL]));
        assert!(close(drawn_head(0, &far, &asked), [0.0, 0.0, 20_000.0]));
    }

    /// **A laser and a tracer leave the barrel too, and nothing of them is
    /// drawn behind it** (the owner, 2026-12-23: "fix up a few of the shot
    /// origin locations"): a beam is 13.2 m long and drawn half behind its
    /// shot, so for its first 6.6 m it reached back through the Mech. The
    /// control, with no drawn muzzle, is the whole beam as it was.
    #[test]
    fn a_laser_and_a_tracer_leave_the_bore_with_nothing_behind_it() {
        let shift = [-62.7, -2.5, -61.5];
        let from = |_: usize, _: &Projectile| Some(shift);
        let none = |_: usize, _: &Projectile| None;
        let bore = [shift[0], shift[1], shift[2] - INSIDE];
        let tail = |(head, width, way): ([f32; 3], f32, [f32; 3])| -> [f32; 3] {
            std::array::from_fn(|i| head[i] - way[i] * width)
        };
        for weapon_type in [0, 1, 2, BALLISTIC_TYPE] {
            for ticks in [0, 2, 4] {
                let shot = Projectile {
                    weapon_type,
                    ..ppc(ticks)
                };
                let back = tail(drawn_line(0, &shot, reach_of(&shot), &from));
                assert!(
                    (0..3).all(|i| (back[i] - bore[i]).abs() < 0.01),
                    "type {weapon_type}, {ticks} ticks: {back:?}"
                );
            }
        }
        let laser = Projectile {
            weapon_type: 1,
            ..ppc(2)
        };
        let (head, length, _) = drawn_line(0, &laser, reach_of(&laser), &none);
        assert_eq!((head[2], length), (200.0 + LENGTH * 0.5, LENGTH));
        // Past its own length it has let go of the barrel: whole again.
        let out = Projectile {
            weapon_type: 1,
            ..ppc(40)
        };
        assert_eq!(drawn_line(0, &out, reach_of(&out), &from).1, LENGTH);
    }

    /// **A PPC's bolt can be seen at its barrel**: its own light fades to
    /// nothing at its tail, so while it is near a beam of its colour starts
    /// in the bore, along it, and is gone by [`LEAVING`]'s last; none for a
    /// shot with no drawn muzzle, or a laser, whose light does not fade.
    #[test]
    fn a_bolt_near_its_barrel_is_bright_at_it() {
        let shift = [-62.7, -2.5, -61.5];
        let from = |_: usize, _: &Projectile| Some(shift);
        let none = |_: usize, _: &Projectile| None;
        let eye = [0.0; 3];
        let near = leaving(0, &ppc(9), eye, &from).expect("a bolt 9 m out");
        assert_eq!(near.kind, PlumeKind::Beam([42, 77, 153]));
        // 9 m and the bore, and what the muzzle lies behind the origin less
        // what the head has eased onto the line.
        let width = 900.0 + INSIDE + 61.5 * (1.0 - eased(900.0));
        assert!((near.width - width).abs() < 1.0, "{}", near.width);
        assert!((near.height - PPC_THICK * LEAVING_THICK).abs() < 1e-3);
        assert!((near.base[2] - near.width + 60.0 + 61.5).abs() < 5.0);
        let going = leaving(0, &ppc(33), eye, &from).expect("a bolt 33 m out");
        assert!((going.width - LEAVING.0 - INSIDE).abs() < 1e-2);
        assert!(going.height < near.height * 0.5, "{}", going.height);
        assert!(leaving(0, &ppc(50), eye, &from).is_none());
        assert!(leaving(0, &ppc(9), eye, &none).is_none());
        let laser = Projectile {
            weapon_type: 1,
            ..ppc(9)
        };
        assert!(leaving(0, &laser, eye, &from).is_none());
    }

    #[test]
    fn only_the_three_lasers_are_beams() {
        assert_eq!(laser(0), Some(0));
        assert_eq!(laser(2), Some(2));
        for other in [3, 5, 6, 7, -1] {
            assert_eq!(laser(other), None, "{other}");
        }
    }
}
