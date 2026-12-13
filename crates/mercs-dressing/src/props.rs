//! The library: each biome's looks, its props, their levels of detail and
//! the triangle budget each level is held to.
//!
//! **A prop is a function of the library seed, its biome, its name and its
//! variant.** Each variant draws its own proportions from its seed (within
//! the ranges below), then each level of detail is built from the same
//! skeleton or shape, so the levels agree.
//!
//! ## Triangle budgets, per prop and level
//!
//! | Kind | Level 0 | Level 1 | Level 2 | Notes |
//! | --- | ---: | ---: | ---: | --- |
//! | Broadleaf tree | 4,000 | 1,200 | 300 | tubes and leaf cards |
//! | Conifer | 3,000 | 1,000 | 250 | tubes and needle sprays |
//! | Dead snag | 1,500 | 500 | 120 | tubes and a few twig cards |
//! | Shrub | 160 | 48 | 16 | cards and three-sided stems |
//! | Grass tuft | 32 | 8 | 4 | bent blade cards |
//! | Rock | 1,280 | 320 | 80 | the icosphere at subdivision 3, 2 and 1 |
//! | Stone (under 1.5 m) | 320 | 80 | 20 | the icosphere at subdivision 2, 1 and 0 |
//! | Succulent | 600 | 200 | 64 | solid leaves or ribs ([`crate::succulent`]) |
//!
//! A snag in the [`Form::NestedKept`] library (N21) keeps every branch at
//! every level, within 1,500, 500 and 300 ([`KEPT_SNAG_BUDGET`]).
//!
//! Level 0 is for the nearest props, a few tens of metres; D3 sets the
//! switch distances and adds impostor billboards past level 2. A biome set
//! instanced a few thousand times stays within a frame budget D3 states.

use crate::biome::Biome;
use crate::cards::{self, Fan, Shrub, Tuft};
use crate::maps::{BarkLook, FoliageCell, FoliageLook, MeadowLook, RockLook};
use crate::mesh::Mesh;
use crate::pieces::{self, Beds, Bones, Log, Shards, Stump, Tumbleweed};
use crate::rng::{Rng, seed};
use crate::rock::{self, Shape};
use crate::succulent::{self, Barrel, Rosette, Skin};
use crate::tree::{self, CardStyle, Colonise, Detail, Envelope, Foliage, Whorls};

/// The generator's version. **Change it with any change to the output**: the
/// package and its cache folder record it, and the pinned fingerprint test
/// names it. Version 2 (item 11, ADR 0201): the foliage atlas's sixteen
/// cells and the grassland's ground cover; version 3 (item 11's second
/// part): every other biome's set pieces ([`Set::pieces`]), added after
/// its recipes, so no earlier prop moved; version 4: the tumbleweed's
/// twelve cards radiating from its centre into a ball; version 5 (the
/// owner's "bigger outcrops, shard clusters"): the rock biome's outcrop
/// bedded and 6 to 15 m long ([`Build::Beds`]), the ice's shards in
/// leaning clusters ([`Build::Shards`]); version 6 (the owner's "a good
/// bit more variety"): the grassland's eight further atlas cells, nine
/// more ground-cover kinds, three bushes ([`Build::Bush`]) and each fan's
/// variants their own ([`cards::FAN_VARIETY`]), the grassland's alone;
/// version 7 (round twenty-four, the owner: "several of the ribs don't
/// appear at all until the player gets close ... reduce it to half the
/// size"): the desert's ribcage keeps every rib at every level and is half
/// as large, the desert's alone; version 8 (round twenty-four, the owner:
/// "our grass tufts need to fan out a lot more"): every biome's grass
/// tufts fanned out wider than tall, the grassland's fans' cards leaving
/// the ground lower and arching further, each card's angle its own over a
/// wider range ([`cards::FAN_RISE_JITTER`]), so the desert's brush too.
pub const GENERATOR_VERSION: u64 = 8;

/// **The farthest a fanned grass tuft's tips lean out**, metres: its
/// spread times its height (version 8). A blade is up to 1.1 of the tuft's
/// height, sits up to 0.06 m off the centre and is 0.14 m across at its
/// tip, so the tuft keeps within the grass kind's 0.4 m reach.
pub const TUFT_LEAN_REACH: f32 = 0.26;

/// **The version every prop's and map's seed hears**: D1's, kept when the
/// generator's moved to 2 (item 11), which changed the atlas's layout and
/// added props but no prop's shape and no map's pattern, so every prop of
/// version 1 grows as it did (the same skeleton, cards and stream) and only
/// its foliage's texture coordinates moved with its cell. Change it only
/// to re-roll the whole library.
pub const SEED_VERSION: u64 = 1;

/// Levels of detail per prop.
pub const LEVELS: usize = 3;

/// **How a library's levels relate** (N10, ADR 0050).
///
/// - [`Form::Legacy`]: each level built on its own, as D1 to D3b built
///   them (the reviewed library, byte for byte). A tree's coarser foliage
///   is a fresh draw of cards and a grass tuft's coarser level a fresh
///   fan of blades, so a change of level replaces one with the other.
/// - [`Form::Nested`]: each coarser level is a subset of the finer one,
///   and every level but the last carries **morph targets** that take it
///   onto the next (`Mesh::morph`): the client slides a prop's vertices
///   there across a band before the change, so the change itself shows
///   nothing. Level 0 is the legacy level 0 (save a grass tuft's lean
///   directions, which alternate so its subsets keep both); trees' coarser
///   cards are level 0's cards, fewer and larger; shrubs and rocks keep
///   their legacy levels and only gain the targets. A snag's coarser wood
///   drops its thinnest branches, each collapsing onto its parent.
/// - [`Form::NestedKept`] (N21): [`Form::Nested`], save that **a snag's
///   coarser levels keep every branch and twig card of its level 0**, as
///   cheaper tubes (fewer rings, fewer sides on the thick ones,
///   [`KEPT_SNAG_DETAIL`]), so no branch grows out of its parent as the
///   eye comes near; the snag's budget is [`KEPT_SNAG_BUDGET`]. Every other
///   prop is [`Form::Nested`]'s to the byte.
/// - [`Form::NestedFull`] (N21, the client's default): [`Form::Nested`],
///   save that a snag draws its level 0 at every level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Form {
    #[default]
    Legacy,
    Nested,
    NestedKept,
    NestedFull,
}

impl Form {
    /// The manifest's and the cache folder's word for it, `None` for the
    /// legacy form (whose manifest and folder are the reviewed ones).
    #[must_use]
    pub fn tag(self) -> Option<&'static str> {
        match self {
            Form::Legacy => None,
            Form::Nested => Some("nested1"),
            Form::NestedKept => Some("nested2"),
            Form::NestedFull => Some("nested2-full"),
        }
    }

    /// Whether its levels are nested and carry morph targets: every form
    /// but the legacy one.
    #[must_use]
    pub fn nested(self) -> bool {
        self != Form::Legacy
    }

    /// How a snag's coarser wood keeps its branches in this form.
    fn snag_wood(self) -> Wood {
        match self {
            Form::Legacy | Form::Nested => Wood::Thinned,
            Form::NestedKept => Wood::Kept,
            Form::NestedFull => Wood::Full,
        }
    }
}

/// **How a nested tree's coarser wood relates to its level 0** (N21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wood {
    /// Thinned by radius to the level's budget (N10, and every broadleaf
    /// and conifer): the thinnest branches are left out.
    Thinned,
    /// Every branch level 0 skins, as cheaper tubes ([`KEPT_SNAG_DETAIL`]).
    Kept,
    /// Level 0's wood itself.
    Full,
}

/// **A snag's coarser levels under [`Form::NestedKept`]** (N21): the most
/// sides of a tube and the stride along a branch at levels 1 and 2. Level
/// 0 is unchanged (8 sides, every node), and every level skins every branch
/// level 0 skins. Five sides, not four: a square trunk is up to 29%
/// narrower seen across its corners, a pentagon 5%. Level 2's stride is a
/// multiple of level 1's, so every ring level 2 lays is one level 1 laid
/// and the morph lands exactly (`lod-census` residual 0.00%; strides 2 and
/// 3 left 4-5%).
pub const KEPT_SNAG_DETAIL: [(u32, usize); 2] = [(5, 2), (5, 4)];

/// **A snag's triangle budget under [`Form::NestedKept`]** (N21), in
/// place of [`Kind::budget`]'s: level 0's and level 1's are unchanged, and
/// level 2 holds every branch, so it may cost more than N10's 120. The
/// library's snags take 294 to 422 at level 1 and 176 to 272 at level 2.
pub const KEPT_SNAG_BUDGET: [u32; LEVELS] = [1_500, 500, 300];

/// A prop's material: one of the three map sets in its biome's package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Material {
    Bark,
    Rock,
    Foliage,
}

impl Material {
    pub const ALL: [Material; 3] = [Material::Bark, Material::Rock, Material::Foliage];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Material::Bark => "bark",
            Material::Rock => "rock",
            Material::Foliage => "foliage",
        }
    }

    /// Cut out at alpha one half and drawn from both sides.
    #[must_use]
    pub fn cutout(self) -> bool {
        self == Material::Foliage
    }
}

/// What kind of thing a prop is, which sets its budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Broadleaf,
    Conifer,
    Snag,
    Shrub,
    Grass,
    Rock,
    Stone,
    /// A city planter's agave, aloe or barrel cactus ([`CITY_SUCCULENTS`]).
    Succulent,
    /// **Ground cover** (item 11, ADR 0201): a fern, a broad-leaved weed,
    /// meadow flowers or a dry grass clump, a fan of cards
    /// ([`Build::Fan`]), scattered with the grass.
    Cover,
    /// **A set piece** (item 11, ADR 0201): a rock outcrop, a frosted ice
    /// shard, a fallen log, a burnt stump, a ribcage or a tumbleweed, a
    /// biome's few ([`Set::pieces`]), rigid, scattered with the rocks.
    Piece,
}

impl Kind {
    /// The most triangles each level may have.
    #[must_use]
    pub fn budget(self) -> [u32; LEVELS] {
        match self {
            Kind::Broadleaf => [4_000, 1_200, 300],
            Kind::Conifer => [3_000, 1_000, 250],
            Kind::Snag => [1_500, 500, 120],
            Kind::Shrub => [160, 48, 16],
            Kind::Grass => [32, 8, 4],
            Kind::Rock => [1_280, 320, 80],
            Kind::Stone => [320, 80, 20],
            Kind::Succulent => [600, 200, 64],
            Kind::Cover => [48, 16, 8],
            // The ribcage's every rib at every level (generator version
            // 7) takes up to 480 and 270 at levels 1 and 2; every other
            // piece keeps within the rock's 320 and 80.
            Kind::Piece => [1_280, 480, 280],
        }
    }

    /// The most triangles each level may have in `form`: [`Kind::budget`],
    /// save a snag's under the N21 forms ([`KEPT_SNAG_BUDGET`], and level
    /// 0's at every level under [`Form::NestedFull`]).
    #[must_use]
    pub fn budget_in(self, form: Form) -> [u32; LEVELS] {
        match (self, form.snag_wood()) {
            (Kind::Snag, Wood::Kept) => KEPT_SNAG_BUDGET,
            (Kind::Snag, Wood::Full) => [self.budget()[0]; LEVELS],
            _ => self.budget(),
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Broadleaf => "broadleaf",
            Kind::Conifer => "conifer",
            Kind::Snag => "snag",
            Kind::Shrub => "shrub",
            Kind::Grass => "grass",
            Kind::Rock => "rock",
            Kind::Stone => "stone",
            Kind::Succulent => "succulent",
            Kind::Cover => "cover",
            Kind::Piece => "piece",
        }
    }
}

/// One drawable piece of one level: a mesh in one material.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub material: Material,
    pub mesh: Mesh,
}

/// A generated prop: its levels, finest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    /// `<recipe>_<variant>`, unique in its biome.
    pub name: String,
    pub recipe: &'static str,
    pub kind: Kind,
    pub variant: u32,
    pub seed: u64,
    pub levels: Vec<Vec<Part>>,
}

impl Prop {
    #[must_use]
    pub fn triangles(&self, level: usize) -> u32 {
        self.levels[level]
            .iter()
            .map(|p| p.mesh.triangles() as u32)
            .sum()
    }

    /// The box round level 0, metres.
    #[must_use]
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for part in &self.levels[0] {
            if let Some((a, b)) = part.mesh.bounds() {
                for k in 0..3 {
                    lo[k] = lo[k].min(a[k]);
                    hi[k] = hi[k].max(b[k]);
                }
            }
        }
        (lo, hi)
    }
}

/// How a recipe builds its prop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Build {
    Broadleaf {
        height: [f32; 2],
        foliage: FoliageCell,
        leafy: bool,
    },
    /// **A street tree** (the city uplift, [`CITY_TREES`]): a leafy
    /// broadleaf grown as [`Build::Broadleaf`] is, its crown's proportions
    /// its own, each a share of its height: `width`, the crown's half-width
    /// (a range); `tall`, its half-height; `centre`, its centre's height;
    /// `trunk`, the clear trunk under it (a range).
    Street {
        height: [f32; 2],
        width: [f32; 2],
        tall: f32,
        centre: f32,
        trunk: [f32; 2],
    },
    Conifer {
        height: [f32; 2],
        foliage: FoliageCell,
        whorls: u32,
        ragged: f32,
        droop: f32,
    },
    Snag {
        height: [f32; 2],
        twig_cards: bool,
    },
    Shrub {
        cell: FoliageCell,
        height: [f32; 2],
        width: f32,
    },
    Grass {
        height: [f32; 2],
    },
    Rock {
        size: [f32; 2],
        squash: f32,
        bumps: f32,
        sharp: f32,
        strata: f32,
    },
    /// A succulent's rosette of solid leaves ([`succulent::rosette`]).
    Rosette(Rosette),
    /// A ribbed barrel cactus ([`succulent::barrel`]).
    Barrel(Barrel),
    /// **A fan of cards** ([`cards::nested_fan`]; item 11): the ground
    /// cover's ferns, weeds, flowers and dry grass, each its length drawn
    /// within 0.85 to 1.15 of the recipe's.
    Fan(Fan),
    /// **A rock leaning out of the ground** (item 11's set pieces): the
    /// rock generator's [`Build::Rock`], `finest` its finest level (3 a
    /// rock's, 2 a stone's), then tilted about its `z` by `tilt` (radians,
    /// a range), its high side `+x`, and sunk till that side's foot is in
    /// the ground: a lone ice shard (the outcrop's until the bedded
    /// [`Build::Beds`]).
    Outcrop {
        size: [f32; 2],
        squash: f32,
        bumps: f32,
        sharp: f32,
        strata: f32,
        tilt: [f32; 2],
        finest: u32,
    },
    /// **A bedded outcrop** ([`pieces::beds`]; the owner's "bigger
    /// outcrops"): rounded beds of the rock generator stacked, stepped back
    /// at the scarp and dipping, on the rock map.
    Beds(Beds),
    /// **A cluster of ice shards** ([`pieces::shards`]; the owner's "shard
    /// clusters"): blades of the rock generator leaning out of one root, on
    /// the rock map.
    Shards(Shards),
    /// A fallen log ([`pieces::log`]), on the bark map.
    Log(Log),
    /// A burnt stump ([`pieces::stump`]), on the bark map.
    Stump(Stump),
    /// A ribcage and a skull ([`pieces::bones`]), on the bark map (bleached
    /// by the scatter's tone).
    Bones(Bones),
    /// A tumbleweed ([`pieces::tumbleweed`]): twig cards in a ball.
    Tumbleweed(Tumbleweed),
    /// **Brush** (the desert's): a fan of cards as [`Build::Fan`], a shrub.
    Brush(Fan),
    /// **A bush** (ADR 0201 section 10, the owner's "more variety in our
    /// ... bushes"): a shrub's dome of cards ([`cards::shrub`]) in a shape
    /// of its own: `height` a range, metres; `width` its width and `card`
    /// a card's side, each a share of its height, so a round bush is about
    /// as wide as tall, a spreading one two or three times wider and an
    /// upright one half as wide.
    Bush {
        cell: FoliageCell,
        height: [f32; 2],
        width: f32,
        card: f32,
    },
}

/// A prop recipe: a name and how to build it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recipe {
    pub name: &'static str,
    pub build: Build,
}

impl Recipe {
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self.build {
            Build::Broadleaf { .. } | Build::Street { .. } => Kind::Broadleaf,
            Build::Conifer { .. } => Kind::Conifer,
            Build::Snag { .. } => Kind::Snag,
            Build::Shrub { .. } => Kind::Shrub,
            Build::Grass { .. } => Kind::Grass,
            Build::Rock { size, .. } if size[1] < 1.5 => Kind::Stone,
            Build::Rock { .. } => Kind::Rock,
            Build::Rosette(_) | Build::Barrel(_) => Kind::Succulent,
            Build::Fan(_) => Kind::Cover,
            Build::Brush(_) | Build::Bush { .. } => Kind::Shrub,
            Build::Outcrop { .. }
            | Build::Beds(_)
            | Build::Shards(_)
            | Build::Log(_)
            | Build::Stump(_)
            | Build::Bones(_)
            | Build::Tumbleweed(_) => Kind::Piece,
        }
    }
}

/// A biome's maps and props.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub biome: Biome,
    pub bark: BarkLook,
    pub rock: RockLook,
    pub foliage: FoliageLook,
    pub recipes: &'static [Recipe],
    /// **Its set pieces** (item 11, ADR 0201): built into its library after
    /// [`Set::recipes`], but never one of the scatter's ordinary picks; the
    /// scatter's [`crate::scatter::pieces`] lays them in their own few
    /// clusters, and the client rolls the desert's tumbleweeds.
    pub pieces: &'static [Recipe],
    pub variants: u32,
}

/// The five biome sets.
///
/// Colours are taken by eye from each biome's floor images and its maps as
/// the game draws them (the census sheet and the self-test captures on the
/// share); proportions are the project's choice, at the scale a Mech stands
/// (about 11 m for the Catapult).
#[must_use]
pub fn set(biome: Biome) -> Set {
    match biome {
        Biome::Desert => Set {
            biome,
            bark: BarkLook {
                dark: [72, 58, 46],
                light: [168, 150, 128],
                ridges: 5,
                patch: [196, 180, 150],
                patch_cover: 0.35,
                roughness: 0.9,
            },
            rock: RockLook {
                dark: [118, 74, 42],
                light: [214, 170, 118],
                strata: 0.8,
                vesicles: 0.0,
                cover: [200, 160, 110],
                cover_amount: 0.25,
                roughness: 0.88,
            },
            foliage: FoliageLook {
                leaf: [[118, 116, 70], [150, 138, 84]],
                needle: [[110, 110, 66], [140, 132, 80]],
                twig: [104, 84, 62],
                grass: [[150, 126, 78], [214, 190, 132]],
                dry: [[150, 120, 76], [222, 196, 140]],
                frond: [[100, 104, 64], [140, 136, 84]],
                weed: [[96, 100, 62], [140, 134, 86]],
                bloom: [[230, 214, 170], [220, 170, 70], [196, 120, 90]],
                meadow: None,
                frost: 0.0,
                leaves: 40,
                leaf_width: 0.18,
                roughness: 0.85,
            },
            recipes: &DESERT,
            pieces: &DESERT_PIECES,
            variants: 3,
        },
        Biome::Ice => Set {
            biome,
            bark: BarkLook {
                dark: [44, 36, 32],
                light: [110, 96, 86],
                ridges: 7,
                patch: [220, 228, 236],
                patch_cover: 0.3,
                roughness: 0.82,
            },
            rock: RockLook {
                dark: [70, 78, 90],
                light: [160, 170, 184],
                strata: 0.1,
                vesicles: 0.0,
                cover: [232, 240, 250],
                cover_amount: 0.3,
                roughness: 0.75,
            },
            foliage: FoliageLook {
                leaf: [[70, 88, 70], [96, 110, 96]],
                needle: [[30, 58, 46], [52, 80, 62]],
                twig: [70, 60, 54],
                grass: [[120, 126, 112], [210, 220, 222]],
                dry: [[120, 114, 96], [200, 196, 180]],
                frond: [[60, 80, 64], [100, 116, 100]],
                weed: [[60, 78, 66], [96, 112, 98]],
                bloom: [[230, 234, 240], [200, 206, 220], [170, 170, 200]],
                meadow: None,
                frost: 0.75,
                leaves: 36,
                leaf_width: 0.3,
                roughness: 0.7,
            },
            recipes: &ICE,
            pieces: &ICE_PIECES,
            variants: 3,
        },
        Biome::Grassland => Set {
            biome,
            bark: BarkLook {
                dark: [52, 42, 32],
                light: [128, 110, 90],
                ridges: 6,
                patch: [104, 126, 72],
                patch_cover: 0.3,
                roughness: 0.85,
            },
            rock: RockLook {
                dark: [64, 62, 56],
                light: [138, 134, 124],
                strata: 0.15,
                vesicles: 0.0,
                cover: [86, 112, 54],
                cover_amount: 0.25,
                roughness: 0.85,
            },
            foliage: FoliageLook {
                leaf: [[52, 92, 34], [96, 132, 48]],
                needle: [[30, 66, 36], [52, 92, 46]],
                twig: [80, 64, 46],
                grass: [[50, 82, 32], [130, 154, 70]],
                dry: [[124, 94, 50], [216, 172, 98]],
                frond: [[40, 80, 28], [88, 130, 44]],
                weed: [[38, 70, 28], [84, 118, 50]],
                bloom: [[236, 232, 214], [230, 198, 62], [152, 112, 184]],
                // The reference's meadow (ADR 0201 section 10): straw and
                // orange-brown for the dry patches, a dock's red, a
                // thistle's purple, bracken's yellow-green, spikes of
                // purple, pink and white, a bush's deep green.
                meadow: Some(MeadowLook {
                    wisp: [[62, 96, 36], [196, 182, 116]],
                    straw: [222, 200, 142],
                    rust: [[108, 60, 32], [200, 128, 66]],
                    dock: [[42, 74, 30], [136, 46, 34]],
                    thistle: [[96, 116, 84], [156, 82, 168], [128, 96, 62]],
                    bracken: [[58, 96, 30], [140, 166, 64]],
                    spike: [[142, 92, 196], [222, 118, 160], [238, 234, 222]],
                    bush: [[24, 50, 22], [88, 128, 48]],
                }),
                frost: 0.0,
                leaves: 56,
                leaf_width: 0.45,
                roughness: 0.65,
            },
            recipes: &GRASSLAND,
            pieces: &[],
            variants: 3,
        },
        Biome::Rock => Set {
            biome,
            bark: BarkLook {
                dark: [56, 48, 42],
                light: [132, 120, 106],
                ridges: 6,
                patch: [150, 150, 120],
                patch_cover: 0.3,
                roughness: 0.88,
            },
            rock: RockLook {
                dark: [62, 57, 52],
                light: [140, 130, 118],
                strata: 0.35,
                vesicles: 0.0,
                cover: [120, 104, 84],
                cover_amount: 0.3,
                roughness: 0.9,
            },
            foliage: FoliageLook {
                leaf: [[78, 90, 50], [110, 116, 66]],
                needle: [[36, 62, 44], [60, 86, 56]],
                twig: [86, 70, 56],
                grass: [[86, 90, 56], [156, 150, 102]],
                dry: [[120, 104, 70], [190, 170, 118]],
                frond: [[64, 84, 46], [104, 116, 64]],
                weed: [[62, 80, 46], [100, 112, 66]],
                bloom: [[230, 226, 206], [214, 190, 90], [160, 130, 170]],
                meadow: None,
                frost: 0.0,
                leaves: 36,
                leaf_width: 0.25,
                roughness: 0.8,
            },
            recipes: &ROCK,
            pieces: &ROCK_PIECES,
            variants: 3,
        },
        // **The burnt forest** (`lut3`, `lut4`, `lut6`; the owner's answer 9
        // to wave 2): D1's charred bark, burnt twigs and ash grass, and the
        // rock set's stone in a darker, ash-dusted grey with no vesicles and
        // no lava-red cover.
        Biome::BurntForest => Set {
            biome,
            bark: BarkLook {
                dark: [16, 14, 13],
                light: [62, 54, 50],
                ridges: 7,
                patch: [120, 112, 106],
                patch_cover: 0.25,
                roughness: 0.92,
            },
            rock: RockLook {
                dark: [40, 37, 35],
                light: [102, 95, 88],
                strata: 0.3,
                vesicles: 0.0,
                cover: [112, 108, 102],
                cover_amount: 0.3,
                roughness: 0.9,
            },
            foliage: FoliageLook {
                leaf: [[60, 52, 40], [86, 70, 50]],
                needle: [[44, 40, 34], [70, 62, 52]],
                twig: [40, 34, 30],
                grass: [[60, 48, 38], [128, 112, 92]],
                dry: [[80, 64, 48], [150, 126, 98]],
                frond: [[56, 50, 40], [86, 72, 56]],
                weed: [[54, 50, 40], [84, 72, 56]],
                bloom: [[180, 170, 160], [150, 120, 80], [120, 100, 100]],
                meadow: None,
                frost: 0.0,
                leaves: 24,
                leaf_width: 0.2,
                roughness: 0.9,
            },
            recipes: &BURNT_FOREST,
            pieces: &BURNT_FOREST_PIECES,
            variants: 3,
        },
    }
}

const DESERT: [Recipe; 5] = [
    Recipe {
        name: "snag_dry",
        build: Build::Snag {
            height: [4.0, 7.0],
            twig_cards: true,
        },
    },
    Recipe {
        name: "shrub_scrub",
        build: Build::Shrub {
            cell: FoliageCell::Twigs,
            height: [0.6, 1.2],
            width: 1.2,
        },
    },
    Recipe {
        name: "grass_dry",
        build: Build::Grass { height: [0.3, 0.6] },
    },
    Recipe {
        name: "rock_sandstone",
        build: Build::Rock {
            size: [1.0, 3.5],
            squash: 0.7,
            bumps: 0.18,
            sharp: 0.2,
            strata: 0.6,
        },
    },
    Recipe {
        name: "rock_slab",
        build: Build::Rock {
            size: [1.5, 4.0],
            squash: 0.35,
            bumps: 0.12,
            sharp: 0.4,
            strata: 0.3,
        },
    },
];

const ICE: [Recipe; 5] = [
    Recipe {
        name: "conifer_snow",
        build: Build::Conifer {
            height: [10.0, 18.0],
            foliage: FoliageCell::Needles,
            whorls: 11,
            ragged: 0.25,
            droop: 0.45,
        },
    },
    Recipe {
        name: "shrub_frost",
        build: Build::Shrub {
            cell: FoliageCell::Needles,
            height: [0.5, 1.0],
            width: 1.0,
        },
    },
    Recipe {
        name: "grass_frozen",
        build: Build::Grass {
            height: [0.25, 0.45],
        },
    },
    Recipe {
        name: "rock_granite",
        build: Build::Rock {
            size: [1.0, 4.0],
            squash: 0.75,
            bumps: 0.22,
            sharp: 0.5,
            strata: 0.0,
        },
    },
    Recipe {
        name: "rock_shard",
        build: Build::Rock {
            size: [0.8, 2.5],
            squash: 1.3,
            bumps: 0.3,
            sharp: 0.85,
            strata: 0.0,
        },
    },
];

const GRASSLAND: [Recipe; 21] = [
    Recipe {
        name: "broadleaf",
        build: Build::Broadleaf {
            height: [9.0, 14.0],
            foliage: FoliageCell::Leaves,
            leafy: true,
        },
    },
    Recipe {
        name: "conifer",
        build: Build::Conifer {
            height: [12.0, 20.0],
            foliage: FoliageCell::Needles,
            whorls: 12,
            ragged: 0.2,
            droop: 0.3,
        },
    },
    Recipe {
        name: "shrub_leafy",
        build: Build::Shrub {
            cell: FoliageCell::Leaves,
            height: [0.8, 1.8],
            width: 1.6,
        },
    },
    Recipe {
        name: "grass_lush",
        build: Build::Grass { height: [0.4, 0.8] },
    },
    // The ground cover (item 11, ADR 0201), after D1's five so theirs keep
    // their names and seeds: a dry grass clump, a fern, a broad-leaved weed
    // and meadow flowers, which the scatter's meadow sorts into patches.
    Recipe {
        name: "grass_dry",
        build: Build::Fan(Fan {
            cell: FoliageCell::DryGrass,
            blades: 10,
            length: 1.1,
            width: 0.5,
            taper: 0.3,
            rise: 1.0,
            droop: 0.26,
            around: std::f32::consts::PI,
            segments: [2, 1, 1],
            foot: 0.08,
            lean: 0.15,
            sway: 1.4,
        }),
    },
    Recipe {
        name: "fern",
        build: Build::Fan(Fan {
            cell: FoliageCell::Frond,
            blades: 6,
            length: 1.2,
            width: 0.5,
            taper: 0.0,
            rise: 0.8,
            droop: 0.4,
            around: std::f32::consts::TAU,
            segments: [4, 2, 1],
            foot: 0.05,
            lean: 0.05,
            sway: 1.4,
        }),
    },
    Recipe {
        name: "weed",
        build: Build::Fan(Fan {
            cell: FoliageCell::Weed,
            blades: 7,
            length: 0.7,
            width: 0.42,
            taper: 0.0,
            rise: 0.55,
            droop: 0.15,
            around: std::f32::consts::TAU,
            segments: [2, 1, 1],
            foot: 0.02,
            lean: 0.0,
            sway: 0.5,
        }),
    },
    Recipe {
        name: "flowers",
        build: Build::Fan(Fan {
            cell: FoliageCell::Bloom,
            blades: 6,
            length: 0.8,
            width: 0.5,
            taper: 0.0,
            rise: 1.15,
            droop: 0.14,
            around: std::f32::consts::PI,
            segments: [2, 1, 1],
            foot: 0.06,
            lean: 0.12,
            sway: 1.2,
        }),
    },
    Recipe {
        name: "rock_mossy",
        build: Build::Rock {
            size: [0.8, 3.0],
            squash: 0.7,
            bumps: 0.2,
            sharp: 0.15,
            strata: 0.0,
        },
    },
    // **The meadow's variety** (round twenty-two, the owner's "a good bit
    // more variety in our grass tufts, bushes and plants"; ADR 0201 section
    // 10), after item 11's so theirs keep their names and seeds: nine
    // ground-cover kinds of their own silhouettes at ankle, knee and waist
    // height (a short dense tuft, tall wispy grass, seed-headed grass, an
    // orange-brown dry clump, bracken, a broad-leaved rosette, a dock, a
    // thistle or teasel, flower spikes), then three bushes, round,
    // spreading and upright. Their sway at the tip grows with their height.
    Recipe {
        name: "grass_short",
        build: Build::Fan(Fan {
            cell: FoliageCell::Grass,
            blades: 12,
            length: 0.5,
            width: 0.16,
            taper: 0.4,
            rise: 0.95,
            droop: 0.24,
            around: std::f32::consts::PI,
            segments: [2, 1, 1],
            foot: 0.1,
            lean: 0.15,
            sway: 0.8,
        }),
    },
    Recipe {
        name: "grass_tall",
        build: Build::Fan(Fan {
            cell: FoliageCell::Wisps,
            blades: 6,
            length: 2.0,
            width: 0.42,
            taper: 0.3,
            rise: 1.08,
            droop: 0.42,
            around: std::f32::consts::PI,
            segments: [4, 2, 1],
            foot: 0.12,
            lean: 0.25,
            sway: 2.6,
        }),
    },
    Recipe {
        name: "grass_seed",
        build: Build::Fan(Fan {
            cell: FoliageCell::Panicle,
            blades: 8,
            length: 1.5,
            width: 0.5,
            taper: 0.0,
            rise: 1.12,
            droop: 0.3,
            around: std::f32::consts::PI,
            segments: [3, 1, 1],
            foot: 0.1,
            lean: 0.2,
            sway: 2.0,
        }),
    },
    Recipe {
        name: "grass_rust",
        build: Build::Fan(Fan {
            cell: FoliageCell::Rust,
            blades: 12,
            length: 0.95,
            width: 0.5,
            taper: 0.25,
            rise: 0.8,
            droop: 0.34,
            around: std::f32::consts::TAU,
            segments: [2, 1, 1],
            foot: 0.1,
            lean: 0.1,
            sway: 1.2,
        }),
    },
    Recipe {
        name: "fern_large",
        build: Build::Fan(Fan {
            cell: FoliageCell::Bracken,
            blades: 6,
            length: 2.0,
            width: 1.1,
            taper: 0.0,
            rise: 0.75,
            droop: 0.5,
            around: std::f32::consts::TAU,
            segments: [4, 2, 1],
            foot: 0.15,
            lean: 0.08,
            sway: 2.2,
        }),
    },
    Recipe {
        name: "rosette",
        build: Build::Fan(Fan {
            cell: FoliageCell::Weed,
            blades: 8,
            length: 0.55,
            width: 0.36,
            taper: 0.0,
            rise: 0.22,
            droop: 0.06,
            around: std::f32::consts::TAU,
            segments: [2, 1, 1],
            foot: 0.02,
            lean: 0.0,
            sway: 0.4,
        }),
    },
    Recipe {
        name: "dock",
        build: Build::Fan(Fan {
            cell: FoliageCell::Dock,
            blades: 6,
            length: 1.2,
            width: 0.36,
            taper: 0.0,
            rise: 0.9,
            droop: 0.4,
            around: std::f32::consts::TAU,
            segments: [4, 2, 1],
            foot: 0.05,
            lean: 0.1,
            sway: 1.2,
        }),
    },
    Recipe {
        name: "thistle",
        build: Build::Fan(Fan {
            cell: FoliageCell::Thistle,
            blades: 5,
            length: 1.6,
            width: 0.7,
            taper: 0.0,
            rise: 1.25,
            droop: 0.1,
            around: std::f32::consts::PI,
            segments: [4, 2, 1],
            foot: 0.08,
            lean: 0.12,
            sway: 1.0,
        }),
    },
    Recipe {
        name: "flowers_spike",
        build: Build::Fan(Fan {
            cell: FoliageCell::Spike,
            blades: 6,
            length: 1.3,
            width: 0.5,
            taper: 0.0,
            rise: 1.2,
            droop: 0.12,
            around: std::f32::consts::PI,
            segments: [2, 1, 1],
            foot: 0.1,
            lean: 0.15,
            sway: 1.4,
        }),
    },
    Recipe {
        name: "bush_round",
        build: Build::Bush {
            cell: FoliageCell::Leafmass,
            height: [1.8, 3.0],
            width: 1.1,
            card: 0.42,
        },
    },
    Recipe {
        name: "bush_spread",
        build: Build::Bush {
            cell: FoliageCell::Leafmass,
            height: [1.2, 2.0],
            width: 2.6,
            card: 0.5,
        },
    },
    Recipe {
        name: "bush_upright",
        build: Build::Bush {
            cell: FoliageCell::Leafmass,
            height: [3.0, 4.4],
            width: 0.5,
            card: 0.28,
        },
    },
];

const ROCK: [Recipe; 5] = [
    Recipe {
        name: "conifer_windswept",
        build: Build::Conifer {
            height: [6.0, 11.0],
            foliage: FoliageCell::Needles,
            whorls: 8,
            ragged: 0.6,
            droop: 0.15,
        },
    },
    Recipe {
        name: "shrub_scrub",
        build: Build::Shrub {
            cell: FoliageCell::Twigs,
            height: [0.5, 1.1],
            width: 1.1,
        },
    },
    Recipe {
        name: "grass_sparse",
        build: Build::Grass {
            height: [0.25, 0.5],
        },
    },
    Recipe {
        name: "rock_boulder",
        build: Build::Rock {
            size: [1.2, 5.0],
            squash: 0.75,
            bumps: 0.22,
            sharp: 0.45,
            strata: 0.25,
        },
    },
    Recipe {
        name: "rock_scree",
        build: Build::Rock {
            size: [0.3, 0.9],
            squash: 0.6,
            bumps: 0.3,
            sharp: 0.7,
            strata: 0.0,
        },
    },
];

const BURNT_FOREST: [Recipe; 5] = [
    Recipe {
        name: "snag_burnt",
        build: Build::Snag {
            height: [6.0, 12.0],
            twig_cards: false,
        },
    },
    Recipe {
        name: "shrub_burnt",
        build: Build::Shrub {
            cell: FoliageCell::Twigs,
            height: [0.4, 0.9],
            width: 0.9,
        },
    },
    Recipe {
        name: "grass_ash",
        build: Build::Grass { height: [0.2, 0.4] },
    },
    // The rock set's boulder and scree (the lore read: the valley's
    // mountain walls, no volcanic geology). The boulder at D1's basalt's
    // sizes, which every seed keeps within a rock's reach.
    Recipe {
        name: "rock_boulder",
        build: Build::Rock {
            size: [1.0, 4.0],
            squash: 0.75,
            bumps: 0.22,
            sharp: 0.45,
            strata: 0.25,
        },
    },
    Recipe {
        name: "rock_scree",
        build: Build::Rock {
            size: [0.3, 0.9],
            squash: 0.6,
            bumps: 0.3,
            sharp: 0.7,
            strata: 0.0,
        },
    },
];

/// **The rock biome's set pieces**: an outcrop of three or four dipping
/// beds, 6 to 15 m along its scarp, each bed standing back from the one
/// below so the scarp steps up in ledges (the owner's "bigger outcrops",
/// 2026-11-13; generator version 5, before it one tilted boulder 2.6 to
/// 4 m). The scree fanned below its scarp is the biome's own `rock_scree`,
/// laid by the scatter.
const ROCK_PIECES: [Recipe; 1] = [Recipe {
    name: "rock_outcrop",
    build: Build::Beds(Beds {
        length: [6.0, 15.0],
        breadth: [0.55, 0.8],
        beds: [3, 4],
        thick: [0.18, 0.3],
        ledge: [0.12, 0.25],
        tilt: [0.2, 0.42],
    }),
}];

/// **The training maps' take R** ([`crate::training`]): the desert's dead
/// snag, its dry brush (laid as an ordinary shrub, not a set piece) and its
/// dry tuft, with the rock biome's boulder and scree. Grown on the rock
/// biome's maps ([`training_set`]).
const TRAINING_R: [Recipe; 5] = [DESERT[0], DESERT_PIECES[0], DESERT[2], ROCK[3], ROCK[4]];

/// **The training set** (take R, [`crate::training`]): the rock biome's
/// set, its bark and stone and its seeds' name (`rock`, so its boulders,
/// scree and outcrops are the rock library's own to the byte), with
/// [`TRAINING_R`]'s kinds and the rock biome's outcrop, and its grass drawn
/// in the biome's dry grass's colours, so the tufts are dry.
#[must_use]
pub fn training_set() -> Set {
    let rock = set(Biome::Rock);
    Set {
        foliage: FoliageLook {
            grass: rock.foliage.dry,
            ..rock.foliage
        },
        recipes: &TRAINING_R,
        pieces: &ROCK_PIECES,
        ..rock
    }
}

/// Every prop of a set in `form`, in recipe and variant order, each grown
/// from its set's biome's seed ([`biome_props_form`] for a biome's own set).
#[must_use]
pub fn set_props_form(library_seed: u64, set: &Set, form: Form) -> Vec<Prop> {
    let mut out = Vec::new();
    for recipe in set.recipes.iter().chain(set.pieces) {
        for variant in 0..set.variants {
            out.push(build_form(library_seed, set.biome, recipe, variant, form));
        }
    }
    out
}

/// **The burnt forest's set pieces**: fallen logs and burnt stumps.
const BURNT_FOREST_PIECES: [Recipe; 2] = [
    Recipe {
        name: "log_fallen",
        build: Build::Log(Log {
            length: [5.0, 8.0],
            radius: [0.25, 0.42],
            stubs: 3,
        }),
    },
    Recipe {
        name: "stump_burnt",
        build: Build::Stump(Stump {
            height: [0.8, 2.2],
            radius: [0.28, 0.5],
            roots: 3,
        }),
    },
];

/// **The ice's set pieces**: frosted ice shards, tall faceted spikes
/// leaning out of the snow (the scatter's tone frosts them): a cluster of
/// three to six from one root, leaning together (the owner's "shard
/// clusters", 2026-11-13; generator version 5), and the lone shard, now a
/// few strays round a cluster.
const ICE_PIECES: [Recipe; 2] = [
    Recipe {
        name: "ice_shard",
        build: Build::Outcrop {
            size: [0.35, 0.7],
            squash: 3.4,
            bumps: 0.1,
            sharp: 0.9,
            strata: 0.0,
            tilt: [0.08, 0.5],
            finest: 2,
        },
    },
    Recipe {
        name: "ice_cluster",
        build: Build::Shards(Shards {
            count: [3, 6],
            height: [3.8, 6.5],
            width: [0.09, 0.14],
            splay: [0.12, 0.4],
            lean: [0.15, 0.35],
            spread: 1.0,
        }),
    },
];

/// **The desert's set pieces**: brush, bleached bones and the tumbleweed
/// the client rolls.
const DESERT_PIECES: [Recipe; 3] = [
    Recipe {
        name: "brush_desert",
        build: Build::Brush(Fan {
            cell: FoliageCell::Twigs,
            blades: 10,
            length: 1.4,
            width: 0.9,
            taper: 0.0,
            rise: 1.0,
            droop: 0.25,
            around: std::f32::consts::TAU,
            segments: [3, 1, 1],
            foot: 0.12,
            lean: 0.0,
            sway: 1.0,
        }),
    },
    Recipe {
        name: "bones_ribcage",
        // Half the size of generator version 6's (3.6 to 5.6 m, ribs
        // curving 1.2 to 1.7 m): the owner, round twenty-four.
        build: Build::Bones(Bones {
            length: [1.8, 2.8],
            ribs: [0.6, 0.85],
            pairs: 6,
        }),
    },
    Recipe {
        name: "tumbleweed",
        build: Build::Tumbleweed(Tumbleweed { radius: [0.4, 0.6] }),
    },
];

/// Build one prop, in the legacy form.
#[must_use]
pub fn build(library_seed: u64, biome: Biome, recipe: &Recipe, variant: u32) -> Prop {
    build_form(library_seed, biome, recipe, variant, Form::Legacy)
}

/// Build one prop in `form` ([`Form`]). The seed does not hear the form:
/// both forms grow the same skeleton, shape and stream.
#[must_use]
pub fn build_form(
    library_seed: u64,
    biome: Biome,
    recipe: &Recipe,
    variant: u32,
    form: Form,
) -> Prop {
    let prop_seed = seed(
        &[biome.name(), recipe.name],
        &[library_seed, SEED_VERSION, u64::from(variant)],
    );
    let mut rng = Rng::new(prop_seed);
    let kind = recipe.kind();
    let budget = kind.budget_in(form);
    let levels: Vec<Vec<Part>> = match recipe.build {
        Build::Broadleaf {
            height,
            foliage,
            leafy,
        } => {
            let h = rng.range(height[0], height[1]);
            colonised(h, Crown::BROADLEAF, foliage, leafy, &budget, &mut rng, form)
        }
        Build::Street {
            height,
            width,
            tall,
            centre,
            trunk,
        } => {
            let h = rng.range(height[0], height[1]);
            let crown = Crown {
                width,
                tall,
                centre,
                trunk,
            };
            colonised(h, crown, FoliageCell::Leaves, true, &budget, &mut rng, form)
        }
        Build::Conifer {
            height,
            foliage,
            whorls,
            ragged,
            droop,
        } => {
            let h = rng.range(height[0], height[1]);
            let p = Whorls {
                height: h,
                crown_base: rng.range(0.12, 0.25),
                whorls,
                per_whorl: 5,
                reach: h * rng.range(0.22, 0.3),
                droop,
                foot_radius: h * 0.022,
                pipe: 2.0,
                ragged,
            };
            let skeleton = tree::whorls(&p, &mut rng.fork(1));
            let f = Foliage {
                cell: foliage,
                style: CardStyle::AlongBranch,
                site_radius: p.foot_radius * 0.35,
                size: h * 0.09,
                per_site: 1,
            };
            tree_levels(
                &skeleton,
                &f,
                &budget,
                p.foot_radius,
                &mut rng,
                form,
                Wood::Thinned,
            )
        }
        Build::Snag { height, twig_cards } => {
            let h = rng.range(height[0], height[1]);
            let crown_w = h * rng.range(0.25, 0.35);
            let p = Colonise {
                trunk: h * rng.range(0.3, 0.5),
                crown: Envelope::Ellipsoid {
                    centre: [0.0, h * 0.68, 0.0],
                    radii: [crown_w, h * 0.3, crown_w],
                },
                attractors: 70,
                influence: h * 0.3,
                kill: h * 0.08,
                step: h * 0.05,
                tropism: [0.0, 0.4, 0.0],
                wobble: 0.45,
                foot_radius: h * 0.03,
                pipe: 2.6,
                iterations: 60,
            };
            let skeleton = tree::colonise(&p, &mut rng.fork(1));
            let f = Foliage {
                cell: FoliageCell::Twigs,
                style: CardStyle::Cluster,
                site_radius: p.foot_radius * 0.15,
                size: h * 0.1,
                per_site: if twig_cards { 1 } else { 0 },
            };
            tree_levels(
                &skeleton,
                &f,
                &budget,
                p.foot_radius,
                &mut rng,
                form,
                form.snag_wood(),
            )
        }
        Build::Shrub {
            cell,
            height,
            width,
        } => {
            let h = rng.range(height[0], height[1]);
            let p = Shrub {
                cell,
                radius: width * 0.5 * rng.range(0.8, 1.2),
                height: h,
                card: h * 0.55,
                cards: 56,
                stems: 4,
            };
            shrub_levels(&p, &budget, &rng.fork(1), form)
        }
        Build::Bush {
            cell,
            height,
            width,
            card,
        } => {
            let h = rng.range(height[0], height[1]);
            let p = Shrub {
                cell,
                radius: h * width * 0.5 * rng.range(0.85, 1.15),
                height: h,
                card: h * card * rng.range(0.9, 1.1),
                cards: 56,
                stems: 4,
            };
            shrub_levels(&p, &budget, &rng.fork(1), form)
        }
        Build::Grass { height } => {
            // Its blades fanned out from the foot (version 8, the owner:
            // "our grass tufts need to fan out a lot more (they've very
            // vertical currently)"): a tip leaning out by 0.7 to 1.1 of the
            // tuft's height, so the clump is wider than it is tall, and as
            // low as keeps it within its kind's reach (the scatter's 0.4 m,
            // so no copy is placed otherwise): its lean times its height
            // at most [`TUFT_LEAN_REACH`].
            let drawn = rng.range(height[0], height[1]);
            let width = rng.range(0.25, 0.4);
            let spread = rng.range(0.7, 1.1);
            let p = Tuft {
                height: drawn.min(TUFT_LEAN_REACH / spread),
                width,
                spread,
            };
            let base = rng.fork(1);
            let meshes: Vec<_> = match form {
                // Cards and the pieces each bends in, per level.
                Form::Legacy => [(6, 2), (3, 1), (2, 1)]
                    .iter()
                    .map(|&(c, s)| cards::tuft(&p, c, s, &mut base.clone()))
                    .collect(),
                _ => cards::nested_tuft(&p, &mut base.clone()),
            };
            meshes
                .into_iter()
                .map(|mesh| {
                    vec![Part {
                        material: Material::Foliage,
                        mesh,
                    }]
                })
                .collect()
        }
        Build::Rock {
            size,
            squash,
            bumps,
            sharp,
            strata,
        } => {
            let s = rng.range(size[0], size[1]);
            let shape = Shape {
                size: [s, s * squash, s * rng.range(0.7, 1.0)],
                bumps,
                frequency: rng.range(1.2, 2.0),
                sharp,
                strata,
                flat: rng.range(0.15, 0.35),
                sunk: s * 0.05,
                tile: 1.5,
                facets: 3 + (sharp * 12.0) as u32,
                boxy: 0.0,
            };
            let shape_seed = rng.next_u64();
            let finest = if kind == Kind::Stone { 2 } else { 3 };
            (0..LEVELS)
                .map(|l| {
                    let level = finest - l as u32;
                    let mut mesh = rock::rock(&shape, shape_seed, level);
                    if form.nested() && l + 1 < LEVELS {
                        mesh.morph = Some(rock::rock_morph(&shape, shape_seed, level));
                    }
                    vec![Part {
                        material: Material::Rock,
                        mesh,
                    }]
                })
                .collect()
        }
        // Solid, on the package's one opaque map (its rock slot).
        Build::Rosette(p) => succulent::rosette(&p, &budget, form.nested(), &mut rng)
            .into_iter()
            .map(|mesh| {
                vec![Part {
                    material: Material::Rock,
                    mesh,
                }]
            })
            .collect(),
        Build::Barrel(p) => succulent::barrel(&p, &budget, form.nested(), &mut rng)
            .into_iter()
            .map(|mesh| {
                vec![Part {
                    material: Material::Rock,
                    mesh,
                }]
            })
            .collect(),
        // Nested in every form: the legacy form, which has no morphs, only
        // drops their targets.
        Build::Outcrop {
            size,
            squash,
            bumps,
            sharp,
            strata,
            tilt,
            finest,
        } => {
            let s = rng.range(size[0], size[1]);
            let shape = Shape {
                size: [s, s * squash, s * rng.range(0.7, 1.0)],
                bumps,
                frequency: rng.range(1.2, 2.0),
                sharp,
                strata,
                flat: rng.range(0.15, 0.35),
                sunk: s * 0.05,
                tile: 1.5,
                facets: 3 + (sharp * 12.0) as u32,
                boxy: 0.0,
            };
            let shape_seed = rng.next_u64();
            let (sin, cos) = rng.range(tilt[0], tilt[1]).sin_cos();
            // Turned about z, its +x side up, and lowered by as much as
            // that side's foot rose.
            let drop = shape.size[0] * (1.0 + bumps) * sin;
            let turn = |v: [f32; 3], lower: f32| {
                [
                    v[0] * cos - v[1] * sin,
                    v[0] * sin + v[1] * cos - lower,
                    v[2],
                ]
            };
            (0..LEVELS)
                .map(|l| {
                    let level = finest - l as u32;
                    let mut mesh = rock::rock(&shape, shape_seed, level);
                    if form.nested() && l + 1 < LEVELS {
                        mesh.morph = Some(rock::rock_morph(&shape, shape_seed, level));
                    }
                    for p in &mut mesh.positions {
                        *p = turn(*p, drop);
                    }
                    for n in &mut mesh.normals {
                        *n = turn(*n, 0.0);
                    }
                    if let Some(m) = &mut mesh.morph {
                        for p in &mut m.positions {
                            *p = turn(*p, drop);
                        }
                        for n in &mut m.normals {
                            *n = turn(*n, 0.0);
                        }
                    }
                    vec![Part {
                        material: Material::Rock,
                        mesh,
                    }]
                })
                .collect()
        }
        Build::Beds(p) => solid(pieces::beds(&p, &mut rng.fork(1)), Material::Rock, form),
        Build::Shards(p) => solid(pieces::shards(&p, &mut rng.fork(1)), Material::Rock, form),
        Build::Log(p) => solid(pieces::log(&p, &mut rng.fork(1)), Material::Bark, form),
        Build::Stump(p) => solid(pieces::stump(&p, &mut rng.fork(1)), Material::Bark, form),
        Build::Bones(p) => solid(pieces::bones(&p, &mut rng.fork(1)), Material::Bark, form),
        Build::Tumbleweed(p) => solid(
            pieces::tumbleweed(&p, &mut rng.fork(1)),
            Material::Foliage,
            form,
        ),
        Build::Brush(p) => {
            let p = Fan {
                length: p.length * rng.range(0.85, 1.15),
                ..p
            };
            solid(
                cards::nested_fan(&p, &mut rng.fork(1)),
                Material::Foliage,
                form,
            )
        }
        Build::Fan(p) => {
            let p = Fan {
                length: p.length * rng.range(0.85, 1.15),
                ..p
            };
            let p = varied(&p, &mut rng);
            cards::nested_fan(&p, &mut rng.fork(1))
                .into_iter()
                .map(|mut mesh| {
                    if !form.nested() {
                        mesh.morph = None;
                    }
                    vec![Part {
                        material: Material::Foliage,
                        mesh,
                    }]
                })
                .collect()
        }
    };
    Prop {
        name: format!("{}_{variant}", recipe.name),
        recipe: recipe.name,
        kind,
        variant,
        seed: prop_seed,
        levels,
    }
}

/// A shrub's or a bush's levels ([`cards::shrub`]): as many cards at each
/// level as its budget holds (level 0's with its stems), each level drawn
/// from a clone of `base`, with their morphs in a nested form.
fn shrub_levels(p: &Shrub, budget: &[u32; LEVELS], base: &Rng, form: Form) -> Vec<Vec<Part>> {
    let stems = cards::stem_triangles(p);
    let counts = [
        ((budget[0] - stems) / 2).min(p.cards),
        budget[1] / 2,
        budget[2] / 2,
    ];
    let meshes: Vec<_> = (0..LEVELS)
        .map(|l| cards::shrub(p, counts[l], l == 0, &mut base.clone()))
        .collect();
    let meshes = match form {
        Form::Legacy => meshes,
        _ => cards::shrub_morphs(p, &counts, meshes, &mut base.clone()),
    };
    meshes
        .into_iter()
        .map(|mesh| {
            vec![Part {
                material: Material::Foliage,
                mesh,
            }]
        })
        .collect()
}

/// **A meadow fan's variant** (ADR 0201 section 10): its own length,
/// width, rise, droop and lean within [`cards::FAN_VARIETY`] of its
/// recipe's, and one card in four fewer or as many (each level keeps its
/// subset), so the three variants of a kind differ in proportion, lean and
/// blade count.
fn varied(p: &Fan, rng: &mut Rng) -> Fan {
    let [length, width, rise, droop, lean] = cards::FAN_VARIETY;
    let blades = p.blades - rng.below((p.blades / 4).max(1) as u32 + 1) as usize;
    Fan {
        blades: blades.max(2),
        length: p.length * rng.range(1.0 / length, length),
        width: p.width * rng.range(1.0 / width, width),
        rise: p.rise + rng.signed() * rise,
        droop: p.droop * rng.range(1.0 / droop, droop),
        lean: p.lean * rng.range(0.3, lean),
        ..*p
    }
}

/// A nested generator's levels as one part each in `material`: the legacy
/// form only drops their morphs.
fn solid(meshes: Vec<Mesh>, material: Material, form: Form) -> Vec<Vec<Part>> {
    meshes
        .into_iter()
        .map(|mut mesh| {
            if !form.nested() {
                mesh.morph = None;
            }
            vec![Part { material, mesh }]
        })
        .collect()
}

/// A tree's three levels within `budget`: the wood thinned by radius until
/// it leaves room, then as many cards as the rest allows.
/// **A colonised broadleaf's crown**, each a share of its height: its
/// half-width (a range), half-height, centre's height and clear trunk (a
/// range).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Crown {
    width: [f32; 2],
    tall: f32,
    centre: f32,
    trunk: [f32; 2],
}

impl Crown {
    /// The biomes' broadleaf's, as it always grew.
    const BROADLEAF: Crown = Crown {
        width: [0.32, 0.42],
        tall: 0.36,
        centre: 0.62,
        trunk: [0.25, 0.35],
    };
}

/// **A colonised broadleaf `h` tall, its levels**: the stream read in the
/// order the biomes' broadleaf always read it (its crown's width, its
/// trunk, its crown's depth), so their libraries stay as they were.
fn colonised(
    h: f32,
    crown: Crown,
    foliage: FoliageCell,
    leafy: bool,
    budget: &[u32; LEVELS],
    rng: &mut Rng,
    form: Form,
) -> Vec<Vec<Part>> {
    let crown_w = h * rng.range(crown.width[0], crown.width[1]);
    let p = Colonise {
        trunk: h * rng.range(crown.trunk[0], crown.trunk[1]),
        crown: Envelope::Ellipsoid {
            centre: [0.0, h * crown.centre, 0.0],
            radii: [crown_w, h * crown.tall, crown_w * rng.range(0.85, 1.0)],
        },
        attractors: 360,
        influence: h * 0.16,
        kill: h * 0.05,
        step: h * 0.035,
        tropism: [0.0, 0.25, 0.0],
        wobble: 0.15,
        foot_radius: h * 0.025,
        pipe: 2.3,
        iterations: 120,
    };
    let skeleton = tree::colonise(&p, &mut rng.fork(1));
    let f = Foliage {
        cell: foliage,
        style: CardStyle::Cluster,
        site_radius: p.foot_radius * 0.2,
        size: h * 0.12,
        per_site: if leafy { 2 } else { 1 },
    };
    tree_levels(
        &skeleton,
        &f,
        budget,
        p.foot_radius,
        rng,
        form,
        Wood::Thinned,
    )
}

/// **The city's street trees** (the city uplift; the owner, 2026-10-28: "do
/// away with the low poly tree and add a few more variants of the nice
/// detail trees for the city area"): round, narrow and spreading crowns at
/// street size, a clear trunk under each for a planter, on the grassland's
/// maps ([`crate::package::build_city`]); [`CITY_VARIANTS`] of each.
pub const CITY_TREES: [Recipe; 6] = [
    Recipe {
        name: "street_round",
        build: Build::Street {
            height: [6.5, 9.0],
            width: [0.36, 0.44],
            tall: 0.32,
            centre: 0.64,
            trunk: [0.32, 0.4],
        },
    },
    Recipe {
        name: "street_narrow",
        build: Build::Street {
            height: [7.5, 10.5],
            width: [0.2, 0.26],
            tall: 0.4,
            centre: 0.6,
            trunk: [0.25, 0.3],
        },
    },
    Recipe {
        name: "street_spread",
        build: Build::Street {
            height: [7.0, 9.5],
            width: [0.5, 0.6],
            tall: 0.27,
            centre: 0.68,
            trunk: [0.36, 0.44],
        },
    },
    // The owner, 2026-10-28: "a bit more variety in design, size and colour
    // of the city trees". A columnar tree (a hornbeam or poplar cultivar), a
    // young tree not long planted, and a low wide umbrella crown.
    Recipe {
        name: "street_columnar",
        build: Build::Street {
            height: [9.0, 12.0],
            width: [0.13, 0.17],
            tall: 0.42,
            centre: 0.55,
            trunk: [0.14, 0.2],
        },
    },
    Recipe {
        name: "street_young",
        build: Build::Street {
            height: [4.5, 6.0],
            width: [0.28, 0.36],
            tall: 0.28,
            centre: 0.68,
            trunk: [0.38, 0.46],
        },
    },
    Recipe {
        name: "street_umbrella",
        build: Build::Street {
            height: [6.0, 8.0],
            width: [0.62, 0.74],
            tall: 0.2,
            centre: 0.75,
            trunk: [0.48, 0.56],
        },
    },
];

/// The variants of each of [`CITY_TREES`].
pub const CITY_VARIANTS: u32 = 3;

/// **The city's street trees, built** in `form`, under the grassland's
/// name for their seeds.
#[must_use]
pub fn city_trees_form(library_seed: u64, form: Form) -> Vec<Prop> {
    CITY_TREES
        .iter()
        .flat_map(|recipe| {
            (0..CITY_VARIANTS)
                .map(move |v| build_form(library_seed, Biome::Grassland, recipe, v, form))
        })
        .collect()
}

/// **The desert city's succulents** (ADR 0180 as amended, round thirteen;
/// the owner, 2026-11-09: "perhaps even some succulent type plants in the
/// planters as well?"), for the planters the hot planting gives no tree: a
/// blue-grey agave of 14 to 18 broad, stiff leaves; a sage aloe of 18 to 24
/// narrower ones that bow and redden at their tips; a golden barrel of 16
/// to 22 ribs; and a taller, red-spined barrel (a ferocactus) of 14 to 18.
/// Sized for the tree planter's 1.42 m of soil: a rosette alone spreads
/// 1.0 to 1.4 m across, and the planting scales one down beside barrels.
/// [`CITY_VARIANTS`] of each, on their own map ([`crate::package::build_succulents`]).
pub const CITY_SUCCULENTS: [Recipe; 4] = [
    Recipe {
        name: "succulent_agave",
        build: Build::Rosette(Rosette {
            leaves: [14, 18],
            spread: [0.55, 0.68],
            rise: [0.3, 0.45],
            bend: [-0.12, 0.1],
            width: 0.19,
            thick: 0.55,
            sway: 0.04,
            skin: Skin::Agave,
        }),
    },
    Recipe {
        name: "succulent_aloe",
        build: Build::Rosette(Rosette {
            leaves: [18, 24],
            spread: [0.5, 0.64],
            rise: [0.3, 0.42],
            bend: [0.35, 0.6],
            width: 0.12,
            thick: 0.6,
            sway: 0.1,
            skin: Skin::Aloe,
        }),
    },
    Recipe {
        name: "succulent_barrel",
        build: Build::Barrel(Barrel {
            ribs: [16, 22],
            radius: [0.17, 0.26],
            aspect: [1.3, 1.9],
            depth: 0.14,
            skin: Skin::Golden,
        }),
    },
    Recipe {
        name: "succulent_ferocactus",
        build: Build::Barrel(Barrel {
            ribs: [14, 18],
            radius: [0.14, 0.2],
            aspect: [2.0, 2.9],
            depth: 0.18,
            skin: Skin::Red,
        }),
    },
];

/// **The desert city's succulents, built** in `form`, under the desert's
/// name for their seeds.
#[must_use]
pub fn city_succulents_form(library_seed: u64, form: Form) -> Vec<Prop> {
    CITY_SUCCULENTS
        .iter()
        .flat_map(|recipe| {
            (0..CITY_VARIANTS)
                .map(move |v| build_form(library_seed, Biome::Desert, recipe, v, form))
        })
        .collect()
}

fn tree_levels(
    skeleton: &tree::Skeleton,
    foliage: &Foliage,
    budget: &[u32; LEVELS],
    foot: f32,
    rng: &mut Rng,
    form: Form,
    wood: Wood,
) -> Vec<Vec<Part>> {
    if form.nested() {
        return nested_tree_levels(skeleton, foliage, budget, foot, rng, wood);
    }
    let leaf_rng = rng.fork(2);
    let mut levels = Vec::with_capacity(LEVELS);
    let tile = foot * std::f32::consts::TAU * 1.5;
    for (l, &max) in budget.iter().enumerate() {
        // Coarser levels take fewer sides and fewer rings; every level keeps
        // the thickest branches its share of the budget allows, thinning
        // from the twigs up.
        let (sides, stride, wood_share) = match l {
            0 => (8, 1, 0.55),
            1 => (5, 1, 0.5),
            _ => (3, 2, 0.45),
        };
        let mut min_radius = foot * 0.03;
        let has_cards = foliage.per_site > 0;
        let wood_cap = if has_cards {
            (max as f32 * wood_share) as usize
        } else {
            max as usize
        };
        let mut wood = tree::wood(
            skeleton,
            &Detail {
                min_radius,
                sides,
                stride,
            },
            tile,
        );
        while wood.triangles() > wood_cap && min_radius < foot {
            min_radius *= 1.15;
            wood = tree::wood(
                skeleton,
                &Detail {
                    min_radius,
                    sides,
                    stride,
                },
                tile,
            );
        }
        let mut parts = vec![Part {
            material: Material::Bark,
            mesh: wood,
        }];
        if has_cards {
            let room = max.saturating_sub(parts[0].mesh.triangles() as u32) / 2;
            let mesh = tree::cards(skeleton, foliage, room, &mut leaf_rng.clone());
            if !mesh.is_empty() {
                parts.push(Part {
                    material: Material::Foliage,
                    mesh,
                });
            }
        }
        levels.push(parts);
    }
    levels
}

/// **A tree's levels, nested** (N10): each level's wood exactly as the
/// legacy form thins it, and its foliage [`tree::nested_cards`]'s, each
/// level but the last carrying its morph onto the next.
///
/// Under [`Wood::Kept`] (N21) the coarser levels skin every branch level 0
/// skins, at [`KEPT_SNAG_DETAIL`], and keep every one of level 0's cards;
/// under [`Wood::Full`] every level is level 0, its morph leaving every
/// vertex where it is.
fn nested_tree_levels(
    skeleton: &tree::Skeleton,
    foliage: &Foliage,
    budget: &[u32; LEVELS],
    foot: f32,
    rng: &mut Rng,
    kept: Wood,
) -> Vec<Vec<Part>> {
    let leaf_rng = rng.fork(2);
    let tile = foot * std::f32::consts::TAU * 1.5;
    let has_cards = foliage.per_site > 0;
    let mut woods = Vec::with_capacity(LEVELS);
    let mut rooms = Vec::with_capacity(LEVELS);
    let mut finest_radius = foot * 0.03;
    for (l, &max) in budget.iter().enumerate() {
        let (sides, stride, wood_share) = match (kept, l) {
            (_, 0) | (Wood::Full, _) => (8, 1, 0.55),
            (Wood::Thinned, 1) => (5, 1, 0.5),
            (Wood::Thinned, _) => (3, 2, 0.45),
            (Wood::Kept, _) => {
                let (sides, stride) = KEPT_SNAG_DETAIL[l - 1];
                (sides, stride, 0.0)
            }
        };
        let detail = |min_radius| Detail {
            min_radius,
            sides,
            stride,
        };
        if l > 0 && kept != Wood::Thinned {
            // Level 0's branches, and its cards.
            woods.push(tree::wood_tubes(skeleton, &detail(finest_radius), tile));
            rooms.push(rooms[0]);
            continue;
        }
        let mut min_radius = foot * 0.03;
        let wood_cap = if has_cards {
            (max as f32 * wood_share) as usize
        } else {
            max as usize
        };
        let mut wood = tree::wood_tubes(skeleton, &detail(min_radius), tile);
        while wood.0.triangles() > wood_cap && min_radius < foot {
            min_radius *= 1.15;
            wood = tree::wood_tubes(skeleton, &detail(min_radius), tile);
        }
        if l == 0 {
            finest_radius = min_radius;
        }
        rooms.push(max.saturating_sub(wood.0.triangles() as u32) / 2);
        woods.push(wood);
    }
    let mut leaves = if has_cards {
        tree::nested_cards(skeleton, foliage, &rooms, &mut leaf_rng.clone())
    } else {
        vec![crate::mesh::Mesh::default(); LEVELS]
    };
    let mut levels = Vec::with_capacity(LEVELS);
    for l in 0..LEVELS {
        let (mut wood, tubes) = woods[l].clone();
        if l + 1 < LEVELS {
            wood.morph = Some(if kept == Wood::Full {
                crate::mesh::Morph::identity(&wood)
            } else {
                tree::wood_morph(skeleton, &wood, &tubes, &woods[l + 1].1)
            });
        }
        let mut parts = vec![Part {
            material: Material::Bark,
            mesh: wood,
        }];
        let mesh = std::mem::take(&mut leaves[l]);
        if !mesh.is_empty() {
            parts.push(Part {
                material: Material::Foliage,
                mesh,
            });
        }
        levels.push(parts);
    }
    levels
}

/// Every prop of a biome, in recipe and variant order.
#[must_use]
pub fn biome_props(library_seed: u64, biome: Biome) -> Vec<Prop> {
    biome_props_form(library_seed, biome, Form::Legacy)
}

/// Every prop of a biome in `form`, in recipe and variant order.
#[must_use]
pub fn biome_props_form(library_seed: u64, biome: Biome, form: Form) -> Vec<Prop> {
    set_props_form(library_seed, &set(biome), form)
}
