//! Scatter: where each map's props stand (D2, [ADR 0050](../../../docs/decisions/0050-world-dressing.md)).
//!
//! **Drawn only.** Nothing here reaches the simulation: the crate depends on
//! `mercs-terrain` (a pure function below the app) and on nothing of the
//! simulation's, and the ground's height comes in as a function argument, so
//! the caller decides whether props stand on the relief (ground detail on)
//! or on the original's floor at `y = 0` (off).
//!
//! ## The rules
//!
//! - **Deterministic per map from G2's seed.** The scene's seed is
//!   [`mercs_terrain::hash::seed`] of its name under the relief's
//!   [`RULE_VERSION`], mixed with [`SCATTER_VERSION`]. Every number a
//!   placement uses is drawn from an integer hash of that seed and its
//!   cell's index, never from the clock, an address or a hash map's order.
//!   Meadow scales and fan angles use platform math functions whose last
//!   bits can differ between systems.
//! - **Clusters, not uniform noise.** Each [`Layer`] (trees, shrubs, grass,
//!   rocks) lays a grid of cells over the ground. A cell holds at most one
//!   cluster, with a probability from its ground class's density times a
//!   slow patch noise (groves and clearings); a cluster scatters its members
//!   round its centre, most of one recipe. A placement belongs to its cell
//!   alone, so the props in a square of ground are the same whichever larger
//!   square is asked for.
//! - **Density by ground class**: G1's table
//!   (`crates/mercs-terrain/data/ground-classes.csv`) gives each map's floor
//!   class; [`DENSITIES`] gives each class its clusters per hectare, members
//!   and cluster radius per layer. Classes are taken **by name**, so a class
//!   G1's table adds (G3's `dirt`) needs only its row here.
//! - **G2's exclusion masks.** The same shapes (structures, roads, path-task
//!   routes, markers, spawns, kind-5 sheets: [`MaskInputs`]) and G2's
//!   [`MaskRules::V1`] clearances and falloff, **each clearance widened by
//!   the layer's reach** (the largest footprint radius of its props), so a
//!   prop's whole footprint stays clear, not only its foot. A member is kept
//!   with the mask's value as its probability: none where the ground is held
//!   flat, thinning through the falloff.
//! - **A density setting and a per-map budget.** Every placement carries a
//!   rank in `[0, 1)`. The density keeps those ranked under it, and the
//!   budget keeps the lowest-ranked up to its count per layer, so a lower
//!   density, or a smaller budget, is always a subset of a higher one
//!   (ADR 0050's "thinned deterministically").
//!
//! Units are the world's: centimetres, `y` up.

use std::collections::BTreeMap;

use mercs_terrain::RULE_VERSION;
use mercs_terrain::hash::{self, fnv1a64, lattice, mix64};
pub use mercs_terrain::mask::{Footprint, Mask, MaskInputs, MaskRules, Point};
use mercs_terrain::noise::value_noise;

use crate::biome::{self, Biome};
use crate::props::{self, Kind, Recipe};
use crate::rng::Rng;

pub mod carpet;

/// The scatter's version. **Change it with any change that moves a
/// placement**: it is part of every map's seed.
pub const SCATTER_VERSION: u32 = 1;

/// World units per metre.
pub const UNITS_PER_METRE: f64 = 100.0;

/// World units per hectare's side (100 m).
const HECTARE_SIDE: f64 = 10_000.0;

/// The range a placement's scale is drawn from.
pub const SCALE: [f64; 2] = [0.8, 1.2];

/// G1's ground-class table, as committed.
const GROUND_CLASSES: &str = include_str!("../../mercs-terrain/data/ground-classes.csv");

/// The floor's ground class of `scene` in G1's table, by name (`grass`,
/// `rock`, ...), or `None` for a scene with no floor row (no floor drawn).
///
/// The scene is matched ignoring ASCII case.
#[must_use]
pub fn floor_class(scene: &str) -> Option<&'static str> {
    floor_rows()
        .find(|(s, _)| s.eq_ignore_ascii_case(scene))
        .map(|(_, class)| class)
}

/// Every `(scene, class)` floor row of G1's table, in table order.
pub fn floor_rows() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUND_CLASSES.lines().skip(1).filter_map(|line| {
        let mut fields = line.trim_end_matches('\r').split(',');
        let scene = fields.next()?;
        let role = fields.next()?;
        let _key = fields.next()?;
        let _name = fields.next()?;
        let class = fields.next()?;
        (role == "floor").then_some((scene, class))
    })
}

/// One map's scatter seed: G2's seed for the scene, mixed with the
/// scatter's own version, so the dressing follows the ground it stands on
/// and can move without moving it.
#[must_use]
pub fn scene_seed(scene: &str) -> u64 {
    mix64(
        hash::seed(scene, RULE_VERSION)
            ^ mix64(fnv1a64(b"mercs-dressing scatter") ^ u64::from(SCATTER_VERSION)),
    )
}

/// What a layer scatters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// Broadleaf trees, conifers and dead snags.
    Tree,
    Shrub,
    /// Grass tufts.
    Grass,
    /// Rocks and stones.
    Rock,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Tree, Layer::Shrub, Layer::Grass, Layer::Rock];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Layer::Tree => "tree",
            Layer::Shrub => "shrub",
            Layer::Grass => "grass",
            Layer::Rock => "rock",
        }
    }

    /// The layer a kind of prop is scattered in.
    #[must_use]
    pub fn of(kind: Kind) -> Layer {
        match kind {
            Kind::Broadleaf | Kind::Conifer | Kind::Snag => Layer::Tree,
            Kind::Shrub | Kind::Succulent => Layer::Shrub,
            Kind::Grass | Kind::Cover => Layer::Grass,
            Kind::Rock | Kind::Stone | Kind::Piece => Layer::Rock,
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    /// The side of the layer's cells, world units. A cell holds at most one
    /// cluster.
    #[must_use]
    pub fn cell(self) -> f64 {
        match self {
            Layer::Tree => 10_000.0,
            Layer::Shrub => 4_000.0,
            Layer::Grass => 2_000.0,
            Layer::Rock => 5_000.0,
        }
    }

    /// The patch noise's wavelength (world units) and strength: groves and
    /// clearings at a few hundred metres.
    fn patch(self) -> (f64, f64) {
        match self {
            Layer::Tree => (40_000.0, 1.0),
            Layer::Shrub => (25_000.0, 0.8),
            Layer::Grass => (15_000.0, 0.6),
            Layer::Rock => (30_000.0, 0.8),
        }
    }

    /// The octave indices the layer hashes its cells and its patch noise
    /// under: clear of the relief's own six, and of each other.
    fn octaves(self) -> (u32, u32) {
        let i = self.index() as u32;
        (64 + i, 96 + i)
    }
}

/// The largest horizontal reach of a kind of prop at scale 1, in metres:
/// the radius round its foot that holds every vertex of every level.
///
/// Measured over every biome's props at library seed 0 (2026-10-03: broadleaf
/// 8.78, conifer 7.93, snag 2.74, shrub 1.52, grass 0.26, rock 4.24, stone
/// 1.35) and rounded up by about a tenth; the library test
/// `every_prop_stands_within_its_kinds_reach` holds every prop to it.
#[must_use]
pub fn kind_reach(kind: Kind) -> f64 {
    match kind {
        Kind::Broadleaf => 9.5,
        Kind::Conifer => 8.5,
        Kind::Snag => 3.5,
        Kind::Shrub => 1.8,
        Kind::Grass => 0.4,
        Kind::Rock => 4.8,
        Kind::Stone => 1.6,
        // The city planters' (no scatter places one): a rosette's 0.68 m.
        Kind::Succulent => 0.8,
        // The ground cover (item 11): a fern's fronds, the widest.
        Kind::Cover => 1.4,
        // The set pieces (item 11): a fallen log's half-length, an ice
        // cluster's leaning shards (the bedded outcrop has its own,
        // [`recipe_reach`]).
        Kind::Piece => 6.0,
    }
}

/// **A recipe's reach**: its kind's ([`kind_reach`]), but a bedded
/// outcrop's (the owner's "bigger outcrops", 6 to 15 m along its scarp,
/// generator version 5), which is its own, so the other set pieces' masks
/// and copies stay as they were. The library test
/// `every_prop_stands_within_its_kinds_reach` holds every prop to it.
#[must_use]
pub fn recipe_reach(recipe: &Recipe) -> f64 {
    match recipe.build {
        props::Build::Beds(_) => OUTCROP_REACH,
        // The meadow's fans (ADR 0201 section 10): their own, at the most
        // their variants draw, but never under the kind's.
        props::Build::Fan(fan) => f64::from(fan.reach()).max(kind_reach(Kind::Cover)),
        // A bush's: its cards' feet within 0.7 of its radius, each card's
        // far corner its side out (and half that across) at the coarsest
        // level's growth (56 cards to 8: 7^0.25) and its own draw (1.2).
        props::Build::Bush {
            height,
            width,
            card,
            ..
        } => {
            let h = f64::from(height[1]);
            let radius = h * f64::from(width) * 0.5 * 1.15;
            let side = h * f64::from(card) * 1.1;
            (0.7 * radius + 2.2 * side).max(kind_reach(Kind::Shrub))
        }
        _ => kind_reach(recipe.kind()),
    }
}

/// A bedded outcrop's reach, metres: half its longest, 7.5 m, with its
/// beds' rounded corners and bumps past it.
pub const OUTCROP_REACH: f64 = 9.5;

/// **How a set piece's members lie round its cluster's centre** (item 11,
/// ADR 0201).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lay {
    /// Within `radius` metres of the centre, as an ordinary cluster's.
    Loose { radius: f64 },
    /// **A fan** off the centre prop's `+x` (an outcrop's scarp,
    /// [`props::Build::Outcrop`]): from `start` metres out to `start +
    /// length`, `spread` radians either side, each member larger the
    /// farther out (the scree's coarsest rolls farthest), at the centre's
    /// scale.
    Fan {
        start: f64,
        length: f64,
        spread: f64,
    },
}

/// **A set piece** (item 11, ADR 0201; the owner: "a few more detail set
/// pieces for other biomes too ... to a lesser degree"): a share of one
/// layer's clusters in a biome laid out as the piece rather than as the
/// layer's own kinds: a recipe at the centre, if any, and `count` members
/// of its own recipes round it as `lay` says. Which clusters are chosen
/// from a hash of the cluster's cell, not a draw, so every other cluster
/// keeps its stream and its place; a piece's members draw what an
/// ordinary cluster's do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub layer: Layer,
    /// The share of the layer's clusters it takes.
    pub share: f64,
    /// The recipe at the cluster's centre, turned as its first member's
    /// draw says; if it is masked or thinned away, its members go too.
    pub centre: Option<&'static str>,
    /// The members' recipes, one drawn for each.
    pub members: &'static [&'static str],
    /// The members round the centre, fewest and most.
    pub count: [u32; 2],
    pub lay: Lay,
    /// Its placements' colour over their props' ([`Scatter::tone`]).
    pub tone: [f32; 3],
}

/// **The rock biome's**: an outcrop with its scree fanned below its scarp,
/// one rock cluster in seven. The bedded outcrop (generator version 5)
/// reaches 2 to 6 m to its scarp's foot, so its fan starts 3.5 m out and
/// runs 11 m (3 and 9 for the boulder before it), the smallest stones
/// nearest, under the larger outcrops' scarps.
pub const ROCK_PIECES: [Piece; 1] = [Piece {
    layer: Layer::Rock,
    share: 0.15,
    centre: Some("rock_outcrop"),
    members: &["rock_scree"],
    count: [6, 12],
    lay: Lay::Fan {
        start: 3.5,
        length: 11.0,
        spread: 0.6,
    },
    tone: [1.0; 3],
}];

/// **The training maps' take R's** ([`crate::training`]): the rock biome's
/// outcrop in a quarter of the rock clusters (its one in seven), its scree
/// fan three to six stones (six to twelve), so the rock layer reads as
/// boulders and outcrops more than as scree.
pub const TRAINING_R_PIECES: [Piece; 1] = [Piece {
    share: 0.25,
    count: [3, 6],
    ..ROCK_PIECES[0]
}];

/// **The burnt forest's**: a fallen log, now and then with another or a
/// stump by it, and stumps in ones to threes.
pub const BURNT_FOREST_PIECES: [Piece; 2] = [
    Piece {
        layer: Layer::Rock,
        share: 0.1,
        centre: Some("log_fallen"),
        members: &["log_fallen", "stump_burnt"],
        count: [0, 2],
        lay: Lay::Loose { radius: 7.0 },
        tone: [1.0; 3],
    },
    Piece {
        layer: Layer::Rock,
        share: 0.14,
        centre: None,
        members: &["stump_burnt"],
        count: [1, 3],
        lay: Lay::Loose { radius: 6.0 },
        tone: [1.0; 3],
    },
];

/// **The ice's**: a cluster of three to six shards leaning out of one root
/// (generator version 5, the owner's "shard clusters"; before it three to
/// six lone shards within 2.5 m), up to two strays within 6 m of it, the
/// ice's grey rock map paled and blued toward ice.
pub const ICE_PIECES: [Piece; 1] = [Piece {
    layer: Layer::Rock,
    share: 0.2,
    centre: Some("ice_cluster"),
    members: &["ice_shard"],
    count: [0, 2],
    lay: Lay::Loose { radius: 6.0 },
    tone: [1.35, 1.5, 1.75],
}];

/// **The desert's**: brush in a third of the shrub clusters, and now and
/// then a ribcage, its bark map bleached toward bone. (Its tumbleweeds
/// roll in the client.)
pub const DESERT_PIECES: [Piece; 2] = [
    Piece {
        layer: Layer::Shrub,
        share: 0.35,
        centre: None,
        members: &["brush_desert"],
        count: [2, 4],
        lay: Lay::Loose { radius: 5.0 },
        tone: [1.0; 3],
    },
    Piece {
        layer: Layer::Rock,
        share: 0.1,
        centre: Some("bones_ribcage"),
        members: &[],
        count: [0, 0],
        lay: Lay::Loose { radius: 1.0 },
        tone: [1.6, 1.7, 1.9],
    },
];

/// A biome's set pieces: none for the grassland, whose ground cover is its
/// meadow's.
#[must_use]
pub fn pieces(biome: Biome) -> &'static [Piece] {
    match biome {
        Biome::Rock => &ROCK_PIECES,
        Biome::BurntForest => &BURNT_FOREST_PIECES,
        Biome::Ice => &ICE_PIECES,
        Biome::Desert => &DESERT_PIECES,
        Biome::Grassland => &[],
    }
}

/// The salt of the hash that picks a cluster for a set piece.
const PIECE_SALT: &[u8] = b"mercs-dressing set pieces";

/// **A meadow** (item 11, ADR 0201; its variety, section 10): how a biome's
/// grass and shrub layers lay their kinds out in patches, as a grassland
/// grows them, rather than mixed at random: four slow fields over the
/// ground (two octaves of value noise each, from the scene's seed, under
/// octaves clear of the layers' own) decide at each cluster's centre
/// whether the ground there is bare, which zone it is in and which of the
/// zone's kinds the cluster is.
///
/// - **Bare earth**: where the cover field is under `bare`, a grass
///   cluster's chance falls to nothing over `edge` of the field; elsewhere
///   it is the class's chance times `boost`, so the covered ground is
///   denser than the class alone makes it and the layer's total about holds.
/// - **Zones**: the wet field sorts the ground from parched (more than
///   [`PARCHED`] under its `dry` level) through dry and green to wet (more
///   than [`WET`] over it); where the herb field passes `herbs`, the herb
///   zones (dry, green, wet) take over, so flowers drift and ferns fill the
///   wet hollows. A shrub cluster's chance is `shrubs.0` plus `shrubs.1`
///   times its nearness to the dry level, so bushes gather in loose groups
///   along the patches' edges.
/// - **Kinds**: within its zone a cluster is the kind the sort field picks
///   by the kinds' weights there ([`MeadowKind::zones`]), the boundary
///   ragged by a draw, so each kind lies in patches of its own a few tens
///   of metres across.
///
/// A grass cluster's members are its kind three in four, the rest the grass
/// the wet field gives at the member's own place (`grass`). A member's size
/// is drawn over its kind's range ([`MeadowKind::size`]) times its cluster's
/// vigour ([`VIGOUR`]), so clumps of tall plants stand among short ones.
/// The colour follows the field ([`Scatter::tone`]). The fields are drawn
/// only for a biome that has a meadow, so no other biome's scatter moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meadow {
    /// The cover field's wavelength, world units, its threshold and the
    /// width of its edge, in the field's units (`-1` to `1`).
    pub cover: (f64, f64, f64),
    /// The covered ground's chance over the class's.
    pub boost: f64,
    /// The wet field's wavelength and the level under which grass is dry.
    pub wet: (f64, f64),
    /// How ragged the zones' boundaries are, in the field's units.
    pub ragged: f64,
    /// The herb field's wavelength and the level it must pass.
    pub herbs: (f64, f64),
    /// The sort field's wavelength and how many times its range runs
    /// through the kinds' weights (more, smaller patches).
    pub sort: (f64, f64),
    /// A shrub cluster's chance over the class's: away from the dry level
    /// and the most added at it, within `shrubs.2` of it.
    pub shrubs: (f64, f64, f64),
    /// The kinds, their weights by zone, their sizes and colours.
    pub kinds: &'static [MeadowKind],
    /// The grass a mixed member is in each wet zone (parched, dry, green,
    /// wet), one of two by its draw.
    pub grass: [[&'static str; 2]; 4],
}

/// The zones a meadow's clusters sort into: parched, dry, green, wet; the
/// herb zones dry, green and wet; the shrub layer's own.
pub const ZONES: usize = 8;

/// How far under the dry level the ground is parched, and over it wet, in
/// the wet field's units.
pub const PARCHED: f64 = 0.2;
pub const WET: f64 = 0.25;

/// A cluster's vigour, the range its members' sizes are scaled by.
pub const VIGOUR: [f64; 2] = [0.8, 1.25];

/// **A meadow copy's own colour within its patch's** ([`Scatter::tone`]):
/// the range of its value about the patch's (a share, the whole range)
/// and the most it warms toward red or cools toward blue (a share either
/// way); a flower's and a bush's are their own.
pub const TONE_SPREAD: [f32; 2] = [0.3, 0.1];

/// The salt of the hash a copy's own colour is drawn from.
const TONE_SALT: u64 = 0x6d65_6164_6f77_746f;

/// How a meadow kind is coloured by its patch ([`Scatter::tone`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Green: yellowing into the dry patches.
    Green,
    /// Dry: pale in the green, full in the dry.
    Dry,
    /// A flower's own colours.
    Bloom,
    /// A bush's leaves: browning a little in the dry.
    Bush,
}

/// **One kind of a meadow** (ADR 0201 section 10): a recipe of the grass
/// or shrub layer, its weight in each of the [`ZONES`] (parched, dry,
/// green, wet; herbs dry, green, wet; shrubs), the range its sizes are
/// drawn over and how its patch colours it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeadowKind {
    pub recipe: &'static str,
    pub zones: [f64; ZONES],
    pub size: [f64; 2],
    pub tone: Tone,
}

const fn kind(recipe: &'static str, zones: [f64; ZONES], size: [f64; 2], tone: Tone) -> MeadowKind {
    MeadowKind {
        recipe,
        zones,
        size,
        tone,
    }
}

/// **The grassland's kinds** (ADR 0201 section 10, after the owner's
/// reference): orange-brown and tan clumps with seed heads and thistles on
/// the parched and dry ground; short and lush tufts with tall wispy and
/// seed-headed grass on the green, rosettes and docks among them; tall
/// grass, ferns, bracken and docks in the wet; flowers drifting through the
/// herb zones; round, spreading and upright bushes in the shrub layer.
/// Weights: parched, dry, green, wet, herbs dry, herbs green, herbs wet,
/// shrubs.
pub const GRASSLAND_KINDS: [MeadowKind; 18] = [
    kind(
        "grass_rust",
        [0.32, 0.14, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0],
        [0.55, 1.5],
        Tone::Dry,
    ),
    kind(
        "grass_dry",
        [0.3, 0.5, 0.0, 0.0, 0.15, 0.0, 0.0, 0.0],
        [0.5, 1.5],
        Tone::Dry,
    ),
    kind(
        "thistle",
        [0.12, 0.06, 0.02, 0.0, 0.2, 0.05, 0.0, 0.0],
        [0.6, 1.3],
        Tone::Green,
    ),
    kind(
        "grass_seed",
        [0.14, 0.18, 0.14, 0.06, 0.1, 0.05, 0.0, 0.0],
        [0.6, 1.3],
        Tone::Green,
    ),
    kind(
        "flowers",
        [0.05, 0.06, 0.02, 0.0, 0.3, 0.2, 0.0, 0.0],
        [0.6, 1.4],
        Tone::Bloom,
    ),
    kind(
        "grass_short",
        [0.0, 0.06, 0.26, 0.08, 0.0, 0.1, 0.0, 0.0],
        [0.6, 1.6],
        Tone::Green,
    ),
    kind(
        "grass_lush",
        [0.0, 0.0, 0.28, 0.2, 0.0, 0.1, 0.0, 0.0],
        [0.55, 1.6],
        Tone::Green,
    ),
    kind(
        "rosette",
        [0.0, 0.0, 0.06, 0.02, 0.0, 0.12, 0.05, 0.0],
        [0.6, 1.6],
        Tone::Green,
    ),
    kind(
        "weed",
        [0.0, 0.0, 0.04, 0.04, 0.1, 0.12, 0.1, 0.0],
        [0.6, 1.5],
        Tone::Green,
    ),
    kind(
        "flowers_spike",
        [0.0, 0.0, 0.02, 0.02, 0.05, 0.2, 0.1, 0.0],
        [0.6, 1.3],
        Tone::Bloom,
    ),
    kind(
        "grass_tall",
        [0.0, 0.0, 0.16, 0.28, 0.0, 0.0, 0.1, 0.0],
        [0.6, 1.25],
        Tone::Green,
    ),
    kind(
        "dock",
        [0.0, 0.0, 0.0, 0.1, 0.0, 0.06, 0.15, 0.0],
        [0.6, 1.35],
        Tone::Green,
    ),
    kind(
        "fern",
        [0.0, 0.0, 0.0, 0.12, 0.0, 0.0, 0.3, 0.0],
        [0.55, 1.5],
        Tone::Green,
    ),
    kind(
        "fern_large",
        [0.0, 0.0, 0.0, 0.08, 0.0, 0.0, 0.2, 0.0],
        [0.6, 1.15],
        Tone::Green,
    ),
    kind(
        "shrub_leafy",
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2],
        [0.7, 1.4],
        Tone::Bush,
    ),
    kind(
        "bush_round",
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.35],
        [0.7, 1.3],
        Tone::Bush,
    ),
    kind(
        "bush_spread",
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.25],
        [0.7, 1.3],
        Tone::Bush,
    ),
    kind(
        "bush_upright",
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2],
        [0.7, 1.3],
        Tone::Bush,
    ),
];

/// **The grassland's meadow**: patches of a few tens of metres, a third
/// of the ground bare, dry grass on two fifths of the rest in patches of
/// a hundred metres and more (whole slopes of it), each kind in its own
/// patches within its zone.
pub const GRASSLAND_MEADOW: Meadow = Meadow {
    cover: (6_000.0, -0.3, 0.25),
    boost: 1.6,
    wet: (15_000.0, -0.12),
    ragged: 0.12,
    herbs: (3_500.0, 0.3),
    sort: (2_500.0, 3.5),
    shrubs: (0.6, 2.4, 0.3),
    kinds: &GRASSLAND_KINDS,
    grass: [
        ["grass_rust", "grass_dry"],
        ["grass_dry", "grass_seed"],
        ["grass_lush", "grass_short"],
        ["grass_lush", "grass_tall"],
    ],
};

/// The meadow a biome's grass layer is laid out by, if any: the
/// grassland's.
#[must_use]
pub fn meadow(biome: Biome) -> Option<&'static Meadow> {
    (biome == Biome::Grassland).then_some(&GRASSLAND_MEADOW)
}

/// The meadow's fields' octaves (cover, wet, herbs, sort), clear of the
/// layers' (64 to 99) and the relief's.
const MEADOW_OCTAVES: [u32; 4] = [128, 130, 132, 134];

/// Two octaves of value noise, in `[-1, 1]`: `octave` at `wavelength` and
/// `octave + 1` at a little under half of it.
fn field(seed: u64, octave: u32, wavelength: f64, x: f64, z: f64) -> f64 {
    0.65 * value_noise(seed, octave, wavelength, x, z)
        + 0.35 * value_noise(seed, octave + 1, wavelength * 0.43, x, z)
}

impl Meadow {
    /// The cover gate at `(x, z)`: 0 on bare earth, 1 on covered ground.
    fn covered(&self, seed: u64, x: f64, z: f64) -> f64 {
        let (wavelength, threshold, edge) = self.cover;
        let c = field(seed, MEADOW_OCTAVES[0], wavelength, x, z);
        ((c - threshold) / edge.max(1e-6) + 0.5).clamp(0.0, 1.0)
    }

    fn wet(&self, seed: u64, x: f64, z: f64) -> f64 {
        field(seed, MEADOW_OCTAVES[1], self.wet.0, x, z)
    }

    fn herbal(&self, seed: u64, x: f64, z: f64) -> f64 {
        field(seed, MEADOW_OCTAVES[2], self.herbs.0, x, z)
    }

    /// The sort field at `(x, z)`, run `sort.1` times through `0..1`.
    fn sorted(&self, seed: u64, x: f64, z: f64) -> f64 {
        field(seed, MEADOW_OCTAVES[3], self.sort.0, x, z) * self.sort.1
    }

    /// The wet zone (0 parched, 1 dry, 2 green, 3 wet) of a place whose
    /// wet field reads `wet`, its boundaries moved by `jitter` (`-1` to `1`)
    /// times the raggedness.
    fn wet_zone(&self, wet: f64, jitter: f64) -> usize {
        let w = wet - self.wet.1 - self.ragged * jitter;
        if w < -PARCHED {
            0
        } else if w < 0.0 {
            1
        } else if w < WET {
            2
        } else {
            3
        }
    }

    /// The zone of a grass cluster centred where the fields read `wet` and
    /// `herbal`: a wet zone, or past the herb level its herb zone.
    fn zone(&self, wet: f64, herbal: f64, jitter: f64) -> usize {
        let z = self.wet_zone(wet, jitter);
        if herbal > self.herbs.1 {
            4 + z.saturating_sub(1).min(2)
        } else {
            z
        }
    }

    /// A shrub cluster's chance over the class's where the wet field reads
    /// `wet`: most along the dry level.
    fn shrub_gate(&self, wet: f64) -> f64 {
        let (floor, most, within) = self.shrubs;
        let near = (1.0 - (wet - self.wet.1).abs() / within.max(1e-6)).clamp(0.0, 1.0);
        floor + most * near
    }

    /// The kind in `zone` the sort value `sorted` picks (its fraction runs
    /// through the zone's weights in [`Meadow::kinds`]' order), the
    /// boundary moved by `jitter`; `None` for a zone with no kinds.
    fn pick(&self, zone: usize, sorted: f64, jitter: f64) -> Option<usize> {
        let total: f64 = self.kinds.iter().map(|k| k.zones[zone]).sum();
        if total <= 0.0 {
            return None;
        }
        let mut roll = (sorted + 0.06 * jitter).rem_euclid(1.0) * total;
        let mut last = None;
        for (i, k) in self.kinds.iter().enumerate() {
            if k.zones[zone] > 0.0 {
                last = Some(i);
                roll -= k.zones[zone];
                if roll < 0.0 {
                    return Some(i);
                }
            }
        }
        last
    }

    /// The most a kind's copies are scaled: its range's top times the most
    /// vigour.
    fn most_scale(&self, recipe: &str) -> Option<f64> {
        self.kinds
            .iter()
            .find(|k| k.recipe == recipe)
            .map(|k| k.size[1] * VIGOUR[1])
    }
}

/// **A meadow kind's colour over its prop's at `(x, z)`** under `m` from
/// the map's `seed` ([`Scatter::tone`]'s, and the carpet's,
/// [`carpet`]): the patch's by the wet field, then the copy's own value
/// and warmth from a hash of its place.
pub(crate) fn meadow_tone(m: &Meadow, seed: u64, recipe: &str, x: f64, z: f64) -> [f32; 3] {
    let wet = m.wet(seed, x, z);
    // 0 well inside the green, 1 at the dry level and under it.
    let dry = ((m.wet.1 + 0.4 - wet) / 0.4).clamp(0.0, 1.0) as f32;
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
    };
    let tone = m
        .kinds
        .iter()
        .find(|k| k.recipe == recipe)
        .map_or(Tone::Green, |k| k.tone);
    let (base, [value, warmth]) = match tone {
        Tone::Dry => (mix([0.86, 0.88, 0.84], [1.1, 1.0, 0.84], dry), TONE_SPREAD),
        Tone::Bloom => ([1.0; 3], [0.12, 0.04]),
        Tone::Bush => (
            mix([0.94, 1.02, 0.94], [1.14, 1.02, 0.72], dry * 0.7),
            [0.34, 0.16],
        ),
        Tone::Green => (
            mix([0.92, 1.05, 0.9], [1.22, 1.04, 0.6], dry * 0.9),
            TONE_SPREAD,
        ),
    };
    let h = mix64(x.to_bits() ^ mix64(z.to_bits() ^ TONE_SALT));
    let unit = |bits: u64| ((bits >> 40) as f32) / (1u64 << 24) as f32;
    let v = 1.0 + value * (unit(h) - 0.5);
    let w = warmth * (unit(h << 24) - 0.5) * 2.0;
    [
        base[0] * v * (1.0 + w),
        base[1] * v,
        base[2] * v * (1.0 - w),
    ]
}

/// A meadow resolved against a scatter's layers: each kind's layer and its
/// place among that layer's recipes, and the mixed members' grass the same.
#[derive(Debug, Clone)]
struct Resolved {
    meadow: &'static Meadow,
    kinds: Vec<(Layer, u32)>,
    grass: [[u32; 2]; 4],
    /// Each layer's recipes' size ranges, by their place in the layer.
    sizes: Vec<Vec<Option<[f64; 2]>>>,
}

/// The salt of the hash a meadow cluster's vigour is drawn from.
const VIGOUR_SALT: u64 = 0x7669_676f_7572_2121;

/// How one class populates one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerDensity {
    /// Clusters per hectare in open ground, before the patch noise.
    pub clusters_per_hectare: f64,
    /// The mean members per cluster (at least one).
    pub members: u32,
    /// The cluster's radius, metres.
    pub radius: f64,
}

impl LayerDensity {
    pub const NONE: LayerDensity = LayerDensity {
        clusters_per_hectare: 0.0,
        members: 1,
        radius: 1.0,
    };

    const fn new(clusters_per_hectare: f64, members: u32, radius: f64) -> LayerDensity {
        LayerDensity {
            clusters_per_hectare,
            members,
            radius,
        }
    }

    /// Props per hectare in open ground, on average.
    #[must_use]
    pub fn per_hectare(&self) -> f64 {
        self.clusters_per_hectare * f64::from(self.members)
    }
}

/// One ground class's density, per layer in [`Layer::ALL`] order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassDensity {
    pub class: &'static str,
    pub layers: [LayerDensity; 4],
}

const fn class(class: &'static str, layers: [LayerDensity; 4]) -> ClassDensity {
    ClassDensity { class, layers }
}

const NONE: LayerDensity = LayerDensity::NONE;
const fn d(clusters_per_hectare: f64, members: u32, radius: f64) -> LayerDensity {
    LayerDensity::new(clusters_per_hectare, members, radius)
}

/// **The starting densities**, by ground class: the project's choice, to be
/// tuned in the owner's flights as the relief's amplitudes are. Trees in
/// groves, shrubs in small clumps, grass in tufts, rocks in scatters.
///
/// | class | trees /ha | shrubs /ha | grass /ha | rocks /ha |
/// | --- | ---: | ---: | ---: | ---: |
/// | flat | 0 | 0 | 0 | 0 |
/// | grass | 1.75 | 4.8 | 100 | 0.6 |
/// | rock | 0.32 | 2.4 | 24 | 5 |
/// | sand | 0.06 | 1.8 | 12.5 | 1.2 |
/// | snow | 0.9 | 1.2 | 7.5 | 2.4 |
/// | lava | 0.18 | 0.9 | 7.5 | 4.5 |
/// | water | 0 | 0 | 0 | 0 |
/// | dirt | 0.4 | 4 | 35 | 1.5 |
///
/// Flat ground (paving, built-up) and open water take nothing. `dirt` is
/// G3's class (the owner's answer 5): soft ground between grass and rock.
pub const DENSITIES: [ClassDensity; 8] = [
    class("flat", [NONE; 4]),
    class(
        "grass",
        [
            d(0.25, 7, 22.0),
            d(1.2, 4, 6.0),
            d(10.0, 10, 3.0),
            d(0.2, 3, 5.0),
        ],
    ),
    class(
        "rock",
        [
            d(0.08, 4, 15.0),
            d(0.8, 3, 5.0),
            d(4.0, 6, 3.0),
            d(1.0, 5, 8.0),
        ],
    ),
    class(
        "sand",
        [
            d(0.03, 2, 10.0),
            d(0.6, 3, 5.0),
            d(2.5, 5, 2.5),
            d(0.4, 3, 6.0),
        ],
    ),
    class(
        "snow",
        [
            d(0.15, 6, 20.0),
            d(0.4, 3, 4.0),
            d(1.5, 5, 2.5),
            d(0.6, 4, 7.0),
        ],
    ),
    class(
        "lava",
        [
            d(0.06, 3, 12.0),
            d(0.3, 3, 4.0),
            d(1.5, 5, 2.5),
            d(0.9, 5, 8.0),
        ],
    ),
    class("water", [NONE; 4]),
    class(
        "dirt",
        [
            d(0.1, 4, 15.0),
            d(1.0, 4, 5.0),
            d(5.0, 7, 3.0),
            d(0.5, 3, 6.0),
        ],
    ),
];

/// The density of a ground class by name, ignoring ASCII case.
#[must_use]
pub fn density(class: &str) -> Option<&'static ClassDensity> {
    DENSITIES
        .iter()
        .find(|c| c.class.eq_ignore_ascii_case(class.trim()))
}

/// The most placements one map keeps, per layer. Past it the lowest-ranked
/// are kept, so the budget thins evenly rather than cutting off a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub per_layer: [usize; 4],
}

impl Budget {
    /// The starting budget for one map's dressing area: a few hours of D3's
    /// instancing, not a measured frame cost (D3 sets that).
    pub const DEFAULT: Budget = Budget {
        per_layer: [20_000, 60_000, 400_000, 40_000],
    };

    /// No limit.
    pub const UNLIMITED: Budget = Budget {
        per_layer: [usize::MAX; 4],
    };

    #[must_use]
    pub fn of(&self, layer: Layer) -> usize {
        self.per_layer[layer.index()]
    }
}

impl Default for Budget {
    fn default() -> Self {
        Budget::DEFAULT
    }
}

/// The per-machine settings the scatter reads (ADR 0050: a graphics option).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The share of placements kept, `0` to `1`. Clamped.
    pub density: f64,
    pub budget: Budget,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            density: 1.0,
            budget: Budget::DEFAULT,
        }
    }
}

/// A rectangle of ground, world units, `[x, z]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub min: Point,
    pub max: Point,
}

impl Area {
    /// The square round `points` (a mission's markers and spawns) widened by
    /// `margin`, at least `least_half` from its centre to each side.
    /// `None` when there are no finite points.
    #[must_use]
    pub fn around(points: &[Point], margin: f64, least_half: f64) -> Option<Area> {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for p in points
            .iter()
            .filter(|p| p[0].is_finite() && p[1].is_finite())
        {
            for axis in 0..2 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        if !low[0].is_finite() {
            return None;
        }
        let centre = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
        let half = ((high[0] - low[0]).max(high[1] - low[1]) * 0.5 + margin).max(least_half);
        Some(Area {
            min: [centre[0] - half, centre[1] - half],
            max: [centre[0] + half, centre[1] + half],
        })
    }

    /// Whether `(x, z)` lies inside, the lower edges included and the upper
    /// excluded, so neighbouring areas share no point.
    #[must_use]
    pub fn contains(&self, x: f64, z: f64) -> bool {
        x >= self.min[0] && x < self.max[0] && z >= self.min[1] && z < self.max[1]
    }

    /// The area in hectares.
    #[must_use]
    pub fn hectares(&self) -> f64 {
        (self.max[0] - self.min[0]) * (self.max[1] - self.min[1]) / (HECTARE_SIDE * HECTARE_SIDE)
    }
}

/// One prop standing on the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// Its foot, world units: `y` is the height function's at `(x, z)`.
    pub position: [f64; 3],
    /// Turn about `y`, radians, in `[0, 2π)`.
    pub yaw: f64,
    /// Uniform scale on the library's prop.
    pub scale: f64,
    pub layer: Layer,
    pub kind: Kind,
    /// The library recipe and variant: the package's prop is
    /// `<recipe>_<variant>` in the map's biome.
    pub recipe: &'static str,
    pub variant: u32,
    /// The thinning rank, in `[0, 1)`.
    pub rank: f64,
    /// The footprint's radius at this scale, world units.
    pub reach: f64,
}

impl Placement {
    /// The library prop's name, `<recipe>_<variant>`.
    #[must_use]
    pub fn prop(&self) -> String {
        format!("{}_{}", self.recipe, self.variant)
    }
}

/// Why a scene takes no scatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skip {
    /// Not one of the 81 maps (the archive's 68 and the 13 MercNet maps).
    NotAMap,
    /// A map that takes no dressing (the Solaris arenas, the owner's
    /// answer 11; the MercNet arenas and maze, his answer to checklist 19).
    NoDressing,
    /// The map draws no floor (G1's table has no floor row for it).
    NoFloor,
    /// The floor's class is not in [`DENSITIES`].
    UnknownClass(String),
}

#[derive(Debug, Clone)]
struct LayerPlan {
    layer: Layer,
    density: LayerDensity,
    recipes: Vec<&'static Recipe>,
    mask: Mask,
    /// The largest reach among the layer's recipes and its set pieces' at
    /// the largest scale, world units.
    reach: f64,
    /// The layer's set pieces, their recipes found (item 11).
    pieces: Vec<PiecePlan>,
}

/// A set piece with its recipes.
#[derive(Debug, Clone)]
struct PiecePlan {
    piece: &'static Piece,
    centre: Option<&'static Recipe>,
    members: Vec<&'static Recipe>,
}

/// **Which package a scatter's props come from**: its biome's, or the
/// training maps' take R ([`crate::training`], [`crate::cache::TRAINING`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKey {
    Biome(Biome),
    TrainingR,
}

/// One map's scatter: built once from its seed, biome, class and masks,
/// then asked for any area.
#[derive(Debug, Clone)]
pub struct Scatter {
    seed: u64,
    biome: Biome,
    class: &'static ClassDensity,
    variants: u32,
    settings: Settings,
    layers: Vec<LayerPlan>,
    grass_multiplier: f64,
    /// The grass and shrub layers' meadow, with each of its kinds' place
    /// in its layer's recipes (item 11, ADR 0201 section 10).
    meadow: Option<Resolved>,
    /// The biome's set pieces (item 11).
    pieces: &'static [Piece],
    /// Each layer's multiplier on its class's clusters a hectare, in
    /// [`Layer::ALL`]'s order: one but under [`crate::training`].
    multipliers: [f64; 4],
    /// The package its recipes name.
    library: LibraryKey,
}

impl Scatter {
    /// The scatter of a map, from the biome table, G1's floor class and the
    /// map's masks.
    pub fn for_scene(
        scene: &str,
        inputs: &MaskInputs,
        settings: Settings,
    ) -> Result<Scatter, Skip> {
        if !biome::is_map(scene) {
            return Err(Skip::NotAMap);
        }
        let biome = biome::for_scene(scene).ok_or(Skip::NoDressing)?;
        let class = floor_class(scene).ok_or(Skip::NoFloor)?;
        let density = density(class).ok_or_else(|| Skip::UnknownClass(class.to_owned()))?;
        Ok(Scatter::new(
            scene_seed(scene),
            biome,
            density,
            inputs,
            settings,
        ))
    }

    /// **The training maps' scatter** under a take ([`crate::training`]):
    /// [`Scatter::for_scene`]'s seed, class and masks, the take's kinds
    /// (take R the training set and its pieces, its rock layer's picks
    /// leaning to boulders; take D the desert's set whole), and the level's
    /// multipliers on each layer's clusters.
    pub fn for_training(
        scene: &str,
        inputs: &MaskInputs,
        settings: Settings,
        choice: crate::training::Choice,
    ) -> Result<Scatter, Skip> {
        if !biome::is_map(scene) {
            return Err(Skip::NotAMap);
        }
        biome::for_scene(scene).ok_or(Skip::NoDressing)?;
        let class = floor_class(scene).ok_or(Skip::NoFloor)?;
        let density = density(class).ok_or_else(|| Skip::UnknownClass(class.to_owned()))?;
        let seed = scene_seed(scene);
        let mut scatter = match choice.take {
            crate::training::Take::R => {
                let mut s = Scatter::of_set(
                    seed,
                    props::training_set(),
                    &TRAINING_R_PIECES,
                    density,
                    inputs,
                    settings,
                );
                let set = props::training_set();
                let plan = &mut s.layers[Layer::Rock.index()];
                plan.recipes = crate::training::ROCK_PICKS
                    .iter()
                    .filter_map(|name| set.recipes.iter().find(|r| r.name == *name))
                    .collect();
                s.library = LibraryKey::TrainingR;
                s
            }
            crate::training::Take::D => {
                Scatter::new(seed, Biome::Desert, density, inputs, settings)
            }
        };
        scatter.multipliers = choice.multipliers();
        Ok(scatter)
    }

    /// A scatter from its parts.
    #[must_use]
    pub fn new(
        seed: u64,
        biome: Biome,
        class: &'static ClassDensity,
        inputs: &MaskInputs,
        settings: Settings,
    ) -> Scatter {
        Scatter::of_set(
            seed,
            props::set(biome),
            pieces(biome),
            class,
            inputs,
            settings,
        )
    }

    /// A scatter of a set of kinds and set pieces: its biome's, or the
    /// training maps' ([`Scatter::for_training`]).
    fn of_set(
        seed: u64,
        set: props::Set,
        laid: &'static [Piece],
        class: &'static ClassDensity,
        inputs: &MaskInputs,
        settings: Settings,
    ) -> Scatter {
        let biome = set.biome;
        let named = |name: &str| {
            set.recipes
                .iter()
                .chain(set.pieces)
                .find(|r| r.name == name)
        };
        // The most a recipe's copies are scaled: a meadow kind's own (ADR
        // 0201 section 10), every other the scatter's.
        let grown = meadow(biome);
        let most = |r: &Recipe| grown.and_then(|m| m.most_scale(r.name)).unwrap_or(SCALE[1]);
        let layers: Vec<LayerPlan> = Layer::ALL
            .iter()
            .map(|&layer| {
                let recipes: Vec<&'static Recipe> = set
                    .recipes
                    .iter()
                    .filter(|r| Layer::of(r.kind()) == layer)
                    .collect();
                let pieces: Vec<PiecePlan> = laid
                    .iter()
                    .filter(|p| p.layer == layer)
                    .filter_map(|piece| {
                        let centre = match piece.centre {
                            Some(name) => Some(named(name)?),
                            None => None,
                        };
                        let members: Option<Vec<_>> =
                            piece.members.iter().map(|name| named(name)).collect();
                        Some(PiecePlan {
                            piece,
                            centre,
                            members: members?,
                        })
                    })
                    .collect();
                let reach =
                    recipes
                        .iter()
                        .copied()
                        .chain(pieces.iter().flat_map(|p| {
                            p.centre.iter().copied().chain(p.members.iter().copied())
                        }))
                        .map(|r| recipe_reach(r) * most(r))
                        .fold(0.0_f64, f64::max)
                        * UNITS_PER_METRE;
                LayerPlan {
                    layer,
                    density: class.layers[layer.index()],
                    recipes,
                    mask: Mask::new(inputs, &widened(&MaskRules::V1, reach)),
                    reach,
                    pieces,
                }
            })
            .collect();
        let meadow = grown.and_then(|m| {
            let place = |name: &str| {
                layers.iter().find_map(|plan| {
                    let at = plan.recipes.iter().position(|r| r.name == name)?;
                    Some((plan.layer, at as u32))
                })
            };
            let kinds: Option<Vec<(Layer, u32)>> =
                m.kinds.iter().map(|k| place(k.recipe)).collect();
            let mut grass = [[0u32; 2]; 4];
            for (zone, names) in m.grass.iter().enumerate() {
                for (k, name) in names.iter().enumerate() {
                    grass[zone][k] = place(name).filter(|(l, _)| *l == Layer::Grass)?.1;
                }
            }
            let sizes = layers
                .iter()
                .map(|plan| {
                    plan.recipes
                        .iter()
                        .map(|r| m.kinds.iter().find(|k| k.recipe == r.name).map(|k| k.size))
                        .collect()
                })
                .collect();
            Some(Resolved {
                meadow: m,
                kinds: kinds?,
                grass,
                sizes,
            })
        });
        Scatter {
            seed,
            biome,
            class,
            variants: set.variants.max(1),
            settings,
            layers,
            grass_multiplier: 1.0,
            meadow,
            pieces: laid,
            multipliers: [1.0; 4],
            library: LibraryKey::Biome(biome),
        }
    }

    /// Additional independent grass clusters, preserving the original stream
    /// exactly at one. Fractional passes thin deterministically; the existing
    /// density and per-layer budget still apply. Presentation tuning only.
    #[must_use]
    pub fn with_grass_multiplier(mut self, multiplier: f64) -> Self {
        self.grass_multiplier = if multiplier.is_finite() {
            multiplier.clamp(0.0, 8.0)
        } else {
            1.0
        };
        self
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    #[must_use]
    pub fn biome(&self) -> Biome {
        self.biome
    }

    /// The package its props come from.
    #[must_use]
    pub fn library(&self) -> LibraryKey {
        self.library
    }

    /// Each layer's multiplier on its clusters a hectare, in [`Layer::ALL`]'s
    /// order.
    #[must_use]
    pub fn multipliers(&self) -> [f64; 4] {
        self.multipliers
    }

    /// The ground class's name.
    #[must_use]
    pub fn class(&self) -> &'static str {
        self.class.class
    }

    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// The reach a layer's mask is widened by, world units.
    #[must_use]
    pub fn reach(&self, layer: Layer) -> f64 {
        self.layers[layer.index()].reach
    }

    /// Every placement in `area`, layer by layer in [`Layer::ALL`] order and
    /// cell by cell within a layer, standing at `height(x, z)`.
    ///
    /// Pass `|_, _| 0.0` with ground detail off; with it on, the relief's
    /// height. The budget applies to what this call returns, so ask for the
    /// map's whole dressing area at once.
    pub fn place(&self, area: &Area, height: impl Fn(f64, f64) -> f64) -> Vec<Placement> {
        let mut out = Vec::new();
        for plan in &self.layers {
            let mut layer = self.candidates(plan, area);
            let budget = self.settings.budget.of(plan.layer);
            if layer.len() > budget {
                // Keep the lowest ranks, then restore the cells' order.
                let mut order: Vec<usize> = (0..layer.len()).collect();
                order.sort_by(|&a, &b| layer[a].rank.total_cmp(&layer[b].rank).then(a.cmp(&b)));
                let mut keep = vec![false; layer.len()];
                for &i in &order[..budget] {
                    keep[i] = true;
                }
                let mut flags = keep.into_iter();
                layer.retain(|_| flags.next().unwrap_or(false));
            }
            for p in &mut layer {
                p.position[1] = height(p.position[0], p.position[2]);
            }
            out.extend(layer);
        }
        out
    }

    /// **A placement's colour over its prop's** (item 11, ADR 0201; section
    /// 10): white but under a meadow, where by the wet field at the
    /// placement the green kinds yellow toward the dry patches, the dry
    /// clumps pale into the green and the bushes brown a little, so the
    /// colour changes by patch; then each copy its own value and warmth
    /// within its patch's ([`TONE_SPREAD`]), from a hash of its place.
    #[must_use]
    pub fn tone(&self, p: &Placement) -> [f32; 3] {
        let meadow = self
            .meadow
            .as_ref()
            .filter(|_| matches!(p.layer, Layer::Grass | Layer::Shrub));
        let Some(Resolved { meadow: m, .. }) = meadow else {
            // A set piece's own (item 11): the first of the layer's pieces
            // that lays the recipe.
            return self
                .pieces
                .iter()
                .find(|piece| {
                    piece.layer == p.layer
                        && (piece.centre == Some(p.recipe) || piece.members.contains(&p.recipe))
                })
                .map_or([1.0; 3], |piece| piece.tone);
        };
        meadow_tone(m, self.seed, p.recipe, p.position[0], p.position[2])
    }

    /// The same scatter with no set pieces: a control for the tests.
    #[cfg(test)]
    fn without_pieces(mut self) -> Self {
        for plan in &mut self.layers {
            plan.pieces.clear();
        }
        self.pieces = &[];
        self
    }

    /// Counts per layer and per prop, for a summary.
    #[must_use]
    pub fn census(placements: &[Placement]) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for p in placements {
            *counts.entry(p.layer.name().to_owned()).or_insert(0) += 1;
            *counts
                .entry(format!("{}/{}", p.layer.name(), p.recipe))
                .or_insert(0) += 1;
        }
        counts
    }

    fn candidates(&self, plan: &LayerPlan, area: &Area) -> Vec<Placement> {
        let multiplier = if plan.layer == Layer::Grass {
            self.grass_multiplier
        } else {
            1.0
        };
        let mut out = Vec::new();
        for pass in 0..multiplier.ceil() as u32 {
            let share = (multiplier - f64::from(pass)).min(1.0);
            out.extend(self.cluster_pass(plan, area, pass).into_iter().filter(|p| {
                // Independent of the ordinary density rank, so both levers
                // produce nested subsets, including fractional extra passes.
                let h = mix64(p.position[0].to_bits() ^ mix64(p.position[2].to_bits()));
                (h >> 11) as f64 / 9_007_199_254_740_992.0 < share
            }));
        }
        out
    }

    fn cluster_pass(&self, plan: &LayerPlan, area: &Area, pass: u32) -> Vec<Placement> {
        let density = plan.density;
        if density.clusters_per_hectare <= 0.0 || plan.recipes.is_empty() {
            return Vec::new();
        }
        let keep_share = if self.settings.density.is_finite() {
            self.settings.density.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cell = plan.layer.cell();
        // Times the layer's multiplier: one, exactly, but under a
        // training take ([`crate::training`]).
        let per_cell = density.clusters_per_hectare
            * self.multipliers[plan.layer.index()]
            * (cell / HECTARE_SIDE)
            * (cell / HECTARE_SIDE);
        let radius = density.radius * UNITS_PER_METRE * if pass > 0 { 2.0 } else { 1.0 };
        let (cell_octave, patch_octave) = plan.layer.octaves();
        let (wavelength, strength) = plan.layer.patch();
        let members = density.members.max(1);
        let recipes = plan.recipes.len() as u32;
        let meadow = self
            .meadow
            .as_ref()
            .filter(|_| matches!(plan.layer, Layer::Grass | Layer::Shrub));

        let first = |v: f64| ((v - radius) / cell).floor() as i64;
        let last = |v: f64| ((v + radius) / cell).floor() as i64;
        let mut out = Vec::new();
        for cz in first(area.min[1])..=last(area.max[1]) {
            for cx in first(area.min[0])..=last(area.max[0]) {
                // Keep version-1 placements unchanged. Added clusters have a
                // separate, versioned stream and broader patches, not copies
                // of the same tuft at nearly the same position.
                let seed = if pass == 0 {
                    self.seed
                } else {
                    mix64(self.seed ^ fnv1a64(b"grass-clusters-v2") ^ u64::from(pass))
                };
                let mut rng = Rng::new(lattice(seed, cell_octave, cx, cz));
                let centre = [
                    (cx as f64 + unit(&mut rng)) * cell,
                    (cz as f64 + unit(&mut rng)) * cell,
                ];
                let patch = (1.0
                    + strength
                        * value_noise(self.seed, patch_octave, wavelength, centre[0], centre[1]))
                .clamp(0.0, 2.0);
                let gate = meadow.map_or(1.0, |r| {
                    let m = r.meadow;
                    if plan.layer == Layer::Grass {
                        m.covered(self.seed, centre[0], centre[1]) * m.boost
                    } else {
                        m.shrub_gate(m.wet(self.seed, centre[0], centre[1]))
                    }
                });
                if unit(&mut rng) >= per_cell * patch * gate {
                    continue;
                }
                let mut count = 1 + rng.below(2 * members - 1);
                let mut grove = rng.below(recipes);
                // A set piece takes the cluster if the hash of its cell
                // falls in one's share (item 11): its centre, if any, and
                // members of its own as many as the count says.
                let piece = (!plan.pieces.is_empty())
                    .then(|| {
                        let h = mix64(
                            lattice(self.seed ^ fnv1a64(PIECE_SALT), cell_octave, cx, cz)
                                ^ u64::from(pass),
                        );
                        let mut roll = (h >> 11) as f64 / 9_007_199_254_740_992.0;
                        plan.pieces.iter().find(|p| {
                            roll -= p.piece.share;
                            roll < 0.0
                        })
                    })
                    .flatten();
                if let Some(p) = piece {
                    let [least, most] = p.piece.count;
                    count =
                        u32::from(p.centre.is_some()) + least + (count - 1) % (most - least + 1);
                }
                // The centre's foot, turn and scale, and whether it stood.
                let mut centred: Option<(f64, f64)> = None;
                // Under a meadow the fields at the centre choose the
                // cluster's kind (one more draw: the boundary's raggedness).
                // (ADR 0201 section 10: its zone by the wet and herb
                // fields, the shrubs' their own; its kind there by the sort
                // field; its vigour from a hash of its cell, no draw.)
                let mut vigour = 1.0;
                if let Some(r) = meadow {
                    let m = r.meadow;
                    let jitter = unit(&mut rng) * 2.0 - 1.0;
                    let (x, z) = (centre[0], centre[1]);
                    let zone = if plan.layer == Layer::Grass {
                        m.zone(m.wet(self.seed, x, z), m.herbal(self.seed, x, z), jitter)
                    } else {
                        ZONES - 1
                    };
                    if let Some(k) = m.pick(zone, m.sorted(self.seed, x, z), jitter) {
                        let (layer, at) = r.kinds[k];
                        if layer == plan.layer {
                            grove = at;
                        }
                    }
                    let h = mix64(lattice(seed ^ VIGOUR_SALT, cell_octave, cx, cz));
                    let u = (h >> 11) as f64 / 9_007_199_254_740_992.0;
                    vigour = VIGOUR[0] + (VIGOUR[1] - VIGOUR[0]) * u;
                }
                for member in 0..count {
                    // Every member draws the same numbers, kept or not, so
                    // one member's fate never moves another's.
                    let a = disc(&mut rng);
                    let b = disc(&mut rng);
                    let mut x = centre[0] + (a[0] + b[0]) * 0.5 * radius;
                    let mut z = centre[1] + (a[1] + b[1]) * 0.5 * radius;
                    let mixed = unit(&mut rng) >= 0.75;
                    let other = rng.below(recipes);
                    let variant = rng.below(self.variants);
                    let yaw = unit(&mut rng) * std::f64::consts::TAU;
                    let size = unit(&mut rng);
                    let mut scale = SCALE[0] + (SCALE[1] - SCALE[0]) * size;
                    let accept = unit(&mut rng);
                    let rank = unit(&mut rng);
                    let mut chosen: Option<&'static Recipe> = None;
                    if let Some(p) = piece {
                        let at_centre = member == 0 && p.centre.is_some();
                        if at_centre {
                            (x, z) = (centre[0], centre[1]);
                            chosen = p.centre;
                        } else {
                            // A centre that did not stand takes its members.
                            if p.centre.is_some() && centred.is_none() {
                                continue;
                            }
                            chosen = Some(p.members[other as usize % p.members.len()]);
                            let (bearing, grown) = centred.unwrap_or((-yaw, scale));
                            match p.piece.lay {
                                Lay::Loose { radius } => {
                                    let r = radius * UNITS_PER_METRE;
                                    x = centre[0] + (a[0] + b[0]) * 0.5 * r;
                                    z = centre[1] + (a[1] + b[1]) * 0.5 * r;
                                }
                                Lay::Fan {
                                    start,
                                    length,
                                    spread,
                                } => {
                                    let out = a[0].hypot(a[1]);
                                    let turn =
                                        bearing + a[1].atan2(a[0]) / std::f64::consts::PI * spread;
                                    let d = (start + out * length) * grown * UNITS_PER_METRE;
                                    x = centre[0] + d * turn.cos();
                                    z = centre[1] + d * turn.sin();
                                    scale *= 0.55 + 0.45 * out;
                                }
                            }
                        }
                        let stood = rank < keep_share
                            && area.contains(x, z)
                            && accept < plan.mask.value(x, z);
                        if at_centre && stood {
                            // Its +x, the scarp, along the world's (cos, -sin) of its yaw.
                            centred = Some((-yaw, scale));
                        }
                        if !stood {
                            continue;
                        }
                    }
                    if rank >= keep_share || !area.contains(x, z) {
                        continue;
                    }
                    if accept >= plan.mask.value(x, z) {
                        continue;
                    }
                    let pick = match meadow {
                        // A mixed member is the grass of its own place.
                        Some(r) if mixed && plan.layer == Layer::Grass => {
                            let m = r.meadow;
                            let jitter = f64::from(other) / f64::from(recipes) * 2.0 - 1.0;
                            let zone = m.wet_zone(m.wet(self.seed, x, z), jitter);
                            r.grass[zone][usize::from(jitter >= 0.0)]
                        }
                        _ if mixed => other,
                        _ => grove,
                    };
                    let recipe = chosen.unwrap_or(plan.recipes[pick as usize]);
                    // A meadow kind's own sizes (ADR 0201 section 10): more
                    // small than large, times its cluster's vigour.
                    let sized = meadow.filter(|_| chosen.is_none());
                    if let Some(size_range) =
                        sized.and_then(|r| r.sizes[plan.layer.index()][pick as usize])
                    {
                        let [least, most] = size_range;
                        scale = (least + (most - least) * size.powf(1.4)) * vigour;
                    }
                    let kind = recipe.kind();
                    out.push(Placement {
                        position: [x, 0.0, z],
                        yaw,
                        scale,
                        layer: plan.layer,
                        kind,
                        recipe: recipe.name,
                        variant,
                        rank,
                        reach: recipe_reach(recipe) * scale * UNITS_PER_METRE,
                    });
                }
            }
        }
        out
    }
}

/// G2's rules with every clearance widened by `reach`.
#[must_use]
pub fn widened(rules: &MaskRules, reach: f64) -> MaskRules {
    MaskRules {
        structure_clearance: rules.structure_clearance + reach,
        road_clearance: rules.road_clearance + reach,
        route_clearance: rules.route_clearance + reach,
        marker_clearance: rules.marker_clearance + reach,
        spawn_clearance: rules.spawn_clearance + reach,
        sheet_clearance: rules.sheet_clearance + reach,
        falloff: rules.falloff,
    }
}

/// The dressing area's margin round a mission's markers and spawns: a
/// kilometre.
pub const AREA_MARGIN: f64 = 100_000.0;
/// The dressing area's least half side: 1.5 km from its centre.
pub const AREA_LEAST_HALF: f64 = 150_000.0;
/// The floor quad's own half side, which the area never passes.
pub const FLOOR_HALF: f64 = 640_000.0;

/// **A mission's dressing area**: the square round its markers and spawns,
/// [`AREA_MARGIN`] beyond them and at least [`AREA_LEAST_HALF`] from its
/// centre to each side, cut to the floor quad ([`FLOOR_HALF`]); the square
/// of that least half round the origin when there are none. What D2's
/// preview scatters and what the client draws (D3).
#[must_use]
pub fn mission_area(markers: &[Point], spawns: &[Point]) -> Area {
    let named: Vec<Point> = markers.iter().chain(spawns).copied().collect();
    let mut area = Area::around(&named, AREA_MARGIN, AREA_LEAST_HALF).unwrap_or(Area {
        min: [-AREA_LEAST_HALF, -AREA_LEAST_HALF],
        max: [AREA_LEAST_HALF, AREA_LEAST_HALF],
    });
    for axis in 0..2 {
        area.min[axis] = area.min[axis].max(-FLOOR_HALF);
        area.max[axis] = area.max[axis].min(FLOOR_HALF);
    }
    area
}

/// Uniform in `[0, 1)` from the top 53 bits: exact in `f64`.
fn unit(rng: &mut Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

/// A point uniformly inside the unit disc, by rejection.
fn disc(rng: &mut Rng) -> [f64; 2] {
    loop {
        let p = [unit(rng) * 2.0 - 1.0, unit(rng) * 2.0 - 1.0];
        if p[0] * p[0] + p[1] * p[1] <= 1.0 {
            return p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_terrain::GroundClass;
    use mercs_terrain::mask::{Circle, Footprint};

    fn open(half: f64) -> Area {
        Area {
            min: [-half, -half],
            max: [half, half],
        }
    }

    fn grass() -> &'static ClassDensity {
        density("grass").unwrap()
    }

    fn scatter(inputs: &MaskInputs, settings: Settings) -> Scatter {
        Scatter::new(
            scene_seed("bet1scn1"),
            Biome::Grassland,
            grass(),
            inputs,
            settings,
        )
    }

    #[test]
    fn grass_tuning_adds_clusters_without_moving_existing_props_or_other_layers() {
        let make = |factor| {
            scatter(
                &MaskInputs::default(),
                Settings {
                    budget: Budget::UNLIMITED,
                    ..Settings::default()
                },
            )
            .with_grass_multiplier(factor)
            .place(&open(50_000.0), |_, _| 0.0)
        };
        let base = make(1.0);
        let dense = make(4.0);
        let fractional = make(2.5);
        assert_eq!(base, make(1.0));
        assert!(base.iter().all(|p| dense.contains(p)));
        assert!(fractional.iter().all(|p| dense.contains(p)));
        let other = |p: &Vec<Placement>| {
            p.iter()
                .filter(|p| p.layer != Layer::Grass)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(other(&base), other(&dense));
        let grass = |p: &Vec<Placement>| p.iter().filter(|p| p.layer == Layer::Grass).count();
        assert!(grass(&dense) > grass(&base) * 3);
        for biome in Biome::ALL {
            let s = Scatter::new(
                42,
                biome,
                density("sand").unwrap(),
                &MaskInputs::default(),
                Settings::default(),
            );
            assert_eq!(
                s.place(&open(10_000.0), |_, _| 0.0),
                s.with_grass_multiplier(1.0)
                    .place(&open(10_000.0), |_, _| 0.0)
            );
        }
    }

    #[test]
    fn every_class_g1_and_g2_name_has_a_density() {
        for class in GroundClass::ALL {
            assert!(density(class.name()).is_some(), "{}", class.name());
        }
        for (scene, class) in floor_rows() {
            assert!(density(class).is_some(), "{scene}: {class}");
        }
        assert!(density("dirt").is_some(), "G3's class, taken by name");
        assert!(density("mud").is_none());
        assert!(density(" Grass ").is_some());
    }

    #[test]
    fn a_cell_never_needs_two_clusters() {
        // The patch noise at most doubles a cell's chance; one cluster per
        // cell must still be enough, or the density table would be a lie.
        for class in &DENSITIES {
            for layer in Layer::ALL {
                let d = class.layers[layer.index()];
                let side = layer.cell() / HECTARE_SIDE;
                let (_, strength) = layer.patch();
                let worst = d.clusters_per_hectare * side * side * (1.0 + strength);
                assert!(worst <= 1.0, "{} {}: {worst}", class.class, layer.name());
                assert!(d.members >= 1);
            }
        }
    }

    #[test]
    fn flat_and_water_take_nothing() {
        for name in ["flat", "water"] {
            let s = Scatter::new(
                1,
                Biome::Grassland,
                density(name).unwrap(),
                &MaskInputs::default(),
                Settings::default(),
            );
            assert!(s.place(&open(100_000.0), |_, _| 0.0).is_empty(), "{name}");
        }
    }

    #[test]
    fn floor_classes_come_from_g1s_table() {
        // sig2scn1's soil is dirt since G3 (the owner's answer 5).
        assert_eq!(floor_class("sig2scn1"), Some("dirt"));
        assert_eq!(floor_class("SIG2SCN1"), Some("dirt"));
        assert_eq!(floor_class("bet1scn1"), Some("grass"));
        assert_eq!(floor_class("iva1scn1"), Some("snow"));
        // Two arenas suppress the floor.
        assert_eq!(floor_class("sol1scn1"), None);
        // A map that takes no dressing is skipped before its floor is read.
        let none = MaskInputs::default();
        assert_eq!(
            Scatter::for_scene("sol3scn1", &none, Settings::default()).err(),
            Some(Skip::NoDressing)
        );
        assert_eq!(
            Scatter::for_scene("mis0scn1", &none, Settings::default()).err(),
            Some(Skip::NotAMap)
        );
        let s = Scatter::for_scene("lut4scn1", &none, Settings::default()).unwrap();
        assert_eq!(s.biome(), Biome::BurntForest);
    }

    #[test]
    fn the_seed_is_g2s_mixed_with_the_scatters_version() {
        assert_eq!(scene_seed("SIG2SCN1"), scene_seed("sig2scn1"));
        assert_ne!(scene_seed("sig2scn1"), scene_seed("sig3scn1"));
        assert_ne!(scene_seed("sig2scn1"), hash::seed("sig2scn1", RULE_VERSION));
    }

    #[test]
    fn the_same_map_scatters_the_same_props() {
        let a =
            scatter(&MaskInputs::default(), Settings::default()).place(&open(50_000.0), |_, _| 0.0);
        let b =
            scatter(&MaskInputs::default(), Settings::default()).place(&open(50_000.0), |_, _| 0.0);
        assert!(a.len() > 1_000, "{}", a.len());
        assert_eq!(a, b);
        let other = Scatter::new(
            scene_seed("bet2scn1"),
            Biome::Grassland,
            grass(),
            &MaskInputs::default(),
            Settings::default(),
        )
        .place(&open(50_000.0), |_, _| 0.0);
        assert_ne!(a, other);
    }

    /// Every set piece's recipes are its biome's, set pieces or recipes, in
    /// the piece's layer, and a piece lays at least one prop.
    #[test]
    fn every_set_piece_names_its_biomes_recipes_in_its_layer() {
        for biome in Biome::ALL {
            let set = props::set(biome);
            for piece in pieces(biome) {
                assert!(piece.centre.is_some() || piece.count[0] > 0);
                assert!(piece.count[0] <= piece.count[1] && piece.share > 0.0);
                assert!(!piece.members.is_empty() || piece.count[1] == 0);
                for name in piece.centre.iter().chain(piece.members) {
                    let recipe = set
                        .recipes
                        .iter()
                        .chain(set.pieces)
                        .find(|r| r.name == *name)
                        .unwrap_or_else(|| panic!("{}: no {name}", biome.name()));
                    assert_eq!(Layer::of(recipe.kind()), piece.layer, "{name}");
                }
            }
            // A set piece is never an ordinary pick.
            for recipe in set.pieces {
                assert!(set.recipes.iter().all(|r| r.name != recipe.name));
            }
        }
        assert!(pieces(Biome::Grassland).is_empty());
    }

    /// **The set pieces take whole clusters and move nothing else** (item
    /// 11): in the rock biome every placement either stands as it stood
    /// with no pieces, or is an outcrop or its scree; about one rock
    /// cluster in seven is an outcrop, each with scree fanned off its
    /// scarp (its `+x`, the world's `(cos, -sin)` of its yaw).
    #[test]
    fn the_set_pieces_take_a_few_clusters_and_move_nothing_else() {
        let make = || {
            Scatter::new(
                0x5EED,
                Biome::Rock,
                density("rock").unwrap(),
                &MaskInputs::default(),
                Settings {
                    budget: Budget::UNLIMITED,
                    ..Settings::default()
                },
            )
        };
        let area = open(100_000.0);
        let with = make().place(&area, |_, _| 0.0);
        let without = make().without_pieces().place(&area, |_, _| 0.0);
        let key = |p: &Placement| (p.position[0].to_bits(), p.position[2].to_bits(), p.recipe);
        let before: std::collections::HashSet<_> = without.iter().map(key).collect();
        let mut kept = 0;
        for p in &with {
            if before.contains(&key(p)) {
                kept += 1;
            } else {
                assert!(
                    p.recipe == "rock_outcrop" || p.recipe == "rock_scree",
                    "{} moved",
                    p.prop()
                );
            }
        }
        let outcrops: Vec<&Placement> =
            with.iter().filter(|p| p.recipe == "rock_outcrop").collect();
        let rock_clusters = without.iter().filter(|p| p.layer == Layer::Rock).count() as f64 / 5.0;
        let share = outcrops.len() as f64 / rock_clusters;
        println!(
            "{} of {} kept, {} outcrops of about {rock_clusters:.0} rock clusters ({share:.3})",
            kept,
            with.len(),
            outcrops.len()
        );
        assert!(kept * 10 > with.len() * 8, "most stand as they stood");
        assert!((0.08..0.25).contains(&share), "{share}");
        let Lay::Fan {
            start,
            length,
            spread,
        } = ROCK_PIECES[0].lay
        else {
            panic!("the outcrop's scree is a fan");
        };
        let mut fanned = 0;
        for o in &outcrops {
            let bearing = -o.yaw;
            let scree = with.iter().filter(|p| {
                let (dx, dz) = (p.position[0] - o.position[0], p.position[2] - o.position[2]);
                let d = dx.hypot(dz) / UNITS_PER_METRE / o.scale;
                let off = (dz.atan2(dx) - bearing + std::f64::consts::PI)
                    .rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                p.recipe == "rock_scree"
                    && d >= start - 1e-6
                    && d <= start + length + 1e-6
                    && off.abs() <= spread + 1e-6
            });
            fanned += usize::from(scree.count() >= 3);
        }
        assert!(
            fanned * 10 >= outcrops.len() * 8,
            "{fanned} of {} fanned",
            outcrops.len()
        );
    }

    /// **The meadow's variety** (ADR 0201 section 10): over a square
    /// kilometre of open grassland at the grassland's eight passes, every
    /// kind of the meadow is laid; the dry kinds hold a share of the grass,
    /// not all of it; each kind lies in patches of its own (a 10 m square's
    /// commonest kind far commoner there than over the whole); the bushes
    /// stand nearer the dry level than the grass does; and the sizes span
    /// their ranges.
    #[test]
    fn the_meadow_lays_every_kind_in_patches_and_bushes_at_the_edges() {
        let s = Scatter::new(
            scene_seed("bet1scn1"),
            Biome::Grassland,
            grass(),
            &MaskInputs::default(),
            Settings {
                density: 1.0,
                budget: Budget::UNLIMITED,
            },
        )
        .with_grass_multiplier(8.0);
        let placed = s.place(&open(50_000.0), |_, _| 0.0);
        let m = &GRASSLAND_MEADOW;
        let grass: Vec<&Placement> = placed.iter().filter(|p| p.layer == Layer::Grass).collect();
        let mut kinds = BTreeMap::<&str, usize>::new();
        for p in &placed {
            *kinds.entry(p.recipe).or_default() += 1;
        }
        let share = |names: &[&str]| {
            names
                .iter()
                .map(|n| kinds.get(n).copied().unwrap_or(0))
                .sum::<usize>() as f64
                / grass.len() as f64
        };
        println!("MEADOW {} grass copies; {kinds:?}", grass.len());
        for k in m.kinds {
            assert!(
                kinds.get(k.recipe).copied().unwrap_or(0) > 0,
                "no {}",
                k.recipe
            );
        }
        let dry = share(&["grass_dry", "grass_rust"]);
        println!("MEADOW dry clumps {dry:.3} of the grass");
        assert!(dry > 0.15 && dry < 0.5, "{dry}");
        // Patches: each 10 m square's commonest kind against the whole's.
        let mut squares = BTreeMap::<(i64, i64), BTreeMap<&str, usize>>::new();
        for p in &grass {
            let key = (
                (p.position[0] / 1_000.0).floor() as i64,
                (p.position[2] / 1_000.0).floor() as i64,
            );
            *squares.entry(key).or_default().entry(p.recipe).or_default() += 1;
        }
        let (mut sum, mut n) = (0.0, 0.0);
        for counts in squares.values() {
            let total: usize = counts.values().sum();
            if total >= 10 {
                sum += *counts.values().max().unwrap() as f64 / total as f64;
                n += 1.0;
            }
        }
        let local = sum / n;
        let whole = *kinds
            .iter()
            .filter(|(k, _)| grass.iter().any(|p| p.recipe == **k))
            .map(|(_, c)| c)
            .max()
            .unwrap() as f64
            / grass.len() as f64;
        println!("MEADOW a square's commonest kind {local:.3}, the whole's {whole:.3}");
        assert!(local > 2.0 * whole, "{local} against {whole}");
        // Bushes at the edges: nearer the dry level than the grass.
        let off = |ps: &mut dyn Iterator<Item = &Placement>| {
            let (mut sum, mut n) = (0.0, 0.0);
            for p in ps {
                sum += (m.wet(s.seed, p.position[0], p.position[2]) - m.wet.1).abs();
                n += 1.0;
            }
            sum / n
        };
        let bushes = off(&mut placed.iter().filter(|p| p.layer == Layer::Shrub));
        let tufts = off(&mut grass.iter().copied());
        println!("MEADOW from the dry level: shrubs {bushes:.3}, grass {tufts:.3}");
        assert!(bushes < 0.8 * tufts, "{bushes} against {tufts}");
        // Sizes: the meadow's range, not the scatter's 0.8 to 1.2.
        let (lo, hi) = grass.iter().fold((f64::MAX, 0.0_f64), |(lo, hi), p| {
            (lo.min(p.scale), hi.max(p.scale))
        });
        println!("MEADOW grass scales {lo:.2} to {hi:.2}");
        assert!(lo < 0.5 && hi > 1.7, "{lo} to {hi}");
    }

    /// A rule change that moves a placement must also move SCATTER_VERSION.
    #[test]
    fn the_fingerprint_is_pinned() {
        let placed = Scatter::new(
            0x5EED,
            Biome::Grassland,
            grass(),
            &MaskInputs::default(),
            Settings::default(),
        )
        .place(&open(30_000.0), |_, _| 0.0);
        assert_eq!(placed.len(), 5_818);
        // Meadow sizes use powf(1.4). With this seed, glibc 2.39 and the
        // Windows CRT round two scales differently. Pin the complete native
        // stream, then check a common stream with only scale rounded to f32.
        let mut native = Vec::new();
        let mut common = Vec::new();
        for p in &placed {
            for bytes in [&mut native, &mut common] {
                for v in [p.position[0], p.position[2], p.yaw] {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
            }
            native.extend_from_slice(&p.scale.to_le_bytes());
            common.extend_from_slice(&(p.scale as f32).to_le_bytes());
            for bytes in [&mut native, &mut common] {
                bytes.extend_from_slice(&p.rank.to_le_bytes());
                bytes.extend_from_slice(p.recipe.as_bytes());
                bytes.extend_from_slice(&p.variant.to_le_bytes());
            }
        }
        assert_eq!(fnv1a64(&common), 0xba15_debc_08da_cac4);
        let expected = if cfg!(all(
            target_os = "linux",
            target_env = "gnu",
            target_arch = "x86_64"
        )) {
            0xb78c_cfd9_3af0_5bba
        } else {
            // Grassland meadow by zone, ADR 0201 section 10.
            0xfcd0_27e4_9ee0_b360
        };
        assert_eq!(fnv1a64(&native), expected);
    }

    #[test]
    fn a_square_holds_the_same_props_whatever_is_asked_round_it() {
        let s = scatter(
            &MaskInputs::default(),
            Settings {
                density: 1.0,
                budget: Budget::UNLIMITED,
            },
        );
        let small = Area {
            min: [10_000.0, -20_000.0],
            max: [30_000.0, 0.0],
        };
        let inner = s.place(&small, |_, _| 0.0);
        let outer: Vec<Placement> = s
            .place(&open(60_000.0), |_, _| 0.0)
            .into_iter()
            .filter(|p| small.contains(p.position[0], p.position[2]))
            .collect();
        assert!(!inner.is_empty());
        assert_eq!(inner, outer);
    }

    #[test]
    fn heights_come_from_the_caller() {
        let s = scatter(&MaskInputs::default(), Settings::default());
        let flat = s.place(&open(20_000.0), |_, _| 0.0);
        let raised = s.place(&open(20_000.0), |x, z| (x - z) * 0.01);
        assert!(flat.iter().all(|p| p.position[1] == 0.0));
        assert_eq!(flat.len(), raised.len());
        for (a, b) in flat.iter().zip(&raised) {
            assert_eq!(
                [a.position[0], a.position[2]],
                [b.position[0], b.position[2]]
            );
            assert_eq!(b.position[1], (b.position[0] - b.position[2]) * 0.01);
        }
    }

    #[test]
    fn a_lower_density_and_a_smaller_budget_are_subsets() {
        let area = open(40_000.0);
        let full = scatter(
            &MaskInputs::default(),
            Settings {
                density: 1.0,
                budget: Budget::UNLIMITED,
            },
        )
        .place(&area, |_, _| 0.0);
        let half = scatter(
            &MaskInputs::default(),
            Settings {
                density: 0.5,
                budget: Budget::UNLIMITED,
            },
        )
        .place(&area, |_, _| 0.0);
        let ratio = half.len() as f64 / full.len() as f64;
        assert!((0.45..0.55).contains(&ratio), "{ratio}");
        assert!(half.iter().all(|p| full.contains(p)));

        let grass_budget = full.iter().filter(|p| p.layer == Layer::Grass).count() / 3;
        let mut budget = Budget::UNLIMITED;
        budget.per_layer[Layer::Grass.index()] = grass_budget;
        let thin = scatter(
            &MaskInputs::default(),
            Settings {
                density: 1.0,
                budget,
            },
        )
        .place(&area, |_, _| 0.0);
        assert_eq!(
            thin.iter().filter(|p| p.layer == Layer::Grass).count(),
            grass_budget
        );
        assert!(thin.iter().all(|p| full.contains(p)));
        // The budget thins evenly: kept grass spans the whole area.
        let kept: Vec<&Placement> = thin.iter().filter(|p| p.layer == Layer::Grass).collect();
        let east = kept.iter().filter(|p| p.position[0] > 0.0).count();
        let share = east as f64 / kept.len() as f64;
        assert!((0.3..0.7).contains(&share), "{share}");
    }

    #[test]
    fn density_follows_the_class() {
        // 1,600 ha: enough clusters of trees for their mean to show.
        let area = open(200_000.0);
        let counts: BTreeMap<&str, [f64; 4]> = ["grass", "rock", "sand", "dirt"]
            .into_iter()
            .map(|name| {
                let mut per_layer = [0.0; 4];
                for p in Scatter::new(
                    scene_seed("out1scn1"),
                    Biome::Rock,
                    density(name).unwrap(),
                    &MaskInputs::default(),
                    Settings {
                        density: 1.0,
                        budget: Budget::UNLIMITED,
                    },
                )
                .place(&area, |_, _| 0.0)
                {
                    per_layer[p.layer.index()] += 1.0;
                }
                (name, per_layer)
            })
            .collect();
        let count = |name: &str, layer: Layer| counts[name][layer.index()];
        // Grass carries far more grass and trees than rock does; rock far
        // more rocks; sand least of all but rock.
        assert!(count("grass", Layer::Grass) > 3.0 * count("rock", Layer::Grass));
        assert!(count("grass", Layer::Tree) > 3.0 * count("rock", Layer::Tree));
        assert!(count("rock", Layer::Rock) > 3.0 * count("grass", Layer::Rock));
        assert!(count("sand", Layer::Grass) < count("dirt", Layer::Grass));
        // And each count is near its table's mean over open ground
        // (within the patch noise's swing).
        for name in ["grass", "rock", "dirt"] {
            for layer in Layer::ALL {
                let expected =
                    density(name).unwrap().layers[layer.index()].per_hectare() * area.hectares();
                let got = count(name, layer);
                assert!(
                    got > expected * 0.6 && got < expected * 1.4,
                    "{name} {}: {got} against {expected}",
                    layer.name()
                );
            }
        }
    }

    #[test]
    fn props_cluster() {
        // Nearest-neighbour distance against a uniform scatter of the same
        // count: clusters sit much closer together (Clark and Evans' ratio).
        let area = open(50_000.0);
        let trees: Vec<[f64; 2]> = scatter(&MaskInputs::default(), Settings::default())
            .place(&area, |_, _| 0.0)
            .iter()
            .filter(|p| p.layer == Layer::Tree)
            .map(|p| [p.position[0], p.position[2]])
            .collect();
        assert!(trees.len() > 50, "{}", trees.len());
        let mut sum = 0.0;
        for (i, a) in trees.iter().enumerate() {
            let mut best = f64::INFINITY;
            for (j, b) in trees.iter().enumerate() {
                if i != j {
                    best = best.min((a[0] - b[0]).hypot(a[1] - b[1]));
                }
            }
            sum += best;
        }
        let mean = sum / trees.len() as f64;
        let side = area.max[0] - area.min[0];
        let uniform = 0.5 * side / (trees.len() as f64).sqrt();
        assert!(mean < 0.35 * uniform, "{mean} against {uniform}");
    }

    /// Distance from `p` to the segment `a`-`b`, written out here rather
    /// than borrowed from the mask, so the test checks it independently.
    fn segment(a: Point, b: Point, p: Point) -> f64 {
        let v = [b[0] - a[0], b[1] - a[1]];
        let w = [p[0] - a[0], p[1] - a[1]];
        let t = ((w[0] * v[0] + w[1] * v[1]) / (v[0] * v[0] + v[1] * v[1])).clamp(0.0, 1.0);
        (w[0] - v[0] * t).hypot(w[1] - v[1] * t)
    }

    #[test]
    fn the_masks_hold_props_off_what_a_mission_placed() {
        let inputs = MaskInputs {
            boxes: vec![Footprint {
                min: [-3_000.0, -2_000.0],
                max: [3_000.0, 2_000.0],
            }],
            spheres: vec![Circle {
                centre: [25_000.0, 25_000.0],
                radius: 1_500.0,
            }],
            roads: vec![
                [
                    [-40_000.0, 10_000.0],
                    [40_000.0, 10_000.0],
                    [40_000.0, 11_000.0],
                ],
                [
                    [-40_000.0, 10_000.0],
                    [40_000.0, 11_000.0],
                    [-40_000.0, 11_000.0],
                ],
            ],
            spawns: vec![[-20_000.0, -20_000.0]],
            sheets: vec![[
                [20_000.0, -30_000.0],
                [35_000.0, -30_000.0],
                [20_000.0, -15_000.0],
            ]],
            ..MaskInputs::default()
        };
        let placed = scatter(
            &inputs,
            Settings {
                density: 1.0,
                budget: Budget::UNLIMITED,
            },
        )
        .place(&open(45_000.0), |_, _| 0.0);
        assert!(placed.len() > 1_000);
        for p in &placed {
            let at = [p.position[0], p.position[2]];
            let r = p.reach;
            let rules = MaskRules::V1;
            let gap = |d: f64, clearance: f64| d > clearance + r;
            let b = inputs.boxes[0];
            let dx = (b.min[0] - at[0]).max(at[0] - b.max[0]).max(0.0);
            let dz = (b.min[1] - at[1]).max(at[1] - b.max[1]).max(0.0);
            assert!(
                gap(dx.hypot(dz), rules.structure_clearance),
                "{p:?} on the box"
            );
            let s = inputs.spheres[0];
            let ds = (at[0] - s.centre[0]).hypot(at[1] - s.centre[1]) - s.radius;
            assert!(gap(ds, rules.structure_clearance), "{p:?} on the sphere");
            // The road is the rectangle -40,000 <= x <= 40,000,
            // 10,000 <= z <= 11,000.
            let rx = (-40_000.0 - at[0]).max(at[0] - 40_000.0).max(0.0);
            let rz = (10_000.0 - at[1]).max(at[1] - 11_000.0).max(0.0);
            let dr = rx.hypot(rz);
            assert!(gap(dr, rules.road_clearance), "{p:?} on the road");
            let sp = inputs.spawns[0];
            let dp = (at[0] - sp[0]).hypot(at[1] - sp[1]);
            assert!(gap(dp, rules.spawn_clearance), "{p:?} on the spawn");
            // The sheet: x >= 20,000, z >= -30,000, x + z <= 5,000.
            let inside = at[0] >= 20_000.0 && at[1] >= -30_000.0 && at[0] + at[1] <= 5_000.0;
            assert!(!inside, "{p:?} on the sheet");
            let [a, b, c] = inputs.sheets[0];
            let to_sheet = segment(a, b, at)
                .min(segment(b, c, at))
                .min(segment(c, a, at));
            assert!(gap(to_sheet, rules.sheet_clearance), "{p:?} at the sheet");
        }
        // And the masks bite: fewer props than in open ground.
        let open_count = scatter(
            &MaskInputs::default(),
            Settings {
                density: 1.0,
                budget: Budget::UNLIMITED,
            },
        )
        .place(&open(45_000.0), |_, _| 0.0)
        .len();
        assert!(placed.len() < open_count);
    }
}
