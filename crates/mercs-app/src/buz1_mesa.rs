//! **`buz1scn1`'s mesa, about a hundred metres tall** (wave 5, W12; the
//! owner's Q4 of stage 5 and his words in the session after the research:
//! "making it just a hundred or so meters high", "lets make it both ... I'll
//! own that choice"), and **one surface where two of its top's sheets
//! coincide** (the shimmer, a correction).
//!
//! # What the archive authors
//!
//! `buz1are1` (the only resource of the archive that places the mesa; it is
//! opened by `buz1scn1`'s `buz1wld1` alone) builds the play area as the flat
//! top of a mesa 1,859 m tall standing on the floor plane: five sheets
//! (`TL1CRCLA` to `E`, keys 21 to 25, rotated 301 degrees) whose walls rise
//! from `y = 0` in three bands (a foot of about 69 degrees to 54,000, a wall
//! of about 78 degrees to 133,900, a cliff of about 85 degrees to the rim)
//! to a top at **185,904**, with pits 9.79 m deep in it (4.25 m in the 8-bit
//! archive). Everything of the mission stands on or flies over that top: the
//! runway, the headquarters, the power supply and the guard tower in the
//! same resource; the player's start (186,000); the Aerotechs' launch paths
//! and the DropShip's descent (`buz1are2` to `buz1are8`, 186,000 to
//! 266,000); the four `AIRCRFTQ` groups (class 2, held at the absolute
//! height `MGEO` field 0 gives, 195,000). Both builds draw it as authored
//! (`scratch-coordinator-6/research/stage6-buz1-footings-turrets.md`, 1(a)).
//!
//! # The departure ([`Mesa::Lowered`], both presets, `RULE` version 34)
//!
//! **The top comes down to [`LOWERED_TOP`], 10,000 (100 m), by [`DROP`],
//! 175,904**, and with it everything the mission places: every placement of
//! `buz1are1` on the top ([`ON_TOP`], after `world_repairs`' footings,
//! which the guard reads in the authored frame), every point of the seven
//! path tasks ([`PATHS`]), every navigation marker, every actor and the
//! class 2 craft's held height. **One translation for the whole play**, so
//! every distance between its pieces is the authored one: the AI's arrival
//! at a marker, the sensors' and the radar's ranges, the strafing runs over
//! the runway and a Mech on the top all measure what they measured. What
//! does not move is the floor plane, the plain and its relief, and the
//! sky's re-centred dome.
//!
//! **The walls keep their shape**: each wall vertex is drawn towards the rim
//! above it by [`SCALE`] (its column's anchor, [`reshape`]), its height
//! scaled by the same factor, so every band keeps its slope (the foot, the
//! wall and the cliff: 66 to 88 degrees before and after) and its texture's
//! density, and the foot comes in towards the top (at most 464 m). The pits
//! keep their depth below the top. Scaling the heights alone, in place,
//! would have laid the walls back to 8 to 32 degrees: a hill anyone walks up.
//!
//! # The correction ([`Overlaps::OneSurface`], both presets, drawing only)
//!
//! Four places on the top where two sheets' upward faces lie in one plane,
//! with the same image (`0x5D4A`) under different texel mappings: `TL1CRCLB`
//! over `TL1CRCLD` (4,109 m2), `TL1CRCLA` over `D` (1,888 m2), `A` over `B`
//! (529 m2) and `C` over `D` (504 m2). Both builds' depth buffers are 16-bit
//! and compare `LESSEQUAL`, so a tie resolves by draw order, stably; this
//! project's finer buffer resolves it by rounding, pixel by pixel, which
//! shimmers. [`clip_overlaps`] draws one surface there: the earlier sheet's
//! face is cut down to what the later sheet's face leaves uncovered (the
//! later-drawn face is the one the original's tie shows, if its world list
//! is drawn in placement order: a hypothesis, not read). The collision keeps
//! every triangle it had: only the drawn faces change.
//!
//! # The mends ([`Mesa::Mended`], both presets, `RULE` version 44)
//!
//! The owner's Q9 of stage 7, after flying W12's mesa: "I'm noticing some
//! broken and unclosed geometry along the western side of the mesa, and
//! some of the pits on top of the mesa have flat planes overlapping ramped
//! lips of the pit. can we correct these small anomalies as well? the runway
//! can also be lowered a bit ... just a few centimeters off the ground
//! plane, enough that we don't have any Z-fighting".
//!
//! - **The western wall split from the foot to the rim** was W12's:
//!   `TL1CRCLB`'s and `TL1CRCLC`'s copies of their shared seam lie 1.01
//!   units apart (a unit on `x` and on `z`, in both archives), outside
//!   [`SEAM`], so [`reshape`] drew each in towards its own sheet's rim and
//!   the seam opened 21 m wide. Each copy is now drawn in as before and
//!   the copies within [`MENDED_SEAM`] then set together at their mean.
//! - **The slits in the rim** are the 16-bit archive's: at five notches
//!   where a pit meets the rim (two on the western wall) the walls' notch
//!   corners stand at the 8-bit pits' depth while the 16-bit pits were cut
//!   5.54 m deeper. [`close_notches`] brings the corners to the pits' floor.
//! - **The flat planes over the pits** are the sheets' authoring, in both
//!   archives: one sheet's flat top runs over another's pit, and two sheets
//!   lay their own top over some of their own pits' ramps. [`clip_pits`]
//!   cuts every flat face at the top's height (and the undersides there)
//!   down to what the pits leave, in the drawn faces and the collision
//!   alike, so a pit is one surface to see and to walk down into.
//! - **The runway** comes down to [`RUNWAY_OVER`] over the top and its lines
//!   to [`LINES_OVER`] over the strips ([`RUNWAY`]).
//!
//! A recording made at version 34 to 43 replays on W12's [`Mesa::Lowered`],
//! and `MERCS_BUZ1_MESA=w12` is the control.

use mercs_maths::Maths;
use std::collections::HashMap;

use mercs_assets::mesh::{MeshFace, MeshVertex};
use mercs_assets::scene::{AssembledScene, SCENE_BASIS};
use mercs_formats::bwd_scene::{PlacementSpace, SceneResolution};

use crate::world_repairs::Settled;

/// The resource that places the mesa, as a closure names it.
pub const RESOURCE: &str = "buz1are1";
/// The top as authored, raw world units.
pub const AUTHORED_TOP: i32 = 185_904;
/// The top lowered: 100 m, the owner's "a hundred or so meters".
pub const LOWERED_TOP: i32 = 10_000;
/// How far everything of the play comes down.
pub const DROP: i32 = AUTHORED_TOP - LOWERED_TOP;
/// The walls' factor: heights and the walls' run out from the rim.
pub const SCALE: f64 = LOWERED_TOP as f64 / AUTHORED_TOP as f64;
/// Every vertex at or above this is the top's (its pits' floors at 184,925
/// in the 16-bit archive, 185,479 in the 8-bit) and comes down by [`DROP`];
/// every vertex below it is a wall's (its bands' rings at 0, 54,000 and
/// 133,900) and is reshaped.
pub const TOP_REGION: f32 = 180_000.0;
/// The lowest height an actor is placed at on `buz1scn1`, the `AIRCRFTQ`
/// groups' markers: an actor at or above it at install is one the archive
/// placed, not yet lowered.
const LOWEST_PLACED: f32 = 39_999.0;

/// **`buz1scn1`'s nine navigation markers** as the runtime holds them
/// (`z` negated from the authored), their fingerprints: the player's start
/// `BUZ1ST01`; the four `AIRCRFTQ` groups' `BUZ1ST11` to `ST41`, where each
/// group is placed and where three of them are sent direct for 20, 40 and
/// 60 s (`0x400`, `GoDirect`) before they attack; `Nav Alpha`, which no
/// objective names (the nav readout's and the target card's alone); the
/// goals' placeholders `BUZ1GOU1` and `GOU2`; `BUZ1LVE1` at the origin.
/// Every one comes down by [`DROP`]: one translation for the play keeps
/// each where it serves as authored (a group's spawn 1,547 m under the
/// height its first update holds it at, as before; `Nav Alpha` 1,548 m under
/// the top, as before), and every distance a rule reads between them, the
/// actors and the top is the authored one.
pub const MARKERS: [[i32; 3]; 9] = [
    [-11_800, 186_000, -28_700],
    [178_500, 40_000, -40_600],
    [39_200, 40_000, -184_200],
    [116_700, 40_000, 174_700],
    [-95_600, 40_000, 194_000],
    [11_900, 31_100, -15_000],
    [-40_000, -40_000, 40_000],
    [-40_000, -40_000, 40_000],
    [0, 0, 0],
];
/// `MGEO` field 0 of the class 2 craft on `buz1scn1`, `AIRCRFTQ`'s.
pub const CLASS_2_HEIGHT: f32 = 195_000.0;

/// **Where `buz1scn1`'s mesa stands** (`Rules::buz1_mesa`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mesa {
    /// As both original builds draw it: 1,859 m tall. Every recording made
    /// before `RULE` version 34, and `MERCS_BUZ1_MESA=authored`.
    Authored,
    /// 100 m tall, the play lowered with its top: the owner's departure, in
    /// both presets, as W12 built it. Every recording made at `RULE`
    /// version 34 to 43, and `MERCS_BUZ1_MESA=w12`.
    Lowered,
    /// **Lowered and mended** (wave 5, W14; the owner's Q9 of stage 7, "some
    /// broken and unclosed geometry along the western side of the mesa ...
    /// some of the pits on top of the mesa have flat planes overlapping
    /// ramped lips of the pit ... the runway can also be lowered a bit"):
    /// [`Mesa::Lowered`] with its walls closed (the five sheets' seams
    /// merged within [`MENDED_SEAM`], the 16-bit archive's pit notches
    /// closed by [`close_notches`]), its pits drawn and stood in as one
    /// surface ([`clip_pits`]) and its runway [`RUNWAY_OVER`] over the top.
    /// Both presets, `RULE` version 44 (a placeholder).
    #[default]
    Mended,
}

impl Mesa {
    /// Whether the play comes down with the top ([`Mesa::Lowered`] or
    /// [`Mesa::Mended`]).
    #[must_use]
    pub const fn lowers(self) -> bool {
        !matches!(self, Self::Authored)
    }

    /// Whether W14's mends are made ([`Mesa::Mended`]).
    #[must_use]
    pub const fn mends(self) -> bool {
        matches!(self, Self::Mended)
    }
}

/// **What the top draws where two sheets' faces coincide** (drawing only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlaps {
    /// Both faces, as authored: they fight in this project's depth buffer.
    /// `MERCS_BUZ1_OVERLAPS=authored`, the control.
    Authored,
    /// One surface: the later sheet's face, the earlier one's cut round it.
    #[default]
    OneSurface,
}

/// One placement of [`RESOURCE`] as the archive authors it: its fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// The authored instance key.
    pub key: i16,
    /// The `POLY` name of its geometry.
    pub poly: &'static str,
    /// Its translation in the resource's one block (at the compiled default
    /// transform), raw world units.
    pub translation: [i32; 3],
}

const fn placed(key: i16, poly: &'static str, translation: [i32; 3]) -> Placed {
    Placed {
        key,
        poly,
        translation,
    }
}

/// **The mesa's five sheets**, in placement order (the order [`clip_overlaps`]
/// takes for the draw order). Each rotated 301 degrees about `y`.
pub const SHEETS: [Placed; 5] = [
    placed(21, "TL1CRCLE", [-52_510, 0, -7_799]),
    placed(22, "TL1CRCLA", [-12_999, 0, 96_790]),
    placed(23, "TL1CRCLB", [81_290, 0, 40_136]),
    placed(24, "TL1CRCLC", [24_635, 0, -54_153]),
    placed(25, "TL1CRCLD", [-2_772, 0, -2_686]),
];

/// The sheets' rotation, `16.16` degrees: 301 about `y`.
const SHEET_ROTATION: [i32; 3] = [0, 301 << 16, 0];

/// **Every placement of [`RESOURCE`] on the top** that is not hung from
/// another (those follow their parent: the two wrecks, the guard tower's
/// roof and its two wrecks): the headquarters `S_BAPBSE` and its stub, the
/// runway's three strips and two lines, the power supply `S_BNUCBE` and its
/// stub, the guard tower's two stubs, body and four legs.
pub const ON_TOP: [Placed; 16] = [
    placed(0, "SA1APBSE", [-34_708, 186_103, 7_855]),
    placed(1, "S_BAPBSE", [-34_708, 186_103, 7_855]),
    placed(2, "TL1STRPR", [328, 185_996, -4_853]),
    placed(3, "TL1STRPS", [-39_672, 185_996, -4_853]),
    placed(4, "TL1STRPQ", [-24_672, 185_996, -4_853]),
    placed(6, "TL1LINEB", [9_328, 185_996, -4_853]),
    placed(7, "TL1LINEC", [-44_672, 185_996, -4_853]),
    placed(8, "SA1NUCBE", [20_177, 186_103, -4_539]),
    placed(10, "S_BNUCBE", [20_177, 186_103, -4_539]),
    placed(11, "SA1GRDRF", [9_676, 185_699, 1_975]),
    placed(12, "SA1GRDHS", [9_376, 185_699, 2_075]),
    placed(13, "S_1GRDHS", [9_376, 185_699, 2_075]),
    placed(15, "S_1GRLGC", [9_376, 185_699, 1_975]),
    placed(16, "S_1GRLGB", [9_376, 185_699, 1_975]),
    placed(17, "S_1GRLGD", [9_376, 185_699, 1_975]),
    placed(18, "S_1GRLGA", [9_376, 185_699, 1_975]),
];

/// **The path tasks that fly over the top**: each resource's one task and
/// its point count (the six Aerotechs' launches, 186,000 to 206,000, and
/// the DropShip's descent, 188,000 to 266,000).
pub const PATHS: [(&str, usize); 7] = [
    ("BUZ1ARE2", 5),
    ("BUZ1ARE3", 6),
    ("BUZ1ARE4", 6),
    ("BUZ1ARE5", 6),
    ("BUZ1ARE6", 6),
    ("BUZ1ARE7", 6),
    ("BUZ1ARE8", 3),
];

/// The lowest point any of [`PATHS`] authors.
const PATH_FLOOR: f32 = 186_000.0;

/// **How far the runway's strips lie over the top** with [`Mesa::Mended`],
/// world units (3 cm; authored 92, 0.92 m): the owner's "just a few
/// centimeters off the ground plane, enough that we don't have any
/// Z-fighting". The world's depth is `f32` over a projection from 100 to
/// 4,000,000 units (desktop and headset alike), so two surfaces `h` apart
/// seen from an eye `e` over them at a distance `r` differ in depth by
/// about `h r / e` while the buffer resolves about `1.2e-7 r^2 / 100`
/// there: they separate while `h > 1.2e-9 r e`, 0.3 units for an eye 20 m
/// up at 1.2 km (the top's whole width). 3 units is ten times that.
pub const RUNWAY_OVER: i32 = 3;
/// How far the runway's two lines (`TL1LINEB`, `TL1LINEC`, the '07' marks)
/// lie over the strips with [`Mesa::Mended`] (3 cm; authored 32).
pub const LINES_OVER: i32 = 3;
/// The strips' faces as authored over the top, and the lines' over the
/// strips (the lines' models stand 32 over their placements).
const STRIPS_AUTHORED: i32 = 92;
const LINES_AUTHORED: i32 = 32;
/// **The runway's placements and how much further each comes down** with
/// [`Mesa::Mended`]: the three strips (`TL1STRPR`, `S`, `Q`, keys 2 to 4)
/// to [`RUNWAY_OVER`] over the top, the two lines (keys 6 and 7) to
/// [`LINES_OVER`] over the strips.
pub const RUNWAY: [(i16, i32); 5] = [
    (2, STRIPS_AUTHORED - RUNWAY_OVER),
    (3, STRIPS_AUTHORED - RUNWAY_OVER),
    (4, STRIPS_AUTHORED - RUNWAY_OVER),
    (
        6,
        STRIPS_AUTHORED + LINES_AUTHORED - RUNWAY_OVER - LINES_OVER,
    ),
    (
        7,
        STRIPS_AUTHORED + LINES_AUTHORED - RUNWAY_OVER - LINES_OVER,
    ),
];

/// **How near two sheets' copies of one seam vertex are gathered** with
/// [`Mesa::Mended`], world units on each axis. W12's [`SEAM`] (half a unit)
/// left `TL1CRCLB`'s and `TL1CRCLC`'s copies of their shared seam apart
/// (a unit on `x` and on `z`: 1.01 units in both archives), so each was
/// drawn in towards its own sheet's rim and the western wall split along
/// the seam, 21 m wide from the foot to the rim. Every cross-sheet copy
/// lies within 1.01 units of its twin and no two distinct vertices of the
/// mesa lie within 42 units of each other, in either archive.
pub const MENDED_SEAM: f64 = 2.0;

/// **The 16-bit archive's pit notches** ([`close_notches`]): where a pit
/// meets the rim, the outer walls' notch corners stand at the 8-bit
/// archive's pit depth, `OLD_PIT` (4.25 m under the top), while the
/// 16-bit archive's pits were cut down to `PIT` (9.79 m) beside them,
/// leaving a slit 5.54 m tall between the wall's notch and the pit's floor
/// at five notches (two on the western wall, `TL1CRCLB` and `C`). The 8-bit
/// archive's walls and pits meet at `OLD_PIT`.
pub const OLD_PIT: f32 = 185_479.0;
pub const PIT: f32 = 184_925.0;

/// How far under the top a face must reach to be a pit's ([`clip_pits`]):
/// half a metre.
const PIT_LEAST: f32 = 50.0;
/// How far under the top a pit's face may reach ([`clip_pits`]): 10 m, the
/// 16-bit pits' 9.79 m and no more, so the walls' top band (on the lowered
/// mesa 28 m tall, its faces leaning out at about 85 degrees) is no pit's.
const PIT_DEEPEST: f32 = 1_000.0;

/// **What the lowering did to one world**, for the load log, the statics'
/// positions at install and the tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    /// The mesa was lowered (its fingerprint matched and the rule says so).
    pub lowered: bool,
    /// The placements of [`ON_TOP`] that came down and everything hung from
    /// them, by how far their origins moved.
    pub moved: Vec<Settled>,
    /// The wall vertices reshaped and the top vertices lowered.
    pub walls: usize,
    pub top: usize,
    /// The path tasks lowered, by resource.
    pub paths: Vec<String>,
    /// The faces [`clip_overlaps`] cut, the pieces drawn in their place and
    /// the area they no longer draw, square metres.
    pub clipped: usize,
    pub pieces: usize,
    pub hidden_m2: f64,
    /// The lowered world was mended ([`Mesa::Mended`], [`shape`]).
    pub mended: bool,
    /// [`Mesa::Mended`]'s: the wall vertices [`close_notches`] brought down
    /// to the pits' floors, the drawn faces and the collision triangles
    /// [`clip_pits`] cut, the pieces drawn and stood on in their place, and
    /// the area of flat top no longer laid over a pit, square metres.
    pub notches: usize,
    pub pit_faces: usize,
    pub pit_triangles: usize,
    pub pit_pieces: usize,
    pub pit_m2: f64,
}

/// The placement of `entry` in `resolved`, if it stands in the resource's
/// one block at the compiled default transform with its authored model and
/// translation.
fn find<'p>(
    resolved: &SceneResolution,
    entry: &Placed,
    poly: &impl Fn(i16) -> Option<&'p str>,
) -> Option<usize> {
    let (index, placement) = resolved
        .placements
        .iter()
        .enumerate()
        .find(|(_, p)| p.record.authored_instance_key == entry.key)?;
    let scoped = match placement.space {
        PlacementSpace::Block { block } => {
            let transform = resolved.blocks.get(block)?.transform;
            transform.translation == [0; 3]
                && transform.rotation == [0; 3]
                && transform.build_scale == [1; 3]
        }
        PlacementSpace::Unattached => true,
        PlacementSpace::ParentInstance { .. } => false,
    };
    (scoped
        && placement.record.translation == entry.translation
        && poly(placement.record.geometry_id).is_some_and(|n| n.eq_ignore_ascii_case(entry.poly)))
    .then_some(index)
}

/// The five sheets' placements in `resolved` (the resource `resource`), in
/// [`SHEETS`]' order, when every one carries its authored fingerprint; else
/// `None`, and nothing of the mesa is touched.
#[must_use]
pub fn sheets<'p>(
    resolved: &SceneResolution,
    resource: &str,
    poly: impl Fn(i16) -> Option<&'p str>,
) -> Option<[usize; 5]> {
    if !resource.eq_ignore_ascii_case(RESOURCE) {
        return None;
    }
    let mut found = [0usize; 5];
    for (slot, entry) in SHEETS.iter().enumerate() {
        let index = find(resolved, entry, &poly)?;
        if resolved.placements[index].record.rotation != SHEET_ROTATION
            || resolved.placements[index].record.build_scale != [1; 3]
        {
            return None;
        }
        found[slot] = index;
    }
    Some(found)
}

/// **`current` with every placement of [`ON_TOP`] lowered by [`DROP`]**,
/// and every placement that moved (by its total shift from `authored`),
/// when `mesa` lowers and `authored` (the resource as the archive authors
/// it, before `world_repairs`' footings) carries the mesa's fingerprint.
/// `current` is the resource after the footings, the same placements in
/// the same order: a settled structure is found by its authored numbers and
/// comes down from where its footing put it, so the two compose.
#[must_use]
pub fn lowered<'p>(
    authored: &SceneResolution,
    current: &SceneResolution,
    resource: &str,
    mesa: Mesa,
    poly: impl Fn(i16) -> Option<&'p str>,
) -> Option<(SceneResolution, Vec<Settled>)> {
    if !mesa.lowers() || authored.placements.len() != current.placements.len() {
        return None;
    }
    sheets(authored, resource, &poly)?;
    let mut patched = current.clone();
    for entry in &ON_TOP {
        if let Some(index) = find(authored, entry, &poly) {
            let sink = if mesa.mends() {
                RUNWAY
                    .iter()
                    .find(|(key, _)| *key == entry.key)
                    .map_or(0, |(_, sink)| *sink)
            } else {
                0
            };
            patched.placements[index].record.translation[1] -= DROP + sink;
        }
    }
    let before = mercs_assets::scene::placement_origins(authored, SCENE_BASIS);
    let after = mercs_assets::scene::placement_origins(&patched, SCENE_BASIS);
    let moved = authored
        .placements
        .iter()
        .enumerate()
        .filter(|(_, p)| p.record.geometry_id > 0)
        .filter_map(|(index, placement)| {
            let (Some(Some(a)), Some(Some(b))) = (before.get(index), after.get(index)) else {
                return None;
            };
            (a != b).then(|| Settled {
                resource: resource.to_ascii_uppercase(),
                key: placement.record.authored_instance_key,
                poly: poly(placement.record.geometry_id).unwrap_or("?").to_owned(),
                shift: [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            })
        })
        .collect();
    Some((patched, moved))
}

/// A vertex position's cell, a world unit on a side: the copies the five
/// sheets each carry along their seams fall within [`SEAM`] of each other,
/// so a copy is looked for in its cell and the cells beside it.
fn node_cell(p: [f64; 3]) -> (i64, i64, i64) {
    let k = |c: f64| c.floor() as i64;
    (k(p[0]), k(p[1]), k(p[2]))
}

/// How near two sheets' copies of one seam vertex lie, world units: their
/// placements' rotations round differently, by thousandths of a unit, and
/// no two distinct vertices of the mesa lie within a unit of each other.
const SEAM: f64 = 0.5;

/// **The mesa's walls drawn in towards the rim, its top lowered**
/// ([`Mesa::Lowered`]): over the five sheets' instances at once, so a
/// vertex the sheets share along a seam moves as one.
///
/// A vertex at or above [`TOP_REGION`] comes down by [`DROP`]. A wall
/// vertex keeps its place in its column: its **anchor** is the rim above it,
/// the mean of the anchors of the vertices it shares an edge with one ring
/// up (a rim vertex is its own), and it is drawn towards that anchor by
/// [`SCALE`], its height scaled the same, so `y = 0` stays `0` and a band's
/// slope is kept. Its texel pair is scaled the same way about the anchor's
/// (the mean of its upper neighbours' in its own sheet), so the walls keep
/// their texture's density. A vertex with no neighbour above it (two, where
/// one sheet's wall ends against another's) takes the anchor of the nearest
/// vertex of its ring that has one. Returns the wall and top vertices moved.
///
/// **`close`** ([`Mesa::Mended`]): the copies of one vertex the sheets carry
/// along a seam (within [`MENDED_SEAM`] of each other as authored, which
/// [`SEAM`] does not merge where they lie a unit apart on two axes) are
/// each drawn in as above and then set together at the mean of where they
/// came to, so the seam closes and the faces either side share the change.
pub fn reshape(assembled: &mut AssembledScene, sheets: &[usize; 5], close: bool) -> (usize, usize) {
    let seam = SEAM;
    let reach = 1i64;
    let members: Vec<usize> = assembled
        .instances
        .iter()
        .enumerate()
        .filter(|(_, i)| sheets.contains(&i.placement))
        .map(|(index, _)| index)
        .collect();
    // The nodes: positions, merged across the sheets.
    let mut cells: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let mut vertex_node: Vec<Vec<usize>> = Vec::new();
    for &m in &members {
        let instance = &assembled.instances[m];
        let mut map = Vec::with_capacity(instance.vertices.len());
        for v in &instance.vertices {
            let p = [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
            let (cx, cy, cz) = node_cell(p);
            let mut found = None;
            'search: for dx in -reach..=reach {
                for dy in -reach..=reach {
                    for dz in -reach..=reach {
                        for &n in cells
                            .get(&(cx + dx, cy + dy, cz + dz))
                            .into_iter()
                            .flatten()
                        {
                            let q = nodes[n];
                            if (0..3).all(|a| (q[a] - p[a]).abs() <= seam) {
                                found = Some(n);
                                break 'search;
                            }
                        }
                    }
                }
            }
            let node = found.unwrap_or_else(|| {
                nodes.push(p);
                cells.entry((cx, cy, cz)).or_default().push(nodes.len() - 1);
                nodes.len() - 1
            });
            map.push(node);
        }
        vertex_node.push(map);
    }
    // Who shares an edge with whom, by node, over every drawn face.
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (slot, &m) in members.iter().enumerate() {
        for face in &assembled.instances[m].faces {
            let live = face.live_indices();
            for k in 0..live.len() {
                let (Some(&a), Some(&b)) = (
                    vertex_node[slot].get(live[k] as usize),
                    vertex_node[slot].get(live[(k + 1) % live.len()] as usize),
                ) else {
                    continue;
                };
                if nodes[b][1] > nodes[a][1] + 1.0 {
                    up[a].push(b);
                } else if nodes[a][1] > nodes[b][1] + 1.0 {
                    up[b].push(a);
                }
            }
        }
    }
    for list in &mut up {
        list.sort_unstable();
        list.dedup();
    }
    let top = |n: usize| nodes[n][1] >= f64::from(TOP_REGION);
    // Anchors, ring by ring from the top down.
    let mut anchor: Vec<Option<[f64; 2]>> = nodes
        .iter()
        .map(|p| (p[1] >= f64::from(TOP_REGION)).then_some([p[0], p[2]]))
        .collect();
    let mut rings: Vec<i64> = (0..nodes.len())
        .filter(|&n| !top(n))
        .map(|n| nodes[n][1].round() as i64)
        .collect();
    rings.sort_unstable_by(|a, b| b.cmp(a));
    rings.dedup();
    for ring in rings {
        let in_ring: Vec<usize> = (0..nodes.len())
            .filter(|&n| !top(n) && nodes[n][1].round() as i64 == ring)
            .collect();
        for &n in &in_ring {
            let above: Vec<[f64; 2]> = up[n].iter().filter_map(|&j| anchor[j]).collect();
            if !above.is_empty() {
                let count = above.len() as f64;
                anchor[n] = Some([
                    above.iter().map(|a| a[0]).sum::<f64>() / count,
                    above.iter().map(|a| a[1]).sum::<f64>() / count,
                ]);
            }
        }
        for &n in &in_ring {
            if anchor[n].is_some() {
                continue;
            }
            let nearest = in_ring
                .iter()
                .filter(|&&m| m != n && !up[m].is_empty())
                .filter_map(|&m| {
                    let a = anchor[m]?;
                    let d = (nodes[m][0] - nodes[n][0]).hypotenuse(nodes[m][2] - nodes[n][2]);
                    Some((d, a))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            anchor[n] = Some(nearest.map_or([nodes[n][0], nodes[n][2]], |(_, a)| a));
        }
    }
    // The texel anchors, per sheet: a vertex's own pair at the top, else
    // the mean of its upper neighbours' anchors in its own instance.
    let mut walls = 0usize;
    let mut tops = 0usize;
    for (slot, &m) in members.iter().enumerate() {
        let instance = &mut assembled.instances[m];
        let count = instance.vertices.len();
        let mut up_local: Vec<Vec<usize>> = vec![Vec::new(); count];
        for face in &instance.faces {
            let live = face.live_indices();
            for k in 0..live.len() {
                let (a, b) = (live[k] as usize, live[(k + 1) % live.len()] as usize);
                if a >= count || b >= count {
                    continue;
                }
                let (ya, yb) = (instance.vertices[a].y, instance.vertices[b].y);
                if yb > ya + 1.0 {
                    up_local[a].push(b);
                } else if ya > yb + 1.0 {
                    up_local[b].push(a);
                }
            }
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| instance.vertices[b].y.total_cmp(&instance.vertices[a].y));
        let mut texel_anchor: Vec<Option<[f64; 2]>> = vec![None; count];
        for &v in &order {
            let vertex = instance.vertices[v];
            if vertex.y >= TOP_REGION {
                texel_anchor[v] = Some([f64::from(vertex.texel_u), f64::from(vertex.texel_v)]);
                continue;
            }
            let above: Vec<[f64; 2]> = up_local[v]
                .iter()
                .filter_map(|&j| texel_anchor[j])
                .collect();
            texel_anchor[v] = Some(if above.is_empty() {
                [f64::from(vertex.texel_u), f64::from(vertex.texel_v)]
            } else {
                let n = above.len() as f64;
                [
                    above.iter().map(|a| a[0]).sum::<f64>() / n,
                    above.iter().map(|a| a[1]).sum::<f64>() / n,
                ]
            });
        }
        for (v, vertex) in instance.vertices.iter_mut().enumerate() {
            let node = vertex_node[slot][v];
            if vertex.y >= TOP_REGION {
                vertex.y = (f64::from(vertex.y) - f64::from(DROP)) as f32;
                tops += 1;
                continue;
            }
            let [ax, az] = anchor[node].unwrap_or([nodes[node][0], nodes[node][2]]);
            let p = nodes[node];
            vertex.x = (ax + SCALE * (p[0] - ax)) as f32;
            vertex.z = (az + SCALE * (p[2] - az)) as f32;
            vertex.y = (SCALE * p[1]) as f32;
            if let Some([tu, tv]) = texel_anchor[v] {
                let scaled = |t: i16, anchor: f64| -> i16 {
                    (anchor + SCALE * (f64::from(t) - anchor))
                        .round()
                        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
                };
                vertex.texel_u = scaled(vertex.texel_u, tu);
                vertex.texel_v = scaled(vertex.texel_v, tv);
            }
            walls += 1;
        }
    }
    if close {
        close_seams(assembled, &members, &vertex_node, &nodes);
    }
    (walls, tops)
}

/// [`reshape`]'s `close`: the nodes (as authored) within [`MENDED_SEAM`] of
/// each other on every axis gathered, and every vertex of a gathering set
/// at the mean of where its vertices came to.
fn close_seams(
    assembled: &mut AssembledScene,
    members: &[usize],
    vertex_node: &[Vec<usize>],
    nodes: &[[f64; 3]],
) {
    // The gatherings: each node's lowest-numbered node within reach.
    let mut group: Vec<usize> = (0..nodes.len()).collect();
    for a in 0..nodes.len() {
        for b in a + 1..nodes.len() {
            if (0..3).all(|k| (nodes[a][k] - nodes[b][k]).abs() <= MENDED_SEAM) {
                let (ga, gb) = (group[a], group[b]);
                let low = ga.min(gb);
                for g in &mut group {
                    if *g == ga || *g == gb {
                        *g = low;
                    }
                }
            }
        }
    }
    let mut sums: HashMap<usize, ([f64; 3], f64)> = HashMap::new();
    let mut nodes_in: HashMap<usize, Vec<usize>> = HashMap::new();
    for (n, &g) in group.iter().enumerate() {
        nodes_in.entry(g).or_default().push(n);
    }
    for (slot, &m) in members.iter().enumerate() {
        for (v, vertex) in assembled.instances[m].vertices.iter().enumerate() {
            let Some(&node) = vertex_node[slot].get(v) else {
                continue;
            };
            let g = group[node];
            if nodes_in[&g].len() < 2 {
                continue;
            }
            let entry = sums.entry(g).or_insert(([0.0; 3], 0.0));
            entry.0[0] += f64::from(vertex.x);
            entry.0[1] += f64::from(vertex.y);
            entry.0[2] += f64::from(vertex.z);
            entry.1 += 1.0;
        }
    }
    for (slot, &m) in members.iter().enumerate() {
        for (v, vertex) in assembled.instances[m].vertices.iter_mut().enumerate() {
            let Some(&node) = vertex_node[slot].get(v) else {
                continue;
            };
            if let Some((sum, count)) = sums.get(&group[node]) {
                vertex.x = (sum[0] / count) as f32;
                vertex.y = (sum[1] / count) as f32;
                vertex.z = (sum[2] / count) as f32;
            }
        }
    }
}

/// The sign of a face's normal `y` (from its normal corners) that faces up
/// in the scene's frame: `SCENE_BASIS` negates `z`, which turns the
/// authored winding over, so the top's upward faces (normal `y` -1 as
/// authored, the research's dump) read +1 here.
pub(crate) const UP: f64 = 1.0;

/// Twice the signed area of a polygon in `(x, z)`.
pub(crate) fn area2(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum()
}

/// `polygon` (counter-clockwise in `(x, z)`, by [`area2`]) kept on the left
/// of the line `a`-`b` (`left`), or on its right.
fn clip_line(polygon: &[[f64; 2]], a: [f64; 2], b: [f64; 2], left: bool) -> Vec<[f64; 2]> {
    let side = |p: [f64; 2]| {
        let s = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if left { s } else { -s }
    };
    let mut out = Vec::with_capacity(polygon.len() + 2);
    let n = polygon.len();
    for i in 0..n {
        let (p, q) = (polygon[i], polygon[(i + 1) % n]);
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            let t = sp / (sp - sq);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

/// The parts of convex `polygon` outside convex `cut` (both counter-clockwise),
/// as convex pieces.
fn subtract(polygon: &[[f64; 2]], cut: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let mut pieces = Vec::new();
    let mut rest = polygon.to_vec();
    for i in 0..cut.len() {
        if rest.len() < 3 {
            break;
        }
        let (a, b) = (cut[i], cut[(i + 1) % cut.len()]);
        let outside = clip_line(&rest, a, b, false);
        if outside.len() >= 3 && area2(&outside).abs() > 1.0 {
            pieces.push(outside);
        }
        rest = clip_line(&rest, a, b, true);
    }
    pieces
}

/// The overlap of two convex counter-clockwise polygons' area, twice.
pub(crate) fn overlap2(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let mut rest = a.to_vec();
    for i in 0..b.len() {
        if rest.len() < 3 {
            return 0.0;
        }
        rest = clip_line(&rest, b[i], b[(i + 1) % b.len()], true);
    }
    if rest.len() < 3 { 0.0 } else { area2(&rest) }
}

/// One upward face on the top, for the clip: its instance, its index, its
/// height and its corners counter-clockwise in `(x, z)`.
struct TopFace {
    instance: usize,
    face: usize,
    y: f32,
    ccw: Vec<[f64; 2]>,
}

/// The faces of `instance` that lie flat at one height on the top and face
/// up, with their corners counter-clockwise.
fn top_faces(assembled: &AssembledScene, instance: usize) -> Vec<TopFace> {
    let inst = &assembled.instances[instance];
    let mut out = Vec::new();
    for (index, face) in inst.faces.iter().enumerate() {
        let corners: Vec<&MeshVertex> = face
            .live_indices()
            .iter()
            .filter_map(|&i| inst.vertices.get(i as usize))
            .collect();
        if corners.len() < 3 || corners.len() != face.corners {
            continue;
        }
        let y = corners[0].y;
        if corners.iter().any(|c| (c.y - y).abs() > 0.5) {
            continue;
        }
        let [a, b, c] = face.normal_corners.map(usize::from);
        let (a, b, c) = if a.max(b).max(c) < corners.len() {
            (a, b, c)
        } else {
            (0, 1, 2)
        };
        let (p, q, r) = (corners[a], corners[b], corners[c]);
        // The normal's y: (q - p) x (r - p), its y component.
        let ny = f64::from(q.z - p.z) * f64::from(r.x - p.x)
            - f64::from(q.x - p.x) * f64::from(r.z - p.z);
        if ny * UP <= 0.0 {
            continue;
        }
        let mut ccw: Vec<[f64; 2]> = corners
            .iter()
            .map(|c| [f64::from(c.x), f64::from(c.z)])
            .collect();
        if area2(&ccw) < 0.0 {
            ccw.reverse();
        }
        out.push(TopFace {
            instance,
            face: index,
            y,
            ccw,
        });
    }
    out
}

/// The least overlap two faces must share to be cut, square units: a shared
/// edge or a rounding sliver is not an overlap.
pub(crate) const LEAST_OVERLAP: f64 = 100.0;

/// **A flat run of corners less what `cutters` cover**, in `(x, z)`: each
/// triangle of its fan (as it is drawn) cut on its own, so each piece's
/// texel pairs are that triangle's mapping at its corners. A corner of the
/// triangle keeps its own vertex; every new corner is pushed onto
/// `vertices` at height `y`. Returns the pieces as triangles in the run's
/// own winding, and twice the area kept.
pub(crate) fn cut_fan(
    vertices: &mut Vec<MeshVertex>,
    live: &[u32],
    y: f32,
    cutters: &[&[[f64; 2]]],
) -> (Vec<[u32; 3]>, f64) {
    // The run's corners, copied: new vertices are pushed below.
    let corners: HashMap<u32, MeshVertex> =
        live.iter().map(|&i| (i, vertices[i as usize])).collect();
    let at = |i: u32| -> [f64; 2] {
        let c = corners[&i];
        [f64::from(c.x), f64::from(c.z)]
    };
    let reversed = area2(&live.iter().map(|&i| at(i)).collect::<Vec<_>>()) < 0.0;
    let mut out: Vec<[u32; 3]> = Vec::new();
    let mut kept_area2 = 0.0;
    for t in 1..live.len() - 1 {
        let mut tri_idx = [live[0], live[t], live[t + 1]];
        let mut tri_pts: Vec<[f64; 2]> = tri_idx.iter().map(|&i| at(i)).collect();
        if area2(&tri_pts).abs() < 1.0 {
            continue;
        }
        if area2(&tri_pts) < 0.0 {
            tri_pts.reverse();
            tri_idx.reverse();
        }
        // Barycentric texels over this triangle.
        let [p0, p1, p2] = [tri_pts[0], tri_pts[1], tri_pts[2]];
        let [v0, v1, v2] = [
            corners[&tri_idx[0]],
            corners[&tri_idx[1]],
            corners[&tri_idx[2]],
        ];
        let det = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
        let texel = |q: [f64; 2]| -> (i16, i16) {
            let l1 = ((q[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (q[1] - p0[1])) / det;
            let l2 = ((p1[0] - p0[0]) * (q[1] - p0[1]) - (q[0] - p0[0]) * (p1[1] - p0[1])) / det;
            let l0 = 1.0 - l1 - l2;
            let mix = |a: i16, b: i16, c: i16| {
                (l0 * f64::from(a) + l1 * f64::from(b) + l2 * f64::from(c))
                    .round()
                    .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
            };
            (
                mix(v0.texel_u, v1.texel_u, v2.texel_u),
                mix(v0.texel_v, v1.texel_v, v2.texel_v),
            )
        };
        let mut pieces = vec![tri_pts.clone()];
        for cut in cutters {
            pieces = pieces.iter().flat_map(|p| subtract(p, cut)).collect();
        }
        for piece in pieces {
            kept_area2 += area2(&piece);
            let mut indices: Vec<u32> = Vec::with_capacity(piece.len());
            for q in &piece {
                let existing = tri_idx.iter().copied().find(|&i| {
                    let c = at(i);
                    (c[0] - q[0]).abs() < 0.01 && (c[1] - q[1]).abs() < 0.01
                });
                let index = match existing {
                    Some(index) => index,
                    None => {
                        let (u, v) = texel(*q);
                        vertices.push(MeshVertex {
                            x: q[0] as f32,
                            y,
                            z: q[1] as f32,
                            texel_u: u,
                            texel_v: v,
                        });
                        u32::try_from(vertices.len() - 1).unwrap_or(u32::MAX)
                    }
                };
                indices.push(index);
            }
            if reversed {
                indices.reverse();
            }
            // A fan of triangles, with the run's winding.
            for k in 1..indices.len().saturating_sub(1) {
                out.push([indices[0], indices[k], indices[k + 1]]);
            }
        }
    }
    (out, kept_area2)
}

/// `original`'s pieces as faces of their own, each a triangle drawn as the
/// face was.
pub(crate) fn face_pieces(original: MeshFace, pieces: &[[u32; 3]]) -> Vec<MeshFace> {
    pieces
        .iter()
        .map(|triangle| {
            let mut out = original;
            out.indices = [0; mercs_assets::mesh::MAX_FACE_INDICES];
            out.indices[..3].copy_from_slice(triangle);
            out.corners = 3;
            out.normal_corners = [0, 1, 2];
            out
        })
        .collect()
}

/// **One surface where two sheets' upward faces coincide on the top**
/// ([`Overlaps::OneSurface`]): every face of an earlier sheet (in
/// [`SHEETS`]' order) that shares its plane with a face of a later sheet is
/// replaced, in the drawn faces alone, by the pieces of it the later faces
/// leave uncovered. Each piece is cut within one triangle of the face's fan
/// (the triangles a face is drawn as), so its texel pairs are that
/// triangle's mapping at its corners. `instance.triangles`, which the
/// support and the colliders are built from, is left as it was.
pub fn clip_overlaps(assembled: &mut AssembledScene, sheets: &[usize; 5], applied: &mut Applied) {
    let order: Vec<usize> = sheets
        .iter()
        .filter_map(|&p| assembled.instances.iter().position(|i| i.placement == p))
        .collect();
    if order.len() != sheets.len()
        || order
            .iter()
            .any(|&i| !assembled.instances[i].parts.is_empty())
    {
        return;
    }
    let tops: Vec<Vec<TopFace>> = order.iter().map(|&i| top_faces(assembled, i)).collect();
    // Each earlier sheet's face, and the later sheets' faces it lies under.
    let mut cuts: Vec<(&TopFace, Vec<&TopFace>)> = Vec::new();
    for (s, faces) in tops.iter().enumerate() {
        for face in faces {
            let over: Vec<&TopFace> = tops[s + 1..]
                .iter()
                .flatten()
                .filter(|w| (w.y - face.y).abs() <= 0.5)
                .filter(|w| overlap2(&face.ccw, &w.ccw) > 2.0 * LEAST_OVERLAP)
                .collect();
            if !over.is_empty() {
                cuts.push((face, over));
            }
        }
    }
    // The replacement faces, per instance and face.
    let mut replace: HashMap<(usize, usize), Vec<MeshFace>> = HashMap::new();
    for (face, over) in &cuts {
        let inst = &mut assembled.instances[face.instance];
        let original = inst.faces[face.face];
        let cutters: Vec<&[[f64; 2]]> = over.iter().map(|w| w.ccw.as_slice()).collect();
        let (pieces, kept_area2) = cut_fan(
            &mut inst.vertices,
            original.live_indices(),
            face.y,
            &cutters,
        );
        let face_area2 = area2(&face.ccw);
        let pieces_out = face_pieces(original, &pieces);
        applied.clipped += 1;
        applied.pieces += pieces_out.len();
        applied.hidden_m2 += (face_area2 - kept_area2) / 2.0 / 10_000.0;
        replace.insert((face.instance, face.face), pieces_out);
    }
    for &i in &order {
        if !replace.keys().any(|(instance, _)| *instance == i) {
            continue;
        }
        let inst = &mut assembled.instances[i];
        let old = std::mem::take(&mut inst.faces);
        for (index, face) in old.into_iter().enumerate() {
            match replace.remove(&(i, index)) {
                Some(pieces) => inst.faces.extend(pieces),
                None => inst.faces.push(face),
            }
        }
    }
}

/// **The 16-bit archive's pit notches closed** ([`Mesa::Mended`]): every
/// vertex of the five sheets at [`OLD_PIT`] with a vertex at [`PIT`] under
/// it (within [`MENDED_SEAM`] on `x` and `z`) comes down to [`PIT`], so the
/// outer wall's notch meets the pit's floor and its ramps' edges. In the
/// 16-bit archive these are the walls' notch corners alone, sixteen of them
/// at five notches (no face of the top stands at [`OLD_PIT`] there); the
/// 8-bit archive's pits stand at [`OLD_PIT`] with nothing under them, so
/// none moves. Before [`reshape`], in the authored heights. Returns the
/// vertices moved.
pub fn close_notches(assembled: &mut AssembledScene, sheets: &[usize; 5]) -> usize {
    let members: Vec<usize> = assembled
        .instances
        .iter()
        .enumerate()
        .filter(|(_, i)| sheets.contains(&i.placement))
        .map(|(index, _)| index)
        .collect();
    let floors: Vec<[f32; 2]> = members
        .iter()
        .flat_map(|&m| &assembled.instances[m].vertices)
        .filter(|v| (v.y - PIT).abs() <= 0.5)
        .map(|v| [v.x, v.z])
        .collect();
    let near = MENDED_SEAM as f32;
    let mut moved = 0;
    for &m in &members {
        for v in &mut assembled.instances[m].vertices {
            if (v.y - OLD_PIT).abs() <= 0.5
                && floors
                    .iter()
                    .any(|f| (f[0] - v.x).abs() <= near && (f[1] - v.z).abs() <= near)
            {
                v.y = PIT;
                moved += 1;
            }
        }
    }
    moved
}

/// The least vertical share of a pit face's normal ([`clip_pits`]): a pit's
/// ramps and floors, not its upright walls.
const PIT_UPRIGHT: f64 = 0.05;

/// The faces of `instance` that lie flat at height `y`, facing either way,
/// with their corners counter-clockwise.
fn flat_faces(assembled: &AssembledScene, instance: usize, y: f32) -> Vec<TopFace> {
    let inst = &assembled.instances[instance];
    let mut out = Vec::new();
    for (index, face) in inst.faces.iter().enumerate() {
        let corners: Vec<&MeshVertex> = face
            .live_indices()
            .iter()
            .filter_map(|&i| inst.vertices.get(i as usize))
            .collect();
        if corners.len() < 3
            || corners.len() != face.corners
            || corners.iter().any(|c| (c.y - y).abs() > 0.5)
        {
            continue;
        }
        let mut ccw: Vec<[f64; 2]> = corners
            .iter()
            .map(|c| [f64::from(c.x), f64::from(c.z)])
            .collect();
        if area2(&ccw) < 0.0 {
            ccw.reverse();
        }
        out.push(TopFace {
            instance,
            face: index,
            y: corners[0].y,
            ccw,
        });
    }
    out
}

/// **The pits drawn and stood in as one surface** ([`Mesa::Mended`]; the
/// owner's "some of the pits on top of the mesa have flat planes
/// overlapping ramped lips of the pit"). The five sheets overlap on the top
/// and each carries its own pits, so where one sheet has a pit another's
/// flat top runs straight over it (`TL1CRCLD`'s band over `TL1CRCLB`'s and
/// `TL1CRCLA`'s pits, `TL1CRCLD`'s over `TL1CRCLC`'s), and `TL1CRCLA` and
/// `TL1CRCLD` lay their own flat top over some of their own pits' ramps: a
/// flat plane at the top's height cutting across a pit's lip, its ramp
/// coming out from under it. The same holds for the flat faces that face
/// down at the top's height (the sheets' undersides), which the cull hides
/// from above but which close a pit like a lid from inside it and which the
/// support stands on.
///
/// Every flat face at `top` (either facing) is cut down to what the pits'
/// faces leave uncovered: a pit's face is an upward face of the five
/// sheets (its normal's vertical share over [`PIT_UPRIGHT`]) lying at or
/// under the top, reaching [`PIT_LEAST`] under it and no further than
/// [`PIT_DEEPEST`]. The cut is made in
/// the drawn faces and in `instance.triangles` alike, so the support, the
/// colliders and the shots meet the pit that is drawn (a Mech walks down
/// into it where a plane held it at the top before).
pub fn clip_pits(
    assembled: &mut AssembledScene,
    sheets: &[usize; 5],
    top: f32,
    applied: &mut Applied,
) {
    let order: Vec<usize> = sheets
        .iter()
        .filter_map(|&p| assembled.instances.iter().position(|i| i.placement == p))
        .collect();
    if order.len() != sheets.len()
        || order
            .iter()
            .any(|&i| !assembled.instances[i].parts.is_empty())
    {
        return;
    }
    // The pits' faces, in (x, z).
    let mut pits: Vec<Vec<[f64; 2]>> = Vec::new();
    for &i in &order {
        let inst = &assembled.instances[i];
        for face in &inst.faces {
            let corners: Vec<&MeshVertex> = face
                .live_indices()
                .iter()
                .filter_map(|&k| inst.vertices.get(k as usize))
                .collect();
            if corners.len() < 3
                || corners.len() != face.corners
                || corners
                    .iter()
                    .any(|c| c.y > top + 0.5 || c.y < top - PIT_DEEPEST)
                || !corners.iter().any(|c| c.y < top - PIT_LEAST)
            {
                continue;
            }
            let [a, b, c] = face.normal_corners.map(usize::from);
            let (a, b, c) = if a.max(b).max(c) < corners.len() {
                (a, b, c)
            } else {
                (0, 1, 2)
            };
            let (p, q, r) = (corners[a], corners[b], corners[c]);
            let (ux, uy, uz) = (
                f64::from(q.x - p.x),
                f64::from(q.y - p.y),
                f64::from(q.z - p.z),
            );
            let (vx, vy, vz) = (
                f64::from(r.x - p.x),
                f64::from(r.y - p.y),
                f64::from(r.z - p.z),
            );
            let n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length <= 0.0 || n[1] * UP / length <= PIT_UPRIGHT {
                continue;
            }
            let mut ccw: Vec<[f64; 2]> = corners
                .iter()
                .map(|c| [f64::from(c.x), f64::from(c.z)])
                .collect();
            if area2(&ccw) < 0.0 {
                ccw.reverse();
            }
            if area2(&ccw) > 2.0 * LEAST_OVERLAP {
                pits.push(ccw);
            }
        }
    }
    let over = |ccw: &[[f64; 2]]| -> Vec<usize> {
        (0..pits.len())
            .filter(|&p| overlap2(ccw, &pits[p]) > 2.0 * LEAST_OVERLAP)
            .collect()
    };
    for &i in &order {
        // The drawn faces.
        let flats = flat_faces(assembled, i, top);
        let mut replace: HashMap<usize, Vec<MeshFace>> = HashMap::new();
        for face in &flats {
            let under = over(&face.ccw);
            if under.is_empty() {
                continue;
            }
            let cutters: Vec<&[[f64; 2]]> = under.iter().map(|&p| pits[p].as_slice()).collect();
            let inst = &mut assembled.instances[i];
            let original = inst.faces[face.face];
            let (pieces, kept_area2) = cut_fan(
                &mut inst.vertices,
                original.live_indices(),
                face.y,
                &cutters,
            );
            applied.pit_faces += 1;
            applied.pit_pieces += pieces.len();
            applied.pit_m2 += (area2(&face.ccw) - kept_area2) / 2.0 / 10_000.0;
            replace.insert(face.face, face_pieces(original, &pieces));
        }
        if !replace.is_empty() {
            let inst = &mut assembled.instances[i];
            let old = std::mem::take(&mut inst.faces);
            for (index, face) in old.into_iter().enumerate() {
                match replace.remove(&index) {
                    Some(pieces) => inst.faces.extend(pieces),
                    None => inst.faces.push(face),
                }
            }
        }
        // The triangles the support, the colliders and the shots are built
        // from.
        let inst = &mut assembled.instances[i];
        let old = std::mem::take(&mut inst.triangles);
        for triangle in old {
            let corners = triangle
                .indices
                .map(|k| inst.vertices.get(k as usize).copied());
            let [Some(a), Some(b), Some(c)] = corners else {
                inst.triangles.push(triangle);
                continue;
            };
            if [a, b, c].iter().any(|v| (v.y - top).abs() > 0.5) {
                inst.triangles.push(triangle);
                continue;
            }
            let mut ccw: Vec<[f64; 2]> = [a, b, c]
                .iter()
                .map(|v| [f64::from(v.x), f64::from(v.z)])
                .collect();
            if area2(&ccw) < 0.0 {
                ccw.reverse();
            }
            let under = over(&ccw);
            if under.is_empty() {
                inst.triangles.push(triangle);
                continue;
            }
            let cutters: Vec<&[[f64; 2]]> = under.iter().map(|&p| pits[p].as_slice()).collect();
            let (pieces, _) = cut_fan(&mut inst.vertices, &triangle.indices, a.y, &cutters);
            applied.pit_triangles += 1;
            inst.triangles.extend(pieces.into_iter().map(|indices| {
                mercs_assets::mesh::MeshTriangle {
                    indices,
                    ..triangle
                }
            }));
        }
    }
}

/// **The mesa's sheets shaped as the rule and the lever say**, before
/// anything is built from their vertices (called by
/// [`crate::world::assemble_with`] for `buz1are1` once its five sheets are
/// found): when the world was lowered (`lowered`), the notches closed
/// ([`Mesa::Mended`]) and the walls drawn in, their seams closed
/// ([`Mesa::Mended`]); the top's coincident faces cut ([`Overlaps::OneSurface`]);
/// and the pits cut clean ([`Mesa::Mended`]).
pub fn shape(
    assembled: &mut AssembledScene,
    sheets: &[usize; 5],
    lowered: bool,
    mesa: Mesa,
    overlaps: Overlaps,
    applied: &mut Applied,
) {
    let mends = lowered && mesa.mends();
    applied.mended |= mends;
    if lowered {
        if mends {
            applied.notches += close_notches(assembled, sheets);
        }
        let (walls, top) = reshape(assembled, sheets, mends);
        applied.walls += walls;
        applied.top += top;
    }
    if overlaps == Overlaps::OneSurface {
        clip_overlaps(assembled, sheets, applied);
    }
    if mends {
        clip_pits(assembled, sheets, LOWERED_TOP as f32, applied);
    }
}

/// **Whether a remade sheet of the mesa stands in the frame the world drew
/// it in** (world-remake-5, lane buz): the client proves a package's
/// original by the archive's `POLY` placed against the world's faces and
/// triangles, to the bit, and [`shape`] has reshaped those of the five
/// sheets, so no package of them is ever proved. A package made from the
/// sheets as [`shape`] leaves them (`mercs-remake world-export
/// --buz1-mended`, under the archive `POLY`'s key) says its frame by its own
/// height: its highest point in its own frame (the sheets' placements turn
/// about `y` alone and lift nothing) under [`TOP_REGION`], where every
/// archive sheet's top is at [`AUTHORED_TOP`].
///
/// For a placement of one of [`SHEETS`] in [`RESOURCE`] and a package so
/// made: `Some(true)` where the world drew the mesa mended (`applied`'s
/// [`Mesa::Mended`]), placed there with no proof of the archive's faces (the
/// mesa's fingerprint found the sheets, [`shape`] made the faces it stands
/// in); `Some(false)` where the world drew it otherwise (`authored`, `w12`),
/// refused, so the archive's drawing stands. `None` for every other
/// placement and package, which the caller proves as before.
#[must_use]
pub fn lowered_frame(
    applied: &Applied,
    resource: &str,
    key: i16,
    poly: &str,
    highest: f32,
) -> Option<bool> {
    let ours = resource.eq_ignore_ascii_case(RESOURCE)
        && SHEETS
            .iter()
            .any(|sheet| sheet.key == key && sheet.poly.eq_ignore_ascii_case(poly));
    let lowered = highest < TOP_REGION;
    (ours && lowered).then_some(applied.lowered && applied.mended)
}

/// **The seven path tasks lowered by [`DROP`]** ([`PATHS`]), each found by
/// its resource and point count with every point at or above the top's
/// runway height, so a task of another shape is left alone. Returns the
/// resources lowered.
pub fn lower_paths(tasks: &mut [crate::world::WorldPathTask]) -> Vec<String> {
    let mut lowered = Vec::new();
    for task in tasks {
        let Some(&(resource, _)) = PATHS.iter().find(|(resource, count)| {
            task.resource.eq_ignore_ascii_case(resource) && task.points.len() == *count
        }) else {
            continue;
        };
        if task.points.iter().any(|p| p.position[1] < PATH_FLOOR) {
            continue;
        }
        for point in &mut task.points {
            point.position[1] -= DROP as f32;
        }
        lowered.push(resource.to_owned());
    }
    lowered
}

/// **The runtime's side of the lowering**, at install: every navigation
/// marker of [`MARKERS`] (found at its authored position) and every actor
/// the archive placed (each at or above the lowest height `buz1scn1` places
/// an actor), so a second install moves nothing, comes down by [`DROP`],
/// and each class 2 craft holding `MGEO` field 0's 195,000 holds 175,904
/// less, its root's offset kept. Called by
/// [`crate::world::MissionWorld::install`] when the world was lowered.
pub fn lower_runtime(runtime: &mut mercs_sim::mission_runtime::MissionRuntime) {
    let drop = DROP as f32;
    for slot in 0..runtime.world.markers.len() {
        let Ok(slot) = i32::try_from(slot) else {
            continue;
        };
        if let Some(marker) = runtime.world.markers.get_mut(slot) {
            let p = marker.position;
            if MARKERS
                .iter()
                .any(|m| m.map(|c| c as f32) == [p.x, p.y, p.z])
            {
                marker.position.y -= drop;
            }
        }
    }
    for slot in 0..runtime.world.actors.len() {
        let Ok(slot) = i32::try_from(slot) else {
            continue;
        };
        if let Some(actor) = runtime.world.actors.get_mut(slot)
            && actor.position.y >= LOWEST_PLACED
        {
            actor.position.y -= drop;
        }
    }
    for placement in &mut runtime.actors {
        if placement.y >= LOWEST_PLACED {
            placement.y -= drop;
        }
    }
    let lower = |mech: &mut mercs_sim::mech::MechState| {
        if mech.position.y >= LOWEST_PLACED {
            mech.position.y -= drop;
            mech.motion_y.position -= drop;
        }
        if mech.spec.actor_class == 2 && mech.spec.vertical_extent == CLASS_2_HEIGHT {
            mech.spec.vertical_extent -= drop;
            mech.spec.rest_height -= drop;
        }
    };
    lower(&mut runtime.pilots[0].mech);
    for actor in &mut runtime.ai {
        lower(&mut actor.mech);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A package made in the lowered frame** is placed on the mended mesa
    /// alone, refused on the tall one and W12's, and nothing else is judged.
    #[test]
    fn a_lowered_sheet_stands_only_on_the_mended_mesa() {
        let mended = Applied {
            lowered: true,
            mended: true,
            ..Applied::default()
        };
        let w12 = Applied {
            lowered: true,
            ..Applied::default()
        };
        let tall = Applied::default();
        let low = LOWERED_TOP as f32;
        for sheet in &SHEETS {
            assert_eq!(
                lowered_frame(&mended, "BUZ1ARE1", sheet.key, sheet.poly, low),
                Some(true)
            );
            assert_eq!(
                lowered_frame(&mended, "buz1are1", sheet.key, sheet.poly, low),
                Some(true)
            );
            assert_eq!(
                lowered_frame(&w12, "BUZ1ARE1", sheet.key, sheet.poly, low),
                Some(false)
            );
            assert_eq!(
                lowered_frame(&tall, "BUZ1ARE1", sheet.key, sheet.poly, low),
                Some(false)
            );
            // A package of the archive's frame is proved as before.
            let top = AUTHORED_TOP as f32;
            assert_eq!(
                lowered_frame(&mended, "BUZ1ARE1", sheet.key, sheet.poly, top),
                None
            );
            assert_eq!(
                lowered_frame(&tall, "BUZ1ARE1", sheet.key, sheet.poly, top),
                None
            );
            assert_eq!(
                lowered_frame(&mended, "BUZ1ARE1", sheet.key, sheet.poly, f32::NAN),
                None
            );
            // Another resource, key or POLY: not the mesa's.
            assert_eq!(
                lowered_frame(&mended, "SIG1ARE1", sheet.key, sheet.poly, low),
                None
            );
            assert_eq!(
                lowered_frame(&mended, "BUZ1ARE1", sheet.key + 10, sheet.poly, low),
                None
            );
        }
        assert_eq!(
            lowered_frame(&mended, "BUZ1ARE1", 21, "TL1CRCLA", low),
            None
        );
        assert_eq!(lowered_frame(&mended, "BUZ1ARE1", 2, "TL1STRPR", low), None);
    }

    /// The numbers: the top at 100 m, everything down by the difference, the
    /// walls' factor the ratio of the two tops.
    #[test]
    fn the_top_comes_down_to_a_hundred_metres() {
        assert_eq!(LOWERED_TOP, 10_000);
        assert_eq!(DROP, 175_904);
        assert!((SCALE * f64::from(AUTHORED_TOP) - f64::from(LOWERED_TOP)).abs() < 1e-9);
        assert_eq!(Mesa::default(), Mesa::Mended);
        assert!(Mesa::Mended.lowers() && Mesa::Lowered.lowers() && !Mesa::Authored.lowers());
        assert!(Mesa::Mended.mends() && !Mesa::Lowered.mends() && !Mesa::Authored.mends());
        assert_eq!(Overlaps::default(), Overlaps::OneSurface);
        // W12's: the runway's strips, the headquarters' base and the guard
        // tower's legs keep their height over the top.
        assert_eq!(185_996 - DROP - LOWERED_TOP, 92);
        assert_eq!(185_699 - DROP, 9_795);
        // W14's: the strips 3 cm over the top, the lines 3 cm over them
        // (their models 32 over their placements).
        let sink = |key: i16| RUNWAY.iter().find(|r| r.0 == key).map(|r| r.1);
        for key in [2, 3, 4] {
            assert_eq!(
                185_996 - DROP - sink(key).unwrap() - LOWERED_TOP,
                RUNWAY_OVER
            );
        }
        for key in [6, 7] {
            assert_eq!(
                185_996 + 32 - DROP - sink(key).unwrap() - LOWERED_TOP,
                RUNWAY_OVER + LINES_OVER
            );
        }
        assert!(RUNWAY.iter().all(|r| ON_TOP.iter().any(|e| e.key == r.0)));
        // The notches come down 5.54 m, the 16-bit pits' depth under the 8-bit's.
        assert_eq!(OLD_PIT - PIT, 554.0);
    }

    /// **Subtracting one convex face from another** leaves the rest of it,
    /// in convex pieces whose areas add up.
    #[test]
    fn a_face_less_the_face_over_it_is_what_is_left() {
        let square = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let corner = vec![[50.0, 50.0], [150.0, 50.0], [150.0, 150.0], [50.0, 150.0]];
        let pieces = subtract(&square, &corner);
        let left: f64 = pieces.iter().map(|p| area2(p) / 2.0).sum();
        assert!((left - 7_500.0).abs() < 1e-6, "{left}");
        assert!((overlap2(&square, &corner) / 2.0 - 2_500.0).abs() < 1e-6);
        // Covered whole: nothing left; apart: all of it.
        assert!(
            subtract(
                &corner,
                &[[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]
            )
            .is_empty()
        );
        let apart = vec![[300.0, 0.0], [400.0, 0.0], [400.0, 100.0]];
        let whole: f64 = subtract(&square, &apart)
            .iter()
            .map(|p| area2(p) / 2.0)
            .sum();
        assert!((whole - 10_000.0).abs() < 1e-6);
    }
}
