//! The recipe: one small JSON file per remade texture, committed, from which
//! [`crate::generate`] makes its maps.
//!
//! A recipe names the original it remakes by its [`TextureKey`], repeats the
//! families table's facts about it (names, family, kind, alpha, broad colour)
//! so a reader need not look them up, and says how to build the new
//! material: a **base** pattern and a stack of **layers**, each a pattern
//! with a colour ramp, a height and a roughness. The vocabulary is small on
//! purpose, so a recipe reads as a description of the material:
//!
//! ```json
//! { "name": "pebbles", "mode": "stack",
//!   "pattern": { "pebbles": { "grid": 24, "per_cell": 3, "radius": [0.12, 0.3] } },
//!   "colours": ["#5d5348", "#8a7f70"], "height": 0.5, "roughness": 0.7 }
//! ```
//!
//! Every distance is in **tile units** (one tile is 1 across) or in cells of
//! a lattice a whole number of cells across, so a recipe means the same
//! picture at 1024 and 2048 texels, and tiles.
//!
//! The format is versioned by [`FORMAT`]; the generator's own version is
//! [`crate::GENERATOR_VERSION`], and [`Recipe::digest`] hashes both with the
//! recipe, so a cache keyed by the digest is invalidated by a change to
//! either.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::families::Family;
use crate::key::TextureKey;

/// The recipe format this crate reads.
pub const FORMAT: u32 = 1;

/// A colour as a recipe writes it, `#rrggbb`, sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hex(pub [u8; 3]);

impl Hex {
    /// The colour as sRGB floats in `[0, 1]`.
    #[must_use]
    pub fn floats(self) -> [f32; 3] {
        self.0.map(|c| f32::from(c) / 255.0)
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Hex> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
        Some(Hex([byte(0)?, byte(2)?, byte(4)?]))
    }
}

impl std::fmt::Display for Hex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }
}

impl Serialize for Hex {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Hex::parse(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("colour {text:?} is not #rrggbb")))
    }
}

/// How the original's alpha is drawn, as the families table records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alpha {
    /// Drawn opaque: the remake's alpha is 255 everywhere.
    Opaque,
    /// Clear or not: the original's mask, upscaled along its edges.
    Keyed,
    /// Graded: the original's alpha, upscaled smoothly.
    Graded,
}

impl Alpha {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Alpha::Opaque => "opaque",
            Alpha::Keyed => "keyed",
            Alpha::Graded => "graded",
        }
    }
}

/// A recipe, as its file holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// [`FORMAT`].
    pub format: u32,
    /// The original's key, 64 hex digits.
    pub key: String,
    /// The original's names, as the families table lists them.
    pub names: Vec<String>,
    /// The family and kind, as the table has them.
    pub family: String,
    #[serde(default)]
    pub kind: String,
    /// What the new material is, in a sentence: the reviewer's summary.
    pub material: String,
    /// Picks this recipe's randomness; changing it reshuffles everything.
    pub seed: u32,
    /// Whether the original's faces tile it. Every pattern is periodic in
    /// any case; this decides whether the post-processing (normals,
    /// occlusion) wraps at the edge or clamps.
    pub tiles: bool,
    /// The original's alpha.
    pub alpha: Alpha,
    /// The broad colour: the generated albedo's mean is scaled to it,
    /// channel by channel, so the remake keeps its original's colour.
    pub colour: Hex,
    /// The tonal range: the standard deviation of the albedo's luma, in
    /// bytes, measured at the original's 128-texel scale. The generator
    /// scales every texel's difference from the mean to reach it before the
    /// colour is matched. Absent, the recipe's own range stands.
    #[serde(default)]
    pub spread: Option<f32>,
    /// How high a height of 1 stands, in tiles: the normal map's strength.
    pub relief: f32,
    /// Crevice shading from the height field.
    #[serde(default)]
    pub occlusion: Occlusion,
    pub base: Base,
    #[serde(default)]
    pub layers: Vec<Layer>,
    /// The layout traced from the original, for the families whose layout
    /// carries meaning (a facade's windows and doors, an insignia's
    /// picture): absent for a free material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<Structure>,
    /// **What glows** (task T3e, ADR 0047 decision 12): the lamps, screens,
    /// light bands and fire the original paints, drawn at a level the
    /// scene's light does not take away. Empty for a surface that only
    /// reflects light, and then left out of the serialisation, so no recipe
    /// without one moved its digest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emission: Vec<Emission>,
    /// Enhanced glass mask and deterministic night-window selection. The new
    /// field changes the recipe digest; recipes without it keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<Windows>,
    /// **A redrawn decal's own outline** (wave 5, P10): where its alpha is
    /// drawn, laid out as shapes measured from the original, so a keyed
    /// decal needs no original at all. Absent, a keyed or graded recipe
    /// carries its original's mask; left out of the serialisation when
    /// absent, so no recipe without one moved its digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout: Option<Cutout>,
}

/// **Where a redrawn decal is painted** ([`Recipe::cutout`]): the alpha is
/// `paint`'s value less `clear`'s, both read at each texel's centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutout {
    /// Where the paint lies: 1 drawn, 0 clear (glyphs, a stencil).
    pub paint: Pattern,
    /// Where the paint has worn through to what lies under it (cracks,
    /// chips), taken away from `paint`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<Pattern>,
}

/// Window regions keep their daytime albedo. Normal alpha carries glass
/// states (255 wall, 128 unlit glass, 0 selected glass). ORM alpha stays lamps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Windows {
    /// Mask packing version; changes the cache identity with the map meaning.
    pub format: u32,
    pub regions: Vec<String>,
    pub lit: f32,
}

/// **One source of light on a texture**: where it is (structure regions, a
/// mask, the lit share of the regions' separate pieces), how strongly it
/// holds against the scene's light, and the colour it lays over the albedo.
///
/// A texel it covers is **drawn at least at `strength` of its full
/// colour, whatever light the scene gives it**, as the original's 8-bit
/// light ramps leave their fixed entries at every level (ADR 0047 decision
/// 11): the albedo is the light's colour, so a lamp painted red glows red.
/// The level is written to the ORM's alpha as `255 - level`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emission {
    /// What the light is, for the reviewer.
    pub name: String,
    /// The regions of the recipe's [`Structure`] it lies in; every texel
    /// when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<String>,
    /// Where inside them it lies, as a layer's mask: a pattern's value
    /// (painted shapes: a lamp, a diffuser), a region's border, or the
    /// height laid so far. Everywhere in its regions when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Mask>,
    /// **The share of the regions' separate pieces that are lit**, `[0, 1]`:
    /// each window of a glass region is a piece (its texels joined in the
    /// original), and this share of them, chosen by the recipe's seed, glows
    /// while the rest stay dark. Every piece when absent. Needs regions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lit: Option<f32>,
    /// The level a covered texel is drawn at whatever the scene's light,
    /// `[0, 1]`: 1 is its full colour (the original's fixed ramp entries).
    #[serde(default = "one")]
    pub strength: f32,
    /// The light's colour, laid over the albedo where it shines (before a
    /// region's own shading, so a screen keeps the original's picture).
    /// Absent, the albedo already is the light's colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Hex>,
}

/// **A structure map traced from the original**: every texel of the original
/// is put in a region (wall, glass, frame, a band, the paint of a letter) by
/// its colour, and the regions are carried to the new size along their
/// outlines. Each region then lays its own paint, height and finish, and a
/// layer can be kept to some regions, so the remake keeps its original's
/// window and door rhythm, or its picture, while the materials are new.
///
/// The map is made from the player's own original when the maps are made,
/// like a keyed original's mask: the recipe holds only the regions' key
/// colours and, where colour cannot tell them apart, rectangles in the
/// original's texels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    /// How the regions are carried to the new size.
    pub upscale: Upscale,
    /// How a texel's colour is matched to the regions' keys.
    #[serde(default)]
    pub by: Match,
    /// A three by three box blur of the original before its texels are
    /// classified, so a fine pattern (brick and its mortar) reads as one
    /// region: 0 or 1 passes.
    #[serde(default)]
    pub blur: u32,
    /// Passes of a clean-up after classifying: a texel none of whose eight
    /// neighbours shares its region takes the region most of them are in.
    #[serde(default)]
    pub clean: u32,
    /// The width, in tiles, over which a region's height meets its
    /// neighbour's: the reveal of a recess or the edge of a ledge.
    #[serde(default)]
    pub bevel: f32,
    /// A graded original whose alpha is a cut-out (clear or solid but for
    /// its edge texels) is carried as a keyed mask is, along its contour,
    /// rather than interpolated: a decal keeps a crisp edge at 2048.
    #[serde(default)]
    pub cut: bool,
    pub regions: Vec<Region>,
}

/// How a structure map is carried from the original's texels to the new
/// size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Upscale {
    /// Each new texel takes its original texel's region: square corners and
    /// straight edges, for a facade drawn on the texel grid.
    Nearest,
    /// The regions' outlines are followed (each region's signed distance to
    /// its edge, interpolated): for a picture, whose outlines are curves the
    /// texels only approximate.
    Contour,
}

/// How a structure map matches an original texel to a region's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Match {
    /// The nearest colour: for a facade, whose parts differ in tone.
    #[default]
    Colour,
    /// The nearest hue, lightness counting for little: for a shaded picture,
    /// whose dark and light tones of one paint are one region and whose
    /// shading the region's `shade` keeps.
    Hue,
}

/// One region of a structure map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    /// What the region is, for the reviewer and for the layers that name it.
    pub name: String,
    /// The original's colours for this region: each texel of the original
    /// goes to the region with the key nearest its colour (a weathered wall
    /// has several tones). Empty, the region holds only its `areas`.
    #[serde(default)]
    pub keys: Vec<Hex>,
    /// Rectangles of the original's texels, `[x0, y0, x1, y1]` with the far
    /// edges excluded, that are this region whatever their colour; laid in
    /// the order the regions are listed, after the clean-up.
    #[serde(default)]
    pub areas: Vec<[u16; 4]>,
    /// A colour laid flat over the base in this region, before the layers.
    #[serde(default)]
    pub paint: Option<Hex>,
    /// The region's height, added to the height field: below zero a recess,
    /// above a ledge.
    #[serde(default)]
    pub height: f32,
    /// The region's roughness and metal, before the layers.
    #[serde(default)]
    pub roughness: Option<f32>,
    #[serde(default)]
    pub metal: Option<f32>,
    /// How much of the original's own shading inside the region the remake
    /// keeps, `[0, 1]`: its luminance against the region's mean, multiplied
    /// into the colour after the layers. 0 is a new material; near 1 keeps a
    /// painted picture's modelling (an insignia's skull).
    #[serde(default)]
    pub shade: f32,
}

/// Crevice shading: where the height lies below its neighbourhood's mean,
/// occlusion darkens the ORM's red, and `tint` of it darkens the albedo too.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Occlusion {
    /// The neighbourhood's radius, in tiles.
    pub radius: f32,
    /// Occlusion per unit of height below the neighbourhood.
    pub strength: f32,
    /// The share of the occlusion multiplied into the albedo.
    pub tint: f32,
}

impl Default for Occlusion {
    fn default() -> Self {
        Self {
            radius: 0.01,
            strength: 2.0,
            tint: 0.3,
        }
    }
}

/// The ground every layer is laid on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Base {
    pub pattern: Pattern,
    /// The colour ramp the pattern's tone picks from, evenly spaced.
    pub colours: Vec<Hex>,
    /// Height at a pattern value of 1.
    #[serde(default)]
    pub height: f32,
    pub roughness: f32,
    /// How metallic the ground is, `[0, 1]`: the ORM's blue. Absent, 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub metal: f32,
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

/// How a layer is laid over what is already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Mixed in by its value: colour, roughness and height (added).
    Blend,
    /// Solid things lying on the ground (pebbles, blades, plates): drawn
    /// where they stand higher than what is under them, with their own
    /// colour and roughness.
    Stack,
    /// Cut into the ground (cracks): height taken away by the value, the
    /// colour mixed toward the ramp.
    Carve,
}

/// One layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// A label for the reviewer.
    pub name: String,
    pub mode: Mode,
    pub pattern: Pattern,
    /// Where the layer appears; everywhere when absent.
    #[serde(default)]
    pub mask: Option<Mask>,
    /// The colour ramp the pattern's tone picks from. Empty: the layer
    /// changes only height and roughness.
    #[serde(default)]
    pub colours: Vec<Hex>,
    /// How much of the colour the layer lays down, `[0, 1]`.
    #[serde(default = "one")]
    pub opacity: f32,
    /// Height at a pattern value of 1: added (blend), the top of a stacked
    /// thing above the ground's mean, or the depth of a cut.
    #[serde(default)]
    pub height: f32,
    /// The layer's roughness; the ground's is kept when absent.
    #[serde(default)]
    pub roughness: Option<f32>,
    /// The layer's metalness, `[0, 1]`, laid like its roughness: bare steel
    /// showing through worn paint is 1, the paint 0. The ground's is kept
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metal: Option<f32>,
    /// A shared seed: layers naming the same one draw the same randomness,
    /// so a crack layer can follow a plate layer's borders. Absent, each
    /// layer has its own.
    #[serde(default)]
    pub seed: Option<u32>,
    /// The regions of the recipe's [`Structure`] the layer is laid in;
    /// every region when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<String>,
}

fn one() -> f32 {
    1.0
}

/// Where a layer appears: a pattern's value, or the height laid down so
/// far, stepped smoothly from `from` (nothing) to `to` (all). `from` above
/// `to` inverts it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    #[serde(default)]
    pub pattern: Option<Pattern>,
    /// Step over the distance, in tiles, to the nearest edge of the
    /// texel's [`Region`] instead: a frame round a window, grime along a
    /// ledge. Needs a [`Structure`]; not with a pattern.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub border: bool,
    pub from: f32,
    pub to: f32,
    /// A second mask multiplied in: wear only near an edge *and* where a
    /// noise says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub and: Option<Box<Mask>>,
}

/// A pattern: a value in `[0, 1]` and a tone in `[0, 1]` that picks from
/// the layer's colours, at every point of the tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    /// A constant value, tone 0.
    Flat { value: f32 },
    /// Fractal gradient noise; tone is the value.
    Fbm(Fbm),
    /// Ridged fractal noise; tone is the value.
    Ridged(Fbm),
    /// A Voronoi diagram: plates, or the cracks between them.
    Cells(CellsPattern),
    /// Rounded stones scattered on a lattice.
    Pebbles(Pebbles),
    /// Tapered, curved strokes radiating from clumps: grass and needles.
    Blades(Blades),
    /// Wind ripples: a gentle windward rise and a steep lee face.
    Ripples(Ripples),
    /// Lines, rectangles, ellipses and rows of dots laid out on the tile:
    /// seams, ribs, rivets, bores, markings ([`crate::shapes`]).
    Shapes(crate::shapes::Shapes),
    /// Fractal noise stretched along one axis: brushing, grime runs, bands,
    /// rain streaks, wood grain.
    Streaks(crate::shapes::Streaks),
    /// Units laid in courses with joints between: brick, blocks, tiles,
    /// planks, shingles, panels.
    Courses(Courses),
}

/// How each course of a [`Courses`] pattern is shifted along against the
/// one below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bond {
    /// No shift: a grid (tiles, panels).
    #[default]
    Stack,
    /// Every other course shifted half a unit: running bond (brick). The
    /// rows must be even.
    Half,
    /// Each course a third further: shingles, slates. The rows must be a
    /// multiple of three.
    Third,
    /// A shift drawn per course: planks, boards.
    Random,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Courses {
    /// Courses down the tile and units along each, whole numbers so it tiles;
    /// 0 is one unbroken course (or unit) across the tile, with no joint.
    pub rows: u32,
    pub columns: u32,
    #[serde(default)]
    pub bond: Bond,
    /// The joint's half-width, in tiles.
    pub joint: f32,
    /// How far, in tiles, a unit's face rises from the joint to its full
    /// height.
    #[serde(default)]
    pub bevel: f32,
    /// Domain warp, in tiles, so the joints are not ruled lines.
    #[serde(default)]
    pub warp: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fbm {
    /// Cells across the tile at the coarsest octave; a whole number, so it
    /// tiles.
    pub scale: u32,
    #[serde(default = "four")]
    pub octaves: u32,
    #[serde(default = "half")]
    pub gain: f32,
    /// Domain warp, in tiles: the pattern is read at a point pushed about by
    /// a second noise of this strength.
    #[serde(default)]
    pub warp: f32,
    /// Contrast about the middle: values beyond `[0, 1]` are clamped.
    #[serde(default = "one")]
    pub contrast: f32,
}

fn four() -> u32 {
    4
}

fn half() -> f32 {
    0.5
}

/// What a [`CellsPattern`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellsOutput {
    /// 1 inside a plate, falling to 0 at its border over `width` cells; tone
    /// is the plate's identity.
    Plates,
    /// 1 on a border, falling to 0 at `width` cells from it; tone is a fine
    /// noise.
    Edges,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellsPattern {
    pub scale: u32,
    #[serde(default = "one")]
    pub jitter: f32,
    #[serde(default)]
    pub warp: f32,
    pub output: CellsOutput,
    /// The bevel of a plate or the half-width of a crack, in cells.
    pub width: f32,
    /// How much the width wanders along a border, `[0, 1]`.
    #[serde(default)]
    pub wander: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pebbles {
    /// Lattice cells across the tile.
    pub grid: u32,
    /// Candidates per cell.
    pub per_cell: u32,
    /// The share of candidates that exist, `[0, 1]`.
    #[serde(default = "one")]
    pub coverage: f32,
    /// Semi-major axis, in cells, from and to.
    pub radius: [f32; 2],
    /// Minor over major axis, from and to.
    #[serde(default = "round")]
    pub aspect: [f32; 2],
    /// How far the outline wobbles, as a share of the radius.
    #[serde(default)]
    pub roughness: f32,
}

fn round() -> [f32; 2] {
    [0.6, 1.0]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blades {
    pub grid: u32,
    /// Blades per cell.
    pub per_cell: u32,
    /// Length, in cells, from and to; at most 1.
    pub length: [f32; 2],
    /// Width at the root, in cells, from and to.
    pub width: [f32; 2],
    /// Sideways bend at the tip, as a share of the length.
    #[serde(default)]
    pub curve: f32,
    /// How many blades of a cell share one root, `[0, 1]`: 0 scatters them,
    /// 1 grows them all from one clump.
    #[serde(default)]
    pub clump: f32,
    /// A direction every blade leans toward, `[x, y]`, mixed with its own by
    /// `lean`.
    #[serde(default)]
    pub lean: [f32; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ripples {
    /// Crests across the tile along x and along y, whole numbers so it tiles:
    /// `[0, 12]` is twelve crests running across the image.
    pub wave: [i32; 2],
    /// Where the crest sits between troughs, `(0, 1)`: low is a steep
    /// windward face, high a steep lee face.
    #[serde(default = "lee")]
    pub crest: f32,
    /// Domain warp, in tiles, by a noise `warp_scale` cells across.
    #[serde(default)]
    pub warp: f32,
    #[serde(default = "four")]
    pub warp_scale: u32,
}

fn lee() -> f32 {
    0.7
}

/// Why a recipe was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeError(pub String);

impl std::fmt::Display for RecipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecipeError {}

impl Recipe {
    /// Parse and check a recipe file.
    ///
    /// # Errors
    ///
    /// The JSON does not parse into the format, or [`Recipe::check`] refuses
    /// it.
    pub fn parse(text: &str) -> Result<Recipe, RecipeError> {
        let recipe: Recipe =
            serde_json::from_str(text).map_err(|error| RecipeError(error.to_string()))?;
        recipe.check()?;
        Ok(recipe)
    }

    /// The original's key.
    ///
    /// # Panics
    ///
    /// Never on a recipe [`Recipe::check`] passed.
    #[must_use]
    pub fn texture_key(&self) -> TextureKey {
        TextureKey::from_hex(&self.key).expect("a checked recipe has a key")
    }

    /// **Whether making the maps needs the player's original**: for its
    /// mask (a keyed or graded recipe without its own [`Cutout`]) or for its
    /// traced structure. Such maps are traced, never shipped (ADR 0047
    /// decision 7).
    #[must_use]
    pub fn needs_original(&self) -> bool {
        (self.alpha != Alpha::Opaque && self.cutout.is_none()) || self.structure.is_some()
    }

    /// The first name: the label a sheet and a file use.
    #[must_use]
    pub fn name(&self) -> &str {
        self.names.first().map_or("", String::as_str)
    }

    /// The SHA-256 of the generator's version, this format and the recipe
    /// as parsed, written back canonically: the cache key of its maps. A
    /// reformatted file keeps its digest; any change of meaning moves it.
    ///
    /// # Panics
    ///
    /// Never: a parsed recipe serialises.
    #[must_use]
    pub fn digest(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"OpenMercs texgen recipe\0");
        hasher.update(crate::GENERATOR_VERSION.to_le_bytes());
        hasher.update(serde_json::to_vec(self).expect("a recipe serialises"));
        hasher.finalize().into()
    }

    /// Check what the types cannot: the format, the key, the family and
    /// kind, and that every number is in its range.
    ///
    /// # Errors
    ///
    /// The first problem found.
    pub fn check(&self) -> Result<(), RecipeError> {
        let fail = |message: String| Err(RecipeError(message));
        if self.format != FORMAT {
            return fail(format!(
                "format {} (this crate reads {FORMAT})",
                self.format
            ));
        }
        if TextureKey::from_hex(&self.key).is_none() || self.key != self.key.to_ascii_lowercase() {
            return fail(format!("key {:?} is not 64 lowercase hex digits", self.key));
        }
        if self.names.is_empty() || self.names.iter().any(String::is_empty) {
            return fail("no names".into());
        }
        let Some(family) = Family::from_slug(&self.family) else {
            return fail(format!("family {:?}", self.family));
        };
        let kinds = family.kinds();
        if kinds.is_empty() != self.kind.is_empty()
            || (!kinds.is_empty() && !kinds.contains(&self.kind.as_str()))
        {
            return fail(format!("kind {:?} for {}", self.kind, self.family));
        }
        if self.material.trim().is_empty() {
            return fail("no material".into());
        }
        finite(self.relief, 0.0, 1.0, "relief")?;
        if let Some(spread) = self.spread {
            finite(spread, 0.0, 128.0, "spread")?;
        }
        finite(self.occlusion.radius, 0.0, 0.25, "occlusion radius")?;
        finite(self.occlusion.strength, 0.0, 100.0, "occlusion strength")?;
        finite(self.occlusion.tint, 0.0, 1.0, "occlusion tint")?;
        check_pattern(&self.base.pattern, "base")?;
        if self.base.colours.is_empty() {
            return fail("the base has no colours".into());
        }
        finite(self.base.height, -10.0, 10.0, "base height")?;
        finite(self.base.roughness, 0.0, 1.0, "base roughness")?;
        finite(self.base.metal, 0.0, 1.0, "base metal")?;
        for layer in &self.layers {
            let at = format!("layer {:?}", layer.name);
            check_pattern(&layer.pattern, &at)?;
            let mut mask = layer.mask.as_ref();
            while let Some(m) = mask {
                if let Some(pattern) = &m.pattern {
                    check_pattern(pattern, &format!("{at} mask"))?;
                }
                finite(m.from, -100.0, 100.0, "mask from")?;
                finite(m.to, -100.0, 100.0, "mask to")?;
                mask = m.and.as_deref();
            }
            finite(layer.opacity, 0.0, 1.0, &format!("{at} opacity"))?;
            finite(layer.height, -10.0, 10.0, &format!("{at} height"))?;
            if let Some(roughness) = layer.roughness {
                finite(roughness, 0.0, 1.0, &format!("{at} roughness"))?;
            }
            if let Some(metal) = layer.metal {
                finite(metal, 0.0, 1.0, &format!("{at} metal"))?;
            }
            check_structure_use(self.structure.as_ref(), layer, &at)?;
        }
        if let Some(structure) = &self.structure {
            check_structure(structure)?;
        }
        if let Some(windows) = &self.windows {
            if windows.format != 2 {
                return fail("windows mask format must be 2".into());
            }
            finite(windows.lit, 0.0, 1.0, "windows lit")?;
            if windows.regions.is_empty()
                || self.structure.as_ref().is_none_or(|s| {
                    windows
                        .regions
                        .iter()
                        .any(|name| !s.regions.iter().any(|r| &r.name == name))
                })
            {
                return fail("windows require named structure regions".into());
            }
        }
        for (i, emission) in self.emission.iter().enumerate() {
            check_emission(self.structure.as_ref(), emission, i)?;
        }
        if let Some(cutout) = &self.cutout {
            if self.alpha == Alpha::Opaque {
                return fail("a cutout needs a keyed or graded alpha".into());
            }
            check_pattern(&cutout.paint, "cutout paint")?;
            if let Some(clear) = &cutout.clear {
                check_pattern(clear, "cutout clear")?;
            }
        }
        Ok(())
    }

    /// The index of each region an emission source names, as a set of bits:
    /// every region when it names none.
    #[must_use]
    pub fn emission_bits(&self, emission: &Emission) -> u64 {
        match &self.structure {
            Some(structure) if !emission.regions.is_empty() => structure
                .regions
                .iter()
                .enumerate()
                .filter(|(_, region)| emission.regions.contains(&region.name))
                .fold(0, |bits, (i, _)| bits | 1 << i),
            _ => u64::MAX,
        }
    }

    /// The index of each region a layer names, as a set of bits: every
    /// region when it names none.
    #[must_use]
    pub fn region_bits(&self, layer: &Layer) -> u64 {
        let Some(structure) = &self.structure else {
            return u64::MAX;
        };
        if layer.regions.is_empty() {
            return u64::MAX;
        }
        structure
            .regions
            .iter()
            .enumerate()
            .filter(|(_, region)| layer.regions.contains(&region.name))
            .fold(0, |bits, (i, _)| bits | 1 << i)
    }
}

/// The most regions a structure may have: a layer's regions are a 64-bit set.
pub const MOST_REGIONS: usize = 64;

fn check_structure_use(
    structure: Option<&Structure>,
    layer: &Layer,
    at: &str,
) -> Result<(), RecipeError> {
    // A mask and each second mask it multiplies in.
    let mut border = false;
    let mut mask = layer.mask.as_ref();
    while let Some(m) = mask {
        if m.border && m.pattern.is_some() {
            return Err(RecipeError(format!(
                "{at}: a mask steps over a border or a pattern, not both"
            )));
        }
        border |= m.border;
        mask = m.and.as_deref();
    }
    if structure.is_none() && (border || !layer.regions.is_empty()) {
        return Err(RecipeError(format!(
            "{at} names regions or a border and the recipe has no structure"
        )));
    }
    if let Some(structure) = structure {
        for name in &layer.regions {
            if !structure.regions.iter().any(|region| &region.name == name) {
                return Err(RecipeError(format!("{at} names no region {name:?}")));
            }
        }
    }
    Ok(())
}

fn check_emission(
    structure: Option<&Structure>,
    emission: &Emission,
    index: usize,
) -> Result<(), RecipeError> {
    let at = format!("emission {:?}", emission.name);
    if emission.name.trim().is_empty() {
        return Err(RecipeError(format!("emission {index} has no name")));
    }
    finite(emission.strength, 0.0, 1.0, &format!("{at} strength"))?;
    if let Some(lit) = emission.lit {
        finite(lit, 0.0, 1.0, &format!("{at} lit"))?;
        if emission.regions.is_empty() {
            return Err(RecipeError(format!(
                "{at}: a lit share needs the regions whose pieces it lights"
            )));
        }
    }
    // The mask is a layer's mask, and is checked as one.
    let as_layer = Layer {
        name: at.clone(),
        mode: Mode::Blend,
        pattern: Pattern::Flat { value: 1.0 },
        mask: emission.mask.clone(),
        colours: Vec::new(),
        opacity: 1.0,
        height: 0.0,
        roughness: None,
        metal: None,
        seed: None,
        regions: emission.regions.clone(),
    };
    let mut mask = as_layer.mask.as_ref();
    while let Some(m) = mask {
        if let Some(pattern) = &m.pattern {
            check_pattern(pattern, &format!("{at} mask"))?;
        }
        finite(m.from, -100.0, 100.0, "mask from")?;
        finite(m.to, -100.0, 100.0, "mask to")?;
        mask = m.and.as_deref();
    }
    check_structure_use(structure, &as_layer, &at)
}

fn check_structure(structure: &Structure) -> Result<(), RecipeError> {
    let fail = |message: String| Err(RecipeError(format!("structure: {message}")));
    if structure.regions.is_empty() || structure.regions.len() > MOST_REGIONS {
        return fail(format!("1 to {MOST_REGIONS} regions"));
    }
    if structure.blur > 1 || structure.clean > 4 {
        return fail("blur 0 or 1, clean 0 to 4 passes".into());
    }
    finite(structure.bevel, 0.0, 0.25, "structure bevel")?;
    if structure
        .regions
        .iter()
        .all(|region| region.keys.is_empty())
    {
        return fail("no region has a key colour".into());
    }
    for (i, region) in structure.regions.iter().enumerate() {
        let at = format!("region {:?}", region.name);
        if region.name.is_empty() || structure.regions[..i].iter().any(|r| r.name == region.name) {
            return fail(format!("{at} is unnamed or named twice"));
        }
        for area in &region.areas {
            if area[0] >= area[2] || area[1] >= area[3] {
                return fail(format!("{at}: area {area:?} is empty"));
            }
        }
        finite(region.height, -10.0, 10.0, &format!("{at} height"))?;
        finite(region.shade, 0.0, 1.0, &format!("{at} shade"))?;
        if let Some(roughness) = region.roughness {
            finite(roughness, 0.0, 1.0, &format!("{at} roughness"))?;
        }
        if let Some(metal) = region.metal {
            finite(metal, 0.0, 1.0, &format!("{at} metal"))?;
        }
    }
    Ok(())
}

fn finite(value: f32, low: f32, high: f32, what: &str) -> Result<(), RecipeError> {
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(RecipeError(format!(
            "{what} {value} is outside [{low}, {high}]"
        )))
    }
}

/// The finest lattice a pattern may ask for: 4096 cells across, a cell per
/// texel at the highest resolution the remade packages allow.
const MOST_CELLS: u32 = 4096;

fn check_pattern(pattern: &Pattern, at: &str) -> Result<(), RecipeError> {
    let fail = |message: &str| Err(RecipeError(format!("{at}: {message}")));
    let cells = |n: u32, octaves: u32| {
        n >= 1 && u64::from(n) << octaves.saturating_sub(1).min(20) <= u64::from(MOST_CELLS)
    };
    let pair = |p: [f32; 2], low: f32, high: f32| {
        p.iter().all(|v| v.is_finite() && (low..=high).contains(v)) && p[0] <= p[1]
    };
    match pattern {
        Pattern::Flat { value } => finite(*value, 0.0, 1.0, at),
        Pattern::Fbm(fbm) | Pattern::Ridged(fbm) => {
            if !cells(fbm.scale, fbm.octaves) || !(1..=12).contains(&fbm.octaves) {
                return fail("scale and octaves must stay within 4096 cells, 1 to 12 octaves");
            }
            finite(fbm.gain, 0.0, 1.0, at)?;
            finite(fbm.warp, 0.0, 1.0, at)?;
            finite(fbm.contrast, 0.0, 16.0, at)
        }
        Pattern::Cells(c) => {
            if !cells(c.scale, 1) {
                return fail("scale must be 1 to 4096");
            }
            finite(c.jitter, 0.0, 1.0, at)?;
            finite(c.warp, 0.0, 1.0, at)?;
            finite(c.width, 0.0, 1.0, at)?;
            finite(c.wander, 0.0, 1.0, at)
        }
        Pattern::Pebbles(p) => {
            if !cells(p.grid, 1) || !(1..=16).contains(&p.per_cell) {
                return fail("grid 1 to 4096, 1 to 16 per cell");
            }
            if !pair(p.radius, 0.0, 1.0) || !pair(p.aspect, 0.05, 1.0) {
                return fail("radius in [0, 1] cells and aspect in [0.05, 1], each from <= to");
            }
            finite(p.coverage, 0.0, 1.0, at)?;
            finite(p.roughness, 0.0, 0.5, at)
        }
        Pattern::Blades(b) => {
            if !cells(b.grid, 1) || !(1..=32).contains(&b.per_cell) {
                return fail("grid 1 to 4096, 1 to 32 per cell");
            }
            if !pair(b.length, 0.0, 1.0) || !pair(b.width, 0.0, 0.5) {
                return fail("length in [0, 1] cells and width in [0, 0.5], each from <= to");
            }
            finite(b.curve, -1.0, 1.0, at)?;
            finite(b.clump, 0.0, 1.0, at)?;
            for v in b.lean {
                finite(v, -1.0, 1.0, at)?;
            }
            Ok(())
        }
        Pattern::Ripples(r) => {
            if r.wave == [0, 0] || r.wave.iter().any(|w| w.unsigned_abs() > MOST_CELLS) {
                return fail("wave must be non-zero and within 4096 crests");
            }
            finite(r.crest, 0.05, 0.95, at)?;
            finite(r.warp, 0.0, 1.0, at)?;
            if !cells(r.warp_scale, 1) {
                return fail("warp_scale must be 1 to 4096");
            }
            Ok(())
        }
        Pattern::Shapes(shapes) => shapes.check(at),
        Pattern::Streaks(streaks) => streaks.check(at, MOST_CELLS),
        Pattern::Courses(c) => {
            if c.rows > MOST_CELLS || c.columns > MOST_CELLS || c.rows + c.columns == 0 {
                return fail("rows and columns must be 0 to 4096, not both 0");
            }
            let period = match c.bond {
                Bond::Half => 2,
                Bond::Third => 3,
                Bond::Stack | Bond::Random => 1,
            };
            if c.rows % period != 0 {
                return fail("the rows must be a whole number of the bond's repeats");
            }
            finite(c.joint, 0.0, 0.25, at)?;
            finite(c.bevel, 0.0, 0.25, at)?;
            finite(c.warp, 0.0, 1.0, at)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "ground", "kind": "dirt",
        "material": "test soil", "seed": 1, "tiles": true, "alpha": "opaque",
        "colour": "#806040", "relief": 0.01,
        "base": { "pattern": { "fbm": { "scale": 4 } }, "colours": ["#604020", "#a08060"], "roughness": 0.9 }
    }"##;

    #[test]
    fn a_minimal_recipe_parses_with_its_defaults() {
        let recipe = Recipe::parse(MINIMAL).unwrap();
        assert_eq!(recipe.colour, Hex([0x80, 0x60, 0x40]));
        assert_eq!(recipe.occlusion, Occlusion::default());
        assert!(recipe.layers.is_empty());
        let Pattern::Fbm(fbm) = &recipe.base.pattern else {
            panic!("fbm")
        };
        assert_eq!((fbm.octaves, fbm.gain, fbm.contrast), (4, 0.5, 1.0));
    }

    #[test]
    fn unknown_fields_bad_kinds_and_out_of_range_numbers_are_refused() {
        let with = |from: &str, to: &str| Recipe::parse(&MINIMAL.replace(from, to));
        assert!(with("\"seed\": 1", "\"seed\": 1, \"sead\": 2").is_err());
        assert!(with("\"kind\": \"dirt\"", "\"kind\": \"road\"").is_err());
        assert!(with("\"relief\": 0.01", "\"relief\": -1").is_err());
        assert!(with("\"scale\": 4", "\"scale\": 0").is_err());
        assert!(with("\"#806040\"", "\"806040\"").is_err());
        assert!(with("\"format\": 1", "\"format\": 2").is_err());
        assert!(with("\"opaque\"", "\"cloudy\"").is_err());
    }

    /// The digest ignores layout and follows meaning.
    #[test]
    fn the_digest_ignores_whitespace_and_follows_any_change() {
        let a = Recipe::parse(MINIMAL).unwrap().digest();
        let b = Recipe::parse(&MINIMAL.replace("\n        ", " "))
            .unwrap()
            .digest();
        let c = Recipe::parse(&MINIMAL.replace("\"seed\": 1", "\"seed\": 2"))
            .unwrap()
            .digest();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    /// The metal channel and a mask's second mask are optional, and a recipe
    /// that names neither is written back exactly as before they existed, so
    /// its digest (the cache key) does not move.
    #[test]
    fn metal_and_a_second_mask_are_optional_and_keep_old_digests() {
        let plain = serde_json::to_string(&Recipe::parse(MINIMAL).unwrap()).unwrap();
        assert!(
            !plain.contains("metal") && !plain.contains("\"and\""),
            "{plain}"
        );
        let with = |from: &str, to: &str| Recipe::parse(&MINIMAL.replace(from, to));
        let metal = with("\"roughness\": 0.9 }", "\"roughness\": 0.9, \"metal\": 1 }").unwrap();
        assert_eq!(metal.base.metal, 1.0);
        assert!(with("\"roughness\": 0.9 }", "\"roughness\": 0.9, \"metal\": 2 }").is_err());
        let layered = |mask: &str| {
            with(
                "\"roughness\": 0.9 }",
                &format!(
                    r#""roughness": 0.9 }}, "layers": [{{ "name": "wear", "mode": "blend",
                       "pattern": {{ "flat": {{ "value": 1 }} }}, "metal": 1, "mask": {mask} }}]"#
                ),
            )
        };
        let two = layered(r#"{ "from": 0, "to": 1, "and": { "from": 0.2, "to": 0.3 } }"#).unwrap();
        assert!(two.layers[0].mask.as_ref().unwrap().and.is_some());
        assert_eq!(two.layers[0].metal, Some(1.0));
        assert!(layered(r#"{ "from": 0, "to": 1, "and": { "from": 0.2, "to": 300 } }"#).is_err());
    }

    const STRUCTURED: &str = r##"{
        "format": 1,
        "key": "0000000000000000000000000000000000000000000000000000000000000000",
        "names": ["TEST"], "family": "facade",
        "material": "test wall", "seed": 1, "tiles": true, "alpha": "opaque",
        "colour": "#806040", "relief": 0.01,
        "base": { "pattern": { "fbm": { "scale": 4 } }, "colours": ["#604020"], "roughness": 0.9 },
        "layers": [ { "name": "glaze", "mode": "blend", "pattern": { "flat": { "value": 1 } },
                      "regions": ["glass"], "metal": 0.5 } ],
        "structure": { "upscale": "nearest", "regions": [
            { "name": "wall", "keys": ["#806040"] },
            { "name": "glass", "keys": ["#101010"], "areas": [[1, 2, 3, 4]] } ] }
    }"##;

    #[test]
    fn a_structure_parses_and_its_misuses_are_refused() {
        let recipe = Recipe::parse(STRUCTURED).unwrap();
        let structure = recipe.structure.as_ref().unwrap();
        assert_eq!(structure.by, Match::Colour);
        assert_eq!(recipe.region_bits(&recipe.layers[0]), 0b10);
        let with = |from: &str, to: &str| Recipe::parse(&STRUCTURED.replace(from, to));
        assert!(with("\"regions\": [\"glass\"]", "\"regions\": [\"door\"]").is_err());
        assert!(with("[[1, 2, 3, 4]]", "[[3, 2, 3, 4]]").is_err());
        assert!(with("\"name\": \"glass\"", "\"name\": \"wall\"").is_err());
        assert!(with("\"metal\": 0.5", "\"metal\": 1.5").is_err());
        assert!(
            with(
                "\"upscale\": \"nearest\"",
                "\"upscale\": \"nearest\", \"blur\": 2"
            )
            .is_err()
        );
        assert!(
            with("\"keys\": [\"#806040\"]", "\"keys\": []")
                .and_then(|_| with("\"keys\": [\"#101010\"]", "\"keys\": []"))
                .is_ok(),
            "one region with keys is enough"
        );
        let no_keys = STRUCTURED
            .replace("\"keys\": [\"#806040\"]", "\"keys\": []")
            .replace("\"keys\": [\"#101010\"]", "\"keys\": []");
        assert!(Recipe::parse(&no_keys).is_err(), "no region has a key");
        let a_border = "\"pattern\": { \"flat\": { \"value\": 1 } },";
        let masked = format!(
            "{a_border} \"mask\": {{ \"border\": true, \"pattern\": {{ \"flat\": {{ \"value\": 1 }} }}, \"from\": 0, \"to\": 1 }},"
        );
        assert!(with(a_border, &masked).is_err(), "a border and a pattern");
        let unstructured = |text: &str| {
            let start = text.find(",\n        \"structure\"").unwrap();
            format!("{}\n    }}", &text[..start])
        };
        assert!(
            Recipe::parse(&unstructured(STRUCTURED)).is_err(),
            "regions without a structure"
        );
        let plain = unstructured(STRUCTURED).replace("\"regions\": [\"glass\"], ", "");
        assert!(Recipe::parse(&plain).is_ok(), "{plain}");
        // A border may be the second mask too, and needs the structure there.
        let second = format!(
            "{a_border} \"mask\": {{ \"from\": 0, \"to\": 1, \"and\": {{ \"border\": true, \"from\": 0, \"to\": 1 }} }},"
        );
        assert!(with(a_border, &second).is_ok(), "a border as a second mask");
        let unbordered = unstructured(&STRUCTURED.replace(a_border, &second))
            .replace("\"regions\": [\"glass\"], ", "");
        assert!(
            Recipe::parse(&unbordered).is_err(),
            "a second mask's border without a structure"
        );
    }

    /// A recipe written before the structure, the courses or the metal
    /// serialises as it did, so the ground recipes keep their digests.
    #[test]
    fn a_recipe_without_the_new_fields_serialises_as_before() {
        let text = serde_json::to_string(&Recipe::parse(MINIMAL).unwrap()).unwrap();
        for field in ["structure", "regions", "metal", "border", "emission"] {
            assert!(!text.contains(field), "{field} in {text}");
        }
        let structured = serde_json::to_string(&Recipe::parse(STRUCTURED).unwrap()).unwrap();
        assert!(!structured.contains("emission"), "{structured}");
    }

    /// **Emission** (T3e): a source parses with its defaults, names regions
    /// the structure has, takes a lit share only with regions, and keeps its
    /// numbers in range; adding one moves the digest.
    #[test]
    fn an_emission_parses_and_its_misuses_are_refused() {
        let with = |emission: &str| {
            Recipe::parse(&STRUCTURED.replace(
                "\"structure\": {",
                &format!("\"emission\": [{emission}],\n        \"structure\": {{"),
            ))
        };
        let lit =
            with(r##"{ "name": "lamps", "regions": ["glass"], "lit": 0.5, "colour": "#ffd080" }"##)
                .unwrap();
        assert_eq!(lit.emission.len(), 1);
        assert_eq!(lit.emission[0].strength, 1.0);
        assert_eq!(lit.emission_bits(&lit.emission[0]), 0b10);
        assert_ne!(lit.digest(), Recipe::parse(STRUCTURED).unwrap().digest());
        let masked = with(
            r#"{ "name": "a lamp", "strength": 0.8, "mask": { "pattern": { "flat": { "value": 1 } }, "from": 0.2, "to": 0.4 } }"#,
        )
        .unwrap();
        assert_eq!(masked.emission_bits(&masked.emission[0]), u64::MAX);
        assert!(with(r#"{ "name": "x", "regions": ["door"] }"#).is_err());
        assert!(
            with(r#"{ "name": "x", "lit": 0.5 }"#).is_err(),
            "a share of nothing"
        );
        assert!(with(r#"{ "name": "x", "strength": 1.5 }"#).is_err());
        assert!(with(r#"{ "name": "x", "regions": ["glass"], "lit": 2 }"#).is_err());
        assert!(with(r#"{ "name": "", "regions": ["glass"] }"#).is_err());
        assert!(
            with(r#"{ "name": "x", "glow": 1 }"#).is_err(),
            "an unknown field"
        );
        let bordered = r#"{ "name": "x", "mask": { "border": true, "from": 0, "to": 1 } }"#;
        assert!(with(bordered).is_ok());
        // A border needs a structure, here as in a layer's mask.
        let plain = MINIMAL.replace(
            "\"relief\": 0.01,",
            &format!("\"relief\": 0.01, \"emission\": [{bordered}],"),
        );
        assert!(Recipe::parse(&plain).is_err());
    }

    #[test]
    fn hex_colours_round_trip() {
        assert_eq!(Hex::parse("#0a0B0c"), Some(Hex([10, 11, 12])));
        assert_eq!(Hex([10, 11, 12]).to_string(), "#0a0b0c");
        assert_eq!(Hex::parse("#0a0b0"), None);
    }
}
