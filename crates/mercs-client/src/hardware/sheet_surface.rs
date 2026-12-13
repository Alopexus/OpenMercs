//! **A remade sheet's surface, by its own draw** (lane out1-surface, ADR
//! 0211). A remade terrain sheet's draw already carries a word in its record
//! (`Draw.gate.w`, M9's: `resident_world::sheet_variety`); this module adds
//! what a sheet's draw may say beyond it, in the word's bits past the low
//! byte, and the lines the world's shader needs to read them.
//!
//! **The shader holds none of it unless a flight needs it.** The world's
//! shader is built with each mission's world, so [`patched`] is applied to
//! its text only when the upload carries a sheet's own band or the cover's
//! lever is on; without either the text is the one it was, to the byte, the
//! frame block and the group's layout with it, and every draw's word is the
//! low byte alone. (The GTX 960's driver answers to a shader's shape: memory
//! `shader-shape-moves-the-960`.)
//!
//! - **A package's own steep band** ([`band_bits`]): `remake.json`'s
//!   `slope_band_degrees` (`world_assets::Package::slope_band`), by its index
//!   among the upload's bands; the draw's paired material takes that band in
//!   place of its own (`material.slope.xy`, the table's row or the lever's).
//! - **The ground's layer on a sheet** ([`COVER_LEVER`]; on the sheets made
//!   anew by default, [`CoverScope`]; [`COVER_GROUND`]): where a sheet's
//!   image is the floor's own,
//!   what the steep rock leaves of it is drawn through ADR 0209's ground
//!   layer, by the relief ground's own lines
//!   (`terrain::foliage_layer_block`) from a copy of the same window, at the
//!   same world position: bare earth, the cover's colour, the wear.
//! - **The foot eased in** ([`COVER_FOOT`]): any other remade sheet, over
//!   the first metres above the floor's plane, eases to the floor's mean
//!   colour in its own light and grain, under the same layer. By height and
//!   not by distance from the border: a sheet's border lies on the floor's
//!   plane in every scene (ADR 0049 section 5, and the rule a mesh made
//!   anew keeps), the height is the fragment's own, and a vertex carries no
//!   spare word for a distance. The floor's own albedo is not bound in a
//!   sheet's draw (its group is its image's), so the grain is the sheet's.

/// The word's low byte: M9's variety word, or the horizon's
/// (`world::HORIZON_WORD`), as before.
pub const WORD_MASK: u32 = 0xFF;
/// Where a draw's band index (one past its place in the upload's bands;
/// 0 for the material's own) sits in the word, and its width.
const BAND_SHIFT: u32 = 16;
const BAND_MASK: u32 = 0xFF;
/// The most bands one world can carry (the index's width).
pub const MAX_BANDS: usize = BAND_MASK as usize;

/// **`MERCS_SHEET_COVER=off|anew|on|<metres>`** (ADR 0211): the ground's
/// layer on the remade sheets and their foot eased into the ground.
/// **Unset, the sheets made anew take it** (`anew`; the owner's checklist
/// 27, question 4: the out maps with the terrain made anew and the cover
/// are Enhanced's default) and every other remade sheet is drawn as it was,
/// its world's shader with it. `on` reaches every remade sheet, as the
/// preview did, and a number eases the foot over that many metres above the
/// floor's plane in place of [`FOOT_METRES`]; `off` none; `roads` the
/// default with a sheet's road left out of it ([`roads_of`]). Enhanced's
/// materials only, on a map whose ground takes the foliage's layer (ADR
/// 0209).
pub const COVER_LEVER: &str = "MERCS_SHEET_COVER";
/// How high above the floor's plane a sheet's foot has eased wholly into its
/// own colour, metres, under `on`. A look, to be shown the owner.
pub const FOOT_METRES: f32 = 2.5;
/// The word's bit of a sheet whose image is the floor's own: the ground's
/// layer on what the steep rock leaves.
pub const COVER_GROUND: u32 = 1 << 8;
/// The word's bit of any other remade sheet: its foot eased in.
pub const COVER_FOOT: u32 = 1 << 9;
/// The word's bit of a covered sheet's road piece under
/// `MERCS_SHEET_COVER=roads` (ADR 0252's amendment, world-remake-8): in
/// place of the cover's bits, the road's snow at its edges and on its
/// surface ([`road_patched`]).
pub const ROAD_SNOW: u32 = 1 << 10;
/// Beside [`ROAD_SNOW`], where the road's package lays its UV on the edge's
/// chart (`world_assets::Package::road_edge`): the snow encroaching from
/// its edges and the blade's streaks along it read the UV.
pub const ROAD_EDGE: u32 = 1 << 11;
/// The frame block's bytes the cover adds: two rows.
pub const COVER_BYTES: u64 = 32;

/// Which remade sheets the cover reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverScope {
    /// The sheets made anew alone (a package that names its seat,
    /// `world_assets::Package::seat`): the default.
    Anew,
    /// Every remade sheet: the lever's `on`, or a number.
    All,
}

/// What [`COVER_LEVER`]'s word asks: the foot's height in metres and which
/// sheets, `None` for off. No word, an empty one and a word that reads as
/// nothing are the default, the sheets made anew over [`FOOT_METRES`].
#[must_use]
pub fn cover_of(word: Option<&str>) -> Option<(f32, CoverScope)> {
    let word = word.unwrap_or("").trim().to_ascii_lowercase();
    match word.as_str() {
        "off" | "0" | "false" | "no" => None,
        "on" | "1" | "true" | "all" => Some((FOOT_METRES, CoverScope::All)),
        other => Some(
            other
                .parse::<f32>()
                .ok()
                .filter(|m| m.is_finite() && *m > 0.0 && *m <= 100.0)
                .map_or((FOOT_METRES, CoverScope::Anew), |m| (m, CoverScope::All)),
        ),
    }
}

/// [`cover_of`] the environment's word.
#[must_use]
pub fn cover() -> Option<(f32, CoverScope)> {
    cover_of(std::env::var(COVER_LEVER).ok().as_deref())
}

/// How a covered sheet's road is drawn ([`roads_of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoadLook {
    /// `roads-bare`: its own surface, bare asphalt to the triangles' edge,
    /// as the owner flew it on checklist 6.
    Bare,
    /// `roads`: its own surface with the snow at its edges and on it
    /// (ADR 0252's amendment, world-remake-8; the owner's checklist 6,
    /// block 12: "add snow encrouching on the sides of the road and some
    /// snow material on the road").
    Snow,
}

impl RoadLook {
    /// The lever's word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Bare => "roads-bare",
            Self::Snow => "roads",
        }
    }

    /// What the log says it draws.
    #[must_use]
    pub fn says(self) -> &'static str {
        match self {
            Self::Bare => "bare asphalt to the triangles' edge",
            Self::Snow => {
                "the snow encroaching from its edges where its package lays the edge's chart, and thin snow on its surface"
            }
        }
    }
}

/// **`MERCS_SHEET_COVER=roads|roads-bare`** (ADR 0252; the owner's
/// checklist 4, D21: "Sure, lets see this for next time."): the default's
/// cover (the sheets made anew, [`FOOT_METRES`]; [`cover_of`] reads the
/// word as no number), and a sheet's road
/// (`world_assets::Package::road_key`) drawn as its own surface: its
/// pieces' words carry no cover bit ([`road_word`]), so it is drawn as the
/// cover off draws it, and the rest of its sheet as the cover draws it.
/// `roads` adds the road's snow ([`RoadLook::Snow`], [`ROAD_SNOW`]);
/// `roads-bare` is the road as checklist 6 flew it. `None` for any other
/// word.
#[must_use]
pub fn roads_of(word: Option<&str>) -> Option<RoadLook> {
    match word?.trim().to_ascii_lowercase().as_str() {
        "roads" => Some(RoadLook::Snow),
        "roads-bare" => Some(RoadLook::Bare),
        _ => None,
    }
}

/// [`roads_of`] the environment's word.
#[must_use]
pub fn roads() -> Option<RoadLook> {
    roads_of(std::env::var(COVER_LEVER).ok().as_deref())
}

/// **The covered runs' road images and the bits their pieces take**: each
/// image once, in order; under [`RoadLook::Snow`] [`ROAD_SNOW`], with
/// [`ROAD_EDGE`] where every road that binds the image lays the edge's
/// chart (an image shared by a road on the old chart draws no edge's snow,
/// since its UV says nothing of an edge); none under [`RoadLook::Bare`].
#[must_use]
pub fn road_images(
    roads: impl Iterator<Item = (usize, bool)>,
    look: RoadLook,
) -> Vec<(usize, u32)> {
    let mut edges = std::collections::BTreeMap::<usize, bool>::new();
    for (image, edge) in roads {
        *edges.entry(image).or_insert(true) &= edge;
    }
    edges
        .into_iter()
        .map(|(image, edge)| {
            let bits = match look {
                RoadLook::Bare => 0,
                RoadLook::Snow if edge => ROAD_SNOW | ROAD_EDGE,
                RoadLook::Snow => ROAD_SNOW,
            };
            (image, bits)
        })
        .collect()
}

/// **A piece's word** under [`roads`]: a covered sheet's word without its
/// cover bits, and with the road's bits in their place, where the piece's
/// image is one of `roads` (the covered runs' road images and their bits,
/// [`road_images`], empty unless the lever asks), else as it was.
#[must_use]
pub fn road_word(word: u32, image: Option<u32>, roads: &[(u32, u32)]) -> u32 {
    if word & (COVER_GROUND | COVER_FOOT) == 0 {
        return word;
    }
    match image.and_then(|i| roads.iter().find(|(r, _)| *r == i)) {
        Some((_, bits)) => (word & !(COVER_GROUND | COVER_FOOT)) | bits,
        None => word,
    }
}

/// **`MERCS_ROAD_SNOW_TUNE=edge=<x>,surface=<x>,end=<metres>`**: the road's
/// snow's two strengths, 1 each the default (the lane's pick from the
/// owner's words): `edge` times the width the snow encroaches from an edge
/// over (0.5 to 3.5 m at 1; 0 none), `surface` the thin snow on it (0 none,
/// more than 1 more of the road covered); and `end` the stretch before each
/// of a road's two ends over which its snow falls to nothing
/// ([`ROAD_END_METRES`] the default; 0 the snow to the very end, as lane
/// roadsnow drew it). Read as the world's shader is built.
pub const ROAD_TUNE_LEVER: &str = "MERCS_ROAD_SNOW_TUNE";

/// **How far before each end of a road its snow has fallen to nothing**,
/// metres along it (ADR 0252's amendment, world-remake-8, lane roadend):
/// the road meets the bridge's deck, a structure that takes no snow, as
/// bare asphalt, with no line across it.
pub const ROAD_END_METRES: f32 = 25.0;

/// [`ROAD_TUNE_LEVER`]'s two strengths and the ends' stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadTune {
    pub edge: f32,
    pub surface: f32,
    /// Metres before each end; 0 none.
    pub end: f32,
}

impl Default for RoadTune {
    fn default() -> Self {
        Self {
            edge: 1.0,
            surface: 1.0,
            end: ROAD_END_METRES,
        }
    }
}

/// [`ROAD_TUNE_LEVER`]'s word read: each `<name>=<number>`, the strengths
/// from 0 to 4 and `end` from 0 to 200 metres; a word it does not know is
/// left at the default.
#[must_use]
pub fn road_tune_of(word: Option<&str>) -> RoadTune {
    let mut tune = RoadTune::default();
    for part in word.unwrap_or("").split(',') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let Some(value) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) else {
            continue;
        };
        let strength = (0.0..=4.0).contains(&value);
        match name.trim().to_ascii_lowercase().as_str() {
            "edge" if strength => tune.edge = value,
            "surface" if strength => tune.surface = value,
            "end" if (0.0..=200.0).contains(&value) => tune.end = value,
            _ => {}
        }
    }
    tune
}

/// [`road_tune_of`] the environment's word.
#[must_use]
pub fn road_tune() -> RoadTune {
    road_tune_of(std::env::var(ROAD_TUNE_LEVER).ok().as_deref())
}

/// What the road's snow stands in the cover-patched text for: the surface
/// mixed where the steep rock has been laid, and the lit colour through the
/// ground's layer by the snow's share.
const ROAD_ANCHORS: [(&str, &str); 2] = [
    (
        "        glow *= 1.0 - weight;\n    }\n",
        "        glow *= 1.0 - weight;\n    }\n    if (draws[in.ids.y].gate.w & ROAD_SNOW_BIT) != 0u {\n        let snowed = road_snow_of(p, n, px, py, uv, (draws[in.ids.y].gate.w & ROAD_EDGE_BIT) != 0u, albedo.rgb, orm, bumped);\n        albedo = vec4<f32>(snowed.albedo, albedo.a);\n        orm = snowed.orm;\n        bumped = snowed.normal;\n    }\n",
    ),
    (
        "    if (word & 768u) == 0u || frame.sheet_cover[1].y < 0.5 {\n",
        "    if (word & ROAD_SNOW_BIT) != 0u {\n        return road_cover_lit(lit, p, px, py, d);\n    }\n    if (word & 768u) == 0u || frame.sheet_cover[1].y < 0.5 {\n",
    ),
];

/// The snow's ground where the mountains' look binds the floor's albedo
/// (`mountain_look.rs`'s foot): the ground beside the road, by the same
/// function at the same world mapping.
const ROAD_FOOT_GROUND: &str = "    let ground = mountain_ground(p, (p.xz + frame.slope_origin.xz) * frame.slope_origin.w, px.xz * frame.slope_origin.w, py.xz * frame.slope_origin.w);
    snow = ground.albedo;
    snow_orm = ground.orm;
    bump = ground.bump;
";

/// The road's snow's lines (ADR 0252's amendment, world-remake-8).
const ROAD_BLOCK: &str = "
// **The snow on a covered sheet's road** (ADR 0252's amendment,
// world-remake-8, `sheet_surface.rs`; MERCS_SHEET_COVER=roads): on a road
// piece alone (the word's bit 10, the cover's bits cleared), the ground's
// snow mixed over the asphalt by a weight of two parts. **At the edges**
// (bit 11: the package's UV is `(s / 16, d / 16)`, `s` metres along the
// road, `d` metres to its nearest edge): all snow at `d = 0`, falling to
// the road's own over a width a world noise wanders between 0.5 and 3.5 m,
// ragged by a finer one, with the plow's windrow a paler band inside it.
// **On the surface**: packed patches by world position and, on the edge's
// chart, the blade's streaks (long along `s`, narrow across `d`) with the
// wheel tracks bare. The snow is the floor's ground as the mountains' foot
// draws it beside the road, lit by its own ORM and bump, and the ground's
// layer over its share; the asphalt keeps its own.
const ROAD_SNOW_BIT: u32 = {snow_bit}u;
const ROAD_EDGE_BIT: u32 = {edge_bit}u;
const ROAD_K_EDGE: f32 = {k_edge};
const ROAD_K_SURFACE: f32 = {k_surface};
var<private> road_share: f32;

// A noise in [0, 1] of `q` in cells of `scale` (metres), faded to its mean
// where a pixel spans more than about a third of a cell (`fp` metres), so
// the far road does not shimmer.
fn road_noise(q: vec2<f32>, scale: vec2<f32>, salt: u32, fp: f32) -> f32 {
    let n = blend_noise(q / scale, salt);
    return mix(n, 0.5, smoothstep(0.2, 0.5, fp / min(scale.x, scale.y)));
}

// A wheel track `c` metres from an edge: 1 within 0.25 m, none past 0.65.
fn road_track(lane: f32, c: f32) -> f32 {
    return 1.0 - smoothstep(0.25, 0.65, abs(lane - c));
}

// The snow's share at `p` (x) and the windrow's (y).
fn road_snow_weight(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, uv: vec2<f32>, edged: bool) -> vec2<f32> {
    let m = (frame.blend_origin.xy + p.xz / BLEND_DOMAIN) * (BLEND_DOMAIN * 0.01);
    let fp = max(length(px), length(py)) * 0.01;
    // Three octaves, the finer two turned (3-4-5) so no lattice lines up.
    let turned = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * m;
    let patches = 0.55 * road_noise(m, vec2<f32>(7.0), 61u, fp) + 0.3 * road_noise(turned, vec2<f32>(2.3), 62u, fp)
        + 0.15 * road_noise(mat2x2<f32>(0.8, -0.6, 0.6, 0.8) * m, vec2<f32>(0.7), 69u, fp);
    let lift = 0.14 * (ROAD_K_SURFACE - 1.0);
    let thinned = 0.6 * min(ROAD_K_SURFACE, 1.0);
    if !edged {
        return vec2<f32>(smoothstep(0.34, 0.68, patches + lift) * thinned, 0.0);
    }
    let s = uv.x * 16.0;
    let d = max(uv.y * 16.0, 0.0);
    let reach = 0.7 * road_noise(m, vec2<f32>(13.0), 63u, fp) + 0.3 * road_noise(m, vec2<f32>(3.7), 64u, fp);
    let width = max(ROAD_K_EDGE * mix(0.5, 3.5, smoothstep(0.3, 0.7, reach)), 0.01);
    let tongue = road_noise(m, vec2<f32>(0.9), 65u, fp) - 0.5;
    let dd = d + tongue * 1.4 * min(d, 1.5);
    var edge = 1.0 - smoothstep(0.3 * width, width, dd);
    var windrow = smoothstep(0.05 * width, 0.35 * width, dd) * (1.0 - smoothstep(0.5 * width, 0.9 * width, dd));
    if ROAD_K_EDGE <= 0.0 {
        edge = 0.0;
        windrow = 0.0;
    }
    let streak = road_noise(vec2<f32>(s, d), vec2<f32>(26.0, 1.3), 66u, fp);
    // One lane's pair of tracks each side, wandering, worn in and out
    // along the road.
    let lane = d + (blend_noise(vec2<f32>(s / 60.0, 0.5), 67u) - 0.5) * 1.6;
    var tracks = max(road_track(lane, 4.2), road_track(lane, 6.0));
    tracks *= smoothstep(0.3, 0.6, blend_noise(vec2<f32>(s / 30.0, d / 5.0), 68u));
    tracks = mix(tracks, 0.15, smoothstep(0.2, 0.5, fp / 0.65));
    let packed = 0.45 * streak + 0.55 * patches;
    let thin = smoothstep(0.28, 0.64, packed + lift) * thinned * (1.0 - 0.7 * tracks);
    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow);
}

// The road's surface with the snow over it by its share (`road_share`,
// which `road_cover_lit` reads after the light).
fn road_snow_of(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>, uv: vec2<f32>, edged: bool, albedo: vec3<f32>, orm: vec3<f32>, bumped: vec3<f32>) -> SlopeSurface {
    var out: SlopeSurface;
    out.albedo = albedo;
    out.orm = orm;
    out.normal = bumped;
    let w = road_snow_weight(p, px, py, uv, edged);
    road_share = w.x;
    if w.x <= 0.0 {
        return out;
    }
    var snow = SHEET_FLOOR;
    if LINEAR_LIGHT {
        snow = srgb_decode(SHEET_FLOOR);
    }
    var snow_orm = vec3<f32>(1.0, 0.9, 0.0);
    var bump = vec3<f32>(0.0, 0.0, 1.0);
{foot_ground}    snow = min(snow * (1.0 + 0.12 * w.y), vec3<f32>(1.0));
    // The snow's bump laid about the face's own normal (a ramp keeps its
    // light), as the mountains' shelf lays the ground's.
    var laid = n;
    let across = vec3<f32>(1.0, 0.0, 0.0) - n * n.x;
    let down = vec3<f32>(0.0, 0.0, 1.0) - n * n.z;
    if dot(across, across) > 0.0 && dot(down, down) > 0.0 {
        laid = normalize(normalize(across) * bump.x - normalize(down) * bump.y + n * bump.z);
    }
    out.albedo = mix(albedo, snow, w.x);
    out.orm = mix(orm, snow_orm, w.x);
    out.normal = normalize(mix(bumped, laid, w.x));
    return out;
}

// The road's lit colour: the ground's layer over the snow's share, as the
// ground beside it takes it; the asphalt's share as it was lit.
fn road_cover_lit(lit: vec3<f32>, p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, d: f32) -> vec3<f32> {
    if road_share <= 0.0 || frame.sheet_cover[1].y < 0.5 {
        return lit;
    }
    let moist = foliage_moisture(p);
    let cover = foliage_cover(p, px, py, moist);
    return mix(lit, foliage_char(foliage_ground(lit, cover.x, d, moist), cover.y), road_share);
}
";

/// **A road's two ends on the edge's chart** (ADR 0252's amendment,
/// world-remake-8, lane roadend): the least and the greatest `s` (metres
/// along it, `uv.x * 16`) over its primitive's vertices, each with the mean
/// position of the vertices within a metre of it (the end's cap), in the
/// primitive's own units. `None` for a primitive with no vertex or no UV a
/// vertex. One road is one run of `s` (the iva mesas' two: one strip each,
/// `s` from about 0 on the canyon's floor to its length at the bridge).
#[must_use]
pub fn road_ends_of(positions: &[[f32; 3]], uvs: &[[f32; 2]]) -> Option<[([f32; 3], f32); 2]> {
    if positions.is_empty() || positions.len() != uvs.len() {
        return None;
    }
    let along = |i: usize| uvs[i][0] * 16.0;
    let (least, most) = (0..positions.len()).fold((f32::MAX, f32::MIN), |(lo, hi), i| {
        (lo.min(along(i)), hi.max(along(i)))
    });
    let cap = |s: f32| {
        let mut sum = [0.0f64; 3];
        let mut n = 0.0f64;
        for (i, p) in positions.iter().enumerate() {
            if (along(i) - s).abs() <= 1.0 {
                for axis in 0..3 {
                    sum[axis] += f64::from(p[axis]);
                }
                n += 1.0;
            }
        }
        (sum.map(|v| (v / n) as f32), s)
    };
    Some([cap(least), cap(most)])
}

/// The world's roads' ends the shader is built with (lane roadend): each
/// `[x, y, z, s]`, the end's place in its run's chunk (world units from the
/// run's origin, which its draw's rows carry about the eye) and its `s`.
/// Set by the resident world as it asks for the roads' bits, read as the
/// world's shader is built ([`road_patched`]); empty but under `roads` on
/// a road on the edge's chart.
static ROAD_ENDS: std::sync::Mutex<Vec<[f32; 4]>> = std::sync::Mutex::new(Vec::new());

/// Sets [`ROAD_ENDS`].
pub fn set_road_ends(ends: Vec<[f32; 4]>) {
    if let Ok(mut held) = ROAD_ENDS.lock() {
        *held = ends;
    }
}

/// [`ROAD_ENDS`] as set.
#[must_use]
pub fn road_ends() -> Vec<[f32; 4]> {
    ROAD_ENDS
        .lock()
        .map(|held| held.clone())
        .unwrap_or_default()
}

/// What the ends' fade stands in the road's text for (lane roadend): the
/// fragment's place in its draw's chunk, and the snow's weight faded.
const ROAD_END_ANCHORS: [(&str, &str); 2] = [
    (
        "        let snowed = road_snow_of(p, n,",
        "        road_at = p - vec3<f32>(draws[in.ids.y].rows[0].w, draws[in.ids.y].rows[1].w, draws[in.ids.y].rows[2].w);\n        let snowed = road_snow_of(p, n,",
    ),
    (
        "    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow);\n",
        "    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow) * road_ended(s, reach, tongue);\n",
    ),
];

/// The ends' fade's lines (lane roadend).
const ROAD_END_BLOCK: &str = "
// **The road's snow fades out before its ends** (ADR 0252's amendment,
// world-remake-8, lane roadend): over the last ROAD_K_END metres of `s`
// before either end of the road the fragment's run carries (its place in
// its draw's chunk within reach of the end's cap), the snow's weight falls
// to nothing by a smooth step, wandered by the noises that make the edge
// ragged, so the road meets a structure at its end (the bridge's deck) as
// bare asphalt. Each end `[x, y, z, s]`, in its run's chunk.
const ROAD_K_END: f32 = {k_end};
const ROAD_ENDS: array<vec4<f32>, {count}> = array<vec4<f32>, {count}>({ends});
var<private> road_at: vec3<f32>;

fn road_ended(s: f32, reach: f32, tongue: f32) -> f32 {
    var kept = 1.0;
    let near = (ROAD_K_END + 40.0) * 100.0;
    for (var i = 0u; i < {count}u; i = i + 1u) {
        let end = ROAD_ENDS[i];
        let off = road_at.xz - end.xz;
        if dot(off, off) < near * near {
            let along = abs(s - end.w);
            let x = along * mix(0.6, 1.4, reach) + tongue * 2.0 * min(along, 2.0);
            kept = min(kept, smoothstep(0.15 * ROAD_K_END, ROAD_K_END, x));
        }
    }
    return kept;
}
";

/// **The road's snow in the cover-patched text** ([`ROAD_SNOW`]): `source`
/// with the road piece's surface mixed toward the ground's snow and its lit
/// colour through the ground's layer by the snow's share. `foot`: the
/// mountains' look binds the floor's albedo (its `mountain_ground`), which
/// the snow then is; else the floor's mean colour. `None` where an anchor
/// is not found once (the text is then left as it was). Applied only where
/// a road piece takes [`ROAD_SNOW`]: a world with no road, or with the
/// lever unset or `roads-bare`, keeps its text to the byte. `ends`: the
/// roads' ends on the edge's chart ([`road_ends`]), before which the snow
/// fades out over `tune.end` metres; none, or `end=0`, and the text is the
/// one lane roadsnow drew, to the byte.
#[must_use]
pub fn road_patched(source: &str, tune: RoadTune, foot: bool, ends: &[[f32; 4]]) -> Option<String> {
    let mut out = source.to_owned();
    for (from, to) in ROAD_ANCHORS {
        if out.matches(from).count() != 1 {
            return None;
        }
        out = out.replacen(from, to, 1);
    }
    out.push_str(
        &ROAD_BLOCK
            .replace("{snow_bit}", &ROAD_SNOW.to_string())
            .replace("{edge_bit}", &ROAD_EDGE.to_string())
            .replace("{k_edge}", &format!("{:?}", tune.edge))
            .replace("{k_surface}", &format!("{:?}", tune.surface))
            .replace("{foot_ground}", if foot { ROAD_FOOT_GROUND } else { "" }),
    );
    if ends.is_empty() || tune.end <= 0.0 {
        return Some(out);
    }
    for (from, to) in ROAD_END_ANCHORS {
        if out.matches(from).count() != 1 {
            return None;
        }
        out = out.replacen(from, to, 1);
    }
    let listed: Vec<String> = ends
        .iter()
        .map(|e| format!("vec4<f32>({:?}, {:?}, {:?}, {:?})", e[0], e[1], e[2], e[3]))
        .collect();
    out.push_str(
        &ROAD_END_BLOCK
            .replace("{k_end}", &format!("{:?}", tune.end))
            .replace("{count}", &ends.len().to_string())
            .replace("{ends}", &listed.join(", ")),
    );
    Some(out)
}

/// **`MERCS_ROAD_SNOW_BAKE=on|off`** (ADR 0252's third amendment,
/// world-remake-10, lanes snowbake and snowbake2; the owner's checklist 8:
/// "could this be baked at the map start perhaps to reduce frame time?"):
/// the road's snow's weight, its noises and its ends' fade, drawn once at
/// load into a texture **by place** ([`bake`]: world `x` and `z`, tiles over
/// the roads alone) and read by the fragment in one sample where it ran the
/// noises and the ends' loop; the road's own chart (`s`, `d`) is still the
/// fragment's, so the edge's line stays as sharp as it was. **The default**
/// (a fix he ordered: on the GTX 960 the snow costs +0.43 ms over
/// `roads-bare` on iva3scn1's east leg where it cost +1.47); `off` draws
/// today's procedural snow, to the byte.
pub const BAKE_LEVER: &str = "MERCS_ROAD_SNOW_BAKE";

/// What [`BAKE_LEVER`] unset does: the bake.
pub const BAKE_DEFAULT: bool = true;

/// [`BAKE_LEVER`]'s word: `on` or `off`, else [`BAKE_DEFAULT`].
#[must_use]
pub fn bake_of(word: Option<&str>) -> bool {
    match word.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "yes" => true,
        "off" | "0" | "false" | "no" => false,
        _ => BAKE_DEFAULT,
    }
}

/// [`bake_of`] the environment's word.
#[must_use]
pub fn bake_on() -> bool {
    bake_of(std::env::var(BAKE_LEVER).ok().as_deref())
}

/// A texel of the bake's finest level, metres: a third of the finest noise's
/// cell (the patches' 0.7 m, the tongues' 0.9 m) and the wheel tracks' 0.4 m
/// shoulders over a texel and a half; the edge's line itself is the chart's,
/// not the bake's, so it needs no finer.
pub const BAKE_TEXEL: f32 = 0.25;
/// A tile's own square, metres: only the tiles a road's triangle reaches are
/// kept, so the roads' kilometres take tiles, not their boxes.
pub const BAKE_CORE: f32 = 32.0;
/// What each tile holds past its square on every side, metres: one texel of
/// the coarsest level, so filtering never reads a neighbour's tile.
pub const BAKE_MARGIN: f32 = 4.0;
/// The levels: 0.25 m to 4 m a texel. Each is drawn anew with the pixel it
/// stands for (`fp` half its texel, the fade the fragment gave a pixel that
/// size); past the last the fragment fades the two noises still drawn (the
/// edge's reach and the patches) as it always did.
pub const BAKE_LEVELS: u32 = 5;
/// The pixel the finest level is drawn for, metres: every noise unfaded.
const BAKE_FP: f32 = 0.125;
/// A tile's texels a side, margins included (a multiple of `1 << (levels - 1)`).
const BAKE_CELL: u32 = ((BAKE_CORE + 2.0 * BAKE_MARGIN) / BAKE_TEXEL) as u32;
/// The device's largest texture side the bake may take (wgpu's default).
const BAKE_SIDE: u32 = 8192;

/// **A covered run's road for the bake** (ADR 0252's third amendment): its
/// chunk's origin (world units) and its triangles, each corner
/// `[x, y, z, s, d]`, world units as drawn and the edge's chart in metres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoadSheet {
    pub origin: [f64; 3],
    pub triangles: Vec<[[f32; 5]; 3]>,
}

/// **A sheet's road primitives on the edge's chart, placed** (`positions`
/// already in world units): each triangle's corners with their chart.
#[must_use]
pub fn road_triangles(
    positions: &[[f32; 3]],
    uvs: &[[f32; 2]],
    triangles: &[[u32; 3]],
) -> Vec<[[f32; 5]; 3]> {
    if positions.len() != uvs.len() {
        return Vec::new();
    }
    triangles
        .iter()
        .filter(|t| t.iter().all(|&i| (i as usize) < positions.len()))
        .map(|t| {
            t.map(|i| {
                let (p, uv) = (positions[i as usize], uvs[i as usize]);
                [p[0], p[1], p[2], uv[0] * 16.0, uv[1] * 16.0]
            })
        })
        .collect()
}

/// The covered runs' roads the world's shader is built with (set beside
/// [`set_road_ends`]).
static ROAD_SHEETS: std::sync::Mutex<Vec<RoadSheet>> = std::sync::Mutex::new(Vec::new());

/// Sets the roads for the bake.
pub fn set_road_sheets(sheets: Vec<RoadSheet>) {
    if let Ok(mut held) = ROAD_SHEETS.lock() {
        *held = sheets;
    }
}

/// The roads for the bake, as set.
#[must_use]
pub fn road_sheets() -> Vec<RoadSheet> {
    ROAD_SHEETS
        .lock()
        .map(|held| held.clone())
        .unwrap_or_default()
}

/// **The bake** ([`bake`]): `width` by `height` texels of four bytes, each
/// level's in turn. The tiles sit `cols` to a row from the top; under them,
/// from `index_row`, the grid's index (`grid[0]` by `grid[1]` tiles of
/// [`BAKE_CORE`] from `origin`, in the blend's metres): each entry the
/// tile's number in its first two bytes. A texel: the edge's reach, the
/// tongues' noise, the surface's thin snow (its patches, the blade's
/// streaks and the wheel tracks, `surface` applied), and the distance to the
/// nearer end over `along` metres.
#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    pub width: u32,
    pub height: u32,
    pub cols: u32,
    pub tiles: u32,
    pub index_row: u32,
    pub origin: [f32; 2],
    pub grid: [u32; 2],
    pub along: f32,
    /// Level 0's texels reached by two road triangles more than a metre
    /// apart in height (a road over a road): the higher's chart is kept.
    pub clashes: usize,
    pub mips: Vec<Vec<u8>>,
}

impl Baked {
    /// The bytes the bake holds on the device.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.mips.iter().map(Vec::len).sum()
    }
}

/// The world's `blend_hash`, to the bit (`slope_materials.wgsl`).
fn blend_hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ salt.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// The world's `blend_noise`.
fn blend_noise(q: [f32; 2], salt: u32) -> f32 {
    let f = [q[0].floor(), q[1].floor()];
    let t = [q[0] - f[0], q[1] - f[1]];
    let s = t.map(|t| t * t * (3.0 - 2.0 * t));
    let i = [f[0] as i32, f[1] as i32];
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let top = mix(
        blend_hash(i[0], i[1], salt),
        blend_hash(i[0].wrapping_add(1), i[1], salt),
        s[0],
    );
    let bottom = mix(
        blend_hash(i[0], i[1].wrapping_add(1), salt),
        blend_hash(i[0].wrapping_add(1), i[1].wrapping_add(1), salt),
        s[0],
    );
    mix(top, bottom, s[1])
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The shader's `road_noise`: a noise of `q` in cells of `scale`, faded to
/// its mean as a pixel `fp` metres across outgrows a third of a cell.
fn road_noise(q: [f32; 2], scale: [f32; 2], salt: u32, fp: f32) -> f32 {
    let n = blend_noise([q[0] / scale[0], q[1] / scale[1]], salt);
    n + (0.5 - n) * smoothstep(0.2, 0.5, fp / scale[0].min(scale[1]))
}

/// **The chart's own part of the road's snow at `s`, `d`** (metres), as
/// `road_snow_weight` works it out for a pixel `fp` metres across: the
/// blade's streaks' noise and the wheel tracks' weight.
#[must_use]
pub fn chart_part(s: f32, d: f32, fp: f32) -> [f32; 2] {
    let d = d.max(0.0);
    let streak = road_noise([s, d], [26.0, 1.3], 66, fp);
    let lane = d + (blend_noise([s / 60.0, 0.5], 67) - 0.5) * 1.6;
    let track = |c: f32| 1.0 - smoothstep(0.25, 0.65, (lane - c).abs());
    let mut tracks =
        track(4.2).max(track(6.0)) * smoothstep(0.3, 0.6, blend_noise([s / 30.0, d / 5.0], 68));
    tracks += (0.15 - tracks) * smoothstep(0.2, 0.5, fp / 0.65);
    [streak, tracks]
}

/// **What the fragment read from the bake at `m`** (the blend's metres) for a
/// pixel `fp` metres across, its chart `(s, d, along)` where a road is
/// there (`along`: metres to the nearer end near it, by its run's chunk, at
/// most `along_max`), else the means: `[reach, tongue, thin, along /
/// along_max]`, each in `0..=1`.
#[must_use]
pub fn baked_texel(
    m: [f32; 2],
    fp: f32,
    chart: Option<(f32, f32, f32)>,
    lift: f32,
    along_max: f32,
) -> [f32; 4] {
    let reach = 0.7 * road_noise(m, [13.0; 2], 63, fp) + 0.3 * road_noise(m, [3.7; 2], 64, fp);
    let tongue = road_noise(m, [0.9; 2], 65, fp);
    let turned = [0.8 * m[0] - 0.6 * m[1], 0.6 * m[0] + 0.8 * m[1]];
    let turned2 = [0.8 * m[0] + 0.6 * m[1], -0.6 * m[0] + 0.8 * m[1]];
    let patches = 0.55 * road_noise(m, [7.0; 2], 61, fp)
        + 0.3 * road_noise(turned, [2.3; 2], 62, fp)
        + 0.15 * road_noise(turned2, [0.7; 2], 69, fp);
    let ([streak, tracks], along) = match chart {
        Some((s, d, along)) => (chart_part(s, d, fp), along.min(along_max)),
        None => ([0.5, 0.15], along_max),
    };
    let packed = 0.45 * streak + 0.55 * patches;
    let thin = smoothstep(0.28, 0.64, packed + lift) * (1.0 - 0.7 * tracks);
    [reach, tongue, thin, along / along_max]
}

/// The surface key's lift of the packed snow (`road_snow_weight`'s `lift`).
fn lift_of(tune: RoadTune) -> f32 {
    0.14 * (tune.surface - 1.0)
}

/// The `along` the bake's last channel spans for `end` metres of fade: past
/// it no end's fade reaches, whatever the noises (`x >= 0.6 along - 2`).
fn along_max(end: f32) -> f32 {
    (end + 2.0) / 0.6
}

/// A plan triangle's barycentric weights at `q`, `None` where it has no area.
fn barycentric(t: &[[f32; 5]; 3], q: [f32; 2]) -> Option<[f32; 3]> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if det.abs() < 1e-6 {
        return None;
    }
    let u = ((b[2] - c[2]) * (q[0] - c[0]) + (c[0] - b[0]) * (q[1] - c[2])) / det;
    let v = ((c[2] - a[2]) * (q[0] - c[0]) + (a[0] - c[0]) * (q[1] - c[2])) / det;
    Some([u, v, 1.0 - u - v])
}

/// The plan distance from `q` to a triangle (0 inside).
fn plan_distance(t: &[[f32; 5]; 3], q: [f32; 2], w: [f32; 3]) -> f32 {
    if w.iter().all(|&w| w >= 0.0) {
        return 0.0;
    }
    (0..3)
        .map(|i| {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let e = [b[0] - a[0], b[2] - a[2]];
            let f = [q[0] - a[0], q[1] - a[2]];
            let k = ((f[0] * e[0] + f[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-12))
                .clamp(0.0, 1.0);
            let (x, z) = (f[0] - e[0] * k, f[1] - e[1] * k);
            (x * x + z * z).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

/// **The roads' snow baked by place** (ADR 0252's third amendment, lane
/// snowbake2): every covered run's road, its triangles laid flat in the
/// blend's metres (`corner` the blend's, `m = (world - corner) / 100`, as the
/// fragment works it out), tiles of [`BAKE_CORE`] kept where a triangle
/// reaches; each texel of each level what the fragment worked out at its
/// place for the pixel the level stands for ([`baked_texel`]), the chart
/// interpolated from the triangle over it (or, past a road's edge, carried
/// on from the nearest triangle's, so filtering meets the edge evenly).
/// The ends' fade by `ends` (`[x, y, z, s]` in their run's chunk, as the
/// procedural text has them) where `tune.end` is more than nothing.
/// `None` with no triangle, or past the device's largest texture.
#[must_use]
pub fn bake(
    sheets: &[RoadSheet],
    ends: &[[f32; 4]],
    corner: [f64; 2],
    tune: RoadTune,
) -> Option<Baked> {
    struct Tri {
        corners: [[f32; 5]; 3],
        sheet: usize,
    }
    let mut tris = Vec::new();
    for (sheet, road) in sheets.iter().enumerate() {
        for t in &road.triangles {
            let corners = t.map(|c| {
                [
                    ((f64::from(c[0]) - corner[0]) * 0.01) as f32,
                    c[1] * 0.01,
                    ((f64::from(c[2]) - corner[1]) * 0.01) as f32,
                    c[3],
                    c[4],
                ]
            });
            tris.push(Tri { corners, sheet });
        }
    }
    if tris.is_empty() {
        return None;
    }
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for t in &tris {
        for c in &t.corners {
            lo = [lo[0].min(c[0]), lo[1].min(c[2])];
            hi = [hi[0].max(c[0]), hi[1].max(c[2])];
        }
    }
    let origin = lo.map(|v| (v / BAKE_CORE).floor() * BAKE_CORE);
    let grid = [0, 1].map(|a| ((hi[a] - origin[a]) / BAKE_CORE).floor() as u32 + 1);
    if u64::from(grid[0]) * u64::from(grid[1]) > 1 << 22 {
        return None;
    }
    let reach = BAKE_MARGIN + 2.0 * BAKE_TEXEL * (1 << (BAKE_LEVELS - 1)) as f32;
    let tile_of = |v: f32, a: usize| ((v - origin[a]) / BAKE_CORE).floor() as i64;
    // Each tile's triangles: those whose box, widened by what a tile reads
    // past its square and the carrying past an edge, meets it.
    let mut buckets = std::collections::BTreeMap::<(u32, u32), Vec<usize>>::new();
    let mut kept = std::collections::BTreeSet::<(u32, u32)>::new();
    for (at, t) in tris.iter().enumerate() {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        for c in &t.corners {
            a = [a[0].min(c[0]), a[1].min(c[2])];
            b = [b[0].max(c[0]), b[1].max(c[2])];
        }
        for gz in tile_of(a[1], 1).max(0)..=tile_of(b[1], 1).min(i64::from(grid[1]) - 1) {
            for gx in tile_of(a[0], 0).max(0)..=tile_of(b[0], 0).min(i64::from(grid[0]) - 1) {
                kept.insert((gz as u32, gx as u32));
            }
        }
        let gz0 = tile_of(a[1] - reach, 1).max(0);
        let gz1 = tile_of(b[1] + reach, 1).min(i64::from(grid[1]) - 1);
        let gx0 = tile_of(a[0] - reach, 0).max(0);
        let gx1 = tile_of(b[0] + reach, 0).min(i64::from(grid[0]) - 1);
        for gz in gz0..=gz1 {
            for gx in gx0..=gx1 {
                buckets.entry((gz as u32, gx as u32)).or_default().push(at);
            }
        }
    }
    let tiles: Vec<(u32, u32)> = kept.into_iter().collect();
    let count = tiles.len() as u32;
    let cols = (f64::from(count).sqrt().ceil() as u32).max(1);
    let rows = count.div_ceil(cols);
    let width = cols * BAKE_CELL;
    let entries = u64::from(grid[0]) * u64::from(grid[1]);
    let index_rows = entries.div_ceil(u64::from(width)) as u32;
    let index_row = rows * BAKE_CELL;
    let height = (index_row + index_rows).next_multiple_of(1 << (BAKE_LEVELS - 1));
    if width > BAKE_SIDE || height > BAKE_SIDE || count > u32::from(u16::MAX) {
        return None;
    }
    let fade = tune.end > 0.0 && !ends.is_empty();
    let along = along_max(tune.end.max(0.0));
    let near = (tune.end + 40.0) * 100.0;
    // The metres along to the nearer end near a place on a run's road, as
    // the procedural text tests them: the place in the run's chunk against
    // every end.
    let along_at = |sheet: usize, m: [f32; 2], s: f32| -> f32 {
        if !fade {
            return along;
        }
        let o = sheets[sheet].origin;
        let x = (f64::from(m[0]) * 100.0 + corner[0] - o[0]) as f32;
        let z = (f64::from(m[1]) * 100.0 + corner[1] - o[2]) as f32;
        ends.iter()
            .filter(|e| {
                let (dx, dz) = (x - e[0], z - e[2]);
                dx * dx + dz * dz < near * near
            })
            .map(|e| (s - e[3]).abs())
            .fold(along, f32::min)
    };
    let lift = lift_of(tune);
    // One tile at one level: its texels' bytes, and the texels reached from
    // two heights.
    let draw_tile = |level: u32, gz: u32, gx: u32| -> (Vec<u8>, usize) {
        let step = BAKE_TEXEL * (1 << level) as f32;
        let fp = BAKE_FP * (1 << level) as f32;
        let cell = (BAKE_CELL >> level) as usize;
        let carry = 2.0 * step;
        let mut clashes = 0usize;
        let mut out = vec![0u8; cell * cell * 4];
        let at0 = [
            origin[0] + gx as f32 * BAKE_CORE - BAKE_MARGIN,
            origin[1] + gz as f32 * BAKE_CORE - BAKE_MARGIN,
        ];
        let place = |i: usize, j: usize| {
            [
                at0[0] + (i as f32 + 0.5) * step,
                at0[1] + (j as f32 + 0.5) * step,
            ]
        };
        // The chart at each texel: (distance, height, s, d, sheet).
        let mut best = vec![(f32::MAX, 0.0f32, 0.0f32, 0.0f32, 0usize); cell * cell];
        for &t in buckets.get(&(gz, gx)).map(Vec::as_slice).unwrap_or(&[]) {
            let tri = &tris[t];
            let c = &tri.corners;
            let a = [
                c[0][0].min(c[1][0]).min(c[2][0]) - carry,
                c[0][2].min(c[1][2]).min(c[2][2]) - carry,
            ];
            let b = [
                c[0][0].max(c[1][0]).max(c[2][0]) + carry,
                c[0][2].max(c[1][2]).max(c[2][2]) + carry,
            ];
            let span = |lo: f32, hi: f32, from: f32| {
                let first = (((lo - from) / step) - 0.5).ceil().max(0.0) as usize;
                let last = (((hi - from) / step) - 0.5).floor().min(cell as f32 - 1.0);
                (first, last)
            };
            let (i0, i1) = span(a[0], b[0], at0[0]);
            let (j0, j1) = span(a[1], b[1], at0[1]);
            if i1 < 0.0 || j1 < 0.0 {
                continue;
            }
            for j in j0..=j1 as usize {
                for i in i0..=i1 as usize {
                    let q = place(i, j);
                    let Some(wts) = barycentric(c, q) else {
                        continue;
                    };
                    let dist = plan_distance(c, q, wts);
                    if dist > carry {
                        continue;
                    }
                    let lerp = |k: usize| wts[0] * c[0][k] + wts[1] * c[1][k] + wts[2] * c[2][k];
                    let y = lerp(1);
                    let held = &mut best[j * cell + i];
                    if dist == 0.0 && held.0 == 0.0 {
                        if (y - held.1).abs() > 1.0 {
                            clashes += 1;
                            if y > held.1 {
                                *held = (0.0, y, lerp(3), lerp(4), tri.sheet);
                            }
                        }
                    } else if dist < held.0 {
                        *held = (dist, y, lerp(3), lerp(4), tri.sheet);
                    }
                }
            }
        }
        for j in 0..cell {
            for i in 0..cell {
                let q = place(i, j);
                let held = best[j * cell + i];
                let chart =
                    (held.0 < f32::MAX).then(|| (held.2, held.3, along_at(held.4, q, held.2)));
                let texel = baked_texel(q, fp, chart, lift, along);
                let at = (j * cell + i) * 4;
                for (k, v) in texel.iter().enumerate() {
                    out[at + k] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
        (out, clashes)
    };
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16);
    let mut clashes = 0usize;
    let mut mips = Vec::new();
    for level in 0..BAKE_LEVELS {
        let cell = (BAKE_CELL >> level) as usize;
        let (w, h) = (
            (width >> level).max(1) as usize,
            (height >> level).max(1) as usize,
        );
        let mut bytes = vec![0u8; w * h * 4];
        let drawn: Vec<(Vec<u8>, usize)> = std::thread::scope(|scope| {
            let share = tiles.len().div_ceil(threads).max(1);
            let handles: Vec<_> = tiles
                .chunks(share)
                .map(|chunk| {
                    let draw_tile = &draw_tile;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|&(gz, gx)| draw_tile(level, gz, gx))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        for (number, (tile, reached)) in drawn.iter().enumerate() {
            if level == 0 {
                clashes += reached;
            }
            let (cx, cy) = (
                (number as u32 % cols) as usize,
                (number as u32 / cols) as usize,
            );
            for j in 0..cell {
                let at = ((cy * cell + j) * w + cx * cell) * 4;
                bytes[at..at + cell * 4].copy_from_slice(&tile[j * cell * 4..(j + 1) * cell * 4]);
            }
        }
        if level == 0 {
            let mut number = vec![0u16; entries as usize];
            for (n, &(gz, gx)) in tiles.iter().enumerate() {
                number[(gz * grid[0] + gx) as usize] = n as u16;
            }
            for (e, n) in number.iter().enumerate() {
                let at = ((index_row as usize + e / w) * w + e % w) * 4;
                bytes[at..at + 2].copy_from_slice(&n.to_le_bytes());
            }
        }
        mips.push(bytes);
    }
    Some(Baked {
        width,
        height,
        cols,
        tiles: count,
        index_row,
        origin,
        grid,
        along,
        clashes,
        mips,
    })
}

/// The procedural weight's lines, which the bake's read takes the place of:
/// from the noise's comment to the end of `road_snow_weight`.
const BAKE_FROM: &str =
    "// A noise in [0, 1] of `q` in cells of `scale` (metres), faded to its mean\n";
const BAKE_TO: &str = "    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow);\n}\n";

/// The bake's read (ADR 0252's third amendment, lane snowbake2).
const BAKE_BLOCK: &str = "// **The road's snow's weight baked by place** (ADR 0252's third amendment,
// world-remake-10, lane snowbake2; MERCS_ROAD_SNOW_BAKE): the noises and the
// ends' fade were drawn once at load into tiles over the roads by world x
// and z (`sheet_surface::bake`), each level for the pixel it stands for; the
// fragment finds its tile by the grid's index and reads one sample at the
// level its pixel asks. The edge's line is still worked out from the
// road's own chart (`d`), so it is as sharp as it was.
@group(0) @binding(16) var road_bake_map: texture_2d<f32>;
@group(0) @binding(17) var road_bake_sampler: sampler;

// The snow's share at `p` (x) and the windrow's (y).
fn road_snow_weight(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, uv: vec2<f32>, edged: bool) -> vec2<f32> {
    let m = (frame.blend_origin.xy + p.xz / BLEND_DOMAIN) * (BLEND_DOMAIN * 0.01);
    let fp = max(length(px), length(py)) * 0.01;
    let g = (m - vec2<f32>({ox}, {oz})) * {per_core};
    let cell = clamp(vec2<i32>(floor(g)), vec2<i32>(0), vec2<i32>({gx}, {gz}));
    let i = cell.y * {gw} + cell.x;
    let at = textureLoad(road_bake_map, vec2<i32>(i % {width}, {index_row} + i / {width}), 0);
    let n = i32(at.x * 255.0 + 0.5) + 256 * i32(at.y * 255.0 + 0.5);
    let slot = vec2<f32>(f32(n % {cols}), f32(n / {cols})) * {cell} + {margin} + (g - vec2<f32>(cell)) * {core};
    let b = textureSampleLevel(road_bake_map, road_bake_sampler, slot * vec2<f32>({iw}, {ih}), log2(max(fp, 1e-6) * {per_fp}));
    let reach = mix(b.x, 0.5, smoothstep(2.6, 6.5, fp));
    let tongue = b.y - 0.5;
    let thinned = 0.6 * min(ROAD_K_SURFACE, 1.0);
    let d = max(uv.y * 16.0, 0.0);
    let width = max(ROAD_K_EDGE * mix(0.5, 3.5, smoothstep(0.3, 0.7, reach)), 0.01);
    let dd = d + tongue * 1.4 * min(d, 1.5);
    var edge = 1.0 - smoothstep(0.3 * width, width, dd);
    var windrow = smoothstep(0.05 * width, 0.35 * width, dd) * (1.0 - smoothstep(0.5 * width, 0.9 * width, dd));
    if ROAD_K_EDGE <= 0.0 {
        edge = 0.0;
        windrow = 0.0;
    }
    let thin = mix(b.z, {far_thin}, smoothstep(2.0, 3.5, fp)) * thinned;
{ended}}
";

/// The weight's last line without the ends' fade, and with it.
const BAKE_RETURN: &str = "    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow);\n";
const BAKE_RETURN_ENDED: &str = "    let along = b.w * {along};
    let x = along * mix(0.6, 1.4, reach) + tongue * 2.0 * min(along, 2.0);
    return vec2<f32>(1.0 - (1.0 - edge) * (1.0 - thin), windrow) * smoothstep(0.15 * {k_end}, {k_end}, x);
";

/// **The road's text reading the bake** (ADR 0252's third amendment):
/// `snowed`, the text [`road_patched`] made with no ends, its procedural
/// weight replaced by the bake's read; the ends' fade from the bake where
/// `ended` (the bake was drawn with ends and `tune.end`). `None` where the
/// weight is not found once.
#[must_use]
pub fn bake_patched(snowed: &str, baked: &Baked, tune: RoadTune, ended: bool) -> Option<String> {
    if snowed.matches(BAKE_FROM).count() != 1 || snowed.matches(BAKE_TO).count() != 1 {
        return None;
    }
    let start = snowed.find(BAKE_FROM)?;
    let end = snowed.find(BAKE_TO)? + BAKE_TO.len();
    if end <= start {
        return None;
    }
    let ended = if ended {
        BAKE_RETURN_ENDED
            .replace("{along}", &format!("{:?}", baked.along))
            .replace("{k_end}", &format!("{:?}", tune.end))
    } else {
        BAKE_RETURN.to_owned()
    };
    let far_thin = smoothstep(0.28, 0.64, 0.5 + lift_of(tune)) * (1.0 - 0.7 * 0.15);
    let block = BAKE_BLOCK
        .replace("{ox}", &format!("{:?}", baked.origin[0]))
        .replace("{oz}", &format!("{:?}", baked.origin[1]))
        .replace("{per_core}", &format!("{:?}", 1.0 / BAKE_CORE))
        .replace("{gx}", &(baked.grid[0] - 1).to_string())
        .replace("{gz}", &(baked.grid[1] - 1).to_string())
        .replace("{gw}", &baked.grid[0].to_string())
        .replace("{width}", &baked.width.to_string())
        .replace("{index_row}", &baked.index_row.to_string())
        .replace("{cols}", &baked.cols.to_string())
        .replace("{cell}", &format!("{:?}", BAKE_CELL as f32))
        .replace("{margin}", &format!("{:?}", BAKE_MARGIN / BAKE_TEXEL))
        .replace("{core}", &format!("{:?}", BAKE_CORE / BAKE_TEXEL))
        .replace("{iw}", &format!("{:?}", 1.0 / baked.width as f32))
        .replace("{ih}", &format!("{:?}", 1.0 / baked.height as f32))
        .replace("{per_fp}", &format!("{:?}", 1.0 / BAKE_FP))
        .replace("{far_thin}", &format!("{far_thin:?}"))
        .replace("{ended}", &ended);
    Some(format!("{}{}{}", &snowed[..start], block, &snowed[end..]))
}

/// The world group's two entries more for the bake: its texture and its
/// sampler.
#[must_use]
pub fn bake_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 16,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 17,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

/// The sampled textures a stage needs with the bake beside the lit foot's:
/// where the device has fewer, the snow is today's procedural snow.
pub const BAKE_TEXTURES: u32 = super::mountain_look::LIT_TEXTURES + 1;

/// The bake on the device: its levels, and a sampler that filters within a
/// tile (trilinear, clamped).
#[must_use]
pub fn bake_upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    baked: &Baked,
) -> (wgpu::TextureView, wgpu::Sampler) {
    use wgpu::util::DeviceExt;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("road snow bake"),
            size: wgpu::Extent3d {
                width: baked.width,
                height: baked.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: baked.mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::MipMajor,
        &baked.mips.concat(),
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("road snow bake"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (view, sampler)
}

/// What a world whose sheets take the ground's layer is uploaded with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// The floor image's mean colour, display bytes over 255.
    pub floor: [f32; 3],
    /// The floor's plane, world `y`.
    pub floor_y: f32,
    /// How high above it the foot has eased wholly into the sheet's own
    /// colour, world units.
    pub foot: f32,
    /// The floor's image, whose albedo the mountains' look binds at a
    /// sheet's foot (`mountain_look.rs`); read under its lever alone.
    pub floor_image: Option<usize>,
}

/// The world group's two entries more: the window's copy and its sampler.
#[must_use]
pub fn cover_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 7,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 8,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

/// [`cover_entries`]' resources.
#[must_use]
pub fn cover_bindings<'a>(
    view: &'a wgpu::TextureView,
    sampler: &'a wgpu::Sampler,
) -> [wgpu::BindGroupEntry<'a>; 2] {
    [
        wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::TextureView(view),
        },
        wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
    ]
}

/// **A world call's cover rows** (`frame.sheet_cover`): the eye's world `x`
/// and `z` modulo the foliage's window, then modulo the moisture's wrap, as
/// the ground's `plant_shade.xy` and `plant_keep.xy` (`terrain::plant_terms`);
/// the eye's height above the floor's plane, and 1 where the ground of this
/// frame takes the layer.
#[must_use]
pub fn cover_floats(eye: [f32; 3], floor_y: f32, takes: bool) -> [f32; 8] {
    let within = |v: f32, wrap: f64| f64::from(v).rem_euclid(wrap) as f32;
    let window = mercs_render::device::PLANT_SHADE_WINDOW;
    let wrap = mercs_dressing::foliage::MOISTURE_WRAP;
    [
        within(eye[0], window),
        within(eye[2], window),
        within(eye[0], wrap),
        within(eye[2], wrap),
        (f64::from(eye[1]) - f64::from(floor_y)) as f32,
        if takes { 1.0 } else { 0.0 },
        0.0,
        0.0,
    ]
}

/// The lines the cover stands in the shader's text for, as [`ANCHORS`].
const COVER_ANCHORS: [(&str, &str); 2] = [
    (
        "    fog_layer: FogLayerTerms,\n}\n",
        "    fog_layer: FogLayerTerms,\n    sheet_cover: array<vec4<f32>, 2>,\n}\n",
    ),
    (
        "    return vec4<f32>(lit, albedo.a);\n}\n",
        "    return vec4<f32>(sheet_cover_lit(lit, held, albedo.rgb, p, px, py, in.about.w, weight, draws[in.ids.y].gate.w), albedo.a);\n}\n",
    ),
];

/// The cover's lines after the world's: the window's copy, the ground's own
/// layer reading the cover's rows, and the sheet's colour through it.
fn cover_block(cover: &Cover, layer: &str) -> String {
    let layer = layer
        .replace("frame.plant_shade.xy", "frame.sheet_cover[0].xy")
        .replace("frame.plant_keep.xy", "frame.sheet_cover[0].zw");
    format!(
        "
// **The ground's layer on a remade sheet** (ADR 0211, `sheet_surface.rs`):
// the foliage's window again (a copy of the ground's), the relief ground's
// own lines over it, and `sheet_cover_lit`.
@group(0) @binding(7) var plant_shade_map: texture_2d<f32>;
@group(0) @binding(8) var plant_shade_sampler: sampler;
const PLANT_SHADE_WINDOW: f32 = {window:?};
{layer}
// The floor image's mean colour (display bytes over 255), and how high above
// the floor's plane a foot has eased wholly into its sheet's own colour.
const SHEET_FLOOR: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});
const SHEET_FOOT: f32 = {foot:?};
// **A sheet's lit colour under the ground's layer.** A sheet whose image is
// the floor's own (the word's bit 8): what the steep rock (`rock`) leaves of
// it through the layer, as the relief ground draws its own lit colour. Any
// other remade sheet (bit 9): toward the floor's mean colour in this
// fragment's light and grain, under the layer, from all of it on the floor's
// plane to none `SHEET_FOOT` above. `d` is the fragment's depth, as the
// ground's.
fn sheet_cover_lit(lit: vec3<f32>, light: vec3<f32>, albedo: vec3<f32>, p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, d: f32, rock: f32, word: u32) -> vec3<f32> {{
    if (word & {both}u) == 0u || frame.sheet_cover[1].y < 0.5 {{
        return lit;
    }}
    var share = 1.0 - rock;
    var ground = lit;
    if (word & {ground}u) == 0u {{
        let height = p.y + frame.sheet_cover[1].x;
        share = (1.0 - smoothstep(0.08 * SHEET_FOOT, SHEET_FOOT, height)) * (1.0 - rock);
        if share > 0.0 {{
            var floor_colour = SHEET_FLOOR;
            if LINEAR_LIGHT {{
                floor_colour = srgb_decode(SHEET_FLOOR);
            }}
            let mean = textureSampleLevel(material_albedo, material_sampler, vec2<f32>(0.5), 16.0).rgb;
            let weights = vec3<f32>(0.299, 0.587, 0.114);
            let grain = clamp(dot(albedo, weights) / max(dot(mean, weights), 0.02), 0.6, 1.6);
            ground = floor_colour * grain * light;
        }}
    }}
    if share <= 0.0 {{
        return lit;
    }}
    let moist = foliage_moisture(p);
    let cover = foliage_cover(p, px, py, moist);
    let dressed = foliage_char(foliage_ground(ground, cover.x, d, moist), cover.y);
    return mix(lit, dressed, share);
}}
",
        window = mercs_render::device::PLANT_SHADE_WINDOW as f32,
        r = cover.floor[0],
        g = cover.floor[1],
        b = cover.floor[2],
        foot = cover.foot,
        both = COVER_GROUND | COVER_FOOT,
        ground = COVER_GROUND,
    )
}

/// A band in degrees as the shader's `smoothstep` reads it (`1 - cos`), as
/// `resident_world::textures` packs a material's.
#[must_use]
pub fn slopes(degrees: [f64; 2]) -> [f32; 2] {
    degrees.map(|d| (1.0 - d.to_radians().cos()) as f32)
}

/// The bits of a draw whose sheet takes the band at `index` of the upload's
/// bands; none past [`MAX_BANDS`].
#[must_use]
pub fn band_bits(index: usize) -> u32 {
    if index < MAX_BANDS {
        (index as u32 + 1) << BAND_SHIFT
    } else {
        0
    }
}

/// What the lines below stand in the shader's text for: each must be found
/// exactly once, or the shader is left as it was and the draws' words keep
/// their low byte alone.
const ANCHORS: [(&str, &str); 4] = [
    (
        "    let sheet_word = draws[in.ids.y].gate.w;\n",
        "    let sheet_word = draws[in.ids.y].gate.w & 0xFFu;\n",
    ),
    (
        "&& draws[in.ids.y].gate.w != 2u\n",
        "&& (draws[in.ids.y].gate.w & 0xFFu) != 2u\n",
    ),
    (
        "    let covered = slope_weight(chosen_by);\n",
        "    let covered = sheet_slope_weight(chosen_by, draws[in.ids.y].gate.w);\n",
    ),
    (
        "    var weight = select(0.0, slope_weight(chosen_by), paired);\n",
        "    var weight = select(0.0, sheet_slope_weight(chosen_by, draws[in.ids.y].gate.w), paired);\n",
    ),
];

/// **The world's shader reading the sheets' own surface**: `source` with the
/// draw's word masked where M9 reads it and the steep weight taken through
/// the draw's band where it names one; and, with a `cover` (its terms and
/// the ground's layer's lines), the frame's two rows more and the sheet's
/// colour through the layer. `None` when there is neither a band nor a cover
/// (the text stays as it was) or the text is not the materials' variant's
/// (an anchor missing).
#[must_use]
pub fn patched(source: &str, bands: &[[f32; 2]], cover: Option<(&Cover, &str)>) -> Option<String> {
    if bands.is_empty() && cover.is_none() {
        return None;
    }
    let mut out = source.to_owned();
    let cover_anchors: &[(&str, &str)] = if cover.is_some() { &COVER_ANCHORS } else { &[] };
    for (from, to) in ANCHORS.iter().chain(cover_anchors) {
        if out.matches(from).count() != 1 {
            return None;
        }
        out = out.replacen(from, to, 1);
    }
    if let Some((cover, layer)) = cover {
        out.push_str(&cover_block(cover, layer));
    }
    let mut rows = String::new();
    for (i, band) in bands.iter().take(MAX_BANDS).enumerate() {
        rows.push_str(&format!(
            "    if band == {}u {{ return smoothstep({:?}, {:?}, 1.0 - abs(n.y)); }}\n",
            i + 1,
            band[0],
            band[1]
        ));
    }
    out.push_str(&format!(
        "
// **A remade sheet's own steep band** (ADR 0211, `sheet_surface.rs`): the
// draw's word names it (bits {BAND_SHIFT} on, one past its place); 0 is the
// material's own, `slope_weight`'s.
fn sheet_slope_weight(n: vec3<f32>, word: u32) -> f32 {{
    let band = (word >> {BAND_SHIFT}u) & {BAND_MASK}u;
    if band == 0u || material.slope.w < 0.5 {{ return slope_weight(n); }}
{rows}    return slope_weight(n);
}}
"
    ));
    Some(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn enhanced() -> String {
        super::super::world::shader_source("enhanced")
            .replace("{{MIPS}}", "true")
            .replace("{{LINEAR_LIGHT}}", "true")
            .replace("{{EXPOSURE}}", "1.0")
            .replace("{{SHADING_DEBUG}}", "0u")
    }

    fn validate(source: &str) {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("validates: {e:?}"));
    }

    /// With no band the shader is not touched at all.
    #[test]
    fn no_band_leaves_the_shader_as_it_was() {
        assert_eq!(patched(&enhanced(), &[], None), None);
    }

    /// With bands every anchor is found once, the text names each band and
    /// the shader still validates (memory `a-shader-error-draws-nothing`).
    pub(crate) fn a_band_is_read_by_the_draws_word_and_the_shader_validates() {
        let source = enhanced();
        let bands = [slopes([18.0, 32.0]), slopes([10.0, 20.0])];
        let out = patched(&source, &bands, None).expect("the materials' variant takes the bands");
        assert!(!out.contains("sheet_cover"));
        for (from, to) in ANCHORS {
            assert!(!out.contains(from), "{from}");
            assert_eq!(out.matches(to).count(), 1, "{to}");
        }
        assert!(out.contains("if band == 1u"));
        assert!(out.contains("if band == 2u"));
        assert!(!out.contains("if band == 3u"));
        validate(&out);
    }

    /// The other variants read no material: they are left alone, and the
    /// caller then keeps the words' low byte.
    #[test]
    fn a_variant_without_the_anchors_is_left_alone() {
        let nearest = super::super::world::shader_source("nearest");
        assert_eq!(patched(&nearest, &[slopes([18.0, 32.0])], None), None);
    }

    /// With the cover the frame gains its rows, the sheet's colour goes
    /// through the ground's own layer, and the shader validates, with a
    /// band and without (memory `a-shader-error-draws-nothing`).
    pub(crate) fn the_cover_reads_the_grounds_own_layer_and_the_shader_validates() {
        let source = enhanced();
        let cover = Cover {
            floor: [0.4, 0.5, 0.3],
            floor_y: 0.0,
            foot: 250.0,
            floor_image: None,
        };
        let layer = super::super::terrain::foliage_layer_block();
        for name in [
            "fn foliage_moisture(",
            "fn foliage_cover(",
            "fn foliage_ground(",
            "fn foliage_char(",
        ] {
            assert_eq!(layer.matches(name).count(), 1, "{name}");
        }
        assert!(!layer.contains("{{"), "every constant filled");
        for bands in [&[][..], &[slopes([18.0, 32.0])][..]] {
            let out = patched(&source, bands, Some((&cover, &layer))).expect("the cover is taken");
            for (from, to) in COVER_ANCHORS {
                assert!(!out.contains(from), "{from}");
                assert_eq!(out.matches(to).count(), 1, "{to}");
            }
            // The ground's lines read the cover's rows, never the ground's.
            assert!(!out.contains("frame.plant_"));
            assert!(out.contains("frame.sheet_cover[0].xy"));
            assert!(out.contains("frame.sheet_cover[0].zw"));
            validate(&out);
        }
    }

    /// Unset, the cover reaches the sheets made anew (the owner's checklist
    /// 27: the default); `on` or a number every remade sheet, as the
    /// preview did; `off` none.
    #[test]
    fn the_cover_reaches_the_sheets_made_anew_unless_the_lever_says() {
        let anew = Some((FOOT_METRES, CoverScope::Anew));
        assert_eq!(cover_of(None), anew);
        assert_eq!(cover_of(Some("")), anew);
        assert_eq!(cover_of(Some("anew")), anew);
        assert_eq!(cover_of(Some("-2")), anew);
        assert_eq!(cover_of(Some("off")), None);
        assert_eq!(cover_of(Some(" OFF ")), None);
        assert_eq!(cover_of(Some("0")), None);
        assert_eq!(cover_of(Some("on")), Some((FOOT_METRES, CoverScope::All)));
        assert_eq!(cover_of(Some(" 4 ")), Some((4.0, CoverScope::All)));
        // ADR 0252: `roads` and `roads-bare` are the default's cover with
        // the roads left out of it, and nothing else asks for that.
        assert_eq!(cover_of(Some("roads")), anew);
        assert_eq!(cover_of(Some("roads-bare")), anew);
        assert_eq!(roads_of(Some(" Roads ")), Some(RoadLook::Snow));
        assert_eq!(roads_of(Some("ROADS-bare")), Some(RoadLook::Bare));
        for word in [
            None,
            Some(""),
            Some("on"),
            Some("off"),
            Some("anew"),
            Some("4"),
            Some("roads-snow"),
        ] {
            assert_eq!(roads_of(word), None, "{word:?}");
        }
        // A road piece of a covered sheet keeps its word's other bits and
        // loses the cover's; any other piece, or an empty list, keeps all.
        let word = 1 | band_bits(0) | COVER_FOOT;
        assert_eq!(road_word(word, Some(7), &[(7, 0)]), 1 | band_bits(0));
        assert_eq!(road_word(1 | COVER_GROUND, Some(7), &[(3, 0), (7, 0)]), 1);
        assert_eq!(road_word(word, Some(6), &[(7, 0)]), word);
        assert_eq!(road_word(word, None, &[(7, 0)]), word);
        assert_eq!(road_word(word, Some(7), &[]), word);
        assert_eq!(
            road_word(1 | band_bits(0), Some(7), &[(7, ROAD_SNOW)]),
            1 | band_bits(0)
        );
    }

    /// **The road's snow** (ADR 0252's amendment, world-remake-8): its bits
    /// are taken only by a covered sheet's road piece under `roads`, never
    /// under `roads-bare` (nor unset, whose list is empty), the edge's
    /// chart only where every road of the image lays it; the bits are free
    /// of every other of the word's; and the patched text validates over
    /// the cover's text with the mountains' look's foot and without it,
    /// with the footprints' patch after it, while a text without the
    /// anchors is left alone; a road's ends are its least and greatest `s`,
    /// and the ends' fade adds nothing to the text without ends or under
    /// `end=0` and validates with them (lane roadend).
    pub(crate) fn the_roads_snow_rides_its_own_bits_and_the_shader_validates() {
        let roads = [(9, true), (4, false), (9, true), (5, true), (5, false)];
        assert_eq!(
            road_images(roads.into_iter(), RoadLook::Snow),
            vec![(4, ROAD_SNOW), (5, ROAD_SNOW), (9, ROAD_SNOW | ROAD_EDGE)]
        );
        let bare = road_images(roads.into_iter(), RoadLook::Bare);
        assert_eq!(bare, vec![(4, 0), (5, 0), (9, 0)]);
        let snow = road_images(roads.into_iter(), RoadLook::Snow);
        let snow: Vec<(u32, u32)> = snow.iter().map(|(i, b)| (*i as u32, *b)).collect();
        let bare: Vec<(u32, u32)> = bare.iter().map(|(i, b)| (*i as u32, *b)).collect();
        let word = 1 | band_bits(2) | COVER_FOOT;
        assert_eq!(
            road_word(word, Some(9), &snow),
            1 | band_bits(2) | ROAD_SNOW | ROAD_EDGE
        );
        assert_eq!(
            road_word(word, Some(4), &snow),
            1 | band_bits(2) | ROAD_SNOW
        );
        assert_eq!(road_word(word, Some(9), &bare), 1 | band_bits(2));
        assert_eq!(road_word(word, Some(9), &[]), word);
        assert_eq!(road_word(word, Some(3), &snow), word);
        // An uncovered sheet's piece takes nothing, whatever its image.
        assert_eq!(road_word(1, Some(9), &snow), 1);
        for bit in [ROAD_SNOW, ROAD_EDGE] {
            assert_eq!(bit & (WORD_MASK | COVER_GROUND | COVER_FOOT), 0);
            assert_eq!(bit & band_bits(MAX_BANDS - 1), 0);
            assert_eq!(bit & (BAND_MASK << BAND_SHIFT), 0);
        }
        assert_eq!(road_tune_of(None), RoadTune::default());
        assert_eq!(
            road_tune_of(Some("edge=1.6, surface=0.5,glow=3")),
            RoadTune {
                edge: 1.6,
                surface: 0.5,
                end: ROAD_END_METRES
            }
        );
        assert_eq!(
            road_tune_of(Some("edge=-1,surface=9,end=-3")),
            RoadTune::default()
        );
        assert_eq!(road_tune_of(Some("end=0")).end, 0.0);
        assert_eq!(road_tune_of(Some("end=40")).end, 40.0);
        // A strip's two ends: the least and the greatest `s`, each at its
        // cap's mean place.
        let strip = [
            [0.0, 0.0, -800.0],
            [0.0, 0.0, 800.0],
            [5000.0, 10.0, -800.0],
            [5000.0, 30.0, 800.0],
        ];
        let uvs = [[-0.02, 0.0], [0.03, 0.0], [10.0, 0.0], [10.0, 0.0]];
        assert_eq!(
            road_ends_of(&strip, &uvs),
            Some([([0.0, 0.0, 0.0], -0.32), ([5000.0, 20.0, 0.0], 160.0)])
        );
        assert_eq!(road_ends_of(&strip, &uvs[..3]), None);
        let cover = Cover {
            floor: [0.8, 0.82, 0.86],
            floor_y: 0.0,
            foot: 250.0,
            floor_image: None,
        };
        let layer = super::super::terrain::foliage_layer_block();
        let covered =
            patched(&enhanced(), &[], Some((&cover, &layer))).expect("the cover is taken");
        let tune = road_tune_of(Some("edge=1.6,surface=1.4"));
        let plain =
            road_patched(&covered, tune, false, &[]).expect("the cover's text takes the snow");
        assert!(!plain.contains("mountain_ground("));
        assert!(!plain.contains("road_ended"));
        validate(&plain);
        // The ends' fade: none without ends or under `end=0` (the text lane
        // roadsnow drew, to the byte); with them, read and valid.
        let ends = [
            [-1250.5, 300.0, 80.0, -7.3],
            [9000.0, 25838.0, -40.0, 3822.56],
        ];
        let off = RoadTune { end: 0.0, ..tune };
        assert_eq!(
            road_patched(&covered, off, false, &ends).as_deref(),
            Some(plain.as_str())
        );
        let faded = road_patched(&covered, tune, false, &ends).expect("the ends' fade");
        assert!(faded.contains("* road_ended(s, reach, tongue);"));
        assert!(faded.contains("road_at = p - vec3<f32>(draws[in.ids.y].rows[0].w"));
        assert!(faded.contains("vec4<f32>(9000.0, 25838.0, -40.0, 3822.56)"));
        validate(&faded);
        for lit in [false, true] {
            let look = super::super::mountain_look::chosen();
            let looked =
                super::super::mountain_look::patched(&covered, look, lit).expect("the look");
            let out = road_patched(&looked, RoadTune::default(), true, &[])
                .expect("the look's text takes the snow");
            for (from, to) in ROAD_ANCHORS {
                assert_eq!(out.matches(to).count(), 1, "{from}");
            }
            assert!(out.contains("let ground = mountain_ground("));
            let faded = road_patched(&looked, RoadTune::default(), true, &ends)
                .expect("the look's text takes the ends' fade");
            for (from, to) in ROAD_END_ANCHORS {
                assert_eq!(faded.matches(to).count(), 1, "{from}");
            }
            let printed = super::super::craters::sheet_prints_patched(&faded).unwrap_or(faded);
            validate(&printed);
        }
        // The text without the cover has no `sheet_cover_lit` to read the
        // snow's share: left alone.
        assert_eq!(road_patched(&enhanced(), tune, false, &ends), None);
        // **The bake by place** (ADR 0252's third amendment, lane
        // snowbake2): the lever's words; a road strip 40 m long and 8 m
        // wide, its chart `s` along and `d` to the nearer edge, baked: a
        // texel is what the fragment worked out at its place (found through
        // the grid's index as the shader finds it); a road laid 5 m over it
        // is a clash; and the text reading the bake validates over the
        // look's, with the ends' fade and without.
        assert!(!bake_of(Some("off")) && bake_of(Some(" ON ")));
        assert_eq!(bake_of(None), BAKE_DEFAULT);
        let strip = |lift: f32| {
            let v = |x: f32, z: f32, d: f32| [x, lift, z, x / 100.0, d];
            let (a, b, c) = (v(0.0, 0.0, 0.0), v(0.0, 400.0, 4.0), v(0.0, 800.0, 0.0));
            let (e, f, g) = (
                v(4000.0, 0.0, 0.0),
                v(4000.0, 400.0, 4.0),
                v(4000.0, 800.0, 0.0),
            );
            vec![[a, e, b], [b, e, f], [b, f, c], [c, f, g]]
        };
        let road = RoadSheet {
            origin: [0.0; 3],
            triangles: strip(0.0),
        };
        let corner = [-150_000.0, 260_000.0];
        let tune = RoadTune::default();
        let road_ends = [[0.0, 0.0, 400.0, 0.0f32]];
        let baked = bake(std::slice::from_ref(&road), &road_ends, corner, tune).expect("baked");
        assert_eq!((baked.clashes, baked.mips.len()), (0, BAKE_LEVELS as usize));
        assert_eq!(baked.height % 16, 0);
        let (x, z) = (1234.5f64, 517.25f64);
        let m = [
            ((x - corner[0]) * 0.01) as f32,
            ((z - corner[1]) * 0.01) as f32,
        ];
        let g = [0, 1].map(|a| (m[a] - baked.origin[a]) / BAKE_CORE);
        let i = g[1].floor() as u32 * baked.grid[0] + g[0].floor() as u32;
        let entry =
            (((baked.index_row + i / baked.width) * baked.width + i % baked.width) * 4) as usize;
        let n = u32::from(u16::from_le_bytes([
            baked.mips[0][entry],
            baked.mips[0][entry + 1],
        ]));
        assert!(n < baked.tiles);
        let local = g.map(|g| (g - g.floor()) * BAKE_CORE + BAKE_MARGIN);
        let texel = local.map(|v| (v / BAKE_TEXEL).floor());
        let centre = [0, 1].map(|a| m[a] - local[a] + (texel[a] + 0.5) * BAKE_TEXEL);
        let (s, d) = (
            (centre[0] - m[0]) + x as f32 / 100.0,
            (centre[1] - m[1]) + z as f32 / 100.0,
        );
        let d = if d > 4.0 { 8.0 - d } else { d };
        let along = s.min(along_max(tune.end));
        let want = baked_texel(
            centre,
            BAKE_FP,
            Some((s, d, along)),
            lift_of(tune),
            along_max(tune.end),
        )
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let (cx, cy) = (n % baked.cols, n / baked.cols);
        let at =
            (((cy * BAKE_CELL + texel[1] as u32) * baked.width + cx * BAKE_CELL + texel[0] as u32)
                * 4) as usize;
        let got = &baked.mips[0][at..at + 4];
        for k in 0..4 {
            assert!(
                got[k].abs_diff(want[k]) <= 1,
                "channel {k}: {got:?} {want:?}"
            );
        }
        let over = RoadSheet {
            origin: [0.0; 3],
            triangles: strip(500.0),
        };
        assert!(
            bake(&[road.clone(), over], &road_ends, corner, tune)
                .expect("baked")
                .clashes
                > 0
        );
        assert!(bake(&[], &road_ends, corner, tune).is_none());
        let look = super::super::mountain_look::chosen();
        let looked = super::super::mountain_look::patched(&covered, look, true).expect("the look");
        let snowed = road_patched(&looked, tune, true, &[]).expect("the snow");
        for ended in [false, true] {
            let read = bake_patched(&snowed, &baked, tune, ended).expect("the bake's read");
            assert!(read.contains("textureSampleLevel(road_bake_map, road_bake_sampler"));
            assert!(!read.contains("fn road_noise(") && !read.contains("ROAD_ENDS"));
            assert_eq!(read.contains("smoothstep(0.15 * 25.0, 25.0, x)"), ended);
            let printed = super::super::craters::sheet_prints_patched(&read).unwrap_or(read);
            validate(&printed);
        }
    }

    /// The cover's rows are the ground's own reductions of the eye's place,
    /// and the eye's height above the floor's plane.
    #[test]
    fn the_covers_rows_are_the_grounds_reductions() {
        let window = mercs_render::device::PLANT_SHADE_WINDOW;
        let wrap = mercs_dressing::foliage::MOISTURE_WRAP;
        let rows = cover_floats([-130_000.0, 420.0, 900_000.0], -28.0, true);
        assert_eq!(rows[0], (-130_000.0f64).rem_euclid(window) as f32);
        assert_eq!(rows[1], 900_000.0f64.rem_euclid(window) as f32);
        assert_eq!(rows[2], (-130_000.0f64).rem_euclid(wrap) as f32);
        assert_eq!(rows[3], 900_000.0f64.rem_euclid(wrap) as f32);
        assert_eq!(rows[4], 448.0);
        assert_eq!(rows[5], 1.0);
        assert_eq!(cover_floats([0.0; 3], 0.0, false)[5], 0.0);
        assert_eq!(COVER_BYTES, 4 * rows.len() as u64);
        assert_eq!((COVER_GROUND | COVER_FOOT) & WORD_MASK, 0);
        assert_eq!((COVER_GROUND | COVER_FOOT) & band_bits(MAX_BANDS - 1), 0);
    }

    #[test]
    fn a_band_is_packed_as_a_materials_and_indexed_from_one() {
        let [from, to] = slopes([18.0, 32.0]);
        assert!((from - (1.0 - 18.0f32.to_radians().cos())).abs() < 1e-6);
        assert!((to - (1.0 - 32.0f32.to_radians().cos())).abs() < 1e-6);
        assert_eq!(band_bits(0), 1 << 16);
        assert_eq!(band_bits(2), 3 << 16);
        assert_eq!(band_bits(MAX_BANDS), 0);
        assert_eq!(band_bits(0) & WORD_MASK, 0);
    }
}
