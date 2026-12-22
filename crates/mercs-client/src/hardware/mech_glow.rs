//! **The remade Mechs' own light** (ADR 0233, plan item 4; the owner's glow
//! plan; Enhanced). Built behind levers, all off; after flying them (checklist
//! 3, 2026-12-05) the owner kept **the heat glow (0.2) and the shimmer (0.3)
//! on by default** under one Options row, *Heat glow and shimmer*, in a game
//! played, and **the eyes off**:
//!
//! - **The eyes** ([`EYES_LEVER`]): a subtle glow on every remade chassis's
//!   glass, in its coating's own colour (the player's choice kept) or
//!   [`EYES_COLOUR_LEVER`]'s. The glass is found by one rule from the data:
//!   the archive's windscreen part, the one whose name ends `WINSH`
//!   (`remake::Part::glass`), which every remade package names (all eight
//!   in the tree) and which the device already marks on each corner
//!   (`remade::GLASS`). No chassis is marked by hand. A wreck's eyes are
//!   dark.
//! - **The Atlas's eye dots** ([`EYE_DOTS_LEVER`]): the one exception to the
//!   eyes being off (the owner): a small red point light at the middle of
//!   each of the Atlas's two eye panes, found from its glass
//!   ([`eye_dots_of`]); on in a game played, dark on a wreck.
//! - **The overheat glow** ([`HEAT_LEVER`]): a mild red-orange on the metal,
//!   rising from [`HEAT_FROM_LEVER`]'s share of the heat scale (100, the
//!   recovered HUD's last threshold) to full at 100, on every remade Mech,
//!   the player's and the enemies'. Bare metal (the package's metallic map)
//!   glows fully, painted armour by [`HEAT_PAINT_LEVER`]'s share, the glass
//!   never. A destroyed Mech's heat is latched at its death ([`Latch`]) and
//!   cools over [`COOL_SECONDS`]: a wreck keeps changing (memory
//!   `a-wreck-keeps-taking-damage`).
//! - **The heat shimmer** ([`SHIMMER_LEVER`]): a screen-space offset of the
//!   frame behind and round an overheating Mech, in a soft ellipse over it,
//!   only where the scene lies at or behind the Mech's front and never on
//!   the cockpit's pixels; not round the player's own Mech from the seat;
//!   not for a headset's eyes (no per-eye form).
//!
//! **Where the light goes.** Into the frame, added to the lit colour before
//! the fog (bright texels without bloom); and, where the bloom feeds the
//! effects' glow (`MERCS_BLOOM` on, `MERCS_BLOOM_EFFECTS` not off), the
//! glowing Mechs are drawn again into that glow by a glow-only fragment
//! (`fs_glow`): the glass alone for a Mech that is not hot.
//!
//! **Off** (every lever unset, and the row off or a run under no settings:
//! a self-test, a review, a probe): the remade shader's text is today's
//! ([`patched`] is not applied), no glow is drawn again, no shimmer is
//! asked, and the frame is today's. The draw's block gains one row of
//! zeros (`remade::CONSTANTS`), which the shader does not read then.

use mercs_render::device::Haze;

/// **`MERCS_MECH_EYES=<strength>`**: the eyes' glow, off (unset, `0`, `off`)
/// by default; `0.5`, `1` and `2` the stills' values; held to [`MOST`]. At 1
/// the glass gives [`EYES_RADIANCE`] of linear light in its colour.
pub const EYES_LEVER: &str = "MERCS_MECH_EYES";

/// **`MERCS_MECH_EYES_COLOUR=<r>,<g>,<b>`** (sRGB bytes): one colour for
/// every Mech's eyes instead of each glass's own coating (the default; a
/// clear coating glows its own pale cast). `255,150,60` is the amber
/// coating's.
pub const EYES_COLOUR_LEVER: &str = "MERCS_MECH_EYES_COLOUR";

/// **`MERCS_HEAT_GLOW=<strength>`**: the overheat glow; at 1 a Mech at 100
/// heat gives [`HEAT_RADIANCE`] of linear light in [`HEAT_COLOUR`] on its
/// bare metal. Held to [`MOST`]. Unset, the Options row's (*Heat glow and
/// shimmer*, on by default in a game played: [`DEFAULT_HEAT`]; a self-test
/// or a review none).
pub const HEAT_LEVER: &str = "MERCS_HEAT_GLOW";

/// **`MERCS_HEAT_GLOW_COLOUR=<r>,<g>,<b>`** (sRGB bytes): the overheat
/// glow's colour, [`HEAT_COLOUR`] where unset.
pub const HEAT_COLOUR_LEVER: &str = "MERCS_HEAT_GLOW_COLOUR";

/// **`MERCS_HEAT_GLOW_FROM=<share>`**: the heat's share of 100 where the
/// glow (and the shimmer) begins, [`DEFAULT_FROM`] by default; it eases in
/// to full at 100.
pub const HEAT_FROM_LEVER: &str = "MERCS_HEAT_GLOW_FROM";

/// **`MERCS_HEAT_GLOW_PAINT=<share>`**: how much of the glow painted armour
/// gives against bare metal's, [`DEFAULT_PAINT`] by default (`0`: the bare
/// metal alone, `1`: all the hull alike).
pub const HEAT_PAINT_LEVER: &str = "MERCS_HEAT_GLOW_PAINT";

/// **`MERCS_HEAT_SHIMMER=<strength>`**: the heat shimmer round an
/// overheating Mech; at 1 the frame behind it is moved by up to
/// [`SHIMMER_SHARE`] of the Mech's height on the screen. Held to [`MOST`].
/// Unset, the Options row's, as the glow's ([`DEFAULT_SHIMMER`]).
pub const SHIMMER_LEVER: &str = "MERCS_HEAT_SHIMMER";

/// **`MERCS_ATLAS_EYES=<strength>`**: the Atlas's eye lights, a small red
/// dot at the middle of each of its two eye panes (the owner, checklist 3,
/// 2026-12-05: the eyes off, "The only exception to this should be the
/// glowing red dots at the centre of each eye on the Atlas"; then "New red
/// point lights"). Unset, [`DEFAULT_EYE_DOTS`] in a game played and none in a
/// run under no settings; `0` or `off` none. Held to [`MOST`]. The chassis
/// are [`EYE_DOTS`].
pub const EYE_DOTS_LEVER: &str = "MERCS_ATLAS_EYES";

/// **`MERCS_ATLAS_EYE_SIZE=<share>`**: a dot's radius as a share of its
/// pane's smaller width, [`DEFAULT_EYE_DOT_SIZE`] where unset.
pub const EYE_DOT_SIZE_LEVER: &str = "MERCS_ATLAS_EYE_SIZE";

/// **`MERCS_ATLAS_EYE_INSET=<share>`**: how far each dot is moved from its
/// pane's middle toward the other's, as a share of the way to the middle
/// between them, and then back onto its pane (the panes are slanted),
/// [`DEFAULT_EYE_DOT_INSET`] where unset (`0` each pane's middle).
pub const EYE_DOT_INSET_LEVER: &str = "MERCS_ATLAS_EYE_INSET";

/// **`MERCS_ATLAS_EYE_DROP=<share>`**: how far each dot is moved down, as a
/// share of its pane's height, before it is put back onto its pane,
/// [`DEFAULT_EYE_DOT_DROP`] where unset (`0` none).
pub const EYE_DOT_DROP_LEVER: &str = "MERCS_ATLAS_EYE_DROP";

/// **`MERCS_ATLAS_EYE_COLOUR=<r>,<g>,<b>`** (sRGB bytes): the dots' colour,
/// [`EYE_DOT_COLOUR`] where unset.
pub const EYE_DOT_COLOUR_LEVER: &str = "MERCS_ATLAS_EYE_COLOUR";

/// **`MERCS_ATLAS_EYE_SHAPE=slit|dot`**: the Atlas's eye lights as the
/// owner's design draws them, a slit (the default; checklist 5, 2026-12-06:
/// "make them a bit more like I had originally designed", his
/// `Guess_Who2.png`), or checklist 5's round dot (`dot`, the look before).
pub const EYE_SHAPE_LEVER: &str = "MERCS_ATLAS_EYE_SHAPE";

/// **`MERCS_ATLAS_EYE_LENGTH=<share>`**: a slit's length as a share of its
/// pane's width across, [`DEFAULT_SLIT_LENGTH`] where unset.
pub const SLIT_LENGTH_LEVER: &str = "MERCS_ATLAS_EYE_LENGTH";

/// **`MERCS_ATLAS_EYE_THICKNESS=<share>`**: a slit's thickness as a share of
/// its pane's height, [`DEFAULT_SLIT_THICKNESS`] where unset.
pub const SLIT_THICKNESS_LEVER: &str = "MERCS_ATLAS_EYE_THICKNESS";

/// **`MERCS_ATLAS_EYE_SLANT=<degrees>`**: how far each slit tips down toward
/// the nose, [`DEFAULT_SLIT_SLANT`] where unset; negative tips it up; held
/// to [`MOST_SLANT`] either way.
pub const SLIT_SLANT_LEVER: &str = "MERCS_ATLAS_EYE_SLANT";

/// **`MERCS_ATLAS_EYE_HALO=<share>`**: the soft red round each slit on its
/// pane, as a share of the slit's own light at its edge, [`DEFAULT_SLIT_HALO`]
/// where unset (`0` none).
pub const SLIT_HALO_LEVER: &str = "MERCS_ATLAS_EYE_HALO";

/// The chassis whose eye panes carry the red dots (`remake_mission`'s
/// chassis keys): the Atlas's alone.
pub const EYE_DOTS: [&str; 1] = ["atlas"];

/// The dots' strength in a game played where [`EYE_DOTS_LEVER`] is unset.
pub const DEFAULT_EYE_DOTS: f32 = 1.0;

/// A dot's radius, as a share of its pane's smaller width, where
/// [`EYE_DOT_SIZE_LEVER`] is unset.
pub const DEFAULT_EYE_DOT_SIZE: f32 = 0.12;

/// How far the dots sit in from their panes' middles where
/// [`EYE_DOT_INSET_LEVER`] is unset (the owner, checklist 4, 2026-12-05:
/// "bring them a little bit closer together"; the size 0.12 kept; from the
/// stills of 0 to 0.4, "perhaps inset0.3 and lower them just a little bit as
/// well"): the slant of the Atlas's panes takes back most of the move
/// across, 0.3 moving each dot about 8 of the archive's units in.
pub const DEFAULT_EYE_DOT_INSET: f32 = 0.3;

/// How far the dots sit below their panes' middles where
/// [`EYE_DOT_DROP_LEVER`] is unset, a share of the pane's height (the
/// owner, checklist 4: "lower them just a little bit").
pub const DEFAULT_EYE_DOT_DROP: f32 = 0.08;

/// The dots' colour, sRGB: a lamp red.
pub const EYE_DOT_COLOUR: [u8; 3] = [255, 24, 16];

/// **The owner's design, measured** (`Guess_Who2.png`, 461 by 465: each
/// slit 52 pixels long and about 6 thick in an eye socket about 127 wide,
/// its middle line falling about 5.5 pixels toward the nose, both ends cut
/// on one lean so the top edge sits about 10 pixels outward of the bottom
/// over 8 of height, and a soft red round it fading over about 15 pixels).
/// A slit's length where [`SLIT_LENGTH_LEVER`] is unset: the design's 52 of
/// the socket's 127.
pub const DEFAULT_SLIT_LENGTH: f32 = 0.41;

/// A slit's thickness where [`SLIT_THICKNESS_LEVER`] is unset, a share of
/// its pane's height: the design's length to thickness, about 8 to 1, on
/// the Atlas's panes (118.7 by 75.8 of the vertex space's units: a slit
/// 48.7 long and 6.1 thick).
pub const DEFAULT_SLIT_THICKNESS: f32 = 0.08;

/// How far a slit tips toward the nose where [`SLIT_SLANT_LEVER`] is unset,
/// degrees. The design's line falls 6 degrees (5.5 pixels over 52) seen
/// face on; from a cockpit below the Atlas's head the panes, wrapping back
/// round it, tip a level line up toward the nose (on the review's stills a
/// slant of 6 read -1.4 degrees from 25 m, one of 15 read 4.8 from 17 m).
/// The owner's 20 (2026-12-06, from the stills of 6 to 30: "slant 15 is
/// closer to what we want", then "Go with 20 as the default"), about 19
/// on the screen from 25 m and 13 from 17 m.
pub const DEFAULT_SLIT_SLANT: f32 = 20.0;

/// The slant lever's limit, degrees either way.
pub const MOST_SLANT: f32 = 45.0;

/// The halo's share where [`SLIT_HALO_LEVER`] is unset (0.2 turned the
/// whole pane purple on the stills).
pub const DEFAULT_SLIT_HALO: f32 = 0.1;

/// **The lean of a slit's ends**: the top edge's shift outward against the
/// bottom's, per unit of the slit's thickness (the design's 10 pixels over
/// 8).
pub const SLIT_SHEAR: f32 = 1.2;

/// The halo's fall: its light drops by e over this many of the slit's half
/// thicknesses out from its edge (the design's ~15 pixels to nothing off a
/// half thickness of 3).
pub const SLIT_HALO_FALL: f32 = 2.0;

/// The linear light a dot's middle gives at strength 1, times its colour:
/// over the frame's white, so it reads as a lamp without the bloom.
pub const EYE_DOT_RADIANCE: f32 = 2.0;

/// The strongest any strength lever takes.
pub const MOST: f32 = 4.0;

/// The heat's share where [`HEAT_FROM_LEVER`] is unset: 60, the HUD's
/// yellow band past its middle, well under the shutdown latch's 80.
pub const DEFAULT_FROM: f32 = 0.6;

/// Painted armour's share of the glow where [`HEAT_PAINT_LEVER`] is unset
/// (the owner's 0.1, checklist 3, 2026-12-05; the lane's 0.35 before).
pub const DEFAULT_PAINT: f32 = 0.1;

/// **The glow's strength where the Options row is on** and
/// [`HEAT_LEVER`] unset: the owner's 0.2 (checklist 3, 2026-12-05).
pub const DEFAULT_HEAT: f32 = 0.2;

/// **The shimmer's strength where the Options row is on** and
/// [`SHIMMER_LEVER`] unset: the owner's 0.5 (checklist 6, 2026-12-06: "0.5
/// is good", after flying 0.6; checklist 5 had asked for 0.6, "and it ramps
/// up to its greatest intensity at a heat level of 100", which
/// [`heat_ramp`] does: from [`DEFAULT_FROM`] to full at 100).
pub const DEFAULT_SHIMMER: f32 = 0.5;

/// **`MERCS_BARREL_GLOW=<strength>`**: the glow at the ends of a remade
/// Mech's gun barrels as they heat (`crate::barrels`; the owner, 2026-12-23:
/// "a slight red glow and heat effect to the ends of the barrels that gets
/// more exaggerated with repeated firings"). Held to [`MOST`]. Unset, the
/// Options row's, as the glow's ([`DEFAULT_BARRELS`]).
pub const BARREL_LEVER: &str = "MERCS_BARREL_GLOW";

/// The barrels' glow where the Options row is on and [`BARREL_LEVER`] unset.
pub const DEFAULT_BARRELS: f32 = 1.0;

/// The linear light the tip of a barrel at its hottest gives at strength 1,
/// times its colour; one PPC shot's (`barrels::HEAT_A_PPC`) gives under a
/// tenth of it, the slight glow he asked for, and the rest is for firing
/// without a pause.
pub const BARREL_RADIANCE: f32 = 1.1;

/// **A barrel's colour**, sRGB: a dull red as it warms, toward a bright
/// orange-red at its hottest.
pub const BARREL_COLOURS: [[u8; 3]; 2] = [[255, 46, 14], [255, 118, 44]];

/// The heat scale's top: the recovered HUD's last threshold.
pub const HEAT_SCALE: f32 = 100.0;

/// The linear light the glass gives at strength 1, times its colour.
pub const EYES_RADIANCE: f32 = 0.12;

/// The linear light bare metal gives at 100 heat and strength 1.
pub const HEAT_RADIANCE: f32 = 0.12;

/// **The glow's colour**, sRGB: a red with a hint of orange (the owner,
/// checklist 3: "more of a red with a hint of orange than an amber"; the
/// lane's linear 1, 0.32, 0.06 was an amber, sRGB 255, 154, 69).
/// [`HEAT_COLOUR_LEVER`] over it.
pub const HEAT_COLOUR: [u8; 3] = [255, 72, 24];

/// What the glow-only fragment gives the bloom's glow per unit of the
/// frame's emissive (the bloom multiplies the glow by its effects' gain,
/// 0.5 by default, and its strength, 2 by day and 8 by night).
pub const GLOW_FEED: f32 = 1.0;

/// A wreck's latched heat cools to nothing over this.
pub const COOL_SECONDS: f32 = 8.0;

/// The shimmer's largest offset at strength 1, as a share of the Mech's
/// height on the screen.
pub const SHIMMER_SHARE: f32 = 0.012;

/// The cockpit's slice of the depth range (`main.rs`'s
/// `COCKPIT_DEPTH_RANGE`, a test holds them equal): its pixels never
/// shimmer.
pub const COCKPIT_DEPTH: f32 = 0.01;

/// The most hazes one frame draws (the nearest kept).
pub const MAX_HAZES: usize = 8;

/// The levers, read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levers {
    pub eyes: f32,
    /// One colour for every Mech's eyes, sRGB; `None` each coating's own.
    pub eyes_colour: Option<[u8; 3]>,
    pub heat: f32,
    /// The glow's colour, sRGB.
    pub heat_colour: [u8; 3],
    pub from: f32,
    pub paint: f32,
    pub shimmer: f32,
    /// The Atlas's eye dots' strength ([`EYE_DOTS_LEVER`]).
    pub dots: f32,
    /// A dot's radius as a share of its pane's smaller width.
    pub dot_size: f32,
    /// How far the dots sit in toward each other ([`eye_dots_of`]).
    pub dot_inset: f32,
    /// How far the dots sit below their panes' middles ([`eye_dots_of`]).
    pub dot_drop: f32,
    /// The dots' colour, sRGB.
    pub dot_colour: [u8; 3],
    /// The eye lights drawn as the owner's slits ([`EYE_SHAPE_LEVER`]), or
    /// as round dots.
    pub slit: bool,
    /// A slit's length, a share of its pane's width.
    pub slit_length: f32,
    /// A slit's thickness, a share of its pane's height.
    pub slit_thickness: f32,
    /// The hot gun barrels' glow ([`BARREL_LEVER`]).
    pub barrels: f32,
    /// How far a slit tips down toward the nose, degrees.
    pub slit_slant: f32,
    /// The halo round a slit, a share of its own light.
    pub slit_halo: f32,
}

impl Levers {
    /// Whether the remade shader takes the emissive term ([`patched`]).
    #[must_use]
    pub fn shades(&self) -> bool {
        self.eyes > 0.0 || self.heat > 0.0 || self.dots > 0.0 || self.barrels > 0.0
    }

    /// Whether anything at all is on.
    #[must_use]
    pub fn any(&self) -> bool {
        self.shades() || self.shimmer > 0.0
    }

    /// Whether anything reads a Mech's heat.
    #[must_use]
    pub fn reads_heat(&self) -> bool {
        self.heat > 0.0 || self.shimmer > 0.0
    }
}

/// A strength lever's word: `None`, empty, `off`, `0`, a negative or not a
/// number is off (0); else held to [`MOST`].
#[must_use]
pub fn strength_of(word: Option<&str>) -> f32 {
    word.and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map_or(0.0, |v| v.min(MOST))
}

/// A share lever's word, held to 0..1, `default` where unreadable.
#[must_use]
pub fn share_of(word: Option<&str>, default: f32) -> f32 {
    word.and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(default, |v| v.clamp(0.0, 1.0))
}

/// A colour lever's word: three bytes, `r,g,b`.
#[must_use]
pub fn colour_of(word: Option<&str>) -> Option<[u8; 3]> {
    let parts: Vec<u8> = word?
        .split(',')
        .map(|p| p.trim().parse::<u8>())
        .collect::<Result<_, _>>()
        .ok()?;
    <[u8; 3]>::try_from(parts).ok()
}

/// The levers from a reader of the environment, over the Options row's
/// *Heat glow and shimmer* (`page`: on, off, or `None` for a run that plays
/// under no settings, which draws none): a lever set wins, `0` or `off`
/// included; unset, the row's on gives [`DEFAULT_HEAT`] and
/// [`DEFAULT_SHIMMER`], and any game played the Atlas's eye dots
/// ([`DEFAULT_EYE_DOTS`]).
#[must_use]
pub fn levers_of(get: impl Fn(&str) -> Option<String>, page: Option<bool>) -> Levers {
    let played = page.is_some();
    let page = page.unwrap_or(false);
    let or_page = |name: &str, on: f32| {
        get(name).map_or(if page { on } else { 0.0 }, |word| strength_of(Some(&word)))
    };
    Levers {
        eyes: strength_of(get(EYES_LEVER).as_deref()),
        eyes_colour: colour_of(get(EYES_COLOUR_LEVER).as_deref()),
        heat: or_page(HEAT_LEVER, DEFAULT_HEAT),
        heat_colour: colour_of(get(HEAT_COLOUR_LEVER).as_deref()).unwrap_or(HEAT_COLOUR),
        // Never the whole scale: the ease needs room.
        from: share_of(get(HEAT_FROM_LEVER).as_deref(), DEFAULT_FROM).min(0.95),
        paint: share_of(get(HEAT_PAINT_LEVER).as_deref(), DEFAULT_PAINT),
        shimmer: or_page(SHIMMER_LEVER, DEFAULT_SHIMMER),
        barrels: or_page(BARREL_LEVER, DEFAULT_BARRELS),
        dots: get(EYE_DOTS_LEVER).map_or(if played { DEFAULT_EYE_DOTS } else { 0.0 }, |word| {
            strength_of(Some(&word))
        }),
        dot_size: share_of(get(EYE_DOT_SIZE_LEVER).as_deref(), DEFAULT_EYE_DOT_SIZE),
        dot_inset: share_of(get(EYE_DOT_INSET_LEVER).as_deref(), DEFAULT_EYE_DOT_INSET),
        dot_drop: share_of(get(EYE_DOT_DROP_LEVER).as_deref(), DEFAULT_EYE_DOT_DROP),
        dot_colour: colour_of(get(EYE_DOT_COLOUR_LEVER).as_deref()).unwrap_or(EYE_DOT_COLOUR),
        slit: get(EYE_SHAPE_LEVER).is_none_or(|w| !w.trim().eq_ignore_ascii_case("dot")),
        slit_length: share_of(get(SLIT_LENGTH_LEVER).as_deref(), DEFAULT_SLIT_LENGTH),
        slit_thickness: share_of(get(SLIT_THICKNESS_LEVER).as_deref(), DEFAULT_SLIT_THICKNESS),
        slit_slant: get(SLIT_SLANT_LEVER)
            .and_then(|w| w.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(DEFAULT_SLIT_SLANT, |v| v.clamp(-MOST_SLANT, MOST_SLANT)),
        slit_halo: share_of(get(SLIT_HALO_LEVER).as_deref(), DEFAULT_SLIT_HALO),
    }
}

/// **The Atlas's eye dots' places** (`patched`): the middle of each of its
/// two eye panes in the device's vertex space (the remade model's, as
/// `remake_mission::model_of` gives it), and a dot's radius there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeDots {
    pub centres: [[f32; 3]; 2],
    pub radius: f32,
    /// Each pane's own axes, unit, in the vertex space: across it toward the
    /// other pane, and up it (the vertex space's up laid onto the pane).
    pub across: [[f32; 3]; 2],
    pub up: [[f32; 3]; 2],
    /// Each pane's width along its `across` and height along its `up`.
    pub extents: [[f32; 2]; 2],
}

/// **A slit on the shader's side** ([`EyeDots::slits`]): per pane its
/// middle line's direction toward the nose and the direction across it (up
/// the pane), unit, in the vertex space; half its length and thickness in
/// vertex units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slits {
    pub along: [[f32; 3]; 2],
    pub up: [[f32; 3]; 2],
    pub half_length: f32,
    pub half_thickness: f32,
}

impl EyeDots {
    /// **The slits these panes carry** under `levers` (length and thickness
    /// as shares of the smaller pane's width and height, the two alike;
    /// each tipped down toward the nose by the slant); `None` for dots, or
    /// a slit of no size.
    #[must_use]
    pub fn slits(&self, levers: &Levers) -> Option<Slits> {
        let width = self.extents[0][0].min(self.extents[1][0]);
        let height = self.extents[0][1].min(self.extents[1][1]);
        let half_length = 0.5 * levers.slit_length * width;
        let half_thickness = 0.5 * levers.slit_thickness * height;
        if !levers.slit || half_length <= 0.0 || half_thickness <= 0.0 {
            return None;
        }
        let (sin, cos) = levers.slit_slant.to_radians().sin_cos();
        let mix = |a: [f32; 3], s: f32, b: [f32; 3], t: f32| -> [f32; 3] {
            std::array::from_fn(|k| a[k] * s + b[k] * t)
        };
        Some(Slits {
            along: std::array::from_fn(|i| mix(self.across[i], cos, self.up[i], -sin)),
            up: std::array::from_fn(|i| mix(self.up[i], cos, self.across[i], sin)),
            half_length,
            half_thickness,
        })
    }
}

fn normalized(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (length > 1e-6).then(|| v.map(|c| c / length))
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(u: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// **A pane's own axes and extents** about its `centre`: its facing the
/// triangles' area-weighted normal (each turned to agree with the sum so
/// far, whatever its winding), up the vertex space's up laid onto it,
/// across it toward `toward`; the width and height its corners span along
/// them. `None` for a pane facing straight up or down.
fn pane_axes(
    pane: &[[[f32; 3]; 3]],
    centre: [f32; 3],
    toward: [f32; 3],
) -> Option<([f32; 3], [f32; 3], [f32; 2])> {
    let mut normal = [0.0f32; 3];
    for [a, b, c] in pane {
        let u = std::array::from_fn(|k| b[k] - a[k]);
        let v = std::array::from_fn(|k| c[k] - a[k]);
        let n = cross3(u, v);
        let sign = if dot3(n, normal) < 0.0 { -1.0 } else { 1.0 };
        normal = std::array::from_fn(|k| normal[k] + sign * n[k]);
    }
    let normal = normalized(normal)?;
    let y = [0.0, 1.0, 0.0];
    let up = normalized(std::array::from_fn(|k| y[k] - normal[k] * normal[1]))?;
    let mut across = normalized(cross3(up, normal))?;
    let to: [f32; 3] = std::array::from_fn(|k| toward[k] - centre[k]);
    if dot3(across, to) < 0.0 {
        across = across.map(|c| -c);
    }
    let span = |axis: [f32; 3]| {
        let (lo, hi) = pane
            .iter()
            .flatten()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                let s = dot3(std::array::from_fn(|k| p[k] - centre[k]), axis);
                (lo.min(s), hi.max(s))
            });
        hi - lo
    };
    Some((across, up, [span(across), span(up)]))
}

/// **The dots' places from the glass** (its triangles' corners in vertex
/// space): the panes parted across the glass's middle in `x` (the Atlas's
/// two eye panes, mirrored either side), each pane's middle its triangles'
/// centroid weighed by their area (on the pane where it is flat), the
/// radius `size` of the smaller of the panes' widths across and up. Then
/// each moved `inset` of the way toward the middle between the two and
/// `drop` of its pane's height down, and put back on its own pane, at the
/// pane's nearest point (a slanted pane leaves a point moved across it
/// behind the glass). `None` unless both sides hold
/// a triangle of some area and the two stand apart (every corner of the one
/// left of every corner of the other): one pane parted down its own middle
/// is not two.
#[must_use]
pub fn eye_dots_of(
    triangles: &[[[f32; 3]; 3]],
    size: f32,
    inset: f32,
    drop: f32,
) -> Option<EyeDots> {
    let (lo, hi) = triangles
        .iter()
        .flatten()
        .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p[0]), hi.max(p[0]))
        });
    let middle = (lo + hi) * 0.5;
    let mut centres = [[0.0; 3]; 2];
    let mut widths = f32::MAX;
    let mut spans = [[0.0f32; 2]; 2];
    let mut heights = [0.0f32; 2];
    let mut panes: [Vec<[[f32; 3]; 3]>; 2] = [Vec::new(), Vec::new()];
    for (side, centre) in centres.iter_mut().enumerate() {
        let pane: Vec<_> = triangles
            .iter()
            .filter(|t| {
                let x = (t[0][0] + t[1][0] + t[2][0]) / 3.0;
                (x < middle) == (side == 0)
            })
            .collect();
        panes[side] = pane.iter().map(|t| **t).collect();
        let mut sum = [0.0f64; 3];
        let mut area = 0.0f64;
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in &pane {
            let [a, b, c] = **t;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let weight =
                f64::from((cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt());
            for axis in 0..3 {
                sum[axis] += weight * f64::from(a[axis] + b[axis] + c[axis]) / 3.0;
                for p in [a, b, c] {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
            }
            area += weight;
        }
        if area <= 0.0 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            *centre = sum.map(|s| (s / area) as f32);
        }
        widths = widths.min(max[0] - min[0]).min(max[1] - min[1]);
        spans[side] = [min[0], max[0]];
        heights[side] = max[1] - min[1];
    }
    if spans[0][1] >= spans[1][0] {
        return None;
    }
    let share = inset.clamp(0.0, 1.0);
    let drop = drop.clamp(0.0, 1.0);
    let [a, b] = centres;
    let between: [f32; 3] = std::array::from_fn(|k| (a[k] + b[k]) * 0.5);
    let (across_a, up_a, extents_a) = pane_axes(&panes[0], a, between)?;
    let (across_b, up_b, extents_b) = pane_axes(&panes[1], b, between)?;
    if share > 0.0 || drop > 0.0 {
        for ((centre, pane), height) in centres.iter_mut().zip(&panes).zip(heights) {
            let mut moved: [f32; 3] =
                std::array::from_fn(|k| centre[k] + (between[k] - centre[k]) * share);
            moved[1] -= drop * height;
            *centre = pane
                .iter()
                .map(|t| nearest_on_triangle(moved, *t))
                .min_by(|p, q| distance2(*p, moved).total_cmp(&distance2(*q, moved)))
                .unwrap_or(moved);
        }
    }
    Some(EyeDots {
        centres,
        radius: widths * size,
        across: [across_a, across_b],
        up: [up_a, up_b],
        extents: [extents_a, extents_b],
    })
}

fn distance2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum()
}

/// **The nearest point to `p` on the triangle `[a, b, c]`** (Ericson's
/// *Real-Time Collision Detection*, 5.1.5): a corner, a point on an edge,
/// or inside.
fn nearest_on_triangle(p: [f32; 3], [a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let at = |s: f32, u: [f32; 3], t: f32, v: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|k| a[k] + s * u[k] + t * v[k])
    };
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), ab, 0.0, ac);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, ab, d2 / (d2 - d6), ac);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return std::array::from_fn(|k| b[k] + w * (c[k] - b[k]));
    }
    let denominator = 1.0 / (va + vb + vc);
    at(vb * denominator, ab, vc * denominator, ac)
}

/// A flight's levers, settled as it is built ([`settle`]).
static SETTLED: std::sync::Mutex<Option<Levers>> = std::sync::Mutex::new(None);

/// [`levers_of`] the environment, over the Options row (`page`).
fn read(page: Option<bool>) -> Levers {
    levers_of(|name| std::env::var(name).ok(), page)
}

/// **A flight's levers, settled as it is built** (`build_mission`, with the
/// Options row the run plays under, `page`): the row changed in flight
/// applies from the next one, since the remade Mechs' shader is patched (or
/// not) as they are uploaded.
pub fn settle(page: Option<bool>) -> Levers {
    let levers = read(page);
    if let Ok(mut settled) = SETTLED.lock() {
        *settled = Some(levers);
    }
    levers
}

/// The levers in force: the flight's ([`settle`]), or before any flight
/// the environment's alone.
#[must_use]
pub fn levers() -> Levers {
    SETTLED
        .lock()
        .ok()
        .and_then(|settled| *settled)
        .unwrap_or_else(|| read(None))
}

/// **How hot a Mech looks**, 0 to 1: nothing under `from` of the scale,
/// easing (a smoothstep) to 1 at the scale's top.
#[must_use]
pub fn heat_ramp(heat: f32, from: f32) -> f32 {
    let t = ((heat / HEAT_SCALE - from) / (1.0 - from).max(0.05)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **The draw's glow row** (the remade block's last, `Draw::glow` in the
/// patched shader): x the heat's glow (its ramp times the strength), y the
/// eyes' strength, z the eye dots' on a chassis that carries them
/// (`dotted`, [`EYE_DOTS`]); the eyes and the dots 0 on a wreck; zero
/// where no lever is on.
#[must_use]
pub fn row(levers: &Levers, ramp: f32, wreck: bool, dotted: bool) -> [f32; 4] {
    [
        levers.heat * ramp,
        if wreck { 0.0 } else { levers.eyes },
        if wreck || !dotted { 0.0 } else { levers.dots },
        0.0,
    ]
}

/// **A destroyed Mech's heat, latched** at the step it was first seen
/// destroyed, by actor.
#[derive(Default, Debug)]
pub struct Latch {
    deaths: std::collections::BTreeMap<usize, (f32, i32)>,
}

impl Latch {
    /// Note actor `index`'s state at `tick`: a first sight of it destroyed
    /// latches `heat`.
    pub fn note(&mut self, index: usize, destroyed: bool, heat: f32, tick: i32) {
        if destroyed {
            self.deaths.entry(index).or_insert((heat, tick));
        }
    }

    /// The heat actor `index` is drawn with: its own while it lives; its
    /// latched heat, cooling to nothing over [`COOL_SECONDS`], once dead
    /// (none where its death was never seen).
    #[must_use]
    pub fn heat(&self, index: usize, live: f32, destroyed: bool, tick: i32, tps: f32) -> f32 {
        if !destroyed {
            return live;
        }
        self.deaths.get(&index).map_or(0.0, |&(heat, at)| {
            #[allow(clippy::cast_precision_loss)]
            let seconds = (tick - at).max(0) as f32 / tps.max(1.0);
            heat * (1.0 - seconds / COOL_SECONDS).clamp(0.0, 1.0)
        })
    }
}

/// **A Mech's haze**, about the eye: the middle of its body and its reach,
/// from its feet (`at`, about the eye) and its height.
#[must_use]
pub fn haze_of(at: [f32; 3], height: f32, strength: f32) -> Option<Haze> {
    if height <= 0.0 || strength <= 0.0 {
        return None;
    }
    // A little over its middle, and past its top, where the air above it
    // rises.
    Some(Haze {
        at: [at[0], at[1] + height * 0.6, at[2]],
        reach: height * 0.75,
        strength,
    })
}

/// **The hazes round a Mech's hot gun barrels** (`crate::barrels`), from
/// their tips about the eye and their heats: the tips of one arm's pair, side
/// by side, share one. The player's own from the seat has them too, his
/// barrels standing ahead of him.
#[must_use]
pub fn barrel_hazes(tips: &[([f32; 3], f32)], strength: f32) -> Vec<Haze> {
    const TOGETHER: f32 = 220.0;
    let mut arms: Vec<([f32; 3], f32, f32)> = Vec::new();
    for &(at, heat) in tips {
        match arms
            .iter_mut()
            .find(|(middle, ..)| distance2(*middle, at) < TOGETHER * TOGETHER)
        {
            Some((middle, most, n)) => {
                *middle = std::array::from_fn(|k| (middle[k] * *n + at[k]) / (*n + 1.0));
                *most = most.max(heat);
                *n += 1.0;
            }
            None => arms.push((at, heat, 1.0)),
        }
    }
    arms.iter()
        .filter(|(_, heat, _)| *heat > 0.0 && strength > 0.0)
        .map(|&([x, y, z], heat, _)| Haze {
            // The hot air rises off them.
            at: [x, y + 30.0, z],
            reach: 90.0 + 110.0 * heat,
            strength: strength * heat,
        })
        .collect()
}

/// **The remade shader with the Mech's own light** (ADR 0233): `Draw` gains
/// its glow row, the lit colour its emissive term before the fog, and
/// `fs_glow` draws the emissive alone for the bloom's glow. `None` where the
/// text has not the lines this stands in for.
#[must_use]
pub fn patched(source: &str, levers: &Levers, dots: Option<EyeDots>) -> Option<String> {
    const DRAW_END: &str = "    hull: vec4<f32>,\n}\n";
    const LIT: &str = "    colour = srgb_encode(worn_colour + embers(damage, in.hull));\n";
    if source.matches(DRAW_END).count() != 1 || source.matches(LIT).count() != 1 {
        return None;
    }
    let colour = levers.eyes_colour.map_or([0.0; 3], |c| c.map(linear));
    let heat_colour = levers.heat_colour.map(linear);
    let dot_colour = levers.dot_colour.map(linear);
    let slits = dots.and_then(|d| d.slits(levers)).unwrap_or(Slits {
        along: [[1.0, 0.0, 0.0]; 2],
        up: [[0.0, 1.0, 0.0]; 2],
        half_length: 0.0,
        half_thickness: 0.0,
    });
    let dots = dots.unwrap_or(EyeDots {
        centres: [[0.0; 3]; 2],
        radius: 0.0,
        across: [[1.0, 0.0, 0.0]; 2],
        up: [[0.0, 1.0, 0.0]; 2],
        extents: [[0.0; 2]; 2],
    });
    let [dot_a, dot_b] = dots.centres;
    let v = |p: [f32; 3]| format!("vec3<f32>({:?}, {:?}, {:?})", p[0], p[1], p[2]);
    let mut out = source
        .replacen(
            DRAW_END,
            "    hull: vec4<f32>,\n    // The Mech's own light (ADR 0233, `mech_glow.rs`): x its heat's\n    // glow, y its eyes' strength, z its eye dots'.\n    glow: vec4<f32>,\n    // Its gun barrels' heat, and their tips at rest (`barrels.rs`).\n    barrel_heat: vec4<f32>,\n    barrel_tips: array<vec4<f32>, 4>,\n}\n",
            1,
        )
        .replacen(
            LIT,
            "    colour = srgb_encode(worn_colour + embers(damage, in.hull) + mech_glow(in.glass, orm.b, geometry, in.position, in.hull));\n",
            1,
        );
    out.push_str(&format!(
        "
// **The Mech's own light** (ADR 0233, `hardware/mech_glow.rs`): the glass's
// glow in its coating's colour (or one for all), and the metal's red-orange
// as the heat nears critical, crawling up the hull; linear light.
const EYES_RADIANCE: f32 = {eyes_radiance:?};
const EYES_OWN: f32 = {eyes_own:?};
const EYES_COLOUR: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});
const HEAT_RADIANCE: f32 = {heat_radiance:?};
const HEAT_COLOUR: vec3<f32> = vec3<f32>({hr:?}, {hg:?}, {hb:?});
const HEAT_PAINT: f32 = {paint:?};
const GLOW_FEED: f32 = {feed:?};
// The Atlas's eye dots (`EyeDots`): each pane's middle in the vertex space,
// the radius there, the colour and the light at the middle.
const DOT_A: vec3<f32> = vec3<f32>({dax:?}, {day:?}, {daz:?});
const DOT_B: vec3<f32> = vec3<f32>({dbx:?}, {dby:?}, {dbz:?});
const DOT_RADIUS: f32 = {dot_radius:?};
const DOT_COLOUR: vec3<f32> = vec3<f32>({dr:?}, {dg:?}, {db:?});
const DOT_RADIANCE: f32 = {dot_radiance:?};
// The owner's slits (`Slits`; a half length of 0 draws the dots): each
// pane's middle line toward the nose and the way up across it, in the
// vertex space; half the length and thickness in vertex units; the ends'
// lean, the halo's share and its fall.
const SLIT_ALONG_A: vec3<f32> = {along_a};
const SLIT_ALONG_B: vec3<f32> = {along_b};
const SLIT_UP_A: vec3<f32> = {up_a};
const SLIT_UP_B: vec3<f32> = {up_b};
const SLIT_HALF_LENGTH: f32 = {half_length:?};
const SLIT_HALF_THICKNESS: f32 = {half_thickness:?};
const SLIT_SHEAR: f32 = {shear:?};
const SLIT_HALO: f32 = {halo:?};
const SLIT_HALO_FALL: f32 = {halo_fall:?};
// A vertex-space point in the hull's frame, as `vs_main` makes `out.hull`
// (the bay's axes, metres: the vertex space's hundredths).
fn dot_hull(v: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(-v.x - draw.hull.x, v.z - draw.hull.y, v.y - draw.hull.z) * 0.01;
}}
// A vertex-space direction in the hull's axes.
fn dir_hull(d: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(-d.x, d.z, d.y);
}}
// One slit's light at `hull`: 1 inside its parallelogram (soft at the
// edge), its halo falling off outside.
fn slit_light(hull: vec3<f32>, middle: vec3<f32>, along: vec3<f32>, up: vec3<f32>) -> f32 {{
    let rel = (hull - dot_hull(middle)) * 100.0;
    let b = dot(rel, dir_hull(up));
    let a = dot(rel, dir_hull(along)) + SLIT_SHEAR * b;
    let out = vec2<f32>(abs(a) - SLIT_HALF_LENGTH, abs(b) - SLIT_HALF_THICKNESS);
    let soft = SLIT_HALF_THICKNESS * 0.4;
    let core = (1.0 - smoothstep(-soft, 0.0, out.x)) * (1.0 - smoothstep(-soft, 0.0, out.y));
    let beyond = length(max(out, vec2<f32>(0.0)));
    let halo = SLIT_HALO * exp(-beyond / (SLIT_HALO_FALL * SLIT_HALF_THICKNESS));
    return max(core, halo);
}}
// The Atlas's eye lights at `hull`: the slits, or the round dots.
fn eye_light(hull: vec3<f32>) -> f32 {{
    if SLIT_HALF_LENGTH > 0.0 {{
        return max(
            slit_light(hull, DOT_A, SLIT_ALONG_A, SLIT_UP_A),
            slit_light(hull, DOT_B, SLIT_ALONG_B, SLIT_UP_B),
        );
    }}
    if DOT_RADIUS <= 0.0 {{
        return 0.0;
    }}
    let d = min(distance(hull, dot_hull(DOT_A)), distance(hull, dot_hull(DOT_B)));
    let radius = DOT_RADIUS * 0.01;
    return 1.0 - smoothstep(radius * 0.45, radius, d);
}}
// **The gun barrels' ends as they heat** (`crate::barrels`): along each hot
// one back from its tip, further the hotter it is, dull red to orange.
const BARREL_RADIANCE: f32 = {barrel_radiance:?};
const BARREL_WARM: vec3<f32> = {barrel_warm};
const BARREL_HOT: vec3<f32> = {barrel_hot};
fn barrel_glow(hull: vec3<f32>, n: vec3<f32>, from_eye: vec3<f32>) -> vec3<f32> {{
    if all(draw.barrel_heat <= vec4<f32>(0.0)) {{
        return vec3<f32>(0.0);
    }}
    // The rest pose's place in the vertex space, `dot_hull` undone.
    let p = hull * 100.0 + draw.hull.xyz;
    let v = vec3<f32>(-p.x, p.z, p.y);
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {{
        let heat = draw.barrel_heat[i];
        let tip = draw.barrel_tips[i].xyz;
        if heat <= 0.0 || distance(v.xy, tip.xy) > 48.0 {{
            continue;
        }}
        let along = clamp(1.0 - (tip.z - v.z) / mix(60.0, 320.0, heat), 0.0, 1.0);
        let here = heat * along * along;
        light += mix(BARREL_WARM, BARREL_HOT, here) * (BARREL_RADIANCE * here * heat * sqrt(heat));
    }}
    // Dimmer where the metal turns away and mottled a little, so a hot
    // barrel stays round and is not a flat patch of colour.
    var facing = 1.0;
    if dot(n, n) > 0.25 && dot(from_eye, from_eye) > 0.0 {{
        facing = abs(dot(normalize(n), normalize(from_eye)));
    }}
    return light * (0.4 + 0.6 * facing) * (0.78 + 0.22 * wear_noise(hull * 9.0));
}}
fn mech_glow(glass: u32, metal: f32, n: vec3<f32>, p: vec3<f32>, hull: vec3<f32>) -> vec3<f32> {{
    if glass != 0u {{
        var facing = 1.0;
        if dot(n, n) > 0.25 && dot(p, p) > 0.0 {{
            facing = abs(dot(normalize(n), normalize(p)));
        }}
        let colour = mix(EYES_COLOUR, draw.tint.rgb, EYES_OWN);
        var light = colour * (EYES_RADIANCE * draw.glow.y * (0.55 + 0.45 * facing));
        if draw.glow.z > 0.0 {{
            light += DOT_COLOUR * (DOT_RADIANCE * draw.glow.z * eye_light(hull));
        }}
        return light;
    }}
    let barrels = barrel_glow(hull, n, p);
    if draw.glow.x <= 0.0 {{
        return barrels;
    }}
    let crawl = wear_noise(hull * 2.5 - vec3<f32>(0.0, 0.0, 0.4 * draw.hull.w));
    let share = mix(HEAT_PAINT, 1.0, metal) * (0.55 + 0.45 * crawl);
    return barrels + HEAT_COLOUR * (HEAT_RADIANCE * draw.glow.x * share);
}}

// **The Mech's own light alone, for the bloom's glow** (ADR 0233): drawn
// again where the bloom feeds its effects' glow, added there.
@fragment
fn fs_glow(in: Varyings) -> @location(0) vec4<f32> {{
    let orm = textureSample(orm_map, maps, in.uv).rgb;
    let glow = mech_glow(in.glass, orm.b, in.normal, in.position, in.hull);
    return vec4<f32>(min(glow * GLOW_FEED, vec3<f32>(1.0)), 0.0);
}}
",
        eyes_radiance = EYES_RADIANCE,
        eyes_own = if levers.eyes_colour.is_some() {
            0.0f32
        } else {
            1.0
        },
        r = colour[0],
        g = colour[1],
        b = colour[2],
        heat_radiance = HEAT_RADIANCE,
        barrel_radiance = BARREL_RADIANCE * levers.barrels,
        barrel_warm = v(BARREL_COLOURS[0].map(linear)),
        barrel_hot = v(BARREL_COLOURS[1].map(linear)),
        hr = heat_colour[0],
        hg = heat_colour[1],
        hb = heat_colour[2],
        paint = levers.paint,
        feed = GLOW_FEED,
        dax = dot_a[0],
        day = dot_a[1],
        daz = dot_a[2],
        dbx = dot_b[0],
        dby = dot_b[1],
        dbz = dot_b[2],
        dot_radius = dots.radius,
        dr = dot_colour[0],
        dg = dot_colour[1],
        db = dot_colour[2],
        dot_radiance = EYE_DOT_RADIANCE,
        along_a = v(slits.along[0]),
        along_b = v(slits.along[1]),
        up_a = v(slits.up[0]),
        up_b = v(slits.up[1]),
        half_length = slits.half_length,
        half_thickness = slits.half_thickness,
        shear = SLIT_SHEAR,
        halo = levers.slit_halo,
        halo_fall = SLIT_HALO_FALL,
    ));
    Some(out)
}

/// An sRGB byte as linear light.
fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The shimmer's shader.
pub const SHIMMER_SOURCE: &str = include_str!("heat_shimmer.wgsl");

/// The shimmer's uniform block: [`MAX_HAZES`] hazes of two `vec4`s, then
/// the frame's `vec4`.
const TERMS_BYTES: u64 = MAX_HAZES as u64 * 32 + 16;

/// The largest offset, in the scene's pixels.
const MOST_OFFSET: f32 = 8.0;

/// A haze on the screen: its middle and radii in the scene's pixels, the
/// depth of its front, the offset at its strongest in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    middle: [f32; 2],
    radii: [f32; 2],
    front: f32,
    offset: f32,
}

/// **The device's shimmer**: what this frame asked, and the pipeline, made
/// on the first frame that asks.
#[derive(Default)]
pub struct Held {
    asked: Vec<Asked>,
    passes: Option<Passes>,
    started: Option<std::time::Instant>,
}

struct Passes {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    block: wgpu::Buffer,
    sampler: wgpu::Sampler,
}

impl Passes {
    fn new(device: &wgpu::Device) -> Self {
        use crate::hardware::pipeline_cache::CachedPipelines as _;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("heat_shimmer.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHIMMER_SOURCE.into()),
        });
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("heat shimmer"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(TERMS_BYTES),
                    },
                    count: None,
                },
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                texture(2, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("heat shimmer"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("heat shimmer"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: super::FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("heat shimmer"),
            size: TERMS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("heat shimmer"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            pipeline,
            layout,
            block,
            sampler,
        }
    }
}

/// **A haze on the screen** through `clip` (column-major, depth in the
/// viewport's range) in a viewport at `rect` (`x, y, w, h`): `None` behind
/// the eye, round it, or wholly off the viewport.
fn on_screen(clip: &[f32; 16], rect: [f32; 4], haze: &Haze) -> Option<Asked> {
    let project = |p: [f32; 3]| -> [f32; 4] {
        std::array::from_fn(|r| {
            clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r]
        })
    };
    let distance = haze.at.iter().map(|v| v * v).sum::<f32>().sqrt();
    if distance <= haze.reach * 1.2 || haze.strength <= 0.0 {
        return None;
    }
    let middle = project(haze.at);
    if middle[3] <= 0.0 {
        return None;
    }
    let toward = haze.at.map(|v| v - v / distance * haze.reach);
    let front = project(toward);
    let [x, y, w, h] = rect;
    let middle_px = [
        x + (middle[0] / middle[3] * 0.5 + 0.5) * w,
        y + (0.5 - middle[1] / middle[3] * 0.5) * h,
    ];
    // The reach across and up at the middle's distance, on the screen: the
    // length of the matrix's first two rows, the lens's own scales, which
    // the view's turn does not change (one entry alone carries the heading
    // and the pitch: `clip[0]` is nothing facing along the world's x).
    let row = |r: usize| {
        (clip[r] * clip[r] + clip[4 + r] * clip[4 + r] + clip[8 + r] * clip[8 + r]).sqrt()
    };
    let radii = [
        haze.reach * row(0) / middle[3] * 0.5 * w,
        haze.reach * row(1) / middle[3] * 0.5 * h,
    ];
    if middle_px[0] + radii[0] < x
        || middle_px[0] - radii[0] > x + w
        || middle_px[1] + radii[1] < y
        || middle_px[1] - radii[1] > y + h
        || radii[0] < 1.0
        || radii[1] < 1.0
    {
        return None;
    }
    Some(Asked {
        middle: middle_px,
        radii,
        front: (front[2] / front[3]).clamp(0.0, 1.0),
        offset: (haze.strength * SHIMMER_SHARE * radii[1] * 2.0).min(MOST_OFFSET),
    })
}

impl super::Hardware {
    /// **The shimmer asked for these hazes** in the viewport in force
    /// (`Device::heat_haze`); kept to the frame's end, the nearest
    /// [`MAX_HAZES`].
    pub(super) fn ask_heat_haze(
        &mut self,
        view_projection: mercs_render::math::Mat4,
        hazes: &[Haze],
    ) {
        // Not for a view of two side by side (a headset's eyes): no
        // per-eye form.
        if !self.begun || self.stereo_eye().is_some() {
            return;
        }
        let clip = super::remade::clip_matrix(view_projection, self.viewport.depth_range);
        let r = self.viewport.rect;
        #[allow(clippy::cast_precision_loss)]
        let rect = [r.x as f32, r.y as f32, r.width as f32, r.height as f32];
        // `MERCS_SELFTEST_HAZE` (a self-test's still of one haze): each haze
        // asked, as the shader is given it.
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TRACE.get_or_init(|| std::env::var_os("MERCS_SELFTEST_HAZE").is_some()) {
            for haze in hazes {
                let distance = haze.at.iter().map(|v| v * v).sum::<f32>().sqrt();
                println!(
                    "selftest: heat haze {:.1} m away, reach {:.2} m, in a viewport {rect:?}, the view's clip[0] {:.4} clip[5] {:.4}: {:?}",
                    distance / 100.0,
                    haze.reach / 100.0,
                    clip[0],
                    clip[5],
                    on_screen(&clip, rect, haze)
                );
            }
        }
        self.haze
            .asked
            .extend(hazes.iter().filter_map(|haze| on_screen(&clip, rect, haze)));
        self.haze.asked.sort_by(|a, b| a.front.total_cmp(&b.front));
        self.haze.asked.truncate(MAX_HAZES);
    }

    /// The frame about to begin has asked for no shimmer.
    pub(super) fn forget_heat_haze(&mut self) {
        self.haze.asked.clear();
    }

    /// **The scene shimmered where the frame asked**: the rectangle the
    /// hazes cover copied into the other frame texture, then drawn back over
    /// the current one from that copy, each pixel moved within its haze
    /// where the scene lies at or behind the haze's front and is not the
    /// cockpit's. Its GPU row is its own. Whether it ran.
    pub(super) fn shimmer_finished_scene(&mut self, cockpit_depth: f32) -> bool {
        if self.haze.asked.is_empty() || !self.begun {
            return false;
        }
        let asked = std::mem::take(&mut self.haze.asked);
        if self.passes == 0 || self.pass.commands.len() > 1 {
            self.encode_pass();
        }
        let (width, height) = (self.width.max(1), self.height.max(1));
        #[allow(clippy::cast_precision_loss)]
        let (fw, fh) = (width as f32, height as f32);
        let (mut x0, mut y0, mut x1, mut y1) = (fw, fh, 0.0f32, 0.0f32);
        for a in &asked {
            let margin = a.offset + 2.0;
            x0 = x0.min(a.middle[0] - a.radii[0] - margin);
            y0 = y0.min(a.middle[1] - a.radii[1] - margin);
            x1 = x1.max(a.middle[0] + a.radii[0] + margin);
            y1 = y1.max(a.middle[1] + a.radii[1] + margin);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, y0, x1, y1) = (
            x0.clamp(0.0, fw) as u32,
            y0.clamp(0.0, fh) as u32,
            x1.clamp(0.0, fw).ceil() as u32,
            y1.clamp(0.0, fh).ceil() as u32,
        );
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        if self.haze.passes.is_none() {
            self.haze.passes = Some(Passes::new(&self.gpu.device));
        }
        let seconds = self
            .haze
            .started
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_secs_f32();
        let Some(passes) = &self.haze.passes else {
            return false;
        };
        let mut floats = Vec::with_capacity((TERMS_BYTES / 4) as usize);
        for a in &asked {
            floats.extend([a.middle[0], a.middle[1], a.radii[0], a.radii[1]]);
            floats.extend([a.front, a.offset, 0.0, 0.0]);
        }
        floats.resize(MAX_HAZES * 8, 0.0);
        #[allow(clippy::cast_precision_loss)]
        floats.extend([asked.len() as f32, seconds, cockpit_depth, 0.0]);
        let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.gpu.queue.write_buffer(&passes.block, 0, &bytes);
        let (from, copy) = (self.frames.current, 1 - self.frames.current);
        let group = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("heat shimmer"),
                layout: &passes.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: passes.block.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.frames.views[copy]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&self.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&passes.sampler),
                    },
                ],
            });
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("heat shimmer"),
            });
        self.gpu
            .timer
            .open(&mut encoder, super::gpu_timer::Part::HeatShimmer);
        let origin = wgpu::Origin3d { x: x0, y: y0, z: 0 };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[from],
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[copy],
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: x1 - x0,
                height: y1 - y0,
                depth_or_array_layers: 1,
            },
        );
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("heat shimmer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[from],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = super::pass_census::Pass::new(pass, "heat shimmer pass");
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.set_pipeline(&passes.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.timer.close(&mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.passes += 1;
        true
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn validate(source: &str, what: &str) {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
    }

    const OFF: Levers = Levers {
        eyes: 0.0,
        eyes_colour: None,
        heat: 0.0,
        heat_colour: HEAT_COLOUR,
        from: DEFAULT_FROM,
        paint: DEFAULT_PAINT,
        shimmer: 0.0,
        barrels: 0.0,
        dots: 0.0,
        dot_size: DEFAULT_EYE_DOT_SIZE,
        dot_inset: DEFAULT_EYE_DOT_INSET,
        dot_drop: DEFAULT_EYE_DOT_DROP,
        dot_colour: EYE_DOT_COLOUR,
        slit: true,
        slit_length: DEFAULT_SLIT_LENGTH,
        slit_thickness: DEFAULT_SLIT_THICKNESS,
        slit_slant: DEFAULT_SLIT_SLANT,
        slit_halo: DEFAULT_SLIT_HALO,
    };

    /// Every lever off unless a strength above 0 is given; shares and the
    /// colour as said, or their defaults.
    #[test]
    fn the_levers_read_off_unless_a_strength_is_given() {
        assert_eq!(levers_of(|_| None, None), OFF);
        assert_eq!(
            levers_of(|_| None, Some(false)),
            Levers {
                dots: DEFAULT_EYE_DOTS,
                ..OFF
            },
            "a game played with the row off: the Atlas's dots alone"
        );
        assert!(!OFF.any() && !OFF.shades() && !OFF.reads_heat());
        for off in ["", "0", "off", "-1", "NaN", "x", "inf"] {
            assert_eq!(strength_of(Some(off)), 0.0, "{off}");
        }
        assert_eq!(strength_of(Some(" 0.5 ")), 0.5);
        assert_eq!(strength_of(Some("100")), MOST);
        let on = levers_of(
            |name| {
                Some(
                    match name {
                        EYES_LEVER => "1",
                        EYES_COLOUR_LEVER => "255, 150,60",
                        HEAT_LEVER => "2",
                        HEAT_FROM_LEVER => "1.5",
                        HEAT_PAINT_LEVER => "0",
                        HEAT_COLOUR_LEVER => "200,40,10",
                        EYE_DOT_COLOUR_LEVER => "250,0,0",
                        _ => "0.5",
                    }
                    .to_owned(),
                )
            },
            Some(false),
        );
        assert_eq!(
            on,
            Levers {
                eyes: 1.0,
                eyes_colour: Some([255, 150, 60]),
                heat: 2.0,
                heat_colour: [200, 40, 10],
                from: 0.95,
                paint: 0.0,
                shimmer: 0.5,
                barrels: 0.5,
                dots: 0.5,
                dot_size: 0.5,
                dot_inset: 0.5,
                dot_drop: 0.5,
                dot_colour: [250, 0, 0],
                slit: true,
                slit_length: 0.5,
                slit_thickness: 0.5,
                slit_slant: 0.5,
                slit_halo: 0.5,
            }
        );
        let shape = |word: &'static str| {
            levers_of(
                |name| (name == EYE_SHAPE_LEVER).then(|| word.to_owned()),
                Some(true),
            )
            .slit
        };
        assert!(
            !shape(" Dot ") && shape("slit") && shape("x"),
            "dot alone is the dots"
        );
        let slant = |word: &'static str| {
            levers_of(
                |name| (name == SLIT_SLANT_LEVER).then(|| word.to_owned()),
                None,
            )
            .slit_slant
        };
        assert_eq!(
            (slant("-10"), slant("90"), slant("x")),
            (-10.0, MOST_SLANT, DEFAULT_SLIT_SLANT)
        );
        assert_eq!(colour_of(Some("1,2")), None);
        assert_eq!(colour_of(Some("1,2,300")), None);
    }

    /// **The Options row** (the owner, checklist 3): on, with no lever, the
    /// glow at 0.2 and the shimmer at 0.3, the eyes off; a lever wins, `off`
    /// included; a run under no settings draws none.
    #[test]
    fn the_row_on_gives_the_owners_glow_and_shimmer() {
        let on = levers_of(|_| None, Some(true));
        assert_eq!(
            on,
            Levers {
                heat: DEFAULT_HEAT,
                shimmer: DEFAULT_SHIMMER,
                barrels: DEFAULT_BARRELS,
                dots: DEFAULT_EYE_DOTS,
                ..OFF
            }
        );
        assert_eq!(
            (DEFAULT_HEAT, DEFAULT_SHIMMER, DEFAULT_PAINT),
            (0.2, 0.5, 0.1)
        );
        assert!(on.shades() && on.reads_heat() && on.eyes == 0.0);
        let levers = levers_of(
            |name| (name == SHIMMER_LEVER).then(|| "off".to_owned()),
            Some(true),
        );
        assert_eq!((levers.heat, levers.shimmer), (DEFAULT_HEAT, 0.0));
        let levers = levers_of(
            |name| (name == HEAT_LEVER).then(|| "1".to_owned()),
            Some(false),
        );
        assert_eq!((levers.heat, levers.shimmer), (1.0, 0.0));
        let levers = levers_of(
            |name| (name == EYE_DOTS_LEVER).then(|| "off".to_owned()),
            Some(true),
        );
        assert_eq!(levers.dots, 0.0, "the dots' lever wins");
        let levers = levers_of(
            |name| (name == EYE_DOTS_LEVER).then(|| "2".to_owned()),
            None,
        );
        assert!(levers.dots == 2.0 && levers.shades(), "a self-test's lever");
    }

    /// **The Atlas's eye dots' places**: two mirrored panes give a centre
    /// each, on the pane, and a radius of the size's share of the smaller
    /// pane width; one side empty gives none. The row carries the dots on a
    /// dotted chassis that is not a wreck.
    #[test]
    fn the_dots_sit_in_the_middle_of_each_pane() {
        // Two flat squares, 2 wide and 2 high, either side of x = 0.
        let square = |x: f32| {
            let [a, b, c, d] = [
                [x - 1.0, 0.0, 5.0],
                [x + 1.0, 0.0, 5.0],
                [x + 1.0, 2.0, 5.0],
                [x - 1.0, 2.0, 5.0],
            ];
            [[a, b, c], [a, c, d]]
        };
        let mut triangles = square(-3.0).to_vec();
        triangles.extend(square(3.0));
        let dots = eye_dots_of(&triangles, 0.25, 0.0, 0.0).expect("two panes");
        for (got, want) in dots.centres.iter().zip([[-3.0, 1.0, 5.0], [3.0, 1.0, 5.0]]) {
            for axis in 0..3 {
                assert!((got[axis] - want[axis]).abs() < 1e-5, "{got:?} {want:?}");
            }
        }
        assert!((dots.radius - 0.5).abs() < 1e-6, "{}", dots.radius);
        // Each pane's axes: across toward the other, up the vertex space's
        // up; 2 by 2.
        assert_eq!(dots.across, [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]]);
        assert_eq!(dots.up, [[0.0, 1.0, 0.0]; 2]);
        assert_eq!(dots.extents, [[2.0, 2.0]; 2]);
        // **The slits**: the length a share of the width, the thickness of
        // the height; tipped 90 degrees, a slit's line points straight down
        // and its own up toward the nose.
        let slits = dots.slits(&OFF).expect("slits by default");
        assert!((slits.half_length - DEFAULT_SLIT_LENGTH).abs() < 1e-6);
        assert!((slits.half_thickness - DEFAULT_SLIT_THICKNESS).abs() < 1e-6);
        let (sin, cos) = DEFAULT_SLIT_SLANT.to_radians().sin_cos();
        for k in 0..3 {
            let want = [cos, -sin, 0.0][k];
            assert!((slits.along[0][k] - want).abs() < 1e-6, "{:?}", slits.along);
        }
        assert!(
            slits.along[0][1] < 0.0 && slits.along[1][1] < 0.0,
            "down to the nose"
        );
        assert!(
            slits.along[1][0] < 0.0,
            "the right pane's toward the nose is -x"
        );
        let tipped = Levers {
            slit_slant: 90.0,
            ..OFF
        };
        let s = dots.slits(&tipped).expect("tipped");
        assert!((s.along[0][1] + 1.0).abs() < 1e-6 && (s.up[0][0] - 1.0).abs() < 1e-6);
        let round = Levers { slit: false, ..OFF };
        assert_eq!(dots.slits(&round), None, "the dots, the look before");
        assert_eq!(
            dots.slits(&Levers {
                slit_length: 0.0,
                ..OFF
            }),
            None
        );
        assert_eq!(eye_dots_of(&square(3.0), 0.25, 0.0, 0.0), None, "one pane");
        assert_eq!(eye_dots_of(&[], 0.25, 0.0, 0.0), None);
        // Moved in by a tenth of the way to the middle: 0.3 of the 3 each,
        // on their flat panes.
        assert_eq!((DEFAULT_EYE_DOT_INSET, DEFAULT_EYE_DOT_DROP), (0.3, 0.08));
        let moved = eye_dots_of(&triangles, 0.25, 0.1, 0.0).expect("two");
        for (got, want) in moved
            .centres
            .iter()
            .zip([[-2.7, 1.0, 5.0], [2.7, 1.0, 5.0]])
        {
            for axis in 0..3 {
                assert!((got[axis] - want[axis]).abs() < 1e-5, "{got:?} {want:?}");
            }
        }
        assert_eq!(moved.radius, dots.radius);
        // Dropped a quarter of the panes' height (2): half a unit down.
        let low = eye_dots_of(&triangles, 0.25, 0.0, 0.25).expect("two");
        assert!((low.centres[0][1] - 0.5).abs() < 1e-5, "{:?}", low.centres);
        assert!((low.centres[0][0] + 3.0).abs() < 1e-5, "{:?}", low.centres);
        // **Slanted panes**: moved across, a point leaves the glass; it is
        // put back on it. Each pane tilts back 45 degrees in z across x.
        let slanted = |x: f32, lean: f32| {
            let p = |dx: f32, y: f32| [x + dx, y, 5.0 + lean * dx];
            [
                [p(-1.0, 0.0), p(1.0, 0.0), p(1.0, 2.0)],
                [p(-1.0, 0.0), p(1.0, 2.0), p(-1.0, 2.0)],
            ]
        };
        let mut leaning = slanted(-3.0, -1.0).to_vec();
        leaning.extend(slanted(3.0, 1.0));
        let on = eye_dots_of(&leaning, 0.25, 0.3, 0.0).expect("two");
        for (centre, lean) in on.centres.iter().zip([-1.0f32, 1.0]) {
            let x0 = if lean < 0.0 { -3.0 } else { 3.0 };
            let on_plane = 5.0 + lean * (centre[0] - x0);
            assert!(
                (centre[2] - on_plane).abs() < 1e-4,
                "{centre:?} on its pane"
            );
            assert!(centre[0].abs() < 3.0, "{centre:?} moved in");
        }
        assert_eq!(
            nearest_on_triangle(
                [5.0, 5.0, 5.0],
                [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            ),
            [0.5, 0.5, 0.0]
        );
        let levers = Levers { dots: 1.0, ..OFF };
        assert_eq!(row(&levers, 0.0, false, true), [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(row(&levers, 0.0, true, true), [0.0; 4], "a wreck's dark");
        assert_eq!(row(&levers, 0.0, false, false), [0.0; 4], "not the Atlas");
        assert_eq!(EYE_DOTS, ["atlas"]);
    }

    /// The heat's ramp: nothing under the threshold, full at the top, rising
    /// between; the row carries it times the strength, and the eyes' unless
    /// a wreck.
    #[test]
    fn the_glow_rises_from_its_threshold_to_the_top() {
        assert_eq!(heat_ramp(59.0, 0.6), 0.0);
        assert_eq!(heat_ramp(100.0, 0.6), 1.0);
        assert_eq!(heat_ramp(130.0, 0.6), 1.0);
        let mid = heat_ramp(80.0, 0.6);
        assert!((mid - 0.5).abs() < 1e-6, "{mid}");
        assert!(heat_ramp(70.0, 0.6) < mid && heat_ramp(90.0, 0.6) > mid);
        let levers = Levers {
            eyes: 0.5,
            heat: 2.0,
            ..OFF
        };
        assert_eq!(row(&levers, 0.5, false, false), [1.0, 0.5, 0.0, 0.0]);
        assert_eq!(row(&levers, 0.5, true, false), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(row(&OFF, 1.0, false, true), [0.0; 4]);
    }

    /// A wreck keeps the heat it died with, cooling, whatever its own heat
    /// does after; a live Mech is its own.
    #[test]
    fn a_wrecks_heat_is_latched_at_its_death_and_cools() {
        let mut latch = Latch::default();
        latch.note(3, false, 50.0, 0);
        assert_eq!(latch.heat(3, 50.0, false, 0, 30.0), 50.0);
        latch.note(3, true, 95.0, 300);
        latch.note(3, true, 20.0, 301);
        assert_eq!(latch.heat(3, 20.0, true, 300, 30.0), 95.0);
        let half = latch.heat(3, 150.0, true, 300 + 4 * 30, 30.0);
        assert!((half - 47.5).abs() < 1e-3, "{half}");
        assert_eq!(latch.heat(3, 150.0, true, 300 + 60 * 30, 30.0), 0.0);
        assert_eq!(latch.heat(4, 99.0, true, 0, 30.0), 0.0, "never seen dying");
    }

    /// A haze stands over the Mech's middle and reaches past it.
    #[test]
    fn a_haze_covers_the_mech() {
        let haze = haze_of([0.0, 0.0, -5000.0], 1000.0, 1.0).expect("a haze");
        assert_eq!(haze.at, [0.0, 600.0, -5000.0]);
        assert_eq!(haze.reach, 750.0);
        assert!(haze_of([0.0; 3], 0.0, 1.0).is_none());
        assert!(haze_of([0.0; 3], 10.0, 0.0).is_none());
    }

    /// **The view's turn does not change a haze's size**: the same haze
    /// 50 m ahead of the eye, seen through the flight's lens (60 degrees up
    /// a 1920 by 1080 viewport) with the view turned to any heading and
    /// pitched, has the same radii and offset at the middle of the screen.
    /// Facing heading 0 (down the world's z), level, it has the size it
    /// always had.
    #[test]
    fn a_haze_is_the_same_size_whichever_way_the_view_turns() {
        use mercs_render::math::{Mat4, Vec3};
        let rect = [0.0, 0.0, 1920.0, 1080.0];
        let lens = Mat4::perspective(60.0f32.to_radians(), 1920.0 / 1080.0, 10.0, 1_000_000.0);
        let seen = |heading: f32, pitch: f32| {
            let toward = mercs_render::camera::direction(heading, pitch);
            let view = Mat4::look_along(Vec3::new(0.0, 0.0, 0.0), toward, Vec3::new(0.0, 1.0, 0.0));
            let clip = super::super::remade::clip_matrix(lens.multiply(view), (0.0, 1.0));
            let haze = Haze {
                at: [toward.x * 5000.0, toward.y * 5000.0, toward.z * 5000.0],
                reach: 750.0,
                strength: 0.3,
            };
            on_screen(&clip, rect, &haze)
        };
        let straight = seen(0.0, 0.0).expect("ahead");
        // 7.5 m at 50 m on a 60 degree view of 1080 lines: 140.3 pixels up,
        // the same across.
        assert!((straight.radii[1] - 140.30).abs() < 0.05, "{straight:?}");
        assert!(
            (straight.radii[0] - straight.radii[1]).abs() < 0.05,
            "{straight:?}"
        );
        for heading in [0.0f32, 30.0, 90.0, 180.0, 248.0, 270.0] {
            for pitch in [0.0f32, -30.0, 20.0] {
                let turned = seen(heading, pitch);
                let Some(turned) = turned else {
                    panic!("{heading} degrees, pitched {pitch}: no haze, against {straight:?}");
                };
                for (a, b) in [
                    (turned.radii[0], straight.radii[0]),
                    (turned.radii[1], straight.radii[1]),
                    (turned.offset, straight.offset),
                    (turned.middle[0], straight.middle[0]),
                    (turned.middle[1], straight.middle[1]),
                    (turned.front, straight.front),
                ] {
                    assert!(
                        (a - b).abs() < 0.05,
                        "{heading} degrees, pitched {pitch}: {turned:?} against {straight:?}"
                    );
                }
            }
        }
    }

    /// The patched shader validates, with a lever's colour or each coating's
    /// own, and the plain text is left as it was; the shimmer validates.
    pub(crate) fn the_patched_shaders_validate() {
        let source = crate::hardware::remade::filled_for_tests();
        for levers in [
            Levers { eyes: 1.0, ..OFF },
            Levers {
                eyes_colour: Some([255, 150, 60]),
                heat: 1.0,
                ..OFF
            },
            Levers { dots: 1.0, ..OFF },
            Levers {
                dots: 1.0,
                slit: false,
                ..OFF
            },
        ] {
            let dots = Some(EyeDots {
                centres: [[-60.0, 40.0, 8.0], [60.0, 40.0, 8.0]],
                radius: 9.0,
                across: [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]],
                up: [[0.0, 1.0, 0.0]; 2],
                extents: [[100.0, 50.0]; 2],
            });
            let text = patched(&source, &levers, dots).expect("the lines");
            assert!(
                text.contains("const DOT_RADIUS: f32 = 9.0;"),
                "the dots' places in the text"
            );
            let half = if levers.slit {
                0.5 * DEFAULT_SLIT_LENGTH * 100.0
            } else {
                0.0
            };
            assert!(
                text.contains(&format!("const SLIT_HALF_LENGTH: f32 = {half:?};")),
                "the slit's length, 0 for the dots"
            );
            validate(&text, "the emissive term");
            assert!(
                text.contains("fn fs_glow(")
                    && text.contains("    barrel_tips: array<vec4<f32>, 4>,\n}")
            );
            let welded = crate::hardware::remade::weld_patched(&text).expect("welded too");
            validate(&welded, "welded with the emissive term");
        }
        assert!(!source.contains("mech_glow"));
        let text = patched(&source, &Levers { heat: 1.0, ..OFF }, None).expect("no dots");
        validate(&text, "without the dots");
        assert_eq!(patched("fn other() {}\n", &OFF, None), None);
        validate(SHIMMER_SOURCE, "the shimmer");
    }
}
