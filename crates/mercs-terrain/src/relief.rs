//! The relief: `height(x, z) = amplitude × mask(x, z) × noise(x, z)`.

use crate::classes::{ClassTable, GroundClass};
use crate::cliffs::CliffField;
use crate::features::{Features, PlayFeatures};
use crate::hash;
use crate::mask::{Mask, MaskInputs, MaskRules};
use crate::noise::{self, FADE_SLOPE_MAX};
use crate::region;
use crate::rivers::RiverField;

/// The rule's version. It feeds the seed, so changing anything that moves a
/// height (the octaves, the hash, the mask's rules, the cap) means a new
/// version, and a replay recorded under the old one keeps its ground.
///
/// **How a strength past the cap is shaped is the [`Recipe`]'s, not this**
/// (N09): the seed and the noise are unchanged, so the dressing's scatter,
/// which mixes this version into its own seed, and every strength under
/// the cap keep their ground.
pub const RULE_VERSION: u32 = 1;

/// **How the strength becomes a shape** (N09, ADR 0048): what a strength
/// past the slope cap does.
///
/// The two recipes are the same function, to the bit, wherever the asked
/// amplitude is within the cap ([`amplitude_limit`], 19.3 m under
/// [`MaskRules::V1`]); they differ only past it. A recording names the
/// recipe its ground was built by, so a replay keeps its ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Recipe {
    /// G2's: the amplitude held to the cap, so every strength past it
    /// (3.2 to 6.4 by class) draws the same ground.
    V1,
    /// **Past the cap, broader forms** (N09): the amplitude asked for is
    /// given, and the octaves' wavelengths and the masks' falloff are
    /// multiplied by the breadth `asked / cap`, so the hills grow as wide
    /// as they grow tall and the proven slope bound stays at the cap's 30°.
    /// The clearances are unchanged: what is flat stays flat. The breadth
    /// stops at [`BREADTH_CEILING`].
    V2,
    /// **Regions: plains, rolling ground and hills** (N16): a low-frequency
    /// field ([`crate::region`]) varies the ground's character across a map.
    /// The rolling ground is recipe 2's broad forms; the plains are the same
    /// forms at [`PLAINS_SHARE`] of their height; the hills add a second,
    /// narrower field of [`HILLS_SHARE`] of the height whose breadth is held
    /// to a **measured** slope ([`HILL_SLOPE_TAN`]) rather than the proven
    /// bound. Every octave's lattice is turned ([`noise::TURNS`]), and the
    /// masks meet in a smooth minimum ([`Mask::smoothed`]). The masks'
    /// shapes and clearances are recipe 2's. A different function from the
    /// first two at every strength, the starting 1 included.
    V3,
    /// **A fixed rise, and none where the census holds none** (T5, the
    /// owner's terrain census decisions 3 and 4, 2026-10-13): recipe 3's
    /// ground, with two changes.
    ///
    /// - **The masks' rise keeps one width at every strength**,
    ///   [`FIXED_RISE`], where recipe 3 widens it with the breadth (100 m at
    ///   strength 1, 414 m at 20, 622 m at 30 on a 4 m class), so the held-flat
    ///   play area and its rise stay the same size and only the land beyond
    ///   them grows. The broad forms, the hills, the regions, the turned
    ///   octaves and the rounded creases are recipe 3's.
    /// - **No relief at all on the scenes [`held_flat`] names**: the Solaris
    ///   arenas and the space stations.
    V4,
    /// **Ridges, troughs and hills inside the play area** (wave 5, R8; the
    /// owner's T3 and Q1 of 2026-10-16): recipe 4's ground, to the bit, with
    /// [`crate::features`]' field added on top everywhere, held flat only
    /// within a small clearing round what the mission placed and rising from
    /// it no faster than the envelope's 25°, its own faces measured to the
    /// 30° cap. Its shapes take the levers of [`crate::features::Features`],
    /// which a recording carries.
    V5,
    /// **Real cliffs inside the play area** (wave 5, R9; the owner's T4 (c)
    /// of 2026-10-16): recipe 5's ground, to the bit, with
    /// [`crate::cliffs`]' terraces added on top, their risers past the AI's
    /// walkable 40° along winding lines of their own, in occasional broken
    /// bands, multiplied by the clearings' reach so none stands within a
    /// clearing. Its cliffs take the levers of [`crate::cliffs::Cliffs`],
    /// carried in [`crate::features::Features`], which a recording carries.
    V6,
    /// **Rivers** (item 11, the owner's answers of 2026-10-25): recipe 6's
    /// ground, to the bit, with a river's channel and valley cut along the
    /// course [`crate::rivers::COURSES`] commits for the scene
    /// ([`RiverField`]); recipe 6 to the bit on a scene with none.
    ///
    /// **It holds no scene flat**: [`held_flat`] named recipes 4 to 6 and
    /// was not taught this one when it came (`bb982c0e`, 2026-10-25), so
    /// under it the three held-flat scenes with a floor (`sol5scn1`,
    /// `sol6scn1`, `spa1scn1`) took relief again. Kept so, for the flights
    /// recorded under it; recipe 8 holds them flat again.
    V7,
    /// **The held-flat scenes held flat again, and the MercNet arenas with
    /// them** (item 6 of the next ten, 2026-11-13): recipe 7's ground, to the
    /// bit, on every scene [`held_flat`] does not name; flat on those it
    /// does: the Solaris arenas and the space stations, as recipes 4 to 6
    /// held them (the owner's terrain census decision 3), and the MercNet
    /// arenas and maze `FAL1`, `FRE7`, `FRE8` and `FREA` (his answer to
    /// checklist 20). Kept so, for the flights recorded under it (he flew
    /// `sol5scn1` and `sol6scn1` under it on 2026-11-13); recipe 9 raises
    /// the Solaris arenas again.
    V8,
    /// **The Solaris arenas raised, the space stations and the MercNet arenas
    /// flat** (the owner on checklist 21, 2026-11-13: "sol5scn1 SHOULD have
    /// terrain relief, and so should sol6scn1. I just flew spa1scn1 and the
    /// way that it is currently is how I would like it to stay."): recipe
    /// 8's ground, to the bit, on every scene but the Solaris arenas, which
    /// take recipe 7's (relief); [`held_flat`] names the space stations and
    /// the MercNet arenas under it.
    V9,
    /// **The rivers' broads** (the owner, 2026-11-25: "The paths on each map
    /// are fine as they are; broaden them at some points ... No major change
    /// to the world generation"): recipe 9's ground, to the bit, on every
    /// scene with no river; on a coursed scene the same course, level,
    /// valley and lakes, the bed opened at the places
    /// [`crate::rivers::BROADS`] commits ([`RiverField::broadened`]), so
    /// the ground differs from recipe 9's only round a broad. The recipe a
    /// flight took from his yes to it built (2026-11-25) until recipe 11;
    /// it keeps its ground for the flights recorded under it.
    V10,
    /// **The rivers mended** (the owner, 2026-11-25, on checklist 32: the
    /// rivers that stop short of a clearing and start again past it, and
    /// their sudden turns by the lakes: "Short ramp + nudge", "Round to 80
    /// m radius", "Cut both spurs"): recipe 10's ground, to the bit, on
    /// every scene with no river; on a coursed scene the course eased to
    /// [`crate::rivers::TURN_RADIUS`] and held off the clearings over
    /// [`crate::rivers::GUARD_SHORT`] ([`RiverField::mended`]). The recipe
    /// a flight takes since his yes to it built (2026-11-25, "Make it the
    /// default"); recipe 10 keeps its ground for the flights recorded under
    /// it.
    #[default]
    V11,
    /// **A driving route's corridor laid where the vehicles drive** (the
    /// owner's "Yes" to the mirrored corridor, checklists 3 and 4; never the
    /// current recipe: he called recipe 11's ground "good enough" for the
    /// scope of the mission, so this flies only by `MERCS_RELIEF_RECIPE=12`
    /// for him to compare): recipe 11's ground, to the bit, wherever no
    /// route's corridor differs. Recipe 11 lays every path task's corridor at
    /// its authored points with z as authored, the mirror of where the
    /// simulation drives the node (z negated); under this recipe the mask's
    /// inputs carry a task that drives, and whose route has length, at the
    /// driven points (`mercs_app::relief_masks::mask_inputs_under`). This
    /// crate sees only the routes it is given: the difference is in its
    /// inputs, and [`Recipe::lays_driven_corridors`] names it.
    V12,
}

impl Recipe {
    /// The recipe a flight builds its ground by unless told otherwise:
    /// recipe 11, recipe 7's cliffs and rivers with the space stations and
    /// the MercNet arenas held flat (recipe 9), the rivers' beds opened at
    /// their broads (recipe 10) and their courses mended.
    pub const CURRENT: Recipe = Recipe::V11;

    /// The newest recipe this build knows, for a refusal's reason.
    pub const NEWEST: Recipe = Recipe::V12;

    /// Every recipe this build knows, oldest first.
    pub const ALL: [Recipe; 12] = [
        Recipe::V1,
        Recipe::V2,
        Recipe::V3,
        Recipe::V4,
        Recipe::V5,
        Recipe::V6,
        Recipe::V7,
        Recipe::V8,
        Recipe::V9,
        Recipe::V10,
        Recipe::V11,
        Recipe::V12,
    ];

    /// The number a recording carries.
    #[must_use]
    pub fn version(self) -> u32 {
        match self {
            Recipe::V1 => 1,
            Recipe::V2 => 2,
            Recipe::V3 => 3,
            Recipe::V4 => 4,
            Recipe::V5 => 5,
            Recipe::V6 => 6,
            Recipe::V7 => 7,
            Recipe::V8 => 8,
            Recipe::V9 => 9,
            Recipe::V10 => 10,
            Recipe::V11 => 11,
            Recipe::V12 => 12,
        }
    }

    /// The recipe a recording's number names; `None` for one this build
    /// does not know.
    #[must_use]
    pub fn from_version(version: u32) -> Option<Recipe> {
        match version {
            1 => Some(Recipe::V1),
            2 => Some(Recipe::V2),
            3 => Some(Recipe::V3),
            4 => Some(Recipe::V4),
            5 => Some(Recipe::V5),
            6 => Some(Recipe::V6),
            7 => Some(Recipe::V7),
            8 => Some(Recipe::V8),
            9 => Some(Recipe::V9),
            10 => Some(Recipe::V10),
            11 => Some(Recipe::V11),
            12 => Some(Recipe::V12),
            _ => None,
        }
    }

    // **Each recipe keeps every feature of the one before** (only what it
    // holds flat is not monotonic: [`held_flat`]), so the features below are
    // "this recipe or any later one". Recipe 7 once missed a list of
    // recipes it should have joined (ADR 0048 section 18); an order cannot
    // be missed.

    /// Whether the recipe has recipe 3's regions, hills, turned octaves and
    /// rounded creases.
    #[must_use]
    pub fn regional(self) -> bool {
        self >= Recipe::V3
    }

    /// Whether the recipe shapes the play area (recipe 5's features, and
    /// every later recipe's on them).
    #[must_use]
    pub fn shapes_the_play_area(self) -> bool {
        self >= Recipe::V5
    }

    /// Whether the recipe cuts cliffs (recipe 6's, R9, and every later one's).
    #[must_use]
    pub fn cuts_cliffs(self) -> bool {
        self >= Recipe::V6
    }

    /// Whether the recipe cuts a scene's river (recipe 7's, item 11, and
    /// every later one's).
    #[must_use]
    pub fn cuts_rivers(self) -> bool {
        self >= Recipe::V7
    }

    /// Whether the recipe opens a river's bed at its broads (recipe 10's,
    /// and every later one's).
    #[must_use]
    pub fn broadens_rivers(self) -> bool {
        self >= Recipe::V10
    }

    /// Whether the recipe mends a river's course and its hold off the
    /// clearings (recipe 11's, and every later one's).
    #[must_use]
    pub fn mends_rivers(self) -> bool {
        self >= Recipe::V11
    }

    /// Whether the mask's inputs lay a driving route's corridor at the
    /// points the simulation drives (recipe 12's, and every later one's).
    /// Read by whoever builds the inputs; the relief itself takes the
    /// routes it is given.
    #[must_use]
    pub fn lays_driven_corridors(self) -> bool {
        self >= Recipe::V12
    }

    /// **The breadth and the amplitude** recipe `self` gives an amplitude
    /// asked for, under a cap of `limit`. Recipe 3's broad forms take
    /// recipe 2's.
    #[must_use]
    pub fn shape(self, requested: f64, limit: f64) -> (f64, f64) {
        if requested <= limit {
            return (1.0, requested);
        }
        if self == Recipe::V1 {
            return (1.0, limit);
        }
        // Recipe 2's broad forms, and every later recipe's.
        let breadth = requested / limit;
        if breadth <= BREADTH_CEILING {
            (breadth, requested)
        } else {
            (BREADTH_CEILING, limit * BREADTH_CEILING)
        }
    }
}

/// **Recipe 3's plains: the broad forms' shorter octaves at 15% of their
/// height** (N16). The plains keep the two longest waves
/// ([`noise::LONG_OCTAVES`]) whole, so they follow the land's long swell
/// and meet the rolling ground without a step, and lose most of the shorter
/// four, which are what make ground roll.
pub const PLAINS_SHARE: f64 = 0.15;

/// **Recipe 3's plains keep half the long swell** (N16): the two longest
/// waves at 50% of their height, so a plain is flatter than the rolling
/// ground beside it at every scale and still rises and falls with the land
/// over kilometres.
pub const PLAINS_LONG_SHARE: f64 = 0.5;

/// **Recipe 3's hills: a second field of the broad forms' own height** on
/// top of them (N16), narrower, so the hills are twice the rolling ground's
/// height at most and steeper; up to [`HILLS_CEILING`].
pub const HILLS_SHARE: f64 = 1.0;

/// **The tallest recipe 3's hills' own field grows: 120 m** (N16). Past it a
/// strength still grows the broad forms under the hills, but not the hills
/// on them, so the border into a hill region, where their height comes in
/// over a few hundred metres, stays under the measured cap at every
/// strength the Options row offers (rock at 20 and dirt at 30 reach it).
pub const HILLS_CEILING: f64 = 12_000.0;

/// The octave number recipe 3's hills' first octave hashes under; its six
/// take 8 to 13, apart from the broad forms' 0 to 5.
pub const HILLS_FIRST_OCTAVE: u32 = 8;

/// **The hills' measured-slope cap** (N16): the steepest the hills' own field
/// is measured to be, `tan(35°)`. The hills' breadth is chosen so that their
/// field's measured steepest slope is this, not so that its proven bound is
/// ([`hills_breadth`]): the proven bound is about twice as loose
/// ([`NOISE_MEASURED_SHARE`]), and the owner approved steeper hills.
pub const HILL_SLOPE_TAN: f64 = 0.700_207_538_209_709_7;

/// **The share of its proven gradient bound the turned noise is measured
/// to reach**: the steepest 4 m triangle of [`noise::fbm_turned`] over the
/// whole floor (12.8 km square) of 24 scenes, against
/// [`noise::gradient_bound`]. Measured by `measure_turned_noise_share`
/// (an instrument) and held by `the_turned_noise_stays_under_its_measured_share`.
pub const NOISE_MEASURED_SHARE: f64 = 0.60;

/// **The steepest the ground may be measured to be anywhere under recipe 3**:
/// 35°, five under the AI's walkable 40° ([`AI_WALKABLE_DEGREES`]), so a
/// Mech, the player's or an AI's, walks over every hill. Not proven: held
/// by `recipe_3_holds_its_measured_cap` over every scene's floor at the
/// strengths the Options row offers, sampled on the simulation's 4 m
/// triangles. No region is meant to block; the blocking walls are the
/// authored sheets.
pub const MEASURED_CAP_DEGREES: f64 = 35.0;

/// The hills' breadth for an amplitude of `detail` (N16): the least breadth
/// at which the hills' field is measured no steeper than [`HILL_SLOPE_TAN`],
/// `detail × NOISE_MEASURED_SHARE × gradient_bound / HILL_SLOPE_TAN`, and
/// never less than one (the octaves keep at least their first lengths, the
/// shortest 32 m) nor more than [`BREADTH_CEILING`].
#[must_use]
pub fn hills_breadth(detail: f64) -> f64 {
    let breadth = detail * NOISE_MEASURED_SHARE * noise::gradient_bound() / HILL_SLOPE_TAN;
    breadth.clamp(1.0, BREADTH_CEILING)
}

/// **The most recipe 2 broadens the forms: 16 times**, so 309 m of
/// amplitude under [`MaskRules::V1`] (rock, the tallest class, at strength
/// 51), the longest octave 16.4 km and the masks' rise 1.6 km. A safety
/// bound on a typed number, not a tuned value: the Options row stops at 40.
pub const BREADTH_CEILING: f64 = 16.0;

/// **Recipe 4's rise from a mask's edge to full relief: 500 m**, at every
/// strength (the owner's terrain census decision 4, 2026-10-13: "the rise
/// from a mask's edge keeps a fixed width at every strength, so the play
/// area stays the same size and only the land beyond it grows").
///
/// **Measured, not the starting 100 m.** The rise is where a Mech walks out
/// of a play area, and at one width its slope grows with the height it
/// climbs to, so with the strength. Over a 6 km window round each mission,
/// 4 m apart (`relief-preview`'s `rise_census`, T5): a 100 m rise at
/// strength 30 puts 0.7-11.4% of the rise past the AI's walkable 40° on
/// `tra1scn1`, `lut4scn1`, `sig2scn1`, `mcc1scn1` and `gra2scn1` (its
/// steepest 46-66°); 350 m passes the measured cap
/// ([`MEASURED_CAP_DEGREES`]) on `sig2scn1`, `gra2scn1` and `buz1scn1` at
/// 30 and 40; 400 m on `med1scn1` (35.7° at 30, 41.5° at 40) and 450 m
/// still at 40 (38.1°). **500 m is the narrowest width tried (100 to 600
/// m) that holds every rise under 35° on all 59 maps with a floor and
/// relief at every strength the Options row offers** (34.3° at most,
/// `med1scn1` at 40): recipe 3's own rise at strength 24 on a 4 m class.
pub const FIXED_RISE: f64 = 50_000.0;

/// **How much of recipe 5's features stand where recipe 4's ground is at its
/// own full height** (the mask's one, past the 500 m rise): a half less, so
/// the features' steepest faces (measured to 30°) and the broad forms' and
/// hills' (measured to 35° together) do not stack. In the play area recipe 4
/// holds flat the features stand at their full height; through the rise
/// they fade by the mask. Measured: without it `mcc1scn1` at strength 20 put
/// 35.5° between 4 m samples past its play area.
pub const FEATURES_BEYOND: f64 = 0.5;

/// **The scenes recipe 4 gives no relief, and why** (the owner's terrain
/// census decision 3, 2026-10-13: "No relief in the Solaris arenas ... or on
/// the space stations"), by the scene name's prefix: `sol` the six Solaris
/// VII arenas, `spa` the three space stations; of the 68 maps with a planet
/// record only these nine carry either prefix. **And the MercNet arenas**
/// (item 6 of the next ten; the owner's answer to checklist 20: the arenas
/// held flat, relief on the other MercNet maps under Enhanced's rules):
/// `fal1` Hallowed Ground, `fre7` Lowball, `fre8` The Iron Skull and `frea`
/// Rat Trap's maze. A MercNet map's scene is `<id>scn1`. Each reason ends
/// with whose decision it is, which the relief's log line prints. **Recipe
/// 9 holds all but the Solaris arenas** (the owner on checklist 21,
/// 2026-11-13: "sol5scn1 SHOULD have terrain relief, and so should
/// sol6scn1"; [`held_flat`]).
pub const HELD_FLAT: [(&str, &str); 6] = [
    (
        "sol",
        "a Solaris VII arena: the floor stays as the game drew it inside its walls (sol5 and sol6 \
         had 6 m of rock relief there) (the owner's terrain census, 2026-10-13)",
    ),
    (
        "spa",
        "a space station: no relief on a station's deck (the owner's terrain census, 2026-10-13)",
    ),
    (
        "fal1",
        "a MercNet arena (Hallowed Ground): the floor stays as the game drew it (the owner's \
         answer to checklist 20, 2026-11-13)",
    ),
    (
        "fre7",
        "a MercNet arena (Lowball, Solaris VII): the floor stays as the game drew it inside its \
         walls (the owner's answer to checklist 20, 2026-11-13)",
    ),
    (
        "fre8",
        "a MercNet arena (The Iron Skull, Solaris VII): the floor stays as the game drew it inside \
         its walls (the owner's answer to checklist 20, 2026-11-13)",
    ),
    (
        "frea",
        "a MercNet maze (Rat Trap): its lanes stay as the game drew them between its walls (the \
         owner's answer to checklist 20, 2026-11-13)",
    ),
];

/// The prefix of [`HELD_FLAT`]'s Solaris arenas, which recipe 9 raises again.
const SOLARIS: &str = "sol";

/// **Why `recipe` gives `scene` no relief**, or `None` where it gives it
/// relief: under recipes 4 to 6 and 8 every scene [`HELD_FLAT`] names;
/// under recipe 9 all of them but the Solaris arenas (the owner on
/// checklist 21); under recipes 1 to 3 none, so a flight recorded under
/// them keeps its ground, and under recipe 7 none, as it was built (see
/// [`Recipe::V7`]). Names match ignoring ASCII case. **Each recipe is named
/// here**, so a new one must say what it holds flat before it compiles.
#[must_use]
pub fn held_flat(recipe: Recipe, scene: &str) -> Option<&'static str> {
    let holds = |prefix: &str| match recipe {
        Recipe::V1 | Recipe::V2 | Recipe::V3 | Recipe::V7 => false,
        Recipe::V4 | Recipe::V5 | Recipe::V6 | Recipe::V8 => true,
        Recipe::V9 | Recipe::V10 | Recipe::V11 | Recipe::V12 => prefix != SOLARIS,
    };
    let scene = scene.to_ascii_lowercase();
    HELD_FLAT
        .iter()
        .find(|(prefix, _)| scene.starts_with(prefix))
        .filter(|(prefix, _)| holds(prefix))
        .map(|(_, reason)| *reason)
}

/// The AI's walkable limit, which the cap stays well under.
///
/// `mercs_sim::steering::WALKABLE_NORMAL_Y` is `0.766`, `cos(40°)`, read from
/// the avoidance pass's per-hit dismissal: in the 16-bit simulation
/// `0x10064806` compares the collision normal's `Y` (`0x100A6700`) with the
/// `f32` at `0x10088360`, which is `0.766`; in the 8-bit build `0x1004A680`
/// compares the same global (`0x10083768`) with `0xC41B`, which is
/// `0.76604` in 16.16 fixed point. Both are 40°. A surface steeper than that
/// is something an AI Mech steers round rather than walks over.
pub const AI_WALKABLE_DEGREES: f64 = 40.0;

/// The steepest the relief may ever be: 30°.
pub const SLOPE_CAP_DEGREES: f64 = 30.0;

/// `tan(30°) = 1/√3`, written out so no `tan` is called at run time.
pub const SLOPE_CAP_TAN: f64 = 0.577_350_269_189_625_8;

/// `tan(20°)`, the gentle start's ceiling for the starting class values.
pub const GENTLE_SLOPE_TAN: f64 = 0.363_970_234_266_202_4;

/// The side of one relief tile, 64 m, and the spacing of its vertices, 4 m.
///
/// Offered to G3 as the tile the simulation builds polygons from: a tile's
/// vertices sit at integer world coordinates fixed by the tile's index alone,
/// so a tile's heights cannot depend on which tiles were built before it.
pub const TILE_SIZE: i64 = 6_400;
/// See [`TILE_SIZE`].
pub const TILE_STEP: i64 = 400;
/// Vertices along one side of a tile, both edges included.
pub const TILE_VERTICES: usize = (TILE_SIZE / TILE_STEP) as usize + 1;

/// What the relief needs beyond the scene's name and its masks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReliefParams {
    /// The floor's ground class, from G1's table.
    pub class: GroundClass,
    /// The amplitude of each class.
    pub classes: ClassTable,
    /// The strength lever, `MERCS_RELIEF=<scale>`: multiplies the class's
    /// amplitude; past the slope cap the [`Recipe`] decides. 1 is the
    /// starting strength, 0 is flat.
    pub scale: f64,
    /// How a strength past the cap is shaped.
    pub recipe: Recipe,
    /// Recipe 5's shapes in the play area (R8); read by no other recipe.
    pub features: Features,
}

impl Default for ReliefParams {
    fn default() -> Self {
        ReliefParams {
            class: GroundClass::Grass,
            classes: ClassTable::STARTING,
            scale: 1.0,
            recipe: Recipe::CURRENT,
            features: Features::DEFAULT,
        }
    }
}

/// Read the strength lever's text: a finite number, zero or more.
///
/// `MERCS_RELIEF=1.5`, `MERCS_RELIEF=0`. Anything else is refused rather
/// than guessed at.
#[must_use]
pub fn parse_scale(text: &str) -> Option<f64> {
    let scale: f64 = text.trim().parse().ok()?;
    (scale.is_finite() && scale >= 0.0).then_some(scale)
}

/// The greatest amplitude whose slope bound stays within the cap, for a mask
/// with this falloff.
///
/// The gradient of `A·m·n` is `A·(m·∇n + n·∇m)`, and with `|m| ≤ 1`,
/// `|n| ≤ 1`, `|∇n| ≤ noise::gradient_bound()` and
/// `|∇m| ≤ FADE_SLOPE_MAX / falloff`, its length is at most
/// `A·(gradient_bound + FADE_SLOPE_MAX / falloff)`. Setting that to
/// `tan(30°)` gives this.
#[must_use]
pub fn amplitude_limit(falloff: f64) -> f64 {
    SLOPE_CAP_TAN / slope_per_amplitude(falloff)
}

/// The slope bound per unit of amplitude.
#[must_use]
pub fn slope_per_amplitude(falloff: f64) -> f64 {
    noise::gradient_bound() + FADE_SLOPE_MAX / falloff
}

/// One scene's relief: built once from the scene's name, its masks and the
/// parameters, then a pure function of position.
#[derive(Debug, Clone)]
pub struct Relief {
    seed: u64,
    requested: f64,
    amplitude: f64,
    /// The amplitude at which the proven slope bound reaches the cap, under
    /// the mask rules' own falloff: 1,930 units under [`MaskRules::V1`].
    limit: f64,
    /// How many times wider than recipe 1's the forms and the masks' rise
    /// are: `1.0` within the cap.
    breadth: f64,
    recipe: Recipe,
    mask: Mask,
    /// Recipe 3's hills; `None` under recipes 1 and 2.
    hills: Option<Hills>,
    /// Why the recipe holds the scene flat, where it does ([`held_flat`]).
    held_flat: Option<&'static str>,
    /// Recipe 5's ridges, troughs and hills in the play area; `None` under
    /// recipes 1 to 4.
    features: Option<PlayFeatures>,
    /// Recipe 6's cliffs; `None` under recipes 1 to 5.
    cliffs: Option<CliffField>,
    /// Recipe 7's river; `None` under recipes 1 to 6 and on a scene with
    /// no course.
    rivers: Option<RiverField>,
}

/// Recipe 3's hills' own field: its height and its breadth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hills {
    /// Its amplitude in world units: `amplitude × HILLS_SHARE`, up to
    /// [`HILLS_CEILING`].
    pub detail: f64,
    /// `detail` over the relief's amplitude, as the shape adds it.
    pub share: f64,
    /// Its breadth ([`hills_breadth`]).
    pub breadth: f64,
}

impl Hills {
    fn for_amplitude(amplitude: f64) -> Hills {
        let detail = (amplitude * HILLS_SHARE).min(HILLS_CEILING);
        Hills {
            detail,
            share: if amplitude > 0.0 {
                detail / amplitude
            } else {
                HILLS_SHARE
            },
            breadth: hills_breadth(detail),
        }
    }
}

impl Relief {
    /// The relief for `scene` under version [`RULE_VERSION`] and the masks of
    /// [`MaskRules::V1`].
    #[must_use]
    pub fn new(scene: &str, params: &ReliefParams, inputs: &MaskInputs) -> Relief {
        Relief::with_rules(scene, params, inputs, &MaskRules::V1)
    }

    /// As [`Relief::new`], under other mask rules.
    #[must_use]
    pub fn with_rules(
        scene: &str,
        params: &ReliefParams,
        inputs: &MaskInputs,
        rules: &MaskRules,
    ) -> Relief {
        Relief::build(scene, params, inputs, rules, FIXED_RISE)
    }

    /// **An instrument's relief**: as [`Relief::new`], with recipe 4's rise
    /// at `rise` world units instead of [`FIXED_RISE`] (what `relief-preview
    /// --rise` measures a candidate width by). Under the other recipes
    /// `rise` is not read. Not a recipe: nothing a flight builds takes it.
    #[must_use]
    pub fn with_rise(scene: &str, params: &ReliefParams, inputs: &MaskInputs, rise: f64) -> Relief {
        Relief::build(scene, params, inputs, &MaskRules::V1, rise)
    }

    fn build(
        scene: &str,
        params: &ReliefParams,
        inputs: &MaskInputs,
        rules: &MaskRules,
        rise: f64,
    ) -> Relief {
        // The falloff as `Mask::new` takes it, so the cap is the one recipe
        // 1 computed from the mask it built.
        let falloff = if rules.falloff.is_finite() && rules.falloff > 0.0 {
            rules.falloff
        } else {
            1.0
        };
        // A scene the recipe holds flat ([`held_flat`]) is flat at every
        // strength, whoever builds its relief.
        let scale = if params.scale.is_finite()
            && params.scale > 0.0
            && held_flat(params.recipe, scene).is_none()
        {
            params.scale
        } else {
            0.0
        };
        let requested = params.classes.amplitude(params.class) * scale;
        let limit = amplitude_limit(falloff);
        let (breadth, amplitude) = params.recipe.shape(requested, limit);
        let broadened = MaskRules {
            falloff: falloff * breadth,
            ..*rules
        };
        let (mask, hills) = match params.recipe {
            // Within the cap the mask is built from the rules as they are, so
            // recipe 2 is recipe 1 there to the bit.
            Recipe::V1 | Recipe::V2 if breadth == 1.0 => (Mask::new(inputs, rules), None),
            Recipe::V1 | Recipe::V2 => (Mask::new(inputs, &broadened), None),
            Recipe::V3 => (
                Mask::smoothed(inputs, &broadened, crate::mask::CREASE_ROUNDING),
                Some(Hills::for_amplitude(amplitude)),
            ),
            // Recipe 4 and every later one: the rise at its one width
            // whatever the breadth (T5); recipes 5 and on keep recipe 4's
            // ground under their features.
            _ => (
                Mask::smoothed(
                    inputs,
                    &MaskRules {
                        falloff: if rise.is_finite() && rise > 0.0 {
                            rise
                        } else {
                            FIXED_RISE
                        },
                        ..*rules
                    },
                    crate::mask::CREASE_ROUNDING,
                ),
                Some(Hills::for_amplitude(amplitude)),
            ),
        };
        let seed = hash::seed(scene, RULE_VERSION);
        let features = params
            .recipe
            .shapes_the_play_area()
            .then(|| PlayFeatures::new(seed, requested, params.features, inputs));
        // Recipe 6's cliffs on lines of their own, at the features'
        // breadth.
        let cliffs = features
            .as_ref()
            .filter(|_| params.recipe.cuts_cliffs())
            .map(|features| {
                CliffField::new(
                    seed,
                    requested,
                    features.breadth(),
                    params.features.cliffs,
                    inputs,
                    features.reach(),
                )
            });
        let mut relief = Relief {
            seed,
            requested,
            amplitude,
            limit,
            breadth,
            recipe: params.recipe,
            mask,
            hills,
            held_flat: held_flat(params.recipe, scene),
            features,
            cliffs,
            rivers: None,
        };
        // Recipe 7's river over recipe 6's ground, sampled before it is
        // cut; none where the scene is held flat.
        if params.recipe.cuts_rivers() && relief.amplitude > 0.0 {
            relief.rivers = if params.recipe.mends_rivers() {
                RiverField::mended(scene, inputs, |x, z| relief.height(x, z))
            } else if params.recipe.broadens_rivers() {
                RiverField::broadened(scene, inputs, |x, z| relief.height(x, z))
            } else {
                RiverField::new(scene, inputs, |x, z| relief.height(x, z))
            };
        }
        relief
    }

    /// The ground's height at `(x, z)`, in world units above the original's
    /// floor plane.
    ///
    /// `(amplitude × mask) × noise`, in that order. Where the mask is zero
    /// the noise is not evaluated and the height is exactly `+0.0`. Under
    /// recipe 5 that, plus the play area's features
    /// ([`PlayFeatures::at`]), which are exactly `+0.0` within a clearing:
    /// at their full height where recipe 4 holds the play area flat, and at
    /// `1 - FEATURES_BEYOND` of it where the broad forms and the hills stand
    /// at their own full height (the mask's one), so the two fields' steepest
    /// slopes do not stack past the measured cap. Under recipe 6 that, plus
    /// the cliffs ([`CliffField::at`]), exactly `+0.0` within a clearing and
    /// added only where they are not zero, so recipe 6 is recipe 5 to the bit
    /// wherever no terrace stands.
    #[must_use]
    pub fn height(&self, x: f64, z: f64) -> f64 {
        self.height_parts(x, z)[0]
    }

    /// Recipe 5's features ([`PlayFeatures`]); `None` under recipes 1 to 4.
    #[must_use]
    pub fn features(&self) -> Option<&PlayFeatures> {
        self.features.as_ref()
    }

    /// **The height at `(x, z)` and the cliffs' share of it**, `[height,
    /// cliff]` (R9): [`Relief::height`] to the bit, and what recipe 6's
    /// cliffs add to recipe 5's ground there ([`Relief::cliff_height`]), from
    /// one evaluation of the cliff field. `cliff` is `0.0` under every other
    /// recipe.
    #[must_use]
    pub fn height_parts(&self, x: f64, z: f64) -> [f64; 2] {
        let [height, cliff] = self.height_parts_uncut(x, z);
        match &self.rivers {
            None => [height, cliff],
            Some(rivers) => [rivers.at(x, z, height), cliff],
        }
    }

    /// Recipe 7's river ([`RiverField`]); `None` under recipes 1 to 6 and
    /// on a scene with no course.
    #[must_use]
    pub fn rivers(&self) -> Option<&RiverField> {
        self.rivers.as_ref()
    }

    /// [`Relief::height_parts`] before recipe 7's river is cut.
    fn height_parts_uncut(&self, x: f64, z: f64) -> [f64; 2] {
        let mask = if self.amplitude == 0.0 {
            0.0
        } else {
            self.mask.value(x, z)
        };
        let ground = if mask == 0.0 {
            0.0
        } else {
            self.amplitude * mask * self.noise(x, z)
        };
        let Some(features) = &self.features else {
            return [ground, 0.0];
        };
        let on = features.at(x, z);
        let shaped = if on == 0.0 {
            ground
        } else {
            ground + on * (1.0 - FEATURES_BEYOND * mask)
        };
        let Some(cliffs) = &self.cliffs else {
            return [shaped, 0.0];
        };
        let cliff = cliffs.at(x, z);
        if cliff == 0.0 {
            return [shaped, 0.0];
        }
        [shaped + cliff, cliff]
    }

    /// Recipe 6's cliffs ([`CliffField`]); `None` under recipes 1 to 5.
    #[must_use]
    pub fn cliffs(&self) -> Option<&CliffField> {
        self.cliffs.as_ref()
    }

    /// **The cliffs' share of the height at `(x, z)`**: what recipe 6 adds to
    /// recipe 5's ground there (`0.0` under every other recipe), so a drawn
    /// ground can read the cliffs' own slope apart from the rest's (R9).
    #[must_use]
    pub fn cliff_height(&self, x: f64, z: f64) -> f64 {
        if self.cliffs.is_none() {
            return 0.0;
        }
        self.height_parts(x, z)[1]
    }

    /// The mask at `(x, z)`.
    #[must_use]
    pub fn mask(&self, x: f64, z: f64) -> f64 {
        self.mask.value(x, z)
    }

    /// The unmasked, unscaled shape at `(x, z)` at this relief's breadth:
    /// the noise, in `[-1, 1]`, under recipes 1 and 2; under recipe 3 the
    /// regions' blend, in `[-1 - share, 1 + share]` (`share` the hills'
    /// [`Hills::share`]):
    ///
    /// ```text
    /// [plains, rolling, hills] = region::weights(x, z)
    /// [long, short] = the broad field's parts
    /// (PLAINS_LONG_SHARE × plains + rolling + hills) × long
    ///      + (PLAINS_SHARE × plains + rolling + hills) × short
    ///      + hills × share × detail        (only where hills > 0)
    /// ```
    ///
    /// in that order: `long` and `short` the two longest and the four
    /// shorter octaves of the turned noise at the relief's breadth
    /// ([`noise::fbm_turned_parts`]), and `detail` the turned noise from
    /// octave [`HILLS_FIRST_OCTAVE`] at the hills' breadth.
    #[must_use]
    pub fn noise(&self, x: f64, z: f64) -> f64 {
        let Some(hills) = self.hills else {
            return noise::fbm_broad(self.seed, x, z, self.breadth);
        };
        let w = region::weights(self.seed, x, z);
        let [long, short] = noise::fbm_turned_parts(self.seed, x, z, self.breadth, 0);
        let swells = PLAINS_LONG_SHARE * w[0] + w[1] + w[2];
        let rolls = PLAINS_SHARE * w[0] + w[1] + w[2];
        let mut shape = swells * long + rolls * short;
        if w[2] > 0.0 {
            let detail = noise::fbm_turned(self.seed, x, z, hills.breadth, HILLS_FIRST_OCTAVE);
            shape += w[2] * hills.share * detail;
        }
        shape
    }

    /// Recipe 3's landform weights at `(x, z)`, `[plains, rolling, hills]`
    /// ([`region::weights`]); `None` under recipes 1 and 2.
    #[must_use]
    pub fn landforms(&self, x: f64, z: f64) -> Option<[f64; 3]> {
        self.hills.map(|_| region::weights(self.seed, x, z))
    }

    /// Recipe 3's hills ([`Hills`]); `None` under recipes 1 and 2.
    #[must_use]
    pub fn hills(&self) -> Option<Hills> {
        self.hills
    }

    /// **No height is further than this from the floor plane**: the
    /// amplitude in force, and under recipe 3 the hills' on top
    /// (`amplitude + detail`). What the simulation bands its rays by.
    /// Under recipe 5 the features' height on top of that, and under recipe 6
    /// the cliffs' on top of that again.
    #[must_use]
    pub fn peak_amplitude(&self) -> f64 {
        let ground = match self.hills {
            None => self.amplitude,
            Some(hills) => self.amplitude + hills.detail,
        };
        let shaped = match &self.features {
            None => ground,
            Some(features) => ground + features.height(),
        };
        match &self.cliffs {
            None => shaped,
            Some(cliffs) => shaped + cliffs.height(),
        }
    }

    /// The amplitude in force: the class's times the lever, held to the cap
    /// (recipe 1) or to [`BREADTH_CEILING`] times it (recipe 2).
    #[must_use]
    pub fn amplitude(&self) -> f64 {
        self.amplitude
    }

    /// The amplitude asked for, before the cap.
    #[must_use]
    pub fn requested_amplitude(&self) -> f64 {
        self.requested
    }

    /// Whether the amplitude in force is less than the amplitude asked for.
    #[must_use]
    pub fn capped(&self) -> bool {
        self.amplitude < self.requested
    }

    /// **The cap's amplitude**: the most whose proven slope bound is within
    /// 30° at recipe 1's breadth, 1,930 units under [`MaskRules::V1`]. Past
    /// it recipe 1 holds the amplitude and recipe 2 broadens the forms.
    #[must_use]
    pub fn cap_amplitude(&self) -> f64 {
        self.limit
    }

    /// How many times broader than recipe 1's the forms and the masks' rise
    /// are: `1.0` within the cap.
    #[must_use]
    pub fn breadth(&self) -> f64 {
        self.breadth
    }

    /// The recipe the relief was built by.
    #[must_use]
    pub fn recipe(&self) -> Recipe {
        self.recipe
    }

    /// The masks' rise from flat to full relief, in world units: the mask
    /// rules' falloff times the breadth.
    #[must_use]
    pub fn falloff(&self) -> f64 {
        self.mask.falloff()
    }

    /// The proven bound on this relief's slope, as a tangent: the noise's
    /// gradient bound at this breadth plus the mask's.
    ///
    /// **Under recipe 3 it is a bound with the regions held still**: the
    /// broad field's and the hills' gradient bounds, and the mask's over
    /// the greatest shape. The borders between regions add a slope this
    /// does not bound; recipe 3 is held to [`MEASURED_CAP_DEGREES`] by
    /// measurement instead ([`Relief::measured_cap_degrees`]).
    ///
    /// **Under recipe 6 it leaves the cliffs out**: their risers are past it
    /// by design, and [`CliffField::riser_tan`] says how steep one stands.
    #[must_use]
    pub fn slope_bound(&self) -> f64 {
        let features = self
            .features
            .as_ref()
            .map_or(0.0, PlayFeatures::slope_bound);
        features
            + match self.hills {
                None => {
                    self.amplitude
                        * (noise::gradient_bound() / self.breadth
                            + FADE_SLOPE_MAX / self.mask.falloff())
                }
                Some(hills) => {
                    self.amplitude * noise::gradient_bound() / self.breadth
                        + hills.detail * noise::gradient_bound() / hills.breadth
                        + (self.amplitude + hills.detail) * FADE_SLOPE_MAX / self.mask.falloff()
                }
            }
    }

    /// The measured cap a recipe holds its slopes to, in degrees: recipe 3's
    /// [`MEASURED_CAP_DEGREES`]; `None` for recipes 1 and 2, whose cap is
    /// the proven [`Relief::slope_bound`].
    #[must_use]
    pub fn measured_cap_degrees(&self) -> Option<f64> {
        self.hills.map(|_| MEASURED_CAP_DEGREES)
    }

    /// Why the recipe gives this relief's scene none ([`held_flat`]).
    #[must_use]
    pub fn held_flat(&self) -> Option<&'static str> {
        self.held_flat
    }

    /// The scene's seed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The mask this relief reads.
    #[must_use]
    pub fn mask_field(&self) -> &Mask {
        &self.mask
    }

    /// The heights of tile `(tx, tz)`'s vertices, row by row along `z`, each
    /// row along `x`: [`TILE_VERTICES`]² values.
    ///
    /// Vertex `(i, j)` stands at `x = tx·TILE_SIZE + i·TILE_STEP`,
    /// `z = tz·TILE_SIZE + j·TILE_STEP`, computed in `i64` and converted to
    /// `f64` exactly, so neighbouring tiles share their edge vertices bit for
    /// bit.
    #[must_use]
    pub fn tile(&self, tx: i64, tz: i64) -> Vec<f64> {
        let mut heights = Vec::with_capacity(TILE_VERTICES * TILE_VERTICES);
        for j in 0..TILE_VERTICES as i64 {
            for i in 0..TILE_VERTICES as i64 {
                let (x, z) = tile_vertex(tx, tz, i, j);
                heights.push(self.height(x, z));
            }
        }
        heights
    }

    /// For tests: this relief with its amplitude set past the cap.
    #[cfg(test)]
    pub(crate) fn uncapped(mut self, amplitude: f64) -> Relief {
        self.requested = amplitude;
        self.amplitude = amplitude;
        self
    }
}

/// Where vertex `(i, j)` of tile `(tx, tz)` stands, `[x, z]`.
#[must_use]
pub fn tile_vertex(tx: i64, tz: i64, i: i64, j: i64) -> (f64, f64) {
    (
        (tx * TILE_SIZE + i * TILE_STEP) as f64,
        (tz * TILE_SIZE + j * TILE_STEP) as f64,
    )
}

/// The tile a world point lies in.
#[must_use]
pub fn tile_of(x: f64, z: f64) -> (i64, i64) {
    (
        (x / TILE_SIZE as f64).floor() as i64,
        (z / TILE_SIZE as f64).floor() as i64,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mask::{Circle, Footprint};

    fn scene_inputs() -> MaskInputs {
        // A small made-up mission far from the origin, as tra1scn1 is.
        MaskInputs {
            boxes: vec![Footprint {
                min: [160_000.0, -42_000.0],
                max: [163_500.0, -39_000.0],
            }],
            spheres: vec![Circle {
                centre: [150_000.0, -20_000.0],
                radius: 1_800.0,
            }],
            roads: vec![
                [
                    [140_000.0, -60_000.0],
                    [200_000.0, -60_000.0],
                    [140_000.0, -57_000.0],
                ],
                [
                    [200_000.0, -60_000.0],
                    [200_000.0, -57_000.0],
                    [140_000.0, -57_000.0],
                ],
            ],
            routes: vec![vec![[120_000.0, 0.0], [180_000.0, 10_000.0]]],
            markers: vec![[175_000.0, -30_000.0]],
            spawns: vec![[130_000.0, -45_000.0], [131_500.0, -45_000.0]],
            sheets: vec![[
                [100_000.0, -100_000.0],
                [110_000.0, -100_000.0],
                [100_000.0, -80_000.0],
            ]],
        }
    }

    fn degrees(tan: f64) -> f64 {
        tan.atan().to_degrees()
    }

    /// **Golden values.** Recorded from this implementation on 2026-10-03 and
    /// pinned to the bit: a change to any of them changes every player's
    /// ground, and needs a new [`RULE_VERSION`].
    ///
    /// Pinned with an explicit amplitude rather than the starting table, so
    /// tuning a class's amplitude does not move them: they pin the function.
    /// They are recipe 1's (and recipe 2's, the same within the cap); recipe
    /// 3's are [`golden_regional_heights`]'s.
    #[test]
    fn golden_heights() {
        let params = ReliefParams {
            class: GroundClass::Grass,
            classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
            scale: 1.0,
            recipe: Recipe::V1,
            features: Features::DEFAULT,
        };
        let open = Relief::new("sig2scn1", &params, &MaskInputs::default());
        let masked = Relief::new("sig2scn1", &params, &scene_inputs());
        let noise: Vec<u64> = GOLDEN_POINTS
            .iter()
            .map(|(x, z)| open.noise(*x, *z).to_bits())
            .collect();
        let heights: Vec<u64> = GOLDEN_POINTS
            .iter()
            .map(|(x, z)| open.height(*x, *z).to_bits())
            .collect();
        let falloff: Vec<u64> = GOLDEN_FALLOFF_POINTS
            .iter()
            .map(|(x, z)| masked.height(*x, *z).to_bits())
            .collect();
        println!("seed {:#018x}", open.seed());
        println!("noise {noise:#018x?}");
        println!("heights {heights:#018x?}");
        println!("falloff {falloff:#018x?}");
        assert_eq!(open.seed(), GOLDEN_SEED);
        assert_eq!(noise, GOLDEN_NOISE.to_vec());
        assert_eq!(heights, GOLDEN_HEIGHTS.to_vec());
        assert_eq!(falloff, GOLDEN_FALLOFF.to_vec());
    }

    /// The origin, a fractional point, `tra1scn1`'s distance from it, the
    /// floor's corners, and a point on several octaves' lattice lines.
    const GOLDEN_POINTS: [(f64, f64); 6] = [
        (0.0, 0.0),
        (1_234.5, -6_789.25),
        (164_677.0, -12_000.0),
        (-640_000.0, 640_000.0),
        (639_999.75, -639_999.75),
        (25_600.0, 51_200.0),
    ];
    /// Points in the made-up mission's falloffs: east of the box, north of
    /// the road, and off the sheet's hypotenuse.
    const GOLDEN_FALLOFF_POINTS: [(f64, f64); 3] = [
        (167_500.0, -40_000.0),
        (170_000.0, -51_000.0),
        (108_000.0, -88_000.0),
    ];
    const GOLDEN_SEED: u64 = 0x34ea_8842_d205_bd22;
    const GOLDEN_NOISE: [u64; 6] = [
        0x3fdd_819a_f1dd_f4ca,
        0x3fde_b9f7_a266_eef3,
        0xbfca_486b_cba7_34f4,
        0x3fc7_f628_11d4_41cd,
        0xbf96_7453_f45e_1554,
        0x3fdf_ff1d_20d9_a627,
    ];
    const GOLDEN_HEIGHTS: [u64; 6] = [
        0x4067_0d41_0cf5_673e,
        0x4068_0149_76e0_6aae,
        0xc054_8894_371a_a15f,
        0x4052_b84f_4ded_d368,
        0xc021_8ae1_96e9_80aa,
        0x4068_ff4e_c1aa_09ce,
    ];
    const GOLDEN_FALLOFF: [u64; 3] = [
        0xc029_7961_dc7c_fdec,
        0xc052_9f94_9398_312f,
        0x4022_7048_58b9_b0de,
    ];

    /// **Recipe 2's golden values past the cap**: grass at 400 units and
    /// strength 20 (8,000 units asked, breadth 4.145), in open ground and
    /// through the made-up mission's falloffs, pinned to the bit as the
    /// first recipe's are.
    #[test]
    fn golden_broad_heights() {
        let params = ReliefParams {
            class: GroundClass::Grass,
            classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
            scale: 20.0,
            recipe: Recipe::V2,
            features: Features::DEFAULT,
        };
        let open = Relief::new("sig2scn1", &params, &MaskInputs::default());
        let masked = Relief::new("sig2scn1", &params, &scene_inputs());
        assert_eq!(open.amplitude(), 8_000.0);
        assert_eq!(open.seed(), GOLDEN_SEED, "the seed is the rule's");
        let heights: Vec<u64> = GOLDEN_POINTS
            .iter()
            .map(|(x, z)| open.height(*x, *z).to_bits())
            .collect();
        let falloff: Vec<u64> = GOLDEN_FALLOFF_POINTS
            .iter()
            .map(|(x, z)| masked.height(*x, *z).to_bits())
            .collect();
        println!("breadth {:#018x}", open.breadth().to_bits());
        println!("broad heights {heights:#018x?}");
        println!("broad falloff {falloff:#018x?}");
        assert_eq!(open.breadth().to_bits(), GOLDEN_BREADTH);
        assert_eq!(heights, GOLDEN_BROAD_HEIGHTS.to_vec());
        assert_eq!(falloff, GOLDEN_BROAD_FALLOFF.to_vec());
    }

    /// `8000 / 1930.1...`: 4.1446.
    const GOLDEN_BREADTH: u64 = 0x4010_9404_f422_894a;
    const GOLDEN_BROAD_HEIGHTS: [u64; 6] = [
        0x40ac_d091_5032_c10d,
        0x40ac_e3e4_1d2b_3b39,
        0x40a7_8805_af7a_31ef,
        0xc0a7_de76_8773_7da2,
        0x4092_e5fa_3b88_b48f,
        0x40a8_c476_0ab0_b3b2,
    ];
    const GOLDEN_BROAD_FALLOFF: [u64; 3] = [
        0x401b_8ea9_7a21_3173,
        0x403f_da3a_da54_438a,
        0x402a_62f7_1b1e_8b9c,
    ];

    /// **Within the cap the two recipes are one function**: every strength
    /// up to each class's cap gives the same heights, mask and bound to the
    /// bit, in open ground and through the masks.
    #[test]
    fn within_the_cap_recipe_2_is_recipe_1() {
        let inputs = scene_inputs();
        for class in [GroundClass::Grass, GroundClass::Rock, GroundClass::Lava] {
            let cap =
                amplitude_limit(MaskRules::V1.falloff) / ClassTable::STARTING.amplitude(class);
            for scale in [0.25, 1.0, 2.5, cap * 0.999_999] {
                let at = |recipe| {
                    Relief::new(
                        "lut4scn1",
                        &ReliefParams {
                            class,
                            scale,
                            recipe,
                            ..ReliefParams::default()
                        },
                        &inputs,
                    )
                };
                let (one, two) = (at(Recipe::V1), at(Recipe::V2));
                assert_eq!(two.breadth(), 1.0);
                assert_eq!(one.slope_bound().to_bits(), two.slope_bound().to_bits());
                for i in 0..400 {
                    let x = 100_000.0 + f64::from(i) * 271.25;
                    let z = -110_000.0 + f64::from(i) * 337.5;
                    assert_eq!(one.height(x, z).to_bits(), two.height(x, z).to_bits());
                }
            }
        }
    }

    /// **Past the cap recipe 1 holds and recipe 2 grows**: 20 and 30 are the
    /// same ground under recipe 1 (the owner's report) and different under
    /// recipe 2, each its amplitude asked, its forms as many times broader,
    /// and its proven bound the cap's.
    #[test]
    fn past_the_cap_recipe_2_broadens_and_recipe_1_holds() {
        let inputs = scene_inputs();
        let at = |scale, recipe| {
            Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Dirt,
                    scale,
                    recipe,
                    ..ReliefParams::default()
                },
                &inputs,
            )
        };
        let (x, z) = (250_000.0, 150_000.0);
        let (v1_20, v1_30) = (at(20.0, Recipe::V1), at(30.0, Recipe::V1));
        assert_eq!(v1_20.amplitude(), v1_30.amplitude());
        assert_eq!(v1_20.height(x, z).to_bits(), v1_30.height(x, z).to_bits());
        assert!(v1_20.capped());
        let (v2_20, v2_30) = (at(20.0, Recipe::V2), at(30.0, Recipe::V2));
        assert_eq!(v2_20.amplitude(), 8_000.0);
        assert_eq!(v2_30.amplitude(), 12_000.0);
        assert!(!v2_20.capped() && !v2_30.capped());
        assert_ne!(v2_20.height(x, z), v2_30.height(x, z));
        let limit = amplitude_limit(MaskRules::V1.falloff);
        assert!((v2_30.breadth() - 12_000.0 / limit).abs() < 1e-12);
        assert!((v2_30.falloff() - MaskRules::V1.falloff * v2_30.breadth()).abs() < 1e-6);
        for relief in [&v1_20, &v2_20, &v2_30] {
            assert!(relief.slope_bound() <= SLOPE_CAP_TAN * (1.0 + 1e-12));
            assert!(relief.slope_bound() >= SLOPE_CAP_TAN * (1.0 - 1e-12));
        }
        // Past the ceiling the amplitude is held to it.
        let huge = at(1_000.0, Recipe::V2);
        assert_eq!(huge.breadth(), BREADTH_CEILING);
        assert_eq!(huge.amplitude(), limit * BREADTH_CEILING);
        assert!(huge.capped());
        // And recipe 2's noise is recipe 1's stretched.
        let k = v2_20.breadth();
        let open = |scale, recipe| {
            Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Dirt,
                    scale,
                    recipe,
                    ..ReliefParams::default()
                },
                &MaskInputs::default(),
            )
        };
        let (broad, narrow) = (open(20.0, Recipe::V2), open(1.0, Recipe::V1));
        assert!((broad.noise(x * k, z * k) - narrow.noise(x, z)).abs() < 1e-9);
    }

    #[test]
    fn recipes_round_trip_their_numbers() {
        for recipe in Recipe::ALL {
            assert_eq!(Recipe::from_version(recipe.version()), Some(recipe));
        }
        assert_eq!(Recipe::from_version(0), None);
        assert_eq!(Recipe::from_version(13), None);
        assert_eq!(Recipe::CURRENT, Recipe::V11);
        assert_eq!(Recipe::NEWEST, Recipe::V12);
        // Recipe 12 is a lever's, never the current one, and holds flat
        // what recipe 11 holds flat.
        assert!(Recipe::V12.lays_driven_corridors() && !Recipe::CURRENT.lays_driven_corridors());
        for scene in ["sol5scn1", "spa1scn1", "fre7", "med1scn1"] {
            assert_eq!(held_flat(Recipe::V12, scene), held_flat(Recipe::V11, scene));
        }
        // The order the features read ("this recipe or any later one").
        for pair in Recipe::ALL.windows(2) {
            assert!(pair[0] < pair[1], "{pair:?}");
            assert_eq!(pair[0].version() + 1, pair[1].version());
        }
        assert_eq!(Recipe::NEWEST.version(), Recipe::ALL.len() as u32);
        assert_eq!(ReliefParams::default().recipe, Recipe::CURRENT);
        assert_eq!(Recipe::default(), Recipe::CURRENT);
    }

    /// The cap under dense sampling past it, for recipe 2 at strengths 20
    /// and 30 on dirt, through the made-up mission's falloffs: the broad
    /// forms keep the proven bound.
    #[test]
    fn recipe_2_holds_the_cap_under_dense_sampling() {
        let inputs = scene_inputs();
        for scale in [20.0, 30.0] {
            let relief = Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Dirt,
                    scale,
                    recipe: Recipe::V2,
                    ..ReliefParams::default()
                },
                &inputs,
            );
            let steepest =
                steepest_slope(&relief, 90_000.0, -110_000.0, 210_000.0, 20_000.0, 100.0).max(
                    steepest_slope(&relief, 150_000.0, -70_000.0, 172_000.0, -30_000.0, 25.0),
                );
            assert!(steepest <= relief.slope_bound() * 1.000_001);
            assert!(degrees(steepest) < AI_WALKABLE_DEGREES - 10.0);
            println!(
                "strength {scale}: steepest {:.2}°, amplitude {:.0}, breadth {:.3}",
                degrees(steepest),
                relief.amplitude(),
                relief.breadth()
            );
        }
    }

    /// Under every recipe, recipe 3's rounded creases included.
    #[test]
    fn the_mask_is_zero_on_structures_and_roads() {
        for recipe in Recipe::ALL {
            the_mask_is_zero_under(recipe);
        }
    }

    fn the_mask_is_zero_under(recipe: Recipe) {
        let inputs = scene_inputs();
        let params = ReliefParams {
            scale: 1_000.0,
            recipe,
            ..ReliefParams::default()
        };
        let relief = Relief::new("sig2scn1", &params, &inputs);
        assert!(relief.amplitude() > 0.0);
        // Dense samples over every structure and road, and their clearance.
        let check = |x0: f64, z0: f64, x1: f64, z1: f64, what: &str| {
            let n = 60;
            for i in 0..=n {
                for j in 0..=n {
                    let x = x0 + (x1 - x0) * f64::from(i) / f64::from(n);
                    let z = z0 + (z1 - z0) * f64::from(j) / f64::from(n);
                    assert_eq!(relief.mask(x, z), 0.0, "{what} mask at {x},{z}");
                    assert_eq!(relief.height(x, z).to_bits(), 0, "{what} height at {x},{z}");
                }
            }
        };
        check(160_000.0, -42_000.0, 163_500.0, -39_000.0, "box");
        // The clearance's corners are rounded, so the window stops 700 out:
        // its own corners are 990 units from the box's.
        check(159_300.0, -42_700.0, 164_200.0, -38_300.0, "box clearance");
        check(140_000.0, -60_000.0, 200_000.0, -57_000.0, "road");
        check(140_000.0, -60_450.0, 200_000.0, -56_550.0, "road verge");
        check(148_900.0, -20_400.0, 151_100.0, -19_600.0, "sphere");
        check(174_000.0, -31_000.0, 176_000.0, -29_000.0, "marker");
        check(129_000.0, -46_000.0, 132_500.0, -44_000.0, "spawns");
        check(101_000.0, -99_000.0, 104_000.0, -90_000.0, "sheet");
        // And open ground far from all of them is not flat.
        let open = relief.height(250_000.0, 150_000.0);
        assert!(open != 0.0, "open ground should carry relief");
    }

    /// The slope cap, held under dense sampling at a strength far past the
    /// cap, over open ground and through every mask's falloff, under recipe
    /// 2 at its broadest (recipe 1's is the same bound at breadth one).
    #[test]
    fn the_slope_cap_holds_under_dense_sampling() {
        let inputs = scene_inputs();
        let params = ReliefParams {
            class: GroundClass::Rock,
            scale: 1_000.0,
            recipe: Recipe::V2,
            ..ReliefParams::default()
        };
        let relief = Relief::new("sig2scn1", &params, &inputs);
        assert!(relief.capped());
        // 1 m over the whole made-up mission, and 25 cm through the box's and
        // the road's falloffs, where the mask's slope adds to the noise's.
        let steepest = steepest_slope(&relief, 90_000.0, -110_000.0, 210_000.0, 20_000.0, 100.0)
            .max(steepest_slope(
                &relief, 150_000.0, -70_000.0, 172_000.0, -30_000.0, 25.0,
            ));
        assert!(
            steepest <= SLOPE_CAP_TAN,
            "steepest {:.2}° over the cap",
            degrees(steepest)
        );
        assert!(steepest <= relief.slope_bound() * 1.000_001);
        // Under the AI's walkable limit with room to spare.
        assert!(degrees(steepest) < AI_WALKABLE_DEGREES - 10.0);
        println!(
            "steepest {:.2}°, bound {:.2}°, amplitude {:.0}",
            degrees(steepest),
            degrees(relief.slope_bound()),
            relief.amplitude()
        );
    }

    /// The control: the same sampling with the cap taken off must find a
    /// slope over it, or the test above proves nothing.
    #[test]
    fn the_control_without_the_cap_breaks_it() {
        let params = ReliefParams {
            recipe: Recipe::V1,
            ..ReliefParams::default()
        };
        let relief = Relief::new("sig2scn1", &params, &MaskInputs::default()).uncapped(40_000.0);
        let steepest = steepest_slope(&relief, 0.0, 0.0, 60_000.0, 60_000.0, 100.0);
        assert!(
            steepest > SLOPE_CAP_TAN,
            "the uncapped control stayed at {:.2}°",
            degrees(steepest)
        );
    }

    /// The tiles the simulation will build: each triangle of each tile's
    /// mesh, at the cap, must be no steeper than 30° either.
    #[test]
    fn tile_triangles_hold_the_cap() {
        let params = ReliefParams {
            class: GroundClass::Rock,
            scale: 1_000.0,
            recipe: Recipe::V2,
            ..ReliefParams::default()
        };
        let relief = Relief::new("lut4scn1", &params, &scene_inputs());
        let step = TILE_STEP as f64;
        let mut steepest: f64 = 0.0;
        for tx in 14..34 {
            for tz in -17..4 {
                let h = relief.tile(tx, tz);
                let at = |i: usize, j: usize| h[j * TILE_VERTICES + i];
                for j in 0..TILE_VERTICES - 1 {
                    for i in 0..TILE_VERTICES - 1 {
                        // Two triangles per cell, split along one diagonal.
                        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
                        for (sx, sz) in [
                            ((b - a) / step, (c - a) / step),
                            ((d - c) / step, (d - b) / step),
                        ] {
                            steepest = steepest.max((sx * sx + sz * sz).sqrt());
                        }
                    }
                }
            }
        }
        assert!(steepest <= SLOPE_CAP_TAN, "{:.2}°", degrees(steepest));
        assert!(steepest > 0.0);
    }

    #[test]
    fn a_tile_does_not_depend_on_the_order_tiles_are_built_in() {
        let inputs = scene_inputs();
        let params = ReliefParams::default();
        let forward = Relief::new("sig2scn1", &params, &inputs);
        let backward = Relief::new("sig2scn1", &params, &inputs);
        let mut tiles: Vec<(i64, i64)> = Vec::new();
        for tx in 15..30 {
            for tz in -15..2 {
                tiles.push((tx, tz));
            }
        }
        let first: Vec<Vec<u64>> = tiles
            .iter()
            .map(|(tx, tz)| forward.tile(*tx, *tz).iter().map(|h| h.to_bits()).collect())
            .collect();
        // Build them again in a scrambled order, from a second instance.
        let mut order: Vec<usize> = (0..tiles.len()).collect();
        let mut state = 0x1234_5678_u64;
        for i in (1..order.len()).rev() {
            state = hash::mix64(state);
            order.swap(i, (state % (i as u64 + 1)) as usize);
        }
        for index in order {
            let (tx, tz) = tiles[index];
            let again: Vec<u64> = backward.tile(tx, tz).iter().map(|h| h.to_bits()).collect();
            assert_eq!(again, first[index], "tile {tx},{tz}");
        }
        // And neighbouring tiles share their edge to the bit.
        let left = forward.tile(20, -5);
        let right = forward.tile(21, -5);
        for j in 0..TILE_VERTICES {
            assert_eq!(
                left[j * TILE_VERTICES + TILE_VERTICES - 1].to_bits(),
                right[j * TILE_VERTICES].to_bits()
            );
        }
    }

    #[test]
    fn the_starting_values_are_gentle() {
        let per = slope_per_amplitude(MaskRules::V1.falloff);
        for class in GroundClass::ALL {
            let bound = ClassTable::STARTING.amplitude(class) * per;
            assert!(
                bound < GENTLE_SLOPE_TAN,
                "{} bounds {:.1}°",
                class.name(),
                degrees(bound)
            );
            // A few metres at most.
            assert!(ClassTable::STARTING.amplitude(class) <= 600.0);
        }
    }

    /// The figures `ClassTable::STARTING`'s table and ADR 0048 quote.
    #[test]
    fn the_documented_figures_hold() {
        let per = slope_per_amplitude(MaskRules::V1.falloff);
        let limit = amplitude_limit(MaskRules::V1.falloff);
        assert!((limit - 1_930.0).abs() < 1.0, "{limit}");
        for (class, slope, lever) in [
            (GroundClass::Grass, 6.8, 4.8),
            (GroundClass::Dirt, 6.8, 4.8),
            (GroundClass::Rock, 10.2, 3.2),
            (GroundClass::Sand, 8.5, 3.9),
            (GroundClass::Snow, 6.8, 4.8),
            (GroundClass::Lava, 5.1, 6.4),
        ] {
            let amplitude = ClassTable::STARTING.amplitude(class);
            let got = degrees(amplitude * per);
            assert!((got - slope).abs() < 0.05, "{}: {got:.2}°", class.name());
            let at = limit / amplitude;
            assert!((at - lever).abs() < 0.05, "{}: {at:.2}", class.name());
        }
    }

    /// **An instrument, not a check**: the steepest slope over 10 km × 10 km
    /// of open ground at the cap, sampled every 2 m, against the bound.
    /// Run with `--release -- --ignored --nocapture`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument; slow in a debug build"]
    fn measure_open_ground_slope_at_the_cap() {
        for scene in ["sig2scn1", "bet1scn1", "gra3scn1"] {
            let params = ReliefParams {
                scale: 1_000.0,
                recipe: Recipe::V1,
                ..ReliefParams::default()
            };
            let relief = Relief::new(scene, &params, &MaskInputs::default());
            let steepest =
                steepest_slope(&relief, -500_000.0, -500_000.0, 500_000.0, 500_000.0, 200.0);
            let noise_bound = relief.amplitude() * noise::gradient_bound();
            println!(
                "{scene}: amplitude {:.0}, steepest {:.2}°, noise bound {:.2}°, full bound {:.2}°",
                relief.amplitude(),
                degrees(steepest),
                degrees(noise_bound),
                degrees(relief.slope_bound())
            );
        }
    }

    #[test]
    fn the_cap_constants_are_what_they_say() {
        assert!((degrees(SLOPE_CAP_TAN) - SLOPE_CAP_DEGREES).abs() < 1e-12);
        assert!((degrees(GENTLE_SLOPE_TAN) - 20.0).abs() < 1e-12);
        // The sim's walkable normal is cos(40°).
        assert!((AI_WALKABLE_DEGREES.to_radians().cos() - 0.766).abs() < 1e-4);
    }

    #[test]
    fn the_lever_scales_and_zero_is_flat() {
        let inputs = MaskInputs::default();
        let one = Relief::new("sig2scn1", &ReliefParams::default(), &inputs);
        let two = Relief::new(
            "sig2scn1",
            &ReliefParams {
                scale: 2.0,
                ..ReliefParams::default()
            },
            &inputs,
        );
        let zero = Relief::new(
            "sig2scn1",
            &ReliefParams {
                scale: 0.0,
                ..ReliefParams::default()
            },
            &inputs,
        );
        let (x, z) = (12_345.0, 67_890.0);
        assert_eq!(two.height(x, z), 2.0 * one.height(x, z));
        assert_eq!(zero.height(x, z).to_bits(), 0);
        assert_eq!(parse_scale("1.5"), Some(1.5));
        assert_eq!(parse_scale(" 0 "), Some(0.0));
        assert_eq!(parse_scale("-1"), None);
        assert_eq!(parse_scale("inf"), None);
        assert_eq!(parse_scale("strong"), None);
    }

    #[test]
    fn scenes_differ() {
        let inputs = MaskInputs::default();
        let a = Relief::new("sig2scn1", &ReliefParams::default(), &inputs);
        let b = Relief::new("bet1scn1", &ReliefParams::default(), &inputs);
        assert_ne!(a.height(50_000.0, 50_000.0), b.height(50_000.0, 50_000.0));
    }

    /// The steepest triangle over a grid of spacing `step`: each grid cell
    /// split in two, as a mesh built from these samples would be, and each
    /// triangle's slope its plane's gradient. Every point is evaluated once.
    fn steepest_slope(relief: &Relief, x0: f64, z0: f64, x1: f64, z1: f64, step: f64) -> f64 {
        let nx = ((x1 - x0) / step) as usize + 1;
        let nz = ((z1 - z0) / step) as usize + 1;
        let row = |j: usize| -> Vec<f64> {
            let z = z0 + j as f64 * step;
            (0..nx)
                .map(|i| relief.height(x0 + i as f64 * step, z))
                .collect()
        };
        let mut steepest: f64 = 0.0;
        let mut near = row(0);
        for j in 1..nz {
            let far = row(j);
            for i in 0..nx - 1 {
                let (a, b, c, d) = (near[i], near[i + 1], far[i], far[i + 1]);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    steepest = steepest.max((sx * sx + sz * sz).sqrt());
                }
            }
            near = far;
        }
        steepest
    }

    /// The slopes of the triangles over a grid of spacing `step`, split as
    /// [`steepest_slope`] splits them, in degrees, sorted per landform: each
    /// cell filed under the dominant landform at its first corner. A relief
    /// with no regions files everything as rolling.
    fn census(relief: &Relief, x0: f64, z0: f64, x1: f64, z1: f64, step: f64) -> [Vec<f64>; 3] {
        let nx = ((x1 - x0) / step) as usize + 1;
        let nz = ((z1 - z0) / step) as usize + 1;
        let row = |j: usize| -> Vec<(f64, usize)> {
            let z = z0 + j as f64 * step;
            (0..nx)
                .map(|i| {
                    let x = x0 + i as f64 * step;
                    let landform = relief.landforms(x, z).map_or(1, |w| {
                        crate::region::Landform::ALL
                            .iter()
                            .position(|l| *l == crate::region::Landform::dominant(w))
                            .unwrap_or(1)
                    });
                    (relief.height(x, z), landform)
                })
                .collect()
        };
        let mut slopes: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut near = row(0);
        for j in 1..nz {
            let far = row(j);
            for i in 0..nx - 1 {
                let (a, b, c, d) = (near[i].0, near[i + 1].0, far[i].0, far[i + 1].0);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    slopes[near[i].1].push(degrees((sx * sx + sz * sz).sqrt()));
                }
            }
            near = far;
        }
        for list in &mut slopes {
            list.sort_by(f64::total_cmp);
        }
        slopes
    }

    fn percentile(sorted: &[f64], q: f64) -> f64 {
        if sorted.is_empty() {
            return f64::NAN;
        }
        sorted[((sorted.len() - 1) as f64 * q).round() as usize]
    }

    fn regional(scene: &str, class: GroundClass, scale: f64, inputs: &MaskInputs) -> Relief {
        Relief::new(
            scene,
            &ReliefParams {
                class,
                scale,
                recipe: Recipe::V3,
                ..ReliefParams::default()
            },
            inputs,
        )
    }

    /// **Recipe 3's golden values**, recorded from this implementation on
    /// 2026-10-05 and pinned to the bit as recipe 1's are: grass at 400 units
    /// and strengths 1 and 20, in open ground and through the made-up
    /// mission's falloffs, and the landform weights at the golden points.
    #[test]
    fn golden_regional_heights() {
        let at = |scale: f64, inputs: &MaskInputs| {
            Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Grass,
                    classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
                    scale,
                    recipe: Recipe::V3,
                    features: Features::DEFAULT,
                },
                inputs,
            )
        };
        let open = MaskInputs::default();
        let masked = scene_inputs();
        let bits = |relief: &Relief, points: &[(f64, f64)]| -> Vec<u64> {
            points
                .iter()
                .map(|(x, z)| relief.height(*x, *z).to_bits())
                .collect()
        };
        let one = bits(&at(1.0, &open), &GOLDEN_POINTS);
        let twenty = bits(&at(20.0, &open), &GOLDEN_POINTS);
        let falloff = bits(&at(20.0, &masked), &GOLDEN_FALLOFF_POINTS);
        let weights: Vec<u64> = GOLDEN_POINTS
            .iter()
            .flat_map(|(x, z)| crate::region::weights(GOLDEN_SEED, *x, *z))
            .map(f64::to_bits)
            .collect();
        println!("regional one {one:#018x?}");
        println!("regional twenty {twenty:#018x?}");
        println!("regional falloff {falloff:#018x?}");
        println!("regional weights {weights:#018x?}");
        assert_eq!(at(1.0, &open).seed(), GOLDEN_SEED, "the seed is the rule's");
        assert_eq!(one, GOLDEN_REGIONAL_ONE.to_vec());
        assert_eq!(twenty, GOLDEN_REGIONAL_TWENTY.to_vec());
        assert_eq!(falloff, GOLDEN_REGIONAL_FALLOFF.to_vec());
        assert_eq!(weights, GOLDEN_REGIONAL_WEIGHTS.to_vec());
    }

    const GOLDEN_REGIONAL_ONE: [u64; 6] = [
        0x4060_9b19_461d_393b,
        0x4062_24bd_2006_ff00,
        0x4062_06de_b721_6d98,
        0x4012_5ad7_fa5b_9fcc,
        0xc03f_a5b0_9824_60c4,
        0x4064_0173_0f82_ced9,
    ];
    const GOLDEN_REGIONAL_TWENTY: [u64; 6] = [
        0x40a4_c1df_97a4_878a,
        0x40a6_adf1_384f_9183,
        0x40a0_d6f7_5911_840d,
        0xc051_34f5_20db_bfb1,
        0x408a_960d_1600_1c49,
        0x40a5_733c_fa80_c585,
    ];
    const GOLDEN_REGIONAL_FALLOFF: [u64; 3] = [
        0x3fb2_f2df_a26c_5268,
        0x4015_2e00_34f9_8f6a,
        0x4035_9204_4bb5_2e56,
    ];
    /// `[plains, rolling, hills]` at each of [`GOLDEN_POINTS`].
    const GOLDEN_REGIONAL_WEIGHTS: [u64; 18] = [
        0x3f91_0d79_a170_5e20,
        0x3fe8_0c4d_f8a5_a4fd,
        0x3fcd_ad18_e93b_6047,
        0x3f89_5ee4_68fc_16c7,
        0x3fe6_d012_26d2_d7b7,
        0x3fd1_94e4_8f12_6fde,
        0x3f77_7376_0f1c_efb6,
        0x3fef_d119_0efc_2318,
        0x3e43_968c_2432_517f,
        0x3fed_1b5f_3d63_55d7,
        0x3e8c_61e9_d5ca_6e4c,
        0x3fb7_2502_88a8_1693,
        0x3fef_6315_6186_a3b6,
        0x3f91_ef15_4f4c_b89f,
        0x3f5a_e3e7_fded_0cb6,
        0x3fc3_6aa4_f57f_8161,
        0x3fea_ff74_12c1_4122,
        0x3f72_f157_ef6f_4337,
    ];

    /// **Recipe 3 varies the ground by region** (N16): over 6.4 km of open
    /// ground on dirt at strength 20, every landform takes a share, the
    /// plains are flatter than the rolling ground and the hills steeper
    /// than both, and the steepest triangle stays under the measured cap.
    #[test]
    fn recipe_3_varies_the_ground_by_region() {
        let relief = regional("sig2scn1", GroundClass::Dirt, 20.0, &MaskInputs::default());
        let slopes = census(&relief, -320_000.0, -320_000.0, 320_000.0, 320_000.0, 800.0);
        let total: usize = slopes.iter().map(Vec::len).sum();
        let p95: Vec<f64> = slopes.iter().map(|s| percentile(s, 0.95)).collect();
        for (list, landform) in slopes.iter().zip(crate::region::Landform::ALL) {
            println!(
                "{}: share {:.2}, p50 {:.1}°, p95 {:.1}°, max {:.1}°",
                landform.name(),
                list.len() as f64 / total as f64,
                percentile(list, 0.5),
                percentile(list, 0.95),
                percentile(list, 1.0)
            );
            assert!(
                list.len() as f64 > 0.15 * total as f64,
                "{} takes too little",
                landform.name()
            );
        }
        assert!(p95[0] < p95[1], "plains flatter than rolling: {p95:?}");
        assert!(p95[2] > 2.0 * p95[1], "hills twice as steep: {p95:?}");
        let steepest = slopes
            .iter()
            .map(|s| percentile(s, 1.0))
            .fold(0.0, f64::max);
        assert!(steepest <= MEASURED_CAP_DEGREES, "{steepest}°");
    }

    /// **The measured cap, held** on the simulation's own 4 m triangles over
    /// 4.8 km round the made-up mission's ground, on rock (the tallest class)
    /// at strengths up to the Options row's 40, through the masks' rounded
    /// falloffs. And the control: the same hills with neither the measured
    /// breadth nor the ceiling (breadth one, the broad forms' full height)
    /// break it, so the cap is the measurement's doing.
    #[test]
    fn recipe_3_holds_its_measured_cap() {
        let inputs = scene_inputs();
        let cap = MEASURED_CAP_DEGREES;
        let window = |relief: &Relief| {
            degrees(steepest_slope(
                relief, 0.0, -280_000.0, 480_000.0, 200_000.0, 400.0,
            ))
        };
        for scale in [1.0, 20.0, 40.0] {
            let relief = regional("sig2scn1", GroundClass::Rock, scale, &inputs);
            let steepest = window(&relief);
            println!(
                "rock at {scale}: steepest {steepest:.1}°, amplitude {:.0}, hills {:?}",
                relief.amplitude(),
                relief.hills()
            );
            assert!(
                steepest <= cap,
                "rock at {scale}: {steepest:.1}° over {cap}°"
            );
        }
        let mut control = regional("sig2scn1", GroundClass::Rock, 40.0, &inputs);
        let amplitude = control.amplitude();
        control.hills = Some(Hills {
            detail: amplitude,
            share: 1.0,
            breadth: 1.0,
        });
        let steepest = window(&control);
        println!("control: steepest {steepest:.1}°");
        assert!(steepest > cap, "the control stayed at {steepest:.1}°");
    }

    fn recipe_4(scene: &str, class: GroundClass, scale: f64, inputs: &MaskInputs) -> Relief {
        Relief::new(
            scene,
            &ReliefParams {
                class,
                scale,
                recipe: Recipe::V4,
                ..ReliefParams::default()
            },
            inputs,
        )
    }

    /// **Recipe 4's rise keeps one width** (T5): [`FIXED_RISE`] at every
    /// strength, where recipe 3's widens with the breadth; and away from
    /// every mask recipe 4 is recipe 3 to the bit, so only the ground the
    /// rise reaches moves.
    #[test]
    fn recipe_4_keeps_the_rise_at_one_width() {
        let inputs = scene_inputs();
        for scale in [1.0, 5.0, 20.0, 30.0, 40.0] {
            let four = recipe_4("sig2scn1", GroundClass::Dirt, scale, &inputs);
            let three = regional("sig2scn1", GroundClass::Dirt, scale, &inputs);
            assert_eq!(four.falloff(), FIXED_RISE, "strength {scale}");
            assert_eq!(
                three.falloff(),
                MaskRules::V1.falloff * three.breadth(),
                "strength {scale}"
            );
            assert_eq!(four.breadth(), three.breadth());
            assert_eq!(four.amplitude(), three.amplitude());
            assert_eq!(four.hills(), three.hills());
            let open = |recipe| {
                Relief::new(
                    "sig2scn1",
                    &ReliefParams {
                        class: GroundClass::Dirt,
                        scale,
                        recipe,
                        ..ReliefParams::default()
                    },
                    &MaskInputs::default(),
                )
            };
            let (four, three) = (open(Recipe::V4), open(Recipe::V3));
            for (x, z) in GOLDEN_POINTS {
                assert_eq!(
                    four.height(x, z).to_bits(),
                    three.height(x, z).to_bits(),
                    "strength {scale} at ({x}, {z})"
                );
            }
        }
        // Inside a rise the two differ: a point 300 m east of the box is in
        // recipe 4's rise at 20, past the end of recipe 3's at 1.
        let (x, z) = (163_500.0 + 1_000.0 + 30_000.0, -40_500.0);
        let four = recipe_4("sig2scn1", GroundClass::Dirt, 20.0, &inputs);
        assert!(four.mask(x, z) > 0.0 && four.mask(x, z) < 1.0);
        let one = regional("sig2scn1", GroundClass::Dirt, 1.0, &inputs);
        assert_eq!(one.mask(x, z), 1.0);
    }

    /// **Recipe 4's golden values** (T5), recorded from this implementation
    /// on 2026-10-13 and pinned to the bit: grass at 400 units and strength
    /// 20, through the made-up mission's falloffs (in open ground recipe 4 is
    /// recipe 3's, [`recipe_4_keeps_the_rise_at_one_width`]). The first is
    /// exactly zero: 40 m east of the box, with the marker 125 m away, the
    /// rounded crease of the two holds it flat in the wider rise.
    #[test]
    fn golden_recipe_4_falloff() {
        let relief = Relief::new(
            "sig2scn1",
            &ReliefParams {
                class: GroundClass::Grass,
                classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
                scale: 20.0,
                recipe: Recipe::V4,
                features: Features::DEFAULT,
            },
            &scene_inputs(),
        );
        let falloff: Vec<u64> = GOLDEN_FALLOFF_POINTS
            .iter()
            .map(|(x, z)| relief.height(*x, *z).to_bits())
            .collect();
        println!("recipe 4 falloff {falloff:#018x?}");
        assert_eq!(relief.seed(), GOLDEN_SEED, "the seed is the rule's");
        assert_eq!(falloff, GOLDEN_RECIPE_4_FALLOFF.to_vec());
    }

    const GOLDEN_RECIPE_4_FALLOFF: [u64; 3] = [
        0x0000_0000_0000_0000,
        0x3fe2_5d3e_660e_f37c,
        0x4029_272f_d057_be0b,
    ];

    /// **Recipe 4 holds the arenas and the stations flat** (T5): every
    /// scene of G1's table whose name carries `sol` or `spa` is held flat
    /// at every strength under recipe 4 and is as it was under recipes 1 to
    /// 3; every other scene keeps its relief; the nine are the census's,
    /// and the four MercNet arenas (item 6, ADR 0198) join them.
    #[test]
    fn recipe_4_holds_the_arenas_and_the_stations_flat() {
        let mut held: Vec<String> = crate::classes::TABLE
            .lines()
            .skip(1)
            .filter_map(|line| line.split(',').next())
            .filter(|scene| held_flat(Recipe::V4, scene).is_some())
            .map(str::to_owned)
            .collect();
        held.sort();
        held.dedup();
        let expected: Vec<String> = [
            "fal1scn1", "fre7scn1", "fre8scn1", "freascn1", "sol1scn1", "sol2scn1", "sol3scn1",
            "sol4scn1", "sol5scn1", "sol6scn1", "spa1scn1", "spa2scn1", "spa3scn1",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(held, expected);
        for scene in ["sol5scn1", "SOL6SCN1", "spa1scn1"] {
            for scale in [1.0, 20.0, 40.0] {
                let four = recipe_4(scene, GroundClass::Rock, scale, &MaskInputs::default());
                assert!(four.held_flat().is_some(), "{scene}");
                assert_eq!(four.amplitude(), 0.0, "{scene} at {scale}");
                assert_eq!(four.peak_amplitude(), 0.0, "{scene} at {scale}");
                for (x, z) in GOLDEN_POINTS {
                    assert_eq!(four.height(x, z).to_bits(), 0, "{scene} at {scale}");
                }
                for recipe in [Recipe::V1, Recipe::V2, Recipe::V3] {
                    assert_eq!(held_flat(recipe, scene), None);
                    let before = Relief::new(
                        scene,
                        &ReliefParams {
                            class: GroundClass::Rock,
                            scale,
                            recipe,
                            ..ReliefParams::default()
                        },
                        &MaskInputs::default(),
                    );
                    assert!(before.amplitude() > 0.0, "{scene} under {recipe:?}");
                }
            }
        }
        let open = recipe_4("sig2scn1", GroundClass::Dirt, 1.0, &MaskInputs::default());
        assert_eq!(open.held_flat(), None);
        assert!(open.amplitude() > 0.0);
    }

    /// **Recipe 8 holds flat what recipes 4 to 6 held, and the MercNet
    /// arenas** (item 6), and is recipe 7 to the bit everywhere else:
    /// recipe 7 held nothing flat (its predicate was never taught it), and
    /// keeps that for the flights recorded under it. The other MercNet maps
    /// keep their relief, the canyons' (`bas1scn1`, `frebscn1`) and the
    /// grass of `fre1scn1` alike.
    #[test]
    fn recipe_8_holds_the_arenas_flat_and_is_recipe_7_elsewhere() {
        let inputs = scene_inputs();
        let build = |scene: &str, class: GroundClass, recipe: Recipe| {
            Relief::new(
                scene,
                &ReliefParams {
                    class,
                    scale: 20.0,
                    recipe,
                    ..ReliefParams::default()
                },
                &inputs,
            )
        };
        for scene in [
            "sol5scn1", "sol6scn1", "spa1scn1", "fal1scn1", "fre7scn1", "fre8scn1", "freascn1",
        ] {
            let seven = build(scene, GroundClass::Rock, Recipe::V7);
            let eight = build(scene, GroundClass::Rock, Recipe::V8);
            assert_eq!(held_flat(Recipe::V7, scene), None, "{scene}");
            assert!(seven.peak_amplitude() > 0.0, "{scene} under recipe 7");
            assert!(eight.held_flat().is_some(), "{scene}");
            assert_eq!(eight.peak_amplitude(), 0.0, "{scene} under recipe 8");
            assert!(eight.rivers().is_none(), "{scene}");
            for (x, z) in GOLDEN_POINTS {
                assert_eq!(eight.height(x, z).to_bits(), 0, "{scene}");
            }
        }
        for (scene, class) in [
            ("sig2scn1", GroundClass::Dirt),
            ("bet1scn1", GroundClass::Grass),
            ("bas1scn1", GroundClass::Dirt),
            ("frebscn1", GroundClass::Dirt),
            ("fre1scn1", GroundClass::Grass),
        ] {
            let seven = build(scene, class, Recipe::V7);
            let eight = build(scene, class, Recipe::V8);
            assert_eq!(eight.held_flat(), None, "{scene}");
            assert!(eight.peak_amplitude() > 0.0, "{scene}");
            assert_eq!(
                eight.rivers().is_some(),
                seven.rivers().is_some(),
                "{scene}"
            );
            for (x, z) in GOLDEN_POINTS
                .into_iter()
                .chain([(150_000.0, 30_000.0), (-40_000.0, 220_000.0)])
            {
                assert_eq!(
                    eight.height(x, z).to_bits(),
                    seven.height(x, z).to_bits(),
                    "{scene} at ({x}, {z})"
                );
            }
        }
    }

    /// **Recipe 10 is recipe 9 with the rivers' broads**: it holds flat
    /// what recipe 9 does; a scene with no river is recipe 9's ground to the
    /// bit; a coursed scene's course, level and valley are recipe 9's to the
    /// bit, its bed wider at a broad and nowhere narrower, and its ground
    /// recipe 9's to the bit away from the river.
    #[test]
    fn recipe_10_is_recipe_9_but_for_the_rivers_broads() {
        let inputs = scene_inputs();
        let build = |scene: &str, class: GroundClass, recipe: Recipe| {
            Relief::new(
                scene,
                &ReliefParams {
                    class,
                    scale: 20.0,
                    recipe,
                    ..ReliefParams::default()
                },
                &inputs,
            )
        };
        let points = || {
            GOLDEN_POINTS
                .into_iter()
                .chain([(150_000.0, 30_000.0), (-40_000.0, 220_000.0)])
        };
        for (scene, class) in [
            ("sig2scn1", GroundClass::Dirt),
            ("bas1scn1", GroundClass::Dirt),
            ("fre1scn1", GroundClass::Grass),
            ("sol5scn1", GroundClass::Rock),
            ("spa1scn1", GroundClass::Rock),
        ] {
            let nine = build(scene, class, Recipe::V9);
            let ten = build(scene, class, Recipe::V10);
            assert_eq!(held_flat(Recipe::V10, scene), held_flat(Recipe::V9, scene));
            assert!(ten.rivers().is_none() && nine.rivers().is_none(), "{scene}");
            for (x, z) in points() {
                assert_eq!(
                    ten.height(x, z).to_bits(),
                    nine.height(x, z).to_bits(),
                    "{scene} at ({x}, {z})"
                );
            }
        }
        for (scene, _) in crate::rivers::COURSES {
            let nine = build(scene, GroundClass::Grass, Recipe::V9);
            let ten = build(scene, GroundClass::Grass, Recipe::V10);
            let (was, is) = (nine.rivers().unwrap(), ten.rivers().unwrap());
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(is.points(), was.points(), "{scene}");
            assert_eq!(bits(is.levels()), bits(was.levels()), "{scene}");
            assert_eq!(bits(is.valleys()), bits(was.valleys()), "{scene}");
            assert_eq!(bits(is.bases()), bits(was.widths()), "{scene}");
            let wider = is
                .widths()
                .iter()
                .zip(was.widths())
                .filter(|(now, then)| now > then)
                .count();
            assert!(wider > 0, "{scene}: no broad");
            assert!(
                is.widths()
                    .iter()
                    .zip(was.widths())
                    .all(|(now, then)| now >= then),
                "{scene}: a bed narrower than recipe 9's"
            );
            // Away from the river: recipe 9's ground to the bit.
            let reach = 2.0 * (crate::rivers::WIDEST * 4.0 + crate::rivers::VALLEY_MAX);
            let mut far = 0;
            for (x, z) in points() {
                if !was.reaches(x, z, reach) && !is.reaches(x, z, reach) {
                    assert_eq!(
                        ten.height(x, z).to_bits(),
                        nine.height(x, z).to_bits(),
                        "{scene} at ({x}, {z})"
                    );
                    far += 1;
                }
            }
            assert!(far > 0, "{scene}: no point away from the river");
        }
    }

    /// **Recipe 11 is recipe 10 with the rivers mended**: it holds flat what
    /// recipe 10 does; a scene with no river is recipe 10's ground to the
    /// bit; a coursed scene's ground is recipe 10's to the bit away from
    /// both rivers, and its river turns no tighter than 80 m.
    #[test]
    fn recipe_11_is_recipe_10_but_for_the_rivers_mended() {
        let inputs = scene_inputs();
        let build = |scene: &str, class: GroundClass, recipe: Recipe| {
            Relief::new(
                scene,
                &ReliefParams {
                    class,
                    scale: 20.0,
                    recipe,
                    ..ReliefParams::default()
                },
                &inputs,
            )
        };
        let points = || {
            GOLDEN_POINTS
                .into_iter()
                .chain([(150_000.0, 30_000.0), (-40_000.0, 220_000.0)])
        };
        for (scene, class) in [
            ("sig2scn1", GroundClass::Dirt),
            ("bas1scn1", GroundClass::Dirt),
            ("fre1scn1", GroundClass::Grass),
            ("sol5scn1", GroundClass::Rock),
            ("spa1scn1", GroundClass::Rock),
        ] {
            let ten = build(scene, class, Recipe::V10);
            let eleven = build(scene, class, Recipe::V11);
            assert_eq!(held_flat(Recipe::V11, scene), held_flat(Recipe::V10, scene));
            assert!(
                eleven.rivers().is_none() && ten.rivers().is_none(),
                "{scene}"
            );
            for (x, z) in points() {
                assert_eq!(
                    eleven.height(x, z).to_bits(),
                    ten.height(x, z).to_bits(),
                    "{scene} at ({x}, {z})"
                );
            }
        }
        for (scene, _) in crate::rivers::COURSES {
            let ten = build(scene, GroundClass::Grass, Recipe::V10);
            let eleven = build(scene, GroundClass::Grass, Recipe::V11);
            let (was, is) = (ten.rivers().unwrap(), eleven.rivers().unwrap());
            assert_eq!(is.points()[0], was.points()[0], "{scene}");
            // Away from both rivers: recipe 10's ground to the bit.
            let reach = 2.0 * (crate::rivers::WIDEST * 4.0 + crate::rivers::VALLEY_MAX);
            let mut far = 0;
            for (x, z) in points() {
                if !was.reaches(x, z, reach) && !is.reaches(x, z, reach) {
                    assert_eq!(
                        eleven.height(x, z).to_bits(),
                        ten.height(x, z).to_bits(),
                        "{scene} at ({x}, {z})"
                    );
                    far += 1;
                }
            }
            assert!(far > 0, "{scene}: no point away from the river");
        }
    }

    /// **Recipe 9 raises the Solaris arenas again and keeps the stations and
    /// the MercNet arenas flat** (the owner on checklist 21): under it
    /// `sol5scn1` and `sol6scn1` are recipe 7's ground to the bit (the relief
    /// he wants), `spa1scn1` and the four MercNet arenas are flat as under
    /// recipe 8, and every other scene is recipe 8's to the bit.
    #[test]
    fn recipe_9_raises_the_solaris_arenas_and_keeps_the_rest_flat() {
        let inputs = scene_inputs();
        let build = |scene: &str, class: GroundClass, recipe: Recipe| {
            Relief::new(
                scene,
                &ReliefParams {
                    class,
                    scale: 20.0,
                    recipe,
                    ..ReliefParams::default()
                },
                &inputs,
            )
        };
        let points = || {
            GOLDEN_POINTS
                .into_iter()
                .chain([(150_000.0, 30_000.0), (-40_000.0, 220_000.0)])
        };
        for scene in ["sol5scn1", "SOL6SCN1"] {
            let seven = build(scene, GroundClass::Rock, Recipe::V7);
            let nine = build(scene, GroundClass::Rock, Recipe::V9);
            assert_eq!(held_flat(Recipe::V9, scene), None, "{scene}");
            assert!(held_flat(Recipe::V8, scene).is_some(), "{scene}");
            assert!(nine.peak_amplitude() > 0.0, "{scene}");
            for (x, z) in points() {
                assert_eq!(
                    nine.height(x, z).to_bits(),
                    seven.height(x, z).to_bits(),
                    "{scene} at ({x}, {z})"
                );
            }
        }
        for scene in ["spa1scn1", "fal1scn1", "fre7scn1", "fre8scn1", "freascn1"] {
            let nine = build(scene, GroundClass::Rock, Recipe::V9);
            assert!(nine.held_flat().is_some(), "{scene}");
            assert_eq!(nine.peak_amplitude(), 0.0, "{scene}");
        }
        for (scene, class) in [
            ("sig2scn1", GroundClass::Dirt),
            ("bet1scn1", GroundClass::Grass),
            ("bas1scn1", GroundClass::Dirt),
            ("fre1scn1", GroundClass::Grass),
        ] {
            let eight = build(scene, class, Recipe::V8);
            let nine = build(scene, class, Recipe::V9);
            assert_eq!(nine.rivers().is_some(), eight.rivers().is_some(), "{scene}");
            for (x, z) in points() {
                assert_eq!(
                    nine.height(x, z).to_bits(),
                    eight.height(x, z).to_bits(),
                    "{scene} at ({x}, {z})"
                );
            }
        }
    }

    /// **Recipe 4's measured cap, held through its rise** (T5): on the
    /// simulation's 4 m triangles over 4.8 km round the made-up mission, on
    /// rock (the tallest class) at strengths up to the Options row's 40, the
    /// steepest slope stays under [`MEASURED_CAP_DEGREES`], the rises at
    /// [`FIXED_RISE`] included. And the control: the same ground with the
    /// starting 100 m rise (`Relief::with_rise`) breaks it, so the width is
    /// what holds it.
    #[test]
    fn recipe_4_holds_its_measured_cap_through_its_rise() {
        let inputs = scene_inputs();
        let cap = MEASURED_CAP_DEGREES;
        let window = |relief: &Relief| {
            degrees(steepest_slope(
                relief, 0.0, -280_000.0, 480_000.0, 200_000.0, 400.0,
            ))
        };
        for scale in [1.0, 20.0, 40.0] {
            let relief = recipe_4("sig2scn1", GroundClass::Rock, scale, &inputs);
            let steepest = window(&relief);
            println!("recipe 4, rock at {scale}: steepest {steepest:.1}°");
            assert!(
                steepest <= cap,
                "rock at {scale}: {steepest:.1}° over {cap}°"
            );
        }
        let narrow = Relief::with_rise(
            "sig2scn1",
            &ReliefParams {
                class: GroundClass::Rock,
                scale: 40.0,
                recipe: Recipe::V4,
                ..ReliefParams::default()
            },
            &inputs,
            MaskRules::V1.falloff,
        );
        assert_eq!(narrow.falloff(), MaskRules::V1.falloff);
        let steepest = window(&narrow);
        println!("control, a 100 m rise at rock 40: steepest {steepest:.1}°");
        assert!(steepest > cap, "the control stayed at {steepest:.1}°");
    }

    fn recipe_5(
        scene: &str,
        class: GroundClass,
        scale: f64,
        features: Features,
        inputs: &MaskInputs,
    ) -> Relief {
        Relief::new(
            scene,
            &ReliefParams {
                class,
                scale,
                recipe: Recipe::V5,
                features,
                ..ReliefParams::default()
            },
            inputs,
        )
    }

    /// **Recipe 5 is recipe 4 with the features added** (R8): every height
    /// is recipe 4's plus [`PlayFeatures::at`], to the bit; within every
    /// clearing of the made-up mission it is recipe 4's exactly; the
    /// features reach the play area recipe 4 holds flat; and the arenas and
    /// the stations stay flat.
    #[test]
    fn recipe_5_is_recipe_4_with_the_features() {
        let inputs = scene_inputs();
        let five = recipe_5(
            "sig2scn1",
            GroundClass::Dirt,
            20.0,
            Features::DEFAULT,
            &inputs,
        );
        let four = recipe_4("sig2scn1", GroundClass::Dirt, 20.0, &inputs);
        let features = five.features().expect("recipe 5 has features");
        assert_eq!(features.height(), 2_000.0, "a quarter of 80 m");
        assert_eq!(five.amplitude(), four.amplitude());
        assert_eq!(five.peak_amplitude(), four.peak_amplitude() + 2_000.0);
        assert!(four.features().is_none());
        let mut in_play = 0;
        for i in 0..200 {
            for j in 0..120 {
                let (x, z) = (
                    100_000.0 + f64::from(i) * 503.0,
                    -100_000.0 + f64::from(j) * 997.0,
                );
                let (h5, h4) = (five.height(x, z), four.height(x, z));
                let on = features.at(x, z);
                let expected = if on == 0.0 {
                    h4
                } else {
                    h4 + on * (1.0 - FEATURES_BEYOND * four.mask(x, z))
                };
                assert_eq!(h5.to_bits(), expected.to_bits());
                if four.mask(x, z) < 0.1 && h5 != h4 {
                    in_play += 1;
                }
            }
        }
        assert!(
            in_play > 1_000,
            "the features reach the play area: {in_play}"
        );
        // The clearings: the spawns, the marker, the box, the road.
        for (x, z) in [
            (130_000.0, -45_000.0),
            (131_500.0, -42_100.0),
            (175_000.0, -27_100.0),
            (161_000.0, -40_000.0),
            (163_500.0 + 990.0, -40_000.0),
            (170_000.0, -58_000.0),
            (170_000.0, -57_000.0 + 490.0),
        ] {
            assert_eq!(five.height(x, z).to_bits(), four.height(x, z).to_bits());
            assert_eq!(features.at(x, z).to_bits(), 0, "({x}, {z})");
        }
        for scene in ["sol5scn1", "spa1scn1"] {
            let held = recipe_5(scene, GroundClass::Rock, 20.0, Features::DEFAULT, &inputs);
            assert!(held.held_flat().is_some());
            assert_eq!(held.peak_amplitude(), 0.0);
            assert_eq!(held.height(150_000.0, 30_000.0).to_bits(), 0);
        }
    }

    /// **Recipe 5's golden values** (R8), recorded from this implementation
    /// on 2026-10-17 and pinned to the bit: grass at 400 units and strength
    /// 20, at the golden points in open ground and through the made-up
    /// mission's clearings, at the default levers.
    #[test]
    fn golden_recipe_5() {
        let at = |inputs: &MaskInputs| {
            Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Grass,
                    classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
                    scale: 20.0,
                    recipe: Recipe::V5,
                    features: Features::DEFAULT,
                },
                inputs,
            )
        };
        let open = at(&MaskInputs::default());
        let masked = at(&scene_inputs());
        let heights: Vec<u64> = GOLDEN_POINTS
            .iter()
            .map(|(x, z)| open.height(*x, *z).to_bits())
            .collect();
        let falloff: Vec<u64> = GOLDEN_RECIPE_5_POINTS
            .iter()
            .map(|(x, z)| masked.height(*x, *z).to_bits())
            .collect();
        println!("recipe 5 open {heights:#018x?}");
        println!("recipe 5 masked {falloff:#018x?}");
        assert_eq!(heights, GOLDEN_RECIPE_5_OPEN.to_vec());
        assert_eq!(falloff, GOLDEN_RECIPE_5_MASKED.to_vec());
    }

    /// Points through the made-up mission's play area: in the envelope by
    /// the sheet, where the limiter bends, in the envelope west of the route,
    /// and in open ground between the marker and the road.
    const GOLDEN_RECIPE_5_POINTS: [(f64, f64); 6] = [
        (102_000.0, -83_500.0),
        (101_000.0, -81_300.0),
        (115_000.0, -1_000.0),
        (114_000.0, 100.0),
        (115_000.0, -2_100.0),
        (180_000.0, -45_000.0),
    ];
    const GOLDEN_RECIPE_5_OPEN: [u64; 6] = [
        0x40a5_07a8_35f6_2926,
        0x40a7_67d5_166c_9b61,
        0x40a0_d6f7_5911_840d,
        0xc07d_8f74_6829_3ad0,
        0x4073_b70c_d98f_7224,
        0x40a7_a128_4db9_35bd,
    ];
    const GOLDEN_RECIPE_5_MASKED: [u64; 6] = [
        0xc023_12b5_8369_bd34,
        0xc010_ee51_4708_8194,
        0x406e_d515_a167_1d77,
        0x406c_b744_223a_67dc,
        0x406e_3804_36e6_61f6,
        0x4042_82a4_a0ed_49bb,
    ];

    /// The steepest 4 m triangle of recipe 5 over the made-up mission's
    /// window, and the steepest where recipe 4 holds the ground flat (the
    /// play area, where only the features and their envelope rise).
    fn recipe_5_slopes(relief: &Relief) -> (f64, f64) {
        let four = Relief::new(
            "sig2scn1",
            &ReliefParams {
                recipe: Recipe::V4,
                ..ReliefParams::default()
            },
            &scene_inputs(),
        );
        let (x0, z0, x1, z1, step) = (0.0, -280_000.0, 480_000.0, 200_000.0, 400.0);
        let nx = ((x1 - x0) / step) as usize + 1;
        let nz = ((z1 - z0) / step) as usize + 1;
        let row = |j: usize| -> Vec<(f64, bool)> {
            let z = z0 + j as f64 * step;
            (0..nx)
                .map(|i| {
                    let x = x0 + i as f64 * step;
                    (relief.height(x, z), four.mask(x, z) < 0.1)
                })
                .collect()
        };
        let (mut steepest, mut in_play): (f64, f64) = (0.0, 0.0);
        let mut near = row(0);
        for j in 1..nz {
            let far = row(j);
            for i in 0..nx - 1 {
                let (a, b, c, d) = (near[i].0, near[i + 1].0, far[i].0, far[i + 1].0);
                let play = near[i].1 && near[i + 1].1 && far[i].1 && far[i + 1].1;
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    let slope = (sx * sx + sz * sz).sqrt();
                    steepest = steepest.max(slope);
                    if play {
                        in_play = in_play.max(slope);
                    }
                }
            }
            near = far;
        }
        (degrees(steepest), degrees(in_play))
    }

    /// **Recipe 5's measured caps, held** (R8): on the simulation's 4 m
    /// triangles over the made-up mission's 4.8 km, on dirt and rock at the
    /// Options row's strengths and at the levers' corners, the whole ground
    /// stays under [`MEASURED_CAP_DEGREES`] (35°, the AI's 40° less five)
    /// and the play area recipe 4 holds flat under the features' own
    /// [`crate::features::SLOPE_TAN`] (30°) and a measuring margin.
    #[test]
    fn recipe_5_holds_its_measured_caps() {
        let inputs = scene_inputs();
        for class in [GroundClass::Dirt, GroundClass::Rock] {
            for scale in [5.0, 20.0, 40.0] {
                for features in [
                    Features::DEFAULT,
                    Features {
                        size: 4.0,
                        sharpness: 1.0,
                        density: 1.0,
                        ..Features::DEFAULT
                    },
                    Features {
                        size: 0.25,
                        sharpness: 0.0,
                        density: 1.0,
                        ..Features::DEFAULT
                    },
                ] {
                    let relief = recipe_5("sig2scn1", class, scale, features, &inputs);
                    let (steepest, in_play) = recipe_5_slopes(&relief);
                    println!(
                        "{} at {scale}, levers {features}: steepest {steepest:.1}°, play area {in_play:.1}°, features {:?} m, breadth {:.2}",
                        class.name(),
                        relief.features().map(|f| f.height() / 100.0),
                        relief.features().map_or(0.0, PlayFeatures::breadth),
                    );
                    assert!(steepest <= MEASURED_CAP_DEGREES, "{steepest:.1}°");
                    assert!(in_play <= 31.0, "{in_play:.1}°");
                }
            }
        }
    }

    fn recipe_6(
        scene: &str,
        class: GroundClass,
        scale: f64,
        features: Features,
        inputs: &MaskInputs,
    ) -> Relief {
        Relief::new(
            scene,
            &ReliefParams {
                class,
                scale,
                recipe: Recipe::V6,
                features,
                ..ReliefParams::default()
            },
            inputs,
        )
    }

    /// **Recipe 6 is recipe 5 with the cliffs added** (R9): every height is
    /// recipe 5's plus [`Relief::cliff_height`], to the bit, and recipe 5's
    /// own wherever the cliffs are zero; within every clearing of the
    /// made-up mission it is recipe 5's (and 4's) exactly; cliffs stand in
    /// its open ground; and the arenas and the stations stay flat.
    #[test]
    fn recipe_6_is_recipe_5_with_the_cliffs() {
        let inputs = scene_inputs();
        let six = recipe_6(
            "sig2scn1",
            GroundClass::Dirt,
            20.0,
            Features::DEFAULT,
            &inputs,
        );
        let five = recipe_5(
            "sig2scn1",
            GroundClass::Dirt,
            20.0,
            Features::DEFAULT,
            &inputs,
        );
        let cliffs = six.cliffs().expect("recipe 6 has cliffs");
        assert!(five.cliffs().is_none());
        assert_eq!(cliffs.height(), 1_500.0, "three quarters of 20 m");
        assert_eq!(six.peak_amplitude(), five.peak_amplitude() + 1_500.0);
        let (mut raised, mut same) = (0, 0);
        for i in 0..200 {
            for j in 0..120 {
                let (x, z) = (
                    100_000.0 + f64::from(i) * 503.0,
                    -100_000.0 + f64::from(j) * 997.0,
                );
                let (h6, h5) = (six.height(x, z), five.height(x, z));
                let cliff = six.cliff_height(x, z);
                let expected = if cliff == 0.0 { h5 } else { h5 + cliff };
                assert_eq!(h6.to_bits(), expected.to_bits(), "({x}, {z})");
                raised += usize::from(cliff != 0.0);
                same += usize::from(cliff == 0.0);
            }
        }
        assert!(
            raised > 1_000 && same > 1_000,
            "{raised} raised, {same} not"
        );
        for (x, z) in [
            (130_000.0, -45_000.0),
            (131_500.0, -42_100.0),
            (175_000.0, -27_100.0),
            (161_000.0, -40_000.0),
            (163_500.0 + 990.0, -40_000.0),
            (170_000.0, -58_000.0),
            (170_000.0, -57_000.0 + 490.0),
        ] {
            assert_eq!(six.height(x, z).to_bits(), five.height(x, z).to_bits());
            assert_eq!(six.cliff_height(x, z).to_bits(), 0, "({x}, {z})");
        }
        for scene in ["sol5scn1", "spa1scn1"] {
            let held = recipe_6(scene, GroundClass::Rock, 20.0, Features::DEFAULT, &inputs);
            assert!(held.held_flat().is_some());
            assert_eq!(held.peak_amplitude(), 0.0);
            assert_eq!(held.height(150_000.0, 30_000.0).to_bits(), 0);
        }
    }

    /// **Recipe 6's golden values** (R9), recorded from this implementation
    /// on 2026-10-18 and pinned to the bit: grass at 400 units and strength
    /// 20 at the default levers, at points on a cliff's riser, on its
    /// terrace and below it in open ground, and through the made-up
    /// mission's clearings and their reach.
    #[test]
    fn golden_recipe_6() {
        let at = |inputs: &MaskInputs| {
            Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Grass,
                    classes: ClassTable::FLAT.with(GroundClass::Grass, 400.0),
                    scale: 20.0,
                    recipe: Recipe::V6,
                    features: Features::DEFAULT,
                },
                inputs,
            )
        };
        let open = at(&MaskInputs::default());
        let masked = at(&scene_inputs());
        let heights: Vec<u64> = GOLDEN_RECIPE_6_POINTS
            .iter()
            .map(|(x, z)| open.height(*x, *z).to_bits())
            .collect();
        let falloff: Vec<u64> = GOLDEN_RECIPE_6_POINTS
            .iter()
            .map(|(x, z)| masked.height(*x, *z).to_bits())
            .collect();
        let cliffs: Vec<f64> = GOLDEN_RECIPE_6_POINTS
            .iter()
            .map(|(x, z)| open.cliff_height(*x, *z) / 100.0)
            .collect();
        println!("recipe 6 cliffs (m) {cliffs:.3?}");
        let field = open.cliffs().expect("recipe 6");
        let steps: Vec<[f64; 2]> = GOLDEN_RECIPE_6_POINTS
            .iter()
            .map(|(x, z)| [field.step(*x, *z), field.presence(*x, *z)])
            .collect();
        println!("recipe 6 step, presence {steps:.3?}");
        println!("recipe 6 open {heights:#018x?}");
        println!("recipe 6 masked {falloff:#018x?}");
        assert_eq!(heights, GOLDEN_RECIPE_6_OPEN.to_vec());
        assert_eq!(falloff, GOLDEN_RECIPE_6_MASKED.to_vec());
    }

    const GOLDEN_RECIPE_6_POINTS: [(f64, f64); 6] = [
        (102_000.0, -83_500.0),
        (115_000.0, -1_000.0),
        (180_000.0, -45_000.0),
        (164_677.0, -12_000.0),
        (25_600.0, 51_200.0),
        (228_725.0, -1_000.0),
    ];
    const GOLDEN_RECIPE_6_OPEN: [u64; 6] = [
        0x40ad_eea1_45d6_e4e9,
        0x40b1_1000_d415_deda,
        0x40b0_8127_ca06_4410,
        0x40ac_8ef7_5911_840d,
        0x40b1_ac94_26dc_9ade,
        0x40a1_1da5_d9c8_a628,
    ];
    const GOLDEN_RECIPE_6_MASKED: [u64; 6] = [
        0xc023_12b5_8369_bd34,
        0x406e_d515_a167_1d77,
        0x4049_bce9_8675_acbb,
        0x407c_ad74_900a_b112,
        0x40b1_ac94_26dc_9ade,
        0x40a1_13e5_f569_9cca,
    ];

    /// The steepest 4 m triangle of `relief` over the made-up mission's
    /// window where no corner lies on a cliff's riser (the terrace's step
    /// saturated, and the same, at every corner), and the share of triangles past 45° (the
    /// simulation's ground contact) anywhere.
    fn recipe_6_slopes(relief: &Relief) -> (f64, f64, f64) {
        let cliffs = relief.cliffs().expect("recipe 6");
        let (x0, z0, x1, z1, step) = (0.0, -280_000.0, 480_000.0, 200_000.0, 400.0);
        let nx = ((x1 - x0) / step) as usize + 1;
        let nz = ((z1 - z0) / step) as usize + 1;
        let row = |j: usize| -> Vec<(f64, f64)> {
            let z = z0 + j as f64 * step;
            (0..nx)
                .map(|i| {
                    let x = x0 + i as f64 * step;
                    (relief.height(x, z), cliffs.step(x, z))
                })
                .collect()
        };
        let (mut steepest, mut off_risers): (f64, f64) = (0.0, 0.0);
        let (mut past, mut cells) = (0_usize, 0_usize);
        let mut near = row(0);
        for j in 1..nz {
            let far = row(j);
            for i in 0..nx - 1 {
                let (a, b, c, d) = (near[i].0, near[i + 1].0, far[i].0, far[i + 1].0);
                // Off a riser only where the four corners' steps are
                // saturated and the same: a riser may pass between two
                // samples on either side of it.
                let first = near[i].1;
                let riser = !(first == 0.0 || first == 1.0)
                    || [near[i + 1].1, far[i].1, far[i + 1].1]
                        .iter()
                        .any(|s| *s != first);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    let slope = (sx * sx + sz * sz).sqrt();
                    steepest = steepest.max(slope);
                    if !riser {
                        off_risers = off_risers.max(slope);
                    }
                    past += usize::from(slope > 1.0);
                    cells += 1;
                }
            }
            near = far;
        }
        (
            degrees(steepest),
            degrees(off_risers),
            past as f64 / cells as f64,
        )
    }

    /// **Recipe 6 cuts cliffs and keeps the rest walkable** (R9): on the
    /// simulation's 4 m triangles over the made-up mission's 4.8 km, on dirt
    /// and rock at strength 20 and at the cliffs' levers' corners, its risers
    /// stand past 45° (the ground contact; 40° is the AI's walkable limit) in
    /// a small share of the ground, and off the risers the ground stays under
    /// the measured cap ([`MEASURED_CAP_DEGREES`], 35°) at the default height:
    /// the terrace's own presence and the clearings' reach add little where
    /// they lift it. At twice the height (the lever's top, 30 m cliffs on
    /// dirt) the terrace's slopes double, and the ground off the risers
    /// stays under the AI's walkable 40°. Height 0 is recipe 5 to the bit.
    #[test]
    fn recipe_6_cuts_cliffs_and_keeps_the_rest_walkable() {
        use crate::cliffs::Cliffs;
        let inputs = scene_inputs();
        for class in [GroundClass::Dirt, GroundClass::Rock] {
            for cliffs in [
                Cliffs::DEFAULT,
                Cliffs {
                    height: 1.0,
                    frequency: 1.0,
                    steepness: 0.0,
                },
                Cliffs {
                    height: 1.0,
                    frequency: 0.0,
                    steepness: 1.0,
                },
                Cliffs {
                    height: 2.0,
                    frequency: 1.0,
                    steepness: 0.0,
                },
            ] {
                let features = Features {
                    cliffs,
                    ..Features::DEFAULT
                };
                let relief = recipe_6("sig2scn1", class, 20.0, features, &inputs);
                let (steepest, off_risers, past) = recipe_6_slopes(&relief);
                println!(
                    "{} at 20, cliffs {cliffs}: steepest {steepest:.1}°, off the risers {off_risers:.1}°, past 45° {:.3}% of triangles",
                    class.name(),
                    past * 100.0
                );
                // Every corner stands risers past the ground contact; the
                // defaults' past 60°.
                let least = if cliffs == Cliffs::DEFAULT {
                    60.0
                } else {
                    50.0
                };
                assert!(steepest > least, "{steepest:.1}°");
                assert!(past > 0.0 && past < 0.05, "{past}");
                let cap = if cliffs.height <= 1.0 {
                    MEASURED_CAP_DEGREES
                } else {
                    AI_WALKABLE_DEGREES
                };
                assert!(off_risers <= cap, "{off_risers:.1}°");
            }
        }
        let flat = Features {
            cliffs: Cliffs {
                height: 0.0,
                ..Cliffs::DEFAULT
            },
            ..Features::DEFAULT
        };
        let six = recipe_6("sig2scn1", GroundClass::Dirt, 20.0, flat, &inputs);
        let five = recipe_5("sig2scn1", GroundClass::Dirt, 20.0, flat, &inputs);
        for i in 0..400 {
            let (x, z) = (f64::from(i) * 1_201.0, f64::from(i) * -701.0);
            assert_eq!(six.height(x, z).to_bits(), five.height(x, z).to_bits());
        }
    }

    /// The turned noise's steepest 4 m triangle over 3.2 km of three seeds
    /// stays under [`NOISE_MEASURED_SHARE`] of its proven bound; the
    /// instrument below measures the share over whole floors.
    #[test]
    fn the_turned_noise_stays_under_its_measured_share() {
        for scene in ["sig2scn1", "bet1scn1", "mcc1scn1"] {
            let share = turned_noise_share(scene, 160_000.0, 400.0);
            println!("{scene}: {share:.3} of the bound");
            assert!(share <= NOISE_MEASURED_SHARE, "{scene}: {share}");
            assert!(share > 0.3, "{scene}: the sweep found too little ({share})");
        }
    }

    /// The steepest 4 m triangle of the turned noise at breadth one over a
    /// square of half side `half` round the origin, as a share of
    /// [`noise::gradient_bound`].
    fn turned_noise_share(scene: &str, half: f64, step: f64) -> f64 {
        let seed = hash::seed(scene, RULE_VERSION);
        let n = (2.0 * half / step) as usize + 1;
        let row = |j: usize| -> Vec<f64> {
            let z = -half + j as f64 * step;
            (0..n)
                .map(|i| noise::fbm_turned(seed, -half + i as f64 * step, z, 1.0, 0))
                .collect()
        };
        let mut steepest: f64 = 0.0;
        let mut near = row(0);
        for j in 1..n {
            let far = row(j);
            for i in 0..n - 1 {
                let (a, b, c, d) = (near[i], near[i + 1], far[i], far[i + 1]);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    steepest = steepest.max((sx * sx + sz * sz).sqrt());
                }
            }
            near = far;
        }
        steepest / noise::gradient_bound()
    }

    /// **An instrument**: [`NOISE_MEASURED_SHARE`]'s measurement, the turned
    /// noise's steepest 4 m triangle over the whole floor (12.8 km square)
    /// of 24 scenes. Run with `--release -- --ignored --nocapture`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument; slow in a debug build"]
    fn measure_turned_noise_share() {
        let mut greatest: f64 = 0.0;
        for scene in INSTRUMENT_SCENES {
            let share = turned_noise_share(scene, 640_000.0, 400.0);
            greatest = greatest.max(share);
            println!("{scene}: steepest {share:.4} of the bound");
        }
        println!("greatest share {greatest:.4} (NOISE_MEASURED_SHARE {NOISE_MEASURED_SHARE})");
    }

    /// **An instrument**: recipe 3's slopes per landform over 6.4 km of open
    /// ground of 24 scenes, on rock and dirt at the Options row's strengths,
    /// on 4 m triangles. Run with `--release -- --ignored --nocapture`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument; slow in a debug build"]
    fn measure_recipe_3_by_landform() {
        for class in [GroundClass::Dirt, GroundClass::Rock] {
            for scale in [1.0, 20.0, 30.0, 40.0] {
                let mut all: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
                for scene in INSTRUMENT_SCENES {
                    let relief = regional(scene, class, scale, &MaskInputs::default());
                    let slopes =
                        census(&relief, -320_000.0, -320_000.0, 320_000.0, 320_000.0, 400.0);
                    for (into, from) in all.iter_mut().zip(slopes) {
                        into.extend(from);
                    }
                }
                for list in &mut all {
                    list.sort_by(f64::total_cmp);
                }
                let total: usize = all.iter().map(Vec::len).sum();
                let line: Vec<String> = all
                    .iter()
                    .zip(crate::region::Landform::ALL)
                    .map(|(list, landform)| {
                        format!(
                            "{} {:.2}: p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}",
                            landform.name(),
                            list.len() as f64 / total as f64,
                            percentile(list, 0.5),
                            percentile(list, 0.95),
                            percentile(list, 0.99),
                            percentile(list, 1.0)
                        )
                    })
                    .collect();
                println!("{} at {scale}: {}", class.name(), line.join("; "));
            }
        }
    }

    #[cfg(feature = "instruments")]
    /// Scenes for the instruments: the representative maps and the rest of
    /// the first of each planet's.
    const INSTRUMENT_SCENES: [&str; 24] = [
        "sig2scn1", "lut4scn1", "bet1scn1", "out1scn1", "mcc1scn1", "gra3scn1", "iva1scn1",
        "tra1scn1", "wol1scn1", "med1scn1", "dou1scn1", "rev1scn1", "rog1scn1", "sur1scn1",
        "wou1scn1", "big1scn1", "dom1scn1", "dow2scn1", "mou1scn1", "myb1scn1", "rec1scn1",
        "buz1scn1", "spa1scn1", "sol5scn1",
    ];
}
