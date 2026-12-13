//! **The city's rooftops**: where a roof is flat and what stands on it (layer
//! 3 of the city maps' uplift, `docs/PLAN_CITY_UPLIFT.md`, "Layer 3 brief:
//! rooftops").
//!
//! A roof is found from what is drawn, not from a collision box: the world's
//! triangles rasterised from above on a grid of [`CELL`], each cell keeping
//! the highest surface over it. A cell is roof when that surface faces up
//! (within [`FLAT_DEGREES`]) and stands at least [`LEAST_HEIGHT`] up. Roof
//! cells of one height (within [`STEP`]), joined edge to edge, are one
//! [`Roof`], so a parapet, a raised hut or a setback is its own roof (or
//! none) and nothing stands across one.
//!
//! On each roof, clutter scaled by its area (the owner, 2026-10-28). The
//! plant is grouped, as on MechWarrior 5's roofs (his pick on the first
//! plan): one to three plant zones a roof ([`ZONE_AREAS`]), each a share of
//! the roof's sides ([`ZONE_SHARE`]), hold the AC units in short rows with
//! the odd duct run from them and most of the vents and cowls, with open
//! roof between. Anywhere on the roof: an access hut, a water tank,
//! skylights, antennas, small dishes, solar rows, the odd billboard frame on
//! an edge over a drop; and on one big roof in five ([`LANDMARK_SHARE`],
//! [`big_area`]) a landmark, a large dish or a lattice mast. Every prop is
//! square to the world's axes (the city's
//! footprints are), clear of its roof's edge and of the others. World units
//! are centimetres. Deterministic from the scene's name, each roof's place
//! and [`ROOF_VERSION`]. Pure, as [`crate::urban`] is.
//!
//! **Raised tiers** (the owner, 2026-10-28, on the first roofs in the
//! client: "still a bit sparsely populated ... adding a few raised blocks on
//! the roof tops and then placing these objects upon those tiers"): before
//! its clutter, a roof takes a few tiers by its area
//! (`mercs_terrain::roofs`, where the simulation reads them too: they are
//! solid, ADR 0108), each a block of known size and height whose top is a
//! new [`Roof`] dressed by the same rules here. A roof holding one of the
//! `pads` given (where a craft comes down: bet4's rescue helicopter) takes
//! no tier, and no clutter near the pad.

use crate::rng::{Rng, seed};
use mercs_terrain::roofs::AXES;
pub use mercs_terrain::roofs::{
    CELL, LEAST_AREA, LEAST_HEIGHT, NO_ROOF, PAD_CLEAR, Roof, RoofMap, STEP, Tier, TierKind,
    place_tiers,
};
pub use mercs_terrain::roofs::{TIER_VERSION, tier_scale};

/// Bumped when a rule here moves any prop: 2, the tiers and half again
/// the clutter; 3, the plant clutter, the landmarks and the billboard twice
/// the size (the owner on his flight: "most of the rooftop detail items
/// can actually be substantially larger ... About twice the size"); 4,
/// nothing on a roof under [`LEAST_DRESSED_HEIGHT`].
pub const ROOF_VERSION: u64 = 4;

/// **No clutter on a roof under 15 m** (the owner, 2026-10-29: "air
/// conditioning units and other roof top detail items were placed on a
/// couple of the tiny burnt out building husks on bet2scn1. We should
/// remove those specific ones"). The three cities' buildings stand 30 m and
/// more; under 15 m, only bet2's burnt-out husks carried any (`BET2ARE4`'s
/// placements 2, 8 and 13, 9.6 and 5.8 m), and bet4's low tops at the
/// world origin, already bare. The tiers take none there either.
pub const LEAST_DRESSED_HEIGHT: f64 = 1_500.0;

/// The least a big roof (the only kind a landmark stands on) can be:
/// 500 m². A big roof is also among the city's largest
/// ([`big_area`]; the owner, on the first plan, where every bet1 roof
/// passed 500 m²).
pub const BIG_AREA: f64 = 500.0e4;
/// A roof's plant zones: one under 2,000 m², two under 5,000, else three.
pub const ZONE_AREAS: [f64; 2] = [2_000.0e4, 5_000.0e4];
/// A zone's sides, a share of its roof's.
pub const ZONE_SHARE: [f32; 2] = [0.25, 0.4];
/// No zone narrower than 10 m (or its roof less 2 m).
const LEAST_ZONE: f64 = 1_000.0;
/// About one AC row to 110 m² of roof, and one vent or cowl to 420 m²
/// (a third of the first plan's, the owner's pick); three in four vents in
/// a zone.
const AC_ROW_AREA: f64 = 110.0;
/// At most fourteen AC rows a roof, and one vent or cowl to 280 m²: half
/// again the second plan's nine and 420 m² (the owner, with the tiers:
/// "Tiers and +50% clutter").
const MOST_AC_ROWS: f64 = 14.0;
const VENT_AREA: f64 = 280.0;
const VENTS_ZONED: f32 = 0.75;
/// One big roof in five carries a landmark (the owner, 2026-10-28: one in
/// ten first, then one in five on the plan, where ten gave bet1 two).
pub const LANDMARK_SHARE: f32 = 0.2;
/// A prop stands 60 cm in from its roof's edge, 40 cm from any other.
const EDGE_CLEAR: f64 = 60.0;
const GAP: f64 = 40.0;
/// A billboard stands where its edge drops at least 3 m.
const BILLBOARD_DROP: f64 = 300.0;

/// What a roof prop is. A prop's `facing` is its front; a duct piece's is
/// the way its run goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoofKind {
    AcSmall,
    AcLarge,
    Vent,
    Cowl,
    WaterTank,
    Hut,
    Skylight,
    Antenna,
    Dish,
    Duct,
    Solar,
    Billboard,
    BigDish,
    Mast,
    PlinthSmall,
    PlinthLarge,
    PlinthWide,
    RoomSmall,
    RoomMedium,
    RoomLarge,
    SetbackSmall,
    SetbackLarge,
}

impl RoofKind {
    pub const ALL: [RoofKind; 22] = [
        RoofKind::AcSmall,
        RoofKind::AcLarge,
        RoofKind::Vent,
        RoofKind::Cowl,
        RoofKind::WaterTank,
        RoofKind::Hut,
        RoofKind::Skylight,
        RoofKind::Antenna,
        RoofKind::Dish,
        RoofKind::Duct,
        RoofKind::Solar,
        RoofKind::Billboard,
        RoofKind::BigDish,
        RoofKind::Mast,
        RoofKind::PlinthSmall,
        RoofKind::PlinthLarge,
        RoofKind::PlinthWide,
        RoofKind::RoomSmall,
        RoofKind::RoomMedium,
        RoofKind::RoomLarge,
        RoofKind::SetbackSmall,
        RoofKind::SetbackLarge,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            RoofKind::AcSmall => "ac-small",
            RoofKind::AcLarge => "ac-large",
            RoofKind::Vent => "vent",
            RoofKind::Cowl => "cowl",
            RoofKind::WaterTank => "water-tank",
            RoofKind::Hut => "hut",
            RoofKind::Skylight => "skylight",
            RoofKind::Antenna => "antenna",
            RoofKind::Dish => "dish",
            RoofKind::Duct => "duct",
            RoofKind::Solar => "solar",
            RoofKind::Billboard => "billboard",
            RoofKind::BigDish => "big-dish",
            RoofKind::Mast => "mast",
            tier => tier.tier_kind().map_or("", TierKind::name),
        }
    }

    /// How many times its model's size a prop is drawn, and its footprint
    /// placed: 2 for the plant clutter, the landmarks and the billboard (the
    /// owner, after his flight); 1 for the hut and the water tank, whose door
    /// and ladders are a person's; a tier's its layout's (`Tier::scale`).
    #[must_use]
    pub fn scale(self) -> f64 {
        match self {
            RoofKind::Hut | RoofKind::WaterTank => 1.0,
            tier if tier.tier_kind().is_some() => 1.0,
            _ => 2.0,
        }
    }

    /// The prop's footprint as placed, `[depth along its front, width
    /// across]`, in centimetres: its model's ([`Self::model_size`]) times
    /// its [`Self::scale`].
    #[must_use]
    pub fn size(self) -> [f64; 2] {
        self.model_size().map(|v| v * self.scale())
    }

    /// The footprint the props are modelled to (`build_roof_props.py`'s
    /// `FOOTPRINT`), centimetres.
    #[must_use]
    pub fn model_size(self) -> [f64; 2] {
        match self {
            RoofKind::AcSmall => [90.0, 120.0],
            RoofKind::AcLarge => [160.0, 260.0],
            RoofKind::Vent => [70.0, 70.0],
            RoofKind::Cowl => [90.0, 90.0],
            RoofKind::WaterTank => [340.0, 340.0],
            RoofKind::Hut => [260.0, 320.0],
            RoofKind::Skylight => [140.0, 220.0],
            RoofKind::Antenna => [140.0, 140.0],
            RoofKind::Dish => [120.0, 120.0],
            RoofKind::Duct => [200.0, 60.0],
            RoofKind::Solar => [180.0, 400.0],
            RoofKind::Billboard => [60.0, 700.0],
            RoofKind::BigDish => [800.0, 800.0],
            RoofKind::Mast => [300.0, 300.0],
            tier => tier.tier_kind().map_or([0.0; 2], TierKind::size),
        }
    }

    /// The tier a tier prop is, `None` for clutter.
    #[must_use]
    pub fn tier_kind(self) -> Option<TierKind> {
        Some(match self {
            RoofKind::PlinthSmall => TierKind::PlinthSmall,
            RoofKind::PlinthLarge => TierKind::PlinthLarge,
            RoofKind::PlinthWide => TierKind::PlinthWide,
            RoofKind::RoomSmall => TierKind::RoomSmall,
            RoofKind::RoomMedium => TierKind::RoomMedium,
            RoofKind::RoomLarge => TierKind::RoomLarge,
            RoofKind::SetbackSmall => TierKind::SetbackSmall,
            RoofKind::SetbackLarge => TierKind::SetbackLarge,
            _ => return None,
        })
    }

    /// The tier prop of `kind`.
    #[must_use]
    pub fn of_tier(kind: TierKind) -> RoofKind {
        match kind {
            TierKind::PlinthSmall => RoofKind::PlinthSmall,
            TierKind::PlinthLarge => RoofKind::PlinthLarge,
            TierKind::PlinthWide => RoofKind::PlinthWide,
            TierKind::RoomSmall => RoofKind::RoomSmall,
            TierKind::RoomMedium => RoofKind::RoomMedium,
            TierKind::RoomLarge => RoofKind::RoomLarge,
            TierKind::SetbackSmall => RoofKind::SetbackSmall,
            TierKind::SetbackLarge => RoofKind::SetbackLarge,
        }
    }

    /// A tier's height, its flat top that far over its roof; `None` for
    /// clutter.
    #[must_use]
    pub fn tier(self) -> Option<f64> {
        self.tier_kind().map(TierKind::height)
    }

    /// A large dish or a lattice mast.
    #[must_use]
    pub fn landmark(self) -> bool {
        matches!(self, RoofKind::BigDish | RoofKind::Mast)
    }
}

/// One roof prop: where it stands (`[x, z]` and the roof's `y`), which way
/// its front faces (a unit `[x, z]` along an axis), what it is, a draw for
/// its variant, and the roof it stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofPlacement {
    pub at: [f64; 2],
    pub y: f64,
    pub facing: [f64; 2],
    pub kind: RoofKind,
    pub variant: u32,
    pub roof: usize,
    /// How many times its model's size it stands ([`RoofKind::scale`], a
    /// tier's `Tier::scale`).
    pub scale: f64,
}

impl RoofPlacement {
    /// Half its footprint along the world's `x` and `z`.
    #[must_use]
    pub fn half(&self) -> [f64; 2] {
        mercs_terrain::roofs::half(self.kind.model_size().map(|v| v * self.scale), self.facing)
    }
}

fn half(kind: RoofKind, facing: [f64; 2]) -> [f64; 2] {
    mercs_terrain::roofs::half(kind.size(), facing)
}

/// The least area of a big roof in `map`: [`BIG_AREA`], or [`BIG_OVER_MEDIAN`]
/// times its median dressed roof, whichever is more.
///
/// The owner agreed "the top third, about 4,500 m² and up on bet1". bet1's
/// roofs come in sizes (8 near 8,100 m², 21 near 5,500, 64 near 3,600, 25
/// under 2,500), and a third falls inside the 3,600 class, so a rank would
/// pick some of one size and not others; 1.25 times the median gives bet1's
/// 29 largest, 5,487 m² and up.
#[must_use]
///
/// Measured over the found roofs whole ([`whole_areas`]): a tier's top is no
/// found roof, and a found roof's tiers stand on its area.
pub fn big_area(map: &RoofMap, tiers: &[Tier]) -> f64 {
    let mut areas: Vec<f64> = whole_areas(map, tiers)
        .into_iter()
        .flatten()
        .filter(|&a| a >= LEAST_AREA)
        .collect();
    areas.sort_by(f64::total_cmp);
    let median = areas.get(areas.len() / 2).copied().unwrap_or(0.0);
    (median * BIG_OVER_MEDIAN).max(BIG_AREA)
}

/// **A building's roof as what hides its clutter from below**: its
/// rectangle and height. A building is solid under its roof, so a sightline
/// from an eye below the roof that enters the rectangle below the roof's
/// height meets the building before anything standing on it ([`hidden`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Occluder {
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub height: f64,
}

/// A roof is a rectangle when its cells fill 98% of the box round them; an
/// L-shaped roof's box would hide what its notch shows, so it hides nothing.
const RECTANGLE_FILL: f64 = 0.98;

/// A sightline passing within this of a roof's edge still sees over it:
/// 50 cm, for a parapet, a bevel, the eye's own sway.
pub const SIGHT_MARGIN: f64 = 50.0;

/// **Each roof's occluder**, indexed as `map.roofs`: the found roof under
/// it (a tier's top takes the roof its tier stands on, and so on down) where
/// that roof is a rectangle; `None` where it is not.
#[must_use]
pub fn occluders(map: &RoofMap, tiers: &[Tier]) -> Vec<Option<Occluder>> {
    let mut under: Vec<usize> = (0..map.roofs.len()).collect();
    // A tier's top comes after its roof, so its roof is settled first.
    for t in tiers {
        under[t.top] = under[t.roof];
    }
    let whole = whole_areas(map, tiers);
    under
        .iter()
        .map(|&found| {
            let roof = &map.roofs[found];
            let area = whole[found]?;
            let boxed = (roof.max[0] - roof.min[0]) * (roof.max[1] - roof.min[1]);
            (area >= boxed * RECTANGLE_FILL).then_some(Occluder {
                min: roof.min,
                max: roof.max,
                height: roof.height,
            })
        })
        .collect()
}

/// **Whether `occluder`'s building hides a point** at `at` (`[x, y, z]`, on
/// or over its roof) from `eye`: the eye below the roof by more than
/// [`SIGHT_MARGIN`] and outside its rectangle, and the sightline to the
/// point entering the rectangle at least [`SIGHT_MARGIN`] below the roof.
/// Exact for a box building: what it says is hidden cannot be seen.
#[must_use]
pub fn hidden(eye: [f64; 3], occluder: &Occluder, at: [f64; 3]) -> bool {
    let edge = occluder.height - SIGHT_MARGIN;
    if eye[1] >= edge {
        return false;
    }
    let inside = |p: [f64; 2]| {
        p[0] >= occluder.min[0]
            && p[0] <= occluder.max[0]
            && p[1] >= occluder.min[1]
            && p[1] <= occluder.max[1]
    };
    if inside([eye[0], eye[2]]) || !inside([at[0], at[2]]) {
        return false;
    }
    // Where the sightline in plan enters the rectangle: the slab method,
    // its share of the way from the eye to the point.
    let mut enter = 0.0_f64;
    for (axis, k) in [(0, 0), (2, 1)] {
        let d = at[axis] - eye[axis];
        if d.abs() < 1e-9 {
            continue;
        }
        let a = (occluder.min[k] - eye[axis]) / d;
        let b = (occluder.max[k] - eye[axis]) / d;
        enter = enter.max(a.min(b));
    }
    eye[1] + (at[1] - eye[1]) * enter <= edge
}

/// Each roof's area with its tiers' (and theirs) put back, as found; `None`
/// for a tier's top.
#[must_use]
pub fn whole_areas(map: &RoofMap, tiers: &[Tier]) -> Vec<Option<f64>> {
    let mut whole: Vec<f64> = map.roofs.iter().map(Roof::area).collect();
    // A tier's top comes after its roof, so the last tiers first.
    for t in tiers.iter().rev() {
        whole[t.roof] += whole[t.top];
    }
    let mut out: Vec<Option<f64>> = whole.into_iter().map(Some).collect();
    for t in tiers {
        out[t.top] = None;
    }
    out
}

/// A big roof is at least this many times the median.
pub const BIG_OVER_MEDIAN: f64 = 1.25;

/// **Every roof's tiers and clutter**: the tiers raised into `map`
/// ([`place_tiers`]), then [`clutter`].
#[must_use]
pub fn place(scene: &str, map: &mut RoofMap, pads: &[[f64; 2]]) -> Vec<RoofPlacement> {
    let bare: Vec<usize> = pads.iter().filter_map(|p| map.roof_at(*p)).collect();
    let tiers = place_tiers(scene, map, &bare, TIER_VERSION);
    clutter(scene, map, &tiers, pads, &[])
}

/// **The tiers as props, then every roof's clutter**, roof by roof (found
/// ones first, then the tiers' tops), on a `map` the `tiers` were raised
/// into. No clutter within [`PAD_CLEAR`] of a point of `pads`, nor on a roof
/// of `bare` (indices into `map.roofs`): one the simulation does not hold a
/// Mech up on where it is drawn, as bet2's burnt-out husks' jagged tops (the
/// owner, 2026-10-29: "air conditioning units and other roof top detail
/// items were placed on a couple of the tiny burnt out building husks on
/// bet2scn1").
#[must_use]
pub fn clutter(
    scene: &str,
    map: &RoofMap,
    tiers: &[Tier],
    pads: &[[f64; 2]],
    bare: &[usize],
) -> Vec<RoofPlacement> {
    let scene = scene.to_ascii_lowercase();
    let big = big_area(map, tiers);
    let whole = whole_areas(map, tiers);
    let mut taken = vec![false; map.top.len()];
    let mut out: Vec<RoofPlacement> = tiers
        .iter()
        .map(|t| RoofPlacement {
            at: t.at,
            y: t.y,
            facing: t.facing,
            kind: RoofKind::of_tier(t.kind),
            variant: t.variant,
            roof: t.roof,
            scale: t.scale,
        })
        .collect();
    for (index, roof) in map.roofs.iter().enumerate() {
        if roof.area() < LEAST_AREA || roof.height < LEAST_DRESSED_HEIGHT || bare.contains(&index) {
            continue;
        }
        // Seeded by the roof's place, so a roof found or lost elsewhere
        // moves nothing here.
        let rng = Rng::new(seed(
            &["roofs", &scene],
            &[
                ROOF_VERSION,
                roof.min[0].round() as i64 as u64,
                roof.min[1].round() as i64 as u64,
                roof.height.round() as i64 as u64,
            ],
        ));
        Dresser {
            map,
            index,
            roof,
            taken: &mut taken,
            out: &mut out,
            rng,
            big: whole[index].is_some_and(|a| a >= big),
            zones: Vec::new(),
            pads,
        }
        .dress();
    }
    out
}

/// A plant zone: its box `[low, high]` and the axis its units face along
/// (either way).
struct Zone {
    low: [f64; 2],
    high: [f64; 2],
    axis: usize,
}

struct Dresser<'a> {
    map: &'a RoofMap,
    index: usize,
    roof: &'a Roof,
    taken: &'a mut [bool],
    out: &'a mut Vec<RoofPlacement>,
    rng: Rng,
    /// Whether this is a big roof, one a landmark may stand on.
    big: bool,
    zones: Vec<Zone>,
    pads: &'a [[f64; 2]],
}

impl Dresser<'_> {
    fn dress(&mut self) {
        let area = self.roof.area() / 1.0e4;
        let landmark = self.big && self.rng.unit() < LANDMARK_SHARE;
        let chance = |rng: &mut Rng, least: f64, share: f32| area >= least && rng.unit() < share;
        if landmark {
            let kind = if self.rng.unit() < 0.5 {
                RoofKind::BigDish
            } else {
                RoofKind::Mast
            };
            self.anywhere(kind, 60);
        }
        if chance(&mut self.rng, 120.0, 0.6) {
            self.anywhere(RoofKind::Hut, 30);
        }
        if chance(&mut self.rng, 150.0, 0.3) {
            self.anywhere(RoofKind::WaterTank, 30);
        }
        if chance(&mut self.rng, 150.0, 0.08) {
            self.billboard();
        }
        if chance(&mut self.rng, 300.0, 0.25) {
            self.solar();
        }
        self.zone();
        // AC units in short rows in the zones.
        let rows = ((area / AC_ROW_AREA) * f64::from(self.rng.range(0.6, 1.4)))
            .round()
            .clamp(1.0, MOST_AC_ROWS);
        for k in 0..rows as usize {
            let duct = k < 2 && chance(&mut self.rng, 150.0, 0.4);
            self.ac_row(duct);
        }
        let vents = ((area / VENT_AREA) * f64::from(self.rng.range(0.5, 1.5))).round() as usize;
        for _ in 0..vents {
            let kind = if self.rng.unit() < 0.6 {
                RoofKind::Vent
            } else {
                RoofKind::Cowl
            };
            if self.rng.unit() < VENTS_ZONED {
                self.zoned(kind, 12);
            } else {
                self.anywhere(kind, 12);
            }
        }
        if chance(&mut self.rng, 60.0, 0.35) {
            self.anywhere(RoofKind::Antenna, 20);
        }
        if chance(&mut self.rng, 60.0, 0.25) {
            self.anywhere(RoofKind::Dish, 20);
        }
        if chance(&mut self.rng, 200.0, 0.3) {
            self.skylights();
        }
    }

    /// Whether `kind` facing `facing` fits at `at`: every cell under it and
    /// its edge clearance this roof's, none under it or its gap taken.
    fn fits(&self, kind: RoofKind, at: [f64; 2], facing: [f64; 2]) -> bool {
        let h = half(kind, facing);
        let reach = h[0].hypot(h[1]) + PAD_CLEAR;
        if self
            .pads
            .iter()
            .any(|p| (p[0] - at[0]).hypot(p[1] - at[1]) < reach)
        {
            return false;
        }
        let ours = self
            .map
            .cells_in(
                [at[0] - h[0] - EDGE_CLEAR, at[1] - h[1] - EDGE_CLEAR],
                [at[0] + h[0] + EDGE_CLEAR, at[1] + h[1] + EDGE_CLEAR],
            )
            .all(|i| i.is_some_and(|i| self.map.roof[i] as usize == self.index));
        ours && self
            .map
            .cells_in(
                [at[0] - h[0] - GAP, at[1] - h[1] - GAP],
                [at[0] + h[0] + GAP, at[1] + h[1] + GAP],
            )
            .all(|i| i.is_some_and(|i| !self.taken[i]))
    }

    /// Stand `kind` at `at` if it fits.
    fn put(&mut self, kind: RoofKind, at: [f64; 2], facing: [f64; 2]) -> bool {
        if !self.fits(kind, at, facing) {
            return false;
        }
        let h = half(kind, facing);
        let cells: Vec<usize> = self
            .map
            .cells_in([at[0] - h[0], at[1] - h[1]], [at[0] + h[0], at[1] + h[1]])
            .flatten()
            .collect();
        for i in cells {
            self.taken[i] = true;
        }
        self.out.push(RoofPlacement {
            at,
            y: self.roof.height,
            facing,
            kind,
            variant: self.rng.below(1 << 16),
            roof: self.index,
            scale: kind.scale(),
        });
        true
    }

    fn axis(&mut self) -> [f64; 2] {
        AXES[self.rng.below(4) as usize]
    }

    /// A random cell's centre on this roof.
    fn spot(&mut self) -> [f64; 2] {
        let cells = &self.roof.cells;
        self.map
            .centre(cells[self.rng.below(cells.len() as u32) as usize])
    }

    /// `kind` at the first of `tries` random spots it fits.
    fn anywhere(&mut self, kind: RoofKind, tries: usize) -> Option<([f64; 2], [f64; 2])> {
        for _ in 0..tries {
            let at = self.spot();
            let facing = self.axis();
            if self.put(kind, at, facing) {
                return Some((at, facing));
            }
        }
        None
    }

    /// Lay out the roof's plant zones inside the box round it.
    fn zone(&mut self) {
        let area = self.roof.area();
        let count = 1 + ZONE_AREAS.iter().filter(|&&a| area >= a).count();
        let (min, max) = (self.roof.min, self.roof.max);
        for _ in 0..count {
            let mut low = [0.0; 2];
            let mut high = [0.0; 2];
            for axis in 0..2 {
                let span = max[axis] - min[axis];
                let side = (span * f64::from(self.rng.range(ZONE_SHARE[0], ZONE_SHARE[1])))
                    .max(LEAST_ZONE)
                    .min(span - 200.0)
                    .max(0.0);
                low[axis] =
                    min[axis] + 100.0 + (span - 200.0 - side).max(0.0) * f64::from(self.rng.unit());
                high[axis] = low[axis] + side;
            }
            let axis = self.rng.below(2) as usize;
            self.zones.push(Zone { low, high, axis });
        }
    }

    /// `kind` at the first of `tries` random spots in one zone it fits,
    /// facing either way along the zone's axis.
    fn zoned(&mut self, kind: RoofKind, tries: usize) -> Option<([f64; 2], [f64; 2])> {
        if self.zones.is_empty() {
            return self.anywhere(kind, tries);
        }
        let zone = &self.zones[self.rng.below(self.zones.len() as u32) as usize];
        let (low, high, axis) = (zone.low, zone.high, zone.axis);
        for _ in 0..tries {
            let snap = |v: f64, origin: f64| origin + (((v - origin) / CELL).floor() + 0.5) * CELL;
            let at = [
                snap(
                    low[0] + (high[0] - low[0]) * f64::from(self.rng.unit()),
                    self.map.origin[0],
                ),
                snap(
                    low[1] + (high[1] - low[1]) * f64::from(self.rng.unit()),
                    self.map.origin[1],
                ),
            ];
            let facing = AXES[axis + 2 * self.rng.below(2) as usize];
            if self.put(kind, at, facing) {
                return Some((at, facing));
            }
        }
        None
    }

    /// One to four AC units side by side in a zone, and perhaps a duct run
    /// from the row's back.
    fn ac_row(&mut self, duct: bool) {
        let kind = if self.rng.unit() < 0.65 {
            RoofKind::AcSmall
        } else {
            RoofKind::AcLarge
        };
        let Some((first, facing)) = self.zoned(kind, 12) else {
            return;
        };
        let across = [-facing[1], facing[0]];
        let step = kind.size()[1] + GAP + 10.0;
        let more = self.rng.below(4);
        let mut last = first;
        for k in 1..=more {
            let at = [
                first[0] + across[0] * step * f64::from(k),
                first[1] + across[1] * step * f64::from(k),
            ];
            if !self.put(kind, at, facing) {
                break;
            }
            last = at;
        }
        if duct {
            // From the middle of the row's back, away from its fronts.
            let mid = [(first[0] + last[0]) * 0.5, (first[1] + last[1]) * 0.5];
            let back = [-facing[0], -facing[1]];
            let piece = RoofKind::Duct.size()[0];
            let out = kind.size()[0] * 0.5 + GAP + 10.0 + piece * 0.5;
            let pieces = 2 + self.rng.below(5);
            for k in 0..pieces {
                let d = out + piece * f64::from(k);
                if !self.put(
                    RoofKind::Duct,
                    [mid[0] + back[0] * d, mid[1] + back[1] * d],
                    back,
                ) {
                    break;
                }
            }
        }
    }

    /// Two to five rows of solar panels, one to three panels each.
    fn solar(&mut self) {
        let Some((first, facing)) = self.anywhere(RoofKind::Solar, 20) else {
            return;
        };
        let across = [-facing[1], facing[0]];
        let [depth, width] = RoofKind::Solar.size();
        let panels = 1 + self.rng.below(3);
        let rows = 2 + self.rng.below(4);
        for row in 0..rows {
            for panel in 0..panels {
                if row == 0 && panel == 0 {
                    continue;
                }
                let back = (depth + 80.0) * f64::from(row);
                let side = (width + GAP + 10.0) * f64::from(panel);
                let at = [
                    first[0] - facing[0] * back + across[0] * side,
                    first[1] - facing[1] * back + across[1] * side,
                ];
                self.put(RoofKind::Solar, at, facing);
            }
        }
    }

    /// Two to four skylights in a line.
    fn skylights(&mut self) {
        let Some((first, facing)) = self.anywhere(RoofKind::Skylight, 20) else {
            return;
        };
        let step = RoofKind::Skylight.size()[0] + 120.0;
        for k in 1..=1 + self.rng.below(3) {
            let d = step * f64::from(k);
            if !self.put(
                RoofKind::Skylight,
                [first[0] + facing[0] * d, first[1] + facing[1] * d],
                facing,
            ) {
                break;
            }
        }
    }

    /// A billboard frame along an edge that drops away, facing out over it.
    fn billboard(&mut self) {
        let map = self.map;
        let mut edges = Vec::new();
        for &i in &self.roof.cells {
            let (column, row) = ((i % map.columns) as i64, (i / map.columns) as i64);
            for axis in AXES {
                let (c, r) = (column + axis[0] as i64, row + axis[1] as i64);
                if c < 0 || r < 0 || c >= map.columns as i64 || r >= map.rows as i64 {
                    continue;
                }
                let j = (r as usize) * map.columns + c as usize;
                if map.top[j] < self.roof.height - BILLBOARD_DROP {
                    edges.push((i, axis));
                }
            }
        }
        if edges.is_empty() {
            return;
        }
        let inset = EDGE_CLEAR + RoofKind::Billboard.size()[0] * 0.5 + 1.0;
        for _ in 0..30 {
            let (i, out) = edges[self.rng.below(edges.len() as u32) as usize];
            let c = map.centre(i);
            let at = [c[0] - out[0] * inset, c[1] - out[1] * inset];
            if self.put(RoofKind::Billboard, at, out) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_hides_what_stands_on_it_from_below_and_not_from_afar() {
        // A 20 x 20 m roof 30 m up; a prop 2 m tall 5 m in from its west
        // edge; an eye 10 m up.
        let occ = Occluder {
            min: [0.0, 0.0],
            max: [2_000.0, 2_000.0],
            height: 3_000.0,
        };
        let top = [500.0, 3_200.0, 1_000.0];
        // Beside the building: the edge 20 m above the eye, 5 m short of the
        // prop, which rises only 2 m over it.
        assert!(hidden([-1_000.0, 1_000.0, 1_000.0], &occ, top));
        // From a kilometre the sightline is nearly level: it crosses the
        // edge at 31.9 m, over the roof, and the prop shows.
        assert!(!hidden([-100_000.0, 1_000.0, 1_000.0], &occ, top));
        // From above the roof, or over it, or from a tower beside it: seen.
        assert!(!hidden([-1_000.0, 3_500.0, 1_000.0], &occ, top));
        assert!(!hidden([1_000.0, 1_000.0, 1_000.0], &occ, top));
        // The eye level with the edge less the margin sees over it.
        assert!(!hidden([-1_000.0, 2_960.0, 1_000.0], &occ, top));
        // A mast 30 m tall 5 m in: from 20 m out its top shows over the edge.
        let mast = [500.0, 6_000.0, 1_000.0];
        assert!(!hidden([-2_000.0, 1_000.0, 1_000.0], &occ, mast));
        // A point off the roof is not this roof's to hide.
        assert!(!hidden(
            [-1_000.0, 1_000.0, 1_000.0],
            &occ,
            [2_500.0, 3_200.0, 1_000.0]
        ));
    }

    #[test]
    fn an_l_shaped_roof_hides_nothing_and_a_tier_top_takes_its_building() {
        // An L: two boxes 10 m up, one 30 x 10 m, one 10 x 30 m.
        let mut tris = building([0.0, 0.0], [3_000.0, 1_000.0], 1_000.0);
        tris.extend(building([0.0, 1_000.0], [1_000.0, 3_000.0], 1_000.0));
        let map = RoofMap::find(&tris, [-200.0, -200.0], [3_200.0, 3_200.0]);
        assert_eq!(map.roofs.len(), 1);
        assert_eq!(occluders(&map, &[]), vec![None]);
        // A big box roof with tiers: every roof's occluder the building's.
        let tris = building([0.0, 0.0], [6_000.0, 6_000.0], 3_000.0);
        let mut map = RoofMap::find(&tris, [-200.0, -200.0], [6_200.0, 6_200.0]);
        let tiers = place_tiers("occluders", &mut map, &[], TIER_VERSION);
        assert!(!tiers.is_empty());
        let occ = occluders(&map, &tiers);
        let building = Occluder {
            min: [0.0, 0.0],
            max: [6_000.0, 6_000.0],
            height: 3_000.0,
        };
        assert!(occ.iter().all(|o| *o == Some(building)), "{occ:?}");
    }

    /// A box building: its roof at `height` over `[low, high]`, and its four
    /// walls.
    fn building(low: [f64; 2], high: [f64; 2], height: f64) -> Vec<[[f64; 3]; 3]> {
        let p = |x: f64, y: f64, z: f64| [x, y, z];
        let (a, b, c, d) = (
            p(low[0], height, low[1]),
            p(high[0], height, low[1]),
            p(high[0], height, high[1]),
            p(low[0], height, high[1]),
        );
        let ground = |q: [f64; 3]| [q[0], 0.0, q[2]];
        let mut out = vec![[a, b, c], [a, c, d]];
        for (s, e) in [(a, b), (b, c), (c, d), (d, a)] {
            out.push([ground(s), ground(e), e]);
            out.push([ground(s), e, s]);
        }
        out
    }

    // `a_box_buildings_roof_is_one_roof_of_its_area` and
    // `a_pitched_roof_and_a_low_one_are_no_roofs` live in mercs-terrain's
    // roofs.rs, whose `RoofMap::find` this module re-exports (the tests'
    // audit, 2026-12-08: the two copies here were byte for byte the same).

    #[test]
    fn a_parapet_is_its_own_roof_and_nothing_crosses_it() {
        // A 30 x 30 m roof at 12 m with a rim 1 m wide standing 1 m higher.
        let mut tris = building([0.0, 0.0], [3_000.0, 3_000.0], 1_200.0);
        for (low, high) in [
            ([0.0, 0.0], [3_000.0, 100.0]),
            ([0.0, 2_900.0], [3_000.0, 3_000.0]),
            ([0.0, 0.0], [100.0, 3_000.0]),
            ([2_900.0, 0.0], [3_000.0, 3_000.0]),
        ] {
            tris.extend(building(low, high, 1_300.0).into_iter().take(2));
        }
        let mut map = RoofMap::find(&tris, [-500.0, -500.0], [3_500.0, 3_500.0]);
        let main = map
            .roofs
            .iter()
            .position(|r| (r.height - 1_200.0).abs() < 1.0)
            .unwrap();
        assert!((map.roofs[main].area() - 28.0 * 28.0 * 1.0e4).abs() < 1.0);
        let found = map.roofs.len();
        let props = place("test", &mut map, &[]);
        assert!(!props.is_empty());
        for p in &props {
            // On the main roof or on a tier raised from it.
            assert!(p.roof == main || p.roof >= found, "{p:?}");
            let h = p.half();
            assert!(p.at[0] - h[0] >= 100.0 + EDGE_CLEAR - CELL, "{p:?}");
            assert!(p.at[0] + h[0] <= 2_900.0 - EDGE_CLEAR + CELL, "{p:?}");
            assert!(p.at[1] - h[1] >= 100.0 + EDGE_CLEAR - CELL, "{p:?}");
            assert!(p.at[1] + h[1] <= 2_900.0 - EDGE_CLEAR + CELL, "{p:?}");
        }
    }

    #[test]
    fn props_stand_apart_scale_with_area_and_repeat() {
        let mut tris = building([0.0, 0.0], [1_000.0, 800.0], 900.0);
        tris.extend(building([3_000.0, 0.0], [7_000.0, 4_000.0], 2_400.0));
        let found = RoofMap::find(&tris, [-200.0, -200.0], [7_200.0, 4_200.0]);
        let mut map = found.clone();
        let props = place("bet1scn1", &mut map, &[]);
        assert_eq!(props, place("BET1SCN1", &mut found.clone(), &[]));
        let on = |roof: usize| props.iter().filter(|p| p.roof == roof).count();
        let small = found.roofs.iter().position(|r| r.height < 1_000.0).unwrap();
        let big = 1 - small;
        assert!(
            on(big) > 3 * on(small).max(1),
            "{} against {}",
            on(big),
            on(small)
        );
        // Apart on one roof: a tier and the clutter beside it on its roof
        // alike (what stands on a tier's top is on another roof).
        for (k, a) in props.iter().enumerate() {
            for b in props[k + 1..].iter().filter(|b| b.roof == a.roof) {
                let (ha, hb) = (a.half(), b.half());
                let apart = (a.at[0] - b.at[0]).abs() >= ha[0] + hb[0] - CELL
                    || (a.at[1] - b.at[1]).abs() >= ha[1] + hb[1] - CELL;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn a_landmark_stands_only_on_a_big_roof() {
        // 120 roofs of 30 x 30 m and 60 of 40 x 40 m: the median 900 m², so
        // big is 1,125 m² and up, the larger alone.
        let mut tris = Vec::new();
        for k in 0..60 {
            let x = f64::from(k) * 5_000.0;
            tris.extend(building([x, 0.0], [x + 3_000.0, 3_000.0], 3_000.0));
            tris.extend(building([x, 4_000.0], [x + 3_000.0, 7_000.0], 3_000.0));
            tris.extend(building([x, 8_000.0], [x + 4_000.0, 12_000.0], 3_000.0));
        }
        let mut map = RoofMap::find(&tris, [0.0, 0.0], [300_000.0, 13_000.0]);
        assert!(
            (big_area(&map, &[]) - 900.0e4 * BIG_OVER_MEDIAN).abs() < 1.0,
            "{}",
            big_area(&map, &[])
        );
        let areas: Vec<f64> = map.roofs.iter().map(Roof::area).collect();
        let props = place("landmarks", &mut map, &[]);
        let landmarks: Vec<_> = props.iter().filter(|p| p.kind.landmark()).collect();
        assert!(
            !landmarks.is_empty() && landmarks.len() < 20,
            "{}",
            landmarks.len()
        );
        for p in landmarks {
            assert!(areas[p.roof] >= 1_600.0e4 - 1.0, "{p:?}");
        }
    }

    #[test]
    fn a_tier_raises_its_cells_into_a_roof_its_clutter_stands_on() {
        // Big roofs, so tiers come; each tier's top a roof at its height.
        let mut tris = Vec::new();
        for k in 0..12 {
            let x = f64::from(k) * 8_000.0;
            tris.extend(building([x, 0.0], [x + 6_000.0, 6_000.0], 3_000.0));
        }
        let mut map = RoofMap::find(&tris, [0.0, 0.0], [96_000.0, 6_000.0]);
        let found = map.roofs.len();
        let props = place("tiers", &mut map, &[]);
        let tiers: Vec<_> = props.iter().filter(|p| p.kind.tier().is_some()).collect();
        assert!(tiers.len() >= 12, "{}", tiers.len());
        assert!(map.roofs.len() >= found + tiers.len());
        // Each tier's top a roof of its footprint at its height (found by its
        // footprint: its centre may hold a tier of its own).
        for t in &tiers {
            let height = t.y + t.kind.tier().unwrap() * t.scale;
            let h = t.half();
            let raised = map
                .roofs
                .iter()
                .position(|r| r.min == [t.at[0] - h[0], t.at[1] - h[1]])
                .unwrap();
            assert!(raised >= found, "{t:?}");
            assert!((map.roofs[raised].height - height).abs() < 1e-6, "{t:?}");
            for &i in &map.roofs[raised].cells {
                assert!((map.top[i] - height).abs() < 1e-6);
            }
        }
        // Something stands on a tier, at its top.
        let on_tiers: Vec<_> = props.iter().filter(|p| p.roof >= found).collect();
        assert!(!on_tiers.is_empty());
        for p in on_tiers {
            assert!((p.y - map.roofs[p.roof].height).abs() < 1e-6, "{p:?}");
        }
        // A machine room on a setback or a wide plinth: a stepped pair.
        assert!(
            props
                .iter()
                .any(|p| p.kind.tier().is_some() && p.roof >= found),
            "no stepped pair"
        );
    }

    #[test]
    fn a_roof_under_fifteen_metres_takes_no_clutter() {
        let mut tris = building([0.0, 0.0], [2_000.0, 2_000.0], 1_000.0);
        tris.extend(building([4_000.0, 0.0], [6_000.0, 2_000.0], 3_000.0));
        let map = RoofMap::find(&tris, [-200.0, -200.0], [6_200.0, 2_200.0]);
        let props = clutter("low", &map, &[], &[], &[]);
        assert!(!props.is_empty());
        assert!(
            props
                .iter()
                .all(|p| map.roofs[p.roof].height >= LEAST_DRESSED_HEIGHT),
            "clutter on the 10 m roof"
        );
    }

    #[test]
    fn a_bare_roof_takes_no_clutter() {
        let mut tris = building([0.0, 0.0], [2_000.0, 2_000.0], 3_000.0);
        tris.extend(building([4_000.0, 0.0], [6_000.0, 2_000.0], 3_000.0));
        let map = RoofMap::find(&tris, [-200.0, -200.0], [6_200.0, 2_200.0]);
        assert_eq!(map.roofs.len(), 2);
        let props = clutter("bare", &map, &[], &[], &[0]);
        assert!(!props.is_empty());
        assert!(
            props.iter().all(|p| p.roof == 1),
            "clutter on the bare roof"
        );
    }

    #[test]
    fn a_pad_keeps_its_roof_free_of_tiers_and_its_ground_clear() {
        let tris = building([0.0, 0.0], [6_000.0, 6_000.0], 3_000.0);
        let mut map = RoofMap::find(&tris, [-200.0, -200.0], [6_200.0, 6_200.0]);
        let pad = [3_000.0, 3_000.0];
        let props = place("pad", &mut map, &[pad]);
        assert!(!props.is_empty(), "detail props still stand");
        for p in &props {
            assert!(p.kind.tier().is_none(), "{p:?}");
            assert!(
                (p.at[0] - pad[0]).hypot(p.at[1] - pad[1]) >= PAD_CLEAR,
                "{p:?}"
            );
        }
    }
}
