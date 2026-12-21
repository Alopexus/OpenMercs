//! **The dash radar's ground contours drawn once and moved** (2026-10-12,
//! the owner's suggestion after the fifth flight's replay).
//!
//! The console page (`enhanced_hud::console_page`) drew its contours every
//! frame: the ground sampled on a grid turned with the legs and the torso,
//! traced at every 10 m level, 6,300 to 8,200 lines a frame on the owner's
//! recorded fight, 0.70 ms a frame and most of the cockpit's instruments,
//! the lines handed to the device as instances every frame besides. The
//! contours belong to the ground, not the screen, so here they are drawn
//! once into a map fixed to the world ([`crate::instrument::MapLayer`]):
//! twice the screen's density, about the player, reaching well past what
//! the radar shows. Each frame the page draws it as one [`crate::instrument::MAP`] instance per
//! channel, on a panel that turns and moves it as the ground was turned and
//! moved under the radar; the device averages the pixel's footprint over it,
//! so it turns without shimmer, and lifts a line by the pulse as each line
//! was lifted. It is drawn again, on a thread of its own, when the player
//! nears its edge or the range or the screen changes; until then the old
//! map, or where none fits, the lines as before.
//!
//! A look change, not the same pixels: the lines are where they were, from
//! the same heights and levels, but sampled on the world's grid rather than
//! the screen's, filtered as they turn, and lifted by the pulse pixel by
//! pixel. `MERCS_RADAR_MAP=lines` draws them as before.
//!
//! **Placed for less** (K8, [`canvas`]): under `MERCS_RADAR_CANVAS`'s
//! `tiles` the map is placed only over the screen's tiles where it holds a
//! line ([`MapLayer::blocks`], found when it is drawn), and under its
//! `one-map` its two channels are one instance.
//!
//! **Stored for less** ([`FORMAT_LEVER`], 2026-10-31; `bc4` the default
//! for every page by the owner's decision of 2026-11-01, the others kept
//! for a review): `rg8` keeps the two channels, the minor lines' coverage
//! and the major's, two bytes a texel. `r8` keeps one, each texel's
//! [`Strength`]: the alpha the two inks make together there at rest
//! (the major over the minor, as the shader lays them), against the most
//! they can; the page's colour at that most tints it, and the pulse lifts
//! it toward what the strength says the two channels would lift to (the
//! shader's `map_strength`: exact for a minor line, a whole major line and
//! a whole major line over a minor one; a major line's fading edge lifts
//! brighter than it did). At rest the strength is exact before the device
//! filters it. The inks' alphas are baked in, so
//! they are in the map's key. `bc4` keeps that one channel as BC4 blocks
//! ([`bc4`]), encoded on the bake's thread, half a byte a texel; where the
//! device takes no BC blocks it is `r8`, and the log says so. A page whose
//! two inks differ in hue keeps `rg8` under either. Under the Inner
//! Sphere's pulse ring a single channel lifts the major lines brighter (up
//! to 66 levels on the sheet), which the owner accepts.
//!
//! **The CPU copy freed** (2026-11-01, [`MapLayer::freed`]): once the device
//! says it holds the map (`Device::instrument_map_held`), its texels go,
//! in every format, and the blocks, size, place, key and revision stay. A
//! device that holds another map after that (one made later, or another on
//! the same atlas) has it drawn again, the old one placed until the new
//! lands; from then the atlas keeps its copy, since two devices read it.

pub mod bc4;
pub mod canvas;

use crate::instrument::{Canvas, Colour, MapFormat, MapLayer, Matrix3, Panel};
use crate::topography::{Ground, Heights, contours_at_levels};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

/// The lever: `lines` (or `off`) draws the contours every frame, as before.
pub const LEVER: &str = "MERCS_RADAR_MAP";

/// Texels of the map to a pixel of the screen.
pub const DENSITY: f64 = 2.0;

/// **How far past what the radar shows the map reaches**, as a share of
/// that reach: the player walks this far before it is drawn again.
pub const MARGIN: f64 = 0.6;

/// **Drawn again when the player has used this share of the margin**, so the
/// new map is ready before the old one runs out.
pub const AGAIN_AT: f64 = 0.5;

/// **`MERCS_RADAR_MAP_FORMAT=rg8|r8|bc4`**: how the map's texels are kept
/// (the module's *Stored for less*); [`DEFAULT_FORMAT`] by default.
pub const FORMAT_LEVER: &str = "MERCS_RADAR_MAP_FORMAT";

/// **The format without the lever**: `bc4`, for the Clan band's radars and
/// the Inner Sphere's green ones alike (the owner, 2026-11-01).
pub const DEFAULT_FORMAT: MapFormat = MapFormat::Bc4;

/// [`FORMAT_LEVER`]'s format for its word: [`DEFAULT_FORMAT`] for none or
/// one unknown.
#[must_use]
pub fn format_of(word: Option<&str>) -> MapFormat {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("rg8") => MapFormat::Rg8,
        Some("r8") => MapFormat::R8,
        Some("bc4") => MapFormat::Bc4,
        _ => DEFAULT_FORMAT,
    }
}

/// The format [`FORMAT_LEVER`] asks for, read once.
fn asked_format() -> MapFormat {
    static FORMAT: std::sync::OnceLock<MapFormat> = std::sync::OnceLock::new();
    *FORMAT.get_or_init(|| {
        let format = format_of(std::env::var(FORMAT_LEVER).ok().as_deref());
        if format != DEFAULT_FORMAT {
            println!(
                "radar map: kept as {} ({FORMAT_LEVER}; {} by default)",
                format.word(),
                DEFAULT_FORMAT.word()
            );
        }
        format
    })
}

/// **The format a look's map is kept in**: [`asked_format`], but `rg8`
/// where the two inks differ in hue (one channel holds one), and `r8` for
/// `bc4` where the device takes no BC blocks, each said once.
fn format_for(look: &Look) -> MapFormat {
    static SAID: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let say = |bit: u8, line: &str| {
        if SAID.fetch_or(bit, std::sync::atomic::Ordering::Relaxed) & bit == 0 {
            println!("{line}");
        }
    };
    let asked = asked_format();
    let format = format_given(asked, look, MapFormat::device_takes_bc());
    if asked != MapFormat::Rg8 && format == MapFormat::Rg8 {
        say(
            1,
            "radar map: a page's two inks differ in hue, so its map is kept as rg8",
        );
    }
    if asked == MapFormat::Bc4 && format == MapFormat::R8 {
        say(
            2,
            "radar map: the device takes no BC blocks (TEXTURE_COMPRESSION_BC), so bc4 falls back to r8",
        );
    }
    format
}

/// [`format_for`] for the format `asked`, and what the device said of BC
/// blocks (`None` where none has said).
fn format_given(asked: MapFormat, look: &Look, device_bc: Option<bool>) -> MapFormat {
    if asked == MapFormat::Rg8 {
        asked
    } else if look.minor_colour[..3] != look.major_colour[..3] {
        MapFormat::Rg8
    } else if asked == MapFormat::Bc4 && device_bc != Some(true) {
        MapFormat::R8
    } else {
        asked
    }
}

/// **One channel's whole** (`r8`, `bc4`): the alpha the two inks make
/// together where both cover a texel whole, the major over the minor
/// (`top`, as a byte, the colour's alpha the map is tinted at), and the
/// minor ink's alpha as a share of it (`minor`, which the pulse's lift
/// reads).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strength {
    pub top: u8,
    pub minor: f32,
}

impl Strength {
    /// A look's.
    #[must_use]
    pub fn of(look: &Look) -> Self {
        let (minor, major) = (
            f32::from(look.minor_colour[3]) / 255.0,
            f32::from(look.major_colour[3]) / 255.0,
        );
        let top = ((major + minor * (1.0 - major)) * 255.0)
            .round()
            .clamp(1.0, 255.0) as u8;
        Self {
            top,
            minor: minor / (f32::from(top) / 255.0),
        }
    }

    /// **A texel's strength** from its two channels' coverage: the alpha
    /// the shader lays them to at rest (the major over the minor), against
    /// [`Self::top`].
    #[must_use]
    pub fn texel(&self, look: &Look, minor: u8, major: u8) -> u8 {
        let rest = |c: u8, ink: u8| f32::from(c) / 255.0 * (f32::from(ink) / 255.0);
        let (m, big) = (
            rest(minor, look.minor_colour[3]),
            rest(major, look.major_colour[3]),
        );
        let alpha = big + m * (1.0 - big);
        (alpha / (f32::from(self.top) / 255.0) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    }
}

/// Whether the contours are a map ([`LEVER`]): anything but `lines`, `off`.
#[must_use]
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| on_of(std::env::var(LEVER).ok().as_deref()))
}

/// [`on`] for a lever's word.
#[must_use]
pub fn on_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("lines" | "off" | "0" | "vector")
    )
}

/// **What the page draws the contours with**, as `ground_contours` has them.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// The radar's middle on the screen, pixels.
    pub centre: [f32; 2],
    /// The farthest the radar shows from its middle, pixels.
    pub shown: f32,
    /// World units a pixel spans.
    pub per_pixel: f32,
    /// The torso's twist on the legs, degrees.
    pub twist: f32,
    /// The grid's step, pixels.
    pub step: f32,
    /// The lines' width, pixels.
    pub width: f32,
    /// Every how many levels a line is a major one.
    pub major: i32,
    /// The minor lines' colour and the major's, at rest.
    pub minor_colour: Colour,
    pub major_colour: Colour,
    /// The alpha the pulse lifts a line to, and how far either side of its
    /// edge it reaches, pixels.
    pub pulse_alpha: u8,
    pub pulse_reach: f32,
}

/// **What a map is drawn from**: everything but where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Asked {
    heights: usize,
    interval: u32,
    texel: u64,
    step: u32,
    width: u32,
    major: i32,
    half: u32,
    /// How the map is kept, and for one channel the inks' alphas baked in.
    format: MapFormat,
    alphas: [u8; 2],
}

impl Asked {
    fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.heights,
            self.interval,
            self.texel,
            self.step,
            self.width,
            self.major,
            self.half,
        )
            .hash(&mut h);
        // One channel holds the inks' alphas: another pair, another map.
        // Two hold coverage alone, so the key is as it was.
        if self.format != MapFormat::Rg8 {
            (self.format as u8, self.alphas).hash(&mut h);
        }
        h.finish()
    }
}

/// A map drawn on the thread.
struct Drawn {
    key: u64,
    texels: Vec<u8>,
    blocks: Vec<bool>,
    size: [u32; 2],
    origin: [f64; 2],
    texel: f64,
    format: MapFormat,
    /// How long the strength and its blocks took, seconds, of the whole.
    kept_in: f64,
}

/// The map being drawn, if one is.
static PENDING: Mutex<Option<Receiver<Drawn>>> = Mutex::new(None);

/// **Draw the contours as the map**, onto `canvas` within `field`, the
/// ground `ground` under it, the pulse's edge `pulse` (pixels from the
/// middle). `false` where no map fits yet: the caller draws the lines.
pub fn draw(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
) -> bool {
    draw_in(canvas, field, ground, pulse, look, None)
}

/// **An affine map from a look's pixels to a canvas's**, row-major
/// `[a, b, c, d, e, f]`: `x' = a x + b y + c`, `y' = d x + e y + f`.
pub type Frame = [f64; 6];

/// `frame`'s inverse, where it has one.
fn inverse_of(frame: &Frame) -> Option<Frame> {
    let [a, b, c, d, e, f] = *frame;
    let det = a * e - b * d;
    (det.abs() > 1e-12).then(|| {
        [
            e / det,
            -b / det,
            (b * f - c * e) / det,
            -d / det,
            a / det,
            (c * d - a * f) / det,
        ]
    })
}

fn applied(frame: &Frame, p: [f64; 2]) -> [f64; 2] {
    [
        frame[0] * p[0] + frame[1] * p[1] + frame[2],
        frame[3] * p[0] + frame[4] * p[1] + frame[5],
    ]
}

/// [`draw`] onto a canvas whose pixels are `frame` of the look's (the
/// Clan band's wings, which carry its large MFD's map in the MFD's own
/// pixels: `crate::clan_pages::BAND`); `None` the look's own. `field` is
/// the canvas's. The look's pixels ask for the map, so screens that share
/// a look share the one map whatever their own pixels.
pub fn draw_in(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
    frame: Option<Frame>,
) -> bool {
    let interval = ground.heights.interval();
    let texel = f64::from(look.per_pixel) / DENSITY;
    if !(texel.is_finite() && texel > 0.0 && interval > 0.0) {
        return false;
    }
    let half_px = f64::from(look.shown) * (1.0 + MARGIN);
    let asked = Asked {
        heights: Arc::as_ptr(&ground.heights) as usize,
        interval: interval.to_bits(),
        texel: texel.to_bits(),
        step: look.step.to_bits(),
        width: look.width.to_bits(),
        major: look.major,
        half: (half_px.ceil() as u32).max(1),
        format: format_for(look),
        alphas: [look.minor_colour[3], look.major_colour[3]],
    };
    let key = asked.key();
    let format = asked.format;
    let player = [f64::from(ground.at[0]), f64::from(ground.at[1])];
    let Ok(mut pending) = PENDING.lock() else {
        return false;
    };
    let margin = half_px - f64::from(look.shown);
    // Twice at most: once as things stand, and once more where a self-test
    // waits for the map it has just asked for.
    for _ in 0..2 {
        // A map drawn on the thread, taken up.
        let ready = match pending.as_ref() {
            Some(r) if waits() => r.recv().ok(),
            Some(r) => r.try_recv().ok(),
            None => None,
        };
        if let Some(drawn) = ready {
            *pending = None;
            canvas.atlas.map.taken_up(MapLayer {
                texels: drawn.texels,
                size: drawn.size,
                origin: drawn.origin,
                texel: drawn.texel,
                key: drawn.key,
                blocks: drawn.blocks,
                format: drawn.format,
                ..MapLayer::default()
            });
        }
        let off_middle = off_middle(&canvas.atlas.map, key, player, look.per_pixel);
        // **A device that lacks the map** after its texels were freed
        // (`MapLayer::lost`): drawn again, the map as it stands placed
        // until the new one lands, as a map drawn again for the player's
        // move is.
        let lost = canvas.atlas.map.lost && canvas.atlas.map.key == key;
        if (off_middle > margin * AGAIN_AT || lost) && pending.is_none() {
            let heights = Arc::clone(&ground.heights);
            let look = *look;
            let (send, receive) = channel();
            let spawned = std::thread::Builder::new()
                .name("radar map".to_owned())
                .spawn(move || {
                    let began = std::time::Instant::now();
                    let drawn = bake(&heights, player, half_px, texel, &look, key, format);
                    let took = began.elapsed().as_secs_f64() * 1e3;
                    if format == MapFormat::Rg8 {
                        println!(
                            "radar map: {} by {} texels drawn in {took:.1} ms",
                            drawn.size[0], drawn.size[1],
                        );
                    } else {
                        println!(
                            "radar map: {} by {} texels drawn in {took:.1} ms, kept as {} in {:.1} ms of it: {} bytes ({} as rg8)",
                            drawn.size[0],
                            drawn.size[1],
                            format.word(),
                            drawn.kept_in * 1e3,
                            drawn.texels.len(),
                            MapFormat::Rg8.bytes(drawn.size),
                        );
                    }
                    let _ = send.send(drawn);
                });
            if spawned.is_ok() {
                *pending = Some(receive);
                continue;
            }
        }
        if off_middle > margin {
            return false;
        }
        drop(pending);
        place_in(
            canvas,
            field,
            ground,
            pulse,
            look,
            self::canvas::parts(),
            frame,
        );
        return true;
    }
    false
}

/// **The contours as lines, traced this frame** (the radar's way before the
/// map, and still where the device draws no maps or none fits yet): the
/// ground sampled on a grid over `field` every `look.step` pixels, in the
/// page's frame (the torso's, the samples turned back by the twist into the
/// legs'), each level's contour traced through it as a thin line, every
/// `look.major`-th stronger, a line under the pulse's edge `pulse` lifted
/// toward `look.pulse_alpha` by how near its middle stands.
pub fn lines(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
) {
    lines_in(canvas, field, ground, pulse, look, None);
}

/// [`lines`] onto a canvas whose pixels are `frame` of the look's
/// ([`draw_in`]): the grid on the canvas, each sample taken back into the
/// look's pixels for its ground.
pub fn lines_in(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
    frame: Option<Frame>,
) {
    let back = frame.as_ref().and_then(inverse_of);
    let (sin, cos) = look.twist.to_radians().sin_cos();
    let (r, centre, per_pixel, step) = (field, look.centre, look.per_pixel, look.step);
    let cols = ((r[2] - r[0]) / step).ceil() as usize + 1;
    let rows = ((r[3] - r[1]) / step).ceil() as usize + 1;
    let mut samples = Vec::with_capacity(cols * rows);
    let (mut highest, mut lowest) = (0.0f32, 0.0f32);
    for row in 0..rows {
        let y = r[1] + row as f32 * step;
        for col in 0..cols {
            let x = r[0] + col as f32 * step;
            let [x, y] = back.as_ref().map_or([x, y], |b| {
                applied(b, [f64::from(x), f64::from(y)]).map(|v| v as f32)
            });
            let (east, north) = ((x - centre[0]) * per_pixel, (centre[1] - y) * per_pixel);
            let height = ground.at(east * cos - north * sin, north * cos + east * sin);
            highest = highest.max(height);
            lowest = lowest.min(height);
            samples.push(height);
        }
    }
    let interval = ground.heights.interval();
    let levels = crate::topography::levels(lowest, highest, interval);
    // Every level's segments in one pass over the grid, the same as one
    // pass a level ([`crate::topography::contours_at_levels`]).
    let heights: Vec<f32> = levels
        .clone()
        .map(|level| level as f32 * interval)
        .collect();
    let traced = contours_at_levels(&samples, cols, rows, &heights);
    for (level, segments) in levels.zip(traced) {
        let colour = if level % look.major == 0 {
            look.major_colour
        } else {
            look.minor_colour
        };
        let lifted = [colour[0], colour[1], colour[2], look.pulse_alpha];
        let at = |p: [f32; 2]| [r[0] + p[0] * step, r[1] + p[1] * step];
        for [a, b] in segments {
            let (a, b) = (at(a), at(b));
            // Under the pulse, brighter by how near its edge the segment's
            // middle stands.
            let lift = pulse.map_or(0.0, |edge| {
                let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let d = (middle[0] - centre[0]).hypot(middle[1] - centre[1]);
                (1.0 - (d - edge).abs() / look.pulse_reach).max(0.0)
            });
            canvas.line(a, b, look.width, mix(colour, lifted, lift));
        }
    }
}

/// `a` towards `b` by `t`, alpha and all.
fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    std::array::from_fn(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8
    })
}

/// **Whether a self-test waits for each map it asks for**
/// (`MERCS_RADAR_MAP_WAIT=1`), so its frames show the map and not the lines
/// drawn while it was made; or a test that asked for it on its thread
/// ([`wait_on_this_thread`]).
fn waits() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MERCS_RADAR_MAP_WAIT").is_ok_and(|v| v.trim() == "1"))
        || waits_on_this_thread()
}

#[cfg(test)]
thread_local! {
    static WAITS_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn waits_on_this_thread() -> bool {
    WAITS_HERE.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn waits_on_this_thread() -> bool {
    false
}

/// **A test's maps, waited for on its thread** until the guard is dropped,
/// whatever `MERCS_RADAR_MAP_WAIT` says. The map being drawn is the
/// process's one ([`PENDING`]), taken up by the next canvas to ask: a test
/// that draws two atlases side by side would otherwise see the map land in
/// one of them frames before the other, at a frame set by how long the bake
/// took on the machine that day.
#[cfg(test)]
#[must_use = "the wait lasts while the guard is held"]
pub fn wait_on_this_thread() -> impl Drop {
    struct Held(bool);
    impl Drop for Held {
        fn drop(&mut self) {
            WAITS_HERE.with(|cell| cell.set(self.0));
        }
    }
    Held(WAITS_HERE.with(|cell| cell.replace(true)))
}

/// **How far the player stands from the map's middle**, pixels, the larger
/// of the two axes; unbounded where the map is not the one asked for.
fn off_middle(map: &MapLayer, key: u64, player: [f64; 2], per_pixel: f32) -> f64 {
    if map.key != key || !map.drawn() {
        return f64::INFINITY;
    }
    let middle = [
        map.origin[0] + f64::from(map.size[0]) * map.texel / 2.0,
        map.origin[1] + f64::from(map.size[1]) * map.texel / 2.0,
    ];
    (player[0] - middle[0])
        .abs()
        .max((player[1] - middle[1]).abs())
        / f64::from(per_pixel)
}

/// [`place_in`] on the look's own pixels.
#[cfg(test)]
fn place(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
    parts: canvas::Parts,
) {
    place_in(canvas, field, ground, pulse, look, parts, None);
}

/// **The map placed under the radar**: one [`crate::instrument::MAP`] instance a channel on a
/// panel that takes the map's texels to the screen as the ground was taken;
/// under `parts`' `tiles` cut to where it holds a line, under its `one-map`
/// one instance for both channels ([`canvas`]). Onto a canvas whose pixels
/// are `frame` of the look's ([`draw_in`]), the panel taken on by `frame`
/// and a tile of the canvas taken back by it before onto the map.
fn place_in(
    canvas: &mut Canvas<'_>,
    field: [f32; 4],
    ground: &Ground,
    pulse: Option<f32>,
    look: &Look,
    parts: canvas::Parts,
    frame: Option<Frame>,
) {
    let back = frame.as_ref().and_then(inverse_of);
    if frame.is_some() && back.is_none() {
        return;
    }
    let map = &canvas.atlas.map;
    let texel = map.texel;
    let size = [map.size[0] as f32, map.size[1] as f32];
    // The screen's step to the world's (`ground_contours`, `Ground::at`):
    // east and north from the middle, turned back by the twist, then by the
    // legs' forward into the world's x and z.
    let (sin, cos) = f64::from(look.twist).to_radians().sin_cos();
    let [fx, fz] = ground.forward.map(f64::from);
    let pp = f64::from(look.per_pixel);
    let world_of = |v: [f64; 2]| {
        let (east, north) = (v[0] * pp, -v[1] * pp);
        let (e, n) = (east * cos - north * sin, north * cos + east * sin);
        [-e * fz + n * fx, e * fx + n * fz]
    };
    // The screen's to the map's texels: t = t0 + A (q - c).
    let a = [world_of([1.0, 0.0]), world_of([0.0, 1.0])].map(|w| w.map(|v| v / texel));
    let t0 = [
        (f64::from(ground.at[0]) - map.origin[0]) / texel,
        (f64::from(ground.at[1]) - map.origin[1]) / texel,
    ];
    // Its inverse, the panel's forward: q = c + A⁻¹ (t - t0).
    let det = a[0][0] * a[1][1] - a[1][0] * a[0][1];
    if det.abs() < 1e-12 {
        return;
    }
    let inv = [
        [a[1][1] / det, -a[1][0] / det],
        [-a[0][1] / det, a[0][0] / det],
    ];
    let c = [f64::from(look.centre[0]), f64::from(look.centre[1])];
    let forward: Matrix3 = match &frame {
        None => [
            inv[0][0] as f32,
            inv[0][1] as f32,
            (c[0] - inv[0][0] * t0[0] - inv[0][1] * t0[1]) as f32,
            inv[1][0] as f32,
            inv[1][1] as f32,
            (c[1] - inv[1][0] * t0[0] - inv[1][1] * t0[1]) as f32,
            0.0,
            0.0,
            1.0,
        ],
        // The look's pixels onward to the canvas's: `frame` after it.
        Some(f) => {
            let m = [
                [
                    inv[0][0],
                    inv[0][1],
                    c[0] - inv[0][0] * t0[0] - inv[0][1] * t0[1],
                ],
                [
                    inv[1][0],
                    inv[1][1],
                    c[1] - inv[1][0] * t0[0] - inv[1][1] * t0[1],
                ],
            ];
            let row = |k: usize| {
                let (a, b, e) = (f[3 * k], f[3 * k + 1], f[3 * k + 2]);
                [
                    a * m[0][0] + b * m[1][0],
                    a * m[0][1] + b * m[1][1],
                    a * m[0][2] + b * m[1][2] + e,
                ]
            };
            let (x, y) = (row(0), row(1));
            [
                x[0] as f32,
                x[1] as f32,
                x[2] as f32,
                y[0] as f32,
                y[1] as f32,
                y[2] as f32,
                0.0,
                0.0,
                1.0,
            ]
        }
    };
    // Pixels to texels: the panel is a turn and a scale.
    let scale = (det.abs().sqrt()) as f32;
    let (edge, reach) = match pulse {
        Some(edge) => (edge * scale, look.pulse_reach * scale),
        None => (-1.0, 1.0),
    };
    let alpha = f32::from(look.pulse_alpha) / 255.0;
    let centre = [t0[0] as f32, t0[1] as f32];
    // **The tiles where the map holds a line** (K8, `tiles`): a tile of the
    // screen taken onto the map by `t = t0 + A (q - c)`, its corners'
    // extent, grown by what the shader's footprint and bilinear taps reach
    // ([`CUT_REACH`]), against the map's blocks. A tile none of whose
    // texels holds a line is covered by neither channel.
    // Taken out while the canvas records, and put back.
    let blocks = std::mem::take(&mut canvas.atlas.map.blocks);
    let map_size = canvas.atlas.map.size;
    let keep = |t: [f32; 4]| {
        let corners = [[t[0], t[1]], [t[2], t[1]], [t[0], t[3]], [t[2], t[3]]].map(|q| {
            let q = [f64::from(q[0]), f64::from(q[1])];
            let q = back.as_ref().map_or(q, |b| applied(b, q));
            let d = [q[0] - c[0], q[1] - c[1]];
            [
                t0[0] + a[0][0] * d[0] + a[1][0] * d[1],
                t0[1] + a[0][1] * d[0] + a[1][1] * d[1],
            ]
        });
        let lo = |k: usize| corners.iter().map(|p| p[k]).fold(f64::MAX, f64::min) - CUT_REACH;
        let hi = |k: usize| corners.iter().map(|p| p[k]).fold(f64::MIN, f64::max) + CUT_REACH;
        crate::instrument::holds_lines(&blocks, map_size, [lo(0), lo(1), hi(0), hi(1)])
    };
    // **The two channels in one** (K8, `one-map`): the major's resting
    // alpha carried in the channel's place, past 2; only where the two
    // inks differ in alpha alone.
    let one = parts.one_map && look.minor_colour[..3] == look.major_colour[..3];
    let channels: Vec<(f32, Colour)> = if canvas.atlas.map.format != MapFormat::Rg8 {
        // **One channel, the strength** (`r8`, `bc4`): past 4 the minor
        // ink's share of the whole, the colour's alpha the whole.
        let strength = Strength::of(look);
        let [r, g, b, _] = look.major_colour;
        vec![(4.0 + strength.minor, [r, g, b, strength.top])]
    } else if one {
        vec![(
            2.0 + f32::from(look.major_colour[3]) / 255.0,
            look.minor_colour,
        )]
    } else {
        vec![(0.0, look.minor_colour), (1.0, look.major_colour)]
    };
    canvas.push_clip(field);
    canvas.enter(Panel::from_forward(forward));
    for (channel, colour) in channels {
        let p = [
            centre[0], centre[1], edge, reach, channel, alpha, size[0], size[1],
        ];
        if parts.tiles {
            canvas.map_cut(size, p, colour, CUT_TILE, keep);
        } else {
            canvas.map(size, p, colour);
        }
    }
    canvas.enter(Panel::FLAT);
    canvas.pop_clip();
    canvas.atlas.map.blocks = blocks;
}

/// **The screen's tiles the map is cut into** (K8), pixels a side.
const CUT_TILE: f32 = 16.0;
/// **How far past a tile's corners on the map a pixel's taps reach**,
/// texels: the shader's footprint, a quarter of a pixel either way (half a
/// texel at [`DENSITY`]), its bilinear taps' texel and a half, and a texel
/// for the float's rounding.
const CUT_REACH: f64 = 4.0;

/// **Draw a map** about `player`, `half_px` pixels each way at `texel` world
/// units a texel: the heights sampled on the world's grid at the page's
/// step, traced at every level, each line put down with the canvas's own
/// coverage into the minor channel or the major.
fn bake(
    heights: &Heights,
    player: [f64; 2],
    half_px: f64,
    texel: f64,
    look: &Look,
    key: u64,
    format: MapFormat,
) -> Drawn {
    let half_texels = (half_px * DENSITY).ceil();
    let side = (2.0 * half_texels) as u32;
    let origin = [
        player[0] - half_texels * texel,
        player[1] - half_texels * texel,
    ];
    let step = f64::from(look.step) * DENSITY;
    let cells = (f64::from(side) / step).ceil() as usize;
    let (cols, rows) = (cells + 1, cells + 1);
    let mut samples = Vec::with_capacity(cols * rows);
    let (mut highest, mut lowest) = (0.0f32, 0.0f32);
    for row in 0..rows {
        let z = origin[1] + row as f64 * step * texel;
        for col in 0..cols {
            let x = origin[0] + col as f64 * step * texel;
            let h = heights.at(x as f32, z as f32);
            highest = highest.max(h);
            lowest = lowest.min(h);
            samples.push(h);
        }
    }
    let interval = heights.interval();
    let levels = crate::topography::levels(lowest, highest, interval);
    let at_levels: Vec<f32> = levels.clone().map(|l| l as f32 * interval).collect();
    let traced = contours_at_levels(&samples, cols, rows, &at_levels);
    let mut texels = vec![0u8; (side * side * 2) as usize];
    let width = f64::from(look.width) * DENSITY;
    for (level, segments) in levels.zip(traced) {
        let channel = usize::from(level % look.major == 0);
        for [a, b] in segments {
            let a = [f64::from(a[0]) * step, f64::from(a[1]) * step];
            let b = [f64::from(b[0]) * step, f64::from(b[1]) * step];
            stroke(&mut texels, side, channel, a, b, width);
        }
    }
    let size = [side, side];
    let (texels, blocks, kept_in) = kept(texels, size, look, format);
    Drawn {
        key,
        blocks,
        texels,
        size,
        origin,
        texel,
        format,
        kept_in,
    }
}

/// **A map's two channels kept as `format`**, with its blocks (K8) and the
/// seconds the keeping took: as they are for `rg8`; each texel's
/// [`Strength`] for `r8`; that as BC4 blocks for `bc4`, its blocks found
/// from the strength before it is encoded.
fn kept(
    texels: Vec<u8>,
    size: [u32; 2],
    look: &Look,
    format: MapFormat,
) -> (Vec<u8>, Vec<bool>, f64) {
    if format == MapFormat::Rg8 {
        let blocks = MapLayer::blocks_of(&texels, size);
        return (texels, blocks, 0.0);
    }
    let began = std::time::Instant::now();
    let strength = Strength::of(look);
    // Each pair of coverages' strength once, read by the pair.
    let table: Vec<u8> = (0..=u16::MAX)
        .map(|pair| strength.texel(look, pair as u8, (pair >> 8) as u8))
        .collect();
    let one: Vec<u8> = texels
        .chunks_exact(2)
        .map(|t| table[usize::from(t[0]) | (usize::from(t[1]) << 8)])
        .collect();
    drop(texels);
    let blocks = MapLayer::blocks_of_channels(&one, size, 1);
    let one = if format == MapFormat::Bc4 {
        bc4::encode(&one, size).0
    } else {
        one
    };
    (one, blocks, began.elapsed().as_secs_f64())
}

/// One line put down in `channel`, `width` texels wide, as the canvas's
/// coverage has a segment at a texel a pixel; the most a texel took kept.
fn stroke(texels: &mut [u8], side: u32, channel: usize, a: [f64; 2], b: [f64; 2], width: f64) {
    let pad = width / 2.0 + 1.0;
    let x0 = (a[0].min(b[0]) - pad).floor().max(0.0) as u32;
    let y0 = (a[1].min(b[1]) - pad).floor().max(0.0) as u32;
    let x1 = ((a[0].max(b[0]) + pad).ceil().max(0.0) as u32).min(side);
    let y1 = ((a[1].max(b[1]) + pad).ceil().max(0.0) as u32).min(side);
    let d = [b[0] - a[0], b[1] - a[1]];
    let along = d[0] * d[0] + d[1] * d[1];
    let thin = width.min(1.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let q = [f64::from(x) + 0.5 - a[0], f64::from(y) + 0.5 - a[1]];
            let t = if along > 0.0 {
                ((q[0] * d[0] + q[1] * d[1]) / along).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dist = (q[0] - d[0] * t).hypot(q[1] - d[1] * t);
            let cover = (0.5 + (width.max(1.0) / 2.0 - dist)).clamp(0.0, 1.0) * thin;
            let at = ((y * side + x) * 2) as usize + channel;
            let value = (cover * 255.0).round() as u8;
            if value > texels[at] {
                texels[at] = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_draws_a_map_unless_it_says_lines() {
        assert!(on_of(None));
        assert!(on_of(Some("map")));
        assert!(!on_of(Some("lines")));
        assert!(!on_of(Some(" Off ")));
    }

    /// **The map stands where the ground was drawn**: for legs turned three
    /// ways and the torso twisted on them, a point of the screen taken to the
    /// world by the lines' own chain (`ground_contours`, `Ground::at`) and
    /// from there to the map's texels comes back to the same point through
    /// the panel the map is placed by; and the two instances are the two
    /// channels, about the player.
    #[test]
    fn the_map_stands_where_the_ground_was_drawn() {
        use crate::instrument::{GlyphAtlas, MAP, apply};
        let heights = Arc::new(
            Heights::from_support(&crate::topography::tests::hill_and_building()).expect("a grid"),
        );
        for (forward, twist) in [
            ([1.0f32, 0.0], 0.0f32),
            ([0.6, 0.8], 25.0),
            ([-0.28, 0.96], -130.0),
        ] {
            let ground = Ground {
                heights: Arc::clone(&heights),
                at: [1_234.5, -987.0],
                forward,
            };
            let look = Look {
                centre: [256.0, 192.0],
                shown: 320.0,
                per_pixel: 11.4,
                twist,
                step: 8.0,
                width: 1.6,
                major: 5,
                minor_colour: [61, 226, 92, 40],
                major_colour: [61, 226, 92, 80],
                pulse_alpha: 170,
                pulse_reach: 36.0,
            };
            let texel = f64::from(look.per_pixel) / DENSITY;
            let mut atlas = GlyphAtlas::new();
            atlas.map = MapLayer {
                texels: vec![0; 4 * 4 * 2],
                size: [4, 4],
                revision: 1,
                origin: [1_234.5 - 2.0 * texel, -987.0 - 2.0 * texel],
                texel,
                key: 0,
                blocks: Vec::new(),
                format: MapFormat::Rg8,
                ..MapLayer::default()
            };
            let origin = atlas.map.origin;
            let mut canvas = Canvas::new((512, 384), &mut atlas);
            place(
                &mut canvas,
                [0.0, 0.0, 512.0, 384.0],
                &ground,
                Some(40.0),
                &look,
                canvas::Parts::NONE,
            );
            let panel = canvas.panels[1];
            let (sin, cos) = twist.to_radians().sin_cos();
            let [fx, fz] = forward;
            for q in [
                [256.0f32, 192.0],
                [300.0, 100.0],
                [10.0, 370.0],
                [500.0, 20.0],
            ] {
                let pp = look.per_pixel;
                let (east, north) = ((q[0] - 256.0) * pp, (192.0 - q[1]) * pp);
                let (e, n) = (east * cos - north * sin, north * cos + east * sin);
                let world = [
                    f64::from(ground.at[0] + (-e * fz + n * fx)),
                    f64::from(ground.at[1] + (e * fx + n * fz)),
                ];
                let t = [
                    ((world[0] - origin[0]) / texel) as f32,
                    ((world[1] - origin[1]) / texel) as f32,
                ];
                let back = apply(&panel.forward, t);
                assert!(
                    (back[0] - q[0]).abs() < 0.05 && (back[1] - q[1]).abs() < 0.05,
                    "legs {forward:?} twist {twist}: {q:?} came back at {back:?}"
                );
            }
            let maps: Vec<_> = canvas.instances.iter().filter(|i| i.kind == MAP).collect();
            assert_eq!(maps.len(), 2);
            assert_eq!((maps[0].p[4], maps[1].p[4]), (0.0, 1.0), "the two channels");
            let player = [
                ((f64::from(ground.at[0]) - origin[0]) / texel) as f32,
                ((f64::from(ground.at[1]) - origin[1]) / texel) as f32,
            ];
            assert!((maps[0].p[0] - player[0]).abs() < 1e-3);
            assert!((maps[0].p[1] - player[1]).abs() < 1e-3);
            // The pulse's edge in texels: pixels by the density.
            assert!((maps[0].p[2] - 40.0 * DENSITY as f32).abs() < 1e-3);
        }
    }

    /// **A line put down covers its middle whole and fades at its sides**,
    /// in its own channel only.
    #[test]
    fn a_stroke_covers_its_line_in_its_channel() {
        let side = 32;
        let mut texels = vec![0u8; side * side * 2];
        stroke(&mut texels, side as u32, 1, [4.0, 16.0], [28.0, 16.0], 2.4);
        let at = |x: usize, y: usize, c: usize| texels[(y * side + x) * 2 + c];
        assert_eq!(at(16, 15, 1), 255, "on the line");
        assert_eq!(at(16, 15, 0), 0, "the other channel");
        assert_eq!(at(16, 10, 1), 0, "well off it");
        assert!(at(16, 14, 1) > 0 && at(16, 14, 1) < 255, "its edge");
    }

    /// **The map is cut to where it holds a line** (K8, `tiles`): every
    /// pixel of the screen whose taps (the shader's, emulated: the
    /// footprint's four points, each one's four bilinear texels) read a
    /// texel holding a line of a channel lies in one of that channel's cut
    /// quads; both channels are cut alike; far fewer pixels are placed than
    /// the whole field's; and in one (`one-map`) the same quads carry both
    /// channels.
    #[test]
    fn the_map_is_cut_to_where_it_holds_a_line() {
        use crate::instrument::{GlyphAtlas, MAP, apply};
        let side = 1024u32;
        let mut texels = vec![0u8; (side * side * 2) as usize];
        stroke(&mut texels, side, 0, [100.0, 140.0], [900.0, 300.0], 2.4);
        stroke(&mut texels, side, 1, [300.0, 900.0], [620.0, 120.0], 2.4);
        stroke(&mut texels, side, 0, [512.0, 500.0], [530.0, 520.0], 1.0);
        let blocks = MapLayer::blocks_of(&texels, [side, side]);
        let heights = Arc::new(
            Heights::from_support(&crate::topography::tests::hill_and_building()).expect("a grid"),
        );
        let look = Look {
            centre: [256.0, 192.0],
            shown: 320.0,
            per_pixel: 11.4,
            twist: 0.0,
            step: 8.0,
            width: 1.6,
            major: 5,
            minor_colour: [61, 226, 92, 40],
            major_colour: [61, 226, 92, 80],
            pulse_alpha: 170,
            pulse_reach: 36.0,
        };
        let texel = f64::from(look.per_pixel) / DENSITY;
        for (forward, twist) in [
            ([1.0f32, 0.0], 0.0f32),
            ([0.6, 0.8], 25.0),
            ([-0.28, 0.96], -130.0),
        ] {
            let look = Look { twist, ..look };
            let ground = Ground {
                heights: Arc::clone(&heights),
                at: [5_000.0, -3_000.0],
                forward,
            };
            let map = MapLayer {
                texels: texels.clone(),
                size: [side, side],
                revision: 1,
                origin: [
                    5_000.0 - f64::from(side) / 2.0 * texel,
                    -3_000.0 - f64::from(side) / 2.0 * texel,
                ],
                texel,
                key: 0,
                blocks: blocks.clone(),
                format: MapFormat::Rg8,
                ..MapLayer::default()
            };
            let placed = |parts: canvas::Parts| {
                let mut atlas = GlyphAtlas::new();
                atlas.map = map.clone();
                let mut c = Canvas::new((512, 384), &mut atlas);
                place(
                    &mut c,
                    [0.0, 0.0, 512.0, 384.0],
                    &ground,
                    Some(80.0),
                    &look,
                    parts,
                );
                let maps: Vec<_> = c
                    .instances
                    .iter()
                    .filter(|i| i.kind == MAP)
                    .copied()
                    .collect();
                (maps, c.panels.clone())
            };
            let cut = canvas::Parts {
                still: false,
                tiles: true,
                one_map: false,
            };
            let (maps, panels) = placed(cut);
            let quads = |channel: f32| -> Vec<[f32; 4]> {
                maps.iter()
                    .filter(|i| i.p[4] == channel)
                    .map(|i| i.quad)
                    .collect()
            };
            let (minor, major) = (quads(0.0), quads(1.0));
            assert_eq!(minor, major, "both channels cut alike");
            let area: f32 = minor.iter().map(|q| (q[2] - q[0]) * (q[3] - q[1])).sum();
            assert!(area < 0.5 * 512.0 * 384.0, "{area} placed");
            let inverse = panels[maps[0].panel as usize].inverse;
            let read = |x: i32, y: i32, channel: usize| {
                (x >= 0 && y >= 0 && x < side as i32 && y < side as i32)
                    && texels[((y as u32 * side + x as u32) * 2) as usize + channel] > 0
            };
            for y in 0..384 {
                for x in 0..512 {
                    let q = [x as f32 + 0.5, y as f32 + 0.5];
                    let t = apply(&inverse, q);
                    let a = apply(&inverse, [q[0] + 1.0, q[1]]);
                    let d = apply(&inverse, [q[0], q[1] + 1.0]);
                    let (a, d) = ([a[0] - t[0], a[1] - t[1]], [d[0] - t[0], d[1] - t[1]]);
                    for (channel, quads) in [(0, &minor), (1, &major)] {
                        let mut lined = false;
                        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                            let (u, v) = (i * 0.5 - 0.25, j * 0.5 - 0.25);
                            let tap = [
                                t[0] + a[0] * u + d[0] * v - 0.5,
                                t[1] + a[1] * u + d[1] * v - 0.5,
                            ];
                            let (ox, oy) = (tap[0].floor() as i32, tap[1].floor() as i32);
                            lined |= read(ox, oy, channel)
                                || read(ox + 1, oy, channel)
                                || read(ox, oy + 1, channel)
                                || read(ox + 1, oy + 1, channel);
                        }
                        if lined {
                            assert!(
                                quads.iter().any(|r| q[0] > r[0]
                                    && q[0] < r[2]
                                    && q[1] > r[1]
                                    && q[1] < r[3]),
                                "legs {forward:?}: pixel {x},{y} reads channel {channel}'s line but lies in no quad"
                            );
                        }
                    }
                }
            }
            let (one, _) = placed(canvas::Parts::ALL);
            assert!(one.iter().all(|i| i.p[4] >= 2.0), "both channels in one");
            assert_eq!(one.iter().map(|i| i.quad).collect::<Vec<_>>(), minor);
            assert!(
                (one[0].p[4] - (2.0 + 80.0 / 255.0)).abs() < 1e-6,
                "the major's rest"
            );
        }
    }

    /// The Inner Sphere's green radar's look and the Clan band's blue,
    /// their inks as the pages have them.
    fn looks() -> [Look; 2] {
        let green = Look {
            centre: [256.0, 192.0],
            shown: 320.0,
            per_pixel: 11.4,
            twist: 0.0,
            step: 8.0,
            width: 1.6,
            major: 5,
            minor_colour: [61, 226, 92, 40],
            major_colour: [61, 226, 92, 80],
            pulse_alpha: 170,
            pulse_reach: 36.0,
        };
        let blue = Look {
            minor_colour: [60, 160, 255, 40],
            major_colour: [60, 160, 255, 90],
            pulse_alpha: 40,
            ..green
        };
        [green, blue]
    }

    /// The shader's `map_strength` for one texel's strength `s` (0 to 1)
    /// under a lift `lift`.
    fn strength_shaded(look: &Look, s: f32, lift: f32) -> f32 {
        let strength = Strength::of(look);
        let rest = f32::from(strength.top) / 255.0;
        let pulse = f32::from(look.pulse_alpha) / 255.0;
        let minor = strength.minor;
        let cover = if minor > 0.0 {
            let minor_ink = minor * rest;
            let major = (rest - minor_ink) / (1.0 - minor_ink).max(1e-4) / rest;
            if s <= minor {
                s / minor
            } else if s <= major {
                1.0
            } else {
                1.0 + (s - major) / (1.0 - major).max(1e-4) * (1.0 - pulse)
            }
        } else {
            s
        };
        s * rest + (cover * pulse - s * rest) * lift
    }

    /// The shader's `one-map` for one texel's two coverages under a lift.
    fn two_shaded(look: &Look, minor: u8, major: u8, lift: f32) -> f32 {
        let pulse = f32::from(look.pulse_alpha) / 255.0;
        let ink = |c: u8, a: u8| {
            let rest = f32::from(a) / 255.0;
            f32::from(c) / 255.0 * (rest + (pulse - rest) * lift)
        };
        let (m, big) = (
            ink(minor, look.minor_colour[3]),
            ink(major, look.major_colour[3]),
        );
        big + m * (1.0 - big)
    }

    /// **`r8` shades a texel as `rg8` does**: for every pair of coverages
    /// on both pages' inks, the one channel's strength tinted at its whole
    /// comes to the alpha the two channels laid one over the other come to,
    /// within a level; and under the pulse's whole lift a minor line at
    /// every coverage, a whole major line, and a whole major line over a
    /// minor line at every coverage come to what the two channels lifted
    /// come to, within a level and a half for the minor line and two (the
    /// strength's rounding, steeper there) for the others; a major line's fading edge alone
    /// comes brighter, never dimmer.
    #[test]
    fn r8_reproduces_rg8_shaded_alpha() {
        for look in looks() {
            let strength = Strength::of(&look);
            let mut worst = 0.0f32;
            for minor in (0..=255u8).step_by(5) {
                for major in (0..=255u8).step_by(5) {
                    let s = f32::from(strength.texel(&look, minor, major)) / 255.0;
                    let off = (strength_shaded(&look, s, 0.0)
                        - two_shaded(&look, minor, major, 0.0))
                    .abs()
                        * 255.0;
                    worst = worst.max(off);
                }
            }
            assert!(worst <= 1.0, "{look:?}: off by {worst} at rest");
            for c in (0..=255u8).step_by(5) {
                let s = f32::from(strength.texel(&look, c, 0)) / 255.0;
                let off =
                    (strength_shaded(&look, s, 1.0) - two_shaded(&look, c, 0, 1.0)).abs() * 255.0;
                assert!(
                    off <= 1.5,
                    "{look:?}: a minor line at {c} lifted off by {off}"
                );
            }
            let s = f32::from(strength.texel(&look, 0, 255)) / 255.0;
            let off =
                (strength_shaded(&look, s, 1.0) - two_shaded(&look, 0, 255, 1.0)).abs() * 255.0;
            // Within the strength's rounding: a byte of it past the major's
            // share reads as a minor line under it, and past that share a
            // byte of strength is most of a level lifted.
            assert!(off <= 2.0, "{look:?}: a major line lifted off by {off}");
            // A whole major line over a minor line of any coverage, lifted.
            for c in (0..=255u8).step_by(5) {
                let s = f32::from(strength.texel(&look, c, 255)) / 255.0;
                let off =
                    (strength_shaded(&look, s, 1.0) - two_shaded(&look, c, 255, 1.0)).abs() * 255.0;
                assert!(
                    off <= 2.0,
                    "{look:?}: a major line over a minor at {c} lifted off by {off}"
                );
            }
            // A major line's fading edge alone is read as a minor line's:
            // lifted brighter, at most by the shares' ratio.
            for c in (0..=255u8).step_by(5) {
                let s = f32::from(strength.texel(&look, 0, c)) / 255.0;
                let (one, two) = (strength_shaded(&look, s, 1.0), two_shaded(&look, 0, c, 1.0));
                assert!(one + 1.5 / 255.0 >= two, "{look:?}: an edge at {c}");
            }
        }
    }

    /// **`bc4` is the default** (the owner, 2026-11-01): with no lever, or
    /// one whose word is unknown; `rg8` and `r8` stay reachable by name.
    #[test]
    fn the_default_is_bc4() {
        assert_eq!(DEFAULT_FORMAT, MapFormat::Bc4);
        assert_eq!(format_of(None), MapFormat::Bc4);
        assert_eq!(format_of(Some("")), MapFormat::Bc4);
        assert_eq!(format_of(Some("bc7")), MapFormat::Bc4);
        assert_eq!(format_of(Some(" RG8 ")), MapFormat::Rg8);
        assert_eq!(format_of(Some("r8")), MapFormat::R8);
    }

    /// **The lever's formats, and where they fall back**: `bc4` for none or
    /// an unknown word; `bc4` is `r8` on a device that takes no BC blocks
    /// or has not said; either is `rg8` where the inks differ in hue.
    #[test]
    fn the_format_falls_back_where_it_must() {
        assert_eq!(format_of(None), MapFormat::Bc4);
        assert_eq!(format_of(Some("rg8")), MapFormat::Rg8);
        assert_eq!(format_of(Some(" R8 ")), MapFormat::R8);
        assert_eq!(format_of(Some("bc4")), MapFormat::Bc4);
        assert_eq!(format_of(Some("bc7")), MapFormat::Bc4);
        let [green, _] = looks();
        let (r8, bc4, rg8) = (MapFormat::R8, MapFormat::Bc4, MapFormat::Rg8);
        assert_eq!(format_given(bc4, &green, Some(true)), bc4);
        assert_eq!(format_given(bc4, &green, Some(false)), r8);
        assert_eq!(format_given(bc4, &green, None), r8);
        assert_eq!(format_given(r8, &green, Some(false)), r8);
        assert_eq!(format_given(rg8, &green, Some(true)), rg8);
        let two_hues = Look {
            minor_colour: [200, 40, 40, 40],
            ..green
        };
        assert_eq!(format_given(bc4, &two_hues, Some(true)), rg8);
        assert_eq!(format_given(r8, &two_hues, Some(true)), rg8);
    }

    /// **The key moves with the inks' alphas where one channel holds
    /// them**, and with the format; under `rg8` it is the key as before
    /// whatever the alphas.
    #[test]
    fn the_key_changes_with_the_inks_ratio() {
        let asked = |format: MapFormat, alphas: [u8; 2]| {
            Asked {
                heights: 1,
                interval: 10f32.to_bits(),
                texel: 5.7f64.to_bits(),
                step: 8f32.to_bits(),
                width: 1.6f32.to_bits(),
                major: 5,
                half: 512,
                format,
                alphas,
            }
            .key()
        };
        for format in [MapFormat::R8, MapFormat::Bc4] {
            assert_ne!(asked(format, [40, 90]), asked(format, [40, 80]));
            assert_ne!(asked(format, [40, 90]), asked(format, [30, 90]));
            assert_eq!(asked(format, [40, 90]), asked(format, [40, 90]));
            assert_ne!(asked(format, [40, 90]), asked(MapFormat::Rg8, [40, 90]));
        }
        assert_ne!(
            asked(MapFormat::R8, [40, 90]),
            asked(MapFormat::Bc4, [40, 90])
        );
        assert_eq!(
            asked(MapFormat::Rg8, [40, 90]),
            asked(MapFormat::Rg8, [40, 80])
        );
        // The key as it was before the formats: the same tuple, hashed.
        let before = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (
                1usize,
                10f32.to_bits(),
                5.7f64.to_bits(),
                8f32.to_bits(),
                1.6f32.to_bits(),
                5i32,
                512u32,
            )
                .hash(&mut h);
            h.finish()
        };
        assert_eq!(asked(MapFormat::Rg8, [40, 90]), before);
    }

    /// **One channel keeps the K8 blocks and one instance**: under `r8`
    /// and `bc4` the blocks are the strength's, every texel holding a line
    /// (BC4's decoded) lies in a block that says so, the bytes are what the
    /// format says, and the map is placed as one instance past 4, tinted
    /// at the whole.
    #[test]
    fn one_channel_keeps_its_blocks_and_is_one_instance() {
        use crate::instrument::{GlyphAtlas, MAP, MAP_BLOCK};
        let side = 256u32;
        let mut two = vec![0u8; (side * side * 2) as usize];
        stroke(&mut two, side, 0, [10.0, 14.0], [240.0, 90.0], 2.4);
        stroke(&mut two, side, 1, [60.0, 230.0], [130.0, 20.0], 2.4);
        let [_, blue] = looks();
        let size = [side, side];
        let strength = Strength::of(&blue);
        let one: Vec<u8> = two
            .chunks_exact(2)
            .map(|t| strength.texel(&blue, t[0], t[1]))
            .collect();
        for format in [MapFormat::R8, MapFormat::Bc4] {
            let (texels, blocks, _) = kept(two.clone(), size, &blue, format);
            assert_eq!(texels.len(), format.bytes(size), "{format:?}");
            assert_eq!(blocks, MapLayer::blocks_of_channels(&one, size, 1));
            assert!(blocks.iter().any(|&b| b) && !blocks.iter().all(|&b| b));
            let across = side.div_ceil(MAP_BLOCK);
            for y in 0..side {
                for x in 0..side {
                    let held = match format {
                        MapFormat::Bc4 => {
                            let at = ((y / 4) * (side / 4) + x / 4) as usize * bc4::BLOCK_BYTES;
                            let block: [u8; bc4::BLOCK_BYTES] =
                                texels[at..at + bc4::BLOCK_BYTES].try_into().unwrap();
                            bc4::decoded(&block)[((y % 4) * 4 + x % 4) as usize] > 0.0
                        }
                        _ => texels[(y * side + x) as usize] > 0,
                    };
                    if held {
                        assert!(
                            blocks[((y / MAP_BLOCK) * across + x / MAP_BLOCK) as usize],
                            "{format:?}: {x},{y} holds a line its block does not"
                        );
                    }
                }
            }
            let mut atlas = GlyphAtlas::new();
            atlas.map = MapLayer {
                texels,
                size,
                revision: 1,
                origin: [-128.0, -128.0],
                texel: 1.0,
                key: 0,
                blocks,
                format,
                ..MapLayer::default()
            };
            let heights = Arc::new(
                Heights::from_support(&crate::topography::tests::hill_and_building())
                    .expect("a grid"),
            );
            let ground = Ground {
                heights,
                at: [0.0, 0.0],
                forward: [1.0, 0.0],
            };
            let look = Look {
                per_pixel: 2.0,
                ..blue
            };
            let mut c = Canvas::new((512, 384), &mut atlas);
            place(
                &mut c,
                [0.0, 0.0, 512.0, 384.0],
                &ground,
                None,
                &look,
                canvas::Parts::NONE,
            );
            let maps: Vec<_> = c.instances.iter().filter(|i| i.kind == MAP).collect();
            assert_eq!(maps.len(), 1, "{format:?}: one instance");
            assert!((maps[0].p[4] - (4.0 + strength.minor)).abs() < 1e-6);
            assert!(strength.minor > 0.0 && strength.minor < 1.0);
            assert_eq!(maps[0].colour[3], strength.top);
        }
    }

    /// **The CPU copy freed, and drawn again only for a device that lacks
    /// it** (the owner, 2026-11-01): a map drawn by its thread and taken up;
    /// the device says it holds it, and its texels go, its blocks, size,
    /// place, key and revision kept, and frames after go on placing it with
    /// nothing drawn again. A device made after (its store another, holding
    /// nothing) has it drawn again: the map as it stands placed every frame
    /// until the new one lands, and from then the texels kept for both.
    ///
    /// **In a child process of its own**: it asserts on `PENDING`, the bake's
    /// one slot for the whole process, and any other test of this binary that
    /// draws a map (the pages', the cockpits') fills that slot while this one
    /// counts on it being empty: it failed in one whole run of four and never
    /// alone (2026-12-09). The same cure as the roof tiers' control's.
    #[test]
    fn a_freed_map_is_drawn_again_only_for_a_device_that_lacks_it() {
        use crate::instrument::{GlyphAtlas, MAP, MapHeld};
        const CHILD: &str = "MERCS_TEST_RADAR_FREED_CHILD";
        const NAME: &str =
            "radar_map::tests::a_freed_map_is_drawn_again_only_for_a_device_that_lacks_it";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && text.contains("1 passed"),
                "the child run failed:
{text}
{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let heights = Arc::new(
            Heights::from_support(&crate::topography::tests::hill_and_building()).expect("a grid"),
        );
        let ground = Ground {
            heights,
            at: [300.0, -200.0],
            forward: [0.0, 1.0],
        };
        // A small map (256 texels a side, quick on a debug build) across
        // 5 km of the hill, so it holds lines.
        let look = Look {
            shown: 40.0,
            per_pixel: 40.0,
            ..looks()[0]
        };
        let mut atlas = GlyphAtlas::new();
        let id = atlas.id;
        // One frame's page: whether the map was placed, and its instances.
        let frame = |atlas: &mut GlyphAtlas| {
            let mut c = Canvas::new((512, 384), atlas);
            let placed = draw_in(&mut c, [0.0, 0.0, 512.0, 384.0], &ground, None, &look, None);
            let maps = c.instances.iter().filter(|i| i.kind == MAP).count();
            (placed, maps)
        };
        let pending = || PENDING.lock().expect("the bake's slot").is_some();
        let until = |atlas: &mut GlyphAtlas, what: &dyn Fn(&GlyphAtlas) -> bool| {
            let began = std::time::Instant::now();
            loop {
                let drawn = frame(atlas);
                if what(atlas) {
                    return drawn;
                }
                assert!(began.elapsed().as_secs() < 120, "the bake landed");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        // The first map, drawn on its thread and taken up.
        let (placed, maps) = until(&mut atlas, &|a| a.map.drawn());
        assert!(placed && maps > 0, "the first map is placed: {maps}");
        let first = atlas.map.revision;
        let (size, origin, key, blocks) = (
            atlas.map.size,
            atlas.map.origin,
            atlas.map.key,
            atlas.map.blocks.clone(),
        );
        assert!(!atlas.map.texels.is_empty() && !atlas.map.freed);
        // The device holds it: the texels go, the rest stays.
        let one = MapHeld {
            store: 1_001,
            atlas: id,
            revision: first,
        };
        atlas.map.device_holds(id, Some(one));
        assert!(atlas.map.texels.is_empty() && atlas.map.freed && !atlas.map.lost);
        assert!(atlas.map.drawn());
        assert_eq!(
            (atlas.map.size, atlas.map.origin, atlas.map.key),
            (size, origin, key)
        );
        assert_eq!(atlas.map.blocks, blocks);
        // **Not drawn again because the texels went**: frames go on placing
        // it, none asks for a bake, its revision stays.
        for _ in 0..20 {
            let (placed, maps) = frame(&mut atlas);
            assert!(placed && maps > 0, "the freed map is placed");
            assert!(!pending(), "nothing drawn again for the freed texels");
            atlas.map.device_holds(id, Some(one));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(atlas.map.revision, first);
        assert!(atlas.map.texels.is_empty());
        // **A device made after the free**: another store, holding nothing.
        let other = MapHeld {
            store: 1_002,
            atlas: 0,
            revision: 0,
        };
        atlas.map.device_holds(id, Some(other));
        assert!(atlas.map.lost && atlas.map.keep);
        // The map as it stands placed every frame until the new one lands.
        let began = std::time::Instant::now();
        loop {
            let (placed, maps) = frame(&mut atlas);
            assert!(placed && maps > 0, "the old map is placed meanwhile");
            if atlas.map.revision != first {
                break;
            }
            assert!(atlas.map.lost, "still lost until the new map lands");
            assert!(began.elapsed().as_secs() < 120, "the bake landed");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(atlas.map.revision, first + 1, "drawn again once");
        assert!(!atlas.map.lost && !atlas.map.freed && atlas.map.keep);
        assert!(!atlas.map.texels.is_empty());
        assert_eq!(atlas.map.size, size, "the same map, drawn again");
        // Both stores take it up, and the texels stay: two devices read it.
        for store in [1_002, 1_001] {
            atlas.map.device_holds(
                id,
                Some(MapHeld {
                    store,
                    atlas: id,
                    revision: first + 1,
                }),
            );
            assert!(!atlas.map.texels.is_empty() && !atlas.map.freed);
        }
        assert_eq!(atlas.map.stores, vec![1_002, 1_001]);
        // A device that has not yet taken a map whose texels are here asks
        // for nothing: it takes them up when it next draws a screen.
        let mut fresh = atlas.map.clone();
        fresh.keep = false;
        fresh.device_holds(id, Some(other));
        assert!(!fresh.lost && !fresh.texels.is_empty());
        // And another atlas's map at the same revision is not this one's.
        fresh.device_holds(
            id,
            Some(MapHeld {
                store: 1_003,
                atlas: id + 1,
                revision: first + 1,
            }),
        );
        assert!(!fresh.freed && !fresh.texels.is_empty());
        for _ in 0..5 {
            frame(&mut atlas);
            assert!(!pending(), "nothing drawn again once both hold it");
        }
        assert_eq!(atlas.map.revision, first + 1);
    }
}
