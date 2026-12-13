//! **Two shallow materials blended on the ground** (task N12, the owner's
//! review of 2026-10-05: "something similar to source engine's
//! WorldVertexTransition system to smoothly blend two different materials
//! together on surfaces"). A pilot, off by default (`MERCS_MATERIAL_BLEND`),
//! an Enhanced departure with no counterpart in either original build: ADR
//! 0047's N12 section and the divergences list.
//!
//! - **Where it draws**: the paired shallow layer (G4b, [`crate::slope_materials`])
//!   of every draw whose pair's shallow material has a row in [`PAIRS`]: the
//!   floor or the relief ground and the terrain sheets that share the pair,
//!   original or remade. The pilot's one row is SIG's laterite, so it reaches
//!   the SIG maps (`sig2scn1` reviewed). The steep band, its triplanar rock
//!   and every other material are untouched; the second material only
//!   replaces part of the shallow layer the steep rock is then blended over.
//! - **How the weights are stored**: a world-space mask, [`SIDE`] texels
//!   square over [`DOMAIN`] (12.8 km, 25 m a texel) about the flight's
//!   start, one byte a texel (red), in a storage buffer the material group
//!   binds and the shader filters bilinearly. Not a vertex attribute: the
//!   floor, the relief ground's levels and a remade sheet's levels have
//!   unrelated vertices (17x17 tiles at four spacings, 216,000 triangles
//!   coarsening to a few thousand), so per-vertex weights would change with
//!   the level and part along every floor/sheet join, and the packages have
//!   no attribute to carry them. A world-space mask is the same for every
//!   surface at a point, so the blend crosses UV boundaries and levels
//!   unchanged. Not a texture: the ground's pipeline binds the material
//!   layout twice (groups 2 and 3), so its fragment stage sums 15 sampled
//!   textures at the launch base and 19 with the partner's two maps, past
//!   WebGPU's default 16 (wgpu 26 checks the largest group, so it draws
//!   here); a storage buffer adds none.
//! - **How the weights are made** ([`Driver`]): from recipe 3's landform
//!   weights (N16, `mercs_terrain::region`), from a procedural noise, or from
//!   an authored greyscale PNG (`MERCS_MATERIAL_BLEND_MASK`). The mask holds
//!   the smooth field; the shader takes it through the driver's band, pushed
//!   by the variation layer, then lets the two materials' heights lead the
//!   edge ([`EDGE_LEVER`]), so one weight drives albedo, normal and
//!   roughness together.
//! - **The larger-scale variation**: a two-octave integer-lattice value noise
//!   in the shader (47 m and 173 m), no texture, that brightens or darkens
//!   both layers and moves their roughness with it (darker reads damper,
//!   smoother), and pushes the blend weight so borders are not the mask's
//!   own curves; and the paired layer drawn a second time, turned 36.9° and
//!   at 19 m, in 90 m patches ([`TURN_LEVER`]), so its 16 m period no longer
//!   lines up into a grid. The second material repeats every 23 m against
//!   the shallow layer's 16 m, so the two periods do not line up either.
//!
//! Nothing here reaches the simulation, the relief or a recording.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::hardware::world_materials::{self, Blend, Map, Material};

/// `MERCS_MATERIAL_BLEND=off|landform|noise|mask`: off by default.
pub const LEVER: &str = "MERCS_MATERIAL_BLEND";
/// The authored mask for `mask`: a PNG whose red channel is the second
/// material's weight, its columns along world `+x` and its rows along `+z`,
/// stretched over the [`DOMAIN`].
pub const MASK_LEVER: &str = "MERCS_MATERIAL_BLEND_MASK";
/// Which landform takes the second material under `landform`:
/// `hills` (the default), `rolling` or `plains`.
pub const LANDFORM_LEVER: &str = "MERCS_MATERIAL_BLEND_LANDFORM";
/// How far the layers' heights lead the edge, 0 (the weight as it is) to 1
/// (crisp, height-led); 0.5 by default.
pub const EDGE_LEVER: &str = "MERCS_MATERIAL_BLEND_EDGE";
/// The variation layer's strength, 0 (none) to 1; 0.2 by default.
pub const VARIATION_LEVER: &str = "MERCS_MATERIAL_BLEND_VARIATION";
/// The second material's repeat in metres, 23 by default.
pub const REPEAT_LEVER: &str = "MERCS_MATERIAL_BLEND_REPEAT";
/// The second material by its recipe's name, in place of the pilot's
/// ([`PAIRS`]), for comparing candidates: any seamless recipe of the
/// interim set.
pub const PARTNER_LEVER: &str = "MERCS_MATERIAL_BLEND_PARTNER";
/// `on` (the default) or `off`: the paired layer drawn again, turned and at
/// 19 m, in patches, so its own 16 m period has no grid.
pub const TURN_LEVER: &str = "MERCS_MATERIAL_BLEND_TURN";

/// The mask's texels a side. The shader's `BLEND_SIDE`.
pub const SIDE: usize = world_materials::BLEND_SIDE;
/// The mask's side in world units (12.8 km). The shader's `BLEND_DOMAIN`.
pub const DOMAIN: f64 = world_materials::BLEND_DOMAIN;

/// **The pilot's pairs**: a paired shallow material, the second material
/// blended into it, and why. Art-direction candidates from the interim
/// texture set, not recovered geology; both maps are seamless (`"tiles":
/// true` in their recipes).
pub const PAIRS: &[(&str, &str, &str)] = &[(
    "SIG1GROU",
    "ROG1GRO3",
    "N12 pilot: SIG's red-orange laterite with a red-brown gravel of the same hue family",
)];

/// The second material's name for a pair whose shallow material is `base`:
/// [`PARTNER_LEVER`]'s where it names one, else the pilot's row.
#[must_use]
pub fn partner(base: &str) -> Option<(String, &'static str)> {
    partner_of(base, std::env::var(PARTNER_LEVER).ok().as_deref())
}

fn partner_of(base: &str, lever: Option<&str>) -> Option<(String, &'static str)> {
    let &(_, partner, note) = PAIRS.iter().find(|(b, _, _)| *b == base)?;
    match lever.map(str::trim).filter(|w| !w.is_empty()) {
        Some(name) => Some((
            name.to_ascii_uppercase(),
            "the partner MERCS_MATERIAL_BLEND_PARTNER names, a comparison",
        )),
        None => Some((partner.to_owned(), note)),
    }
}

/// A landform recipe 3 deals ([`mercs_app::relief_install::landform_weights`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landform {
    Plains,
    Rolling,
    Hills,
}

impl Landform {
    fn index(self) -> usize {
        match self {
            Self::Plains => 0,
            Self::Rolling => 1,
            Self::Hills => 2,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Plains => "plains",
            Self::Rolling => "rolling",
            Self::Hills => "hills",
        }
    }
}

/// What the mask is made from.
#[derive(Debug, Clone, PartialEq)]
pub enum Driver {
    /// Recipe 3's weight for one landform, under the scene's own seed,
    /// whatever ground detail is in force.
    Landform(Landform),
    /// A procedural noise: three octaves of value noise, 260 m, 110 m and
    /// 47 m, under a seed of the scene's name.
    Noise,
    /// An authored greyscale image.
    Mask(PathBuf),
}

impl Driver {
    /// The band the shader takes the mask's field through, `[from, to]`:
    /// the landform weight's middle half, the noise's middle sixth (patches
    /// of about half the ground), an authored weight as painted.
    fn band(&self) -> [f32; 2] {
        match self {
            Self::Landform(_) => [0.25, 0.75],
            Self::Noise => [0.42, 0.58],
            Self::Mask(_) => [0.0, 1.0],
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Landform(l) => format!("landform {} (recipe 3's regions)", l.name()),
            Self::Noise => "procedural noise".to_owned(),
            Self::Mask(path) => format!("authored mask {}", path.display()),
        }
    }
}

/// **The pilot's settings**, from its levers.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub driver: Driver,
    pub edge: f32,
    pub variation: f32,
    /// The second material's repeat in world units.
    pub repeat: f64,
    /// Whether the paired layer is drawn again turned ([`TURN_LEVER`]).
    pub turned: bool,
}

fn number(word: Option<&str>, default: f64, low: f64, high: f64) -> f64 {
    word.and_then(|w| w.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map_or(default, |v| v.clamp(low, high))
}

impl Settings {
    /// The settings the words ask for: `None` with the lever off or unset,
    /// an error for a word it does not know or `mask` with no image named.
    ///
    /// # Errors
    ///
    /// The reason, for the log.
    pub fn of(
        lever: Option<&str>,
        landform: Option<&str>,
        mask: Option<&str>,
        edge: Option<&str>,
        variation: Option<&str>,
        repeat: Option<&str>,
        turn: Option<&str>,
    ) -> Result<Option<Self>, String> {
        let word = lever.map(|w| w.trim().to_ascii_lowercase());
        let driver = match word.as_deref() {
            None | Some("" | "off" | "0" | "false") => return Ok(None),
            Some("landform" | "on" | "1") => Driver::Landform(
                match landform.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
                    None | Some("" | "hills") => Landform::Hills,
                    Some("rolling") => Landform::Rolling,
                    Some("plains") => Landform::Plains,
                    Some(other) => {
                        return Err(format!(
                            "{LANDFORM_LEVER}={other}: hills, rolling or plains"
                        ));
                    }
                },
            ),
            Some("noise") => Driver::Noise,
            Some("mask") => match mask.map(str::trim).filter(|m| !m.is_empty()) {
                Some(path) => Driver::Mask(PathBuf::from(path)),
                None => return Err(format!("{LEVER}=mask names no image ({MASK_LEVER})")),
            },
            Some(other) => {
                return Err(format!("{LEVER}={other}: off, landform, noise or mask"));
            }
        };
        Ok(Some(Self {
            driver,
            edge: number(edge, 0.5, 0.0, 1.0) as f32,
            variation: number(variation, 0.2, 0.0, 1.0) as f32,
            repeat: number(repeat, 23.0, 1.0, 256.0) * 100.0,
            turned: !turn.is_some_and(|w| {
                matches!(
                    w.trim().to_ascii_lowercase().as_str(),
                    "off" | "0" | "false"
                )
            }),
        }))
    }

    /// The settings the levers ask for, the reason printed when they are
    /// refused.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let var = |name: &str| std::env::var(name).ok();
        match Self::of(
            var(LEVER).as_deref(),
            var(LANDFORM_LEVER).as_deref(),
            var(MASK_LEVER).as_deref(),
            var(EDGE_LEVER).as_deref(),
            var(VARIATION_LEVER).as_deref(),
            var(REPEAT_LEVER).as_deref(),
            var(TURN_LEVER).as_deref(),
        ) {
            Ok(settings) => settings,
            Err(why) => {
                println!("material blend: off; {why}");
                None
            }
        }
    }

    /// **The material block's two blend vectors**: on, one over the second
    /// material's repeat, the driver's band; the edge, the variation's
    /// strength, its push on the weight, and the turned layer.
    #[must_use]
    pub fn terms(&self) -> [f32; 8] {
        let [from, to] = self.driver.band();
        [
            1.0,
            (1.0 / self.repeat) as f32,
            from,
            to,
            self.edge,
            self.variation,
            0.6 * self.variation,
            if self.turned { 1.0 } else { 0.0 },
        ]
    }
}

/// **The flight the blend is drawn for**: its scene, the mask's corner in
/// world units and the settings; and the mask once made.
struct Flight {
    scene: String,
    corner: [f64; 2],
    settings: Settings,
    mask: Option<Arc<Vec<u8>>>,
}

static FLIGHT: Mutex<Option<Flight>> = Mutex::new(None);

/// The mask's corner for a flight that starts at `at` (world `x`, `z`):
/// the [`DOMAIN`] centred on the start, held to whole 100 m.
#[must_use]
pub fn corner_about(at: [f64; 2]) -> [f64; 2] {
    at.map(|c| (c / 10_000.0).round() * 10_000.0 - DOMAIN / 2.0)
}

/// **A flight begins**: the blend is drawn for `scene`, its mask about
/// `at`, when the lever asks; nothing otherwise. Prints what it chose.
pub fn for_flight(scene: &str, at: [f64; 2]) {
    let settings = Settings::from_env();
    let flight = settings.map(|settings| {
        let corner = corner_about(at);
        println!(
            "material blend: on (N12, {LEVER}): {} drives a second shallow material ({}) over a {} m mask of {SIDE}x{SIDE} from ({:.0}, {:.0}); edge {}, variation {}, its repeat {} m, turned layer {}; steep band unchanged",
            settings.driver.describe(),
            PAIRS
                .iter()
                .map(|(base, partner, _)| format!("{base} + {partner}"))
                .collect::<Vec<_>>()
                .join(", "),
            DOMAIN / 100.0,
            corner[0],
            corner[1],
            settings.edge,
            settings.variation,
            settings.repeat / 100.0,
            if settings.turned { "on" } else { "off" },
        );
        Flight {
            scene: scene.to_ascii_lowercase(),
            corner,
            settings,
            mask: None,
        }
    });
    world_materials::set_blend_frame(flight.as_ref().map(|f| (f.corner, f.settings.repeat)));
    if let Ok(mut held) = FLIGHT.lock() {
        *held = flight;
    }
}

/// Whether this flight draws the blend.
#[must_use]
pub fn active() -> bool {
    FLIGHT.lock().is_ok_and(|held| held.is_some())
}

/// **The flight's mask**, made the first time it is asked for: `SIDE x
/// SIDE` RGBA texels, the weight in red. `None` with no flight drawing the
/// blend or an authored image that cannot be read (said on the log).
#[must_use]
pub fn mask() -> Option<(Arc<Vec<u8>>, [f32; 8])> {
    let (scene, corner, settings) = {
        let held = FLIGHT.lock().ok()?;
        let flight = held.as_ref()?;
        if let Some(mask) = &flight.mask {
            return Some((mask.clone(), flight.settings.terms()));
        }
        (flight.scene.clone(), flight.corner, flight.settings.clone())
    };
    let weights = match bake(&settings.driver, &scene, corner) {
        Ok(weights) => weights,
        Err(why) => {
            println!("material blend: no mask: {why}; the pair draws as before");
            return None;
        }
    };
    let over = weights.iter().filter(|&&w| w >= 0.5).count();
    let mean = weights.iter().map(|&w| f64::from(w)).sum::<f64>() / weights.len() as f64;
    println!(
        "material blend: mask made from {}: mean field {mean:.3}, {:.1}% of texels at or over one half",
        settings.driver.describe(),
        100.0 * over as f64 / weights.len() as f64
    );
    let rgba: Vec<u8> = weights
        .iter()
        .flat_map(|&w| [(w.clamp(0.0, 1.0) * 255.0).round() as u8, 0, 0, 255])
        .collect();
    let mask = Arc::new(rgba);
    let mut held = FLIGHT.lock().ok()?;
    let flight = held.as_mut()?;
    if flight.scene == scene && flight.corner == corner {
        flight.mask = Some(mask.clone());
    }
    Some((mask, settings.terms()))
}

/// The texel `(i, j)`'s centre in world units.
fn texel_centre(corner: [f64; 2], i: usize, j: usize) -> (f64, f64) {
    let step = DOMAIN / SIDE as f64;
    (
        corner[0] + (i as f64 + 0.5) * step,
        corner[1] + (j as f64 + 0.5) * step,
    )
}

/// **The mask's field**, row by row along `+z`, each row along `+x`.
fn bake(driver: &Driver, scene: &str, corner: [f64; 2]) -> Result<Vec<f32>, String> {
    let mut out = Vec::with_capacity(SIDE * SIDE);
    match driver {
        Driver::Landform(landform) => {
            for j in 0..SIDE {
                for i in 0..SIDE {
                    let (x, z) = texel_centre(corner, i, j);
                    let w = mercs_app::relief_install::landform_weights(scene, x, z);
                    out.push(w[landform.index()] as f32);
                }
            }
        }
        Driver::Noise => {
            let seed = seed_of(scene);
            for j in 0..SIDE {
                for i in 0..SIDE {
                    let (x, z) = texel_centre(corner, i, j);
                    out.push(patches(seed, x, z) as f32);
                }
            }
        }
        Driver::Mask(path) => {
            let image = image::open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .to_rgba8();
            let (w, h) = image.dimensions();
            if w == 0 || h == 0 {
                return Err(format!("{}: an empty image", path.display()));
            }
            for j in 0..SIDE {
                for i in 0..SIDE {
                    let u = (i as f64 + 0.5) / SIDE as f64 * f64::from(w) - 0.5;
                    let v = (j as f64 + 0.5) / SIDE as f64 * f64::from(h) - 0.5;
                    out.push(bilinear_red(&image, u, v));
                }
            }
        }
    }
    Ok(out)
}

/// The red channel at `(u, v)` texels, filtered, clamped at the edges.
fn bilinear_red(image: &image::RgbaImage, u: f64, v: f64) -> f32 {
    let (w, h) = image.dimensions();
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, i64::from(w) - 1) as u32;
        let y = y.clamp(0, i64::from(h) - 1) as u32;
        f64::from(image.get_pixel(x, y)[0]) / 255.0
    };
    let (fu, fv) = (u.floor(), v.floor());
    let (tu, tv) = (u - fu, v - fv);
    let (x, y) = (fu as i64, fv as i64);
    let top = at(x, y) * (1.0 - tu) + at(x + 1, y) * tu;
    let bottom = at(x, y + 1) * (1.0 - tu) + at(x + 1, y + 1) * tu;
    (top * (1.0 - tv) + bottom * tv) as f32
}

/// A seed from the scene's name: FNV-1a, the same on every machine.
fn seed_of(scene: &str) -> u64 {
    scene.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    }) ^ 0x4e31_3220_6d61_736b
}

/// A lattice point's value in `[0, 1)`: splitmix64 of the seed and the point.
fn lattice(seed: u64, octave: u64, x: i64, z: i64) -> f64 {
    let mut h = seed
        ^ octave.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (x as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ (z as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Value noise at `(x, z)` units on a lattice `wavelength` units apart,
/// smoothly interpolated.
fn value_noise(seed: u64, octave: u64, wavelength: f64, x: f64, z: f64) -> f64 {
    let (gx, gz) = (x / wavelength, z / wavelength);
    let (fx, fz) = (gx.floor(), gz.floor());
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (tx, tz) = (s(gx - fx), s(gz - fz));
    let (ix, iz) = (fx as i64, fz as i64);
    let a = lattice(seed, octave, ix, iz);
    let b = lattice(seed, octave, ix + 1, iz);
    let c = lattice(seed, octave, ix, iz + 1);
    let d = lattice(seed, octave, ix + 1, iz + 1);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * tz
}

/// **The procedural driver's field** in `[0, 1]`: 260 m, 110 m and 47 m of
/// value noise, weighted 0.55, 0.30 and 0.15.
fn patches(seed: u64, x: f64, z: f64) -> f64 {
    0.55 * value_noise(seed, 0, 26_000.0, x, z)
        + 0.30 * value_noise(seed, 1, 11_000.0, x, z)
        + 0.15 * value_noise(seed, 2, 4_700.0, x, z)
}

/// **The second material's surface map**: its normal's `x` and `y` in red
/// and green, its roughness in blue and its occlusion in alpha (the ground
/// has no metal), from its level-0 normal and ORM maps; its levels made.
/// `None` when either map is missing or not square and whole, or holds its
/// blocks in place of texels. **Where one recipe made both, so did it**
/// (P8): its blocks are keyed by that recipe's surface
/// (`compression::Slot::Surface`), a function of the two maps alone.
#[must_use]
pub fn surface_of(normal: &Map, orm: &Map) -> Option<Map> {
    use crate::hardware::compression::{Made, Slot};
    let made = match (normal.made(), orm.made()) {
        (
            Some(Made {
                recipe: n,
                slot: Slot::Normal,
            }),
            Some(Made {
                recipe: o,
                slot: Slot::Orm,
            }),
        ) if n == o => Some(Made {
            recipe: n,
            slot: Slot::Surface,
        }),
        _ => None,
    };
    let (w, h) = (normal.width, normal.height);
    let texels = (w as usize) * (h as usize);
    if w == 0 || (orm.width, orm.height) != (w, h) {
        return None;
    }
    let (normal, orm) = (normal.rgba.get(..texels * 4)?, orm.rgba.get(..texels * 4)?);
    let rgba = normal
        .chunks_exact(4)
        .zip(orm.chunks_exact(4))
        .flat_map(|(n, o)| [n[0], n[1], o[1], o[0]])
        .collect();
    let map = Map {
        width: w,
        height: h,
        rgba,
        levels: 1,
        recipe: None,
    };
    Some(
        match made {
            Some(made) => map.made_by(made),
            None => map,
        }
        .chain(false, false),
    )
}

/// **The blend a pair's material carries**: the second material's albedo
/// and surface maps, the flight's mask and the block's terms. `None` when
/// the second material has no whole maps or the flight no mask.
#[must_use]
pub fn blend_of(partner: &Material) -> Option<Blend> {
    let albedo = partner.albedo.clone()?;
    let surface = surface_of(partner.normal.as_ref()?, partner.orm.as_ref()?)?;
    let (mask, terms) = mask()?;
    Some(Blend {
        albedo,
        surface,
        mask,
        terms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(lever: &str) -> Result<Option<Settings>, String> {
        Settings::of(Some(lever), None, None, None, None, None, None)
    }

    /// Off unless asked; each driver by its word; a word it does not know,
    /// or `mask` with no image, is refused with its reason.
    #[test]
    fn the_lever_is_off_unless_asked() {
        assert_eq!(
            Settings::of(None, None, None, None, None, None, None),
            Ok(None)
        );
        for off in ["off", " 0 ", "FALSE", ""] {
            assert_eq!(settings(off), Ok(None), "{off:?}");
        }
        let on = settings("landform").unwrap().unwrap();
        assert_eq!(on.driver, Driver::Landform(Landform::Hills));
        assert_eq!((on.edge, on.variation, on.repeat), (0.5, 0.2, 2_300.0));
        assert!(on.turned);
        assert_eq!(on.terms()[7], 1.0);
        assert_eq!(settings("noise").unwrap().unwrap().driver, Driver::Noise);
        assert!(settings("mask").is_err());
        assert!(settings("bricks").is_err());
        let plains = Settings::of(
            Some("landform"),
            Some("Plains"),
            None,
            Some("2"),
            Some("-1"),
            Some("40"),
            Some("OFF"),
        )
        .unwrap()
        .unwrap();
        assert!(!plains.turned);
        assert_eq!(plains.terms()[7], 0.0);
        assert_eq!(plains.driver, Driver::Landform(Landform::Plains));
        assert_eq!(
            (plains.edge, plains.variation, plains.repeat),
            (1.0, 0.0, 4_000.0)
        );
        let terms = plains.terms();
        assert_eq!(terms[0], 1.0);
        assert!((terms[1] - 1.0 / 4_000.0).abs() < 1e-9);
        assert_eq!(terms[2..4], [0.25, 0.75]);
    }

    /// The shader's constants are these: the mask's side and domain, and
    /// the material block's two blend vectors after the slope's; the relief
    /// ground's shader reads a sixth, its own steep band (T5), and M8's
    /// seventh and eighth, its variety; the world's declares all eight
    /// since M9 (the variety on a remade sheet's draw).
    #[test]
    fn the_shader_reads_these_constants() {
        let slope = include_str!("../hardware/slope_materials.wgsl");
        assert!(slope.contains(&format!("const BLEND_SIDE: u32 = {SIDE}u;")));
        assert!(slope.contains(&format!("const BLEND_DOMAIN: f32 = {DOMAIN:.1};")));
        let blocks: [&[&str]; 2] = [
            &[
                "flags",
                "glow",
                "slope",
                "blend",
                "blend_terms",
                "relief",
                "variety",
                "variety_terms",
            ],
            &[
                "flags",
                "glow",
                "slope",
                "blend",
                "blend_terms",
                "relief",
                "variety",
                "variety_terms",
            ],
        ];
        for (shader, block) in [
            include_str!("../hardware/world.wgsl"),
            include_str!("../hardware/terrain_ground.wgsl"),
        ]
        .into_iter()
        .zip(blocks)
        {
            let material = shader.split("struct Material {").nth(1).unwrap();
            let material = material.split("\n}").next().unwrap();
            let fields: Vec<_> = material
                .lines()
                .filter_map(|l| l.trim().split(':').next().filter(|_| l.contains(": vec4")))
                .collect();
            assert_eq!(fields, block, "{material}");
            let frame = shader.split("struct Frame {").nth(1).unwrap();
            let frame = frame.split("\n}").next().unwrap();
            let mut last: Vec<_> = frame.lines().filter(|l| l.contains(": vec4")).collect();
            // The mist's layer of fog (ADR 0207) is the world's last row.
            if last.last().is_some_and(|l| l.contains("fog_layer:")) {
                last.pop();
            }
            // On the ground the plants' bake's three (ADR 0206 section 7)
            // follow the craters' bake's.
            for plants in ["plant_near:", "plant_keep:", "plant_shade:"] {
                if last.last().is_some_and(|l| l.contains(plants)) {
                    last.pop();
                }
            }
            // The world's building holes' vec4 and the craters' (ADR 0125)
            // follow the blend's origin.
            if last.last().is_some_and(|l| l.contains("holes:")) {
                last.pop();
            }
            // And on the ground the craters' bake's (ADR 0125's "Cost").
            if last.last().is_some_and(|l| l.contains("crater_bake:")) {
                last.pop();
            }
            if last.last().is_some_and(|l| l.contains("craters:")) {
                last.pop();
            }
            assert!(last[last.len() - 2].contains("slope_origin"), "{frame}");
            assert!(last[last.len() - 1].contains("blend_origin"), "{frame}");
        }
    }

    /// **The frame's term is reduced in `f64`**: far from the origin the eye's
    /// place on the mask and the repeat's phase are exact to well under a
    /// millimetre, and the phase wraps where the repeat does.
    #[test]
    fn the_frame_term_is_exact_far_from_the_origin() {
        use mercs_render::math::Vec3;
        let corner = corner_about([3_000_017.0, -2_000_043.0]);
        assert_eq!(corner, [3_000_000.0 - 640_000.0, -2_000_000.0 - 640_000.0]);
        let eye = Vec3::new(3_123_456.0, 50.0, -1_987_654.0);
        let o = world_materials::blend_phase(corner, 2_300.0, eye);
        let back_x = f64::from(o[0]) * DOMAIN + corner[0];
        assert!((back_x - f64::from(eye.x)).abs() < 0.1, "{back_x}");
        let phase = f64::from(eye.x).rem_euclid(2_300.0) / 2_300.0;
        assert!((f64::from(o[2]) - phase).abs() < 1e-6);
        let before = world_materials::blend_phase(corner, 2_300.0, Vec3::new(2_299.9, 0.0, 0.0));
        let after = world_materials::blend_phase(corner, 2_300.0, Vec3::new(2_300.1, 0.0, 0.0));
        assert!(before[2] > 0.99 && after[2] < 0.01);
    }

    /// The procedural field stays in `[0, 1]`, is smooth at the mask's
    /// texel, is the same for a scene in either case, and differs by scene.
    #[test]
    fn the_noise_is_bounded_smooth_and_seeded() {
        let a = seed_of("sig2scn1");
        assert_ne!(a, seed_of("sig2scn2"));
        let step = DOMAIN / SIDE as f64;
        let mut largest = 0.0_f64;
        let (mut low, mut high) = (1.0_f64, 0.0_f64);
        for i in 0..400 {
            let x = -640_000.0 + f64::from(i) * 3_201.0;
            let z = 120_000.0 - f64::from(i) * 1_777.0;
            let v = patches(a, x, z);
            assert!((0.0..=1.0).contains(&v), "{v}");
            low = low.min(v);
            high = high.max(v);
            largest = largest.max((patches(a, x + step, z) - v).abs());
        }
        assert!(high - low > 0.3, "{low}..{high}");
        assert!(largest < 0.2, "a texel apart: {largest}");
    }

    /// A landform's mask is recipe 3's weight at each texel's centre.
    #[test]
    fn a_landform_mask_is_recipe_3_s_weight() {
        let corner = corner_about([0.0, 0.0]);
        let mask = bake(&Driver::Landform(Landform::Hills), "sig2scn1", corner).unwrap();
        assert_eq!(mask.len(), SIDE * SIDE);
        for (i, j) in [(0, 0), (17, 300), (511, 511), (256, 3)] {
            let (x, z) = texel_centre(corner, i, j);
            let w = mercs_app::relief_install::landform_weights("sig2scn1", x, z);
            assert_eq!(mask[j * SIDE + i], w[2] as f32);
        }
        let hills = mask.iter().filter(|&&w| w > 0.5).count() as f64 / mask.len() as f64;
        assert!((0.1..0.6).contains(&hills), "{hills}");
    }

    /// An authored image is read by its red channel, stretched over the
    /// domain: columns along `+x`, rows along `+z`.
    #[test]
    fn an_authored_mask_is_read_by_its_red() {
        let dir = std::env::temp_dir().join(format!("mercs-n12-mask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mask.png");
        let image = image::RgbaImage::from_fn(4, 2, |x, y| {
            image::Rgba([
                if x >= 2 { 255 } else { 0 },
                0,
                0,
                if y == 0 { 255 } else { 7 },
            ])
        });
        image.save(&path).unwrap();
        let mask = bake(&Driver::Mask(path.clone()), "any", [0.0, 0.0]).unwrap();
        assert_eq!(mask[0], 0.0, "the left edge");
        assert_eq!(mask[SIDE - 1], 1.0, "the right edge");
        assert_eq!(mask[(SIDE - 1) * SIDE], 0.0, "rows run along +z");
        let middle = mask[SIDE / 2];
        assert!(middle > 0.3 && middle < 0.7, "{middle}");
        std::fs::remove_dir_all(&dir).ok();
        assert!(bake(&Driver::Mask(dir.join("none.png")), "any", [0.0, 0.0]).is_err());
    }

    /// The surface map packs the normal's `x`, `y`, the roughness and the
    /// occlusion, with its levels.
    #[test]
    fn the_surface_map_packs_normal_roughness_and_occlusion() {
        let normal = Map::square(2, [[10, 20, 250, 255]; 4].concat()).chain(false, false);
        let orm = Map::square(2, [[200, 90, 0, 255]; 4].concat()).chain(false, false);
        let surface = surface_of(&normal, &orm).unwrap();
        assert_eq!(surface.levels, 2);
        assert_eq!(&surface.rgba[..4], &[10, 20, 90, 200]);
        let odd = Map::square(4, vec![0; 64]);
        assert!(surface_of(&normal, &odd).is_none());
    }

    /// Only the pilot's pair has a partner, and both exist in the interim
    /// set, tile, and differ.
    #[test]
    fn the_pilot_s_pair_is_known_and_seamless() {
        let recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        let find = |name: &str| {
            recipes
                .values()
                .find(|r| r.names.iter().any(|n| n == name))
                .cloned()
                .unwrap()
        };
        for (base, partner, note) in PAIRS {
            let (b, p) = (find(base), find(partner));
            assert_ne!(b.key, p.key);
            assert!(b.tiles && p.tiles, "{base} {partner}");
            assert!(!note.is_empty());
            assert!(
                crate::slope_materials::CHOICES
                    .iter()
                    .any(|(_, shallow, _, _)| shallow == base),
                "{base} is a pair's shallow material"
            );
        }
        assert_eq!(
            partner_of("SIG1GROU", None).map(|p| p.0).as_deref(),
            Some("ROG1GRO3")
        );
        assert_eq!(
            partner_of("SIG1GROU", Some(" med1gro1 "))
                .map(|p| p.0)
                .as_deref(),
            Some("MED1GRO1")
        );
        assert_eq!(partner_of("LUT3GRO1", Some("MED1GRO1")), None);
    }
}
