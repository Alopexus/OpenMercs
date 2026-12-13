//! **The city's street props** (stage 3 of `docs/PLAN_CITY_UPLIFT.md`,
//! Enhanced): lamps, parked cars, furniture and the blocks' lots, where
//! `mercs_dressing::urban::place` puts them on the city slab, drawn as the
//! dressing's fifth layer ([`super::URBAN`]) from the package stage 2 made
//! (`tools/blender_city/package_props.py`, format [`FORMAT`]).
//!
//! **Drawn only**, as the rest of the dressing: no collider, nothing the AI
//! reads (the owner, 2026-10-28: "crushed underfoot"). **They break** all
//! the same ([`Style`], [`strike`]), as the plan's stage 2 has it: a
//! vehicle, a container, a tank, a cabin or a tent becomes its wreck
//! (crushed by a body, keeping its paint; burnt by a shot, darkened, under
//! fire and smoke); a lamp, a sign, a tree, a bollard, a fence or a pipe
//! rack topples, as a tree does, and lies flat; anything else shatters into
//! the biome's rock chunks in its own colours, as a rock does.
//!
//! **Shipped among the remade packages** ([`PACKAGE`], `city-props` in
//! `assets/remake` and in a client package's `remake/`, ADR 0173), so a
//! flight under Enhanced draws them with no lever; Classic draws no
//! dressing at all (`super::prepare`). [`LEVER`]
//! (`MERCS_DRESSING_URBAN=<folder>|off`) still names another folder, or
//! none. Placed on the scenes in [`SCENES`] only, bet1 first.
//!
//! **Each copy** takes one of its kind's designs (a car one of six) by its
//! placement's variant, turns its front (the model's `+x`) onto the
//! placement's facing, and a painted one (the vehicles, the containers)
//! takes a colour from the stage 2 review's palettes, its bake being
//! neutral.
//!
//! **The roofs** (layer 3): a second package ([`ROOF_PACKAGE`],
//! `city-roofs`, beside the first; [`ROOF_LEVER`] for another folder or
//! none; `package_props.py --roofs`, format [`ROOF_FORMAT`]), read the same
//! way into the same layer, its props stood on the roofs
//! `mercs_dressing::roofs` finds in the drawn world and dresses. Only beside
//! the street props; a roof prop breaks as a street prop does, by its
//! package's wreck or its kind's style.

use super::breakage::{self, Break, Breakage, Cause};
use super::{
    CELL, Cell, OwnedMesh, PropDraw, Standing, URBAN, axes, cutout_chain, mix, pack, rubble, unit,
};
use crate::hardware::instanced::InstancedMaterial;
use crate::hardware::world_materials::Map;
use mercs_dressing::roofs::{Occluder, RoofKind, RoofPlacement};
use mercs_dressing::scatter::Layer;
use mercs_dressing::urban::{EdgePlacement, UrbanKind, UrbanPlacement};
use mercs_terrain::mask::Footprint;
use mercs_terrain::streets::StreetFace;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// `MERCS_DRESSING_URBAN=<folder>|off`: the street props' package from
/// another folder, or none; unset, the shipped one ([`PACKAGE`]).
pub const LEVER: &str = "MERCS_DRESSING_URBAN";

/// **The street props' package among the remade packages**
/// (`crate::remake::root`): `tools/blender_city/package_props.py`'s of
/// 2026-10-28, copied from the share's `imports/remake/world/city1/props-20261028`
/// (ADR 0173).
pub const PACKAGE: &str = "city-props";

/// The package's manifest format.
pub const FORMAT: &str = "mercs-dressing-urban/1";

/// `MERCS_DRESSING_ROOFS=<folder>|off`: the roof props' package (layer 3)
/// from another folder, or none; unset, the shipped one
/// ([`ROOF_PACKAGE`]). Read only beside the street props.
pub const ROOF_LEVER: &str = "MERCS_DRESSING_ROOFS";

/// **The roof props' package among the remade packages**: `package_props.py
/// --roofs`'s of 2026-10-28, from the share's `roofs-20261028` (ADR 0173).
pub const ROOF_PACKAGE: &str = "city-roofs";

/// **Where a city package is read from**: the lever's folder; none where
/// the lever says `off` (`0`, `none`, `no`, `false`); the shipped package
/// (`packaged`) where it is unset or empty.
#[must_use]
pub fn package_folder(lever: Option<&str>, packaged: impl FnOnce() -> PathBuf) -> Option<PathBuf> {
    match lever.map(str::trim).filter(|v| !v.is_empty()) {
        None => Some(packaged()),
        Some(v)
            if ["off", "0", "none", "no", "false"]
                .iter()
                .any(|w| v.eq_ignore_ascii_case(w)) =>
        {
            None
        }
        Some(v) => Some(PathBuf::from(v)),
    }
}

/// [`package_folder`] for the lever `name`, the shipped package `package`.
fn lever_folder(name: &str, package: &str) -> Option<PathBuf> {
    package_folder(std::env::var(name).ok().as_deref(), || {
        crate::remake::root().join(package)
    })
}

/// The roof package's manifest format.
pub const ROOF_FORMAT: &str = "mercs-dressing-roofs/1";

/// The roof tiers' package's manifest format (`package_props.py --tiers`).
pub const TIER_FORMAT: &str = "mercs-dressing-tiers/1";

/// **Where the roof tiers' package is**: `city-tiers` among the remade
/// packages (`crate::remake::root`), as a Mech's is, so a flight under
/// Enhanced's rule draws the tiers it stands on with no lever (ADR 0108).
#[must_use]
pub fn tier_folder() -> PathBuf {
    crate::remake::root().join("city-tiers")
}

/// The scenes given street props: bet1 first (the plan's stage 3), then
/// the night cities bet2 and bet4 for the street light (stage 4), then
/// bet3 and bet5, which stand on bet2's city (`docs/CITY_DETAILING_CENSUS.md`,
/// step 1; ADR 0173), then the desert city mcc4 and mcc7 (step 2; ADR 0180).
pub const SCENES: [&str; 7] = [
    "bet1scn1", "bet2scn1", "bet4scn1", "bet3scn1", "bet5scn1", "mcc4scn1", "mcc7scn1",
];

/// The stage 2 review's car paints, linear (`build_props.py`'s
/// `CAR_PAINTS`): off-white, gunmetal, navy, maroon, olive, sand.
const CAR_PAINTS: [[f32; 3]; 6] = [
    [0.62, 0.62, 0.60],
    [0.17, 0.18, 0.19],
    [0.05, 0.08, 0.16],
    [0.25, 0.04, 0.05],
    [0.20, 0.22, 0.12],
    [0.48, 0.42, 0.30],
];

/// Its container paints: rust, blue, green, grey.
const CONTAINER_PAINTS: [[f32; 3]; 4] = [
    [0.38, 0.12, 0.06],
    [0.07, 0.17, 0.33],
    [0.10, 0.24, 0.15],
    [0.38, 0.39, 0.38],
];

/// The neutral a painted prop is baked in, linear (`NEUTRAL`).
const NEUTRAL: [f32; 3] = [0.62, 0.62, 0.61];

/// The share of its colour a burnt wreck keeps.
pub const BURNT: f32 = 0.3;

/// Where a toppled street prop comes to rest, radians from upright: flat,
/// short of a hair so it does not sink into its ground.
pub const FLAT: f64 = 1.55;

/// **Where the planter tree breaks**, world units up its model: just over
/// its planter's 50 cm rim (`build_props.py`'s `tree`), so the planter
/// stays standing and only the tree above it topples (the owner,
/// 2026-10-28: "the planter's stay in their original location and just the
/// tree itself breaks at the trunk and topples over").
pub const PLANTER_CUT: f64 = 55.0;

/// The share of a prop's radius a body's box must reach to break it: the
/// radius bounds the prop's footprint, wider than most of it.
pub const CONTACT_SHARE: f64 = 0.7;

/// **How a street prop breaks.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// Drawn as its wreck, this prop.
    Wreck(u16),
    /// Toppled about its foot, as a tree.
    Topple,
    /// Gone into chunks of rock.
    Shatter,
    /// The planter a city tree stands in: drawn below [`PLANTER_CUT`],
    /// never broken.
    Planter,
}

impl Style {
    /// A kind's style, by its name, when it has no wreck: the tall thin ones
    /// of the street and the roofs topple, the rest shatter.
    fn of(kind: &str) -> Style {
        const TOPPLE: [&str; 11] = [
            "lamp",
            "sign",
            "tree",
            "bollard",
            "fence",
            "pipe-rack",
            "vent",
            "antenna",
            "dish",
            "billboard",
            "mast",
        ];
        if TOPPLE.contains(&kind) {
            Style::Topple
        } else {
            Style::Shatter
        }
    }
}

/// One intact street prop's breaking: its style, its footprint's radius
/// (world units), its colour (the mean of its albedo, sRGB), and whether
/// it is a run's panel (a fence), which falls across its run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Street {
    pub style: Style,
    pub radius: f64,
    pub colour: [f32; 3],
    pub panel: bool,
    /// A car or a van: a foot on it may do more than crush it ([`stomp`]).
    pub vehicle: bool,
    /// Where a toppled one breaks, world units up its model, its stump
    /// left standing; `0` for one that topples whole.
    pub stump: f64,
    /// Where its light shines from, world units in its model: a lamp's
    /// lens ([`super::street_light`]).
    pub light: Option<[f64; 3]>,
    /// Metal that topples whole, every toppling kind but the city tree: its
    /// fall is heard ([`super::metal_fall`]).
    pub metal: bool,
    /// One of the roofs' props, whose fall is heard louder than the
    /// street's ([`super::metal_fall::STREET_VOLUME`]).
    pub roof: bool,
}

/// **The street props' breaking**, by prop; and the rock their chunks are
/// drawn as: its prop, its height (world units) and its maps' mean colour.
#[derive(Debug, Default)]
pub(super) struct Breaks {
    pub props: HashMap<u16, Street>,
    pub chunk: Option<(u16, f64, [f32; 3])>,
}

impl Breaks {
    /// A chunk's tint for street prop `prop`: its colour over the rock's.
    #[must_use]
    pub fn chunk_tint(&self, prop: u16) -> [f32; 3] {
        match (self.props.get(&prop), self.chunk) {
            (Some(street), Some((_, _, rock))) => {
                std::array::from_fn(|k| (street.colour[k] / rock[k].max(0.02)).min(1.0))
            }
            _ => [1.0; 3],
        }
    }
}

/// The mean colour of an image's texels, sRGB from 0 to 1.
#[must_use]
pub(super) fn mean_colour(texels: impl Iterator<Item = [u8; 4]>) -> [f32; 3] {
    let (mut sum, mut n) = ([0.0_f64; 3], 0.0_f64);
    for t in texels {
        for k in 0..3 {
            sum[k] += f64::from(t[k]);
        }
        n += 1.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    sum.map(|v| (v / n.max(1.0) / 255.0) as f32)
}

/// A generated building in world units, including candidate roof faces.
struct CityLot {
    bounds: Footprint,
    triangles: Vec<[[f64; 3]; 3]>,
}

/// Campaign cities supply slab faces. Generated cities supply building lots.
pub struct Request {
    lots: Vec<CityLot>,
    scene: String,
    folder: PathBuf,
    faces: Vec<StreetFace>,
    roofs: Option<(PathBuf, Vec<[[f64; 3]; 3]>)>,
}

impl Request {
    /// The package's folder.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The slab's faces the props are placed on (the placement tests'
    /// census, ADR 0180).
    #[cfg(test)]
    #[must_use]
    pub fn faces(&self) -> &[StreetFace] {
        &self.faces
    }

    /// Every street prop among the structures' footprints.
    #[must_use]
    pub fn placements(&self, structures: &[Footprint]) -> Vec<UrbanPlacement> {
        if !self.lots.is_empty() {
            return frontage(&self.lots, structures);
        }
        mercs_dressing::urban::place(&self.scene, &self.faces, structures)
    }

    /// The city's edge among the structures' footprints
    /// (`mercs_dressing::urban::edge`).
    #[must_use]
    pub fn edge(&self, structures: &[Footprint]) -> Vec<EdgePlacement> {
        mercs_dressing::urban::edge(&self.scene, &self.faces, structures)
    }

    /// The roof package's folder, when asked for.
    #[must_use]
    pub fn roof_folder(&self) -> Option<&Path> {
        self.roofs.as_ref().map(|(folder, _)| folder.as_path())
    }

    /// **Every roof's clutter**: on the tiered roofs of `tiers` (the
    /// simulation's layout, under Enhanced's rule) where given, their tops
    /// and the pads' clearance among them; else on the roofs found over the
    /// slab's box and 30 m round it (`mercs_dressing::roofs`) that stand
    /// over the city's blocks (`mercs_terrain::roofs::off_the_blocks`, as
    /// the tiers' layout 4); none unasked.
    /// The tiers themselves are not among them: [`stand_tiers`] stands them.
    /// With them, each roof's occluder (`mercs_dressing::roofs::occluders`,
    /// by `RoofPlacement::roof`): the building that hides it from below.
    #[must_use]
    pub fn roof_placements(
        &self,
        tiers: Option<&mercs_app::roof_tiers::Layout>,
    ) -> (Vec<RoofPlacement>, Vec<Option<Occluder>>) {
        let Some((_, triangles)) = &self.roofs else {
            return (Vec::new(), Vec::new());
        };
        if let Some(layout) = tiers {
            let placements = mercs_dressing::roofs::clutter(
                &self.scene,
                &layout.map,
                &layout.tiers,
                &layout.pads,
                &layout.bare,
            )
            .into_iter()
            .filter(|p| p.kind.tier_kind().is_none())
            .collect();
            let occluders = mercs_dressing::roofs::occluders(&layout.map, &layout.tiers);
            return (placements, occluders);
        }
        if !self.lots.is_empty() {
            // A map per building keeps memory bounded even when two city
            // resources are kilometres apart. Preserve each occluder's index.
            let mut all = Vec::new();
            let mut hidden = Vec::new();
            for (index, lot) in self.lots.iter().enumerate() {
                let map = mercs_dressing::roofs::RoofMap::find(
                    &lot.triangles,
                    lot.bounds.min.map(|v| v - 200.0),
                    lot.bounds.max.map(|v| v + 200.0),
                );
                let name = format!("{}-{index}", self.scene);
                for mut p in mercs_dressing::roofs::clutter(&name, &map, &[], &[], &[]) {
                    p.roof += hidden.len();
                    all.push(p);
                }
                hidden.extend(mercs_dressing::roofs::occluders(&map, &[]));
            }
            return (all, hidden);
        }
        let (low, high) = slab_box(&self.faces);
        let map = mercs_dressing::roofs::RoofMap::find(triangles, low, high);
        // The tiers come with the simulation's rule (ADR 0108), not here;
        // the clutter keeps to the city's blocks as the tiers' layout 4
        // does (ADR 0180): mcc4's base and the structure west of it stand
        // in the slab's box.
        let off = mercs_terrain::roofs::off_the_blocks(&map, &self.faces);
        (
            mercs_dressing::roofs::clutter(&self.scene, &map, &[], &[], &off),
            mercs_dressing::roofs::occluders(&map, &[]),
        )
    }
}

/// The slab's box and 30 m round it, `[x, z]`.
fn slab_box(faces: &[StreetFace]) -> ([f64; 2], [f64; 2]) {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in faces.iter().flat_map(|face| &face.corners) {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    (
        [low[0] - 3_000.0, low[1] - 3_000.0],
        [high[0] + 3_000.0, high[1] + 3_000.0],
    )
}

/// **The city's edge's sizes** over their library's: the hedge's shrubs,
/// and the trees (the biome's broadleaves, 13 to 15 m, to 8 to 13 m).
pub const HEDGE_SCALE: [f64; 2] = [1.0, 1.35];
pub const EDGE_TREE_SCALE: [f64; 2] = [0.6, 0.9];

/// **The desert's dry snags as the edge's trees** (the owner, 2026-11-09:
/// "add the snag"), over their library's 4 to 7 m: 4.4 to 11 m, as tall
/// as the grassland's edge trees stand at their largest.
pub const EDGE_SNAG_SCALE: [f64; 2] = [1.1, 1.6];

/// The biome's props that make the city's edge: its shrubs for the hedge,
/// its broadleaves (or, planted hot, its dry snags) for the trees, at
/// `tree_scale`. The shrubs also plant [`Planting`]'s planters that take no
/// tree.
pub(super) struct Edge<'a> {
    pub placements: &'a [EdgePlacement],
    pub shrubs: &'a [u16],
    pub trees: &'a [u16],
    pub tree_scale: [f64; 2],
}

/// `MERCS_DRESSING_PLANTING=temperate|hot`: **how the city is planted**
/// ([`Planting`], ADR 0180 as amended). Unset (or another word), by the
/// biome: the desert's city hot, every other as bet1 to bet5 were flown;
/// `temperate` plants the desert's city as round twelve did (a tree in
/// every planter, no edge trees: the control), `hot` every city as the
/// desert's.
pub const PLANTING_LEVER: &str = "MERCS_DRESSING_PLANTING";

/// **How a city's planters and edge are planted.** `tree_share` of the
/// planters (by a draw of each one's own) take a city tree, the rest one of
/// the biome's shrubs on the planter's soil, or, with `succulents`, a few
/// of the desert city's succulents ([`sow`]); the trees' leaves take
/// `leaves`' colours ([`leaves`]); `snags`: where the biome has no
/// broadleaf, the edge's trees are its dry snags ([`EDGE_SNAG_SCALE`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Planting {
    pub tree_share: f64,
    pub leaves: &'static [([f32; 3], f64)],
    pub snags: bool,
    pub succulents: bool,
}

impl Planting {
    /// bet1 to bet5's, as flown and approved (and round twelve's desert
    /// city): a tree in every planter, the city's leaf colours ([`LEAVES`]);
    /// the edge's trees the biome's broadleaves alone.
    pub const TEMPERATE: Planting = Planting {
        tree_share: 1.0,
        leaves: &LEAVES,
        snags: false,
        succulents: false,
    };

    /// **The desert city's** (mcc4 and mcc7; the owner, 2026-11-09: "a lot
    /// of trees in the city on this map ... less green trees ... perhaps
    /// even some succulent type plants in the planters"): a tree in half the
    /// planters (round twelve's proposal, for the 960's street fight too),
    /// the rest planted with succulents ([`sow`]; the orchestrator's choice
    /// of the proposal in `notes\questions.md`, round thirteen: a rosette
    /// recipe in code), the hot climate's leaf colours ([`HOT_LEAVES`]), and
    /// the desert's dry snags as the edge's trees, the scrub hedge beneath
    /// them. Without the succulents' package, the desert's scrub.
    pub const HOT: Planting = Planting {
        tree_share: 0.5,
        leaves: &HOT_LEAVES,
        snags: true,
        succulents: true,
    };

    /// The planting [`PLANTING_LEVER`] chooses for a city on the desert
    /// (`desert`) or not.
    #[must_use]
    pub fn of(lever: Option<&str>, desert: bool) -> Planting {
        match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("temperate") => Self::TEMPERATE,
            Some("hot") => Self::HOT,
            _ if desert => Self::HOT,
            _ => Self::TEMPERATE,
        }
    }

    /// [`Planting::of`] the process's lever.
    #[must_use]
    pub fn chosen(desert: bool) -> Planting {
        Self::of(std::env::var(PLANTING_LEVER).ok().as_deref(), desert)
    }

    /// Whether a planter whose draw is `u` (0 to 1) takes a tree: every
    /// one under [`Planting::TEMPERATE`].
    #[must_use]
    pub fn treed(&self, u: f64) -> bool {
        u < self.tree_share
    }

    /// Its name, for the log.
    #[must_use]
    pub fn name(&self) -> &'static str {
        if *self == Self::HOT {
            "hot"
        } else if *self == Self::TEMPERATE {
            "temperate"
        } else {
            "custom"
        }
    }
}

/// Scenery areas retain their resource names in the generated closure.
/// Restrict clutter to their buildings. The objective, ruins and terrain
/// elsewhere in the world must never acquire a roof.
pub fn generated(scene: &str, world: &mercs_app::world::MissionWorld) -> Option<Request> {
    let folder = lever_folder(LEVER, PACKAGE)?;
    let mut lots = Vec::new();
    let mut runs: Vec<_> = world
        .placement_faces
        .iter()
        .filter(|((resource, _), _)| matches!(resource.as_str(), "CITY1" | "CITY2" | "TRANCITY"))
        .collect();
    runs.sort_by_key(|(key, _)| *key);
    for (_, run) in runs {
        let mut bounds = Footprint {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
        };
        let mut triangles = Vec::new();
        for face in &world.faces[run.clone()] {
            let points = face.live_positions();
            for p in points {
                for (i, v) in [f64::from(p.x), f64::from(p.z)].into_iter().enumerate() {
                    bounds.min[i] = bounds.min[i].min(v);
                    bounds.max[i] = bounds.max[i].max(v);
                }
            }
            for i in 2..points.len() {
                let t = [points[0], points[i - 1], points[i]]
                    .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)]);
                if t.iter()
                    .all(|p| p[1] >= mercs_dressing::roofs::LEAST_HEIGHT)
                {
                    triangles.push(t);
                }
            }
        }
        if !triangles.is_empty()
            && (0..2).all(|i| (600.0..=50_000.0).contains(&(bounds.max[i] - bounds.min[i])))
        {
            lots.push(CityLot { bounds, triangles });
        }
    }
    if lots.is_empty() {
        return None;
    }
    println!("dressing: {} generated city buildings", lots.len());
    Some(Request {
        scene: scene.to_owned(),
        folder,
        faces: Vec::new(),
        lots,
        roofs: lever_folder(ROOF_LEVER, ROOF_PACKAGE).map(|dir| (dir, Vec::new())),
    })
}

/// Keep the middle of the gap between buildings open. Use a repeating
/// sequence along the longest wall, 3 m out from the façade.
fn frontage(lots: &[CityLot], structures: &[Footprint]) -> Vec<UrbanPlacement> {
    let mut out: Vec<UrbanPlacement> = Vec::new();
    let kinds = [
        UrbanKind::Lamp,
        UrbanKind::Tree,
        UrbanKind::Bench,
        UrbanKind::Planter,
    ];
    for (index, lot) in lots.iter().enumerate() {
        let Footprint { min, max } = lot.bounds;
        let axis = usize::from(max[1] - min[1] > max[0] - min[0]);
        let cross = 1 - axis;
        let count = ((max[axis] - min[axis]) / 1200.0).ceil() as usize;
        for slot in 0..count {
            let mut at = min;
            at[axis] += (max[axis] - min[axis]) * (slot as f64 + 0.5) / count as f64;
            let mut facing = [0.0; 2];
            if index % 2 == 0 {
                at[cross] -= 300.0;
                facing[cross] = -1.0;
            } else {
                at[cross] = max[cross] + 300.0;
                facing[cross] = 1.0;
            }
            let near = |b: &Footprint| {
                (0..2).all(|i| at[i] >= b.min[i] - 250.0 && at[i] <= b.max[i] + 250.0)
            };
            if structures.iter().any(near)
                || lots.iter().any(|l| near(&l.bounds))
                || out
                    .iter()
                    .any(|p| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) < 500.0)
            {
                continue;
            }
            out.push(UrbanPlacement {
                at,
                facing,
                kind: kinds[(index + slot) % kinds.len()],
                variant: (index as u32).wrapping_mul(31).wrapping_add(slot as u32),
                abandoned: false,
            });
        }
    }
    out
}

/// **The street props a scene takes**, or `None` (said why): a scene in
/// [`SCENES`], the package's folder ([`package_folder`]), and a slab.
#[must_use]
pub fn request(scene: &str, world: &mercs_app::world::MissionWorld) -> Option<Request> {
    if !SCENES.iter().any(|s| s.eq_ignore_ascii_case(scene)) {
        println!("dressing: no street props for {scene} (only {SCENES:?} for now)");
        return None;
    }
    let Some(folder) = lever_folder(LEVER, PACKAGE) else {
        println!("dressing: no street props for {scene} ({LEVER}=off)");
        return None;
    };
    let faces = street_faces(world);
    if faces.is_empty() {
        println!("dressing: no street props for {scene}: no city slab found");
        return None;
    }
    let roofs = lever_folder(ROOF_LEVER, ROOF_PACKAGE).map(|roofs| {
        // Only what could be a roof over the slab.
        let (low, high) = slab_box(&faces);
        let triangles: Vec<[[f64; 3]; 3]> = world
            .triangles
            .iter()
            .map(|t| {
                t.positions
                    .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)])
            })
            .filter(|t| {
                t.iter()
                    .any(|p| p[1] >= mercs_dressing::roofs::LEAST_HEIGHT)
                    && t.iter().any(|p| p[0] >= low[0] && p[2] >= low[1])
                    && t.iter().any(|p| p[0] <= high[0] && p[2] <= high[1])
            })
            .collect();
        (roofs, triangles)
    });
    Some(Request {
        lots: Vec::new(),
        scene: scene.to_owned(),
        folder,
        faces,
        roofs,
    })
}

/// **The city slab's faces by image** (`STREET00`, `STREET01`, `SIDEWAL0`),
/// each image found by its pixels' key among the committed recipes, as
/// `relief-preview` finds them.
fn street_faces(world: &mercs_app::world::MissionWorld) -> Vec<StreetFace> {
    let recipes = mercs_texgen::cache::recipes_by_key().unwrap_or_default();
    let kinds: Vec<Option<mercs_terrain::streets::StreetKind>> =
        crate::resident_world::image_keys(world)
            .into_iter()
            .map(|key| mercs_terrain::streets::StreetKind::of_name(recipes.get(&key?)?.name()))
            .collect();
    mercs_app::relief_masks::street_faces(world, |image| kinds.get(image).copied().flatten())
}

/// **The package as the dressing holds it**: its props' indices among the
/// dressing's, by kind, and its materials for the device.
pub(super) struct Library {
    /// Per kind, in the order [`append`] was given them ([`UrbanKind::ALL`]'s
    /// or [`RoofKind::ALL`]'s), its intact designs' props.
    designs: Vec<Vec<u16>>,
    /// The kinds `designs` is in the order of.
    kinds: Vec<&'static str>,
    /// Its props among the dressing's.
    pub props: std::ops::Range<u16>,
    /// Per prop, whether the game paints it, and with which palette.
    paints: HashMap<u16, &'static [[f32; 3]]>,
    /// The package's materials, numbered after the biome's.
    pub materials: Vec<InstancedMaterial>,
    /// How each intact prop breaks.
    pub breaks: Breaks,
    /// The planter a city tree stands in: the package's tree drawn below
    /// its rim ([`Style::Planter`]).
    pub planter: Option<u16>,
}

/// The street package's kinds, in [`UrbanKind::ALL`]'s order.
#[must_use]
pub(super) fn street_kinds() -> Vec<&'static str> {
    UrbanKind::ALL.iter().map(|k| k.name()).collect()
}

/// The tiers' package's kinds, in `TierKind::ALL`'s order.
#[must_use]
pub(super) fn tier_kinds() -> Vec<&'static str> {
    mercs_dressing::roofs::TierKind::ALL
        .iter()
        .map(|k| k.name())
        .collect()
}

/// The roof package's kinds, its clutter in [`RoofKind::ALL`]'s order: the
/// tiers come in a package of their own, with the simulation's rule.
#[must_use]
pub(super) fn roof_kinds() -> Vec<&'static str> {
    RoofKind::ALL
        .iter()
        .filter(|k| k.tier_kind().is_none())
        .map(|k| k.name())
        .collect()
}

/// **Read the package in `folder` onto the dressing's**: a manifest of
/// `format` whose props are of `kinds` (each with a design), its props
/// pushed onto `props` in [`URBAN`], its meshes onto `meshes`, each mesh's
/// material numbered from `first_material`; `mapped` lights them by their
/// normal and ORM maps (the remade textures).
///
/// # Errors
///
/// A file missing or not decoding, a manifest of another format, a kind
/// the placement does not know, or a kind with no design.
pub(super) fn append(
    folder: &Path,
    format: &str,
    kinds: &[&'static str],
    props: &mut Vec<PropDraw>,
    meshes: &mut Vec<OwnedMesh>,
    first_material: usize,
    mapped: bool,
) -> Result<Library, String> {
    let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    let manifest: serde_json::Value = serde_json::from_slice(&read("dressing.json")?)
        .map_err(|e| format!("dressing.json: {e}"))?;
    if manifest["format"] != format {
        return Err(format!(
            "dressing.json: format {} where {format} is read",
            manifest["format"]
        ));
    }
    // The materials, in the manifest's order.
    let listed = manifest["materials"]
        .as_object()
        .ok_or("the manifest lists no materials")?;
    let mut material_index: HashMap<&str, u32> = HashMap::new();
    let mut materials = Vec::with_capacity(listed.len());
    let mut colours = Vec::with_capacity(listed.len());
    for (name, entry) in listed {
        material_index.insert(name.as_str(), (first_material + materials.len()) as u32);
        let (made, colour) = material(&read, entry, mapped).map_err(|e| format!("{name}: {e}"))?;
        materials.push(made);
        colours.push(colour);
    }

    let first_prop = props.len();
    let mut designs: Vec<Vec<u16>> = vec![Vec::new(); kinds.len()];
    let mut paints = HashMap::new();
    // Each prop's kind, radius, and the prop it is the wreck of.
    let mut listed_props: Vec<(&str, f64, Option<&str>)> = Vec::new();
    for entry in manifest["props"]
        .as_array()
        .ok_or("the manifest lists no props")?
    {
        let name = entry["name"].as_str().ok_or("a prop has no name")?;
        let kind = entry["kind"].as_str().unwrap_or("");
        let at = kinds
            .iter()
            .position(|k| *k == kind)
            .ok_or_else(|| format!("{name}: kind {kind:?} is none of the package's"))?;
        let index = u16::try_from(props.len()).map_err(|_| "too many props")?;
        let wreck = entry["wreck"].as_bool().unwrap_or(false);
        if !wreck {
            designs[at].push(index);
        }
        listed_props.push((
            kinds[at],
            entry["radius_m"].as_f64().unwrap_or(1.0) * 100.0,
            entry["wreck_of"].as_str().filter(|_| wreck),
        ));
        if entry["tinted"].as_bool().unwrap_or(false) {
            let palette: &'static [[f32; 3]] = if kind == "container" {
                &CONTAINER_PAINTS
            } else {
                &CAR_PAINTS
            };
            paints.insert(index, palette);
        }
        props.push(PropDraw {
            name: name.to_owned(),
            layer: URBAN,
            levels: Default::default(),
            triangles: [0; 4],
            height: entry["bounds_units"][1][1].as_f64().unwrap_or(0.0),
        });
    }
    if let Some(at) = designs.iter().position(Vec::is_empty) {
        return Err(format!("no design for {}", kinds[at]));
    }

    let index: HashMap<String, usize> = props
        .iter()
        .enumerate()
        .skip(first_prop)
        .map(|(k, p)| (p.name.clone(), k))
        .collect();
    for (node, mesh) in crate::remake::glb_meshes(&read("props.glb")?)? {
        let mut parts = node.split('.');
        let (Some(prop), Some(level), Some(material)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Some(&p), Some(level), Some(&material)) = (
            index.get(prop),
            level
                .strip_prefix("lod")
                .and_then(|l| l.parse::<usize>().ok())
                .filter(|l| *l < 3),
            material_index.get(material),
        ) else {
            return Err(format!(
                "{node}: no prop, level or material of the manifest's"
            ));
        };
        props[p].levels[level].push(meshes.len() as u32);
        props[p].triangles[level] += (mesh.indices.len() / 3) as u64;
        meshes.push(OwnedMesh {
            sway: vec![0.0; mesh.positions.len()],
            positions: mesh.positions,
            normals: mesh.normals,
            uvs: mesh.uvs,
            indices: mesh.indices,
            material,
            morph: None,
            ground: 0.0,
        });
    }
    // How each intact prop breaks: into its wreck where it has one.
    let mut breaks = Breaks::default();
    for (k, &(kind, radius, wreck_of)) in listed_props.iter().enumerate() {
        if wreck_of.is_some() {
            continue;
        }
        let prop = first_prop + k;
        let Some(&first) = props[prop].levels[0].first() else {
            return Err(format!("{}: no meshes", props[prop].name));
        };
        let wreck = listed_props
            .iter()
            .position(|(_, _, of)| *of == Some(props[prop].name.as_str()));
        let colour = meshes[first as usize].material as usize - first_material;
        #[allow(clippy::cast_possible_truncation)]
        breaks.props.insert(
            prop as u16,
            Street {
                style: wreck.map_or(Style::of(kind), |w| Style::Wreck((first_prop + w) as u16)),
                radius,
                colour: colours[colour],
                panel: kind == UrbanKind::Fence.name(),
                vehicle: kind == UrbanKind::Car.name() || kind == UrbanKind::Van.name(),
                stump: if kind == UrbanKind::Tree.name() {
                    PLANTER_CUT
                } else {
                    0.0
                },
                light: (kind == UrbanKind::Lamp.name()).then_some(super::street_light::LAMP_LENS),
                metal: wreck.is_none()
                    && Style::of(kind) == Style::Topple
                    && kind != UrbanKind::Tree.name(),
                roof: false,
            },
        );
    }
    // A small prop has two levels: its second stands for its third.
    for prop in &mut props[first_prop..] {
        if prop.levels[0].is_empty() {
            return Err(format!("{}: no meshes", prop.name));
        }
        if prop.levels[2].is_empty() {
            prop.levels[2] = prop.levels[1].clone();
            prop.triangles[2] = prop.triangles[1];
        }
    }
    // The planter a city tree stands in: the package's tree's own, its
    // meshes drawn below the rim.
    let tree = kinds
        .iter()
        .position(|k| *k == UrbanKind::Tree.name())
        .and_then(|at| designs[at].first().copied());
    let planter = match tree {
        Some(tree) => {
            let index = u16::try_from(props.len()).map_err(|_| "too many props")?;
            let mut draw = props[tree as usize].clone();
            draw.name = "tree-planter".to_owned();
            draw.height = PLANTER_CUT;
            props.push(draw);
            let street = breaks.props.get(&tree).copied();
            breaks.props.insert(
                index,
                Street {
                    style: Style::Planter,
                    radius: 80.0,
                    colour: street.map_or([0.6; 3], |s| s.colour),
                    panel: false,
                    vehicle: false,
                    stump: 0.0,
                    light: None,
                    metal: false,
                    roof: false,
                },
            );
            Some(index)
        }
        None => None,
    };
    let own = first_prop as u16..props.len() as u16;
    Ok(Library {
        designs,
        kinds: kinds.to_vec(),
        props: own,
        paints,
        materials,
        breaks,
        planter,
    })
}

/// One material's maps for the device: its albedo with its levels (a
/// cut-out's keeping its coverage), its normal and ORM under `mapped`; and
/// its albedo's mean colour.
fn material(
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    entry: &serde_json::Value,
    mapped: bool,
) -> Result<(InstancedMaterial, [f32; 3]), String> {
    let map = |key: &str| -> Result<(u32, u32, Vec<u8>), String> {
        let file = entry[key].as_str().ok_or_else(|| format!("no {key} map"))?;
        let (width, height, texels) =
            mercs_dressing::package::read_png(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
        Ok((width, height, texels.into_iter().flatten().collect()))
    };
    let cutout = entry["alpha"]
        .as_str()
        .is_some_and(|a| a.starts_with("cutout"));
    let (width, height, albedo) = map("albedo")?;
    let colour = mean_colour(albedo.chunks_exact(4).map(|t| [t[0], t[1], t[2], t[3]]));
    let albedo = if cutout {
        cutout_chain(width, height, &albedo)
    } else {
        Map {
            width,
            height,
            rgba: albedo,
            levels: 1,
            recipe: None,
        }
        .chain(true, false)
    };
    let data = |key: &str| -> Result<Map, String> {
        let (width, height, rgba) = map(key)?;
        Ok(Map {
            width,
            height,
            rgba,
            levels: 1,
            recipe: None,
        }
        .chain(false, false))
    };
    Ok((
        InstancedMaterial {
            albedo,
            normal: if mapped { Some(data("normal")?) } else { None },
            orm: if mapped { Some(data("orm")?) } else { None },
            cutout,
            card: false,
            mapped,
            highlight: 1.0,
            tiles: entry["tiles"].as_bool().unwrap_or(false),
        },
        colour,
    ))
}

/// **A copy's turn for a facing**: `[cos, sin, scale]` of the yaw that
/// turns the model's `+x` onto `facing` (a unit `[x, z]`), as
/// [`super::axes`] reads it.
#[must_use]
pub(super) fn turn_of(facing: [f64; 2]) -> [f32; 3] {
    let length = facing[0].hypot(facing[1]);
    let (x, z) = if length > 1e-9 {
        (facing[0] / length, facing[1] / length)
    } else {
        (1.0, 0.0)
    };
    #[allow(clippy::cast_possible_truncation)]
    [x as f32, -z as f32, 1.0]
}

/// A paint over the neutral bake, in the shader's sRGB tint.
fn over_neutral(paint: [f32; 3]) -> [f32; 3] {
    let encode = |c: f32| {
        if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    std::array::from_fn(|k| (encode(paint[k]) / encode(NEUTRAL[k])).min(1.0))
}

/// **Where a city tree stands in its planter**, world units over the
/// ground: on the planter's soil (`build_props.py`'s `tree`, its top at
/// 51 cm).
pub const SOIL: f64 = 50.0;

/// The city trees' drawn size over their library's, from the least to the
/// most (the owner, 2026-10-28, wanting more variety in size: 0.9 to 1.1
/// before).
pub const TREE_SCALE: [f64; 2] = [0.75, 1.25];

/// **A planter's shrub's size** over its library's, where [`Planting`]
/// gives the planter no tree: the desert's scrub (1.2 m across, 0.6 to
/// 1.2 m tall) to fill the planter's 1.42 m of soil, to its 1.6 m rim at
/// the most. A sparse bush of dry twigs: from the street it barely reads,
/// as the edge's hedge does, so these planters look nearly empty until
/// they take a succulent ([`Planting::succulents`]), and do where the
/// succulents' package cannot be had.
pub const PLANTER_SHRUB_SCALE: [f64; 2] = [0.9, 1.25];

/// **The desert city's succulents' props** ([`Planting::succulents`]):
/// its rosettes (the agaves and aloes) and its barrels (the golden barrels
/// and the ferocacti), from `mercs_dressing::props::CITY_SUCCULENTS`'
/// package. Either empty: the planters take the biome's scrub.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Succulents<'a> {
    pub rosettes: &'a [u16],
    pub barrels: &'a [u16],
}

/// One plant of a planter's succulents ([`sow`]): a rosette or a barrel,
/// where it stands on the soil (metres from the planter's middle, along
/// its facing and across it) and its size over its library's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sown {
    pub rosette: bool,
    pub at: [f64; 2],
    pub scale: f64,
}

/// **How a planter given no tree is sown with succulents**, by its draw
/// `h`, on the tree planter's 1.42 m of soil: a rosette alone (two in
/// five); a smaller rosette in one corner, a barrel and a smaller one in the
/// others (one in three); or three barrels and a small rosette (the rest).
/// Each layout turned a quarter at a time and nudged a few centimetres, so
/// no two planters down a street match. A rosette alone spreads up to
/// 0.68 m from its foot, within the 0.8 m rim; no two overlap by more than
/// a leaf's tip.
#[must_use]
pub fn sow(h: u64) -> Vec<Sown> {
    let draw = |salt: u64| unit(mix(h ^ salt));
    let plant = |rosette: bool, at: [f64; 2], range: [f64; 2], salt: u64| Sown {
        rosette,
        at,
        scale: range[0] + (range[1] - range[0]) * draw(salt),
    };
    let layout = draw(0x51);
    let mut sown = if layout < 0.4 {
        vec![plant(true, [0.0, 0.0], [0.88, 1.0], 0x52)]
    } else if layout < 0.73 {
        vec![
            plant(true, [-0.2, -0.2], [0.55, 0.65], 0x52),
            plant(false, [0.38, 0.36], [0.9, 1.1], 0x53),
            plant(false, [0.45, -0.38], [0.6, 0.8], 0x54),
        ]
    } else {
        vec![
            plant(false, [-0.32, -0.3], [1.0, 1.15], 0x52),
            plant(false, [0.3, -0.32], [0.75, 0.9], 0x53),
            plant(false, [-0.3, 0.33], [0.6, 0.75], 0x54),
            plant(true, [0.3, 0.3], [0.5, 0.58], 0x55),
        ]
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let quarter = (draw(0x56) * 4.0) as u32;
    for (k, s) in (0u64..).zip(sown.iter_mut()) {
        let [a, b] = s.at;
        let [a, b] = match quarter {
            0 => [a, b],
            1 => [-b, a],
            2 => [-a, -b],
            _ => [b, -a],
        };
        let nudge = |salt: u64| (draw(salt) - 0.5) * 0.06;
        s.at = [a + nudge(0x60 + 2 * k), b + nudge(0x61 + 2 * k)];
    }
    sown
}

/// **The city trees' leaf colours** (the owner, 2026-10-28: "more variety
/// in ... colour"), each over the leaves' own map and its share of the
/// trees: as grown; a yellow-green (a lime or honey locust); a deep green
/// (a plane or an oak); a blue-green (an ash); a golden cultivar; and a
/// copper leaf (a copper beech; the owner chose this lighter copper over a
/// darker one, 2026-10-28). The bark keeps its own
/// colour (`dressing::select_with` paints a tree's leaves alone).
pub const LEAVES: [([f32; 3], f64); 6] = [
    ([1.0, 1.0, 1.0], 0.34),
    ([1.1, 1.06, 0.78], 0.16),
    ([0.8, 0.9, 0.84], 0.16),
    ([0.9, 1.0, 1.08], 0.12),
    ([1.22, 1.12, 0.6], 0.1),
    ([1.3, 0.62, 0.58], 0.12),
];

/// **The hot climate's leaf colours** (the desert city, [`Planting::HOT`];
/// the owner, 2026-11-09: "less green trees, more of the brown/orange leaf
/// trees (it's a very hot climate)"), each over the same leaves' map as
/// [`LEAVES`] (the grassland's green, its mean sRGB 75, 103, 46) and its
/// share of the trees: about four in five brown or orange. As grown; a
/// dusty grey-green (an olive or a mesquite); the copper of [`LEAVES`]; a
/// rust; a burnt orange (a flame tree's); an amber; a dry brown. Each warm
/// one keeps its red well over its green, as a gold would not: a dark gold
/// in a crown's shade reads as olive, which is green. The tint multiplies
/// the map, so under the default light a factor over 1 warms it; under
/// `MERCS_LIGHT_SPACE=linear` the shader holds each factor to 1 (as it
/// does the copper's), and the oranges come out dull browns.
pub const HOT_LEAVES: [([f32; 3], f64); 7] = [
    ([1.0, 1.0, 1.0], 0.12),
    ([1.2, 1.0, 1.35], 0.10),
    ([1.3, 0.62, 0.58], 0.16),
    ([1.8, 0.62, 0.55], 0.18),
    ([2.3, 0.85, 0.5], 0.18),
    ([2.2, 1.05, 0.5], 0.12),
    ([1.5, 0.78, 0.8], 0.14),
];

/// The leaf colour of `palette` (colours and their shares, as [`LEAVES`])
/// a draw `u` (0 to 1) falls on.
#[must_use]
pub fn leaves(palette: &[([f32; 3], f64)], u: f64) -> [f32; 3] {
    let mut at = 0.0;
    for &(colour, share) in palette {
        at += share;
        if u < at {
            return colour;
        }
    }
    palette[palette.len() - 1].0
}

/// **The placements as copies**, packed in [`URBAN`]'s cells: each stood
/// at `height` (the support's top), upright, its design and paint drawn
/// from its variant and place. Every tree is one of `trees` (the city's
/// street trees, `mercs_dressing::props::CITY_TREES`), in the tree layer's
/// cells, so it sways and breaks as the biome's trees do, standing on the
/// soil of the package's planter ([`Library::planter`]; the owner,
/// 2026-10-28: "do away with the low poly tree ... and put them all in
/// planters"). Without `trees`, the package's own tree. A planter
/// `planting` gives no tree takes a few of `succulents` on its soil
/// ([`sow`]) where the planting asks for them and they are there, else one
/// of the edge's shrubs, in the shrubs' cells. `roofs`: the roofs' clutter
/// and their package, each copy stood on its roof.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn stand(
    placements: &[UrbanPlacement],
    library: &Library,
    props: &[PropDraw],
    trees: &[u16],
    edge: &Edge<'_>,
    planting: &Planting,
    succulents: &Succulents<'_>,
    roofs: Option<(&[RoofPlacement], &Library)>,
    height: &dyn Fn(f64, f64) -> f64,
    seed: u64,
) -> (Vec<Standing>, Vec<Cell>) {
    let mut keyed: BTreeMap<(usize, i64, i64), Vec<Standing>> = BTreeMap::new();
    let mut roof_count = 0;
    // The landmarks (a large dish, a lattice mast) in cells of their own,
    // drawn as far as the buildings they crown (the owner, 2026-10-29: "the
    // masts also need to be visible from the same distance as the rest of
    // the buildings ... the lights appear without the towers at a distance
    // otherwise").
    let mut landmarks: BTreeMap<(usize, i64, i64), Vec<Standing>> = BTreeMap::new();
    let mut landmark_count = 0;
    if let Some((roof_placements, roof_library)) = roofs {
        roof_count = roof_placements.len();
        for p in roof_placements {
            let Some(at) = roof_library.kinds.iter().position(|k| *k == p.kind.name()) else {
                continue;
            };
            let designs = &roof_library.designs[at];
            let prop = designs[p.variant as usize % designs.len()];
            let h = mix(seed ^ mix(p.at[0].to_bits()) ^ mix(p.at[1].to_bits()) ^ 0x726f_6f66);
            let cx = (p.at[0] / CELL).floor() as i64;
            let cz = (p.at[1] / CELL).floor() as i64;
            #[allow(clippy::cast_possible_truncation)]
            // Drawn at its scale (the owner's twice the size).
            let turn = turn_of(p.facing);
            let s = p.scale as f32;
            let cells = if p.kind.landmark() {
                landmark_count += 1;
                &mut landmarks
            } else {
                &mut keyed
            };
            cells.entry((URBAN, cx, cz)).or_default().push(Standing {
                at: [p.at[0], p.y, p.at[1]],
                turn: [turn[0] * s, turn[1] * s, s],
                prop,
                tint: (0.9 + 0.16 * unit(mix(h))) as f32,
                paint: [1.0; 3],
                phase: 0.0,
                up: [0.0, 1.0, 0.0],
                reach: roof_library
                    .breaks
                    .props
                    .get(&prop)
                    .map_or(100.0, |s| s.radius)
                    * p.scale,
            });
        }
    }
    // The city's edge: the hedge in the shrubs' cells, the trees in the
    // trees', so they sway, are pressed and break as the biome's do.
    for p in edge.placements {
        let (choices, layer, sizes) = if p.tree {
            (edge.trees, Layer::Tree, edge.tree_scale)
        } else {
            (edge.shrubs, Layer::Shrub, HEDGE_SCALE)
        };
        if choices.is_empty() {
            continue;
        }
        let prop = choices[p.variant as usize % choices.len()];
        let h = mix(seed ^ mix(p.at[0].to_bits()) ^ mix(p.at[1].to_bits()) ^ 0x6564_6765);
        let scale = sizes[0] + (sizes[1] - sizes[0]) * unit(mix(h ^ 1));
        let yaw = unit(mix(h ^ 2)) * std::f64::consts::TAU;
        let top = props[prop as usize].height * scale;
        #[allow(clippy::cast_possible_truncation)]
        let copy = Standing {
            at: [p.at[0], height(p.at[0], p.at[1]), p.at[1]],
            turn: [
                (scale * yaw.cos()) as f32,
                (scale * yaw.sin()) as f32,
                scale as f32,
            ],
            prop,
            tint: (0.9 + 0.18 * unit(mix(h ^ 3))) as f32,
            paint: [1.0; 3],
            phase: (unit(mix(h ^ 4)) * std::f64::consts::TAU) as f32,
            up: [0.0, 1.0, 0.0],
            reach: if p.tree { top * 0.3 } else { top * 0.6 },
        };
        let cx = (p.at[0] / CELL).floor() as i64;
        let cz = (p.at[1] / CELL).floor() as i64;
        keyed
            .entry((super::layer_index(layer), cx, cz))
            .or_default()
            .push(copy);
    }
    for p in placements {
        let Some(at) = UrbanKind::ALL.iter().position(|k| *k == p.kind) else {
            continue;
        };
        let designs = &library.designs[at];
        let prop = designs[p.variant as usize % designs.len()];
        let h = mix(seed ^ mix(p.at[0].to_bits()) ^ mix(p.at[1].to_bits()) ^ 0x7374_7265_6574);
        let cx = (p.at[0] / CELL).floor() as i64;
        let cz = (p.at[1] / CELL).floor() as i64;
        if p.kind == UrbanKind::Tree && !trees.is_empty() {
            let ground = height(p.at[0], p.at[1]);
            if let Some(planter) = library.planter {
                keyed.entry((URBAN, cx, cz)).or_default().push(Standing {
                    at: [p.at[0], ground, p.at[1]],
                    turn: turn_of(p.facing),
                    prop: planter,
                    tint: (0.92 + 0.12 * unit(mix(h))) as f32,
                    paint: [1.0; 3],
                    phase: 0.0,
                    up: [0.0, 1.0, 0.0],
                    reach: library
                        .breaks
                        .props
                        .get(&planter)
                        .map_or(80.0, |s| s.radius),
                });
            }
            // A planter the planting gives no tree: its succulents on its
            // soil (ADR 0180 as amended), or else a shrub.
            if !planting.treed(unit(mix(h ^ 6))) {
                if planting.succulents
                    && !succulents.rosettes.is_empty()
                    && !succulents.barrels.is_empty()
                {
                    let length = p.facing[0].hypot(p.facing[1]);
                    let (fx, fz) = if length > 1e-9 {
                        (p.facing[0] / length, p.facing[1] / length)
                    } else {
                        (1.0, 0.0)
                    };
                    for (k, s) in (0u64..).zip(sow(h)) {
                        let g = mix(h ^ (0x7375_6363 + k));
                        let choices = if s.rosette {
                            succulents.rosettes
                        } else {
                            succulents.barrels
                        };
                        #[allow(clippy::cast_possible_truncation)]
                        let prop = choices[(g % choices.len() as u64) as usize];
                        let yaw = unit(mix(g ^ 2)) * std::f64::consts::TAU;
                        // Metres on the soil, along the planter's facing and
                        // across it, to world units.
                        let [a, b] = s.at.map(|m| m * 100.0);
                        #[allow(clippy::cast_possible_truncation)]
                        let copy = Standing {
                            at: [
                                p.at[0] + a * fx - b * fz,
                                ground + SOIL,
                                p.at[1] + a * fz + b * fx,
                            ],
                            turn: [
                                (s.scale * yaw.cos()) as f32,
                                (s.scale * yaw.sin()) as f32,
                                s.scale as f32,
                            ],
                            prop,
                            tint: (0.9 + 0.18 * unit(mix(g ^ 3))) as f32,
                            paint: [1.0; 3],
                            phase: (unit(mix(g ^ 4)) * std::f64::consts::TAU) as f32,
                            up: [0.0, 1.0, 0.0],
                            reach: props[prop as usize].height * s.scale * 0.6,
                        };
                        keyed
                            .entry((super::layer_index(Layer::Shrub), cx, cz))
                            .or_default()
                            .push(copy);
                    }
                } else if !edge.shrubs.is_empty() {
                    let shrub = edge.shrubs[p.variant as usize % edge.shrubs.len()];
                    let sizes = PLANTER_SHRUB_SCALE;
                    let scale = sizes[0] + (sizes[1] - sizes[0]) * unit(mix(h ^ 1));
                    let yaw = unit(mix(h ^ 2)) * std::f64::consts::TAU;
                    #[allow(clippy::cast_possible_truncation)]
                    let copy = Standing {
                        at: [p.at[0], ground + SOIL, p.at[1]],
                        turn: [
                            (scale * yaw.cos()) as f32,
                            (scale * yaw.sin()) as f32,
                            scale as f32,
                        ],
                        prop: shrub,
                        tint: (0.9 + 0.18 * unit(mix(h ^ 3))) as f32,
                        paint: [1.0; 3],
                        phase: (unit(mix(h ^ 4)) * std::f64::consts::TAU) as f32,
                        up: [0.0, 1.0, 0.0],
                        reach: props[shrub as usize].height * scale * 0.6,
                    };
                    keyed
                        .entry((super::layer_index(Layer::Shrub), cx, cz))
                        .or_default()
                        .push(copy);
                }
                continue;
            }
            let tree = trees[(p.variant as usize / 7) % trees.len()];
            let draw = &props[tree as usize];
            let scale = TREE_SCALE[0] + (TREE_SCALE[1] - TREE_SCALE[0]) * unit(mix(h ^ 1));
            let metres = draw.height * scale / 100.0;
            let yaw = unit(mix(h ^ 2)) * std::f64::consts::TAU;
            #[allow(clippy::cast_possible_truncation)]
            let copy = Standing {
                at: [p.at[0], ground + SOIL, p.at[1]],
                turn: [
                    (scale * yaw.cos()) as f32,
                    (scale * yaw.sin()) as f32,
                    scale as f32,
                ],
                prop: tree,
                tint: (0.9 + 0.18 * unit(mix(h ^ 3))) as f32,
                paint: leaves(planting.leaves, unit(mix(h ^ 5))),
                phase: (unit(mix(h ^ 4)) * std::f64::consts::TAU) as f32,
                up: [0.0, 1.0, 0.0],
                reach: metres * 30.0,
            };
            keyed
                .entry((super::layer_index(Layer::Tree), cx, cz))
                .or_default()
                .push(copy);
            continue;
        }
        let paint = library.paints.get(&prop).map_or([1.0; 3], |palette| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pick = (unit(h) * palette.len() as f64) as usize;
            over_neutral(palette[pick.min(palette.len() - 1)])
        });
        #[allow(clippy::cast_possible_truncation)]
        let copy = Standing {
            at: [p.at[0], height(p.at[0], p.at[1]), p.at[1]],
            turn: turn_of(p.facing),
            prop,
            tint: (0.92 + 0.12 * unit(mix(h))) as f32,
            paint,
            phase: 0.0,
            up: [0.0, 1.0, 0.0],
            // Its footprint's radius: what a cell pads for.
            reach: library.breaks.props.get(&prop).map_or(100.0, |s| s.radius),
        };
        keyed.entry((URBAN, cx, cz)).or_default().push(copy);
    }
    let (mut copies, mut cells) = pack(
        keyed,
        props,
        placements.len() + edge.placements.len() + roof_count,
    );
    let (far, mut far_cells) = pack(landmarks, props, landmark_count);
    let base = copies.len() as u32;
    for cell in &mut far_cells {
        cell.copies = cell.copies.start + base..cell.copies.end + base;
        cell.whole = true;
    }
    copies.extend(far);
    cells.extend(far_cells);
    (copies, cells)
}

/// **`MERCS_ROOF_CULL=off|census`**: `off` draws every roof copy in reach
/// and view, hidden or not (the control); `census` also counts, every few
/// seconds, the roof copies the cull left out. On by default.
pub const ROOF_CULL_LEVER: &str = "MERCS_ROOF_CULL";

/// What [`ROOF_CULL_LEVER`] says: whether the cull is on, and whether it
/// counts.
#[must_use]
pub fn roof_cull() -> (bool, bool) {
    static CHOSEN: std::sync::OnceLock<(bool, bool)> = std::sync::OnceLock::new();
    *CHOSEN.get_or_init(|| {
        let value = std::env::var(ROOF_CULL_LEVER).unwrap_or_default();
        let value = value.trim().to_ascii_lowercase();
        let on = value != "off";
        println!(
            "dressing: roof copies their own building hides from the eye {} ({ROOF_CULL_LEVER}=off draws them all)",
            if on { "are left out" } else { "are drawn" }
        );
        (on, value == "census")
    })
}

/// **Where a roof copy's building can hide it**: its foot's place in plan,
/// to the building's occluder, for every roof copy on a rectangular roof.
/// Keyed by the copy's `[x, z]` bits, so it survives the cells' packing; a
/// tier and what stands on its top may share a place, and a building.
#[must_use]
pub(super) fn occluded(
    roofs: &[RoofPlacement],
    tiers: &[mercs_dressing::roofs::Tier],
    occluders: &[Option<Occluder>],
) -> HashMap<(u64, u64), Occluder> {
    let mut out = HashMap::new();
    let mut add = |at: [f64; 2], roof: usize| {
        if let Some(Some(occluder)) = occluders.get(roof) {
            out.insert((at[0].to_bits(), at[1].to_bits()), *occluder);
        }
    };
    for p in roofs {
        add(p.at, p.roof);
    }
    for t in tiers {
        add(t.at, t.roof);
    }
    out
}

/// **The roof tiers as copies** (ADR 0108), packed in [`URBAN`]'s cells:
/// each the tiers' package's design of its kind, stood on its roof, its
/// front turned onto its facing. Never broken: the simulation holds them as
/// it holds a building, so the dressing gives them no break (`Breaks` has
/// none for them).
pub(super) fn stand_tiers(
    tiers: &[mercs_dressing::roofs::Tier],
    library: &Library,
    props: &[PropDraw],
    seed: u64,
) -> (Vec<Standing>, Vec<Cell>) {
    let mut keyed: BTreeMap<(usize, i64, i64), Vec<Standing>> = BTreeMap::new();
    for t in tiers {
        let Some(at) = library.kinds.iter().position(|k| *k == t.kind.name()) else {
            continue;
        };
        let designs = &library.designs[at];
        let prop = designs[t.variant as usize % designs.len()];
        let h = mix(seed ^ mix(t.at[0].to_bits()) ^ mix(t.at[1].to_bits()) ^ 0x7469_6572);
        let cx = (t.at[0] / CELL).floor() as i64;
        let cz = (t.at[1] / CELL).floor() as i64;
        let half = t.half();
        #[allow(clippy::cast_possible_truncation)]
        let turn = turn_of(t.facing);
        let s = t.scale as f32;
        keyed.entry((URBAN, cx, cz)).or_default().push(Standing {
            at: [t.at[0], t.y, t.at[1]],
            turn: [turn[0] * s, turn[1] * s, s],
            prop,
            tint: (0.94 + 0.1 * unit(mix(h))) as f32,
            paint: [1.0; 3],
            phase: 0.0,
            up: [0.0, 1.0, 0.0],
            reach: half[0].hypot(half[1]),
        });
    }
    pack(keyed, props, tiers.len())
}

/// **The share of stomped cars and vans that do more than crush** (the
/// owner, 2026-10-28: "some cars and vans could probably explode (small
/// explosion), catch fire (small fire) or get kicked a few meters along the
/// road ... occasionally"; one in eight at first, one in three after his
/// flight of it). Of those [`STOMP_SPLIT`] blow up, are kicked, and catch
/// fire (half and a third blew up and burnt at first, and he saw no kick;
/// a third each, and he missed the blasts). Presentation only: the blast
/// hurts nothing.
pub const STOMP_SHARE: f64 = 1.0 / 3.0;

/// The shares of [`STOMP_SHARE`] that blow up and are kicked; the rest
/// catch fire.
pub const STOMP_SPLIT: [f64; 2] = [0.45, 0.35];

/// **A kicked car's slide** (the owner, 2026-10-28: "the car kick should
/// push the vehicle a bit further, perhaps relative to the mech's moving
/// speed"): metres at a standstill, metres more for each metre a second
/// the foot moves, the most, and the spread either side by the copy (a
/// walk at 8 m/s about 8 m, a run at 25 m/s about 18). It turns at most
/// [`KICK_TURN`] radians either way.
pub const KICK_BASE: f64 = 3.0;
pub const KICK_PER_SPEED: f64 = 0.6;
pub const KICK_MOST: f64 = 25.0;
pub const KICK_SPREAD: [f64; 2] = [0.8, 1.2];
pub const KICK_TURN: f64 = 0.7;

/// How far car `index` slides, metres, kicked by a foot moving `speed`
/// metres a second.
#[must_use]
pub fn kick_metres(index: u32, speed: f64) -> f64 {
    let spread = KICK_SPREAD[0]
        + (KICK_SPREAD[1] - KICK_SPREAD[0]) * unit(mix(u64::from(index) ^ 0x006b_6963_6b6d));
    ((KICK_BASE + KICK_PER_SPEED * speed.max(0.0)) * spread).min(KICK_MOST)
}

/// The seconds a slide of `metres` takes.
#[must_use]
pub fn kick_seconds(metres: f64) -> f64 {
    0.5 + metres * 0.06
}

/// How far a kicked car has slid along `away` `since` seconds after the
/// kick, world units: quick at first, at rest after [`kick_seconds`].
fn kick_ease(metres: f64, since: f64) -> f64 {
    let t = (since / kick_seconds(metres)).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// **Where street prop `index` stands now**, world units: where it was
/// placed, or where a kick slid it to (`now` in ticks).
#[must_use]
pub(super) fn placed(copy: &Standing, broke: Option<&Break>, now: f64) -> [f64; 3] {
    let Some(broke) = broke.filter(|b| b.cause.kicked()) else {
        return copy.at;
    };
    let since = if broke.cause == Cause::Kick {
        (now - f64::from(broke.tick)) / super::STEPS_PER_SECOND
    } else {
        f64::INFINITY
    };
    let slide = broke.pace * 100.0 * kick_ease(broke.pace, since);
    [
        copy.at[0] + broke.away[0] * slide,
        copy.at[1],
        copy.at[2] + broke.away[1] * slide,
    ]
}

/// What a foot does to a car or a van.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stomp {
    /// Crushed to its wreck, as every one was before.
    Crush,
    /// A small blast, then it burns as a shot one does.
    Explode,
    /// Its fuel catches: it burns as a shot one does.
    Fire,
    /// Kicked along the ground, whole ([`kicked`]).
    Kick,
}

/// **What a foot does to street prop `index`**, by the copy: the same car
/// always does the same. `MERCS_STREET_STOMP=crush|explode|fire|kick`
/// makes every foot do one, for a review.
#[must_use]
pub fn stomp(index: u32) -> Stomp {
    if let Some(forced) = forced_stomp() {
        return forced;
    }
    let u = unit(mix(u64::from(index) ^ 0x0073_746f_6d70));
    if u >= STOMP_SHARE {
        return Stomp::Crush;
    }
    let v = u / STOMP_SHARE;
    if v < STOMP_SPLIT[0] {
        Stomp::Explode
    } else if v < STOMP_SPLIT[0] + STOMP_SPLIT[1] {
        Stomp::Kick
    } else {
        Stomp::Fire
    }
}

/// [`stomp`]'s review lever, read once.
fn forced_stomp() -> Option<Stomp> {
    static FORCED: std::sync::OnceLock<Option<Stomp>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        match std::env::var("MERCS_STREET_STOMP")
            .ok()?
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "crush" => Some(Stomp::Crush),
            "explode" => Some(Stomp::Explode),
            "fire" => Some(Stomp::Fire),
            "kick" => Some(Stomp::Kick),
            _ => None,
        }
    })
}

/// **A kicked car's frame `since` seconds after a kick that slides it
/// `metres`**: its axes (`columns`) turned about the vertical, and how far
/// it has slid along `away`, world units.
#[must_use]
pub fn kicked(
    columns: [[f64; 3]; 3],
    away: [f64; 2],
    index: u32,
    since: f64,
    metres: f64,
) -> ([[f64; 3]; 3], [f64; 3]) {
    let h = mix(u64::from(index) ^ 0x6b69_636b);
    let turn = KICK_TURN * (2.0 * unit(mix(h)) - 1.0);
    let ease = kick_ease(metres, since);
    let (s, c) = (turn * ease).sin_cos();
    let turned = columns.map(|v| [v[0] * c - v[2] * s, v[1], v[0] * s + v[2] * c]);
    let slide = metres * 100.0 * ease;
    (turned, [away[0] * slide, 0.0, away[1] * slide])
}

/// What reaches a street prop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum By {
    /// A body's box, from its feet, its fall at `pace` ([`breakage::pace_of`]),
    /// moving `speed` metres a second.
    Body {
        from: [f64; 3],
        pace: f64,
        speed: f64,
    },
    /// A shot of a weapon type (falling, for the machine gun), pushing it
    /// `away` along the ground.
    Shot {
        away: [f64; 2],
        weapon_type: i32,
        falls: bool,
    },
}

/// **Break street prop `index`** (copy `copy`, `top` tall) by `by` at
/// `tick`, as its style says ([`Style`]); whether it broke now. A prop
/// breaks once, but a crushed wreck a shot reaches catches fire; the
/// machine gun takes [`rubble::MACHINE_GUN_HITS`] rounds, as for a rock.
pub(super) fn strike(
    breakage: &mut Breakage,
    breaks: &Breaks,
    index: u32,
    copy: &Standing,
    top: f64,
    by: By,
    tick: i32,
) -> bool {
    let Some(street) = breaks
        .props
        .get(&copy.prop)
        .filter(|s| s.style != Style::Planter)
    else {
        return false;
    };
    let (away, shot) = match by {
        By::Body { from, .. } => (breakage::away_from(from, copy.at), false),
        By::Shot { away, .. } => (away, true),
    };
    // **A kicked car where it came to rest**: a foot crushes it there, a
    // shot burns it there and blows it up (the owner, 2026-10-28: "a kicked
    // car can still then subsequently be stomped").
    if let Some(broke) = breakage.broken.get_mut(&index)
        && broke.cause == Cause::Kick
    {
        let since = f64::from(tick - broke.tick) / super::STEPS_PER_SECOND;
        if !shot && since < kick_seconds(broke.pace) {
            return false;
        }
        broke.cause = if shot {
            Cause::KickedBurn
        } else {
            Cause::KickedCrush
        };
        let at = placed(copy, Some(&*broke), f64::from(tick));
        if shot {
            breakage.wrecks.push((index, tick));
            breakage.pops.push((at, tick));
        } else {
            breakage.stomps.push((at, tick));
            breakage.crushed(at, false);
        }
        return true;
    }
    if let Some(broke) = breakage.broken.get_mut(&index) {
        let catches =
            shot && matches!(street.style, Style::Wreck(_)) && broke.cause == Cause::Contact;
        if catches {
            broke.cause = Cause::Burn;
            breakage.wrecks.push((index, tick));
        }
        return catches;
    }
    if let By::Shot {
        weapon_type: 5,
        falls: true,
        ..
    } = by
        && !breakage.worn(index, rubble::MACHINE_GUN_HITS)
    {
        return false;
    }
    let mut broke = Break {
        tick,
        away,
        cause: Cause::Contact,
        pace: 1.0,
        cut: 0.0,
    };
    match street.style {
        // Turned away above: a planter never breaks.
        Style::Planter => return false,
        Style::Wreck(_) => {
            if shot {
                broke.cause = Cause::Burn;
                breakage.wrecks.push((index, tick));
                // A car or a van a shot destroys blows up, every time (the
                // owner, 2026-10-28): the stomp's small blast.
                if street.vehicle {
                    breakage.pops.push((copy.at, tick));
                }
            } else if !street.vehicle {
                breakage.crushed(copy.at, false);
            } else {
                // A ring of dust out from under the foot (the owner,
                // 2026-10-28), but where it blows up: a blast throws its own.
                let stomped = stomp(index);
                if stomped != Stomp::Explode {
                    breakage.stomps.push((copy.at, tick));
                }
                // Heard crushed under the foot, but kicked away whole.
                if stomped != Stomp::Kick {
                    breakage.crushed(copy.at, stomped == Stomp::Explode);
                }
                match stomped {
                    Stomp::Crush => {}
                    Stomp::Explode => {
                        broke.cause = Cause::Burn;
                        breakage.wrecks.push((index, tick));
                        breakage.pops.push((copy.at, tick));
                    }
                    Stomp::Fire => {
                        broke.cause = Cause::Burn;
                        breakage.wrecks.push((index, tick));
                    }
                    Stomp::Kick => {
                        broke.cause = Cause::Kick;
                        let speed = match by {
                            By::Body { speed, .. } => speed,
                            By::Shot { .. } => 0.0,
                        };
                        broke.pace = kick_metres(index, speed);
                    }
                }
            }
        }
        Style::Topple => {
            if street.panel {
                // A panel falls across its run: along its model's `+z`, the
                // way the push goes.
                let side = axes(copy)[2];
                let sign = if side[0] * away[0] + side[2] * away[1] < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                broke.away = [side[0] * sign, side[2] * sign];
            }
            if let By::Body { pace, .. } = by {
                broke.pace = pace;
            }
            broke.cut = street.stump * f64::from(copy.turn[2]);
            if street.metal {
                // It lands as it is drawn to: its fall by its height, at
                // its pace.
                let fall = breakage::fall_seconds(top / 100.0) * broke.pace;
                #[allow(clippy::cast_possible_truncation)]
                breakage.toppled_metal(breakage::MetalFall {
                    at: copy.at,
                    lands: tick + (fall * super::STEPS_PER_SECOND).round() as i32,
                    roof: street.roof,
                    metres: top / 100.0,
                });
            }
        }
        Style::Shatter => {
            broke.cause = Cause::Shatter;
            let (throw, glows) = match by {
                By::Body { .. } => (rubble::CONTACT_THROW, false),
                By::Shot {
                    weapon_type, falls, ..
                } => (
                    rubble::throw_of(weapon_type, falls).unwrap_or(rubble::CONTACT_THROW),
                    // No laser's tint on the chunks (the owner, 2026-11-09),
                    // but under the lever.
                    rubble::shatter_glows(weapon_type, rubble::shatter_glow_lever()),
                ),
            };
            let rock = breaks.chunk.map_or(top, |(_, height, _)| height);
            breakage.cracked(copy.at, index);
            breakage.shatters.push(rubble::Shatter {
                rock: index,
                tick,
                foot: copy.at,
                height: top,
                scale: top / rock.max(1.0),
                along: away,
                throw,
                glows,
                seen: tick,
                culled: false,
            });
        }
    }
    breakage.broken.insert(index, broke);
    true
}

/// `MERCS_STREET_BREAKS=<share>`: a review's instrument, that share of
/// the street props (0 to 1) broken at the first step, every other one by
/// a body and the rest by a laser, so a self-test's frames show each style.
pub const REVIEW_LEVER: &str = "MERCS_STREET_BREAKS";

/// The share [`REVIEW_LEVER`] asks for, if any.
#[must_use]
pub fn review_share() -> Option<f64> {
    std::env::var(REVIEW_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.min(1.0))
}

/// **Break `share` of the street props** in `cells` at `tick`
/// ([`REVIEW_LEVER`]), each picked by its copy's hash, the way it falls
/// drawn from it too. How many broke.
pub(super) fn review(
    breakage: &mut Breakage,
    breaks: &Breaks,
    copies: &[Standing],
    props: &[PropDraw],
    cells: &[Cell],
    share: f64,
    tick: i32,
) -> usize {
    let mut broken = 0;
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    for cell in cells.iter().filter(|c| c.layer == URBAN) {
        for index in cell.copies.clone() {
            let copy = &copies[index as usize];
            let h = mix(u64::from(index) ^ 0x6272_6561_6b73);
            if unit(h) >= share {
                continue;
            }
            let angle = unit(mix(h)) * std::f64::consts::TAU;
            let away = [angle.cos(), angle.sin()];
            let by = if broken % 2 == 0 {
                By::Body {
                    from: [copy.at[0] - away[0], copy.at[1], copy.at[2] - away[1]],
                    pace: 1.0,
                    speed: 8.0,
                }
            } else {
                By::Shot {
                    away,
                    weapon_type: 1,
                    falls: false,
                }
            };
            let top = props[copy.prop as usize].height * f64::from(copy.turn[2]);
            let pops = breakage.pops.len();
            if strike(breakage, breaks, index, copy, top, by, tick) {
                broken += 1;
                let style = breaks.props.get(&copy.prop).map(|s| s.style);
                let cause = breakage.broken.get(&index).map(|b| b.cause);
                let how = match (style, matches!(by, By::Shot { .. })) {
                    (Some(Style::Wreck(_)), true) => "burnt",
                    // A foot's [`stomp`]: blown up, set alight, kicked, crushed.
                    (Some(Style::Wreck(_)), false) if breakage.pops.len() > pops => "blown up",
                    (Some(Style::Wreck(_)), false) if cause == Some(Cause::Burn) => "set alight",
                    (Some(Style::Wreck(_)), false) if cause == Some(Cause::Kick) => "kicked",
                    (Some(Style::Wreck(_)), false) => "crushed",
                    (Some(Style::Topple), _) => "toppled",
                    _ => "shattered",
                };
                *tally
                    .entry(format!("{} {how}", props[copy.prop as usize].name))
                    .or_insert(0usize) += 1;
            }
        }
    }
    println!(
        "dressing: the review broke {}",
        tally
            .iter()
            .map(|(k, n)| format!("{n} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    broken
}

/// The street props placed, counted by prop beside the scatter's.
pub(super) fn count(
    copies: &[Standing],
    props: &[PropDraw],
    roofs: Option<&Library>,
    counts: &mut BTreeMap<String, usize>,
) {
    for copy in copies {
        let roof = roofs.is_some_and(|r| r.props.contains(&copy.prop));
        let (all, each) = if roof {
            ("roof props", "roof")
        } else {
            ("street props", "street")
        };
        *counts.entry(all.to_owned()).or_default() += 1;
        *counts
            .entry(format!("{each}/{}", props[copy.prop as usize].name))
            .or_default() += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The city packages are found with no lever** (ADR 0173): unset or
    /// empty, the shipped package; `off` and its kin, none; anything else,
    /// that folder. The packages the client ships are in the repository's
    /// `assets/remake`, each with its manifest, in the format read.
    #[test]
    fn the_city_packages_are_found_with_no_lever() {
        let shipped = || PathBuf::from("remake").join(PACKAGE);
        assert_eq!(package_folder(None, shipped), Some(shipped()));
        assert_eq!(package_folder(Some("  "), shipped), Some(shipped()));
        for off in ["off", "OFF", " 0 ", "none", "no", "false"] {
            assert_eq!(package_folder(Some(off), shipped), None, "{off}");
        }
        assert_eq!(
            package_folder(Some(" X:\\city\\props "), shipped),
            Some(PathBuf::from("X:\\city\\props"))
        );
        let remake = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/remake");
        for (package, format) in [(PACKAGE, FORMAT), (ROOF_PACKAGE, ROOF_FORMAT)] {
            let manifest = std::fs::read_to_string(remake.join(package).join("dressing.json"))
                .unwrap_or_else(|e| panic!("{package}'s manifest: {e}"));
            assert!(manifest.contains(format), "{package} is {format}");
            assert!(
                remake.join(package).join("props.glb").is_file(),
                "{package}"
            );
        }
    }

    /// **bet3 and bet5 take bet2's detailing** (`docs/CITY_DETAILING_CENSUS.md`,
    /// step 1): every scene whose roofs take tiers at the layout in force
    /// takes the street props too, and the other way round.
    #[test]
    fn every_street_city_takes_tiers_and_the_other_way_round() {
        let tiers = mercs_app::roof_tiers::scenes(mercs_terrain::roofs::TIER_VERSION);
        assert_eq!(tiers, &SCENES[..]);
        for scene in ["bet3scn1", "bet5scn1", "mcc4scn1", "mcc7scn1"] {
            assert!(SCENES.contains(&scene), "{scene}");
        }
    }

    /// **A roof prop with no wreck breaks by its kind**: the tall thin ones
    /// (the vent stack, the antenna, the small dish, the billboard, the
    /// mast) topple, the rest shatter; and the street's kinds as before.
    #[test]
    fn roof_kinds_break_by_their_style() {
        let topple = ["vent", "antenna", "dish", "billboard", "mast"];
        for kind in roof_kinds() {
            let expected = if topple.contains(&kind) {
                Style::Topple
            } else {
                Style::Shatter
            };
            assert_eq!(Style::of(kind), expected, "{kind}");
        }
        for kind in UrbanKind::ALL {
            let expected = match kind {
                UrbanKind::Lamp
                | UrbanKind::Sign
                | UrbanKind::Tree
                | UrbanKind::Bollard
                | UrbanKind::Fence
                | UrbanKind::PipeRack => Style::Topple,
                _ => Style::Shatter,
            };
            assert_eq!(Style::of(kind.name()), expected, "{}", kind.name());
        }
    }

    /// **One stomped car in three does more than crush**: a third of those
    /// each blow up, catch fire and are kicked; and a kick slides
    /// out quickly and stops within its reach, turned no more than its most.
    #[test]
    fn a_stomp_now_and_then_does_more_than_crush() {
        let mut counts = [0u32; 4];
        for index in 0..40_000 {
            let k = match stomp(index) {
                Stomp::Crush => 0,
                Stomp::Explode => 1,
                Stomp::Fire => 2,
                Stomp::Kick => 3,
            };
            counts[k] += 1;
            assert_eq!(stomp(index), stomp(index));
        }
        let share = |n: u32| f64::from(n) / 40_000.0;
        assert!(
            (share(40_000 - counts[0]) - STOMP_SHARE).abs() < 0.01,
            "{counts:?}"
        );
        let [explode, kick] = STOMP_SPLIT;
        for (k, part) in [(1, explode), (2, 1.0 - explode - kick), (3, kick)] {
            assert!(
                (share(counts[k]) - STOMP_SHARE * part).abs() < 0.008,
                "{counts:?}"
            );
        }
        // A kick slides further the faster the foot, within its most; out
        // quickly, at rest by its seconds, turned no more than its most.
        let columns = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for index in 0..50 {
            let (walk, run) = (kick_metres(index, 8.0), kick_metres(index, 25.0));
            assert!(
                run > walk && walk >= KICK_BASE * KICK_SPREAD[0],
                "{walk} {run}"
            );
            assert!(kick_metres(index, 1_000.0) <= KICK_MOST);
            let (start, at) = kicked(columns, [1.0, 0.0], index, 0.0, walk);
            assert_eq!((start, at), (columns, [0.0; 3]));
            let (turned, at) = kicked(columns, [1.0, 0.0], index, 100.0, walk);
            assert_eq!(
                kicked(columns, [1.0, 0.0], index, kick_seconds(walk), walk),
                (turned, at)
            );
            assert!((at[0] - walk * 100.0).abs() < 1e-6, "{at:?} for {walk} m");
            assert!(turned[0][2].abs() <= KICK_TURN.sin() + 1e-9);
            let (_, half) = kicked(columns, [1.0, 0.0], index, kick_seconds(walk) * 0.5, walk);
            assert!(half[0] > at[0] * 0.8, "quick at first: {half:?} of {at:?}");
        }
    }

    /// **A kicked car is crushed where it came to rest**, not while it
    /// slides; a shot there burns it and blows it up where it lies.
    #[test]
    fn a_kicked_car_is_crushed_or_burnt_where_it_lies() {
        let breaks = breaks();
        let car = copy_of(0, [1.0, 0.0]);
        for shot_it in [false, true] {
            let mut breakage = Breakage::default();
            breakage.broken.insert(
                3,
                Break {
                    tick: 0,
                    away: [0.0, 1.0],
                    cause: Cause::Kick,
                    pace: 10.0,
                    cut: 0.0,
                },
            );
            let rest = placed(&car, breakage.broken.get(&3), 1.0e6);
            assert!((rest[2] - car.at[2] - 1_000.0).abs() < 1e-6, "{rest:?}");
            let by = if shot_it { shot(1, false) } else { BODY };
            // Still sliding: a foot does nothing yet.
            if !shot_it {
                assert!(!strike(&mut breakage, &breaks, 3, &car, 180.0, by, 1));
            }
            let settled = (kick_seconds(10.0) * super::super::STEPS_PER_SECOND) as i32 + 1;
            assert!(strike(&mut breakage, &breaks, 3, &car, 180.0, by, settled));
            let cause = breakage.broken[&3].cause;
            assert_eq!(
                cause,
                if shot_it {
                    Cause::KickedBurn
                } else {
                    Cause::KickedCrush
                }
            );
            assert_eq!(placed(&car, breakage.broken.get(&3), 0.0), rest);
            if shot_it {
                assert_eq!(breakage.pops, vec![(rest, settled)]);
                assert_eq!(breakage.wrecks, vec![(3, settled)]);
            }
            // And not again.
            assert!(!strike(
                &mut breakage,
                &breaks,
                3,
                &car,
                180.0,
                BODY,
                settled + 1
            ));
        }
    }

    /// **The leaf colours' shares come to one**, and every draw lands on
    /// one of them: the first at 0, the last just under 1; the city's and
    /// the hot climate's alike.
    #[test]
    fn every_draw_has_a_leaf_colour() {
        for palette in [&LEAVES[..], &HOT_LEAVES[..]] {
            let total: f64 = palette.iter().map(|(_, share)| share).sum();
            assert!((total - 1.0).abs() < 1e-9, "{total}");
            assert_eq!(leaves(palette, 0.0), palette[0].0);
            assert_eq!(leaves(palette, 0.999_999), palette[palette.len() - 1].0);
        }
    }

    /// **The hot climate's trees are mostly brown and orange** (the owner,
    /// 2026-11-09): over the leaves' map's mean (sRGB 75, 103, 46), about
    /// four in five of the trees come out redder than green, against one
    /// in eight of the city's palette (its copper), the bet cities'.
    #[test]
    fn the_hot_climates_trees_are_mostly_brown_and_orange() {
        let warm = |palette: &[([f32; 3], f64)]| -> f64 {
            palette
                .iter()
                .filter(|(c, _)| c[0] * 75.0 > c[1] * 103.0)
                .map(|(_, share)| share)
                .sum()
        };
        assert!(
            (warm(&HOT_LEAVES) - 0.78).abs() < 1e-9,
            "{}",
            warm(&HOT_LEAVES)
        );
        assert!((warm(&LEAVES) - 0.12).abs() < 1e-9, "{}", warm(&LEAVES));
        assert_eq!(Planting::HOT.leaves, &HOT_LEAVES[..]);
        assert_eq!(Planting::TEMPERATE.leaves, &LEAVES[..]);
    }

    /// **The desert city is planted hot, every other city as flown**
    /// (ADR 0180 as amended): unset, by the biome; the lever's two words
    /// either way, in any case; any other word as unset. Temperate gives
    /// every planter its tree (bet1 to bet5's copies unmoved), hot about
    /// half of them, by each one's draw.
    #[test]
    fn the_desert_city_is_planted_hot_and_the_others_as_flown() {
        assert_eq!(Planting::of(None, true), Planting::HOT);
        assert_eq!(Planting::of(None, false), Planting::TEMPERATE);
        assert_eq!(Planting::of(Some(" Temperate "), true), Planting::TEMPERATE);
        assert_eq!(Planting::of(Some("HOT"), false), Planting::HOT);
        assert_eq!(Planting::of(Some("lush"), true), Planting::HOT);
        assert_eq!(Planting::of(Some(""), false), Planting::TEMPERATE);
        let draws = (0..10_000u64).map(|k| unit(mix(k)));
        assert!(draws.clone().all(|u| Planting::TEMPERATE.treed(u)));
        let treed = draws.filter(|&u| Planting::HOT.treed(u)).count();
        assert!((4_800..=5_200).contains(&treed), "{treed}");
        assert_eq!(
            [Planting::HOT.snags, Planting::TEMPERATE.snags],
            [true, false]
        );
        assert_eq!(
            [Planting::HOT.name(), Planting::TEMPERATE.name()],
            ["hot", "temperate"]
        );
    }

    /// **A treeless planter's succulents keep to its soil** (ADR 0180 as
    /// amended): over 20,000 planters' draws, each plant (a rosette at its
    /// recipes' widest 0.68 m, a barrel 0.26 m, at its size) within the
    /// planter's 0.8 m rim, no two overlapping by more than a leaf's tip
    /// (8 cm), and the three layouts in about their shares (two in five
    /// alone, a third of three, the rest of four). Only the hot planting
    /// sows them.
    #[test]
    fn a_treeless_planters_succulents_keep_to_its_soil() {
        let mut layouts = [0usize; 5];
        for h in 0..20_000u64 {
            let sown = sow(mix(h));
            layouts[sown.len()] += 1;
            let reach = |s: &Sown| if s.rosette { 0.68 } else { 0.26 } * s.scale;
            for (k, s) in sown.iter().enumerate() {
                let out = s.at[0].abs().max(s.at[1].abs()) + reach(s);
                assert!(out <= 0.8, "{h}: {s:?} reaches {out:.3} m");
                for t in &sown[k + 1..] {
                    let apart = (s.at[0] - t.at[0]).hypot(s.at[1] - t.at[1]);
                    assert!(apart + 0.08 >= reach(s) + reach(t), "{h}: {s:?} {t:?}");
                }
            }
        }
        assert_eq!(layouts[0] + layouts[2], 0);
        for (n, share) in [(1, 0.4), (3, 0.33), (4, 0.27)] {
            let got = layouts[n] as f64 / 20_000.0;
            assert!((got - share).abs() < 0.02, "{n}: {got}");
        }
        assert_eq!(
            [Planting::HOT.succulents, Planting::TEMPERATE.succulents],
            [true, false]
        );
    }

    /// Street props 0 (a car, its wreck prop 3), 1 (a lamp), 2 (a fence
    /// panel) and 4 (a bin), and the rock their chunks are, 50 units tall.
    fn breaks() -> Breaks {
        let street = |style, panel| Street {
            style,
            radius: 200.0,
            colour: [0.5, 0.25, 0.1],
            panel,
            vehicle: false,
            stump: 0.0,
            light: None,
            metal: style == Style::Topple,
            roof: false,
        };
        Breaks {
            props: HashMap::from([
                (0, street(Style::Wreck(3), false)),
                (1, street(Style::Topple, false)),
                (2, street(Style::Topple, true)),
                (4, street(Style::Shatter, false)),
                (7, street(Style::Planter, false)),
                (
                    6,
                    Street {
                        stump: PLANTER_CUT,
                        metal: false,
                        ..street(Style::Topple, false)
                    },
                ),
            ]),
            chunk: Some((5, 50.0, [0.5, 0.5, 0.5])),
        }
    }

    fn copy_of(prop: u16, facing: [f64; 2]) -> Standing {
        Standing {
            prop,
            ..standing(facing)
        }
    }

    const BODY: By = By::Body {
        from: [-100.0, 0.0, 0.0],
        pace: 1.0,
        speed: 0.0,
    };

    fn shot(weapon_type: i32, falls: bool) -> By {
        By::Shot {
            away: [0.0, 1.0],
            weapon_type,
            falls,
        }
    }

    /// **A vehicle becomes its wreck**: a body's crushes it, keeping its
    /// paint and lighting nothing; a shot then sets the crushed wreck
    /// burning, once; a shot at an intact one burns it at once.
    #[test]
    fn a_vehicle_is_crushed_or_burnt_to_its_wreck() {
        let breaks = breaks();
        let mut breakage = Breakage::default();
        let car = copy_of(0, [1.0, 0.0]);
        assert!(strike(&mut breakage, &breaks, 7, &car, 180.0, BODY, 10));
        assert_eq!(breakage.broken[&7].cause, Cause::Contact);
        assert!(breakage.wrecks.is_empty());
        assert_eq!(
            breakage.crushes,
            vec![breakage::Crush {
                at: car.at,
                explodes: false
            }],
            "a crush is heard"
        );
        assert!(!strike(&mut breakage, &breaks, 7, &car, 180.0, BODY, 11));
        assert!(strike(
            &mut breakage,
            &breaks,
            7,
            &car,
            180.0,
            shot(1, false),
            12
        ));
        assert_eq!(breakage.broken[&7].cause, Cause::Burn);
        assert_eq!(breakage.wrecks, vec![(7, 12)]);
        assert!(!strike(
            &mut breakage,
            &breaks,
            7,
            &car,
            180.0,
            shot(1, false),
            13
        ));
        assert_eq!(breakage.wrecks.len(), 1);
        assert!(strike(
            &mut breakage,
            &breaks,
            8,
            &car,
            180.0,
            shot(3, false),
            14
        ));
        assert_eq!(breakage.broken[&8].cause, Cause::Burn);
        assert_eq!(breakage.wrecks, vec![(7, 12), (8, 14)]);
        assert!(breakage.shatters.is_empty());
        // Not a car or a van: no blast. A car or a van a shot destroys
        // blows up, every time (the owner, 2026-10-28), a shot of any kind.
        assert!(breakage.pops.is_empty());
        let mut vehicles = breaks;
        if let Some(car) = vehicles.props.get_mut(&0) {
            car.vehicle = true;
        }
        for (k, weapon) in [1, 3, 6, 34].into_iter().enumerate() {
            let index = 20 + u32::try_from(k).unwrap_or(0);
            assert!(strike(
                &mut breakage,
                &vehicles,
                index,
                &car,
                180.0,
                shot(weapon, false),
                20
            ));
            assert_eq!(breakage.pops.last(), Some(&(car.at, 20)), "weapon {weapon}");
        }
        assert_eq!(breakage.pops.len(), 4);
        assert_eq!(breakage.crushes.len(), 1, "a shot's burn is not a crush");
        let breaks = vehicles;
        // A city tree's planter never breaks, by a body or a shot.
        let planter = copy_of(7, [1.0, 0.0]);
        assert!(!strike(&mut breakage, &breaks, 9, &planter, 55.0, BODY, 15));
        assert!(!strike(
            &mut breakage,
            &breaks,
            9,
            &planter,
            55.0,
            shot(3, false),
            16
        ));
        assert!(!breakage.broken.contains_key(&9));
    }

    /// **A lamp topples away from what pushed it**, at the body's pace; a
    /// fence panel falls across its run whichever way it was pushed.
    #[test]
    fn a_lamp_topples_away_and_a_panel_across_its_run() {
        let breaks = breaks();
        let mut breakage = Breakage::default();
        let body = By::Body {
            from: [-100.0, 0.0, 0.0],
            pace: 0.7,
            speed: 0.0,
        };
        assert!(strike(
            &mut breakage,
            &breaks,
            1,
            &copy_of(1, [0.0, 1.0]),
            870.0,
            body,
            5
        ));
        let broke = breakage.broken[&1];
        assert_eq!((broke.cause, broke.pace), (Cause::Contact, 0.7));
        assert!((broke.away[0] - 1.0).abs() < 1e-9 && broke.away[1].abs() < 1e-9);
        assert_eq!(broke.cut, 0.0, "a lamp falls whole");
        // Its fall is heard, landing as it is drawn to: 8.7 m at 0.7.
        let lands =
            5 + (breakage::fall_seconds(8.7) * 0.7 * super::super::STEPS_PER_SECOND).round() as i32;
        assert_eq!(
            breakage.metal_falls,
            vec![breakage::MetalFall {
                at: copy_of(1, [0.0, 1.0]).at,
                lands,
                roof: false,
                metres: 8.7
            }]
        );
        // A planter tree breaks over its planter's rim, the planter left.
        let planter_tree = Standing {
            turn: [1.2, 0.0, 1.2],
            ..copy_of(6, [1.0, 0.0])
        };
        assert!(strike(
            &mut breakage,
            &breaks,
            6,
            &planter_tree,
            650.0,
            body,
            5
        ));
        assert!((breakage.broken[&6].cut - PLANTER_CUT * 1.2).abs() < 1e-4);
        assert_eq!(breakage.metal_falls.len(), 1, "a city tree is not metal");
        // A panel running along x, pushed along it and a little to +z.
        let panel = copy_of(2, [1.0, 0.0]);
        let push = By::Shot {
            away: [0.95, 0.31],
            weapon_type: 1,
            falls: false,
        };
        assert!(strike(&mut breakage, &breaks, 2, &panel, 250.0, push, 6));
        assert_eq!(axes(&panel)[2], [0.0, 0.0, 1.0]);
        let away = breakage.broken[&2].away;
        assert!(
            away[0].abs() < 1e-6 && (away[1] - 1.0).abs() < 1e-6,
            "{away:?}"
        );
        // Pushed the other way across, it falls to -z.
        let back = By::Shot {
            away: [0.95, -0.31],
            weapon_type: 1,
            falls: false,
        };
        assert!(strike(&mut breakage, &breaks, 9, &panel, 250.0, back, 6));
        let away = breakage.broken[&9].away;
        assert!(
            away[0].abs() < 1e-6 && (away[1] + 1.0).abs() < 1e-6,
            "{away:?}"
        );
        assert!(breakage.wrecks.is_empty() && breakage.shatters.is_empty());
    }

    /// **A bin shatters into rock chunks its own size**, thrown by what
    /// broke it, a laser's glowing only under the lever; heard as a rock;
    /// and the machine gun takes its rounds.
    #[test]
    fn a_bin_shatters_into_chunks_of_its_size() {
        let breaks = breaks();
        let mut breakage = Breakage::default();
        let bin = copy_of(4, [1.0, 0.0]);
        assert!(strike(
            &mut breakage,
            &breaks,
            3,
            &bin,
            100.0,
            shot(1, false),
            9
        ));
        assert_eq!(breakage.broken[&3].cause, Cause::Shatter);
        let shatter = breakage.shatters[0];
        assert_eq!(shatter.rock, 3);
        assert!(
            (shatter.scale - 2.0).abs() < 1e-9,
            "100 units over the rock's 50"
        );
        assert_eq!(shatter.glows, rubble::shatter_glow_lever());
        assert_eq!(shatter.throw, rubble::throw_of(1, false).unwrap());
        assert_eq!(breakage.cracks, vec![(bin.at, 3)]);
        for round in 1..rubble::MACHINE_GUN_HITS {
            assert!(!strike(
                &mut breakage,
                &breaks,
                4,
                &bin,
                100.0,
                shot(5, true),
                round.into()
            ));
        }
        assert!(strike(
            &mut breakage,
            &breaks,
            4,
            &bin,
            100.0,
            shot(5, true),
            20
        ));
        assert!(!breakage.shatters[1].glows);
        // A chunk's tint is the bin's colour over the rock's.
        assert_eq!(breaks.chunk_tint(4), [1.0, 0.5, 0.2]);
    }

    /// **A laser glows neither a detail rock's chunks nor a street prop's**
    /// (the owner, 2026-11-09: the rocks, then "Yes, take it off them
    /// too"): each laser shatters a rock and a bin with no tint on their
    /// chunks, and `MERCS_LASER_SHATTER_GLOW=on` (or its first name,
    /// `MERCS_LASER_ROCK_GLOW=on`) brings the old back for both.
    #[test]
    fn a_laser_glows_neither_a_rocks_chunks_nor_a_street_props() {
        let breaks = breaks();
        for laser in 0..=2 {
            // A detail rock's shatter, as the dressing's shot makes it.
            let rock = rubble::Shatter {
                rock: 0,
                tick: 0,
                foot: [0.0; 3],
                height: 80.0,
                scale: 1.0,
                along: [1.0, 0.0],
                throw: rubble::throw_of(laser, false).unwrap(),
                glows: rubble::shatter_glows(laser, false),
                seen: 0,
                culled: false,
            };
            assert_eq!(rock.glow(0.0), 0.0, "a rock, laser {laser}");
            assert!(
                rubble::shatter_glows(laser, true),
                "the lever, laser {laser}"
            );
            let mut breakage = Breakage::default();
            let bin = copy_of(4, [1.0, 0.0]);
            assert!(strike(
                &mut breakage,
                &breaks,
                3,
                &bin,
                100.0,
                shot(laser, false),
                9
            ));
            // The bin takes the same rule from the run's lever: off in a
            // test run, so no tint.
            let prop = breakage.shatters[0];
            assert_eq!(
                prop.glows,
                rubble::shatter_glow_lever(),
                "a bin, laser {laser}"
            );
            if !rubble::shatter_glow_lever() {
                assert_eq!(prop.glow(0.0), 0.0, "a bin, laser {laser}");
            }
        }
        // Nothing but a laser glows, the lever on or off; nor a body's
        // contact.
        for other in 3..=12 {
            assert!(!rubble::shatter_glows(other, true) && !rubble::shatter_glows(other, false));
        }
        let mut breakage = Breakage::default();
        let bin = copy_of(4, [1.0, 0.0]);
        let body = By::Body {
            from: [-100.0, 0.0, 0.0],
            pace: 1.0,
            speed: 3.0,
        };
        assert!(strike(&mut breakage, &breaks, 3, &bin, 100.0, body, 9));
        assert!(!breakage.shatters[0].glows, "a body");
    }

    fn standing(facing: [f64; 2]) -> Standing {
        Standing {
            at: [0.0; 3],
            turn: turn_of(facing),
            prop: 0,
            tint: 1.0,
            paint: [1.0; 3],
            phase: 0.0,
            up: [0.0, 1.0, 0.0],
            reach: 0.0,
        }
    }

    /// **A prop's front turns onto its facing**: the model's `+x` drawn
    /// along the placement's `[x, z]`, its up still up, for every quarter
    /// and between (a lamp's arm over the road, a parked car along its
    /// kerb).
    #[test]
    fn a_props_front_turns_onto_its_facing() {
        for degrees in [0.0_f64, 30.0, 90.0, 135.0, 180.0, 250.0, 300.0] {
            let r = degrees.to_radians();
            let facing = [r.cos(), r.sin()];
            let [front, up, side] = super::super::axes(&standing(facing));
            assert!((front[0] - facing[0]).abs() < 1e-6, "{degrees}: {front:?}");
            assert!(front[1].abs() < 1e-9, "{degrees}: {front:?}");
            assert!((front[2] - facing[1]).abs() < 1e-6, "{degrees}: {front:?}");
            assert_eq!(up, [0.0, 1.0, 0.0]);
            // The model's `+z` a quarter turn from its front, along the ground.
            let dot = front[0] * side[0] + front[2] * side[2];
            assert!(
                dot.abs() < 1e-6 && side[1].abs() < 1e-9,
                "{degrees}: {side:?}"
            );
        }
    }

    /// **A painted prop's colour over its neutral bake**: the neutral
    /// itself white, every review paint within one, and each palette's
    /// colours told apart.
    #[test]
    fn a_paint_is_its_colour_over_the_neutral() {
        let white = over_neutral(NEUTRAL);
        assert!(white.iter().all(|c| (c - 1.0).abs() < 1e-6), "{white:?}");
        for palette in [&CAR_PAINTS[..], &CONTAINER_PAINTS[..]] {
            let tints: Vec<[f32; 3]> = palette.iter().map(|p| over_neutral(*p)).collect();
            assert!(tints.iter().flatten().all(|c| (0.0..=1.0).contains(c)));
            for (a, ta) in tints.iter().enumerate() {
                for tb in &tints[a + 1..] {
                    let apart: f32 = (0..3).map(|k| (ta[k] - tb[k]).abs()).sum();
                    assert!(apart > 0.05, "{ta:?} {tb:?}");
                }
            }
        }
    }
}
