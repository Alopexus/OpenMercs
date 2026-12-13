//! The shell's **authored** Mech bay: the first geometry in this project that
//! was not decoded out of `MW2.PRJ`.
//!
//! That sentence is the whole of why [ADR 0022] exists, and it is worth being
//! precise about what it does and does not cover.
//!
//! # The line, and which side of it this is on
//!
//! **A mission may not draw an authored polygon. The shell may.** `mercs_app`
//! and `mercs_assets` do not know this module exists — they cannot, nothing
//! links to it — and two guards say so out loud, one on each side of the seam:
//! `bay_is_not_reachable_from_a_mission` at the foot of this file, which is the
//! rule inside this binary, and
//! `architecture::no_mission_crate_knows_the_authored_scene_format` in
//! `mercs-app`, which is the rule between the crates.
//!
//! **This paragraph named the first of them before it was written.** For a day
//! the name appeared here and nowhere else in the repository, which is worse
//! than naming no guard at all, because a named guard is read as a fact. It is
//! a test now (2026-09-13).
//!
//! What is authored here is reached only from the campaign screens, it steps
//! nothing, it reproduces nothing, and no corpus test measures it. The
//! archive-assembled hall that `aedba8c` built is still runnable, behind
//! `MERCS_HANGAR=archive`, as every departure in this project keeps its
//! original behaviour runnable.
//!
//! # No archive bytes are copied, and the textures are still the archive's
//!
//! The second of ADR 0022's open questions was where the textures come from,
//! and the answer taken was: **the archive's own images on authored geometry.**
//! A scene names an image by its `CEL` symbol — `PLATEC3`, `FLOOR4` — and the
//! client resolves it from the player's own `MW2.PRJ` at load, exactly as the
//! hangar has always resolved a face's surface word. What lives in this
//! repository is the name and the geometry; the pixels stay where they were.
//!
//! That keeps the period palette for nothing, and it is also the murkier line
//! of the two ADR 0022 named: the geometry is authored *against* art the
//! repository does not carry, so a bay built here and an archive the client
//! cannot read is a bay of grey boxes. [`Bay::unbound`] counts exactly that
//! and the self-test prints it.
//!
//! # What the renderer can give, which is what the bay is composed for
//!
//! The brief is blunt about this and it is worth repeating where the geometry
//! is: the renderer is flat-shaded and nothing about MechWarrior 5's bay that
//! comes from soft shading, shadowing or material response is reachable by
//! authoring better geometry. What is reachable is **form**, **texture**, and
//! **point lights** — and the third of ADR 0022's questions was answered yes,
//! so the bay draws through [`SmoothFace`] and its lights are sampled at every
//! corner rather than at each face's centre. See
//! [`mercs_render::submit::Stage::faces_smooth`] for what that changes and for
//! what it deliberately does not.
//!
//! So the composition here is: an enclosed hall rather than an open row, a
//! Mech held in a scaffold with catwalks at shoulder height, crane rails
//! overhead, floor markings and bay numbers from the archive's own plates, warm
//! pools under the practicals and a cool fill elsewhere. Those are the rows of
//! the brief's table that say **yes** and **partly**. The rows that say no are
//! not attempted.
//!
//! # What is honestly not right, and is not hidden
//!
//! A [`PointLight`](mercs_render::raster::PointLight)'s reach is an
//! **axis-aligned box** with no distance falloff — that is the recovered law,
//! `0x1002EA96`, and it is not an approximation this project chose. Inside the
//! box the light is Lambert only, so a pool has a genuine falloff from the
//! cosine and a **hard edge** where the box ends. The scene answers that by
//! splitting the surfaces a light lands on, so the edge falls between two small
//! faces rather than across one large one, and by overlapping the boxes. It
//! does not answer it completely and a flight will see it. That is a property
//! of the law and not a bug in the bay.
//!
//! [ADR 0022]: ../../../docs/decisions/0022-authored-geometry-for-the-shell.md

pub mod scene;

use mercs_assets::mesh::{self, MAX_FACE_INDICES};
use mercs_formats::prj_directory;
use mercs_render::device::winding_normal;
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, MAX_FACE_CORNERS, PointLight, SmoothFace};
use mercs_render::texture::Texture;
use std::collections::HashMap;

pub use scene::{Scene, SceneError};

/// The bay this project ships.
///
/// **Read at load rather than compiled in**, which is the point of question one
/// of ADR 0022: whoever tunes the hall's proportions, its tiling or the reach
/// of its practicals should not need a Rust toolchain. This is the copy that
/// ships so that a client with no scene file still draws a bay;
/// `MERCS_BAY_SCENE` points at another.
pub const DEFAULT_SCENE: &str = include_str!("../../../../../assets/bay/mech-bay.scene");

/// The environment lever that points at a scene file instead of the built-in.
pub const SCENE_LEVER: &str = "MERCS_BAY_SCENE";

/// What an authored face draws as when its image does not resolve.
///
/// A visible grey rather than a guess at a colour: an unbound surface here
/// means the archive would not give up an image the scene named, and that
/// should look wrong rather than subtle. See [`Bay::unbound`].
const FALLBACK: [u8; 3] = [190, 190, 200];

/// The archive group that holds images, by name.
const IMAGE_GROUP: &str = "CEL";

/// An assembled bay: lit faces, the images they index, the practicals, and
/// where the career's Mechs stand.
#[derive(Debug)]
pub struct Bay {
    /// Every authored face, bound to an image and carrying a normal at each
    /// corner.
    pub faces: Vec<SmoothFace>,
    /// The images those faces index, in the order they index them.
    pub images: Vec<Texture>,
    /// The practicals, in the terms the renderer takes them.
    pub lights: Vec<PointLight>,
    /// Where each stall's Mech stands, in the career's order.
    pub stands: Vec<Vec3>,
    /// The floor's height: the lowest point any solid reaches.
    pub floor: f32,
    /// The whole scene's extent, for framing a camera.
    pub bounds: (Vec3, Vec3),
    /// The camera numbers the scene asked for.
    pub camera: scene::Camera,
    /// The ambient, the sun, and how much of the sun the scene asked for.
    pub ambient: f32,
    pub sun: Vec3,
    pub sunlight: f32,
    /// Faces whose surface named an image the archive would not give up.
    /// Reported rather than hidden; see [`FALLBACK`].
    pub unbound: usize,
    /// Image names the scene declared and the archive does not hold, so a
    /// self-test can say which rather than only how many.
    pub missing: Vec<String>,
}

/// Why a bay would not build.
#[derive(Debug)]
pub enum BayError {
    /// The scene text would not parse.
    Scene(SceneError),
    /// A scene file was named by [`SCENE_LEVER`] and would not be read.
    Unreadable(String, std::io::Error),
    /// A solid wears a surface the scene never declared. Caught here rather
    /// than in the parser because it is a fact about the whole scene.
    NoSuchSurface { solid: String, surface: String },
}

impl std::fmt::Display for BayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Scene(error) => write!(f, "{error}"),
            Self::Unreadable(path, error) => write!(f, "{path} would not be read: {error}"),
            Self::NoSuchSurface { solid, surface } => {
                write!(f, "`{solid}` wears `{surface}`, which no image declares")
            }
        }
    }
}

impl std::error::Error for BayError {}

impl Default for Bay {
    /// A bay with nothing in it, for a machine that could not build one.
    ///
    /// Not an error and not a panic: the shell goes on working over a black
    /// field, which is what it did before there was a hall at all.
    fn default() -> Self {
        Self {
            faces: Vec::new(),
            images: Vec::new(),
            lights: Vec::new(),
            stands: Vec::new(),
            floor: 0.0,
            bounds: (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0)),
            camera: scene::Camera::default(),
            ambient: 0.25,
            sun: Vec3::new(-0.4, -0.8, -0.45),
            sunlight: 1.0,
            unbound: 0,
            missing: Vec::new(),
        }
    }
}

/// The scene text this run draws: the file [`SCENE_LEVER`] names, or the one
/// that ships.
///
/// # Errors
///
/// Only when the lever names a file that will not read. A missing lever is not
/// an error; it is the ordinary case.
pub fn source() -> Result<std::borrow::Cow<'static, str>, BayError> {
    match std::env::var(SCENE_LEVER) {
        Ok(path) if !path.is_empty() => std::fs::read_to_string(&path)
            .map(std::borrow::Cow::Owned)
            .map_err(|error| BayError::Unreadable(path, error)),
        _ => Ok(std::borrow::Cow::Borrowed(DEFAULT_SCENE)),
    }
}

/// Build the bay from the scene this run draws.
///
/// # Errors
///
/// The scene would not parse, would not be read, or names a surface it never
/// declared. **An image the archive does not hold is not an error**: the face
/// draws in [`FALLBACK`] and is counted, because a player's archive is not this
/// project's to validate and a bay with one grey panel is better than no bay.
pub fn build(archive: &[u8], chassis_count: usize) -> Result<Bay, BayError> {
    let text = source()?;
    let parsed = scene::parse(&text).map_err(BayError::Scene)?;
    // **A surface nothing declares is a typo, and a typo is refused.** It
    // cannot be caught while parsing, because a scene may declare its images
    // after the solids that wear them; it is checked here, where the whole
    // scene is in hand, and before anything is tessellated.
    for solid in &parsed.solids {
        if !parsed
            .images
            .iter()
            .any(|declared| declared.name == solid.surface)
        {
            return Err(BayError::NoSuchSurface {
                solid: solid.name.clone(),
                surface: solid.surface.clone(),
            });
        }
    }
    Ok(assemble(archive, &parsed, chassis_count))
}

/// The bay a parsed scene describes, against an archive.
///
/// Split from [`build`] so a test can assemble a scene it wrote itself.
#[must_use]
pub fn assemble(archive: &[u8], parsed: &Scene, chassis_count: usize) -> Bay {
    let mut bay = Bay {
        camera: parsed.camera,
        ambient: parsed.ambient,
        sun: Vec3::new(parsed.sun[0], parsed.sun[1], parsed.sun[2]),
        sunlight: parsed.sunlight,
        bounds: (
            Vec3::new(f32::MAX, f32::MAX, f32::MAX),
            Vec3::new(f32::MIN, f32::MIN, f32::MIN),
        ),
        ..Bay::default()
    };

    // **Every image the scene names, resolved once.** Declared images that no
    // solid wears are still resolved, because a scene is edited and an image
    // line that stopped resolving should be reported the moment it stops
    // rather than the moment something wears it.
    let mut surfaces: HashMap<&str, Surface> = HashMap::new();
    let symbols = image_symbols(archive);
    for declared in &parsed.images {
        let resolved = symbols
            .get(declared.symbol.as_str())
            .and_then(|id| decode(archive, *id));
        let index = match resolved {
            Some(texture) => {
                bay.images.push(texture);
                Some(bay.images.len() - 1)
            }
            None => {
                bay.missing.push(declared.symbol.clone());
                None
            }
        };
        surfaces.insert(
            declared.name.as_str(),
            Surface {
                image: index,
                tile: declared.tile,
            },
        );
    }

    for solid in &parsed.solids {
        let surface = surfaces
            .get(solid.surface.as_str())
            .copied()
            .unwrap_or(Surface {
                image: None,
                tile: 1_000.0,
            });
        if surface.image.is_none() {
            bay.unbound += 1;
        }
        tessellate(solid, surface, &mut bay);
    }

    // **The floor is the lowest thing the scene puts down**, rather than a
    // number the scene states twice. A Mech stands on it through the same
    // `feet_offset` join an actor standing on a support surface uses.
    bay.floor = if bay.bounds.0.y.is_finite() {
        bay.bounds.0.y
    } else {
        0.0
    };

    bay.lights = parsed
        .lights
        .iter()
        .map(|light| PointLight {
            position: Vec3::new(light.at[0], light.at[1], light.at[2]),
            radius: light.radius,
            colour: light.colour,
            falloff: false,
        })
        .collect();

    // **A stall per Mech, and every stall the scene authored is a place.** A
    // career with fewer Mechs than stalls leaves the far stalls empty, which is
    // a hall with room in it; a career with more than the scene authored keeps
    // the ones it has places for, because a bay is a building and does not grow
    // a bay because a company bought a Mech.
    bay.stands = parsed
        .stands
        .iter()
        .map(|at| Vec3::new(at[0], at[1], at[2]))
        .collect();
    let _ = chassis_count;
    bay
}

/// A resolved surface: which image, and how densely it tiles.
#[derive(Debug, Clone, Copy)]
struct Surface {
    image: Option<usize>,
    tile: f32,
}

/// Every `CEL` symbol the archive names, to the resource it names.
fn image_symbols(archive: &[u8]) -> HashMap<String, u16> {
    let Ok(group) = prj_directory::parse_group(archive, IMAGE_GROUP) else {
        return HashMap::new();
    };
    group
        .symbols
        .iter()
        .map(|symbol| (symbol.name.clone(), symbol.resource_id))
        .collect()
}

/// One `CEL` resource as a texture, or `None` where it will not decode.
///
/// **Through the same decoder every face image goes through**, so an image the
/// bay wears and an image a mission wears are the same bytes read the same way.
fn decode(archive: &[u8], resource_id: u16) -> Option<Texture> {
    let decoded = mercs_assets::face_images::decode_archived_image(archive, resource_id).ok()?;
    Texture::from_decoded(&decoded)
}

/// Cut one box into faces.
///
/// Each of the six sides is a grid of `split × split` quads on its own two
/// axes, wound outward or inward as the scene said, with texel coordinates in
/// **image repeats** — the surface's tile over the world coordinate — so that
/// the submission stage passes them through untouched. See
/// [`Face::texels_normalised`], and the ground quad, which is the only other
/// thing in this project that supplies its own repeats.
fn tessellate(solid: &scene::Solid, surface: Surface, bay: &mut Bay) {
    let (low, high) = solid.extent();
    let low = Vec3::new(low[0], low[1], low[2]);
    let high = Vec3::new(high[0], high[1], high[2]);
    let centre = Vec3::new(
        (low.x + high.x) * 0.5,
        (low.y + high.y) * 0.5,
        (low.z + high.z) * 0.5,
    );

    for side in scene::Side::ALL {
        if !solid.faces.draws(side) {
            continue;
        }
        // The side's own plane: the axis it is constant on, the two it spans
        // **in the order that winds it outward**, and which end of the
        // constant axis it sits at.
        //
        // The order is not free. `winding_normal` is `(b − a) × (c − a)`, so
        // walking the quad along the first spanning axis and then the second
        // gives a normal along their cross product: a side faces out exactly
        // when `span[0] × span[1]` points the way `outward` does. With
        // `x × y = z`, `y × z = x` and `z × x = y`, that fixes all six. Four
        // of them were written the other way round at first and every box in
        // the bay was inside out, which the back-face test turned into a hall
        // with no walls and a Mech standing in a void.
        let (constant, span, outward) = match side {
            scene::Side::Top => (1usize, [2usize, 0usize], 1.0f32),
            scene::Side::Bottom => (1, [0, 2], -1.0),
            scene::Side::Right => (0, [1, 2], 1.0),
            scene::Side::Left => (0, [2, 1], -1.0),
            scene::Side::Front => (2, [0, 1], 1.0),
            scene::Side::Back => (2, [1, 0], -1.0),
        };
        let at = |axis: usize, fraction: f32| -> f32 {
            let (lo, hi) = ([low.x, low.y, low.z][axis], [high.x, high.y, high.z][axis]);
            lo + (hi - lo) * fraction
        };
        let plane = if outward > 0.0 { 1.0 } else { 0.0 };
        let steps = [
            solid.split[span[0]].max(1) as usize,
            solid.split[span[1]].max(1) as usize,
        ];
        // The face's own normal, before any averaging: the side it is on.
        let mut normal = Vec3::new(0.0, 0.0, 0.0);
        match constant {
            0 => normal.x = outward,
            1 => normal.y = outward,
            _ => normal.z = outward,
        }
        if solid.faces.inward {
            normal = Vec3::new(-normal.x, -normal.y, -normal.z);
        }

        for u in 0..steps[0] {
            for v in 0..steps[1] {
                let (u0, u1) = (u as f32 / steps[0] as f32, (u + 1) as f32 / steps[0] as f32);
                let (v0, v1) = (v as f32 / steps[1] as f32, (v + 1) as f32 / steps[1] as f32);
                // Wound so the side faces out; `inward` reverses the order,
                // which is the whole of what makes a box a room.
                let order = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)];
                let mut corners = [mesh::MeshVertex::at(0.0, 0.0, 0.0); MAX_FACE_INDICES];
                let mut positions = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
                for (slot, (a, b)) in order.iter().copied().enumerate() {
                    let slot = if solid.faces.inward { 3 - slot } else { slot };
                    let mut point = [0.0f32; 3];
                    point[constant] = at(constant, plane);
                    point[span[0]] = at(span[0], a);
                    point[span[1]] = at(span[1], b);
                    positions[slot] = Vec3::new(point[0], point[1], point[2]);
                    corners[slot] = mesh::MeshVertex::at(point[0], point[1], point[2]);
                }

                let mut face = Face::triangle([positions[0], positions[1], positions[2]], FALLBACK);
                face.corners = 4;
                face.positions[3] = positions[3];
                face.image = surface.image;
                // **The texel pair is already in image repeats.** The two axes
                // the side spans, each over the surface's tile, so a wall and
                // the floor it meets carry the same grain at the same scale and
                // the seam between them does not read as a change of material.
                face.texels_normalised = true;
                for (texel, point) in face.texels.iter_mut().zip(&positions[..4]) {
                    let coordinate = [point.x, point.y, point.z];
                    *texel = [
                        coordinate[span[0]] / surface.tile,
                        coordinate[span[1]] / surface.tile,
                    ];
                }
                // **The channel a textured face would carry.** Nothing reads it
                // here except the sky's animated-channel test, which this must
                // not fall into; zero is not a biased channel, so it cannot.
                face.channel = 0;

                let mut smooth = SmoothFace {
                    face,
                    normals: [normal; MAX_FACE_CORNERS],
                };
                if solid.smooth {
                    // **Away from the solid's centre**, which is the averaged
                    // normal for any convex solid and needs no adjacency table
                    // to compute. A box marked smooth reads as a cushion, which
                    // is why it is not the default; a many-sided prism marked
                    // smooth reads as a column, which is why it exists.
                    let sign = if solid.faces.inward { -1.0 } else { 1.0 };
                    for (corner, point) in smooth.normals.iter_mut().zip(&positions[..4]) {
                        let out = point.minus(centre);
                        let length = out.length();
                        if length > f32::EPSILON {
                            *corner = Vec3::new(
                                sign * out.x / length,
                                sign * out.y / length,
                                sign * out.z / length,
                            );
                        }
                    }
                }
                for point in &positions[..4] {
                    grow(&mut bay.bounds, *point);
                }
                bay.faces.push(smooth);
            }
        }
    }
}

fn grow(bounds: &mut (Vec3, Vec3), point: Vec3) {
    bounds.0.x = bounds.0.x.min(point.x);
    bounds.0.y = bounds.0.y.min(point.y);
    bounds.0.z = bounds.0.z.min(point.z);
    bounds.1.x = bounds.1.x.max(point.x);
    bounds.1.y = bounds.1.y.max(point.y);
    bounds.1.z = bounds.1.z.max(point.z);
}

/// The winding a tessellated side came out with, for the tests below to check
/// without reaching into the emitter.
#[cfg(test)]
fn faces_towards(face: &SmoothFace) -> Vec3 {
    let live = face.face.live_positions();
    winding_normal(live[0], live[1], live[2]).normalised()
}

#[cfg(not(test))]
#[allow(unused_imports)]
use winding_normal as _unused_winding_normal;

#[cfg(test)]
mod tests {
    use super::*;

    fn built(source: &str) -> Bay {
        let parsed = scene::parse(source).expect("the scene should parse");
        // No archive: every surface is unbound, which is exactly the case
        // these tests are about — the geometry, not the pixels.
        assemble(&[], &parsed, 0)
    }

    const ONE_BOX: &str = "image deck PLATEC3 tile 1000\n\
                           box p\n at 0 0 0\n size 2000 1000 2000\n surface deck\n";

    #[test]
    fn a_box_is_six_faces_and_a_split_box_is_more() {
        assert_eq!(built(ONE_BOX).faces.len(), 6);
        let split = built(
            "image deck PLATEC3 tile 1000\n\
             box p\n at 0 0 0\n size 2000 1000 2000\n split 4 1 4\n surface deck\n",
        );
        // Top and bottom are cut 4 by 4; the four sides are cut 4 by 1 or 1 by
        // 4. So 16 + 16 + four of 4.
        assert_eq!(split.faces.len(), 16 + 16 + 4 * 4);
    }

    /// The property the whole back-face test rests on: an outward box's sides
    /// face away from its centre, and an inward box's face towards it.
    #[test]
    fn an_outward_box_faces_out_and_an_inward_box_faces_in() {
        let out = built(ONE_BOX);
        let centre = Vec3::new(0.0, 500.0, 0.0);
        for face in &out.faces {
            let live = face.face.live_positions();
            let away = live[0].minus(centre);
            assert!(
                faces_towards(face).dot(away) > 0.0,
                "an outward side should face away from the centre"
            );
        }
        let inward = built(
            "image deck PLATEC3 tile 1000\n\
             box p\n at 0 0 0\n size 2000 1000 2000\n surface deck\n faces inward\n",
        );
        for face in &inward.faces {
            let live = face.face.live_positions();
            let away = live[0].minus(centre);
            assert!(
                faces_towards(face).dot(away) < 0.0,
                "an inward side should face towards the centre"
            );
        }
    }

    /// A corner normal agrees with the face's own winding on a faceted solid,
    /// which is what makes a faceted box shade exactly as the flat path would
    /// shade it.
    #[test]
    fn a_faceted_solid_gives_every_corner_its_own_sides_normal() {
        for face in &built(ONE_BOX).faces {
            let winding = faces_towards(face);
            for slot in 0..face.face.corners {
                let normal = face.normals[slot];
                let agreement = normal.dot(winding);
                assert!(
                    (agreement - 1.0).abs() < 1e-4,
                    "corner {slot} disagrees with its own side: {agreement}"
                );
            }
        }
    }

    /// And a smooth one does not, which is the only difference `smooth` makes.
    #[test]
    fn a_smooth_solid_turns_its_corners_away_from_the_centre() {
        let smooth = built(
            "image deck PLATEC3 tile 1000\n\
             box p\n at 0 0 0\n size 2000 1000 2000\n surface deck\n smooth\n",
        );
        let differ = smooth.faces.iter().any(|face| {
            let winding = faces_towards(face);
            (0..face.face.corners).any(|slot| face.normals[slot].dot(winding) < 0.99)
        });
        assert!(differ, "a smooth solid should not be faceted");
    }

    /// Texels are image repeats and are marked as such, so the submission
    /// stage does not normalise them a second time — the fault the ground
    /// quad's own note describes.
    #[test]
    fn texels_are_repeats_of_the_surfaces_tile_and_are_marked_normalised() {
        let bay = built(ONE_BOX);
        for face in &bay.faces {
            assert!(face.face.texels_normalised);
        }
        // The top spans 2,000 units on a 1,000-unit tile, so its texels run
        // over two repeats.
        let top = bay
            .faces
            .iter()
            .find(|face| faces_towards(face).y > 0.9)
            .expect("there should be a top");
        let us: Vec<f32> = (0..4).map(|slot| top.face.texels[slot][0]).collect();
        let span = us.iter().cloned().fold(f32::MIN, f32::max)
            - us.iter().cloned().fold(f32::MAX, f32::min);
        assert!((span - 2.0).abs() < 1e-5, "two tiles across, not {span}");
    }

    /// An image the archive does not hold is counted and named rather than
    /// silently drawn grey.
    #[test]
    fn an_image_the_archive_lacks_is_reported() {
        let bay = built(ONE_BOX);
        assert_eq!(bay.missing, vec!["PLATEC3".to_owned()]);
        assert_eq!(bay.unbound, 1);
        assert!(bay.faces.iter().all(|face| face.face.image.is_none()));
    }

    #[test]
    fn the_floor_is_the_lowest_thing_the_scene_puts_down() {
        let bay = built(
            "image deck PLATEC3 tile 1000\n\
             box floor\n at 0 -200 0\n size 4000 200 4000\n surface deck\n\
             box pillar\n at 0 0 0\n size 200 3000 200\n surface deck\n",
        );
        assert!((bay.floor - -200.0).abs() < 1e-5, "{}", bay.floor);
    }

    #[test]
    fn the_scenes_camera_and_lights_reach_the_bay() {
        let bay = built(
            "camera about 0 -100 eye 1200 look 900 back 8000 lens 52\n\
             light key at 0 4000 -1000 radius 5200 colour 1 0.72 0.38\n\
             stand at 100 0 200\n\
             image deck PLATEC3 tile 1000\n\
             box p\n at 0 0 0\n size 10 10 10\n surface deck\n",
        );
        assert_eq!(bay.camera.eye, 1_200.0);
        assert_eq!(bay.lights.len(), 1);
        assert_eq!(bay.lights[0].radius, 5_200.0);
        assert_eq!(bay.stands.len(), 1);
    }

    /// The scene that ships parses, names only surfaces it declares, and puts
    /// down at least as many stalls as the shell's minimum hall.
    ///
    /// It builds without an archive here, so this measures the scene and not
    /// the player's `MW2.PRJ`.
    #[test]
    fn the_shipped_scene_is_whole() {
        let parsed = scene::parse(DEFAULT_SCENE).expect("the shipped scene should parse");
        let declared: Vec<&str> = parsed.images.iter().map(|i| i.name.as_str()).collect();
        for solid in &parsed.solids {
            assert!(
                declared.contains(&solid.surface.as_str()),
                "`{}` wears `{}`, which nothing declares",
                solid.name,
                solid.surface
            );
        }
        assert!(
            parsed.stands.len() >= crate::hangar::MINIMUM_STALLS,
            "the shipped bay should stand at least {} Mechs, and stands {}",
            crate::hangar::MINIMUM_STALLS,
            parsed.stands.len()
        );
        assert!(!parsed.lights.is_empty(), "a bay with no practicals");
        let bay = assemble(&[], &parsed, 0);
        assert!(!bay.faces.is_empty());
    }

    /// **Every image the shipped scene names is a real `CEL` symbol.** This is
    /// the one thing about the bay that a reader cannot check without the
    /// archive, so it is checked against the archive; the run needs
    /// `MERCS_PRJ`, and says so rather than passing vacuously.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn every_image_the_shipped_scene_names_is_in_the_archive() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ should name an archive");
        let archive = std::fs::read(path).expect("the archive should read");
        let parsed = scene::parse(DEFAULT_SCENE).expect("the shipped scene should parse");
        let bay = assemble(&archive, &parsed, 0);
        assert!(
            bay.missing.is_empty(),
            "the archive holds no image named {:?}",
            bay.missing
        );
        assert_eq!(bay.unbound, 0, "every authored face should bind");
    }

    /// The one file under `src/` that ADR 0022 lets name the authored bay,
    /// **as a path relative to `src/`** and never as a bare file name: a
    /// future `mission/hangar/mod.rs` must not inherit the exemption of the
    /// shell's backdrop builder. It declares the module, privately, and is
    /// its only caller.
    const EXEMPT: &str = "hangar/mod.rs";

    /// Where the bay's own files live, relative to `src/`.
    const BAY: &str = "hangar/bay/";

    /// Every whole-word occurrence of `word` in `text`, by byte offset. A
    /// whole word, because `bay` is a dozen comments about the archive's own
    /// Mech bays and `bays` is not this module.
    fn word_at(text: &str, word: &str) -> Vec<usize> {
        let bytes = text.as_bytes();
        let boundary = |byte: Option<&u8>| {
            !byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        };
        text.match_indices(word)
            .filter(|(at, _)| {
                boundary(at.checked_sub(1).and_then(|before| bytes.get(before)))
                    && boundary(bytes.get(at + word.len()))
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// **A path into the authored bay, in any spelling, or `None`.**
    ///
    /// The shape of a path, not a list of spellings: `…::bay`, `bay::…`, a
    /// `use` item that names it however it lists or aliases it, a `mod bay`
    /// declaration, a `"bay/…"` string that a `#[path]` attribute could ride,
    /// and the three names only this module defines. The two-literal scan this
    /// replaced — `crate::bay` and `mercs_client::bay`, the second of which
    /// cannot occur at all, since `mercs-client` has no library target —
    /// caught exactly one spelling of the first of those and none of the rest.
    fn names_the_authored_bay(text: &str) -> Option<String> {
        for marker in ["DEFAULT_SCENE", "MERCS_BAY_SCENE", "mech-bay.scene"] {
            if text.contains(marker) {
                return Some(format!("`{marker}`, which only the bay defines"));
            }
        }
        for at in word_at(text, "bay") {
            let before = text[..at].trim_end();
            let after = &text[at + "bay".len()..];
            if before.ends_with("::") {
                return Some("a path ending `::bay`".to_owned());
            }
            if after.trim_start().starts_with("::") {
                return Some("a path beginning `bay::`".to_owned());
            }
            if after.starts_with('/') {
                return Some("a file path into `bay/`".to_owned());
            }
            let keyword = |keyword: &str| {
                word_at(before, keyword).last().copied() == before.len().checked_sub(keyword.len())
            };
            if keyword("mod") {
                return Some("a `mod bay` declaration".to_owned());
            }
            // A `use` item runs to its `;`, so the text back to the previous
            // one is the item this occurrence sits in — which catches
            // `use crate::{bay, hangar}` and `use crate::bay as authored`
            // alike, neither of them spelling `crate::bay` on its own.
            let item = before.rfind(';').map_or(before, |end| &before[end + 1..]);
            let mut words = item.split_whitespace();
            let first = words.next().unwrap_or_default();
            let second = words.next().unwrap_or_default();
            if first == "use" || (first.starts_with("pub") && second == "use") {
                return Some("a `use` item that names it".to_owned());
            }
        }
        None
    }

    /// **A `pub use` that names the bay**, which is the one evasion exempting
    /// a file creates: a re-export lets a mission file reach the module
    /// through another name and never spell this one. Checked on every file,
    /// `hangar/mod.rs` included, because it is exactly the file that
    /// could write it.
    fn reexports_the_authored_bay(text: &str) -> bool {
        word_at(text, "use").into_iter().any(|at| {
            let public = text[..at]
                .trim_end()
                .rsplit(char::is_whitespace)
                .next()
                .is_some_and(|word| word.starts_with("pub"));
            let rest = &text[at..];
            let item = &rest[..rest.find(';').unwrap_or(rest.len())];
            public && !word_at(item, "bay").is_empty()
        })
    }

    /// The shipped half of a source file: everything above the test module,
    /// with comment lines dropped. The paragraph at the head of this file
    /// names the simulation, saying the bay stays away from it, and so do this
    /// module's own fixtures; neither is code.
    fn shipped_code(text: &str) -> String {
        text.split("#[cfg(test)]")
            .next()
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// **ADR 0022's line, held from inside the binary that crosses it: a
    /// mission may not draw an authored polygon.**
    ///
    /// `architecture::no_mission_crate_knows_the_authored_scene_format` in
    /// `mercs-app` holds the same line *between the crates* — a mission crate
    /// must not learn the authored scene format. It cannot hold it *here*,
    /// because `mercs-client` is the one binary that hosts both the shell and
    /// a flown mission, and inside it a call from the mission draw path to the
    /// bay would compile and no crate-level scan would see it. That call is
    /// what this test forbids.
    ///
    /// # The compiler holds it now, and this scan stays behind it
    ///
    /// **Since 2026-09-24 the module is declared inside `hangar`**, privately,
    /// so `crate::bay` does not exist and every path into it from a mission
    /// file is an `E0603` — *module `bay` is private* — at the call site. That
    /// was `REMAINING_WORK.md` §3.2, and it is the durable form.
    ///
    /// The scan is kept, because two things it checks are beyond the
    /// compiler's reach. A **re-export** from `hangar` would hand the bay's
    /// items to anyone under another name, and a private module does not stop
    /// that; and **the bay naming the simulation** is the same rule read
    /// backwards. It also still fails if someone makes the module public. It
    /// is only as good as its three edges:
    ///
    /// - it **reads the directory**. A file added under `src/` or under
    ///   `src/hangar/bay/` is covered the day it appears, not the day somebody
    ///   remembers to add it to a list. The list is how this test was first
    ///   written and a third file under the bay was scanned by neither
    ///   half of it.
    /// - it matches **the shape of a path**, not two fixed spellings, so
    ///   `super::bay`, `use crate::{bay, hangar}`, `use crate::bay as
    ///   authored` and `#[path = "bay/mod.rs"]` are all caught.
    ///   `the_guard_fires_on_every_spelling_of_a_call_into_the_bay` is the
    ///   proof that they are; a detector never shown to detect is not
    ///   evidence.
    /// - it exempts **one relative path**. `hangar/mod.rs` is the one caller
    ///   ADR 0022 allows — reached from the campaign screens and from
    ///   `--selftest-hangar`, and from no mission — and the exemption is that
    ///   path *from `src/`*, so a later `mission/hangar/mod.rs` is not
    ///   silently exempt from the rule this whole test exists to state. The
    ///   exempt file is still forbidden to **re-export** the module. The crate
    ///   root no longer mentions it at all.
    ///
    /// Comments are not cut on this side, so a comment that spells a path into
    /// the module fails as a call would. That is deliberate: outside
    /// `hangar/mod.rs` there is no reason to write one, and a scan should fail
    /// closed.
    ///
    /// # What it cannot see, said out loud
    ///
    /// **A type.** `crate::hangar::Hangar::view` is a `bay::scene::Camera`, so
    /// a file handed a `Hangar` can read a value the bay made without ever
    /// naming the module. Moving the module under `hangar` would not close
    /// that either — only making the field's type private to `hangar` would.
    /// What the line is about is a *draw call* into authored geometry, and
    /// that needs `bay::build`.
    ///
    /// # The same rule backwards
    ///
    /// **The bay names no simulation.** If `mercs_sim` or `mercs_app` appeared
    /// in the shipped half of any file under `src/hangar/bay/`, a mission's world
    /// would have a seam into authored geometry even with the first half
    /// holding. Only shipped code is scanned there — everything above
    /// `#[cfg(test)]`, comment lines dropped — which is the honest scope and
    /// is what keeps this test off the words in its own fixtures.
    #[test]
    fn bay_is_not_reachable_from_a_mission() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut mission_side = 0usize;
        let mut bay_side = 0usize;
        let mut exempted = 0usize;
        let mut stack = vec![source.clone()];
        while let Some(directory) = stack.pop() {
            let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| {
                panic!("{} should be readable: {error}", directory.display())
            });
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|extension| extension != "rs") {
                    continue;
                }
                let relative = path
                    .strip_prefix(&source)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{} should read: {error}", path.display()));

                // **The bay's own files**, found by reading the directory, so
                // a third one is covered the day it lands.
                if relative.starts_with(BAY) {
                    bay_side += 1;
                    let code = shipped_code(&text);
                    assert!(
                        !code.trim().is_empty(),
                        "src/{relative} has no shipped half; this scan looked at nothing"
                    );
                    for word in ["mercs_sim", "mercs_app"] {
                        assert!(
                            !code.contains(word),
                            "src/{relative} names `{word}`. The authored bay draws through \
                             the shared render and decode crates and must not touch the \
                             simulation; a seam here is the same departure from ADR 0022 \
                             read the other way round."
                        );
                    }
                    continue;
                }

                assert!(
                    !reexports_the_authored_bay(&text),
                    "src/{relative} re-exports the authored bay. A re-export hands the \
                     module to a mission file under another name, which is the one hole \
                     that exempting `{EXEMPT}` opens; ADR 0022 allows one caller, not one \
                     caller and everything it forwards."
                );

                if relative == EXEMPT {
                    exempted += 1;
                    continue;
                }

                mission_side += 1;
                if let Some(spelling) = names_the_authored_bay(&text) {
                    panic!(
                        "src/{relative} names the authored bay ({spelling}), and only \
                         `{EXEMPT}` may. ADR 0022 lets the shell draw geometry this project \
                         authored and refuses it to a mission; this binary hosts both, so a \
                         second caller is how that refusal stops being true without any \
                         crate boundary noticing."
                    );
                }
            }
        }
        // **The scan has to have looked at something, on each side.** A check
        // that passes because it walked an empty directory is not a check, and
        // a control that reports zero is worse than none.
        assert!(
            mission_side > 0 && bay_side > 0,
            "scanned {mission_side} files outside the bay and {bay_side} inside it under \
             {}; a zero on either side means this check passed by looking at nothing",
            source.display()
        );
        // **And the exemption has to have been spent on the file it names.**
        // If the hangar moves, this fails here rather than quietly exempting
        // nothing — or, worse, exempting some other `hangar/mod.rs`.
        assert_eq!(
            exempted, 1,
            "the exemption names `{EXEMPT}` relative to src/ and matched {exempted} files; \
             if the shell's backdrop builder moved, move the exemption with it"
        );
    }

    /// **The guard is shown firing.** `bay_is_not_reachable_from_a_mission`
    /// passes today because nothing violates it, and a detector that has never
    /// been seen to detect anything is not evidence that it would.
    ///
    /// Every fixture in the first list is a real way to call into the bay from
    /// a mission file, and the first four of those are ways the two-literal
    /// scan this replaced let through. The four in the second list must *not*
    /// fire: the archive's own Mech bays are a dozen comments in this crate and
    /// are not this module.
    #[test]
    fn the_guard_fires_on_every_spelling_of_a_call_into_the_bay() {
        let forbidden = [
            (
                "a relative path",
                "fn draw() { super::bay::build(&[], 0); }",
            ),
            ("a self path", "fn draw() { self::bay::build(&[], 0); }"),
            ("a brace list", "use crate::{bay, hangar};"),
            ("an alias", "use crate::bay as authored;"),
            (
                "the spelling the first scan caught",
                "fn draw() { crate::bay::build(&[], 0); }",
            ),
            ("an imported name", "use crate::bay::scene::Camera;"),
            ("a type in a signature", "fn f(view: bay::scene::Camera) {}"),
            (
                "a second declaration",
                "#[path = \"bay/mod.rs\"]\nmod hall;",
            ),
            ("a second `mod bay`", "mod bay;\nfn draw() {}"),
            ("the shipped scene", "const S: &str = DEFAULT_SCENE;"),
            ("the lever", "std::env::var(\"MERCS_BAY_SCENE\").ok();"),
            (
                "the scene file",
                "include_str!(\"../../assets/bay/mech-bay.scene\");",
            ),
        ];
        for (what, fixture) in forbidden {
            assert!(
                names_the_authored_bay(fixture).is_some(),
                "the guard does not see {what}: {fixture:?}"
            );
        }

        let allowed = [
            (
                "prose about the archive's halls",
                "// both modes are reached by the bay, whose bays are the archive's",
            ),
            (
                "a local of that name",
                "let bay = hangar::assemble();\ndraw(bay.faces);",
            ),
            (
                "a screen's label",
                "muted(ui, \"Select a pilot, then a bay\");",
            ),
            ("an intra-doc link in the crate root", "//! See [`bay`]."),
        ];
        for (what, fixture) in allowed {
            assert_eq!(
                names_the_authored_bay(fixture),
                None,
                "the guard fires on {what}, which is not a path into the module: {fixture:?}"
            );
        }

        assert!(
            reexports_the_authored_bay("pub use crate::bay::Bay;"),
            "a re-export is how an exempt file hands the module on"
        );
        assert!(
            reexports_the_authored_bay("pub(crate) use crate::bay as hall;"),
            "a restricted re-export is still a re-export"
        );
        assert!(
            !reexports_the_authored_bay("use crate::bay::build;"),
            "a private import is not a re-export; the naming rule is what forbids it"
        );

        // The shipped half stops at the test module, which is why the fixtures
        // above may spell what the file may not.
        let file = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hangar/bay/mod.rs"),
        )
        .expect("this file should read");
        assert!(
            shipped_code(&file).len() < file.len(),
            "this file's test module was not cut from its shipped half"
        );
    }
}
