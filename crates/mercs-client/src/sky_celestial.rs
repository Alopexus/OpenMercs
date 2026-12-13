//! **The space missions' planets, nebulae and sun remade, under Enhanced**
//! (wave 5, S11; the owner's Q17 of stage 7: "I think we should probably also
//! redo the various other celestial textures that are present for those
//! missions as part of the enhancement suite as the current textures for the
//! distant planetary bodies and nebulas are looking quite dated. Keep them for
//! classic, replace them for enhanced."; ADR 0074, a placeholder).
//!
//! **What is replaced**: the faces of a space mission's dome (Titanium's
//! `skydom1`, `TL1STARD`: seven panels on spa1, six on spa2; spa3 has no
//! dome, and the 8-bit build draws none) whose image has a committed recipe
//! ([`mercs_texgen::celestial`], keyed by the image's pixel key). Each is made
//! again over its face's own square at [`celestial::SIZE`] texels and drawn by
//! the device at infinity after the stars (`hardware::sky::bodies`), where
//! the face stood, in the original's order; the face is then left out of the
//! dome the world draws. A face with no recipe is drawn as the original's.
//!
//! **Lit by the dome's own sun**: the face whose recipe is a sun (`MCC1SUN`)
//! gives the light's direction; each planet and moon is lit from it in its
//! image's axes at its face, so the sky's bodies show the phases its star
//! gives them. `MERCS_SPACE_BODIES_SUN=eye` lights them from the eye, as the
//! original painted them (for review).
//!
//! **Which flights**: a space mission ([`super::space`]) whose sky is
//! Enhanced's (the modern sky chosen, which a space dome cannot take, so it
//! drew the original's dome before), under the linear filter. Classic keeps
//! the archive's images: its look sets the remade skies aside
//! (`RemadeSky::requested_for`), and the device declines the bodies under
//! Classic's look and the nearest fetch, whereupon the original's faces are
//! drawn. `MERCS_SPACE_BODIES=archive` draws the archive's images under
//! Enhanced (the control). The software rasteriser draws the original's.
//!
//! Drawing only: nothing here reaches the simulation, a save or a recording.
use super::{RemadeSky, normalised, originals, sky_image};
use mercs_app::world::MissionWorld;
use mercs_render::device::{SkyAssets, SkyFrame, SkyPanel, SpaceBodies};
use mercs_render::math::{Mat4, Vec3};
use mercs_texgen::celestial::{self, CelestialRecipe, Face};
use mercs_texgen::sky::{Image, Look};

/// `MERCS_SPACE_BODIES=remade|archive`: the space missions' celestial
/// images under Enhanced; `archive` draws the archive's (the control).
pub const LEVER: &str = "MERCS_SPACE_BODIES";

/// `MERCS_SPACE_BODIES_SUN=sun|eye`: what lights the remade planets and
/// moons; `eye` lights them from the eye, as the original painted them.
pub const SUN_LEVER: &str = "MERCS_SPACE_BODIES_SUN";

/// Whether a [`LEVER`] word asks for the remade images (anything but
/// `archive`, `original`, `classic` or `off`).
#[must_use]
pub fn remade_by(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("archive" | "original" | "classic" | "off")
    )
}

/// Whether a [`SUN_LEVER`] word lights the bodies from the sun (anything but
/// `eye`, `painted` or `off`).
#[must_use]
pub fn sun_lit_by(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("eye" | "painted" | "off")
    )
}

/// `MERCS_SPACE_BODIES_ROUND=moons|all|painted` (P12; the owner's Q16 of
/// stage 9, the moons' shape: "Round."): which remade bodies are drawn
/// round on the sky from where the player stands. `all`, the default since
/// the owner's answer to P12 ("yes round the planets too"), every planet
/// and moon; `moons` the ones their recipes mark (`SPA1OBJ4`'s four moons
/// and `SPA1OBJ3`'s moon), P12's first default; `painted` none (S11's
/// outlines, as fitted to the original's image).
pub const ROUND_LEVER: &str = "MERCS_SPACE_BODIES_ROUND";

/// Which bodies are drawn round on the sky.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Round {
    /// The recipes' own (the moons).
    Moons,
    /// Every body.
    All,
    /// None: S11's painted outlines.
    Painted,
}

/// A [`ROUND_LEVER`] word: `moons`, `painted` (or `off`, `none`, `s11`);
/// anything else, or nothing, [`Round::All`].
#[must_use]
pub fn round_by(word: Option<&str>) -> Round {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("moons" | "moon") => Round::Moons,
        Some("painted" | "off" | "none" | "s11") => Round::Painted,
        _ => Round::All,
    }
}

/// The player's height when the flight's sky is built, by which a body's
/// roundness on the sky is measured (the dome is re-centred on the camera
/// across, with its height held, so the eye stands this far above its
/// centre). `f32::NAN` bits: unset.
static EYE_HEIGHT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x7FC0_0000);

/// **Where the player stands**, in the world's height, before the flight's
/// sky is built (`RemadeSky::requested_for`): the eye a body drawn round is
/// round to.
pub fn set_eye_height(y: f32) {
    EYE_HEIGHT.store(y.to_bits(), std::sync::atomic::Ordering::SeqCst);
}

fn eye_height() -> Option<f32> {
    Some(f32::from_bits(
        EYE_HEIGHT.load(std::sync::atomic::Ordering::SeqCst),
    ))
    .filter(|y| y.is_finite())
}

/// A face's corners about the dome's centre, its centre, and the image's
/// axes there in the world: `x` along the image's columns, `y` down its
/// rows, `z` back toward the eye; orthonormal.
fn image_axes(
    corners: &[Vec3; 4],
    texels: &[[f32; 2]; 4],
    width: f32,
    height: f32,
) -> [[f64; 3]; 3] {
    let v = |p: Vec3| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
    let (c0, c1, c3) = (v(corners[0]), v(corners[1]), v(corners[3]));
    let e1 = [c1[0] - c0[0], c1[1] - c0[1], c1[2] - c0[2]];
    let e3 = [c3[0] - c0[0], c3[1] - c0[1], c3[2] - c0[2]];
    let t = texels.map(|t| [f64::from(t[0]), f64::from(t[1])]);
    let (w, h) = (f64::from(width), f64::from(height));
    // d(px, py)/d(s, t) at the face's centre.
    let ds = [
        ((t[1][0] - t[0][0]) + (t[2][0] - t[3][0])) / 2.0 * w,
        ((t[1][1] - t[0][1]) + (t[2][1] - t[3][1])) / 2.0 * h,
    ];
    let dt = [
        ((t[3][0] - t[0][0]) + (t[2][0] - t[1][0])) / 2.0 * w,
        ((t[3][1] - t[0][1]) + (t[2][1] - t[1][1])) / 2.0 * h,
    ];
    let det = ds[0] * dt[1] - dt[0] * ds[1];
    let det = if det.abs() < 1e-12 { 1e-12 } else { det };
    // d(s, t)/d(px, py): the inverse.
    let (s_x, s_y, t_x, t_y) = (dt[1] / det, -dt[0] / det, -ds[1] / det, ds[0] / det);
    let along = |a: f64, b: f64| {
        [
            e1[0] * a + e3[0] * b,
            e1[1] * a + e3[1] * b,
            e1[2] * a + e3[2] * b,
        ]
    };
    let x = along(s_x, t_x);
    let y = along(s_y, t_y);
    let centre = [
        c0[0] + 0.5 * e1[0] + 0.5 * e3[0],
        c0[1] + 0.5 * e1[1] + 0.5 * e3[1],
        c0[2] + 0.5 * e1[2] + 0.5 * e3[2],
    ];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f64; 3]| {
        let l = dot(a, a).sqrt().max(1e-12);
        [a[0] / l, a[1] / l, a[2] / l]
    };
    let less =
        |a: [f64; 3], b: [f64; 3], k: f64| [a[0] - b[0] * k, a[1] - b[1] * k, a[2] - b[2] * k];
    let z = unit([-centre[0], -centre[1], -centre[2]]);
    let x = unit(less(x, z, dot(x, z)));
    let y = unit(less(less(y, z, dot(y, z)), x, dot(y, x)));
    [x, y, z]
}

/// The sun's direction in a face's image axes.
fn light_at(axes: &[[f64; 3]; 3], sun: [f64; 3]) -> [f32; 3] {
    let dot = |a: [f64; 3]| a[0] * sun[0] + a[1] * sun[1] + a[2] * sun[2];
    [
        dot(axes[0]) as f32,
        dot(axes[1]) as f32,
        dot(axes[2]) as f32,
    ]
}

/// **The remade bodies for a space mission's dome**, `None` (the original's
/// dome) where the lever asks for the archive's or nothing has a recipe;
/// said in the log.
#[must_use]
pub fn build(world: &MissionWorld, revision: u64) -> Option<RemadeSky> {
    let word = std::env::var(LEVER).ok();
    if !remade_by(word.as_deref()) {
        println!(
            "sky: space bodies: the archive's ({LEVER}={}); the original's dome is drawn",
            word.unwrap_or_default()
        );
        return None;
    }
    let faces = &world.backdrop_faces;
    if faces.is_empty() {
        println!("sky: space bodies: this mission has no dome; nothing to remake");
        return None;
    }
    let started = std::time::Instant::now();
    let origin = world.backdrop_origin;
    let originals = originals(world);
    struct Candidate {
        index: usize,
        corners: [Vec3; 4],
        texels: [[f32; 2]; 4],
        recipe: CelestialRecipe,
        original: Image,
    }
    let mut candidates = Vec::new();
    let mut kept = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        let Some(image) = face.image else {
            continue;
        };
        let Some(Some(original)) = originals.get(image) else {
            continue;
        };
        if face.corners < 4 {
            continue;
        }
        let recipe = original.key.as_deref().and_then(celestial::recipe_for);
        let Some(recipe) = recipe else {
            kept.push(original.key.clone().unwrap_or_default());
            continue;
        };
        if candidates.len() >= crate::hardware::sky::bodies::BODIES {
            kept.push(recipe.name.clone());
            continue;
        }
        let about = super::about(face, origin);
        let texels = normalised(face, &world.images[image]);
        candidates.push(Candidate {
            index,
            corners: [about[0], about[1], about[2], about[3]],
            texels: [texels[0], texels[1], texels[2], texels[3]],
            recipe,
            original: super::to_image(original),
        });
    }
    if candidates.is_empty() {
        println!("sky: space bodies: no face of this dome has a recipe; the original's is drawn");
        return None;
    }
    let sun_lit = sun_lit_by(std::env::var(SUN_LEVER).ok().as_deref());
    let sun = candidates.iter().find(|c| c.recipe.sun.is_some()).map(|c| {
        let centre = c.corners.iter().fold([0.0f64; 3], |s, p| {
            [
                s[0] + f64::from(p.x) / 4.0,
                s[1] + f64::from(p.y) / 4.0,
                s[2] + f64::from(p.z) / 4.0,
            ]
        });
        let l = (centre[0] * centre[0] + centre[1] * centre[1] + centre[2] * centre[2])
            .sqrt()
            .max(1e-9);
        [centre[0] / l, centre[1] / l, centre[2] / l]
    });
    let cache = mercs_texgen::cache::default_root();
    let (mut made, mut read) = (0usize, 0usize);
    let mut replaced = vec![false; faces.len()];
    let mut images = Vec::new();
    let mut panels = Vec::new();
    let mut names = Vec::new();
    let round = round_by(std::env::var(ROUND_LEVER).ok().as_deref());
    let eye = eye_height();
    let mut rounded = 0usize;
    for candidate in &candidates {
        let (width, height) = (
            candidate.original.width as f32,
            candidate.original.height as f32,
        );
        let light = match sun {
            Some(sun) if sun_lit && candidate.recipe.sun.is_none() => light_at(
                &image_axes(&candidate.corners, &candidate.texels, width, height),
                sun,
            ),
            _ => [0.0, 0.0, 1.0],
        };
        // **Round on the sky** (P12): the bodies the lever names, measured
        // from where the player stands; with no height known, as painted.
        let mut recipe = candidate.recipe.clone();
        for body in &mut recipe.bodies {
            body.round = match round {
                Round::Moons => body.round,
                Round::All => true,
                Round::Painted => false,
            } && eye.is_some();
            rounded += usize::from(body.round);
        }
        let face = Face {
            texels: candidate.texels,
            light,
            // About the eye as the frame lays them (`about`).
            corners: eye.map(|y| candidate.corners.map(|c| [c.x, c.y - y, c.z])),
        };
        let digest = celestial::digest(&recipe, &face, celestial::SIZE, &candidate.original);
        let (image, from_cache) = mercs_texgen::sky::cached(cache.as_deref(), &digest, || {
            celestial::made(&recipe, &candidate.original, &face, celestial::SIZE)
        });
        if from_cache {
            read += 1;
        } else {
            made += 1;
        }
        replaced[candidate.index] = true;
        panels.push(super::Panel {
            corners: candidate.corners,
            texels: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            image: images.len() as u32,
            sun: candidate.recipe.sun.is_some(),
        });
        images.push(sky_image(image));
        names.push(candidate.recipe.name.clone());
    }
    let summary = format!(
        "sky: space bodies remade (Enhanced): {} of the dome's {} faces ({}) made again at {} \
         texels and drawn by the device after the stars, {}; {} kept as the original's{}; \
         {made} made, {read} from the cache in {:.2} s ({LEVER}=archive draws the archive's); \
         {rounded} bodies drawn round on the sky {} ({ROUND_LEVER}={round:?})",
        panels.len(),
        faces.len(),
        names.join(", "),
        celestial::SIZE,
        match (sun, sun_lit) {
            (Some(s), true) => format!(
                "lit by the dome's sun at azimuth {:.1}, elevation {:.1}",
                s[0].atan2(s[2]).to_degrees(),
                s[1].clamp(-1.0, 1.0).asin().to_degrees()
            ),
            (Some(_), false) => format!("lit from the eye ({SUN_LEVER})"),
            (None, _) => "lit from the eye (the dome has no sun)".to_owned(),
        },
        kept.len(),
        if kept.is_empty() {
            String::new()
        } else {
            format!(" ({})", kept.join(", "))
        },
        started.elapsed().as_secs_f64(),
        eye.map_or_else(
            || "(no player height given: as painted)".to_owned(),
            |y| format!("from the player's height {y:.0}")
        ),
    );
    Some(RemadeSky {
        assets: SkyAssets {
            revision,
            ring: None,
            clouds: None,
            panels: images,
            distant: None,
            spires: None,
        },
        replaced,
        ring: None,
        clouds: None,
        panels,
        sun_colour: [255; 3],
        look: Look::default(),
        summary,
        modern: None,
        bodies: Some(SpaceBodies { light: 1.0 }),
        night: None,
    })
}

/// The bodies about an eye `eye_y` over the dome's base: each face's corners,
/// its image, its light whole and no added core.
#[must_use]
pub fn about(sky: &RemadeSky, eye_y: f32) -> Vec<SkyPanel> {
    sky.panels
        .iter()
        .map(|panel| SkyPanel {
            corners: panel.corners.map(|c| Vec3::new(c.x, c.y - eye_y, c.z)),
            texels: panel.texels,
            image: panel.image,
            gain: 1.0,
            core: 0.0,
        })
        .collect()
}

/// **One view's bodies**: through `view_projection` (the projection times the
/// view's rotation).
#[must_use]
pub fn frame<'a>(
    sky: &'a RemadeSky,
    view_projection: Mat4,
    panels: &'a [SkyPanel],
) -> Option<SkyFrame<'a>> {
    let bodies = sky.bodies?;
    Some(SkyFrame {
        assets: &sky.assets,
        view_projection,
        fill: [0.0; 3],
        zenith: 1.0,
        ring: None,
        clouds: None,
        panels,
        sun: None,
        fog: None,
        stars: 0.0,
        modern: None,
        band: None,
        space: None,
        bodies: Some(bodies),
    })
}

/// Said once a process, the first time the device draws the bodies.
pub fn said_drawn() {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!("sky: space bodies: the device draws the remade bodies");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The levers**: remade by default and by any other word; the archive's
    /// by name. Sun-lit by default; from the eye by name.
    #[test]
    fn the_levers_choose_the_bodies() {
        assert!(remade_by(None));
        assert!(remade_by(Some("remade")));
        assert!(remade_by(Some("")));
        for word in ["archive", "Original", " classic ", "off"] {
            assert!(!remade_by(Some(word)), "{word}");
        }
        assert!(sun_lit_by(None));
        assert!(sun_lit_by(Some("sun")));
        assert!(!sun_lit_by(Some("eye")));
        assert!(!sun_lit_by(Some("painted")));
        assert_eq!(round_by(None), Round::All);
        assert_eq!(round_by(Some("moons")), Round::Moons);
        assert_eq!(round_by(Some(" All ")), Round::All);
        assert_eq!(round_by(Some("painted")), Round::Painted);
        assert_eq!(round_by(Some("typo")), Round::All);
    }

    /// **The committed moons are drawn round, the planets as painted**
    /// (P12): `SPA1OBJ4`'s four moons and `SPA1OBJ3`'s moon carry `round`;
    /// no other body does.
    #[test]
    fn the_moons_are_marked_round() {
        let mut round = Vec::new();
        for recipe in celestial::recipes() {
            for body in &recipe.bodies {
                if body.round {
                    round.push(format!("{} {}", recipe.name, body.name));
                }
            }
        }
        assert_eq!(
            round,
            [
                "SPA1OBJ3 its moon",
                "SPA1OBJ4 the top moon",
                "SPA1OBJ4 the left moon",
                "SPA1OBJ4 the right moon",
                "SPA1OBJ4 the bottom moon"
            ]
        );
    }

    /// **The image's axes on a face**: a face straight ahead (-z) whose
    /// image runs left to right along its first edge and down its last has
    /// `x` to the right, `y` down and `z` back toward the eye; a sun to the
    /// right lights it from `+x`; a mirrored face's `x` turns.
    #[test]
    fn a_faces_image_axes_follow_its_texels() {
        let corners = [
            Vec3::new(-1.0, 1.0, -10.0),
            Vec3::new(1.0, 1.0, -10.0),
            Vec3::new(1.0, -1.0, -10.0),
            Vec3::new(-1.0, -1.0, -10.0),
        ];
        let texels = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let axes = image_axes(&corners, &texels, 128.0, 128.0);
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
        assert!(near(axes[0], [1.0, 0.0, 0.0]), "{:?}", axes[0]);
        assert!(near(axes[1], [0.0, -1.0, 0.0]), "{:?}", axes[1]);
        assert!(near(axes[2], [0.0, 0.0, 1.0]), "{:?}", axes[2]);
        let light = light_at(&axes, [1.0, 0.0, 0.0]);
        assert!((light[0] - 1.0).abs() < 1e-6 && light[1].abs() < 1e-6);
        let mirrored = [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
        let axes = image_axes(&corners, &mirrored, 128.0, 128.0);
        assert!(near(axes[0], [-1.0, 0.0, 0.0]), "{:?}", axes[0]);
    }
}
