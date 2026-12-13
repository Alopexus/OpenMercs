//! **A remade chassis's cockpit interior** (ADR 0044, build order step 4;
//! `docs/PLAN_COCKPIT_INTERIOR.md`, *Drawing it*): a model the device holds,
//! drawn in the cockpit pass, a sibling of [`super::remade`].
//!
//! **Its surface is painted here, not read from an atlas** (the owner's
//! decision, 2026-09-28): the kit's own review recipe per fragment, from
//! what each face carries in its vertex word (its surface, whether it is a
//! chamfer, its part, its instrument channel) and in its glow. The atlas
//! holds only what may be coarse: the near occlusion (red) for the grime, and
//! how much of the sky a texel sees (green), which the sun is lit by. See
//! `tools/remake/cockpit_bake.py`.
//!
//! **The light is the mission's law** (`raster::intensity_channels`, as
//! `remade.wgsl` has it): the paint's bytes times the intensity, the
//! highlight added in linear, so the cockpit sits in the mission's palette
//! beside the remade Mech and the world through the glass. **The mission's
//! point lights** (explosions, a shot's light) reach it as they reach the
//! remade Mechs, each by its box and cosine, **where its light comes in
//! through the canopy**: each frame the strongest lights take a tile of a
//! shadow atlas, the interior's opaque parts drawn into it as seen from the
//! light, the glass left out ([`SHADOW_SLOTS`]). The tub is closed below the
//! canopy, so the glass is the only way in, and the struts cast their
//! shadows. (The sky a texel sees, which the sun still goes by, cannot tell
//! a light ahead from one behind: it lit the dash's faces from an explosion
//! behind the Mech, through the bulkhead.) Glow is added after. The glass (canopy and instrument covers) is drawn after the rest,
//! blended: see-through, a faint reflection of the mission's sky.
//!
//! **Its instruments** (the plan's step 5, `crate::cockpit_instruments`):
//! each lit face, its light and its glow go by its channel's light, a
//! level and a colour it may be recoloured in ([`powered`]); the screens'
//! faces read a **screen atlas**, the decals' copy the game draws its
//! displays into ([`Hardware::write_interior_instruments`]), its
//! placeholders there until it does.
//!
//! Self-contained within the device, as [`super::remade`] is.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::remade::Sky;
use super::shell_world::textures::Pixels;
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::ResidentFrame;
use mercs_render::math::Vec3;
use std::num::NonZeroU64;
use wgpu::util::DeviceExt;

pub const SHADER: &str = include_str!("interior.wgsl");
/// **The paint's noise** (ADR 0149): appended to the interior's shader
/// and to its paint's bake ([`PAINT_SHADER`]) alike.
pub const NOISE: &str = include_str!("interior_noise.wgsl");
/// **The paint's bake** ([`bake_paint`]), after [`NOISE`].
const PAINT_SHADER: &str = include_str!("interior_paint.wgsl");
/// The interior's parts: the fixed interior, the throttle's lever, the
/// stick's grip, the glass.
pub const PARTS: usize = 4;
/// The glass's place among them.
const GLASS_PART: usize = 3;
/// The surfaces a face may be, in `cockpit_bake.py`'s numbering: the kit's
/// paints, then the lit kinds (glow, decal, print, screen), then the Clan
/// family's clean finishes (`remake_cockpit::SURFACES`).
pub const SURFACES: usize = 24;
/// A vertex's word: the surface in the low byte, then these.
pub const EDGE: u32 = 1 << 8;
pub const PART_SHIFT: u32 = 9;
pub const GLASS: u32 = 1 << 11;
/// On glass: the cover over a display or a lamp, not the canopy.
pub const COVER: u32 = 1 << 12;
pub const CHANNEL_SHIFT: u32 = 16;
/// **The most practical lights** the interior carries: its lit faces
/// gathered into lights (`remake_cockpit::practicals`), and the layout's own
/// (the footwell's).
pub const MAX_PRACTICALS: usize = 48;
/// **The most instrument channels an interior carries**, 0 (a face on
/// none) among them: each a lamp, a gauge's segment or a screen the plan's
/// step 5 drives (the Catapult's 84).
pub const MAX_CHANNELS: usize = 128;
/// A channel's light before the game sets one: its authored colour, full.
pub const AUTHORED: [f32; 4] = [-1.0, -1.0, -1.0, 1.0];
/// **The red warning light's channel** (the owner, 2026-10-02: heat and
/// heavy damage), the last, which no face may take: a layout light naming
/// `"channel": "warning"` goes by it, and it is dark until the game lights
/// it ([`DARK`]).
pub const WARNING_CHANNEL: usize = MAX_CHANNELS - 1;
/// A channel's light off: its authored colour at no level.
pub const DARK: [f32; 4] = [-1.0, -1.0, -1.0, 0.0];
/// How many levels of a redrawn screen are written: the screen atlas's
/// finest four, so a display read from across the cockpit is filtered.
const SCREEN_LEVELS: u32 = 4;

/// **A practical light**: a lit face, or a few that touch, lighting the
/// metal round it. About the eye in the model's axes, as the vertices are;
/// a flat emitter facing `normal`, `flux` its colour times its strength
/// times its area (linear), so at a distance `d` along its normal it gives
/// an irradiance of `flux / (d² + area / π)`, and next to it its own
/// radiance times π. `channel` is the instrument it belongs to (the plan's
/// step 5 powers each), 0 for none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Practical {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub flux: [f32; 3],
    pub area: f32,
    pub channel: u32,
    /// The layout's own light (the footwell's), whose strength is authored
    /// as the light it gives, so not scaled by [`Light::practicals`].
    pub placed: bool,
    /// **A display's light**: its screen faces' middle in the screen
    /// atlas, as [`GlowCard::screen`], so it gives what its picture gives
    /// ([`display_light`]). `None` a lamp's, a legend's or the layout's.
    pub screen: Option<[f32; 2]>,
}

/// The shader's: how fast a display's noise ticks, how deep its supply
/// dips, a lost signal's ghost and its share of the shaking.
const NOISE_RATE: f32 = 30.0;
const NOISE_DIP: f32 = 0.35;
const GHOST: f32 = 0.5;
const LOST_SHAKE: f32 = 0.85;

/// The shader's `hash`, bit for bit, so a display's light dips on the same
/// ticks as its picture.
fn noise_hash(v: [u32; 3]) -> f32 {
    let mut h = v[0]
        .wrapping_mul(1_664_525)
        .wrapping_add(v[1].wrapping_mul(22_695_477))
        .wrapping_add(v[2].wrapping_mul(2_891_336_453))
        .wrapping_add(1_013_904_223);
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
    h ^= h >> 16;
    h as f32 / 4_294_967_295.0
}

/// **How much light a display gives this frame** (the shader's
/// `display_light`, for its glow card; here for its practical): the share
/// of its picture shown, a lost signal's ghost, and its supply's dip on the
/// picture's own ticks. One where `uv`, a place in the screen atlas, lies in
/// no display. The twentieth session's: a display's light on the cockpit
/// went on at full through its drop-outs and blanks, and dimming its
/// channel would have darkened the picture twice.
fn display_light(
    effects: &[mercs_render::device::InteriorScreenEffect],
    atlas: [f32; 2],
    uv: [f32; 2],
    seconds: f32,
) -> f32 {
    let at = [uv[0] * atlas[0], uv[1] * atlas[1]];
    let Some((slot, e)) = effects
        .iter()
        .take(MAX_SCREEN_EFFECTS)
        .enumerate()
        .find(|(_, e)| {
            let [x, y, w, h] = e.rect.map(|v| v as f32);
            at[0] >= x && at[1] >= y && at[0] < x + w && at[1] < y + h
        })
    else {
        return 1.0;
    };
    let lost = e.lost.clamp(0.0, 1.0);
    let disturbed = e.noise.clamp(0.0, 1.0).max(lost * LOST_SHAKE);
    let tick = (seconds * NOISE_RATE) as u32;
    let dip = 1.0 - disturbed * NOISE_DIP * noise_hash([tick, slot as u32, 5]);
    e.shown.clamp(0.0, 1.0) * (1.0 + (GHOST - 1.0) * lost) * dip
}

/// **A lit face's glow** (the owner's "shader-driven screen glow", to be
/// iterated on once the displays carry the game's UI): a card in the face's
/// plane, just in front of it, over the rectangle its faces cover
/// (`centre`, `half` along `right` and `up`, about the eye in the model's
/// axes) and past it by a margin its size sets, fading from the
/// rectangle's edge, added over the interior. Its colour the face's
/// radiance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowCard {
    pub centre: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub normal: [f32; 3],
    pub half: [f32; 2],
    pub radiance: [f32; 3],
    pub channel: u32,
    /// **A display's card**: the middle of its screen faces in the screen
    /// atlas, which finds its display's state as the faces do, so its light
    /// drops out, fades with a lost signal and dips with the display
    /// (the twentieth session's; its own channel would darken the picture
    /// twice). `None` a lamp's or a legend's.
    pub screen: Option<[f32; 2]>,
}
/// The shader's: the irradiance the law's full intensity stands for.
const SUN_IRRADIANCE: f32 = 3.0;
/// The least of full intensity a light inside is worth drawing: a level of
/// the dark paint's bytes, near enough (its hull at 56 of 255).
const PRACTICAL_FLOOR: f32 = 0.004;
/// **`MERCS_COCKPIT_LIGHT_REACH=shortest|shorter|full`**, or the share as a
/// number (ADR 0190, the quality levels' row): the share of its whole reach
/// each of the interior's own lights keeps. A fragment pays for every light
/// whose reach it lies in, so a shorter reach is fewer lights a fragment.
/// **It changes the picture**: a shortened light fades to nothing over the
/// last of its reach (the shader's `PRACTICAL_FADE`) where the whole one
/// stops at a level of the dark paint. Unset or `full`, the whole reach and
/// no fade, every pixel as it was. Read at the interior's upload.
pub const LIGHT_REACH: &str = "MERCS_COCKPIT_LIGHT_REACH";

/// **The share of its whole reach a light of the interior keeps**, from
/// the lever's word: `shortest` half, `shorter` seven tenths, a number held
/// to 0.25 to 1, and the whole for anything else or nothing.
#[must_use]
pub fn reach_share_of(word: Option<&str>) -> f32 {
    let Some(word) = word.map(|w| w.trim().to_ascii_lowercase()) else {
        return 1.0;
    };
    match word.as_str() {
        "shortest" => 0.5,
        "shorter" => 0.7,
        other => other
            .parse::<f32>()
            .ok()
            .filter(|share| share.is_finite())
            .map_or(1.0, |share| share.clamp(0.25, 1.0)),
    }
}

/// How far a card lies in front of its face, clear of it.
const GLOW_LIFT: f32 = 0.6;
/// A card's corner: where, its place against the rectangle's centre, the
/// rectangle's half-sides, its colour, its margin, its channel and its
/// display's place in the screen atlas (below zero, none).
const GLOW_STRIDE: u64 = 4 * (3 + 2 + 2 + 3 + 1 + 1 + 2);
const GLOW_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32x3, 4 => Float32, 5 => Uint32,
    6 => Float32x2
];

/// **How far past its face a glow card reaches**, in its margins: as built,
/// three. The halo adds at most `GLOW_HALO` (0.3, the shader's) times
/// `exp(-2.5 d)` at `d` margins past the face to a channel, its colour held
/// to one (`held`), into a frame of bytes, linear: past 2.11 margins under
/// 0.4 of a level (`0.3 exp(-5.275)` = 0.00153 against 0.4/255 = 0.00157),
/// which the blend's rounding never keeps. **But a card drawn smaller is not
/// the same picture** (K7, measured): its corners move, so its two triangles
/// and their interpolation do, and a halo or veil value on a level's edge
/// rounds the other way. At 2.11 margins 418-450 pixels of 16 desktop frames
/// differ, by one level (two at most), the glow's fragments 35% fewer; at
/// 2.9 margins 402-627, one by ten. **The owner authorized it** (stage 11's
/// Q16, explained in the session, 2026-10-23: "Yes, The glow trim is
/// authorized."), so since K8 the cards are drawn to [`GLOW_SEEN`] by
/// default.
const GLOW_AUTHORED_REACH: f32 = 3.0;
const GLOW_SEEN: f32 = 2.11;
/// **`MERCS_COCKPIT_GLOW_TRIM=on|off|<margins>`** (K7; the default since
/// K8): the glow cards drawn only as far as [`GLOW_SEEN`] (`on`, or unset)
/// or the margins given (1 to 3); `off` draws them to
/// [`GLOW_AUTHORED_REACH`], as built, the picture before. On, a few hundred
/// pixels a frame differ by a level from that ([`GLOW_AUTHORED_REACH`]'s
/// note).
pub const GLOW_TRIM: &str = "MERCS_COCKPIT_GLOW_TRIM";

/// The margins [`GLOW_TRIM`] draws the cards to.
fn glow_reach() -> f32 {
    glow_reach_of(std::env::var(GLOW_TRIM).ok().as_deref())
}

/// [`glow_reach`] for the lever's word: [`GLOW_SEEN`] unset, empty or
/// `on`; [`GLOW_AUTHORED_REACH`] for `off` or a word that is no margin in
/// 1 to 3; else the margins given.
fn glow_reach_of(word: Option<&str>) -> f32 {
    match word.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "on") => GLOW_SEEN,
        Some(v) => v
            .parse::<f32>()
            .ok()
            .filter(|m| (1.0..=GLOW_AUTHORED_REACH).contains(m))
            .unwrap_or(GLOW_AUTHORED_REACH),
    }
}

/// A card's margin: a quarter of its rectangle's side and a unit, held to
/// 1.5 to 8 units, so a lamp's halo is round and a display's a soft frame.
fn glow_margin(half: [f32; 2]) -> f32 {
    (0.25 * (4.0 * half[0] * half[1]).sqrt() + 1.0).clamp(1.5, 8.0)
}
/// **A lit colour powered by its channel** (the shader's `powered`): at its
/// channel's level, in its own colour or, where the channel names one,
/// recoloured: the colour's saturated part (its brightest component less
/// its least) in the channel's, its white kept. So a lamp authored amber
/// lights green as brightly, and its legend's pale text stays readable.
#[must_use]
pub fn powered(colour: [f32; 3], channel: [f32; 4]) -> [f32; 3] {
    let [r, g, b, level] = channel;
    if r < 0.0 {
        colour.map(|c| c * level)
    } else {
        let brightest = colour[0].max(colour[1]).max(colour[2]);
        let least = colour[0].min(colour[1]).min(colour[2]);
        [r, g, b].map(|c| (c * (brightest - least) + least) * level)
    }
}

/// **A screen's finer levels**, each half the last, box-filtered in linear
/// light as the decals' own are (`Pixels::rgba`): the finest first, then
/// down to [`SCREEN_LEVELS`] or a texel.
fn screen_levels(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let srgb = |v: f32| {
        let v = if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    let mut out = vec![(width, height, rgba.to_vec())];
    while out.len() < SCREEN_LEVELS as usize {
        let (pw, ph, previous) = out.last().unwrap();
        let (pw, ph) = (*pw, *ph);
        if pw < 2 || ph < 2 {
            break;
        }
        let (w, h) = (pw / 2, ph / 2);
        let mut next = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let mut sum = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let v = previous[(((y * 2 + dy) * pw + x * 2 + dx) * 4 + c) as usize];
                        sum += if c < 3 {
                            linear(v)
                        } else {
                            f32::from(v) / 255.0
                        };
                    }
                    next[((y * w + x) * 4 + c) as usize] = if c < 3 {
                        srgb(sum * 0.25)
                    } else {
                        (sum * 63.75).round().clamp(0.0, 255.0) as u8
                    };
                }
            }
        }
        out.push((w, h, next));
    }
    out
}

/// The most point lights one frame hands the shader, as the remade Mechs'
/// pipeline takes.
const MAX_LIGHTS: usize = 32;
/// **The shadow atlas**: two by two tiles of `SHADOW_TILE` squared, a
/// direction each, the interior's opaque parts drawn into it as seen from
/// that direction (the glass left out, so light comes in only through it).
pub const SHADOW_SLOTS: usize = 4;
const SHADOW_TILE: u32 = 1024;
/// The half-side of the box a tile covers about the eye: the interior
/// reaches under 200 units (`remake_cockpit`'s test), so a texel is 0.41.
const SHADOW_REACH: f32 = 210.0;
/// A light within this angle of one that has a tile shares it, rather than
/// taking one of its own.
const SHADOW_SHARE_DEGREES: f32 = 5.0;
/// The shader's `Frame` up to the world's shadow terms, then all of it,
/// and the slot a frame's block takes.
const BEFORE_WORLD_SHADOW: u64 = 80
    + 64
    + 3 * PARTS as u64 * 16
    + 5 * 16
    + SHADOW_SLOTS as u64 * 64
    + 2 * MAX_LIGHTS as u64 * 16
    + 16
    + 3 * MAX_PRACTICALS as u64 * 16
    + MAX_CHANNELS as u64 * 16
    + SCREENS_BLOCK
    + CELLS_BLOCK;
/// The shader's `Frame` up to its cells' lights ([`Cells`]).
const BEFORE_CELLS: u64 = BEFORE_WORLD_SHADOW - CELLS_BLOCK;
/// **The world's shadow terms** (G7): the view's `ShadowTerms` (N18), which
/// the interior reads the world's map by where the sun reaches it, after
/// its own blocks.
const FRAME_SIZE: u64 = BEFORE_WORLD_SHADOW + mercs_render::shadow::TERMS_BYTES;
/// The block before the world's shadow terms, the displays' scanlines and state (the shader's
/// `scanlines`, `screen_rects`, `screen_effects` and `screen_signals`), and
/// the sparks' and the smoke's (`damage`).
const SCREENS_BLOCK: u64 = 16 + 3 * MAX_SCREEN_EFFECTS as u64 * 16 + 2 * 16;
const MAX_SCREEN_EFFECTS: usize = mercs_render::device::MAX_INTERIOR_SCREEN_EFFECTS;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;
/// The shader's `Surfaces`: three vec4s a surface.
const SURFACES_SIZE: u64 = 3 * SURFACES as u64 * 16;

/// One corner of the interior, as the vertex buffer holds it: about the eye,
/// in the archive's model axes.
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the occlusion atlas.
    pub uv: [f32; 2],
    /// Into the decals.
    pub decal: [f32; 2],
    /// A glow's colour times its strength, or a decal's strength alone.
    pub glow: [f32; 4],
    /// The surface, [`EDGE`], the part from [`PART_SHIFT`], [`GLASS`] and
    /// the channel from [`CHANNEL_SHIFT`].
    pub word: u32,
}
/// A corner as the vertex buffer holds it: a [`Vertex`], then its cell
/// ([`Cells`]).
const STRIDE: u64 = 64;
const ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2, 4 => Float32x4, 5 => Uint32,
    6 => Uint32
];

/// One of the kit's paints, as `cockpit_kit.py`'s `SURFACES` gives it:
/// linear colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub paint: [f32; 3],
    pub metal: [f32; 3],
    pub rough: f32,
    pub metallic: f32,
    pub wear: f32,
    pub grime: f32,
}

/// **How the interior is lit**, the trial's switches: how much of the
/// mission's ambient reaches it where it sees no sky and where it sees it
/// all, the sun's highlight (`0` for none), how much of the mission's point
/// lights it takes (`1` as the world takes them, `0` none), and how much of
/// a point light the pilot sees through the canopy lights the whole
/// interior, as the light it bounces off what it strikes (`0` none); and
/// `light_view`, which draws the point lights' reach in place of the
/// surface: 1 white where one reaches, red where a face turned to it is in
/// shadow, black where every face is turned away; 2 the cosine alone; 3
/// where the first light's tile is read; 4 the sun's reach, as 1 draws a
/// light's. `outside` sets the outside level in
/// place of the mission's sky ([`outside_level`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub ambient_shut: f32,
    pub ambient_open: f32,
    pub highlight: f32,
    pub light_view: u8,
    pub points: f32,
    pub bounce: f32,
    pub outside: Option<f32>,
    /// How much of its practical lights' light the interior takes (`1` as
    /// their faces' strengths and areas give it), under a night sky and a
    /// day's, blended by how bright it is outside; and of the layout's own
    /// (`1` as authored).
    pub practicals: [f32; 2],
    pub placed: f32,
    /// How strongly the lit faces glow round them (`0` none).
    pub glow: f32,
    /// Whether the sun is shadowed by the interior as it stands (its tile
    /// 0), or goes by the sky each texel sees, baked and fixed to the Mech.
    pub sun_shadow: bool,
    /// **The authored light the interior takes in place of the mission's**
    /// where the frame carries one (E8b: the night arena's under a night
    /// arena's sky); `None` the mission's own.
    pub scene: Option<mercs_render::scene_light::SceneLight>,
}

/// The luminance of `tra1scn1`'s cloud sheet, linear: the mission the
/// interior's daylight was chosen on (`COCKPIT_AMBIENT`), so the level there
/// is one. A census of the 61 missions' sheets (2026-09-28): the night
/// missions `tra3scn1` 0.003, `bet2scn1` and `bet4scn1` 0.014; overcast
/// `spa3scn1` and `mcc2scn1` 0.093; the rest 0.118 and brighter.
pub const DAYLIGHT_SKY: f32 = 0.118;

/// **How bright it is outside**, for the interior's daylight: its ambient
/// and its sun scaled by it, its own lamps and the mission's point lights
/// not. The brighter of the sky (its cloud sheet's mean, or its colour where
/// it has none) and the fog it is seen through, against [`DAYLIGHT_SKY`],
/// at most one: the light a cockpit gets comes in through its canopy, and
/// a night mission's ground is not dark, its sky is. The fog because a
/// mission may draw a dark sheet in a white fog (`spa3scn1`), and the sky
/// because a bright day may fog to black (`out1scn1`); the night missions
/// have both dark.
#[must_use]
pub fn outside_level(sky: &Sky, fog: Option<[u8; 3]>) -> f32 {
    let luminance = |[r, g, b]: [f32; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let sky = luminance(sky.sheet_mean.unwrap_or(sky.sky));
    let fog = fog.map_or(0.0, |c| {
        luminance(c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }))
    });
    (sky.max(fog) / DAYLIGHT_SKY).clamp(0.0, 1.0)
}

/// Everything an interior needs resident. Its indices draw the opaque parts
/// first and the glass from `glass_from`.
pub struct Upload<'a> {
    pub vertices: &'a [Vertex],
    pub indices: &'a [u32],
    pub glass_from: u32,
    pub occlusion: &'a image::RgbaImage,
    pub decals: &'a image::RgbaImage,
    pub surfaces: &'a [Surface],
    /// Each surface's finish: the roughness it is drawn at (0 keeps the
    /// kit's) and its kind (`FINISH_*`).
    pub finishes: &'a [[f32; 2]],
    pub practicals: &'a [Practical],
    pub glows: &'a [GlowCard],
    pub sky: Sky,
    pub light: Light,
}

/// What a surface is under its paint, for the light it reflects: painted or
/// bare metal (the kit's metallic, worn to bare on its edges), plastic, or
/// cloth.
pub const FINISH_METAL: f32 = 0.0;
pub const FINISH_PLASTIC: f32 = 1.0;
pub const FINISH_CLOTH: f32 = 2.0;

/// The pipelines and what they hold, on the device.
pub(super) struct Interior {
    opaque: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    /// **The depth pass** (B2, 2026-10-03): the opaque parts' depth drawn
    /// first with no colour (`fs_depth`), so the shaded pass runs its
    /// fragment shader on the nearest face alone. The package's triangles
    /// lie in no order to the eye, and without it a pixel of the cockpit at
    /// 4K was shaded about four times (the opaque pass 3.4 ms, 0.9 with it,
    /// on an RTX 3090). The same face wins each pixel either way. The two
    /// passes must place every corner at the same depth to the bit, so the
    /// shader's position is `@invariant`; that alone moved a few thousand
    /// single pixels along triangle edges in a 4K frame against the build
    /// before it (most by one or two levels), with the pass on or off. On
    /// by default; `MERCS_COCKPIT_PREPASS=0` turns it off.
    depth: wgpu::RenderPipeline,
    prepass: bool,
    /// **The depth pass drawn before the world** (audit finding 2,
    /// 2026-10-11), at the start of the cockpit's render pass rather than
    /// just before the shaded interior, so the world's fragments behind the
    /// dash fail their depth test instead of being shaded and painted over.
    /// The interior's slice of the depth range lies in front of every world
    /// fragment it hides, so the same fragments win as before. On by
    /// default; `MERCS_COCKPIT_DEPTH_FIRST=0` draws it where it was.
    depth_first: bool,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    occlusion: wgpu::TextureView,
    decals: wgpu::TextureView,
    /// **The paint's mottle, baked** ([`bake_paint`], ADR 0149).
    paint: wgpu::TextureView,
    surfaces: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    glass_from: u32,
    glow: wgpu::RenderPipeline,
    glow_vertices: wgpu::Buffer,
    glow_indices: wgpu::Buffer,
    glow_count: u32,
    /// **The sparks and the smoke** ([`spark_anchors`]): the pipeline, the
    /// anchors on the consoles they come from, and the state the game sets.
    sparks: wgpu::RenderPipeline,
    spark_anchors: wgpu::Buffer,
    spark_anchor_count: u32,
    damage: mercs_render::device::InteriorDamage,
    count: u32,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The shadows: the pipeline that draws the opaque parts' depth into a
    /// tile, its group (the frame's block alone, since the atlas cannot be
    /// read while it is drawn), the atlas and its comparing sampler.
    caster: wgpu::RenderPipeline,
    /// **The tiles' own corners and indices** ([`CASTER_LEVER`]), where the
    /// lever asks; else the tiles draw the interior's own.
    caster_stream: Option<(wgpu::Buffer, wgpu::Buffer)>,
    caster_layout: wgpu::BindGroupLayout,
    caster_group: wgpu::BindGroup,
    shadow_atlas: wgpu::Texture,
    shadows: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    /// **The world's shadow map** (G7), bound where every receiver binds it
    /// (`shadow_map::MAP_BINDING`, `COMPARE_BINDING`), which the interior
    /// reads where the sun reaches it.
    world_shadow: super::shadow_map::Binding,
    sky: Sky,
    light: Light,
    practicals: Vec<Practical>,
    /// **The screens as the game draws them** (the plan's step 5): the
    /// decals' size and levels, which the screens' faces read in place of
    /// the decals, their placeholders there until the game draws over them.
    /// Held as bytes (`Rgba8Unorm`) so the instrument canvas draws into it by
    /// the frame's own law (`super::instrument`), and read as sRGB colour
    /// (`screen_view`).
    screens: wgpu::Texture,
    screen_view: wgpu::TextureView,
    /// Its finest level as bytes, which the canvas draws into.
    screen_target: wgpu::TextureView,
    /// **Its levels 1 to 3 made again** after a drawing, over the texels
    /// the CPU's levels covered (`screen_levels`), each drawn from the one
    /// above it, a 2 by 2 average in linear light, of the screen's own
    /// texels (`SCREEN_MIPS`), by a pass a level. **As the CPU's, and no
    /// more**: rebuilding every level, or only each level's texels wholly
    /// inside the rectangle, both left a thin amber line along the diagonal
    /// of the speed gauge's readout (its two triangles' seam, sampling far
    /// down the levels), which this does not; why is not understood
    /// (2026-09-28, `imports/remake/catapult/cockpit-e2/probe-*`). A screen
    /// seen from so far that it samples level 4 or coarser shows its
    /// placeholder, as it did in part 1.
    mip_pipeline: wgpu::RenderPipeline,
    mip_levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// Each draw's rectangle at the level above it, which it samples inside.
    mip_bounds: wgpu::Buffer,
    /// Each channel's light, [`AUTHORED`] until the game sets it.
    channels: Vec<[f32; 4]>,
    /// **The displays' scanlines and each display's state**, none until
    /// the game sets them.
    scanlines: mercs_render::device::InteriorScanlines,
    screen_effects: Vec<mercs_render::device::InteriorScreenEffect>,
    /// Which upload this is (`Hardware::interior_generation_held`).
    generation: u64,
    /// **The interior in runs of its own order** (K7): each [`CHUNK`]
    /// triangles of the opaque faces and of the glass, with its parts' boxes
    /// at rest; and whether a view leaves out those wholly outside it
    /// (`MERCS_COCKPIT_CHUNK_CULL`, [`Chunk`]).
    chunks: Vec<Chunk>,
    chunk_cull: bool,
    /// Each part's corners' box at rest, every chunk's together, and whether
    /// the interior takes only the lights that can reach it
    /// ([`LIGHT_CULL`]).
    part_boxes: [Option<([f32; 3], [f32; 3])>; PARTS],
    light_cull: bool,
    /// The most lights the interior takes ([`LIGHTS_MOST`]), and whether it
    /// takes lights together as one ([`LIGHT_MERGE`]).
    lights_most: Option<usize>,
    light_merge: Option<usize>,
    /// The share of its whole reach each of its own lights keeps
    /// ([`LIGHT_REACH`]): 1 the whole.
    reach_share: f32,
    /// Each recorded frame block's ranges drawn, opaque and glass, where
    /// [`Interior::chunk_cull`] chose them; a block with none draws whole.
    visible: Vec<(u32, Ranges, Ranges)>,
    /// **The shadow tiles kept** (K7, `MERCS_COCKPIT_SHADOW_CACHE`): what
    /// the atlas was last drawn from ([`Shadows::key`]), so a pass asking
    /// for the same tiles from the same parts' places draws none.
    shadow_cache: bool,
    shadow_drawn: std::cell::Cell<Option<u64>>,
    /// **The tiles held by their lights' ways** ([`SHADOW_HOLD`]): the
    /// hold's degrees, what each slot of the atlas holds, and the pass that
    /// clears one slot before it is drawn again.
    shadow_hold: Option<f32>,
    shadow_held: std::cell::RefCell<[Option<HeldTile>; SHADOW_SLOTS]>,
    tile_clear: Option<wgpu::RenderPipeline>,
    /// **The interior's cells** ([`Cells`], ADR 0149): each one's part and
    /// box at rest, and whether a fragment's light loops go over its cell's
    /// lights alone ([`CELL_CULL`]).
    cells: Vec<(usize, [f32; 3], [f32; 3])>,
    cell_cull: bool,
    /// **Its own lights' bake**, where [`LIGHTS`] asks for it.
    lights: Option<LightBake>,
    /// Whether the display covers walk the interior's own lights
    /// ([`COVER_LAMPS`]).
    cover_lamps: bool,
}

/// Index ranges drawn, in order (K7).
type Ranges = Vec<std::ops::Range<u32>>;

/// The triangles a chunk of the interior takes (K7).
const CHUNK: u32 = 256;
/// **`MERCS_COCKPIT_CHUNK_CULL=off|on`** (K7): a view leaves out the runs
/// of the interior wholly outside it. On by default; `off` draws it whole.
pub const CHUNK_CULL: &str = "MERCS_COCKPIT_CHUNK_CULL";
/// **`MERCS_COCKPIT_SHADOW_CACHE=off|on`** (K7): the shadow tiles are drawn
/// again only when a part or a light's tile has moved. On by default; `off`
/// draws them every pass.
pub const SHADOW_CACHE: &str = "MERCS_COCKPIT_SHADOW_CACHE";
/// **`MERCS_COCKPIT_LIGHT_CULL=on|off`** (the M2's fights, 2026-10-28):
/// the interior takes only the mission's point lights whose reach can meet
/// it, the rest left out of its frame block ([`reaches_interior`]). A light
/// left out added nothing to any of its fragments (each `continue`s on its
/// reach), so every pixel is as it was (the Commando's death in the
/// Catapult, five frames the same to the byte with a third of the lights
/// left out). The interior's lights cost about 5.7 ms of the owner's
/// recorded fight on the M2; this takes about 0.4 of it, since most of a
/// fight's lights reach the cockpit. **On by default everywhere since
/// 2026-10-29** (the 3090 under Vulkan: the Commando's stills and a sig2
/// self-test's frames the same to the byte, the staged fight's GPU wait
/// 0.15 ms less); `off` takes every light, as before. The point-light
/// views (`MERCS_COCKPIT_LIGHT_VIEW`) show the lights kept.
pub const LIGHT_CULL: &str = "MERCS_COCKPIT_LIGHT_CULL";
/// **`MERCS_COCKPIT_LIGHTS_MOST=<n>`** (the M2's fights, 2026-10-28): the
/// interior takes no more than the `n` of the mission's point lights that
/// light it most ([`interior_strength`]), in the frame's order; the world
/// still takes every one. **It changes the picture**: a weak light past
/// the `n` no longer lights the cockpit, which is the owner's call. Unset,
/// every light.
pub const LIGHTS_MOST: &str = "MERCS_COCKPIT_LIGHTS_MOST";
/// **`MERCS_COCKPIT_LIGHT_MERGE=<k>`** (the M2's fights, 2026-10-28; the
/// owner asked for something subtler than [`LIGHTS_MOST`]): the interior
/// takes the `k` of the mission's point lights that light it most as they
/// are, and the rest of each shadow tile as one light ([`merged_lights`]),
/// so its shader's loop takes at most `k` and one a tile. No light's
/// strength at the eye is lost, but a weak light's own direction and
/// falloff across the cockpit are. **It changes the picture**, a little:
/// the owner's call. Unset, every light as it is; **on Android, 2**
/// ([`light_merge_of`]; `off` there for every light).
pub const LIGHT_MERGE: &str = "MERCS_COCKPIT_LIGHT_MERGE";

/// **A run of the interior's triangles in its own order** (K7): its index
/// range and, for each part with a corner in it, that part's corners' box
/// at rest. The view draws the runs it can see in the order the whole draw
/// takes them, so every face it draws lands as it did: a run left out has
/// every corner of every part past one and the same side of the view.
struct Chunk {
    range: std::ops::Range<u32>,
    boxes: [Option<([f32; 3], [f32; 3])>; PARTS],
}

/// The chunks of `indices`, the opaque faces' and the glass's apart.
fn chunks(vertices: &[Vertex], indices: &[u32], glass_from: u32) -> Vec<Chunk> {
    let mut out = Vec::new();
    let count = indices.len() as u32;
    for (from, to) in [(0, glass_from.min(count)), (glass_from.min(count), count)] {
        let mut start = from;
        while start < to {
            let end = (start + 3 * CHUNK).min(to);
            let mut boxes: [Option<([f32; 3], [f32; 3])>; PARTS] = [None; PARTS];
            for &i in &indices[start as usize..end as usize] {
                let Some(v) = vertices.get(i as usize) else {
                    continue;
                };
                let part = ((v.word >> PART_SHIFT) & 3) as usize;
                let b = boxes[part].get_or_insert((v.position, v.position));
                for k in 0..3 {
                    b.0[k] = b.0[k].min(v.position[k]);
                    b.1[k] = b.1[k].max(v.position[k]);
                }
            }
            out.push(Chunk {
                range: start..end,
                boxes,
            });
            start = end;
        }
    }
    out
}

/// **Each part's corners' box at rest**, every chunk's boxes together.
fn part_boxes(chunks: &[Chunk]) -> [Option<([f32; 3], [f32; 3])>; PARTS] {
    let mut out: [Option<([f32; 3], [f32; 3])>; PARTS] = [None; PARTS];
    for chunk in chunks {
        for (part, b) in chunk.boxes.iter().enumerate() {
            if let Some((lo, hi)) = b {
                let o = out[part].get_or_insert((*lo, *hi));
                for k in 0..3 {
                    o.0[k] = o.0[k].min(lo[k]);
                    o.1[k] = o.1[k].max(hi[k]);
                }
            }
        }
    }
    out
}

/// **How far from the eye the interior reaches** as `parts` place it
/// (`[linear | translation]` about the eye, as the shader's `placed`): the
/// farthest corner of any part's box. A rigid transform takes the box to a
/// box, whose farthest point from the eye is a corner, and every fragment
/// lies within its triangle's corners.
fn interior_reach(boxes: &[Option<([f32; 3], [f32; 3])>; PARTS], parts: &[[[f32; 4]; 3]]) -> f32 {
    let mut far = 0.0f32;
    for (b, part) in boxes.iter().zip(parts) {
        let Some((lo, hi)) = b else { continue };
        for corner in 0..8 {
            let v = [
                if corner & 1 == 0 { lo[0] } else { hi[0] },
                if corner & 2 == 0 { lo[1] } else { hi[1] },
                if corner & 4 == 0 { lo[2] } else { hi[2] },
            ];
            let at: [f32; 3] = std::array::from_fn(|r| {
                part[r][0] * v[0] + part[r][1] * v[1] + part[r][2] * v[2] + part[r][3]
            });
            far = far.max((at[0] * at[0] + at[1] * at[1] + at[2] * at[2]).sqrt());
        }
    }
    far
}

/// **Whether a light can reach a point within `reach` of the eye**: `at`
/// the light about the eye, `w` its packed radius (`raster::PointLight::
/// packed_radius`, the shader's `light_reach`): a box of half side `w`
/// while it is positive, a sphere of radius `-w` while it is negative. A
/// fragment `p` has every axis within `reach`, so the box misses it where
/// one axis of `at` lies more than `w + reach` out, and the sphere where
/// `at` lies more than `-w + reach` away. The margin is more than the
/// shader's rounding, so a light kept out never lit a fragment.
fn reaches_interior(at: Vec3, w: f32, reach: f32) -> bool {
    let margin = 1e-3 * (at.length() + reach + w.abs()) + 1e-3;
    if w >= 0.0 {
        at.x.abs() <= w + reach + margin
            && at.y.abs() <= w + reach + margin
            && at.z.abs() <= w + reach + margin
    } else {
        at.length() <= -w + reach + margin
    }
}

/// One of the interior's point lights as its frame block holds it: about
/// the eye, its packed radius (`raster::PointLight::packed_radius`), its
/// colour and its shadow tile.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Packed {
    at: Vec3,
    w: f32,
    colour: [f32; 3],
    tile: u32,
}

/// **The interior's lights, its strongest as they are and the rest of
/// each tile as one** ([`LIGHT_MERGE`]): the `keep` that light it most
/// ([`packed_strength`]) stand as they were; the others of a shadow tile,
/// where there are two or more, become one light, which the tile's shadow
/// tests as it tested each of them. That light holds the whole interior
/// in its box (no falloff), from the members' direction and distance
/// weighted by how strongly each lights the eye, each channel as the
/// members' together there (`(1 - (d / r)^2)^2` under the falloff, one in
/// the box). A tile's others none of which lights the eye stand apart. In
/// the frame's order, a tile's light where its first member was.
fn merged_lights(lights: Vec<Packed>, reach: f32, keep: usize) -> Vec<Packed> {
    let at_eye = |l: &Packed| {
        if l.w >= 0.0 {
            return if l.at.x.abs() <= l.w && l.at.y.abs() <= l.w && l.at.z.abs() <= l.w {
                1.0
            } else {
                0.0
            };
        }
        let q = l.at.dot(l.at) / (l.w * l.w);
        let k = (1.0 - q).max(0.0);
        k * k
    };
    let mut order: Vec<usize> = (0..lights.len()).collect();
    order.sort_by(|&a, &b| {
        packed_strength(&lights[b], reach)
            .total_cmp(&packed_strength(&lights[a], reach))
            .then(a.cmp(&b))
    });
    let mut groups: Vec<Vec<usize>> = order.iter().take(keep).map(|&i| vec![i]).collect();
    let mut by_tile: Vec<(u32, Vec<usize>)> = Vec::new();
    for &i in order.iter().skip(keep) {
        match by_tile.iter_mut().find(|(t, _)| *t == lights[i].tile) {
            Some((_, g)) => g.push(i),
            None => by_tile.push((lights[i].tile, vec![i])),
        }
    }
    for (_, g) in by_tile {
        let total: f32 = g
            .iter()
            .map(|&i| lights[i].colour.iter().copied().fold(0.0f32, f32::max) * at_eye(&lights[i]))
            .sum();
        if g.len() == 1 || total <= 0.0 {
            groups.extend(g.into_iter().map(|i| vec![i]));
        } else {
            groups.push(g);
        }
    }
    for g in &mut groups {
        g.sort_unstable();
    }
    groups.sort_by_key(|g| g[0]);
    let mut out = Vec::with_capacity(groups.len());
    for g in groups {
        if g.len() == 1 {
            out.push(lights[g[0]]);
            continue;
        }
        let weights: Vec<f32> = g
            .iter()
            .map(|&i| lights[i].colour.iter().copied().fold(0.0f32, f32::max) * at_eye(&lights[i]))
            .collect();
        let total: f32 = weights.iter().sum();
        let mut toward = Vec3::new(0.0, 0.0, 0.0);
        let mut distance = 0.0f32;
        for (&i, &s) in g.iter().zip(&weights) {
            let d = lights[i].at.normalised();
            toward = Vec3::new(toward.x + d.x * s, toward.y + d.y * s, toward.z + d.z * s);
            distance += lights[i].at.length() * s / total;
        }
        let toward = toward.normalised();
        out.push(Packed {
            at: Vec3::new(
                toward.x * distance,
                toward.y * distance,
                toward.z * distance,
            ),
            w: distance + reach + 1.0,
            colour: std::array::from_fn(|c| {
                g.iter()
                    .map(|&i| lights[i].colour[c] * at_eye(&lights[i]))
                    .sum::<f32>()
            }),
            tile: lights[g[0]].tile,
        });
    }
    out
}

/// **How strongly a packed light can light the interior**: as
/// [`interior_strength`], from its packed radius.
fn packed_strength(light: &Packed, reach: f32) -> f32 {
    let strength = light.colour.iter().copied().fold(0.0f32, f32::max);
    if light.w >= 0.0 {
        return strength;
    }
    let d = (light.at.length() - reach).max(0.0);
    let q = d * d / (light.w * light.w).max(f32::EPSILON);
    let k = (1.0 - q).max(0.0);
    strength * k * k
}

/// **How strongly a light can light the interior** ([`LIGHTS_MOST`]): its
/// strongest channel by its reach's weight at the interior's nearest
/// point to it, `reach` from the eye toward it (`raster::falloff_weight`
/// under the falloff, one within the box).
fn interior_strength(light: &mercs_render::raster::PointLight, at: Vec3, reach: f32) -> f32 {
    let strength = light.colour.iter().copied().fold(0.0f32, f32::max);
    if !light.falloff {
        return strength;
    }
    let d = (at.length() - reach).max(0.0);
    let q = d * d / (light.radius * light.radius).max(f32::EPSILON);
    let k = (1.0 - q).max(0.0);
    strength * k * k
}

/// **`MERCS_COCKPIT_COVER_LAMPS=off|on`** (the Mali lane, 2026-11-30): the
/// display covers walk the interior's own lights (`on`: as before), or none
/// of them (`off`). **Off by default everywhere** since 2026-12-03 (the
/// owner's word on the desktop's stills: the cockpit's set "Enhanced
/// everywhere"; on Android since 2026-11-30). A cover lies over the panel its lamps
/// stand on, so nearly every lamp is behind its face and adds nothing to it;
/// the walk still loads each lamp's rows and tests it at every pixel of
/// every cover (0.3 to 0.4 ms of the owner's phone's frame). **`off` can
/// change the picture**: a lamp on another panel that mirrors in a cover no
/// longer glints there, and at night the faint sheen the lamps lay across a
/// display's face is dimmer. The mission's lights and the sun are walked as
/// before.
pub const COVER_LAMPS: &str = "MERCS_COCKPIT_COVER_LAMPS";

/// Whether [`COVER_LAMPS`] leaves the covers their lamps.
fn cover_lamps_of(word: Option<&str>) -> bool {
    matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("on")
    )
}

/// **`MERCS_COCKPIT_COVER_LIGHTS=glints|walk`** (2026-12-03, the owner's
/// word to build it; the Mali lane's sixth open item): how a display cover
/// takes its lights. A cover shows a light's highlight and nothing else of
/// it, and it is polished, so the highlight is a narrow lobe about the
/// mirrored ray. `walk`: by the interior's whole light (`light_at`), which
/// reads the sun's shadow tile and the world's shadow map and each point
/// light's tile wherever the light lands on the cover at all, as before.
/// `glints`: by the highlights alone (the shader's `cover_glints`), each
/// reckoned first and its shadow read only where it reaches a sixth of a
/// level of the frame, so nearly every read is left out. **`glints` can
/// change a cover's pixel by the glints it leaves out**, each under that
/// sixth. **`glints` by default** (the owner's word on the figures and the
/// stills, 2026-12-03: the GTX 960's glass row 0.30 ms to 0.23 on sig2scn1
/// and 0.56 to 0.40 in the staged fight; a faint band of sheen on a cover,
/// a level, left out in some frames).
pub const COVER_LIGHTS: &str = "MERCS_COCKPIT_COVER_LIGHTS";

/// Whether a [`COVER_LIGHTS`] word leaves the covers their glints alone:
/// all but `walk`, `off` or `0`.
#[must_use]
pub fn cover_lights_from(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("walk" | "off" | "0")
    )
}

/// **The lights the interior merges by default** ([`LIGHT_MERGE`]): the
/// lever's number (`off` or nought for none), else **2** (the owner's word:
/// on Android on the stills of 2026-11-30, the fight's lights costing the
/// cockpit 2.1 ms of his phone's frame and 1.2 less merged at 2; everywhere
/// on 2026-12-03).
fn light_merge_of(word: Option<&str>) -> Option<usize> {
    match word.map(str::trim) {
        Some(word) => word.parse::<usize>().ok().filter(|k| *k > 0),
        None => Some(2),
    }
}

/// **`MERCS_COCKPIT_LIGHT_CENSUS=on`** (the Mali lane, a measurement
/// instrument): every 600 interior blocks, the frame's point lights as the
/// interior takes them: how many a frame, how many reach it, and how many of
/// those by their strength there (their strongest channel by their reach's
/// weight, in levels of 255) and by their distance. Nothing printed unset.
pub const LIGHT_CENSUS: &str = "MERCS_COCKPIT_LIGHT_CENSUS";

/// [`LIGHT_CENSUS`]'s sums: blocks, lights, kept, by strength (under 1
/// level, under 4, under 16, the rest), by distance (under 30 m, under
/// 100 m, the rest), the tiles asked for.
#[derive(Default)]
struct LightCensus {
    blocks: u64,
    lights: u64,
    kept: u64,
    strength: [u64; 4],
    distance: [u64; 3],
    tiles: u64,
}

fn light_census(
    lights: &[&mercs_render::raster::PointLight],
    places: &[Vec3],
    kept: &[bool],
    reach: f32,
    tiles: usize,
) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var(LIGHT_CENSUS).is_ok_and(|v| v.trim() == "on")) {
        return;
    }
    static SUMS: std::sync::Mutex<LightCensus> = std::sync::Mutex::new(LightCensus {
        blocks: 0,
        lights: 0,
        kept: 0,
        strength: [0; 4],
        distance: [0; 3],
        tiles: 0,
    });
    let mut sums = SUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sums.blocks += 1;
    sums.lights += lights.len() as u64;
    sums.tiles += tiles as u64;
    for ((light, at), kept) in lights.iter().zip(places).zip(kept) {
        if !kept {
            continue;
        }
        sums.kept += 1;
        let levels = interior_strength(light, *at, reach) * 255.0;
        sums.strength[match levels {
            l if l < 1.0 => 0,
            l if l < 4.0 => 1,
            l if l < 16.0 => 2,
            _ => 3,
        }] += 1;
        // The world's units are centimetres.
        sums.distance[match at.length() {
            d if d < 3_000.0 => 0,
            d if d < 10_000.0 => 1,
            _ => 2,
        }] += 1;
    }
    if sums.blocks % 600 == 0 {
        let per = |v: u64| v as f64 / 600.0;
        println!(
            "interior lights census ({LIGHT_CENSUS}): 600 blocks, a block's mean: {:.1} lights, {:.1} reach the interior; by strength there under 1 level {:.1}, under 4 {:.1}, under 16 {:.1}, over {:.1}; within 30 m {:.1}, within 100 m {:.1}, farther {:.1}; {:.2} shadow tiles",
            per(sums.lights),
            per(sums.kept),
            per(sums.strength[0]),
            per(sums.strength[1]),
            per(sums.strength[2]),
            per(sums.strength[3]),
            per(sums.distance[0]),
            per(sums.distance[1]),
            per(sums.distance[2]),
            per(sums.tiles),
        );
        *sums = LightCensus::default();
    }
}

/// A lever on unless it says `off`.
fn lever_on(name: &str) -> bool {
    !std::env::var(name).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **The finer levels made again**, a 2 by 2 average in linear light: the
/// level above read as sRGB colour and filtered at the corner its four
/// texels share, the level written as sRGB colour; **the screen's own
/// texels only**, the point kept inside its rectangle at the level above
/// (`bounds`, one a draw), so a screen's border texels do not take in the
/// image beside it in the atlas, as the CPU's levels did not
/// (`screen_levels`). Taking it in, the seam of a screen's two triangles,
/// where the sampling reaches down the levels, drew a thin line of the
/// amber legend beside the speed gauge's readout across it (2026-09-28).
const SCREEN_MIPS: &str = r"
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;
// Each draw's rectangle at the level above, in its texels: the least and
// the most a point may be, the centres of its edge texels.
@group(0) @binding(2) var<uniform> bounds: array<vec4<f32>, 512>;

struct Varyings {
    @builtin(position) at: vec4<f32>,
    @location(0) @interpolate(flat) draw: u32,
};

@vertex
fn vs_mip(@builtin(vertex_index) i: u32, @builtin(instance_index) draw: u32) -> Varyings {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: Varyings;
    out.at = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.draw = draw;
    return out;
}

@fragment
fn fs_mip(in: Varyings) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    let b = bounds[min(in.draw, 511u)];
    let point = clamp(in.at.xy * 2.0, b.xy, b.zw);
    return textureSampleLevel(source, filtered, point / size, 0.0);
}
";
/// The most rectangles the levels are made again under at once, over all
/// the levels (the uniform array's length).
const MIP_DRAWS: usize = 512;

/// **The screen atlas**: the decals' pixels and levels, held as bytes and
/// drawable, read as sRGB colour. The texture, its sRGB view, and its
/// finest level as bytes.
fn screen_atlas(
    gpu: &super::Gpu,
    pixels: &Pixels,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let texture = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("interior screens"),
            size: wgpu::Extent3d {
                width: pixels.width,
                height: pixels.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: pixels.levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            // Read back for the selftest's `cockpit-screens.png`.
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &pixels.bytes,
    );
    let colour = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
        ..wgpu::TextureViewDescriptor::default()
    });
    let bytes = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(wgpu::TextureFormat::Rgba8Unorm),
        base_mip_level: 0,
        mip_level_count: Some(1),
        ..wgpu::TextureViewDescriptor::default()
    });
    (texture, colour, bytes)
}

/// The pass that makes the screen atlas's finer levels again, and each
/// level's target and its source's binding.
fn screen_mips(
    gpu: &super::Gpu,
    screens: &wgpu::Texture,
) -> (
    wgpu::RenderPipeline,
    Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    wgpu::Buffer,
) {
    let device = &gpu.device;
    let bounds = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("interior screen levels' bounds"),
        size: (MIP_DRAWS * 16) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("interior screen levels"),
        source: wgpu::ShaderSource::Wgsl(SCREEN_MIPS.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("interior screen levels"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior screen levels"),
        layout: Some(
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("interior screen levels"),
                bind_group_layouts: &[&layout],
                push_constant_ranges: &[],
            }),
        ),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_mip"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_mip"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    });
    let filtered = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("interior screen levels"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..wgpu::SamplerDescriptor::default()
    });
    let level = |l: u32| {
        screens.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            base_mip_level: l,
            mip_level_count: Some(1),
            ..wgpu::TextureViewDescriptor::default()
        })
    };
    let levels = (1..SCREEN_LEVELS.min(screens.mip_level_count()))
        .map(|l| {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("interior screen levels"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&level(l - 1)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&filtered),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: bounds.as_entire_binding(),
                    },
                ],
            });
            (level(l), group)
        })
        .collect();
    (pipeline, levels, bounds)
}

impl Interior {
    /// The screen atlas's finest level, as bytes, for the canvas to draw
    /// into, and its size.
    /// The screen atlas itself, for what is copied into it.
    pub(super) fn screen_texture(&self) -> &wgpu::Texture {
        &self.screens
    }

    pub(super) fn screen_target(&self) -> (&wgpu::TextureView, (u32, u32)) {
        let size = self.screens.size();
        (&self.screen_target, (size.width, size.height))
    }

    /// **Make the coarser levels again** under each rectangle of the finest
    /// (`[x, y, width, height]`), after the canvas drew into them: a pass a
    /// level, each rectangle scissored at that level's scale and sampling
    /// only inside itself at the level above (`SCREEN_MIPS`).
    pub(super) fn encode_screen_mips(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        rects: &[[u32; 4]],
    ) {
        let size = self.screens.size();
        // Each draw's rectangle at the level above it, the centres of its
        // edge texels (its middle, where it is under a texel wide).
        let mut bounds: Vec<f32> = Vec::new();
        let mut draws: Vec<Vec<(u32, [u32; 4])>> = Vec::new();
        for k in 0..self.mip_levels.len() {
            let l = k as u32 + 1;
            let (w, h) = ((size.width >> l).max(1), (size.height >> l).max(1));
            let above = (1u32 << (l - 1)) as f32;
            let mut level = Vec::new();
            for &[x, y, rw, rh] in rects {
                // The texels the CPU's levels covered (`screen_levels`): the
                // rectangle's corner and its size each halved and rounded
                // down, a level at a time.
                let (x0, y0) = ((x >> l).min(w), (y >> l).min(h));
                let (x1, y1) = (((x >> l) + (rw >> l)).min(w), ((y >> l) + (rh >> l)).min(h));
                if x1 <= x0 || y1 <= y0 || bounds.len() / 4 >= MIP_DRAWS {
                    continue;
                }
                let lo = [x as f32 / above + 0.5, y as f32 / above + 0.5];
                let hi = [(x + rw) as f32 / above - 0.5, (y + rh) as f32 / above - 0.5];
                let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                let (lo, hi) = (
                    [lo[0].min(mid[0]), lo[1].min(mid[1])],
                    [hi[0].max(mid[0]), hi[1].max(mid[1])],
                );
                level.push(((bounds.len() / 4) as u32, [x0, y0, x1 - x0, y1 - y0]));
                bounds.extend([lo[0], lo[1], hi[0], hi[1]]);
            }
            draws.push(level);
        }
        if bounds.is_empty() {
            return;
        }
        let bytes: Vec<u8> = bounds.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.mip_bounds, 0, &bytes);
        for ((target, source), level) in self.mip_levels.iter().zip(&draws) {
            if level.is_empty() {
                continue;
            }
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior screen levels"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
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
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "interior encode_screen_mips pass");
            pass.set_pipeline(&self.mip_pipeline);
            pass.set_bind_group(0, source, &[]);
            for &(draw, [x, y, w, h]) in level {
                pass.set_scissor_rect(x, y, w, h);
                pass.draw(0..3, draw..draw + 1);
            }
        }
    }
}

/// The uploads so far, across every device: an interior's generation.
static GENERATIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// One recorded draw, replayed in the cockpit's render pass: the frame's
/// block, and the opaque parts or the glass.
pub(super) struct Recorded {
    pub frame: u32,
    pub glass: bool,
    pub glow: bool,
}

/// The shadow tiles a frame's block asks for, drawn before the pass that
/// reads them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shadows {
    pub frame: u32,
    pub slots: u32,
    /// **What the tiles are drawn from** (K7): a hash of the bits of every
    /// part's place and every tile's projection, and the tiles asked for.
    /// The caster reads nothing else, so the same key draws the same atlas.
    pub key: u64,
    /// **The tiles held** ([`SHADOW_HOLD`]): the slots to draw this frame, a
    /// bit each, and what every slot holds once they are drawn. `None`
    /// without the lever: every slot asked for is drawn, by the key.
    pub hold: Option<(u8, [Option<HeldTile>; SHADOW_SLOTS])>,
}

/// **`MERCS_COCKPIT_SHADOW_HOLD=<degrees>|off`** (the Mali lane, 2026-11-30):
/// a shadow tile is kept while its light's way, **as the cockpit sees it**,
/// stays within so many degrees of the way it was drawn from, and only a
/// tile whose light has turned farther is drawn again. `off`, the tiles are
/// drawn whenever a part or a tile's projection moves at all, as before
/// (their key, [`SHADOW_CACHE`]). **2 degrees by default** (the owner's
/// word: on Android on the stills of 2026-11-30, everywhere on 2026-12-03).
///
/// The tiles hold the cockpit as each light sees it, and the cockpit does
/// not move against itself: only the light's way in the cockpit's own axes
/// changes what a tile holds. By the key, a Mech that turns, bobs or is
/// jolted draws every tile again every frame: four tiles of the interior's
/// 69 thousand triangles in a fight, 150 thousand triangles a frame on the
/// owner's phone. A light within 5 degrees of another already shares its
/// tile ([`SHADOW_SHARE_DEGREES`]), so a degree or two of hold is inside
/// what the tiles already allow. **The sun's tile** is held to
/// [`SUN_HOLD_DEGREES`] and drawn again whenever the stick's or the
/// throttle's place in the cockpit moves, so their shadows follow them.
/// A held tile is read through its own projection carried into the frame's
/// axes ([`held_tiles`]), so its shadows stay where it drew them.
pub const SHADOW_HOLD: &str = "MERCS_COCKPIT_SHADOW_HOLD";

/// How far the sun's way may turn in the cockpit before its tile is drawn
/// again: its shadows' edges move a few millimetres across the dash.
const SUN_HOLD_DEGREES: f32 = 0.25;

/// [`SHADOW_HOLD`]'s degrees, `None` for the key.
fn shadow_hold_of(word: Option<&str>) -> Option<f32> {
    let Some(word) = word else {
        return Some(DEFAULT_HOLD_DEGREES);
    };
    let degrees = word.trim().parse::<f32>().ok()?;
    (degrees.is_finite() && degrees > 0.0).then(|| degrees.min(SHADOW_SHARE_DEGREES))
}

/// The hold with no word ([`SHADOW_HOLD`]).
const DEFAULT_HOLD_DEGREES: f32 = 2.0;

/// **What a slot of the shadow atlas holds** ([`SHADOW_HOLD`]): the way to
/// its light in the cockpit's own axes, its projection from those axes
/// (the tile's own, about the eye as it was drawn, times the cockpit's
/// place then), and where the other parts stood in the cockpit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldTile {
    toward: [f32; 3],
    from_cockpit: [f32; 16],
    others: u64,
}

/// A frame's tiles under [`SHADOW_HOLD`] ([`held_tiles`]).
#[derive(Clone, Debug, PartialEq)]
struct HoldPlan {
    /// Each slot's projection from the frame's axes, nought an unused one.
    tiles: [[f32; 16]; SHADOW_SLOTS],
    /// Each asked tile's slot.
    slot_of: Vec<u32>,
    /// The slots to draw, a bit each.
    draw: u8,
    /// What every slot holds once those are drawn.
    held: [Option<HeldTile>; SHADOW_SLOTS],
}

/// Column-major 4 by 4 of three rows `[linear | translation]`.
fn affine4(rows: &[[f32; 4]; 3]) -> [f32; 16] {
    std::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        if row < 3 {
            rows[row][column]
        } else if column == 3 {
            1.0
        } else {
            0.0
        }
    })
}

/// `a * b`, both column-major.
fn mul4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
    })
}

/// The inverse of three rows `[linear | translation]`; `None` where the
/// linear part has none.
fn inverse_rows(rows: &[[f32; 4]; 3]) -> Option<[[f32; 4]; 3]> {
    let m = |r: usize, c: usize| f64::from(rows[r][c]);
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m(r1, c1) * m(r2, c2) - m(r1, c2) * m(r2, c1)
    };
    let det = (0..3).map(|c| m(0, c) * cofactor(0, c)).sum::<f64>();
    if det.abs() < 1e-12 {
        return None;
    }
    let mut out = [[0.0f32; 4]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        // The inverse's (r, c) is the cofactor of (c, r) over the
        // determinant.
        for (c, cell) in row.iter_mut().take(3).enumerate() {
            *cell = (cofactor(c, r) / det) as f32;
        }
        let moved: f64 = row
            .iter()
            .take(3)
            .enumerate()
            .map(|(c, v)| f64::from(*v) * m(c, 3))
            .sum();
        row[3] = -moved as f32;
    }
    Some(out)
}

/// **A frame's tiles against the ones held** ([`SHADOW_HOLD`]): `ways`
/// toward each tile's light in the frame's axes (the sun's first where
/// `sun`), `parts` the frame's rows, `held` what the atlas holds, `degrees`
/// the hold. A tile whose way in the cockpit lies within the hold of a held
/// slot's takes that slot as it stands, its projection carried into this
/// frame's axes; any other takes a slot not taken and is drawn. The sun's
/// is slot 0 always, the shader's. `None` where the cockpit's rows have no
/// inverse (then the key draws them all).
fn held_tiles(
    ways: &[Vec3],
    sun: bool,
    parts: &[[[f32; 4]; 3]],
    held: &[Option<HeldTile>; SHADOW_SLOTS],
    degrees: f32,
) -> Option<HoldPlan> {
    let cockpit = parts.first()?;
    let to_cockpit = inverse_rows(cockpit)?;
    let (from_cockpit, to_cockpit4) = (affine4(cockpit), affine4(&to_cockpit));
    // Where the other parts stand in the cockpit, to a hundredth of a unit:
    // the sun's tile follows the stick and the throttle.
    let others = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for part in parts.iter().skip(1) {
            let relative = mul4(&to_cockpit4, &affine4(part));
            for v in relative {
                ((v * 100.0).round() as i64).hash(&mut hasher);
            }
        }
        hasher.finish()
    };
    let in_cockpit = |way: Vec3| -> [f32; 3] {
        let v: [f32; 3] = std::array::from_fn(|r| {
            to_cockpit[r][0] * way.x + to_cockpit[r][1] * way.y + to_cockpit[r][2] * way.z
        });
        let size = v
            .iter()
            .map(|c| c * c)
            .sum::<f32>()
            .sqrt()
            .max(f32::EPSILON);
        v.map(|c| c / size)
    };
    let mut plan = HoldPlan {
        tiles: [[0.0; 16]; SHADOW_SLOTS],
        slot_of: vec![0; ways.len()],
        draw: 0,
        held: *held,
    };
    let mut taken = [false; SHADOW_SLOTS];
    let mut drawn: Vec<(usize, [f32; 3])> = Vec::new();
    for (j, way) in ways.iter().enumerate().take(SHADOW_SLOTS) {
        let toward = in_cockpit(*way);
        let is_sun = sun && j == 0;
        let limit = if is_sun { SUN_HOLD_DEGREES } else { degrees }
            .to_radians()
            .cos();
        let slots = if is_sun {
            0..1
        } else {
            usize::from(sun)..SHADOW_SLOTS
        };
        let kept = slots
            .filter(|s| !taken[*s])
            .filter_map(|s| {
                let tile = held[s]?;
                let cosine: f32 = tile.toward.iter().zip(&toward).map(|(a, b)| a * b).sum();
                (cosine >= limit && (!is_sun || tile.others == others)).then_some((s, cosine))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match kept {
            Some((s, _)) => {
                taken[s] = true;
                plan.slot_of[j] = s as u32;
                if let Some(tile) = held[s] {
                    plan.tiles[s] = mul4(&tile.from_cockpit, &to_cockpit4);
                }
            }
            None => drawn.push((j, toward)),
        }
    }
    for (j, toward) in drawn {
        let is_sun = sun && j == 0;
        let slots = if is_sun {
            0..1
        } else {
            usize::from(sun)..SHADOW_SLOTS
        };
        // A slot that holds nothing first, then any not taken.
        let free = slots
            .clone()
            .find(|s| !taken[*s] && held[*s].is_none())
            .or_else(|| slots.clone().find(|s| !taken[*s]))?;
        taken[free] = true;
        let projection = shadow_projection(ways[j]);
        plan.slot_of[j] = free as u32;
        plan.tiles[free] = projection;
        plan.draw |= 1 << free;
        plan.held[free] = Some(HeldTile {
            toward,
            from_cockpit: mul4(&projection, &from_cockpit),
            others,
        });
    }
    Some(plan)
}

impl Interior {
    /// The corners and indices the shadow tiles draw `0..glass_from` of: the
    /// tiles' own stream where [`CASTER_LEVER`] made one, else the
    /// interior's.
    fn caster_buffers(&self) -> (&wgpu::Buffer, &wgpu::Buffer) {
        match &self.caster_stream {
            Some((corners, triangles)) => (corners, triangles),
            None => (&self.vertices, &self.indices),
        }
    }

    /// **The ranges a frame block draws** (K7): the opaque faces' or the
    /// glass's, the chunks [`Hardware::record_interior`] kept, or all of
    /// them where it kept none.
    fn ranges(&self, frame: u32, glass: bool) -> Vec<std::ops::Range<u32>> {
        let whole = if glass {
            self.glass_from..self.count
        } else {
            0..self.glass_from
        };
        match self.visible.iter().find(|v| v.0 == frame) {
            Some((_, opaque, _)) if !glass => opaque.clone(),
            Some((_, _, through)) => through.clone(),
            None if whole.is_empty() => Vec::new(),
            None => vec![whole],
        }
    }

    /// The opaque parts' depth pass ([`Interior::depth`]) for the frame
    /// block at `frame`.
    fn encode_depth(&self, pass: &mut wgpu::RenderPass<'_>, frame: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "interior encode_depth");
        if self.glass_from == 0 {
            return;
        }
        pass.set_pipeline(&self.depth);
        pass.set_bind_group(0, &self.group, &[frame]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in self.ranges(frame, false) {
            pass.draw_indexed(range, 0, 0..1);
        }
    }

    fn uniform_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interior uniforms"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind(&mut self, device: &wgpu::Device) {
        let frame = || wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.buffer,
                offset: 0,
                size: NonZeroU64::new(FRAME_SIZE),
            }),
        };
        self.caster_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interior shadows"),
            layout: &self.caster_layout,
            entries: &[frame()],
        });
        let bake_group = self.lights.as_ref().map(|lights| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("interior lights bake"),
                layout: &lights.bake_layout,
                entries: &[
                    frame(),
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.surfaces.as_entire_binding(),
                    },
                ],
            })
        });
        if let Some(lights) = &mut self.lights {
            lights.bake_group = bake_group;
        }
        let [world_map, world_compare] = self.world_shadow.entries();
        self.group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interior"),
            layout: &self.layout,
            entries: &[
                frame(),
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.surfaces.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.occlusion),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.decals),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadows),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&self.screen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&self.paint),
                },
                world_map,
                world_compare,
            ]
            .into_iter()
            .chain(self.lights.iter().flat_map(|lights| {
                [
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: wgpu::BindingResource::TextureView(&lights.map),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: wgpu::BindingResource::TextureView(&lights.way),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::TextureView(&lights.shine),
                    },
                ]
            }))
            .collect::<Vec<_>>(),
        });
    }
}

/// **`MERCS_COCKPIT_CASTER=welded`**: the shadow tiles drawn from a stream
/// of their own ([`caster_mesh`]), a corner its place and its part, 16
/// bytes, the corners that share both held once. The package is exported
/// flat-shaded, so the interior's own buffer holds a corner for each of a
/// place's normals and texels (the Catapult's 88,246 at 36,332 places), 64
/// bytes each, and the tiles draw the whole opaque part from it once a tile
/// a frame: on sig2scn1 526,000 corners a frame, an eighth of all the frame
/// hands the device. The same triangles in the same order at the same
/// places, so the tiles hold the same depths. **Welded by default** (the
/// owner's word, 2026-12-03: the GTX 960's tiles' row 0.35 ms to 0.27, the
/// desktop's stills the same to the byte); `full` (or `off`, `0`) draws
/// them from the interior's own buffer, as before.
pub const CASTER_LEVER: &str = "MERCS_COCKPIT_CASTER";

/// Whether a [`CASTER_LEVER`] word leaves the welded stream on: all but
/// `full`, `off` or `0`.
#[must_use]
pub fn caster_from(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("full" | "off" | "0")
    )
}

/// A corner of the welded caster stream: its place, then its word.
const CASTER_STRIDE: u64 = 16;
const CASTER_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 5 => Uint32];

/// **The shadow tiles' own stream** ([`CASTER_LEVER`]): the opaque
/// triangles' corners (`indices` before `glass_from`), those of one place
/// and one part held once, each 16 bytes (its place, and a word that holds
/// its part alone, where the shader's `PART_SHIFT` reads it), and the
/// opaque indices into them, one for one: triangle `k` is still at `3k`.
fn caster_mesh(vertices: &[Vertex], indices: &[u32], glass_from: u32) -> (Vec<u8>, Vec<u32>) {
    let mut seen = std::collections::HashMap::<([u32; 3], u32), u32>::new();
    let mut corners = Vec::new();
    let opaque = &indices[..(glass_from as usize).min(indices.len())];
    let triangles = opaque
        .iter()
        .map(|&i| {
            let v = &vertices[i as usize];
            let part = (v.word >> PART_SHIFT) & 3;
            let next = seen.len() as u32;
            *seen
                .entry((v.position.map(f32::to_bits), part))
                .or_insert_with(|| {
                    for f in v.position {
                        corners.extend_from_slice(&f.to_le_bytes());
                    }
                    corners.extend_from_slice(&(part << PART_SHIFT).to_le_bytes());
                    next
                })
        })
        .collect();
    (corners, triangles)
}

/// The caster: the opaque parts' depth into one tile of the atlas, the
/// tile the instance names; from the welded stream where `welded`
/// ([`CASTER_LEVER`]).
fn caster(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    welded: bool,
) -> wgpu::RenderPipeline {
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior shadows"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if welded { "vs_caster" } else { "vs_shadow" }),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[if welded {
                wgpu::VertexBufferLayout {
                    array_stride: CASTER_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &CASTER_ATTRIBUTES,
                }
            } else {
                wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SHADOW_FORMAT,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            // A face steep to the light is pushed back by its slope; the
            // fragment's own offset along its normal does the rest.
            bias: wgpu::DepthBiasState {
                constant: 0,
                slope_scale: 1.5,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview: None,
        cache: None,
    })
}

const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A triangle over the viewport at the far plane.
const TILE_CLEAR: &str = "
@vertex
fn vs_clear(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 1.0, 1.0);
}
";

/// **One slot of the shadow atlas cleared** ([`SHADOW_HOLD`]): the far
/// plane written over the viewport, whatever it held, before the slot's
/// tile is drawn again; the other slots keep theirs.
fn tile_clear(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("interior shadow tile clear"),
        source: wgpu::ShaderSource::Wgsl(TILE_CLEAR.into()),
    });
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior shadow tile clear"),
        layout: Some(
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("interior shadow tile clear"),
                bind_group_layouts: &[],
                push_constant_ranges: &[],
            }),
        ),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_clear"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SHADOW_FORMAT,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview: None,
        cache: None,
    })
}

/// **The cells of the interior** (ADR 0149): the most the frame's block
/// holds a word of lights for ([`Cells`]).
pub const MAX_CELLS: usize = 64;
/// The shader's `cells`, a vec4 of words a cell.
const CELLS_BLOCK: u64 = MAX_CELLS as u64 * 16;
/// **`MERCS_COCKPIT_CELL_CULL=on|off`** (ADR 0149): each fragment's light
/// loops go over the lights its cell can take ([`Cells`]); `off` takes
/// every light in every cell, as before. Every pixel is the same either
/// way. On by default.
pub const CELL_CULL: &str = "MERCS_COCKPIT_CELL_CULL";

/// **The interior cut into cells** (ADR 0149), for leaving out of a
/// fragment's light loops the lights that cannot reach it: each part's
/// corners split at the median of the longest side until the part has its
/// share of [`MAX_CELLS`] ([`CELL_SHARES`]), then each cell's box grown over every face any
/// of its corners is a corner of. A fragment's cell is its face's
/// provoking corner's, whichever corner that is, so its face, and the
/// fragment, lie in that cell's box. Boxes at rest, in the part's own axes
/// (the vertices'), placed about the eye each frame by the part's rows.
struct Cells {
    /// Each corner's cell.
    of: Vec<u32>,
    /// Each cell's part and box.
    boxes: Vec<(usize, [f32; 3], [f32; 3])>,
}

/// **Each part's cells** ([`Cells`]): the interior the most; the glass,
/// whose display covers lie across the whole dash and take the lights,
/// eight; the throttle's lever and the stick's grip, each a hand's width,
/// one each.
const CELL_SHARES: [usize; PARTS] = [MAX_CELLS - 10, 1, 1, 8];

fn cells(vertices: &[Vertex], indices: &[u32]) -> Cells {
    let part_of = |v: &Vertex| ((v.word >> PART_SHIFT) & 3) as usize;
    let mut by_part: [Vec<u32>; PARTS] = Default::default();
    for (i, v) in vertices.iter().enumerate() {
        by_part[part_of(v)].push(i as u32);
    }
    let mut of = vec![0u32; vertices.len()];
    let mut parts_of_cells = Vec::new();
    for (part, corners) in by_part.into_iter().enumerate() {
        if corners.is_empty() {
            continue;
        }
        let share = CELL_SHARES[part];
        let mut stack = vec![(corners, share)];
        while let Some((mut corners, share)) = stack.pop() {
            if share <= 1 || corners.len() <= 1 {
                let cell = parts_of_cells.len() as u32;
                parts_of_cells.push(part);
                for &c in &corners {
                    of[c as usize] = cell;
                }
                continue;
            }
            let (lo, hi) = bounds(corners.iter().map(|&c| vertices[c as usize].position));
            let axis = (0..3)
                .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
                .unwrap_or(0);
            let first = share / 2;
            let at = corners.len() * first / share;
            corners.select_nth_unstable_by(at, |&a, &b| {
                vertices[a as usize].position[axis].total_cmp(&vertices[b as usize].position[axis])
            });
            let rest = corners.split_off(at);
            stack.push((rest, share - first));
            stack.push((corners, first));
        }
    }
    let mut boxes: Vec<(usize, [f32; 3], [f32; 3])> = parts_of_cells
        .iter()
        .map(|&part| (part, [f32::INFINITY; 3], [f32::NEG_INFINITY; 3]))
        .collect();
    for face in indices.chunks_exact(3) {
        let (lo, hi) = bounds(face.iter().map(|&i| vertices[i as usize].position));
        for &i in face {
            let cell = &mut boxes[of[i as usize] as usize];
            for k in 0..3 {
                cell.1[k] = cell.1[k].min(lo[k]);
                cell.2[k] = cell.2[k].max(hi[k]);
            }
        }
    }
    Cells { of, boxes }
}

/// The box round `points`.
fn bounds(points: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

/// **A cell's box about the eye**: its corners at rest placed by its part's
/// rows, and the box round them (a rigid turn takes the box to a box, which
/// this holds).
fn placed_box(lo: [f32; 3], hi: [f32; 3], part: &[[f32; 4]; 3]) -> ([f32; 3], [f32; 3]) {
    if lo[0] > hi[0] {
        return (lo, hi);
    }
    bounds((0..8).map(|corner| {
        let v = [
            if corner & 1 == 0 { lo[0] } else { hi[0] },
            if corner & 2 == 0 { lo[1] } else { hi[1] },
            if corner & 4 == 0 { lo[2] } else { hi[2] },
        ];
        std::array::from_fn(|r| {
            part[r][0] * v[0] + part[r][1] * v[1] + part[r][2] * v[2] + part[r][3]
        })
    }))
}

/// The squared distance from `at` to the box.
fn box_distance2(at: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> f32 {
    (0..3)
        .map(|k| {
            let d = (lo[k] - at[k]).max(0.0).max(at[k] - hi[k]);
            d * d
        })
        .sum()
}

/// A margin past the shader's rounding about `at` and the box.
fn cell_margin(at: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> f32 {
    let size = (0..3)
        .map(|k| at[k].abs().max(lo[k].abs()).max(hi[k].abs()))
        .fold(0.0f32, f32::max);
    1e-3 * size + 1e-3
}

/// **Whether a practical can light a point of the box** (the shader's
/// practicals loop): within its reach (`reach2` the squared distance past
/// which it is skipped) and in front of its face somewhere.
fn practical_reaches(
    at: [f32; 3],
    facing: [f32; 3],
    reach2: f32,
    lo: [f32; 3],
    hi: [f32; 3],
) -> bool {
    let margin = cell_margin(at, lo, hi);
    if box_distance2(at, lo, hi) > reach2 + margin * (2.0 * reach2.max(0.0).sqrt() + margin) {
        return false;
    }
    let front = (0..8)
        .map(|corner| {
            let c = [
                if corner & 1 == 0 { lo[0] } else { hi[0] },
                if corner & 2 == 0 { lo[1] } else { hi[1] },
                if corner & 4 == 0 { lo[2] } else { hi[2] },
            ];
            (0..3).map(|k| facing[k] * (c[k] - at[k])).sum::<f32>()
        })
        .fold(f32::NEG_INFINITY, f32::max);
    front > -margin
}

/// **Whether a point light can reach a point of the box** (the shader's
/// `light_reach`): `w` its packed radius, a box of half side `w` while it is
/// positive, a sphere of radius `-w` while it is negative.
fn light_reaches_box(at: [f32; 3], w: f32, lo: [f32; 3], hi: [f32; 3]) -> bool {
    let margin = cell_margin(at, lo, hi) + 1e-3 * w.abs();
    if w >= 0.0 {
        (0..3).all(|k| at[k] - w <= hi[k] + margin && at[k] + w >= lo[k] - margin)
    } else {
        box_distance2(at, lo, hi).sqrt() <= -w + margin
    }
}

/// **The interior's shader**: [`SHADER`], or, for timing a variant of it
/// (B2, 2026-10-03), the WGSL in the file `MERCS_INTERIOR_SHADER` names
/// (the client measurements, the profile under *Verified baseline*). A
/// variant that does not compile shows in the log as the cockpit keeping
/// the archive's shell, and its timings are then the shell's.
///
/// **The paint's noise** ([`NOISE`], ADR 0149) follows either, and **the
/// world's shadow terms and their reading** (G7): the receivers' own WGSL
/// (`shadow_map::receiving`), as every world shader carries it, which the
/// interior's `Frame` ends with and its sun reads.
fn shader_source() -> String {
    let own = match std::env::var_os("MERCS_INTERIOR_SHADER") {
        None => SHADER.to_owned(),
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!(
                    "interior: MERCS_INTERIOR_SHADER {} unread ({error}); the built-in shader drawn",
                    path.to_string_lossy()
                );
                SHADER.to_owned()
            }
        },
    };
    shader_source_of(&own, lights_baked())
}

/// [`shader_source`] for the interior's own text, its lights walked or read
/// from their bake ([`LIGHTS`]).
fn shader_source_of(own: &str, baked: bool) -> String {
    let own = if baked {
        baked_form(own)
    } else {
        own.to_owned()
    };
    format!(
        "{own}\n{NOISE}\n{}",
        super::shadow_map::receiving_at(true, "frame.world_shadow")
    )
}

/// **`MERCS_COCKPIT_PAINT=baked|procedural`** (ADR 0149): the paint's
/// mottle read from its bake ([`bake_paint`]), or taken per fragment as
/// before. Baked by default; `procedural` for comparing.
pub const PAINT: &str = "MERCS_COCKPIT_PAINT";

/// The bake's texels to the occlusion atlas's one a side (ADR 0149): at
/// 2048 the atlas's texel is about 0.54 units of the cockpit, the mottle's
/// finest octave a period of 1.04, so twice as fine holds four texels to
/// that period.
const PAINT_SCALE: u32 = 2;
const PAINT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const PAINT_BAKE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

/// Whether the mottle is read from its bake ([`PAINT`]).
fn paint_baked() -> bool {
    !std::env::var(PAINT).is_ok_and(|v| v.trim().eq_ignore_ascii_case("procedural"))
}

/// **`MERCS_COCKPIT_LIGHTS=baked|walked`** (the Mali lane, 2026-11-30): the
/// interior's own lights read by each opaque fragment from a bake of them
/// in the occlusion atlas's layout ([`LightBake`], `interior_lights.wgsl`),
/// or walked at every fragment as before (`walked`: the shader's text is
/// then as it was, to the byte). **Baked by default** (the owner's word:
/// on Android on the stills of 2026-11-30, everywhere on 2026-12-03, the
/// GTX 960's cockpit rows 3.64 ms to 1.99 on sig2scn1 with the set's other
/// three). On the owner's phone the
/// walk cost 1.8 ms of a 22.5 ms frame (Mali-G1: the fragments wait on the
/// loads of each light's rows). **Baked changes the picture a little**: the
/// diffuse light is the same sum, read between the atlas's texels; the
/// lights' highlight is one lobe that gives the walk's sum for the face's
/// finish from where the eye stood at the bake, so a worn edge, grime and
/// the eye's bob read the same light through their own lobe. A light that
/// changes after the bake is walked as its change ([`light_plan`]). The
/// display covers keep the walk.
pub const LIGHTS: &str = "MERCS_COCKPIT_LIGHTS";

/// Whether [`LIGHTS`] asks for the bake.
fn lights_baked() -> bool {
    lights_baked_of(std::env::var(LIGHTS).ok().as_deref())
}

fn lights_baked_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("walked")
    )
}

/// **`MERCS_COCKPIT_LIGHTS_SIDE=<texels>`**: the baked lights' maps' side,
/// 256 to 4096; unset, the occlusion atlas's own.
pub const LIGHTS_SIDE: &str = "MERCS_COCKPIT_LIGHTS_SIDE";

const LIGHTS_SHADER: &str = include_str!("interior_lights.wgsl");
const LIGHTS_GROW_SHADER: &str = include_str!("interior_lights_grow.wgsl");
/// The baked sum and the highlight's light, linear and unclamped (a lamp's
/// rim is many times the law's full intensity); and the way the highlight's
/// light comes from.
const LIGHT_MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LIGHT_WAY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Each texel's nearest written texel's place (`interior_lights_grow.wgsl`).
const LIGHT_NEAREST_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Uint;

/// **The interior's shader reading its own lights from their bake**
/// ([`LIGHTS`]): `own` with the three edits the bake needs, and
/// `interior_lights.wgsl` after it.
///
/// - The practicals' count is read through `abs`: below nought it says the
///   map holds this frame's lights ([`Hardware::record_interior`]).
/// - `light_at` adds the baked sum and its highlight to its own lights'
///   before the near occlusion takes the sum down.
/// - `fs_main` names the fragment's texel and part before it lights; the
///   glass names none and reads none.
///
/// Each edit must find its line once (the count three times: `light_at`'s,
/// `cover_glints`' and `work_view`'s), or the shader has moved under it.
fn baked_form(own: &str) -> String {
    let edit = |text: &str, from: &str, to: &str, times: usize| -> String {
        assert_eq!(
            text.matches(from).count(),
            times,
            "the baked form's line: {from}"
        );
        text.replace(from, to)
    };
    let text = edit(own, "u32(frame.inside.x)", "u32(abs(frame.inside.x))", 3);
    let text = edit(
        &text,
        "    inside *= near;\n",
        "    {\n        let baked = baked_lights(n, view, m);\n        inside += baked.diffuse;\n        inside_glints += baked.specular;\n    }\n    inside *= near;\n",
        1,
    );
    let lit = "    let lit = light_at(n, in.position, near, sky, m, in.cell);\n";
    let text = edit(
        &text,
        lit,
        &format!(
            "    baked_at = vec3<f32>(in.uv, 1.0);\n    baked_part = (in.word >> PART_SHIFT) & 3u;\n{lit}"
        ),
        1,
    );
    format!("{text}\n{LIGHTS_SHADER}")
}

/// The interior's own lights as a frame's block holds them, for
/// [`Hardware::encode_interior_lights`].
#[derive(Clone, Debug)]
pub(super) struct Lights {
    /// The block's offset.
    pub frame: u32,
    /// The lights the maps are to be drawn from, from this block, before
    /// the pass that reads them; `None` where they stand as they are.
    pub bake: Option<BakedFrom>,
}

/// **What a bake of the interior's lights holds**: the two shares the
/// interior takes them by (its lit faces', the layout's own), and each
/// light's flux and squared reach. The lights' places and the faces turn
/// with the Mech together, so these alone say what the maps hold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BakedFrom {
    gains: [f32; 2],
    lights: Vec<([f32; 3], f32)>,
}

/// What a frame does about its lights' bake ([`light_plan`]): the maps
/// drawn again from the frame's lights, or each light changed since the
/// bake walked as its change (its place among the lights, the change in its
/// flux, the squared reach to walk it to).
#[derive(Clone, Debug, PartialEq)]
struct LightPlan {
    bake: Option<BakedFrom>,
    changes: Vec<(usize, [f32; 3], f32)>,
}

/// How far a light's flux or a share may stand from the baked one and
/// still be it, as a share of it: well under a level of the frame.
const LIGHT_SAME: f32 = 0.002;
/// How many frames the same changes must stand before the maps are drawn
/// again to hold them: a display's flicker under a blow never stands so
/// long, a lamp lit does.
const LIGHT_SETTLE: u32 = 120;

/// **A frame's plan for its lights' bake**: `held` what the maps hold,
/// `now` the frame's lights, `room` the rows left for changes, `stood` how
/// many frames the same changes have stood.
///
/// The maps are drawn again where they hold nothing, where a share has
/// moved (every light then changes at once), where the changes outnumber
/// their rows, and once the same changes have stood [`LIGHT_SETTLE`]
/// frames. Otherwise each light whose flux has moved is walked as its
/// change, out to the farther of its two reaches.
fn light_plan(held: Option<&BakedFrom>, now: BakedFrom, room: usize, stood: u32) -> LightPlan {
    let same = |a: f32, b: f32| (a - b).abs() <= LIGHT_SAME * a.abs().max(b.abs()).max(1e-3);
    let Some(held) = held.filter(|held| {
        held.lights.len() == now.lights.len()
            && held.gains.iter().zip(&now.gains).all(|(a, b)| same(*a, *b))
    }) else {
        return LightPlan {
            bake: Some(now),
            changes: Vec::new(),
        };
    };
    let changes: Vec<(usize, [f32; 3], f32)> = held
        .lights
        .iter()
        .zip(&now.lights)
        .enumerate()
        .filter(|(_, ((was, _), (is, _)))| {
            let brightest = was.iter().chain(is).fold(0.0f32, |m, c| m.max(c.abs()));
            was.iter()
                .zip(is)
                .any(|(a, b)| (a - b).abs() > LIGHT_SAME * brightest.max(1e-3))
        })
        .map(|(i, ((was, was_reach), (is, is_reach)))| {
            (
                i,
                std::array::from_fn(|k| is[k] - was[k]),
                was_reach.max(*is_reach),
            )
        })
        .collect();
    if changes.len() > room || (!changes.is_empty() && stood >= LIGHT_SETTLE) {
        return LightPlan {
            bake: Some(now),
            changes: Vec::new(),
        };
    }
    LightPlan {
        bake: None,
        changes,
    }
}

/// **The baked lights** ([`LIGHTS`]): the maps the opaque faces read, the
/// pass that draws them from a frame's block and the one that grows them
/// past each island's edge, and what they were last drawn from.
struct LightBake {
    bake: wgpu::RenderPipeline,
    grow: wgpu::RenderPipeline,
    grow_group: wgpu::BindGroup,
    /// The frame's block and the surfaces, which the bake reads; its group
    /// made with the interior's ([`Interior::bind`]).
    bake_layout: wgpu::BindGroupLayout,
    bake_group: Option<wgpu::BindGroup>,
    /// The diffuse sum, the highlight's light and its way, as drawn and as
    /// grown.
    drawn: [wgpu::TextureView; 3],
    map: wgpu::TextureView,
    shine: wgpu::TextureView,
    way: wgpu::TextureView,
    side: u32,
    /// Each texel's nearest written one (`interior_lights_grow.wgsl`),
    /// found at the first bake.
    nearest: wgpu::RenderPipeline,
    nearest_group: wgpu::BindGroup,
    nearest_view: wgpu::TextureView,
    nearest_made: std::cell::Cell<bool>,
    /// What the maps hold.
    held: std::cell::RefCell<Option<BakedFrom>>,
    /// The changes last walked (a hash of them) and how many frames they
    /// have stood.
    standing: std::cell::Cell<(u64, u32)>,
    /// How many times the maps were drawn, said at the first and then at
    /// each power of two.
    bakes: std::cell::Cell<u32>,
}

impl LightBake {
    /// **A frame's plan** ([`light_plan`]) for its lights `now` against
    /// what the maps hold, with `room` rows for changes; counts how long
    /// the same changes have stood.
    fn plan(&self, now: BakedFrom, room: usize) -> LightPlan {
        let (last, stood) = self.standing.get();
        let plan = light_plan(self.held.borrow().as_ref(), now, room, stood);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            for (i, change, _) in &plan.changes {
                i.hash(&mut hasher);
                for c in change {
                    c.to_bits().hash(&mut hasher);
                }
            }
            hasher.finish()
        };
        self.standing.set(if plan.bake.is_none() && key == last {
            (key, stood.saturating_add(1))
        } else {
            (key, 0)
        });
        plan
    }

    fn new(device: &wgpu::Device, module: &wgpu::ShaderModule, side: u32) -> Self {
        let target = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let drawn = [
            target("interior lights drawn", LIGHT_MAP_FORMAT),
            target("interior lights' shine drawn", LIGHT_MAP_FORMAT),
            target("interior lights' way drawn", LIGHT_WAY_FORMAT),
        ];
        let map = target("interior lights", LIGHT_MAP_FORMAT);
        let shine = target("interior lights' shine", LIGHT_MAP_FORMAT);
        let way = target("interior lights' way", LIGHT_WAY_FORMAT);
        let targets = [
            Some(LIGHT_MAP_FORMAT.into()),
            Some(LIGHT_MAP_FORMAT.into()),
            Some(LIGHT_WAY_FORMAT.into()),
        ];
        let block = |binding: u32, size: u64, dynamic: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: NonZeroU64::new(size),
            },
            count: None,
        };
        let bake_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interior lights bake"),
            entries: &[block(0, FRAME_SIZE, true), block(1, SURFACES_SIZE, false)],
        });
        let bake = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("interior lights bake"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("interior lights bake"),
                    bind_group_layouts: &[&bake_layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_light_bake"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_light_bake"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            multiview: None,
            cache: None,
        });
        let grow_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("interior_lights_grow.wgsl"),
            source: wgpu::ShaderSource::Wgsl(LIGHTS_GROW_SHADER.into()),
        });
        let loaded = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let places = wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let nearest_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interior lights nearest"),
            entries: &[loaded(0)],
        });
        let grow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interior lights grow"),
            entries: &[loaded(0), loaded(1), loaded(2), places],
        });
        let whole = |label,
                     layout: &wgpu::BindGroupLayout,
                     entry,
                     targets: &[Option<wgpu::ColorTargetState>]| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(
                    &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[layout],
                        push_constant_ranges: &[],
                    }),
                ),
                vertex: wgpu::VertexState {
                    module: &grow_module,
                    entry_point: Some("vs_grow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &grow_module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets,
                }),
                multiview: None,
                cache: None,
            })
        };
        let nearest = whole(
            "interior lights nearest",
            &nearest_layout,
            "fs_nearest",
            &[Some(LIGHT_NEAREST_FORMAT.into())],
        );
        let grow = whole("interior lights grow", &grow_layout, "fs_grow", &targets);
        let nearest_view = target("interior lights nearest", LIGHT_NEAREST_FORMAT);
        let view = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let nearest_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interior lights nearest"),
            layout: &nearest_layout,
            entries: &[view(0, &drawn[0])],
        });
        let grow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interior lights grow"),
            layout: &grow_layout,
            entries: &[
                view(0, &drawn[0]),
                view(1, &drawn[1]),
                view(2, &drawn[2]),
                view(3, &nearest_view),
            ],
        });
        Self {
            bake,
            grow,
            grow_group,
            bake_layout,
            bake_group: None,
            drawn,
            map,
            shine,
            way,
            side,
            nearest,
            nearest_group,
            nearest_view,
            nearest_made: std::cell::Cell::new(false),
            held: std::cell::RefCell::new(None),
            standing: std::cell::Cell::new((0, 0)),
            bakes: std::cell::Cell::new(0),
        }
    }
}

/// **`MERCS_COCKPIT_SHADOW_TAPS=gather|nine`** (ADR 0149): the interior's
/// shadow tiles read by four gathers, weighted as the nine filtered taps
/// weight their texels, or by the nine taps as before. Gather by default.
pub const SHADOW_TAPS: &str = "MERCS_COCKPIT_SHADOW_TAPS";

/// Whether `lit_by` gathers ([`SHADOW_TAPS`]).
fn shadow_gather() -> bool {
    !std::env::var(SHADOW_TAPS).is_ok_and(|v| v.trim().eq_ignore_ascii_case("nine"))
}

/// **`MERCS_COCKPIT_GLASS=canopy|covers|none`** (lane mcc7-fight, round
/// thirteen; a diagnostic, never a look): the glass pass shades the canopy
/// alone, the display covers alone, or neither (`none` or `off`), so the
/// GPU's `interior: glass` row splits by difference. Unset or any other
/// word, both: the look.
pub const GLASS_LEVER: &str = "MERCS_COCKPIT_GLASS";

/// The glass the glass pass shades ([`GLASS_LEVER`]): bit 1 the canopy, bit 2
/// the display covers.
fn glass_keep() -> u32 {
    let keep = glass_keep_of(std::env::var(GLASS_LEVER).ok().as_deref());
    if keep != 3 {
        println!(
            "interior: {GLASS_LEVER} shades only {keep} of the glass (1 the canopy, 2 the covers; a diagnostic)"
        );
    }
    keep
}

fn glass_keep_of(word: Option<&str>) -> u32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("canopy") => 1,
        Some("covers") => 2,
        Some("none" | "off") => 0,
        _ => 3,
    }
}

/// **The paint's mottle baked once** (ADR 0149): the opaque parts drawn
/// into the occlusion atlas's layout by their UV 0 with `fs_bake`, then
/// grown past each island's edge by `fs_grow` into the texture the shaded
/// pass reads. `side` is the texture's.
fn bake_paint(
    gpu: &super::Gpu,
    vertices: &wgpu::Buffer,
    indices: &wgpu::Buffer,
    opaque: u32,
    side: u32,
) -> wgpu::TextureView {
    let device = &gpu.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("interior_paint.wgsl"),
        source: wgpu::ShaderSource::Wgsl(format!("{NOISE}\n{PAINT_SHADER}").into()),
    });
    let target = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let drawn = target(
        "interior paint drawn",
        PAINT_BAKE_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    )
    .create_view(&wgpu::TextureViewDescriptor::default());
    let paint = target(
        "interior paint",
        PAINT_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let paint_view = paint.create_view(&wgpu::TextureViewDescriptor::default());
    let empty = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("interior paint bake"),
        bind_group_layouts: &[],
        push_constant_ranges: &[],
    });
    let bake = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior paint bake"),
        layout: Some(&empty),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_bake"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 24,
                        shader_location: 2,
                    },
                ],
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_bake"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(PAINT_BAKE_FORMAT.into())],
        }),
        multiview: None,
        cache: None,
    });
    let grow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("interior paint grow"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let grow = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior paint grow"),
        layout: Some(
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("interior paint grow"),
                bind_group_layouts: &[&grow_layout],
                push_constant_ranges: &[],
            }),
        ),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_grow"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_grow"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(PAINT_FORMAT.into())],
        }),
        multiview: None,
        cache: None,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("interior paint grow"),
        layout: &grow_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&drawn),
        }],
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("interior paint bake"),
    });
    let attachment = |view| wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    };
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interior paint bake"),
            color_attachments: &[Some(attachment(&drawn))],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = crate::hardware::pass_census::Pass::new(pass, "interior bake_paint pass");
        pass.set_pipeline(&bake);
        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..opaque, 0, 0..1);
    }
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interior paint grow"),
            color_attachments: &[Some(attachment(&paint_view))],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = crate::hardware::pass_census::Pass::new(pass, "interior bake_paint pass");
        pass.set_pipeline(&grow);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    gpu.queue.submit([encoder.finish()]);
    paint_view
}

/// **The tiles for a frame's lights** (about the eye), the sun's first when
/// it casts shadows: the strongest take a
/// tile each, a light within [`SHADOW_SHARE_DEGREES`] of one already given
/// a tile shares it, and once the tiles are taken each light takes the
/// tile nearest its direction. Every light is far from the cockpit against
/// its size (a 4-unit cockpit, lights tens of units off at the least), so a
/// light is a direction here. Returns each tile's projection and each
/// light's tile.
fn shadow_tiles(
    directions: &[Vec3],
    strengths: &[f32],
    sun: Option<Vec3>,
) -> (Vec<[f32; 16]>, Vec<u32>) {
    let (ways, of) = shadow_tile_ways(directions, strengths, sun);
    (ways.iter().map(|&d| shadow_projection(d)).collect(), of)
}

/// [`shadow_tiles`]' tiles as the ways toward their lights, and each
/// light's tile.
fn shadow_tile_ways(
    directions: &[Vec3],
    strengths: &[f32],
    sun: Option<Vec3>,
) -> (Vec<Vec3>, Vec<u32>) {
    let mut order: Vec<usize> = (0..directions.len()).collect();
    order.sort_by(|&a, &b| strengths[b].total_cmp(&strengths[a]));
    let share = SHADOW_SHARE_DEGREES.to_radians().cos();
    // The sun's first, always tile 0 (a light near its direction shares it).
    let mut tiles: Vec<Vec3> = sun.into_iter().collect();
    let mut of = vec![0u32; directions.len()];
    for i in order {
        let d = directions[i];
        let nearest = tiles
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.dot(d).total_cmp(&b.dot(d)))
            .map(|(t, tile)| (t, tile.dot(d)));
        of[i] = match nearest {
            Some((t, cosine)) if cosine >= share || tiles.len() == SHADOW_SLOTS => t as u32,
            _ => {
                tiles.push(d);
                (tiles.len() - 1) as u32
            }
        };
    }
    (tiles, of)
}

/// **A tile's projection**: orthographic along the light's travel, the box
/// of [`SHADOW_REACH`] about the eye into the tile, nearer the light
/// shallower. Column-major, as WGSL reads a `mat4x4`.
fn shadow_projection(toward_light: Vec3) -> [f32; 16] {
    let travel = Vec3::new(-toward_light.x, -toward_light.y, -toward_light.z);
    let up = if travel.y.abs() > 0.99 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let right = up.cross(travel).normalised();
    let above = travel.cross(right);
    let r = SHADOW_REACH;
    let rows = [
        [right.x / r, right.y / r, right.z / r, 0.0],
        [above.x / r, above.y / r, above.z / r, 0.0],
        [
            travel.x / (2.0 * r),
            travel.y / (2.0 * r),
            travel.z / (2.0 * r),
            0.5,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ];
    std::array::from_fn(|i| rows[i % 4][i / 4])
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    glass: bool,
    depth_only: bool,
) -> wgpu::RenderPipeline {
    // The levers the shader takes as overrides (ADR 0149).
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    let constants = [
        ("PAINT_BAKED", on(paint_baked())),
        ("TILE_GATHER", on(shadow_gather())),
        (
            "COVER_GLINTS",
            on(cover_lights_from(
                std::env::var(COVER_LIGHTS).ok().as_deref(),
            )),
        ),
        (
            "GLASS_KEEP",
            f64::from(if glass { glass_keep() } else { 3 }),
        ),
    ];
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some(if glass {
            "interior glass"
        } else if depth_only {
            "interior depth"
        } else {
            "interior"
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &ATTRIBUTES,
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // Seen from inside: the tub's faces look in, a piece's out.
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        // The cockpit pass's slice of the depth range: the interior against
        // itself, the glass tested and not written, over it.
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: !glass,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(if glass {
                "fs_glass"
            } else if depth_only {
                "fs_depth"
            } else {
                "fs_main"
            }),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..wgpu::PipelineCompilationOptions::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format: FRAME_FORMAT,
                blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: if depth_only {
                    wgpu::ColorWrites::empty()
                } else {
                    wgpu::ColorWrites::COLOR
                },
            })],
        }),
        multiview: None,
        cache: None,
    })
}

/// **The glow's pipeline**: the cards, added over the interior and its
/// glass, tested against its depth and not written.
fn glow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior glow"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_glow"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: GLOW_STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &GLOW_ATTRIBUTES,
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_glow"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FRAME_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: add,
                    alpha: add,
                }),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

/// **The consoles the sparks come from**: up to [`SPARK_ANCHORS`] of the
/// lamps' glow cards (a driven channel, smaller than a display), spread
/// over the interior, each the farthest from those chosen before it, the
/// first the first such card; a point lifted off its face, its normal and a
/// seed.
fn spark_anchors(glows: &[GlowCard]) -> Vec<[f32; 7]> {
    let lamps: Vec<&GlowCard> = glows
        .iter()
        .filter(|c| c.channel > 0 && c.half[0].max(c.half[1]) < SPARK_LAMP_HALF)
        .collect();
    let mut chosen: Vec<&GlowCard> = Vec::new();
    while chosen.len() < SPARK_ANCHORS {
        let far = lamps
            .iter()
            .filter(|c| !chosen.iter().any(|d| std::ptr::eq(**c, *d)))
            .map(|c| {
                let near = chosen
                    .iter()
                    .map(|d| {
                        (0..3)
                            .map(|k| (c.centre[k] - d.centre[k]).powi(2))
                            .sum::<f32>()
                    })
                    .fold(f32::MAX, f32::min);
                (c, near)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((card, _)) = far else {
            break;
        };
        chosen.push(card);
    }
    chosen
        .iter()
        .enumerate()
        .map(|(n, c)| {
            let at: [f32; 3] = std::array::from_fn(|k| c.centre[k] + c.normal[k] * GLOW_LIFT);
            [
                at[0],
                at[1],
                at[2],
                c.normal[0],
                c.normal[1],
                c.normal[2],
                n as f32 + 0.37,
            ]
        })
        .collect()
}

/// The most consoles that throw sparks, and the largest half-side a lamp's
/// card may have to be one (a display's is larger).
const SPARK_ANCHORS: usize = 8;
const SPARK_LAMP_HALF: f32 = 12.0;
/// An anchor: where, its normal, its seed.
const SPARK_STRIDE: u64 = 4 * 7;
const SPARK_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32
];
/// Each anchor's particles, the shader's `SPARK_PARTICLES`: sparks, then
/// smoke.
const SPARK_PARTICLES: u32 = 22;

/// **The sparks' and the smoke's pipeline**: a particle's six corners an
/// instance of an anchor, premultiplied over the interior and its glass (a
/// spark adds its light, the smoke covers), tested against its depth and
/// not written.
fn spark_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("interior sparks"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_spark"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: SPARK_STRIDE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &SPARK_ATTRIBUTES,
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_spark"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FRAME_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: over,
                }),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

/// The frame's projection into the viewport's depth range, as
/// [`super::remade`]'s `clip_matrix` makes it.
fn clip_matrix(view_projection: mercs_render::math::Mat4, range: (f32, f32)) -> [f32; 16] {
    let m = view_projection.0;
    let (near, far) = range;
    let mut rows = [[0.0f32; 4]; 4];
    for (row, out) in rows.iter_mut().enumerate() {
        out.copy_from_slice(&m[row * 4..row * 4 + 4]);
    }
    let (z, w) = (rows[2], rows[3]);
    for column in 0..4 {
        let unit = 0.5 * z[column] + 0.5 * w[column];
        rows[2][column] = near * w[column] + (far - near) * unit;
    }
    std::array::from_fn(|i| rows[i % 4][i / 4])
}

/// The shadow atlas read back as an image, one 16-bit depth a texel.
type ShadowAtlasImage = image::ImageBuffer<image::Luma<u16>, Vec<u16>>;

impl Hardware {
    /// **Make a cockpit interior resident**: the pipelines, its vertices,
    /// the occlusion atlas, the decals and the paints. Replaces whatever was
    /// held. An error is the reason, and the caller draws the archive's
    /// shell.
    pub fn upload_interior(&mut self, upload: &Upload<'_>) -> Result<(), String> {
        self.interior = None;
        if upload.surfaces.len() != SURFACES || upload.finishes.len() != SURFACES {
            return Err(format!(
                "the interior names {} surfaces, the shader {SURFACES}",
                upload.surfaces.len()
            ));
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let uniform = |binding: u32, size: u64, dynamic: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: NonZeroU64::new(size),
            },
            count: None,
        };
        let texture = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let world_shadow_entries = super::shadow_map::layout_entries();
        let lights_baked = lights_baked();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interior"),
            entries: &[
                uniform(0, FRAME_SIZE, true),
                uniform(1, SURFACES_SIZE, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(3),
                texture(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture(7),
                texture(8),
                // The world's shadow map (G7), at the bindings every
                // receiver's group 0 lays it out at.
                world_shadow_entries[0],
                world_shadow_entries[1],
            ]
            .into_iter()
            // Its own lights' bake and its way ([`LIGHTS`]).
            .chain(
                lights_baked
                    .then(|| [texture(9), texture(10), texture(11)])
                    .into_iter()
                    .flatten(),
            )
            .collect::<Vec<_>>(),
        });
        let caster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interior shadows"),
            entries: &[uniform(0, FRAME_SIZE, true)],
        });
        let source = shader_source();
        super::world::module_out("interior", &source);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("interior.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("interior"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let opaque = pipeline(device, &pipeline_layout, &module, false, false);
        let glass = pipeline(device, &pipeline_layout, &module, true, false);
        let depth = pipeline(device, &pipeline_layout, &module, false, true);
        let glow = glow_pipeline(device, &pipeline_layout, &module);
        let sparks = spark_pipeline(device, &pipeline_layout, &module);
        let anchors = spark_anchors(upload.glows);
        let spark_anchor_count = anchors.len() as u32;
        let mut anchor_bytes: Vec<u8> = anchors
            .iter()
            .flatten()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        if anchor_bytes.is_empty() {
            anchor_bytes.resize(SPARK_STRIDE as usize, 0);
        }
        let spark_anchors = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior spark anchors"),
            contents: &anchor_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        // The cards' corners, four a card, and their two triangles: out to
        // where the halo can still add a level (K7, `GLOW_TRIM`).
        let glow_reach = glow_reach();
        let mut glow_bytes = Vec::new();
        let mut glow_indices: Vec<u32> = Vec::new();
        for (n, card) in upload.glows.iter().enumerate() {
            let margin = glow_margin(card.half);
            let reach = [
                card.half[0] + glow_reach * margin,
                card.half[1] + glow_reach * margin,
            ];
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let local = [sx * reach[0], sy * reach[1]];
                let at: [f32; 3] = std::array::from_fn(|k| {
                    card.centre[k]
                        + card.normal[k] * GLOW_LIFT
                        + card.right[k] * local[0]
                        + card.up[k] * local[1]
                });
                for f in at
                    .iter()
                    .chain(&local)
                    .chain(&card.half)
                    .chain(&card.radiance)
                    .chain(std::iter::once(&margin))
                {
                    glow_bytes.extend_from_slice(&f.to_le_bytes());
                }
                glow_bytes.extend_from_slice(&card.channel.to_le_bytes());
                for f in card.screen.unwrap_or([-1.0, -1.0]) {
                    glow_bytes.extend_from_slice(&f.to_le_bytes());
                }
            }
            let first = 4 * n as u32;
            glow_indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
        let glow_count = glow_indices.len() as u32;
        if glow_bytes.is_empty() {
            glow_bytes.resize(GLOW_STRIDE as usize, 0);
            glow_indices.extend([0, 0, 0]);
        }
        let glow_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior glow"),
            contents: &glow_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let glow_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior glow indices"),
            contents: &glow_indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::INDEX,
        });
        // **The tiles' own stream** ([`CASTER_LEVER`]).
        let caster_welded = caster_from(std::env::var(CASTER_LEVER).ok().as_deref());
        let caster = caster(
            device,
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("interior shadows"),
                bind_group_layouts: &[&caster_layout],
                push_constant_ranges: &[],
            }),
            &module,
            caster_welded,
        );
        let caster_stream = caster_welded.then(|| {
            let (corners, triangles) =
                caster_mesh(upload.vertices, upload.indices, upload.glass_from);
            println!(
                "interior: the shadow tiles are drawn from a stream of their own, {} corners of 16 bytes for the opaque part's {} triangles, where its own buffer holds {} of 64 ({CASTER_LEVER}=welded)",
                corners.len() / CASTER_STRIDE as usize,
                triangles.len() / 3,
                upload.vertices.len()
            );
            (
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("interior caster corners"),
                    contents: &corners,
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("interior caster indices"),
                    contents: &triangles
                        .iter()
                        .flat_map(|i| i.to_le_bytes())
                        .collect::<Vec<_>>(),
                    usage: wgpu::BufferUsages::INDEX,
                }),
            )
        });
        let shadow_hold = shadow_hold_of(std::env::var(SHADOW_HOLD).ok().as_deref());
        let tile_clear = shadow_hold.map(|degrees| {
            println!(
                "interior: a shadow tile held while its light's way in the cockpit stays within {degrees} degrees of the way it was drawn from ({SHADOW_HOLD})"
            );
            tile_clear(device)
        });
        let side = SHADOW_TILE * 2;
        let shadow_atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("interior shadows"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let shadows = shadow_atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("interior shadows"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..wgpu::SamplerDescriptor::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("interior maps"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..wgpu::SamplerDescriptor::default()
        });
        let cells = cells(upload.vertices, upload.indices);
        let mut bytes = Vec::with_capacity(upload.vertices.len() * STRIDE as usize);
        for (v, cell) in upload.vertices.iter().zip(&cells.of) {
            for f in v
                .position
                .iter()
                .chain(&v.normal)
                .chain(&v.uv)
                .chain(&v.decal)
                .chain(&v.glow)
            {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
            bytes.extend_from_slice(&v.word.to_le_bytes());
            bytes.extend_from_slice(&cell.to_le_bytes());
        }
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior vertices"),
            contents: &bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior indices"),
            contents: &upload
                .indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::INDEX,
        });
        let side = (upload.occlusion.width().max(upload.occlusion.height()) * PAINT_SCALE)
            .clamp(1, device.limits().max_texture_dimension_2d);
        let paint = bake_paint(&self.gpu, &vertices, &indices, upload.glass_from, side);
        let lights = lights_baked.then(|| {
            let side = std::env::var(LIGHTS_SIDE)
                .ok()
                .and_then(|v| v.trim().parse::<u32>().ok())
                .map_or(
                    upload.occlusion.width().max(upload.occlusion.height()),
                    |v| v.clamp(256, 4096),
                )
                .clamp(1, device.limits().max_texture_dimension_2d);
            LightBake::new(device, &module, side)
        });
        let mut paints = Vec::with_capacity(SURFACES_SIZE as usize);
        for (s, finish) in upload.surfaces.iter().zip(upload.finishes) {
            for f in [
                s.paint[0], s.paint[1], s.paint[2], s.rough, s.metal[0], s.metal[1], s.metal[2],
                s.metallic, s.wear, s.grime, finish[0], finish[1],
            ] {
                paints.extend_from_slice(&f.to_le_bytes());
            }
        }
        let surfaces = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interior surfaces"),
            contents: &paints,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        // The occlusion is data, not colour; the decals are sRGB colour.
        let occlusion = Pixels::rgba(upload.occlusion, false)
            .upload(self, "interior occlusion")
            .create_view(&wgpu::TextureViewDescriptor::default());
        let decal_pixels = Pixels::rgba(upload.decals, true);
        let decals = decal_pixels
            .upload(self, "interior decals")
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (screens, screen_view, screen_target) = screen_atlas(&self.gpu, &decal_pixels);
        let (mip_pipeline, mip_levels, mip_bounds) = screen_mips(&self.gpu, &screens);
        let buffer = Interior::uniform_buffer(&self.gpu.device, 4 * FRAME_SLOT);
        let mut interior = Interior {
            opaque,
            glass,
            depth,
            prepass: !std::env::var("MERCS_COCKPIT_PREPASS").is_ok_and(|v| v == "0"),
            depth_first: !std::env::var("MERCS_COCKPIT_DEPTH_FIRST").is_ok_and(|v| v == "0"),
            layout,
            sampler,
            occlusion,
            decals,
            paint,
            surfaces,
            vertices,
            indices,
            glass_from: upload.glass_from,
            glow,
            glow_vertices,
            glow_indices,
            glow_count,
            sparks,
            spark_anchors,
            spark_anchor_count,
            damage: mercs_render::device::InteriorDamage::default(),
            count: upload.indices.len() as u32,
            buffer,
            group: self.gpu.blank.clone(),
            caster,
            caster_stream,
            caster_layout,
            caster_group: self.gpu.blank.clone(),
            shadow_atlas,
            shadows,
            shadow_sampler,
            world_shadow: self.gpu.shadow.binding(),
            sky: upload.sky,
            light: upload.light,
            practicals: upload
                .practicals
                .iter()
                .take(MAX_PRACTICALS)
                .copied()
                .collect(),
            screens,
            screen_view,
            screen_target,
            mip_pipeline,
            mip_levels,
            mip_bounds,
            channels: {
                let mut channels = vec![AUTHORED; MAX_CHANNELS];
                channels[WARNING_CHANNEL] = DARK;
                channels
            },
            scanlines: mercs_render::device::InteriorScanlines::default(),
            screen_effects: Vec::new(),
            generation: GENERATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
            chunks: chunks(upload.vertices, upload.indices, upload.glass_from),
            chunk_cull: lever_on(CHUNK_CULL),
            part_boxes: [None; PARTS],
            light_cull: lever_on(LIGHT_CULL),
            lights_most: std::env::var(LIGHTS_MOST)
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok()),
            light_merge: light_merge_of(std::env::var(LIGHT_MERGE).ok().as_deref()),
            reach_share: reach_share_of(super::shadow_map::word(LIGHT_REACH).as_deref()),
            visible: Vec::new(),
            shadow_cache: lever_on(SHADOW_CACHE),
            shadow_drawn: std::cell::Cell::new(None),
            shadow_hold,
            shadow_held: std::cell::RefCell::new([None; SHADOW_SLOTS]),
            tile_clear,
            cells: cells.boxes,
            cell_cull: lever_on(CELL_CULL),
            lights,
            cover_lamps: cover_lamps_of(std::env::var(COVER_LAMPS).ok().as_deref()),
        };
        if !interior.cover_lamps {
            println!(
                "interior: the display covers walk none of its own lights ({COVER_LAMPS}=off)"
            );
        }
        interior.part_boxes = part_boxes(&interior.chunks);
        if let Some(lights) = &interior.lights {
            println!(
                "interior: its own {} lights read from a bake of them, {} texels a side, the display covers' walked ({LIGHTS}=baked)",
                interior.practicals.len(),
                lights.side
            );
        }
        println!(
            "interior: {} chunks of {CHUNK} triangles, {} ({CHUNK_CULL}); the shadow tiles {} ({SHADOW_CACHE}); the glow cards out to {glow_reach} margins ({GLOW_TRIM}) (K7)",
            interior.chunks.len(),
            if interior.chunk_cull {
                "those wholly outside a view left out"
            } else {
                "every one drawn"
            },
            if interior.shadow_cache {
                "kept while their parts and lights stand"
            } else {
                "drawn every pass"
            }
        );
        interior.bind(&self.gpu.device);
        if let Some(error) = block_on(self.gpu.device.pop_error_scope()) {
            return Err(format!("the interior pipeline was refused: {error}"));
        }
        self.interior = Some(interior);
        Ok(())
    }

    /// Change the trial's light for the frames after this one.
    pub fn set_interior_light(&mut self, light: Light) {
        if let Some(interior) = &mut self.interior {
            interior.light = light;
        }
    }

    /// **The instruments** for the frames after this one (the plan's step
    /// 5): each channel's light, past the interior's [`MAX_CHANNELS`]
    /// dropped, and each screen redrawn written into its rectangle of the
    /// screen atlas and its finer levels. A rectangle outside the atlas, or
    /// pixels not its size, is skipped.
    pub fn write_interior_instruments(
        &mut self,
        instruments: &mercs_render::device::InteriorInstruments<'_>,
    ) {
        let Some(interior) = &mut self.interior else {
            return;
        };
        for (to, from) in interior.channels.iter_mut().zip(instruments.channels) {
            *to = *from;
        }
        interior.scanlines = instruments.scanlines;
        interior.damage = instruments.damage;
        interior.screen_effects = instruments
            .screen_effects
            .iter()
            .take(MAX_SCREEN_EFFECTS)
            .copied()
            .collect();
        let size = interior.screens.size();
        for screen in instruments.screens {
            if screen.x + screen.width > size.width
                || screen.y + screen.height > size.height
                || screen.rgba.len() != (screen.width * screen.height * 4) as usize
            {
                continue;
            }
            let levels = screen_levels(screen.width, screen.height, screen.rgba);
            for (level, (w, h, bytes)) in levels.iter().enumerate() {
                let level = level as u32;
                if level >= interior.screens.mip_level_count() {
                    break;
                }
                self.gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &interior.screens,
                        mip_level: level,
                        origin: wgpu::Origin3d {
                            x: screen.x >> level,
                            y: screen.y >> level,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(*h),
                    },
                    wgpu::Extent3d {
                        width: (*w).min((size.width >> level) - (screen.x >> level)),
                        height: (*h).min((size.height >> level) - (screen.y >> level)),
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        // The profile's timers charge the screens' pixels to the dash.
        if !instruments.screens.is_empty() {
            self.gpu
                .timer
                .flush(&self.gpu, super::gpu_timer::Part::DashUploads);
        }
    }

    /// **Which upload of an interior is held**: different after every one
    /// (its screens start over as the decals' placeholders), 0 for none.
    pub(super) fn interior_generation_held(&self) -> u64 {
        self.interior.as_ref().map_or(0, |i| i.generation)
    }

    pub(super) fn holds_interior_model(&self) -> bool {
        self.interior.is_some()
    }

    /// Record the interior into the pass: the frame's block, then its
    /// opaque parts and its glass. `parts` places each part about the eye,
    /// the top three rows `[linear | translation]` of a rigid transform.
    pub(super) fn record_interior(
        &mut self,
        frame: &ResidentFrame<'_>,
        parts: &[[[f32; 4]; 3]],
    ) -> bool {
        let Some(interior) = &self.interior else {
            return false;
        };
        if parts.len() != PARTS {
            return false;
        }
        let mut floats: Vec<f32> = Vec::with_capacity((FRAME_SIZE / 4) as usize);
        let clip = clip_matrix(frame.view_projection, self.viewport.depth_range);
        floats.extend(clip);
        for part in parts {
            floats.extend(part.iter().flatten());
        }
        // **The runs the view can see** (K7), in their own order, adjacent
        // ones merged: the opaque faces' and the glass's.
        let seen_ranges = interior.chunk_cull.then(|| {
            let mut opaque: Vec<std::ops::Range<u32>> = Vec::new();
            let mut glass: Vec<std::ops::Range<u32>> = Vec::new();
            for chunk in &interior.chunks {
                let seen = chunk.boxes.iter().enumerate().any(|(part, b)| {
                    b.is_some_and(|(lo, hi)| super::remade::box_seen(&clip, &parts[part], lo, hi))
                });
                if !seen {
                    continue;
                }
                let into = if chunk.range.start >= interior.glass_from {
                    &mut glass
                } else {
                    &mut opaque
                };
                match into.last_mut() {
                    Some(last) if last.end == chunk.range.start => last.end = chunk.range.end,
                    _ => into.push(chunk.range.clone()),
                }
            }
            (opaque, glass)
        });
        let d = frame.lighting.sun_direction();
        floats.extend(mercs_render::scene_light::SceneLight::uniform(
            frame
                .lighting
                .scene
                .map(|own| interior.light.scene.unwrap_or(own)),
            frame.eye,
        ));
        floats.extend([d.x, d.y, d.z, frame.lighting.ambient]);
        floats.extend([
            frame.lighting.directional,
            interior.light.highlight,
            interior.light.ambient_shut,
            interior.light.ambient_open,
        ]);
        floats.extend(interior.sky.sky);
        let outside = interior
            .light
            .outside
            .unwrap_or_else(|| outside_level(&interior.sky, frame.fog.map(|f| f.colour)));
        floats.push(outside);
        let [night, day] = interior.light.practicals;
        let practicals = night + (day - night) * outside;
        floats.extend(interior.sky.ground);
        floats.push(f32::from(u8::from(interior.light.sun_shadow)));
        // **The mission's point lights**, about the eye as the interior is:
        // an explosion outside, a shot's light (`raster::PointLight`, a box
        // with no falloff), each with the shadow tile it is tested in.
        let lights: Vec<_> = frame.lighting.dynamic.iter().take(MAX_LIGHTS).collect();
        let places: Vec<Vec3> = lights
            .iter()
            .map(|light| light.position.minus(frame.eye))
            .collect();
        let directions: Vec<Vec3> = places
            .iter()
            .map(|at| {
                if at.length() > f32::EPSILON {
                    at.normalised()
                } else {
                    Vec3::new(0.0, 1.0, 0.0)
                }
            })
            .collect();
        let strengths: Vec<f32> = lights.iter().map(|l| l.colour.iter().sum()).collect();
        // **The sun's shadow**: toward the sun, tile 0, every frame.
        let sun = interior.light.sun_shadow.then(|| {
            let d = frame.lighting.sun_direction();
            Vec3::new(-d.x, -d.y, -d.z)
        });
        let (ways, mut tile_of) = shadow_tile_ways(&directions, &strengths, sun);
        // **Held by their lights' ways in the cockpit** ([`SHADOW_HOLD`]):
        // each tile in the slot that already holds it, or one to draw.
        let hold = interior.shadow_hold.and_then(|degrees| {
            held_tiles(
                &ways,
                sun.is_some(),
                parts,
                &interior.shadow_held.borrow(),
                degrees,
            )
        });
        let tiles: Vec<[f32; 16]> = match &hold {
            Some(plan) => {
                for tile in &mut tile_of {
                    *tile = plan.slot_of.get(*tile as usize).copied().unwrap_or(0);
                }
                if ways.is_empty() {
                    Vec::new()
                } else {
                    plan.tiles.to_vec()
                }
            }
            None => ways.iter().map(|&d| shadow_projection(d)).collect(),
        };
        // The tiles stay those of every light, so the ones kept are lit and
        // shadowed as before.
        let reach = interior
            .light_cull
            .then(|| interior_reach(&interior.part_boxes, parts));
        let mut kept: Vec<bool> = lights
            .iter()
            .zip(&places)
            .map(|(light, at)| {
                reach.is_none_or(|r| reaches_interior(*at, light.packed_radius(), r))
            })
            .collect();
        light_census(&lights, &places, &kept, reach.unwrap_or(0.0), tiles.len());
        if let Some(most) = interior.lights_most
            && kept.iter().filter(|k| **k).count() > most
        {
            let reach = reach.unwrap_or_else(|| interior_reach(&interior.part_boxes, parts));
            let mut ranked: Vec<(usize, f32)> = (0..lights.len())
                .filter(|&i| kept[i])
                .map(|i| (i, interior_strength(lights[i], places[i], reach)))
                .collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for &(i, _) in &ranked[most..] {
                kept[i] = false;
            }
        }
        let mut packed: Vec<Packed> = lights
            .iter()
            .zip(&places)
            .zip(&tile_of)
            .zip(&kept)
            .filter(|(_, kept)| **kept)
            .map(|(((light, at), tile), _)| Packed {
                at: *at,
                w: light.packed_radius(),
                colour: light.colour,
                tile: *tile,
            })
            .collect();
        if let Some(keep) = interior.light_merge {
            let reach = reach.unwrap_or_else(|| interior_reach(&interior.part_boxes, parts));
            packed = merged_lights(packed, reach, keep);
        }
        floats.extend([
            if crate::light_pick::skipped("cockpit") {
                0.0
            } else {
                packed.len() as f32
            },
            interior.light.points,
            interior.light.bounce,
            f32::from(interior.light.light_view),
        ]);
        for slot in 0..SHADOW_SLOTS {
            floats.extend(tiles.get(slot).copied().unwrap_or([0.0; 16]));
        }
        for light in &packed {
            floats.extend([light.at.x, light.at.y, light.at.z, light.w]);
            floats.extend(light.colour);
            floats.push(light.tile as f32);
        }
        floats.resize(
            ((BEFORE_CELLS
                - SCREENS_BLOCK
                - MAX_CHANNELS as u64 * 16
                - 16
                - 3 * MAX_PRACTICALS as u64 * 16)
                / 4) as usize,
            0.0,
        );
        // **Its practical lights**, turned into the frame's axes as the
        // interior's part is: where, which way, the flux.
        // The count is set once the rows are known ([`LIGHTS`]: below
        // nought, and counting the changes' rows, where the opaque faces
        // read these lights from their bake).
        let inside_at = floats.len();
        floats.extend([
            interior.practicals.len() as f32,
            practicals,
            interior.light.placed,
            interior.light.glow,
        ]);
        let mut now = BakedFrom {
            gains: [practicals, interior.light.placed],
            lights: Vec::with_capacity(interior.practicals.len()),
        };
        let turn = parts[0];
        let apply = |v: [f32; 3], w: f32| -> [f32; 3] {
            std::array::from_fn(|r| {
                turn[r][0] * v[0] + turn[r][1] * v[1] + turn[r][2] * v[2] + turn[r][3] * w
            })
        };
        let atlas = interior.screens.size();
        let atlas = [atlas.width as f32, atlas.height as f32];
        let mut practical_reach = Vec::with_capacity(interior.practicals.len());
        for p in &interior.practicals {
            let at = apply(p.position, 1.0);
            let facing = apply(p.normal, 0.0);
            // Its reach: past it the light adds less than PRACTICAL_FLOOR of
            // full intensity head on, and the shader skips it.
            let gain = if p.placed {
                interior.light.placed
            } else {
                practicals
            };
            // Powered by its channel: a light merged from several by its
            // strongest face's.
            let flux = powered(
                p.flux,
                interior.channels[(p.channel as usize).min(MAX_CHANNELS - 1)],
            );
            // And a display's by how much light its picture gives.
            let shown = p.screen.map_or(1.0, |uv| {
                display_light(
                    &interior.screen_effects,
                    atlas,
                    uv,
                    interior.scanlines.seconds,
                )
            });
            let flux = flux.map(|c| c * shown);
            let brightest = flux.iter().copied().fold(0.0f32, f32::max) * gain;
            let whole = brightest / (SUN_IRRADIANCE * PRACTICAL_FLOOR);
            // **A shortened reach** ([`LIGHT_REACH`]): the squared reach by
            // the share's square, and negative in the frame's row so the
            // shader fades the light out over the last of it. The whole
            // reach is positive and the light is as it always was.
            let share = interior.reach_share;
            let reach = whole * share * share;
            let row = if share < 1.0 { -reach } else { reach };
            floats.extend([at[0], at[1], at[2], p.area]);
            floats.extend([facing[0], facing[1], facing[2], row]);
            floats.extend([flux[0], flux[1], flux[2], f32::from(u8::from(p.placed))]);
            practical_reach.push((at, facing, reach));
            now.lights.push((flux, reach));
        }
        // **Read from their bake** ([`LIGHTS`]): the lights that have
        // changed since it, each a row after the interior's own at its
        // light's place, its flux the change, which the opaque faces walk;
        // or the maps drawn again from this block, and no such row.
        let own_lights = interior.practicals.len().min(MAX_PRACTICALS);
        if let Some(lights) = &interior.lights {
            let plan = lights.plan(now, MAX_PRACTICALS - own_lights);
            for &(i, change, reach) in &plan.changes {
                let (at, facing, _) = practical_reach[i];
                let p = &interior.practicals[i];
                let row = if interior.reach_share < 1.0 {
                    -reach
                } else {
                    reach
                };
                floats.extend([at[0], at[1], at[2], p.area]);
                floats.extend([facing[0], facing[1], facing[2], row]);
                floats.extend([
                    change[0],
                    change[1],
                    change[2],
                    f32::from(u8::from(p.placed)),
                ]);
                practical_reach.push((at, facing, reach));
            }
            floats[inside_at] = -(practical_reach.len() as f32);
            let job = Lights {
                frame: (self.pass.interior.len().div_ceil(256) * 256) as u32,
                bake: plan.bake,
            };
            // A view recorded after one that bakes keeps that one's.
            if job.bake.is_some()
                || self
                    .pass
                    .interior_lights
                    .as_ref()
                    .is_none_or(|held| held.bake.is_none())
            {
                self.pass.interior_lights = Some(job);
            }
        }
        floats.resize(
            ((BEFORE_CELLS - SCREENS_BLOCK - MAX_CHANNELS as u64 * 16) / 4) as usize,
            0.0,
        );
        // **Each channel's light**, which its faces and glow go by.
        floats.extend(interior.channels.iter().flatten());
        floats.resize(((BEFORE_CELLS - SCREENS_BLOCK) / 4) as usize, 0.0);
        // **The displays' scanlines and state**: the shared look, then each
        // display's rectangle of the screen atlas (a slot with none left
        // empty, which contains no texel), then its state.
        let s = interior.scanlines;
        floats.extend([s.seconds, s.depth, s.roll_seconds, s.roll_level]);
        let atlas = interior.screens.size();
        let (aw, ah) = (atlas.width as f32, atlas.height as f32);
        for slot in 0..MAX_SCREEN_EFFECTS {
            floats.extend(interior.screen_effects.get(slot).map_or([0.0; 4], |e| {
                let [x, y, w, h] = e.rect.map(|v| v as f32);
                [x / aw, y / ah, (x + w) / aw, (y + h) / ah]
            }));
        }
        for slot in 0..MAX_SCREEN_EFFECTS {
            floats.extend(
                interior
                    .screen_effects
                    .get(slot)
                    .map_or([0.0, 0.0, 0.0, 1.0], |e| {
                        [e.noise, e.tear, e.tear_at, e.shown]
                    }),
            );
        }
        // And how much of each display's signal is lost, a lane in four.
        for slot in 0..MAX_SCREEN_EFFECTS {
            let lost = interior.screen_effects.get(slot).map_or(0.0, |e| e.lost);
            floats.extend([lost, 0.0, 0.0, 0.0]);
        }
        // **The sparks and the smoke**.
        let d = interior.damage;
        floats.extend([d.seconds, d.burst_age, d.burst, d.burst_seed]);
        // The smoke; and, for the lights' bake, how many rows are the
        // interior's own lights ([`LIGHTS`]; nought without it).
        floats.extend([
            d.smoke,
            if interior.lights.is_some() {
                own_lights as f32
            } else {
                0.0
            },
            0.0,
            0.0,
        ]);
        floats.resize((BEFORE_CELLS / 4) as usize, 0.0);
        // **The lights each cell can take** (ADR 0149, [`Cells`]): a
        // practical or a point light in a cell's bits unless it can reach
        // no point of the cell's box about the eye; every light everywhere
        // with the lever off. Bits, not numbers, in the floats.
        let practical_count = practical_reach.len().min(MAX_PRACTICALS);
        let light_count = packed.len().min(MAX_LIGHTS);
        let all = |n: usize| -> u64 { if n >= 64 { u64::MAX } else { (1u64 << n) - 1 } };
        // Where the lights are baked ([`LIGHTS`]): the rows the glass walks
        // (the interior's own lights); the opaque faces walk the rest (the
        // changes since the bake).
        let baked = interior.lights.is_some();
        let own_rows = all(own_lights);
        for (part, lo, hi) in &interior.cells {
            let (lo, hi) = placed_box(*lo, *hi, &parts[*part]);
            let (mut own, mut points) = (all(practical_count), all(light_count));
            if interior.cell_cull {
                own = 0;
                for (i, (at, facing, reach2)) in
                    practical_reach.iter().enumerate().take(practical_count)
                {
                    if practical_reaches(*at, *facing, *reach2, lo, hi) {
                        own |= 1 << i;
                    }
                }
                points = 0;
                for (i, light) in packed.iter().enumerate().take(light_count) {
                    if light_reaches_box([light.at.x, light.at.y, light.at.z], light.w, lo, hi) {
                        points |= 1 << i;
                    }
                }
            }
            // **Read from their bake** ([`LIGHTS`]): an opaque face walks
            // only the changes since it. The glass (the display covers) has
            // no texel of the bake and walks the lights as before.
            if baked {
                own &= if *part == GLASS_PART {
                    own_rows
                } else {
                    !own_rows
                };
            }
            // The covers' lamps left out ([`COVER_LAMPS`]).
            if !interior.cover_lamps && *part == GLASS_PART {
                own = 0;
            }
            floats.extend([own as u32, (own >> 32) as u32, points as u32, 0].map(f32::from_bits));
        }
        floats.resize((BEFORE_WORLD_SHADOW / 4) as usize, 0.0);
        // **The world's shadow terms** (G7): the view's, set before its
        // passes (`set_shadow_terms`); none while no map is read, or where
        // their lift is nought (`MERCS_COCKPIT_SHADOW=off`, or a player not
        // drawn remade), and the interior keeps its own sun tiles alone.
        floats.extend(self.shadow.floats_for("cockpit"));
        floats.resize((FRAME_SIZE / 4) as usize, 0.0);
        let at = self.pass.interior.len().div_ceil(256) * 256;
        self.pass.interior.resize(at, 0);
        for f in &floats {
            self.pass.interior.extend_from_slice(&f.to_le_bytes());
        }
        self.pass.interior.resize(at + FRAME_SLOT as usize, 0);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            for v in parts
                .iter()
                .flatten()
                .flatten()
                .chain(tiles.iter().flatten())
            {
                v.to_bits().hash(&mut hasher);
            }
            tiles.len().hash(&mut hasher);
            hasher.finish()
        };
        self.pass.interior_shadows = (!tiles.is_empty()).then_some(Shadows {
            frame: at as u32,
            slots: tiles.len() as u32,
            key,
            hold: hold.map(|plan| (plan.draw, plan.held)),
        });
        for (glass, glow) in [(false, false), (true, false), (false, true)] {
            self.pass.commands.push(Command::Interior(Recorded {
                frame: at as u32,
                glass,
                glow,
            }));
        }
        if let Some(interior) = &mut self.interior {
            let frame = at as u32;
            interior.visible.retain(|v| v.0 != frame);
            if let Some((opaque, glass)) = seen_ranges {
                interior.visible.push((frame, opaque, glass));
            }
        }
        true
    }

    /// Put the pass's interior blocks in its uniform buffer, growing it
    /// when the pass outgrew it.
    pub(super) fn upload_interior_pass(&mut self) {
        let Some(interior) = &mut self.interior else {
            return;
        };
        let bytes = self.pass.interior.len() as u64;
        if bytes == 0 {
            return;
        }
        if bytes > interior.buffer.size() {
            interior.buffer = Interior::uniform_buffer(&self.gpu.device, bytes.next_power_of_two());
            interior.bind(&self.gpu.device);
        }
        self.gpu
            .queue
            .write_buffer(&interior.buffer, 0, &self.pass.interior);
    }

    /// **The shadow atlas as it stands**, for checking the tiles: each
    /// texel's depth from its light, near black, far white. `None` without
    /// an interior.
    pub fn interior_shadow_atlas(&self) -> Option<Result<ShadowAtlasImage, String>> {
        let interior = self.interior.as_ref()?;
        let gpu = &self.gpu;
        let side = SHADOW_TILE * 2;
        let row = side * 4;
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interior shadows read-back"),
            size: u64::from(row) * u64::from(side),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("interior shadows read-back"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &interior.shadow_atlas,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(side),
                },
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let read = super::gpu_wait::map_read(
            &gpu.device,
            readback.slice(..),
            "reading the interior's shadow atlas back",
        );
        Some(read.map(|()| {
            let data = readback.slice(..).get_mapped_range();
            image::ImageBuffer::from_fn(side, side, |x, y| {
                let at = (y * row + x * 4) as usize;
                let depth = f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
                image::Luma([(depth.clamp(0.0, 1.0) * 65535.0) as u16])
            })
        }))
    }

    /// **The screen atlas's finest level as the device holds it**, for a
    /// review: every screen as the canvas and the dash's 3D models drew it,
    /// its bytes as they are (sRGB). `None` without an interior.
    pub fn interior_screen_atlas(&self) -> Option<Result<image::RgbaImage, String>> {
        let interior = self.interior.as_ref()?;
        let gpu = &self.gpu;
        let size = interior.screens.size();
        let row = size.width * 4;
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interior screens read-back"),
            size: u64::from(row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("interior screens read-back"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &interior.screens,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size.height),
                },
            },
            wgpu::Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let read = super::gpu_wait::map_read(
            &gpu.device,
            readback.slice(..),
            "reading the interior's screen atlas back",
        );
        Some(read.and_then(|()| {
            let data = readback.slice(..).get_mapped_range().to_vec();
            image::RgbaImage::from_raw(size.width, size.height, data)
                .ok_or_else(|| "the read-back is not the atlas's size".to_string())
        }))
    }

    /// **Draw the shadow tiles** the pass's interior asked for, into the
    /// atlas, before the render pass that reads them begins.
    pub(super) fn encode_interior_shadows(&self, encoder: &mut wgpu::CommandEncoder) {
        let (Some(interior), Some(job)) = (&self.interior, self.pass.interior_shadows) else {
            return;
        };
        if let (Some((draw, held)), Some(clear)) = (job.hold, &interior.tile_clear) {
            // **Held** ([`SHADOW_HOLD`]): only the slots whose lights have
            // turned, each cleared and drawn; the rest stand.
            *interior.shadow_held.borrow_mut() = held;
            if draw == 0 {
                return;
            }
            self.gpu
                .timer
                .mark(encoder, super::gpu_timer::Part::InteriorShadows);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior shadows"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &interior.shadows,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(
                pass,
                "interior encode_interior_shadows pass",
            );
            let tile = SHADOW_TILE as f32;
            for slot in (0..SHADOW_SLOTS as u32).filter(|slot| draw & (1 << slot) != 0) {
                let (column, row) = (slot % 2, slot / 2);
                pass.set_viewport(
                    column as f32 * tile,
                    row as f32 * tile,
                    tile,
                    tile,
                    0.0,
                    1.0,
                );
                pass.set_scissor_rect(
                    column * SHADOW_TILE,
                    row * SHADOW_TILE,
                    SHADOW_TILE,
                    SHADOW_TILE,
                );
                pass.set_pipeline(clear);
                pass.draw(0..3, 0..1);
                let (corners, triangles) = interior.caster_buffers();
                pass.set_pipeline(&interior.caster);
                pass.set_bind_group(0, &interior.caster_group, &[job.frame]);
                pass.set_vertex_buffer(0, corners.slice(..));
                pass.set_index_buffer(triangles.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..interior.glass_from, 0, slot..slot + 1);
            }
            return;
        }
        // **Kept** (K7): the atlas already holds these tiles from these
        // places.
        if interior.shadow_cache && interior.shadow_drawn.get() == Some(job.key) {
            return;
        }
        interior.shadow_drawn.set(Some(job.key));
        self.gpu
            .timer
            .mark(encoder, super::gpu_timer::Part::InteriorShadows);
        let occlusion = super::gpu_counts::occlusion_set(&self.gpu.device);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interior shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &interior.shadows,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: occlusion.as_ref(),
        });
        let mut pass =
            crate::hardware::pass_census::Pass::new(pass, "interior encode_interior_shadows pass");
        super::gpu_counts::stretch(&self.gpu.device, &mut pass, "interior_shadows");
        let (corners, triangles) = interior.caster_buffers();
        pass.set_pipeline(&interior.caster);
        pass.set_bind_group(0, &interior.caster_group, &[job.frame]);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(triangles.slice(..), wgpu::IndexFormat::Uint32);
        let tile = SHADOW_TILE as f32;
        for slot in 0..job.slots.min(SHADOW_SLOTS as u32) {
            let (column, row) = ((slot % 2) as f32, (slot / 2) as f32);
            pass.set_viewport(column * tile, row * tile, tile, tile, 0.0, 1.0);
            pass.draw_indexed(0..interior.glass_from, 0, slot..slot + 1);
        }
        super::gpu_counts::end(&self.gpu.device, &mut pass);
    }

    /// **Bake the interior's own lights** ([`LIGHTS`]) from the frame's
    /// block, before the render pass that reads the maps, where they hold
    /// other lights than the block's (a lamp lit or put out, a display's
    /// light dipping, the day's share): the opaque faces into the atlas's
    /// layout, then grown past each island's edge.
    pub(super) fn encode_interior_lights(&self, encoder: &mut wgpu::CommandEncoder) {
        let (Some(interior), Some(job)) = (&self.interior, &self.pass.interior_lights) else {
            return;
        };
        let (Some(lights), Some(from)) = (&interior.lights, &job.bake) else {
            return;
        };
        let Some(bake_group) = &lights.bake_group else {
            return;
        };
        *lights.held.borrow_mut() = Some(from.clone());
        let bakes = lights.bakes.get() + 1;
        lights.bakes.set(bakes);
        if bakes.is_power_of_two() {
            println!("interior: its own lights baked {bakes} times ({LIGHTS}=baked)");
        }
        let attachment = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior lights bake"),
                color_attachments: &[
                    attachment(&lights.drawn[0]),
                    attachment(&lights.drawn[1]),
                    attachment(&lights.drawn[2]),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(
                pass,
                "interior encode_interior_lights pass",
            );
            pass.set_pipeline(&lights.bake);
            pass.set_bind_group(0, bake_group, &[job.frame]);
            pass.set_vertex_buffer(0, interior.vertices.slice(..));
            pass.set_index_buffer(interior.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..interior.glass_from, 0, 0..1);
        }
        // Each texel's nearest written one, once: the layout's alone.
        if !lights.nearest_made.replace(true) {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior lights nearest"),
                color_attachments: &[attachment(&lights.nearest_view)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(
                pass,
                "interior encode_interior_lights pass",
            );
            pass.set_pipeline(&lights.nearest);
            pass.set_bind_group(0, &lights.nearest_group, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior lights grow"),
                color_attachments: &[
                    attachment(&lights.map),
                    attachment(&lights.shine),
                    attachment(&lights.way),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(
                pass,
                "interior encode_interior_lights pass",
            );
            pass.set_pipeline(&lights.grow);
            pass.set_bind_group(0, &lights.grow_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Whether the interior's depth pass is drawn ahead of the world
    /// ([`Interior::depth_first`]): an interior held, with opaque parts, and
    /// the depth pass and its move both on.
    pub(super) fn interior_depth_first(&self) -> bool {
        self.interior
            .as_ref()
            .is_some_and(|i| i.prepass && i.depth_first && i.glass_from > 0)
    }

    /// **The opaque parts' depth alone, ahead of the world** (audit finding
    /// 2): `recorded`'s depth pass, drawn at the start of the render pass
    /// where [`Self::interior_depth_first`]. Leaves the pass's pipeline,
    /// bind groups and buffers changed.
    pub(super) fn encode_interior_depth_first(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) {
        let pass = &mut crate::hardware::pass_census::In::new(
            pass,
            "interior encode_interior_depth_first",
        );
        if let Some(interior) = &self.interior {
            super::gpu_counts::stretch(&self.gpu.device, pass, "view_interior_depth");
            interior.encode_depth(pass, recorded.frame);
        }
    }

    /// Replay one recorded draw in the render pass; `depth_drawn` when the
    /// pass began with its depth ([`Self::encode_interior_depth_first`]).
    /// Leaves the pass's pipeline, bind groups and buffers changed.
    pub(super) fn encode_interior(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
        depth_drawn: bool,
    ) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "interior encode_interior");
        let Some(interior) = &self.interior else {
            return;
        };
        if recorded.glow {
            if interior.glow_count > 0 {
                pass.set_pipeline(&interior.glow);
                pass.set_bind_group(0, &interior.group, &[recorded.frame]);
                pass.set_vertex_buffer(0, interior.glow_vertices.slice(..));
                pass.set_index_buffer(interior.glow_indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..interior.glow_count, 0, 0..1);
            }
            // **The sparks and the smoke**, after the glow, when there is
            // any.
            let d = interior.damage;
            if interior.spark_anchor_count > 0 && (d.burst > 0.0 || d.smoke > 0.0) {
                pass.set_pipeline(&interior.sparks);
                pass.set_bind_group(0, &interior.group, &[recorded.frame]);
                pass.set_vertex_buffer(0, interior.spark_anchors.slice(..));
                pass.draw(0..SPARK_PARTICLES * 6, 0..interior.spark_anchor_count);
            }
            return;
        }
        // The runs the view can see (K7), or the whole range.
        let ranges = interior.ranges(recorded.frame, recorded.glass);
        if ranges.is_empty() {
            return;
        }
        if interior.prepass && !recorded.glass && !depth_drawn {
            interior.encode_depth(pass, recorded.frame);
        }
        pass.set_pipeline(if recorded.glass {
            &interior.glass
        } else {
            &interior.opaque
        });
        pass.set_bind_group(0, &interior.group, &[recorded.frame]);
        pass.set_vertex_buffer(0, interior.vertices.slice(..));
        pass.set_index_buffer(interior.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in ranges {
            pass.draw_indexed(range, 0, 0..1);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **A display's light follows its picture**: its drop-out's share, a
    /// lost signal's ghost, a dip no deeper than the noise allows; the
    /// constants the shader's, and full light outside every display.
    #[test]
    fn a_displays_light_follows_its_picture() {
        use mercs_render::device::InteriorScreenEffect;
        let atlas = [1000.0, 1000.0];
        let inside = [0.15, 0.15];
        let mut e = InteriorScreenEffect::calm([100, 100, 100, 100]);
        assert_eq!(display_light(&[e], atlas, inside, 3.0), 1.0);
        assert_eq!(
            display_light(&[e], atlas, [0.5, 0.5], 3.0),
            1.0,
            "no display"
        );
        e.shown = 0.15;
        assert!((display_light(&[e], atlas, inside, 3.0) - 0.15).abs() < 1e-6);
        e.shown = 1.0;
        e.lost = 1.0;
        let lost = display_light(&[e], atlas, inside, 3.0);
        let deepest = GHOST * (1.0 - LOST_SHAKE * NOISE_DIP);
        assert!(lost <= GHOST && lost >= deepest, "{lost}");
        for constant in [
            "const NOISE_RATE: f32 = 30.0;",
            "const NOISE_DIP: f32 = 0.35;",
            "const GHOST: f32 = 0.5;",
            "const LOST_SHAKE: f32 = 0.85;",
        ] {
            assert!(SHADER.contains(constant), "{constant}");
        }
    }

    /// **The shader parses and validates**, as the pipeline is given it
    /// (with the world's shadow terms appended), with no device: a WGSL
    /// error refuses the pipeline on every device and the interior then
    /// goes undrawn without a word.
    pub(crate) fn the_shader_parses_and_validates() {
        let source = shader_source();
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("the shader parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("the shader validates");
    }

    /// **The baked lights' form parses and validates** ([`LIGHTS`]), as the
    /// pipeline is given it, and so does the pass that grows the maps; the
    /// walked form is the shader's own text, untouched, and only the word
    /// `baked` asks for the other.
    pub(crate) fn the_baked_lights_form_parses_and_validates() {
        let walked = shader_source_of(SHADER, false);
        assert!(
            walked.starts_with(SHADER),
            "the walked form is the shader's own text"
        );
        assert!(!walked.contains("light_map"));
        let baked = shader_source_of(SHADER, true);
        for edit in [
            "u32(abs(frame.inside.x))",
            "let baked = baked_lights(n, view, m);",
            "baked_at = vec3<f32>(in.uv, 1.0);",
            "fn fs_light_bake(",
        ] {
            assert!(baked.contains(edit), "{edit}");
        }
        assert!(!baked.contains("u32(frame.inside.x)"));
        for source in [baked.as_str(), LIGHTS_GROW_SHADER] {
            let module = wgpu::naga::front::wgsl::parse_str(source).expect("it parses");
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .expect("it validates");
        }
        for word in [None, Some(""), Some("on")] {
            assert!(lights_baked_of(word), "baked by default: {word:?}");
        }
        assert!(!lights_baked_of(Some("Walked")));
        assert!(lights_baked_of(Some(" Baked ")));
    }

    /// **A light changed since the bake is walked as its change until it
    /// has stood a while** ([`light_plan`]): nothing held bakes; the same
    /// lights do nothing; a dimmer light is its change out to the farther
    /// reach; the same change stood [`LIGHT_SETTLE`] frames, more changes
    /// than rows, or a moved share bake again.
    #[test]
    fn a_changed_light_is_walked_until_it_settles() {
        let lights = |a: f32| BakedFrom {
            gains: [24.0, 1.0],
            lights: vec![([1.0, 2.0, 3.0], 50.0), ([a, a, a], 10.0 * a)],
        };
        let first = light_plan(None, lights(1.0), 16, 0);
        assert_eq!(first.bake, Some(lights(1.0)));
        assert!(first.changes.is_empty());
        let held = lights(1.0);
        assert_eq!(
            light_plan(Some(&held), lights(1.0), 16, 500),
            LightPlan {
                bake: None,
                changes: Vec::new()
            }
        );
        let dim = light_plan(Some(&held), lights(0.5), 16, 0);
        assert_eq!(dim.bake, None);
        assert_eq!(dim.changes, vec![(1, [-0.5; 3], 10.0)]);
        assert_eq!(
            light_plan(Some(&held), lights(0.5), 16, LIGHT_SETTLE).bake,
            Some(lights(0.5))
        );
        assert!(light_plan(Some(&held), lights(0.5), 0, 0).bake.is_some());
        let mut day = lights(1.0);
        day.gains[0] = 32.0;
        assert!(light_plan(Some(&held), day, 16, 0).bake.is_some());
    }

    /// **A held tile stands while its light's way in the cockpit stands**
    /// ([`held_tiles`]): the first frame draws each tile; the same ways
    /// with the cockpit turned and moved draw none, and a held tile's
    /// projection carried into the turned frame places a point of the
    /// cockpit where the tile drew it; a light turned past the hold is
    /// drawn again, in a slot that held nothing; the sun's is slot 0 and
    /// follows the other parts.
    #[test]
    fn a_held_tile_stands_while_its_way_in_the_cockpit_stands() {
        let rows = |angle: f32, shift: [f32; 3]| -> [[f32; 4]; 3] {
            let (s, c) = angle.sin_cos();
            [
                [c, 0.0, s, shift[0]],
                [0.0, 1.0, 0.0, shift[1]],
                [-s, 0.0, c, shift[2]],
            ]
        };
        let turned = |rows: &[[f32; 4]; 3], v: Vec3| {
            let r = |k: usize| rows[k][0] * v.x + rows[k][1] * v.y + rows[k][2] * v.z;
            Vec3::new(r(0), r(1), r(2))
        };
        let at_rest = rows(0.0, [0.0; 3]);
        let parts = |cockpit: [[f32; 4]; 3]| vec![cockpit; PARTS];
        let sun = Vec3::new(0.0, 1.0, 0.0);
        let blast = Vec3::new(1.0, 0.0, 0.0);
        let none = [None; SHADOW_SLOTS];
        let first = held_tiles(&[sun, blast], true, &parts(at_rest), &none, 2.0).expect("a plan");
        assert_eq!(first.slot_of, vec![0, 1]);
        assert_eq!(first.draw, 0b11);
        assert_eq!(first.tiles[0], shadow_projection(sun));
        // The cockpit turned and moved, the lights turned with it: held.
        let cockpit = rows(0.7, [5.0, -3.0, 2.0]);
        let ways = [turned(&cockpit, sun), turned(&cockpit, blast)];
        let second = held_tiles(&ways, true, &parts(cockpit), &first.held, 2.0).expect("a plan");
        assert_eq!(second.draw, 0);
        assert_eq!(second.slot_of, vec![0, 1]);
        assert_eq!(second.held, first.held);
        // A point of the cockpit lands in the tile where it was drawn.
        let point = [12.0f32, 7.0, -4.0];
        let placed = |rows: &[[f32; 4]; 3]| -> [f32; 4] {
            let r = |k: usize| {
                rows[k][0] * point[0] + rows[k][1] * point[1] + rows[k][2] * point[2] + rows[k][3]
            };
            [r(0), r(1), r(2), 1.0]
        };
        let through = |m: &[f32; 16], p: [f32; 4]| -> [f32; 3] {
            std::array::from_fn(|row| (0..4).map(|k| m[k * 4 + row] * p[k]).sum())
        };
        let was = through(&first.tiles[1], placed(&at_rest));
        let is = through(&second.tiles[1], placed(&cockpit));
        for k in 0..3 {
            assert!((was[k] - is[k]).abs() < 1e-4, "{was:?} {is:?}");
        }
        // The blast's light three degrees round: drawn again, the sun held.
        let round = rows(3.0f32.to_radians(), [0.0; 3]);
        let third = held_tiles(
            &[sun, turned(&round, blast)],
            true,
            &parts(at_rest),
            &first.held,
            2.0,
        )
        .expect("a plan");
        assert_eq!(third.draw, 0b100, "a slot that held nothing");
        assert_eq!(third.slot_of, vec![0, 2]);
        assert_eq!(third.held[1], first.held[1], "the tile it left stands");
        // The stick moved in the cockpit: the sun's tile again, the blast's held.
        let mut stick = parts(at_rest);
        stick[2][0][3] += 1.0;
        let fourth = held_tiles(&[sun, blast], true, &stick, &first.held, 2.0).expect("a plan");
        assert_eq!(fourth.draw, 0b01);
        // The lever: degrees, no more than the tiles share by; anything else the key.
        assert_eq!(shadow_hold_of(Some("2")), Some(2.0));
        assert_eq!(shadow_hold_of(Some("30")), Some(SHADOW_SHARE_DEGREES));
        for word in [Some("off"), Some("0"), Some("")] {
            assert_eq!(shadow_hold_of(word), None, "{word:?}");
        }
        assert_eq!(shadow_hold_of(None), Some(DEFAULT_HOLD_DEGREES));
        // The other two of the cockpit's set, on everywhere since
        // 2026-12-03: the covers without their lamps and the mission's
        // lights merged.
        assert!(!cover_lamps_of(None));
        assert!(cover_lamps_of(Some("on")) && !cover_lamps_of(Some(" Off ")));
        // And the covers' lights by their glints ([`COVER_LIGHTS`]).
        assert!(cover_lights_from(None) && cover_lights_from(Some("glints")));
        assert!(!cover_lights_from(Some(" Walk ")) && !cover_lights_from(Some("off")));
        assert_eq!(light_merge_of(None), Some(2));
        assert_eq!(light_merge_of(Some("4")), Some(4));
        assert_eq!(light_merge_of(Some("off")), None);
        assert_eq!(light_merge_of(Some("0")), None);
    }

    /// **`MERCS_COCKPIT_GLASS` keeps the look unless it names a kind**
    /// (lane mcc7-fight's diagnostic): the shader's default and the lever's
    /// are both glass kinds, and only its words leave one out.
    #[test]
    fn the_glass_lever_keeps_both_unless_it_names_one() {
        assert!(SHADER.contains("override GLASS_KEEP: u32 = 3u;"));
        for word in [None, Some(""), Some("on"), Some("both")] {
            assert_eq!(glass_keep_of(word), 3, "{word:?}");
        }
        assert_eq!(glass_keep_of(Some(" Canopy ")), 1);
        assert_eq!(glass_keep_of(Some("covers")), 2);
        assert_eq!(glass_keep_of(Some("none")), 0);
        assert_eq!(glass_keep_of(Some("off")), 0);
    }

    /// **The paint's bake parses and validates** (ADR 0149), as
    /// [`bake_paint`] gives it, and takes the interior's own noise.
    pub(crate) fn the_paint_bake_parses_and_validates() {
        let source = format!("{NOISE}\n{PAINT_SHADER}");
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("the bake parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("the bake validates");
        assert!(!SHADER.contains("fn fbm("));
        assert!(shader_source().contains(NOISE));
        assert!(PAINT_SHADER.contains("fbm(in.rest * MOTTLE_SCALE, MOTTLE_OCTAVES)"));
        assert!(SHADER.contains("fbm(p * MOTTLE_SCALE, MOTTLE_OCTAVES)"));
    }

    /// **The blocks are the shader's structs**, and the vertex word's fields
    /// the shader's.
    pub(crate) fn the_blocks_are_the_shaders_structs() {
        assert_eq!(
            BEFORE_WORLD_SHADOW,
            80 + 64
                + 12 * 16
                + 5 * 16
                + 4 * 64
                + 64 * 16
                + 16
                + 144 * 16
                + 128 * 16
                + 16
                + 3 * 8 * 16
                + 2 * 16
                + 64 * 16
        );
        assert!(SHADER.contains("cells: array<vec4<u32>, 64>,"));
        assert!(SHADER.contains("const MAX_CELLS: u32 = 64u;"));
        assert_eq!(MAX_CELLS, 64);
        assert!(SHADER.contains("damage: array<vec4<f32>, 2>,"));
        assert!(SHADER.contains("const SPARK_PARTICLES: u32 = 22u;"));
        assert_eq!(SPARK_PARTICLES, 22);
        assert!(SHADER.contains("channels: array<vec4<f32>, 128>,"));
        assert!(SHADER.contains("scanlines: vec4<f32>,"));
        assert!(SHADER.contains("screen_rects: array<vec4<f32>, 8>,"));
        assert!(SHADER.contains("screen_effects: array<vec4<f32>, 8>,"));
        assert!(SHADER.contains("screen_signals: array<vec4<f32>, 8>,"));
        assert!(SHADER.contains("const MAX_SCREEN_EFFECTS: u32 = 8u;"));
        assert_eq!(MAX_SCREEN_EFFECTS, 8);
        assert!(SHADER.contains("const MAX_CHANNELS: u32 = 128u;"));
        assert!(SHADER.contains("practicals: array<vec4<f32>, 144>,"));
        assert!(SHADER.contains("const MAX_PRACTICALS: u32 = 48u;"));
        assert!(SHADER.contains("const COVER: u32 = 4096u;"));
        assert_eq!(COVER, 4096);
        assert!(SHADER.contains("parts: array<vec4<f32>, 12>,"));
        assert!(SHADER.contains("shadows: array<mat4x4<f32>, 4>,"));
        assert!(SHADER.contains("lights: array<vec4<f32>, 64>,"));
        assert!(SHADER.contains("const SHADOW_TILES: f32 = 2.0;"));
        assert!(SHADER.contains("const MAX_LIGHTS: u32 = 32u;"));
        assert!(SHADER.contains("s: array<vec4<f32>, 72>,"));
        assert_eq!(SURFACES_SIZE, 72 * 16);
        assert!(SHADER.contains("const PART_SHIFT: u32 = 9u;"));
        assert!(SHADER.contains("const CHANNEL_SHIFT: u32 = 16u;"));
        assert!(SHADER.contains("const EDGE: u32 = 256u;"));
        assert!(SHADER.contains("const SURFACES: u32 = 24u;"));
        assert_eq!(EDGE, 256);
        assert_eq!(FRAME_SLOT % 256, 0);
        // The world's shadow terms (G7) close the frame, as the world's
        // shaders carry them, and the receivers' code is the world's.
        assert_eq!(FRAME_SIZE, BEFORE_WORLD_SHADOW + 784);
        assert_eq!(BEFORE_WORLD_SHADOW % 16, 0);
        assert!(SHADER.contains("    world_shadow: ShadowTerms,\n};"));
        let source = shader_source();
        assert!(source.contains("struct ShadowTerms {"));
        assert!(source.contains("fn shadow_visibility("));
        assert!(source.contains("@group(0) @binding(14) var shadow_map: texture_depth_2d_array;"));
        assert_eq!(STRIDE, 4 * (3 + 3 + 2 + 2 + 4) + 4 + 4);
    }

    /// **The glow cards are trimmed unless the lever says off** (K8, the
    /// owner's Q16): unset or `on` the seen reach, `off` the authored one,
    /// margins as given within 1 to 3.
    #[test]
    fn the_glow_trim_is_the_default() {
        assert_eq!(glow_reach_of(None), GLOW_SEEN);
        assert_eq!(glow_reach_of(Some(" On ")), GLOW_SEEN);
        assert_eq!(glow_reach_of(Some("")), GLOW_SEEN);
        assert_eq!(glow_reach_of(Some("off")), GLOW_AUTHORED_REACH);
        assert_eq!(glow_reach_of(Some("2.9")), 2.9);
        assert_eq!(glow_reach_of(Some("7")), GLOW_AUTHORED_REACH);
    }

    /// **The share of its reach a light of the interior keeps**
    /// (`MERCS_COCKPIT_LIGHT_REACH`, ADR 0190): the whole unless the word
    /// names a level or a number, a number held to a quarter and the whole;
    /// and the shader fades a shortened light where the frame's row is
    /// negative.
    #[test]
    fn the_interiors_lights_keep_their_reach_unless_the_word_says() {
        assert_eq!(reach_share_of(None), 1.0);
        assert_eq!(reach_share_of(Some("full")), 1.0);
        assert_eq!(reach_share_of(Some("")), 1.0);
        assert_eq!(reach_share_of(Some(" Shorter ")), 0.7);
        assert_eq!(reach_share_of(Some("shortest")), 0.5);
        assert_eq!(reach_share_of(Some("0.6")), 0.6);
        assert_eq!(reach_share_of(Some("0.1")), 0.25);
        assert_eq!(reach_share_of(Some("3")), 1.0);
        assert_eq!(reach_share_of(Some("nan")), 1.0);
        assert!(SHADER.contains("if reach2 > abs(limit) {"));
        assert!(SHADER.contains("if limit < 0.0 {"));
        assert!(SHADER.contains("const PRACTICAL_FADE: f32 = 0.4;"));
    }

    /// **A light is left out only where it misses the whole interior**
    /// (`MERCS_COCKPIT_LIGHT_CULL`): the reach is the farthest placed corner
    /// of a part's box, and a box or a sphere is kept while it can meet a
    /// point that far from the eye, and dropped once it lies past that.
    #[test]
    fn a_light_left_out_misses_the_interior() {
        let mut boxes: [Option<([f32; 3], [f32; 3])>; PARTS] = [None; PARTS];
        boxes[0] = Some(([-1.0, -2.0, -1.0], [1.0, 2.0, 2.0]));
        let shifted = [
            [1.0, 0.0, 0.0, 10.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let still = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let reach = interior_reach(&boxes, &[still; PARTS]);
        assert!((reach - 3.0).abs() < 1e-6, "the corner (1, 2, 2): {reach}");
        let moved = interior_reach(&boxes, &[shifted, still, still, still]);
        assert!((moved - (121.0f32 + 4.0 + 4.0).sqrt()).abs() < 1e-4);
        // A sphere 5 across, 7.9 away, meets a point 3 from the eye; 8.1 away
        // it does not.
        assert!(reaches_interior(Vec3::new(7.9, 0.0, 0.0), -5.0, 3.0));
        assert!(!reaches_interior(Vec3::new(8.1, 0.0, 0.0), -5.0, 3.0));
        // A box of half side 5 is kept while every axis is within 8.
        assert!(reaches_interior(Vec3::new(7.9, 7.9, -7.9), 5.0, 3.0));
        assert!(!reaches_interior(Vec3::new(1.0, 8.1, 0.0), 5.0, 3.0));
        // A light left out lights none of the interior's points by the
        // shader's own test, not even those nearest it: toward it, up to the
        // reach.
        for (at, w) in [
            (Vec3::new(8.05, 0.0, 0.0), -5.0),
            (Vec3::new(0.0, -8.05, 1.0), 5.0),
        ] {
            assert!(!reaches_interior(at, w, 3.0));
            let toward = at.normalised();
            for k in 0..=100 {
                let s = 3.0 * k as f32 / 100.0;
                let p = Vec3::new(toward.x * s, toward.y * s, toward.z * s);
                let d = at.minus(p);
                let lit = if w >= 0.0 {
                    d.x.abs() <= w && d.y.abs() <= w && d.z.abs() <= w
                } else {
                    d.x * d.x + d.y * d.y + d.z * d.z < w * w
                };
                assert!(!lit, "{at:?} {w} lights {p:?}");
            }
        }
    }

    /// **The strongest stand as they are, the rest of a tile as one**
    /// (`MERCS_COCKPIT_LIGHT_MERGE`): the merged light is as strong at the
    /// eye as its members together, lies between them, holds the whole
    /// interior in its box, and stands where its first member stood.
    #[test]
    fn the_rest_of_a_tile_lights_the_cockpit_as_one() {
        let falloff = |x: f32, z: f32, r: f32, c: f32, tile: u32| Packed {
            at: Vec3::new(x, 0.0, z),
            w: -r,
            colour: [c, c * 0.5, 0.0],
            tile,
        };
        let lights = vec![
            falloff(0.0, 1000.0, 3000.0, 0.2, 1),
            falloff(1000.0, 0.0, 3000.0, 4.0, 2),
            falloff(100.0, 1000.0, 3000.0, 0.3, 1),
            falloff(0.0, -2000.0, 3000.0, 0.1, 3),
        ];
        let out = merged_lights(lights.clone(), 200.0, 1);
        assert_eq!(out.len(), 3, "{out:?}");
        assert_eq!(out[1], lights[1], "the strongest as it was");
        assert_eq!(out[2], lights[3], "a tile's one other as it was");
        let one = out[0];
        assert_eq!(one.tile, 1);
        assert!(
            one.w > one.at.length() + 200.0,
            "its box holds the interior"
        );
        let at_eye = |l: &Packed| (1.0 - l.at.dot(l.at) / (l.w * l.w)).powi(2);
        let red = 0.2 * at_eye(&lights[0]) + 0.3 * at_eye(&lights[2]);
        assert!((one.colour[0] - red).abs() < 1e-6);
        assert!(one.at.x > 0.0 && one.at.x < 100.0 && one.at.z > 990.0);
        assert_eq!(
            merged_lights(lights.clone(), 200.0, 4),
            lights,
            "none past the four"
        );
    }

    /// **The chunks cover the interior in its own order** (K7): every
    /// index once, none straddling the glass's start, each part's box
    /// holding that part's corners alone.
    #[test]
    fn the_chunks_cover_the_interior_in_order() {
        let corner = |x: f32, part: u32| Vertex {
            position: [x, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            decal: [0.0; 2],
            glow: [0.0; 4],
            word: part << PART_SHIFT,
        };
        let vertices: Vec<Vertex> = (0..900)
            .map(|i| corner(i as f32, u32::from(i >= 600) * 3))
            .collect();
        // 700 opaque triangles, then the glass's 200 at corners 600 on.
        let mut indices: Vec<u32> = (0..2100).map(|i| (i % 600) as u32).collect();
        let glass_from = indices.len() as u32;
        indices.extend((0..600).map(|i| 600 + (i % 300) as u32));
        let chunks = chunks(&vertices, &indices, glass_from);
        let mut at = 0;
        for c in &chunks {
            assert_eq!(c.range.start, at);
            assert!(c.range.end <= glass_from || c.range.start >= glass_from);
            assert!(c.range.end - c.range.start <= 3 * CHUNK);
            at = c.range.end;
        }
        assert_eq!(at, indices.len() as u32);
        assert!(
            chunks
                .iter()
                .filter(|c| c.range.start < glass_from)
                .all(|c| c.boxes[3].is_none())
        );
        let glass = chunks.last().unwrap();
        assert_eq!(
            glass.boxes[3].map(|b| (b.0[0], b.1[0])),
            Some((600.0, 899.0))
        );
    }

    /// **The shadow tiles' own stream holds the opaque triangles as they
    /// were** ([`CASTER_LEVER`], [`caster_mesh`]): an index for an index,
    /// each naming a corner at the same place in the same part; corners of
    /// one place and part held once, and two parts' kept apart; nothing of
    /// the glass. On the remade cockpits it holds under half the corners.
    #[test]
    fn the_casters_stream_keeps_every_opaque_corners_place_and_part() {
        let corner = |x: f32, part: u32, normal: f32| Vertex {
            position: [x, 2.0, -1.0],
            normal: [0.0, normal, 0.0],
            uv: [0.0; 2],
            decal: [0.0; 2],
            glow: [0.0; 4],
            // A surface and a channel ride in the word and are not the
            // caster's.
            word: 5 | part << PART_SHIFT | 7 << CHANNEL_SHIFT,
        };
        // Corners 0 and 1 share a place and a part (two normals), 2 is the
        // same place in another part, 3 another place, 4 the glass's.
        let vertices = [
            corner(1.0, 0, 1.0),
            corner(1.0, 0, -1.0),
            corner(1.0, 2, 1.0),
            corner(4.0, 0, 1.0),
            corner(9.0, 3, 1.0),
        ];
        let indices = [0, 1, 2, 3, 1, 0, 4, 4, 4];
        let (corners, triangles) = caster_mesh(&vertices, &indices, 6);
        assert_eq!(triangles, [0, 0, 1, 2, 0, 0]);
        assert_eq!(corners.len(), 3 * CASTER_STRIDE as usize);
        let decoded = |i: u32| {
            let at = i as usize * CASTER_STRIDE as usize;
            let word = |k: usize| {
                u32::from_le_bytes(corners[at + 4 * k..at + 4 * k + 4].try_into().unwrap())
            };
            ([word(0), word(1), word(2)].map(f32::from_bits), word(3))
        };
        for (&ours, &theirs) in triangles.iter().zip(&indices) {
            let v = &vertices[theirs as usize];
            let (position, word) = decoded(ours);
            assert_eq!(position, v.position);
            assert_eq!(word, v.word & (3 << PART_SHIFT));
        }
        assert!(caster_from(None), "welded by default");
        assert!(caster_from(Some(" Welded ")) && caster_from(Some("")));
        assert!(!caster_from(Some(" Full ")) && !caster_from(Some("off")));
        for mech in ["catapult", "atlas"] {
            let interior = crate::remake_cockpit::load(&crate::remake::root().join(mech))
                .unwrap()
                .unwrap();
            let (corners, triangles) =
                caster_mesh(&interior.vertices, &interior.indices, interior.glass_from);
            assert_eq!(triangles.len(), interior.glass_from as usize);
            let held = corners.len() / CASTER_STRIDE as usize;
            assert!(held * 2 < interior.vertices.len(), "{mech}: {held}");
            println!(
                "{mech}: the tiles' stream holds {held} corners for {} of the interior's",
                interior.vertices.len()
            );
        }
    }

    /// **Every face lies in the box of each of its corners' cells** (ADR
    /// 0149), whichever corner the device takes a face's cell from, on the
    /// three remade cockpits; a cell's corners are one part's.
    #[test]
    fn a_cells_box_holds_every_face_of_its_corners() {
        for mech in [
            "catapult", "commando", "timbrwlf", "isjenner", "panther", "atlas",
        ] {
            let interior = crate::remake_cockpit::load(&crate::remake::root().join(mech))
                .unwrap()
                .unwrap();
            let (vertices, indices) = (&interior.vertices, &interior.indices);
            let cells = cells(vertices, indices);
            assert!(cells.boxes.len() <= MAX_CELLS, "{mech}");
            assert!(cells.boxes.len() >= MAX_CELLS / 2, "{mech}");
            for (v, &cell) in vertices.iter().zip(&cells.of) {
                assert_eq!(
                    cells.boxes[cell as usize].0,
                    ((v.word >> PART_SHIFT) & 3) as usize
                );
            }
            for face in indices.chunks_exact(3) {
                for &corner in face {
                    let (_, lo, hi) = cells.boxes[cells.of[corner as usize] as usize];
                    for &i in face {
                        let p = vertices[i as usize].position;
                        assert!((0..3).all(|k| lo[k] <= p[k] && p[k] <= hi[k]), "{mech}");
                    }
                }
            }
        }
    }

    /// **A light left out of a cell reaches none of its box** (ADR 0149):
    /// for lights and boxes in a spread, every point sampled in a box that
    /// the shader would light by a light is in a box that light's bits
    /// keep.
    #[test]
    fn a_light_left_out_of_a_cell_lights_none_of_it() {
        let mut seed = 0x2545_f491_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let (mut kept, mut left) = (0, 0);
        for _ in 0..4000 {
            let mut v = || 300.0 * next() - 150.0;
            let (a, b) = ([v(), v(), v()], [v(), v(), v()]);
            let at = [v(), v(), v()];
            let lo: [f32; 3] = std::array::from_fn(|k| a[k].min(b[k]) * 0.3);
            let hi: [f32; 3] = std::array::from_fn(|k| a[k].max(b[k]) * 0.3);
            let turn = [next() - 0.5, next() - 0.5, next() - 0.5];
            let length = (turn[0] * turn[0] + turn[1] * turn[1] + turn[2] * turn[2]).sqrt();
            let facing = turn.map(|c| c / length.max(1e-6));
            let reach2 = (200.0 * next()).powi(2);
            let w = 200.0 * next() - 100.0;
            let practical = practical_reaches(at, facing, reach2, lo, hi);
            let light = light_reaches_box(at, w, lo, hi);
            for _ in 0..64 {
                let p: [f32; 3] = std::array::from_fn(|k| lo[k] + (hi[k] - lo[k]) * next());
                let d: [f32; 3] = std::array::from_fn(|k| at[k] - p[k]);
                let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let leaving = -(facing[0] * d[0] + facing[1] * d[1] + facing[2] * d[2]);
                if d2 <= reach2 && leaving > 0.0 {
                    assert!(practical, "{at:?} {facing:?} {reach2} {lo:?} {hi:?} {p:?}");
                }
                let reaches = if w >= 0.0 {
                    d.iter().all(|c| c.abs() <= w)
                } else {
                    d2 < w * w
                };
                if reaches {
                    assert!(light, "{at:?} {w} {lo:?} {hi:?} {p:?}");
                }
            }
            for keep in [practical, light] {
                if keep {
                    kept += 1;
                } else {
                    left += 1;
                }
            }
        }
        // The spread both keeps lights and leaves them out.
        assert!(kept > 1000 && left > 1000, "{kept} {left}");
    }
}
