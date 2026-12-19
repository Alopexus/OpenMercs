//! **The remade Mech in the software preview** (ADR 0274; lane wr13-ia3).
//!
//! The owner, checklist 10, E8: "Can we display the remade mechs in that
//! preview window if they are available also (when enhanced mode is
//! selected, specifically)?" The preview he meant is Instant Action's,
//! which stands on the title with no room behind it, so it is the software
//! preview (`bay_detail::draw_model`'s CPU arm), and that drew the archive's
//! Mech alone. The Hangar's room draws the remade Mech already, on the GPU.
//!
//! **Which Mechs**: [`crate::hangar::MechPreview`]'s own test, the
//! mission's (`crate::remake::enabled`, the career's or the page's preset
//! under `MERCS_MECHS`, then a package for the chassis that
//! `crate::remake::dressed` reads), dressed for the market as the Hangar
//! dresses a Mech nobody owns. Variants share a chassis and so its package.
//!
//! **Off the frame**: a package is some 30 MB of maps against the archive's
//! few hundred faces, so the frame that first shows a chassis starts a
//! thread and goes on drawing the archive's Mech; the remade one takes its
//! place on the first frame after it is ready. The last [`KEPT`] are kept.
//!
//! **Drawn** as the archive's Mech is drawn in the same preview, through
//! the same stage, lights and turn (`super::render_scene`): its albedo,
//! dressed and brought down to [`ALBEDO_SIDE`], on each triangle lit flat;
//! its glass the software preview's dark glass in the coating's tint. Not
//! the room's materials (normal, roughness, metal and a reflection probe),
//! which the software device does not have. Framed by its own drawn bounds:
//! feet on the floor, the whole Mech in view through a turn.

use super::{
    Hall, Hangar, MechPreview, MechPreviewFrame, preview_flown, render_scene, turntable_view,
};
use mercs_assets::chassis_model::ChassisModel;
use mercs_render::math::Vec3;
use mercs_render::raster::Face;
use mercs_render::texture::Texture;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

/// The dressed albedo's longest side in the preview. The preview is 480
/// pixels wide and the device fetches the nearest texel, so a larger map
/// only sparkles as the Mech turns.
pub const ALBEDO_SIDE: u32 = 512;
/// How many remade Mechs the preview keeps ready (the one shown, and the
/// two the pilot stepped past).
pub const KEPT: usize = 3;
/// The glass's tint before its coating (`super::preview_glass`'s).
const GLASS: [f32; 3] = [34.0, 41.0, 54.0];

/// A remade Mech ready for the software preview.
pub struct RemadeSoft {
    scene: Hangar,
    sections: Vec<Option<u8>>,
    /// The bytes it holds: its faces, sections and images.
    pub held: usize,
    /// Its triangles.
    pub triangles: usize,
}

impl RemadeSoft {
    /// One frame, as `MechPreview::render` draws the archive's, under `rig`
    /// where one is given (a page's preview lane; `None` is the hall's
    /// ambient and sun).
    #[must_use]
    pub fn render_lit(
        &self,
        size: (u32, u32),
        turn: f32,
        selected: usize,
        wear: [u8; 8],
        rig: Option<&super::preview_light::Rig>,
    ) -> MechPreviewFrame {
        render_scene(
            &self.scene,
            &self.sections,
            size,
            turn,
            selected,
            wear,
            true,
            rig,
        )
    }
}

enum State {
    Loading,
    Ready(Arc<RemadeSoft>),
    /// No package, or one that would not read (it has said why once).
    Absent,
}

#[derive(Default)]
struct Jobs {
    states: BTreeMap<String, State>,
    /// Ready ones, oldest first.
    ready: Vec<String>,
}

fn jobs() -> &'static Mutex<Jobs> {
    static JOBS: OnceLock<Mutex<Jobs>> = OnceLock::new();
    JOBS.get_or_init(Default::default)
}

/// **Whether the software preview draws remade Mechs now**: where the
/// mission would ([`crate::remake::enabled`]), and not under
/// `MERCS_MECH_PREVIEW=flown`.
#[must_use]
pub fn wanted() -> bool {
    !preview_flown() && crate::remake::enabled()
}

/// **The remade Mech for `chassis`, if it is ready.** The first call for a
/// chassis starts it off the frame (`model` is the archive's geometry it
/// is fitted to, made only then) and answers `None`, for the caller to draw
/// the archive's `preview` meanwhile; the thread asks `context` for a
/// frame when it is done.
///
/// **In a dress of its own** (ADR 0287, a design's livery): `dress` is the
/// look's key and the dress, kept apart from the market's Mech of the same
/// chassis; `None` is the market's.
pub fn request_dressed(
    context: &egui::Context,
    chassis: &str,
    preview: &MechPreview,
    model: impl FnOnce() -> ChassisModel,
    dress: Option<(String, crate::remake::Dress)>,
) -> Option<Arc<RemadeSoft>> {
    let package = chassis.to_ascii_lowercase();
    let (key, dress) = match dress {
        Some((look, dress)) => (format!("{package}:{look}"), Some(dress)),
        None => (package.clone(), None),
    };
    {
        let mut jobs = jobs().lock().unwrap_or_else(|e| e.into_inner());
        match jobs.states.get(&key) {
            Some(State::Ready(ready)) => return Some(ready.clone()),
            Some(State::Loading | State::Absent) => return None,
            None => {}
        }
        // No folder, no thread: most chassis have no package.
        if !crate::remake::root()
            .join(&package)
            .join("remake.json")
            .is_file()
        {
            jobs.states.insert(key, State::Absent);
            return None;
        }
        jobs.states.insert(key.clone(), State::Loading);
    }
    let key_for_absent = key.clone();
    let model = model();
    let sides = preview.sides;
    let light = (
        preview.scene.ambient,
        preview.scene.sun,
        preview.scene.sunlight,
    );
    let context = context.clone();
    let spawned = std::thread::Builder::new()
        .name("remade-preview".into())
        .spawn(move || {
            let started = Instant::now();
            let dress = dress.unwrap_or_else(|| crate::remake::Dress::market(&package));
            let built = build_dressed(&package, &model, sides, light, dress);
            let mut jobs = jobs().lock().unwrap_or_else(|e| e.into_inner());
            match built {
                Some(soft) => {
                    println!(
                        "remade preview: {key} ready off the frame in {} ms, {} triangles, {:.1} MB held",
                        started.elapsed().as_millis(),
                        soft.triangles,
                        soft.held as f64 / 1_048_576.0
                    );
                    jobs.states.insert(key.clone(), State::Ready(Arc::new(soft)));
                    jobs.ready.retain(|k| *k != key);
                    jobs.ready.push(key);
                    while jobs.ready.len() > KEPT {
                        let oldest = jobs.ready.remove(0);
                        jobs.states.remove(&oldest);
                    }
                }
                None => {
                    jobs.states.insert(key, State::Absent);
                }
            }
            drop(jobs);
            context.request_repaint();
        });
    if spawned.is_err() {
        jobs()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .states
            .insert(key_for_absent, State::Absent);
    }
    None
}

/// **The remade Mech as faces for the software stage**: every part but the
/// cockpit variants, each triangle wound to face where its normals point
/// (the stage culls by winding), its sections taken through `sides` as the
/// archive's are.
#[must_use]
///
/// In `dress`: a design's livery, or the market's
/// (`crate::remake::Dress::market`).
pub fn build_dressed(
    chassis: &str,
    model: &ChassisModel,
    sides: [u8; 8],
    light: (f32, Vec3, f32),
    dress: crate::remake::Dress,
) -> Option<RemadeSoft> {
    let remade = crate::remake::dressed(chassis, model, dress).ok()?;
    let albedo = texture(remade.albedo());
    let tint = remade.dress.bay_tint();
    let glass_colour: [u8; 3] =
        std::array::from_fn(|c| (GLASS[c] * tint[c]).round().clamp(0.0, 255.0) as u8);
    let glass = Texture {
        width: 1,
        height: 1,
        mode_word: 0,
        texels: vec![[glass_colour[0], glass_colour[1], glass_colour[2], 255]],
    };
    let mut faces = Vec::new();
    let mut sections = Vec::new();
    let mut lo = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut hi = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for part in remade.package.parts.iter().filter(|part| !part.cockpit) {
        let section = part.section.map(|s| sides[usize::from(s)]);
        for triangle in part.indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| i as usize);
            let (Some(pa), Some(pb), Some(pc)) = (
                part.positions.get(a),
                part.positions.get(b),
                part.positions.get(c),
            ) else {
                continue;
            };
            let point = |p: &[f32; 3]| Vec3::new(p[0], p[1], p[2]);
            let mut corners = [point(pa), point(pb), point(pc)];
            let mut uv = [a, b, c].map(|i| part.uvs.get(i).copied().unwrap_or_default());
            let normal = [a, b, c]
                .iter()
                .filter_map(|i| part.normals.get(*i))
                .fold(Vec3::new(0.0, 0.0, 0.0), |sum, n| {
                    Vec3::new(sum.x + n[0], sum.y + n[1], sum.z + n[2])
                });
            let winding = corners[1]
                .minus(corners[0])
                .cross(corners[2].minus(corners[0]));
            if winding.dot(normal) < 0.0 {
                corners.swap(1, 2);
                uv.swap(1, 2);
            }
            for p in &corners {
                lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
            }
            let mut face = Face::triangle(corners, [128, 128, 128]);
            face.texels[..3].copy_from_slice(&uv);
            face.texels_normalised = true;
            face.image = Some(usize::from(part.glass));
            faces.push(face);
            sections.push(section);
        }
    }
    if faces.is_empty() {
        return None;
    }
    let height = (hi.y - lo.y).max(1.0);
    let about = [(lo.x + hi.x) * 0.5, (lo.z + hi.z) * 0.5];
    let radius = faces
        .iter()
        .flat_map(|f| f.positions[..f.corners].iter())
        .map(|p| (p.x - about[0]).hypot(p.z - about[1]))
        .fold(0.0f32, f32::max);
    let images = vec![albedo, glass];
    let held = faces.len() * std::mem::size_of::<Face>()
        + sections.len() * std::mem::size_of::<Option<u8>>()
        + images.iter().map(|t| t.texels.len() * 4).sum::<usize>();
    let triangles = faces.len();
    let (ambient, sun, sunlight) = light;
    Some(RemadeSoft {
        scene: Hangar {
            hall: Hall::Authored,
            faces,
            authored: Vec::new(),
            images,
            lights: Vec::new(),
            floor: lo.y,
            stands: Vec::new(),
            bounds: (lo, hi),
            // The archive preview's view (`MechPreview::build`), drawn back
            // further where a wide Mech would leave the frame as it turns.
            view: turntable_view(about, height, (height * 2.4).max(radius * 3.6)),
            ambient,
            sun,
            sunlight,
            stalls: 0,
            mechs: 1,
            unbound: 0,
            missing: Vec::new(),
        },
        sections,
        held,
        triangles,
    })
}

/// The dressed albedo, its longest side brought to [`ALBEDO_SIDE`], opaque.
fn texture(albedo: &image::RgbaImage) -> Texture {
    let (w, h) = albedo.dimensions();
    let scale = (ALBEDO_SIDE as f32 / w.max(h).max(1) as f32).min(1.0);
    let (sw, sh) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    let small = if (sw, sh) == (w, h) {
        albedo.clone()
    } else {
        image::imageops::resize(albedo, sw, sh, image::imageops::FilterType::Triangle)
    };
    Texture {
        width: sw as u16,
        height: sh as u16,
        mode_word: 0,
        texels: small.pixels().map(|p| [p[0], p[1], p[2], 255]).collect(),
    }
}

/// **Wait for every remade Mech being made** (at most `limit`), for a
/// self-test's picture: whether any was being made.
pub fn settle(limit: std::time::Duration) -> bool {
    let started = Instant::now();
    let mut waited = false;
    while started.elapsed() < limit {
        let loading = jobs()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .states
            .values()
            .any(|s| matches!(s, State::Loading));
        if !loading {
            break;
        }
        waited = true;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    waited
}
