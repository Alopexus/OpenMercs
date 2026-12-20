//! **The remade sky** (stream T, task T5 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`; ADR 0047, section 6;
//! `MERCS_SKY=remade`, off by default): the mission's backdrop drawn again at
//! a higher resolution, at infinity, by the device (`hardware::sky`).
//!
//! **Which sky a flight draws** (wave 5, S7) is its presentation's
//! (`Presentation::sky`: the original's under Classic, the modern sky,
//! [`modern`], under Enhanced), with `MERCS_SKY=original|remade|modern` over
//! it ([`chosen`]). A mission whose backdrop is not a planet's dome (a space
//! station's dome, an arena with none) draws the original's whichever is
//! chosen, and the horizon's fog band ([`band`]) over it where the world is
//! fogged; so does a Solaris arena under the modern sky ([`for_scene`], S9:
//! the owner's "Original dome."), whatever its dome. **A space mission**
//! (S10, [`space`]) draws a starfield under the original's dome, in either
//! preset, and no fog.
//!
//! **What it replaces, read from the mission's own dome**
//! (`docs/reverse-engineering/backdrop.md`): the dome's faces are sorted by
//! their shape, never by a name or a number.
//!
//! - **The ring**: the upright faces standing on the dome's base (sixteen on
//!   `skydome` and `skydomf`), unrolled into a strip by azimuth, each column
//!   read off the face it meets through that face's own texture
//!   coordinates, as the original normalises them; remade by
//!   [`mercs_texgen::sky::ring`] with its silhouette kept, and drawn at the
//!   original's radius and height about the eye's height.
//! - **The cloud sheet**: the level face above the eye spanning more than a
//!   million units (one on every dome that has one); remade by
//!   [`mercs_texgen::sky::clouds`] as one repeat of the original's, its
//!   coordinates the original's own (a plane fitted through its corners'
//!   normalised texels), the original's scroll ([`mercs_app::sky::SkyScroll`])
//!   added. It fades where the original's sheet ends.
//! - **The panels**: every other face with an image (a sun, a moon, the
//!   space scenes' planets and nebulae), at their corners' directions,
//!   upscaled by [`mercs_texgen::sky::panel`]. The one whose image the
//!   families table names a sun is the sun: its core is lit past white (the
//!   HDR part) and it glows.
//!
//! **What it keeps**: a level sheet below the eye (`skydomf`'s mist at 233
//! units, which the world must stay behind) is drawn as the original's,
//! from the same lists; a dome with too few ring faces keeps its ring; a
//! dome binding no image at all (`buz1scn1`'s) is not remade.
//!
//! **Missing channels draw nothing**, as recovered by S1. World assembly
//! omits those textured faces before either renderer or this remaker sees
//! them. Other shells and the mission fill remain visible in both sky modes;
//! no substitute cloud, sun, moon or flat class colour is invented.
//!
//! **Fog meets the horizon**: where the world is fogged, a band of the fog's
//! colour rises from the horizon (`Look::haze_degrees`), so the far ground,
//! fogged to that colour, meets a sky of the same colour. The world's fog is
//! the mission's own reading (`reach`), unchanged.
//!
//! **Classic is the original's**: the device draws no remade sky under
//! Classic's look, whatever the filter (K6), nor under the nearest fetch,
//! and the caller draws the original's backdrop whenever the device
//! declines (`hardware::sky`).
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::SkyStyle;
use mercs_render::device::{
    ResidentWorldDraw, SkyAssets, SkyClouds, SkyFrame, SkyImage, SkyPanel, SkySun, SpaceBodies,
};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{Face, Fog};
use mercs_render::submit::Stage;
use mercs_render::texture::{SkyAnimation, Texture, normalise_face};
use mercs_texgen::sky::{self as texgen_sky, Image, Look, SkyRecipe};
use std::borrow::Cow;

#[path = "sky_modern.rs"]
pub mod modern;

#[path = "sky_band.rs"]
pub mod band;

#[path = "sky_space.rs"]
pub mod space;

#[path = "sky_celestial.rs"]
pub mod celestial;

#[path = "sky_arena.rs"]
pub mod arena;

#[cfg(test)]
#[path = "sky_census.rs"]
mod census;

/// `MERCS_SKY=original|remade|modern`: the lever over the flight's
/// presentation ([`chosen`]). An empty or unknown word says nothing.
pub const LEVER: &str = "MERCS_SKY";

/// The strip the ring is unrolled into: one column for each of the
/// original's ring texels (sixteen faces of half a 128-texel image), one row
/// for each of its rows.
pub const STRIP_WIDTH: u32 = 1024;
pub const STRIP_HEIGHT: u32 = 128;

/// The level a sheet must span to be a sheet, in units.
const SHEET_SPAN: f32 = 1_000_000.0;
/// Where along a ray the cloud sheet fades: the original's ends 1.43 million
/// units out.
const CLOUD_FADE: [f32; 2] = [700_000.0, 1_400_000.0];

/// What a `MERCS_SKY` word says, `None` for an empty or unknown one.
/// (`enhanced`, T5's old spelling of the remade sky, is unknown now that
/// Enhanced's sky is the modern one.)
#[must_use]
pub fn lever_sky(word: &str) -> Option<SkyStyle> {
    match word.trim().to_ascii_lowercase().as_str() {
        "original" | "classic" => Some(SkyStyle::Original),
        "remade" => Some(SkyStyle::Remade),
        "modern" => Some(SkyStyle::Modern),
        _ => None,
    }
}

crate::flight_switch::flight_switch! {
    /// **The flight's sky**, set when its mission is built from the flight's
    /// resolved presentation (S7). The original's until one is, so a device
    /// test draws what it asks for.
    static CAREER_SKY: SkyStyle = SkyStyle::Original;
}

/// Set the flight's sky, from its resolved presentation.
pub fn set_career_sky(sky: SkyStyle) {
    CAREER_SKY.set(sky);
}

/// **The sky this flight draws**: `MERCS_SKY` where it names one (read here
/// too, so a replay, whose ruleset is pinned, still takes it; not for a
/// restarted flight, whose ruleset holds it, `preset_restart`), else the
/// flight's presentation's ([`set_career_sky`]).
#[must_use]
pub fn chosen() -> SkyStyle {
    crate::preset_restart::lever(LEVER)
        .and_then(|v| lever_sky(&v))
        .unwrap_or_else(|| CAREER_SKY.get())
}

/// Whether the flight draws the remade sky.
#[must_use]
pub fn requested() -> bool {
    chosen() == SkyStyle::Remade
}

/// **The Solaris arenas' scene prefix** (wave 5, S9): `sol1` to `sol6`, the
/// six walled arenas of Solaris VII and the only scenes on that planet, the
/// same prefix T5's recipe 4 holds flat (`mercs_terrain::relief::HELD_FLAT`).
/// They keep the original's dome under the modern sky (the owner's Q8,
/// 2026-10-15: "Original dome.").
pub const ARENA_PREFIX: &str = "sol";

/// `MERCS_SKY_ARENAS=modern` draws the modern sky over the arenas too, as S7
/// drew them (the review control); any other word, or none, keeps their dome.
pub const ARENA_LEVER: &str = "MERCS_SKY_ARENAS";

/// Whether `scene` is a Solaris arena ([`ARENA_PREFIX`]), ignoring ASCII case.
#[must_use]
pub fn is_arena(scene: &str) -> bool {
    scene
        .trim()
        .get(..ARENA_PREFIX.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(ARENA_PREFIX))
}

/// **The sky a scene draws for the flight's choice** (S9): the choice, but
/// the original's dome on a Solaris arena where the modern sky is chosen,
/// unless `arenas_modern` ([`ARENA_LEVER`]) asks for the modern sky there.
/// The remade sky (T5, a lever) and the original's are kept as chosen.
#[must_use]
pub fn for_scene(sky: SkyStyle, scene: &str, arenas_modern: bool) -> SkyStyle {
    if sky == SkyStyle::Modern && is_arena(scene) && !arenas_modern {
        SkyStyle::Original
    } else {
        sky
    }
}

/// Whether [`ARENA_LEVER`] asks for the modern sky over the arenas.
#[must_use]
pub fn arenas_modern() -> bool {
    std::env::var(ARENA_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("modern"))
}

/// A number no other remade sky of this process carries, so a device holding
/// another mission's images takes these up.
fn next_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// **The backdrop a view draws, with the remade sky drawn first** where the
/// mission has one and the device draws it: the dome's faces and the
/// device's runs it does not replace. The original's whole backdrop, as
/// before, otherwise; and nothing in a view that draws no backdrop (the
/// image enhancement view, a pane or a plan with none gathered for it).
#[allow(clippy::too_many_arguments)]
pub fn drawn<'a>(
    stage: &mut Stage<'_>,
    client: &'a crate::Client,
    backdrop: &'a [Face],
    resident: &'a [ResidentWorldDraw],
    about_eye: Mat4,
    frame_eye: Vec3,
    fog: Option<Fog>,
    enhancing: bool,
) -> (Cow<'a, [Face]>, Cow<'a, [ResidentWorldDraw]>) {
    let original = (Cow::Borrowed(backdrop), Cow::Borrowed(resident));
    // **The space missions' stars** (S10), under either preset, first:
    // behind the dome's panels, which are drawn over them.
    space::drawn(
        stage,
        about_eye,
        band::view_has_sky(backdrop, resident),
        client.world.backdrop_faces.is_empty(),
        enhancing,
    );
    // A dome that binds nothing at all (`buz1scn1`'s) gathers no backdrop
    // in any view; the modern sky is drawn there all the same.
    let gathered = !(backdrop.is_empty() && resident.is_empty())
        || client
            .remade_sky
            .as_ref()
            .is_some_and(|sky| sky.modern.is_some() && sky.replaced.is_empty());
    let drawn_here = !enhancing && gathered;
    let Some(sky) = client.remade_sky.as_ref().filter(|_| drawn_here) else {
        return original;
    };
    // **A space mission's remade bodies** (S11), over the stars.
    if sky.bodies.is_some() {
        let panels = celestial::about(sky, frame_eye.y);
        let Some(frame) = celestial::frame(sky, about_eye, &panels) else {
            return original;
        };
        if !stage.device.draw_sky(&frame) {
            return original;
        }
        celestial::said_drawn();
        return (
            Cow::Owned(sky.kept_faces(backdrop)),
            Cow::Owned(sky.kept_draws(resident)),
        );
    }
    // **A night arena** (E8): the night fill over what the frame left
    // clear, then the stars over it, in place of the whole dome. **The
    // 8-bit build's black** (E8b, Classic): nothing drawn, every device;
    // the frame's fill is black ([`arena::SkyLight::clear`]).
    if let Some(night) = &sky.night {
        if night.black {
            arena::said_black();
            return (
                Cow::Owned(sky.kept_faces(backdrop)),
                Cow::Owned(sky.kept_draws(resident)),
            );
        }
        let fill = sky.frame(about_eye, frame_eye.y, [0.0; 2], night.fill, None, &[]);
        if !stage.device.draw_sky(&fill) {
            return original;
        }
        if let Some(stars) = night.stars {
            arena::stars_drawn(stage, about_eye, stars);
        }
        arena::said_drawn();
        return (
            Cow::Owned(sky.kept_faces(backdrop)),
            Cow::Owned(sky.kept_draws(resident)),
        );
    }
    if let Some(plan) = &sky.modern {
        let terms = plan.terms(client, frame_eye, fog);
        let [r, g, b, _] = client.background;
        let mut frame = sky.frame(about_eye, frame_eye.y, [0.0; 2], [r, g, b], None, &[]);
        frame.modern = Some(terms);
        if !stage.device.draw_sky(&frame) {
            return original;
        }
        plan.said_drawn(&terms, fog, client.sky.rates());
        return (
            Cow::Owned(sky.kept_faces(backdrop)),
            Cow::Owned(sky.kept_draws(resident)),
        );
    }
    let panels = sky.panels_about(frame_eye.y);
    let [r, g, b, _] = client.background;
    // The horizon's fog band (N17), drawn after the backdrop, takes the
    // place of the remade sky's own fixed band while it is on.
    let own_band = fog.map(|f| f.colour).filter(|_| !band::on());
    let frame = sky.frame(
        about_eye,
        frame_eye.y,
        client.sky.offsets(),
        [r, g, b],
        own_band,
        &panels,
    );
    if !stage.device.draw_sky(&frame) {
        return original;
    }
    (
        Cow::Owned(sky.kept_faces(backdrop)),
        Cow::Owned(sky.kept_draws(resident)),
    )
}

/// A panel as the dome holds it, about the dome's centre.
#[derive(Debug, Clone, Copy)]
struct Panel {
    corners: [Vec3; 4],
    texels: [[f32; 2]; 4],
    image: u32,
    sun: bool,
}

/// **A mission's remade sky**: the images the device takes up, where each
/// layer stands, and which of the dome's faces it replaces.
#[derive(Debug, Clone)]
pub struct RemadeSky {
    pub assets: SkyAssets,
    /// By the dome's face: whether the remade sky draws it.
    replaced: Vec<bool>,
    /// The ring's radius and top.
    ring: Option<[f32; 2]>,
    /// The sheet's height over the dome's base and its coordinates.
    clouds: Option<(f32, [f32; 3], [f32; 3])>,
    panels: Vec<Panel>,
    /// The sun's colour, from its panel's core.
    sun_colour: [u8; 3],
    pub look: Look,
    /// What was built, for the log.
    pub summary: String,
    /// **The modern sky instead** (N13, `MERCS_SKY=modern`): drawn in
    /// place of every layer above, from the mission's light and fog.
    modern: Option<modern::Plan>,
    /// **A space mission's remade bodies instead** (S11, [`celestial`]):
    /// the panels alone, drawn by the device after the stars.
    bodies: Option<SpaceBodies>,
    /// **A night arena's sky instead** (E8, [`arena`]): the night fill and
    /// the stars, in place of the whole dome.
    night: Option<arena::Night>,
}

/// The decoded image a face's slot names, as the census keys it: its size,
/// its raw RGBA and its key.
struct Original<'a> {
    width: u16,
    height: u16,
    rgba: &'a [u8],
    key: Option<String>,
}

fn originals(world: &MissionWorld) -> Vec<Option<Original<'_>>> {
    let mut out: Vec<Option<Original<'_>>> = (0..world.images.len()).map(|_| None).collect();
    for (slot, bound) in world.bindings.images().iter().enumerate() {
        let Some(Some(index)) = world.image_index.get(slot) else {
            continue;
        };
        let image = &bound.decoded.image;
        if let Some(entry) = out.get_mut(*index) {
            *entry = Some(Original {
                width: image.width,
                height: image.height,
                rgba: &image.pixels,
                key: mercs_texgen::pixel_key(image.width, image.height, &image.pixels)
                    .ok()
                    .map(|k| k.hex()),
            });
        }
    }
    out
}

/// A face's corners about the dome's centre.
fn about(face: &Face, origin: [f32; 3]) -> Vec<Vec3> {
    face.positions[..face.corners]
        .iter()
        .map(|p| Vec3::new(p.x - origin[0], p.y - origin[1], p.z - origin[2]))
        .collect()
}

/// A face's texels as the original normalises them, unclipped and still.
fn normalised(face: &Face, image: &Texture) -> Vec<[f32; 2]> {
    let mut texels = face.texels[..face.corners].to_vec();
    normalise_face(image, face.channel, SkyAnimation::STILL, &mut texels);
    texels
}

/// The sample of a raw image at normalised coordinates, wrapping, nearest.
fn sample(original: &Original<'_>, u: f32, v: f32) -> [u8; 4] {
    let (w, h) = (i64::from(original.width), i64::from(original.height));
    let x = ((u * w as f32).floor() as i64).rem_euclid(w) as usize;
    let y = ((v * h as f32).floor() as i64).rem_euclid(h) as usize;
    let i = (y * original.width as usize + x) * 4;
    [
        original.rgba[i],
        original.rgba[i + 1],
        original.rgba[i + 2],
        original.rgba[i + 3],
    ]
}

/// Where a point of a face's plane lies in it, `(s, t)` along its first and
/// last edges, and its texels there.
fn on_face(corners: &[Vec3], texels: &[[f32; 2]], p: Vec3) -> Option<[f32; 2]> {
    if corners.len() < 4 {
        return None;
    }
    let e1 = corners[1].minus(corners[0]);
    let e3 = corners[3].minus(corners[0]);
    let rel = p.minus(corners[0]);
    let s = rel.dot(e1) / e1.dot(e1);
    let t = rel.dot(e3) / e3.dot(e3);
    let slack = 1e-3;
    if !(-slack..=1.0 + slack).contains(&s) || !(-slack..=1.0 + slack).contains(&t) {
        return None;
    }
    let (s, t) = (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0));
    let lerp =
        |a: [f32; 2], b: [f32; 2], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
    let bottom = lerp(texels[0], texels[1], s);
    let top = lerp(texels[3], texels[2], s);
    Some(lerp(bottom, top, t))
}

/// The affine map `u = a x + b z + c` through a face's first three corners.
fn plane_map(corners: &[Vec3], values: [f32; 3]) -> Option<[f32; 3]> {
    let (p, q, r) = (corners[0], corners[1], corners[2]);
    let (x1, z1) = (f64::from(q.x - p.x), f64::from(q.z - p.z));
    let (x2, z2) = (f64::from(r.x - p.x), f64::from(r.z - p.z));
    let det = x1 * z2 - x2 * z1;
    if det.abs() < 1e-6 {
        return None;
    }
    let (d1, d2) = (
        f64::from(values[1] - values[0]),
        f64::from(values[2] - values[0]),
    );
    let a = (d1 * z2 - d2 * z1) / det;
    let b = (x1 * d2 - x2 * d1) / det;
    let c = f64::from(values[0]) - a * f64::from(p.x) - b * f64::from(p.z);
    Some([a as f32, b as f32, c as f32])
}

fn sky_image(image: Image) -> SkyImage {
    SkyImage {
        width: image.width,
        height: image.height,
        rgba: image.rgba,
    }
}

fn to_image(original: &Original<'_>) -> Image {
    Image {
        width: u32::from(original.width),
        height: u32::from(original.height),
        rgba: original.rgba.to_vec(),
    }
}

/// A level sheet lower than this over the dome's base is a mist, not the
/// clouds.
const MIST_BELOW: f32 = 20_000.0;

/// **What a dome's face is, by its shape** (never by a name or a number):
/// an upright face standing on the base is the ring's; a level face
/// spanning more than [`SHEET_SPAN`] a sheet, at its lowest corner's
/// height; anything else a panel.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shell {
    Ring,
    Sheet { low: f32 },
    Other,
}

/// The shell a face's corners about the dome's centre make; `None` for a
/// face with no normal.
fn shell_of(corners: &[Vec3]) -> Option<Shell> {
    let n = corners[1]
        .minus(corners[0])
        .cross(corners[2].minus(corners[0]));
    let length = n.dot(n).sqrt();
    if length <= 0.0 {
        return None;
    }
    let upright = (n.y / length).abs();
    let (low, high) = corners
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c.y), h.max(c.y)));
    let (west, east) = corners
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c.x), h.max(c.x)));
    Some(if upright < 0.1 && low.abs() < 1_000.0 && high > 10_000.0 {
        Shell::Ring
    } else if upright > 0.99 && east - west > SHEET_SPAN {
        Shell::Sheet { low }
    } else {
        Shell::Other
    })
}

/// An image written as a PNG into `folder`, for a look; a failure is said.
fn write_strip(folder: &str, name: &str, image: &Image) {
    let texels: Vec<[u8; 4]> = image
        .rgba
        .chunks_exact(4)
        .map(|t| [t[0], t[1], t[2], t[3]])
        .collect();
    let png = mercs_render::png::encode_rgba(image.width, image.height, &texels);
    let path = std::path::Path::new(folder).join(name);
    if let Err(error) = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&path, png)) {
        println!("sky: {} not written: {error}", path.display());
    }
}

/// **The ring unrolled into a strip** ([`STRIP_WIDTH`] columns round from
/// azimuth 0, `atan2(x, z)`, row 0 at its top), each column read off the
/// face it meets through that face's own texels; with the ring's mean
/// radius and its top. `None` when fewer than eight faces stand on the
/// dome's base or the strip covers less than nine tenths of the round.
fn unrolled_ring(
    world: &MissionWorld,
    originals: &[Option<Original<'_>>],
    ring_faces: &[usize],
) -> Option<(Image, f32, f32)> {
    if ring_faces.len() < 8 {
        return None;
    }
    let faces = &world.backdrop_faces;
    let origin = world.backdrop_origin;
    let placed: Vec<(Vec<Vec3>, Vec<[f32; 2]>, usize)> = ring_faces
        .iter()
        .map(|&i| {
            let face = &faces[i];
            let image = face.image.unwrap_or(0);
            (
                about(face, origin),
                normalised(face, &world.images[image]),
                image,
            )
        })
        .collect();
    let top = placed
        .iter()
        .flat_map(|(c, _, _)| c.iter().map(|p| p.y))
        .fold(0.0f32, f32::max);
    let radius = placed
        .iter()
        .flat_map(|(c, _, _)| c.iter().map(|p| (p.x * p.x + p.z * p.z).sqrt()))
        .sum::<f32>()
        / placed.iter().map(|(c, _, _)| c.len()).sum::<usize>().max(1) as f32;
    let mut strip = Image::clear(STRIP_WIDTH, STRIP_HEIGHT);
    let mut covered = 0usize;
    for column in 0..STRIP_WIDTH {
        let turn = (column as f32 + 0.5) / STRIP_WIDTH as f32;
        let (s, c) = (turn * std::f32::consts::TAU).sin_cos();
        let toward = Vec3::new(s, 0.0, c);
        for (corners, texels, image) in &placed {
            let n = corners[1]
                .minus(corners[0])
                .cross(corners[2].minus(corners[0]));
            let facing = n.dot(toward);
            if facing.abs() < 1e-9 {
                continue;
            }
            let along = n.dot(corners[0]) / facing;
            if along <= 0.0 {
                continue;
            }
            let mut hit = false;
            for row in 0..STRIP_HEIGHT {
                let y = top * (1.0 - (row as f32 + 0.5) / STRIP_HEIGHT as f32);
                let p = Vec3::new(toward.x * along, y, toward.z * along);
                let Some(uv) = on_face(corners, texels, p) else {
                    continue;
                };
                let Some(Some(original)) = originals.get(*image) else {
                    continue;
                };
                let texel = sample(original, uv[0], uv[1]);
                let at = ((row * STRIP_WIDTH + column) * 4) as usize;
                strip.rgba[at..at + 4].copy_from_slice(&texel);
                hit = true;
            }
            if hit {
                covered += 1;
                break;
            }
        }
    }
    (covered * 10 >= STRIP_WIDTH as usize * 9).then_some((strip, radius, top))
}

/// The names the families table gives a key.
fn names_of(key: &str) -> Vec<String> {
    mercs_texgen::families::table()
        .ok()
        .and_then(|rows| {
            rows.into_iter()
                .find(|row| row.key.hex().eq_ignore_ascii_case(key))
        })
        .map(|row| row.names)
        .unwrap_or_default()
}

impl RemadeSky {
    /// **The flight's sky for a mission** ([`chosen`]): the modern sky
    /// where it is chosen and the backdrop is a planet's dome, the remade
    /// where it is chosen and the dome has something to remake, `None` (the
    /// original's) otherwise, and under Classic's look whatever is chosen;
    /// said in the log. `scene` names the modern sky's row of the weather
    /// table (N17).
    #[must_use]
    pub fn requested_for(world: &MissionWorld, scene: &str) -> Option<Self> {
        let sky = chosen();
        let lever = crate::preset_restart::lever(LEVER)
            .and_then(|v| lever_sky(&v))
            .is_some();
        let source = if lever {
            "MERCS_SKY"
        } else {
            "the flight's presentation"
        };
        // **sol1's sky under Classic, the 8-bit build's black** (E8b): the
        // dome set aside whatever sky is chosen, nothing drawn in its place.
        if let Some(black) = arena::black_for(scene, crate::hardware::image_look::classic_images())
        {
            let said = arena::describe_black(scene);
            println!("{said}");
            return Self::night(world, black, said);
        }
        if sky != SkyStyle::Original && crate::hardware::image_look::classic_images() {
            println!(
                "sky: the original's, as Classic's look keeps it ({sky:?} chosen by {source} \
                 is set aside)"
            );
            return None;
        }
        if sky == SkyStyle::Original {
            println!("sky: the original's ({source}; {LEVER}=modern draws the modern sky)");
            return None;
        }
        if for_scene(sky, scene, arenas_modern()) == SkyStyle::Original {
            // **sol1's night sky** (E8), in place of the original's dome.
            if let Some(night) = arena::night_for(scene) {
                let said = arena::describe(scene, &night);
                println!("{said}");
                return Self::night(world, night, said);
            }
            println!(
                "sky: the original's dome on {scene}, a Solaris arena (the owner's Q8, S9; the \
                 modern sky chosen by {source} is set aside here; {ARENA_LEVER}=modern draws it)"
            );
            return None;
        }
        if modern::requested() {
            let built = modern::Plan::build(world, scene).map(|(plan, assets)| Self {
                assets: SkyAssets {
                    revision: next_revision(),
                    ..assets
                },
                replaced: plan.replaced.clone(),
                ring: None,
                clouds: None,
                panels: Vec::new(),
                sun_colour: [255; 3],
                look: Look::default(),
                summary: plan.summary.clone(),
                modern: Some(plan),
                bodies: None,
                night: None,
            });
            // **A space mission** (S11): its dome cannot take the modern
            // sky; Enhanced draws its celestial images remade.
            if built.is_none() && space::current().is_some() {
                println!(
                    "sky: modern ({source}), but this mission's backdrop is a space dome; the \
                     original's is drawn, its celestial images remade where they have a recipe"
                );
                let remade = celestial::build(world, next_revision());
                if let Some(sky) = &remade {
                    println!("{}", sky.summary);
                }
                return remade;
            }
            match &built {
                Some(sky) => println!("{}", sky.summary),
                None => println!(
                    "sky: modern ({source}), but this mission's backdrop is not a planet's dome \
                     (a space dome, or none); the original's is drawn"
                ),
            }
            return built;
        }
        if !requested() {
            return None;
        }
        let started = std::time::Instant::now();
        let built = Self::build(world, next_revision());
        match &built {
            Some(sky) => println!(
                "{} in {:.2} s; drawn under the linear filter only, the original's under Classic's",
                sky.summary,
                started.elapsed().as_secs_f64()
            ),
            None => println!(
                "sky: remade ({source}), but this mission's backdrop has nothing to remake; the original's is drawn"
            ),
        }
        built
    }

    /// **The remade sky for a mission's dome**, its layers made or read
    /// from the texture cache; `None` for a mission with no dome, or one
    /// whose dome has nothing the remade sky replaces.
    #[must_use]
    pub fn build(world: &MissionWorld, revision: u64) -> Option<Self> {
        let faces = &world.backdrop_faces;
        if faces.is_empty() {
            return None;
        }
        let origin = world.backdrop_origin;
        let originals = originals(world);
        let mut replaced = vec![false; faces.len()];
        let mut ring_faces = Vec::new();
        let mut sheet = None;
        let mut panels = Vec::new();
        let mut set_key: Option<(u16, String)> = None;
        for (index, face) in faces.iter().enumerate() {
            let Some(image) = face.image else {
                // An authored untextured face is not an absent channel.
                continue;
            };
            let Some(Some(original)) = originals.get(image) else {
                continue;
            };
            if face.corners < 4 {
                continue;
            }
            let corners = about(face, origin);
            let rank = [0x15D, 0x16C, 0x16D, 0x18D, 0x18C, 0x17C, 0x17D]
                .iter()
                .position(|&c| c == face.channel)
                .map_or(99, |p| p as u16);
            if let Some(key) = &original.key
                && set_key.as_ref().is_none_or(|(r, _)| rank < *r)
            {
                set_key = Some((rank, key.clone()));
            }
            let Some(shell) = shell_of(&corners) else {
                continue;
            };
            if shell == Shell::Ring {
                ring_faces.push(index);
            } else if let Shell::Sheet { low } = shell {
                // A sheet above the eye is the clouds; one at the floor (a
                // mist) stays the original's.
                if low > MIST_BELOW && sheet.is_none() {
                    sheet = Some(index);
                }
            } else if panels.len() < crate::hardware::sky::PANELS
                && original.width == 128
                && original.height == 128
            {
                let texels = normalised(face, &world.images[image]);
                let sun = original
                    .key
                    .as_deref()
                    .is_some_and(|k| names_of(k).iter().any(|n| n.ends_with("SUN")));
                panels.push((
                    index,
                    Panel {
                        corners: [corners[0], corners[1], corners[2], corners[3]],
                        texels: [texels[0], texels[1], texels[2], texels[3]],
                        image: image as u32,
                        sun,
                    },
                ));
            }
        }
        let key = set_key.map(|(_, key)| key)?;
        let recipe = texgen_sky::recipe_for(&key).unwrap_or_else(|| SkyRecipe::fallback(&key));
        let cache = mercs_texgen::cache::default_root();
        let mut made = 0usize;
        let mut read = 0usize;
        let mut layer = |name: &str, original: &Image, make: &dyn Fn(&Image) -> Image| {
            let digest = texgen_sky::digest(&recipe, name, original);
            let (image, from_cache) =
                texgen_sky::cached(cache.as_deref(), &digest, || make(original));
            if from_cache {
                read += 1;
            } else {
                made += 1;
            }
            image
        };
        // The ring, unrolled.
        let mut ring = None;
        if let Some((strip, radius, top)) = unrolled_ring(world, &originals, &ring_faces) {
            for &i in &ring_faces {
                replaced[i] = true;
            }
            // `MERCS_SKY_STRIP=<folder>`: the original's ring as unrolled,
            // and the remade one, written for a look at what was kept.
            let image = layer("ring", &strip, &|s| texgen_sky::ring(s, &recipe));
            if let Ok(folder) = std::env::var("MERCS_SKY_STRIP") {
                write_strip(&folder, &format!("ring-strip-{}.png", recipe.name), &strip);
                write_strip(&folder, &format!("ring-remade-{}.png", recipe.name), &image);
            }
            ring = Some(([radius, top], image));
        }
        // The cloud sheet.
        let mut clouds = None;
        if let Some(index) = sheet {
            let face = &faces[index];
            let image = face.image.unwrap_or(0);
            if let Some(Some(original)) = originals.get(image) {
                let corners = about(face, origin);
                let texels = normalised(face, &world.images[image]);
                let u = plane_map(&corners, [texels[0][0], texels[1][0], texels[2][0]]);
                let v = plane_map(&corners, [texels[0][1], texels[1][1], texels[2][1]]);
                if let (Some(u), Some(v)) = (u, v) {
                    replaced[index] = true;
                    let made = layer("clouds", &to_image(original), &|s| {
                        texgen_sky::clouds(s, &recipe)
                    });
                    clouds = Some(((corners[0].y, u, v), made));
                }
            }
        }
        // The panels, each upscaled once, however many faces show it.
        let mut panel_images: Vec<(usize, SkyImage)> = Vec::new();
        let mut placed_panels = Vec::new();
        let mut sun_colour = [255, 255, 255];
        for (index, mut panel) in panels {
            let Some(Some(original)) = originals.get(panel.image as usize) else {
                continue;
            };
            let layer_index = match panel_images
                .iter()
                .position(|(i, _)| *i == panel.image as usize)
            {
                Some(at) => at,
                None => {
                    let image = to_image(original);
                    let up = layer("panel", &image, &|s| texgen_sky::panel(s, &recipe));
                    if panel.sun {
                        sun_colour = texgen_sky::core_colour(&image);
                    }
                    panel_images.push((panel.image as usize, sky_image(up)));
                    panel_images.len() - 1
                }
            };
            replaced[index] = true;
            panel.image = layer_index as u32;
            placed_panels.push(panel);
        }
        if !replaced.iter().any(|&r| r) {
            return None;
        }
        let summary = format!(
            "sky: remade ({}, recipe {}): {} of the dome's {} faces drawn by the device or \
             left out (ring {}, cloud sheet {}, {} panels{}; {} missing textured faces \
             already omitted by recovered binding); {made} layers made, {read} from the cache",
            if mercs_texgen::sky::recipe_for(&key).is_some() {
                "committed recipe"
            } else {
                "no recipe for this set, the defaults"
            },
            recipe.name,
            replaced.iter().filter(|&&r| r).count(),
            faces.len(),
            match &ring {
                Some(([radius, top], _)) => format!("{radius:.0} out, {top:.0} high"),
                None => "no".to_owned(),
            },
            if clouds.is_some() { "yes" } else { "no" },
            placed_panels.len(),
            if placed_panels.iter().any(|p| p.sun) {
                ", a sun"
            } else {
                ""
            },
            world.backdrop_unbound.len(),
        );
        Some(Self {
            assets: SkyAssets {
                revision,
                ring: ring.as_ref().map(|(_, image)| sky_image(image.clone())),
                clouds: clouds.as_ref().map(|(_, image)| sky_image(image.clone())),
                panels: panel_images.into_iter().map(|(_, image)| image).collect(),
                distant: None,
                spires: None,
            },
            replaced,
            ring: ring.map(|(place, _)| place),
            clouds: clouds.map(|(place, _)| place),
            panels: placed_panels,
            sun_colour,
            look: recipe.look,
            summary,
            modern: None,
            bodies: None,
            night: None,
        })
    }

    /// **A night arena's sky** (E8, [`arena`]): every face of the dome
    /// replaced, the device drawing `night`'s fill and stars where the frame
    /// is left clear; `None` for a mission with no dome.
    #[must_use]
    pub fn night(world: &MissionWorld, night: arena::Night, summary: String) -> Option<Self> {
        if world.backdrop_faces.is_empty() {
            return None;
        }
        Some(Self {
            assets: SkyAssets {
                revision: next_revision(),
                ..SkyAssets::default()
            },
            replaced: vec![true; world.backdrop_faces.len()],
            ring: None,
            clouds: None,
            panels: Vec::new(),
            sun_colour: [255; 3],
            look: Look {
                stars: 0.0,
                ..Look::default()
            },
            summary,
            modern: None,
            bodies: None,
            night: Some(night),
        })
    }

    /// **The mist sheet left undrawn** while the layer of fog is on (ADR
    /// 0207, option C: the sheet is the layer's top seen edge-on, and the
    /// layer draws it now): every level sheet the dome keeps below
    /// [`MIST_BELOW`] marked as the remade sky's, so the original's backdrop
    /// no longer draws it. How many faces it marked; none for a sky that
    /// keeps no face list of the dome.
    pub fn leave_mist_undrawn(&mut self, world: &MissionWorld) -> usize {
        let faces = &world.backdrop_faces;
        if faces.len() != self.replaced.len() {
            return 0;
        }
        let mut marked = 0;
        for (face, replaced) in faces.iter().zip(self.replaced.iter_mut()) {
            if *replaced || face.corners < 4 {
                continue;
            }
            if let Some(Shell::Sheet { low }) = shell_of(&about(face, world.backdrop_origin))
                && low <= MIST_BELOW
            {
                *replaced = true;
                marked += 1;
            }
        }
        marked
    }

    /// The dome's faces the original's backdrop still draws, from the list
    /// the frame gathered (the dome's faces, in its order).
    #[must_use]
    pub fn kept_faces(&self, faces: &[Face]) -> Vec<Face> {
        if faces.len() != self.replaced.len() {
            return faces.to_vec();
        }
        faces
            .iter()
            .zip(&self.replaced)
            .filter(|&(_, &replaced)| !replaced)
            .map(|(face, _)| *face)
            .collect()
    }

    /// The device's runs of the dome less the faces the remade sky draws.
    #[must_use]
    pub fn kept_draws(&self, draws: &[ResidentWorldDraw]) -> Vec<ResidentWorldDraw> {
        let mut out = Vec::new();
        for draw in draws {
            let (start, end) = (draw.faces.start as usize, draw.faces.end as usize);
            if end - start != self.replaced.len() {
                out.push(draw.clone());
                continue;
            }
            let mut run: Option<usize> = None;
            for k in 0..=self.replaced.len() {
                let keep = k < self.replaced.len() && !self.replaced[k];
                match (keep, run) {
                    (true, None) => run = Some(k),
                    (false, Some(from)) => {
                        out.push(ResidentWorldDraw {
                            morph: 0.0,
                            faces: (start + from) as u32..(start + k) as u32,
                            rows: draw.rows,
                        });
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// The panels about an eye `eye_y` over the dome's base.
    #[must_use]
    pub fn panels_about(&self, eye_y: f32) -> Vec<SkyPanel> {
        self.panels
            .iter()
            .map(|panel| SkyPanel {
                corners: panel.corners.map(|c| Vec3::new(c.x, c.y - eye_y, c.z)),
                texels: panel.texels,
                image: panel.image,
                gain: 1.0,
                core: if panel.sun { self.look.sun } else { 0.0 },
            })
            .collect()
    }

    /// **One view's sky**: through `view_projection` (the projection times
    /// the view's rotation), for the frame's eye at `eye_y`, the cloud
    /// sheet scrolled by `scroll` (in image repeats, the original's
    /// accumulator), over the mission's `fill`, meeting `fog` at the
    /// horizon.
    #[must_use]
    pub fn frame<'a>(
        &'a self,
        view_projection: Mat4,
        eye_y: f32,
        scroll: [f32; 2],
        fill: [u8; 3],
        fog: Option<[u8; 3]>,
        panels: &'a [SkyPanel],
    ) -> SkyFrame<'a> {
        let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        let sun = self.panels.iter().find(|p| p.sun).map(|p| {
            let centre = p.corners.iter().fold(Vec3::new(0.0, 0.0, 0.0), |s, c| {
                Vec3::new(
                    s.x + c.x / 4.0,
                    s.y + c.y / 4.0 - eye_y / 4.0,
                    s.z + c.z / 4.0,
                )
            });
            SkySun {
                direction: centre.normalised(),
                colour: unit(self.sun_colour),
                glow: self.look.glow,
                glow_degrees: self.look.glow_degrees,
                horizon_glow: self.look.horizon_glow,
            }
        });
        SkyFrame {
            assets: &self.assets,
            view_projection,
            fill: unit(fill),
            zenith: self.look.zenith,
            ring: self.ring.map(|[radius, top]| [radius, top, eye_y]),
            clouds: self.clouds.map(|(height, u, v)| SkyClouds {
                height: (height - eye_y).max(1.0),
                fade: CLOUD_FADE,
                u: [u[0], u[1], u[2] + scroll[0]],
                v: [v[0], v[1], v[2] + scroll[1]],
                light: self.look.cloud_light,
            }),
            panels,
            sun,
            fog: fog.map(|c| (unit(c), self.look.haze_degrees)),
            stars: self.look.stars,
            modern: None,
            band: None,
            space: None,
            bodies: None,
        }
    }

    /// **The twilight state the mission's record asks for** (ADR 0307),
    /// handed to the modern sky, which alone draws it; `false` where this
    /// flight's sky is another.
    pub fn set_twilight(&mut self, asked: Option<mercs_app::environment::TwilightSky>) -> bool {
        match self.modern.as_mut() {
            Some(plan) => {
                plan.set_twilight(asked);
                true
            }
            None => false,
        }
    }

    /// **The sky the river's water reflects** (item 11): the modern sky's
    /// zenith and horizon as this frame draws them, sRGB; `None` for any
    /// other sky.
    #[must_use]
    pub fn reflected(
        &self,
        client: &crate::Client,
        eye: Vec3,
        fog: Option<mercs_render::raster::Fog>,
    ) -> Option<[[f32; 3]; 2]> {
        let terms = self.modern.as_ref()?.terms(client, eye, fog);
        let encode = |c: f32| {
            let c = c.clamp(0.0, 1.0);
            if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        };
        Some([terms.zenith.map(encode), terms.horizon.map(encode)])
    }

    /// **What more of the sky the water's second look reflects** (ADR
    /// 0218): the modern sky's clouds (lit by its ambient and a share of
    /// its disc's light, the widest layer's cover), its sun or moon and its
    /// stars, as this frame draws them; `None` for any other sky.
    #[must_use]
    pub fn reflected_more(
        &self,
        client: &crate::Client,
        eye: Vec3,
        fog: Option<mercs_render::raster::Fog>,
    ) -> Option<mercs_render::device::WaterSky> {
        let terms = self.modern.as_ref()?.terms(client, eye, fog);
        let encode = |c: f32| {
            let c = c.clamp(0.0, 1.0);
            if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        };
        let lit = terms.sun.map_or([0.0; 3], |(_, colour, _)| colour);
        let share = if terms.moon { 0.5 } else { 0.35 };
        let cloud: [f32; 3] = std::array::from_fn(|i| encode(terms.ambient[i] + lit[i] * share));
        let cover = terms
            .layers
            .iter()
            .map(|layer| layer.cover * layer.opacity)
            .fold(0.0_f32, f32::max)
            .clamp(0.0, 1.0);
        Some(mercs_render::device::WaterSky {
            cloud,
            cover,
            disc: terms.sun.map(|(way, colour, _)| (way, colour.map(encode))),
            moon: terms.moon,
            stars: terms.stars.clamp(0.0, 1.0),
        })
    }

    /// Whether this is the modern sky (N13), which meets the fog itself.
    #[must_use]
    pub fn is_modern(&self) -> bool {
        self.modern.is_some()
    }

    /// A night arena's sky (E8, E8b), where this is one.
    #[must_use]
    pub fn night_sky(&self) -> Option<&arena::Night> {
        self.night.as_ref()
    }

    /// **Whether a pane's view sets the dome aside too** (E8b): under the
    /// 8-bit build's black, and under the night where what reads the sky
    /// reads it; the pane then shows the frame's fill.
    #[must_use]
    pub fn sets_dome_aside(&self) -> bool {
        self.night.is_some_and(|night| night.black || night.light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A plane fitted through three corners reproduces them**, and a
    /// fourth on the same plane.
    #[test]
    fn the_sheets_coordinates_are_its_corners() {
        let corners = [
            Vec3::new(1_427_328.0, 113_651.0, -1_424_556.0),
            Vec3::new(1_427_328.0, 113_651.0, 1_422_708.0),
            Vec3::new(-1_427_328.0, 113_651.0, 1_422_708.0),
            Vec3::new(-1_427_328.0, 113_651.0, -1_424_556.0),
        ];
        let u = [18.14, 18.14, 0.0, 0.0];
        let map = plane_map(&corners, [u[0], u[1], u[2]]).unwrap();
        for (corner, want) in corners.iter().zip(u) {
            let got = map[0] * corner.x + map[1] * corner.z + map[2];
            assert!((got - want).abs() < 1e-3, "{got} against {want}");
        }
    }

    /// **A point of a face is read through its corners' texels**: the
    /// corners give their own, the middle the mean.
    #[test]
    fn a_point_on_a_face_takes_its_texels() {
        let corners = [
            Vec3::new(0.0, 100.0, -10.0),
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::new(5.0, 0.0, -9.0),
            Vec3::new(5.0, 100.0, -9.0),
        ];
        let texels = [[0.5, 1.0], [0.5, 0.0], [1.0, 0.0], [1.0, 1.0]];
        assert_eq!(on_face(&corners, &texels, corners[0]), Some([0.5, 1.0]));
        let middle = Vec3::new(2.5, 50.0, -9.5);
        let uv = on_face(&corners, &texels, middle).unwrap();
        assert!((uv[0] - 0.75).abs() < 1e-5 && (uv[1] - 0.5).abs() < 1e-5);
        assert_eq!(on_face(&corners, &texels, Vec3::new(9.0, 50.0, -8.0)), None);
    }

    /// **The kept runs are the faces not replaced**, in order.
    #[test]
    fn the_kept_runs_leave_out_the_replaced_faces() {
        let sky = RemadeSky {
            assets: SkyAssets::default(),
            replaced: vec![true, true, false, true, false, false],
            ring: None,
            clouds: None,
            panels: Vec::new(),
            sun_colour: [255; 3],
            look: Look::default(),
            summary: String::new(),
            modern: None,
            bodies: None,
            night: None,
        };
        let draw = ResidentWorldDraw {
            morph: 0.0,
            faces: 10..16,
            rows: [[0.0; 4]; 3],
        };
        let kept: Vec<_> = sky
            .kept_draws(&[draw])
            .into_iter()
            .map(|d| d.faces)
            .collect();
        assert_eq!(kept, vec![12..13, 14..16]);
    }

    /// **The Solaris arenas keep their dome under the modern sky** (S9, the
    /// owner's Q8): the six `sol` scenes take the original's where the modern
    /// sky is chosen, unless the lever asks for it; every other scene, and
    /// every other choice, is kept.
    #[test]
    fn the_arenas_keep_the_original_dome() {
        for n in 1..=6 {
            let scene = format!("sol{n}scn1");
            assert!(is_arena(&scene), "{scene}");
            assert_eq!(
                for_scene(SkyStyle::Modern, &scene, false),
                SkyStyle::Original
            );
            assert_eq!(for_scene(SkyStyle::Modern, &scene, true), SkyStyle::Modern);
            assert_eq!(for_scene(SkyStyle::Remade, &scene, false), SkyStyle::Remade);
            assert_eq!(
                for_scene(SkyStyle::Original, &scene, true),
                SkyStyle::Original
            );
        }
        assert!(is_arena(" SOL5SCN1"));
        for scene in [
            "sig2scn1", "rog1scn1", "spa1scn1", "mis1scn1", "ran1scn1", "so", "",
        ] {
            assert!(!is_arena(scene), "{scene}");
            assert_eq!(for_scene(SkyStyle::Modern, scene, false), SkyStyle::Modern);
        }
    }
}
