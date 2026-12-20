//! GPU upload of the live preview model: the archive's, or a remade Mech's
//! package where ADR 0043's setting asks for one.
use crate::{
    hangar::MechPreview,
    hardware::{
        Hardware,
        shell_world::{Mesh, ResidentMesh, Vertex, World},
    },
};
use mercs_render::math::Vec3;
use std::collections::BTreeMap;
/// **Whether a face keys against what is behind it**, for a Mech drawn in the
/// shell.
///
/// The same rule `mercs_render::submit::Stage::faces` applies in a world pass,
/// written out here because the shell builds its own GPU meshes and never goes
/// through that stage. One cloud sheet serves both the sky's stacked shells
/// and every Mech's windscreen: the shells key against each other, and a
/// canopy must not key against the hull behind it, because two thirds of the
/// sheet is fully clear and the keyed reading turns the canopy into a hole.
/// The owner flew that in the game on 2026-09-12 and rejected it, and reported
/// the shell's copy of it on 2026-09-20.
///
/// See [`mercs_render::texture::SkyAnimation::keyed`].
pub fn keys_against_the_hull(channel: u16, texture: &mercs_render::texture::Texture) -> bool {
    texture.carries_alpha() && channel != mercs_render::texture::ANIMATED_SKY_CHANNEL
}

/// **How a Mech's face is finished in the shell**, which is also how its
/// vertices are grouped: two faces cannot share a mesh unless they share all
/// three of an image, a keying and a material.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Finish {
    /// An alpha cutout: the sheet's clear texels are holes, which is what a
    /// keyed image asks for and what the shader's `texel.a < 0.5` gives it.
    Keyed,
    /// Plain hull, drawn as its sheet is.
    Solid,
    /// The windscreen. See [`canopy_material`].
    Canopy,
}
impl Finish {
    pub fn of(channel: u16, texture: &mercs_render::texture::Texture) -> Self {
        if channel == mercs_render::texture::ANIMATED_SKY_CHANNEL {
            Self::Canopy
        } else if keys_against_the_hull(channel, texture) {
            Self::Keyed
        } else {
            Self::Solid
        }
    }
}

/// **What a Mech's canopy is made of in the shell: dark glass, not cloud.**
///
/// A deliberate divergence, and only here. In the game the windscreen is the
/// sky's own cloud sheet, scrolled and turned by the camera, and a reflection
/// that moves is what makes it read as glass. A Mech on a stand in a hangar
/// is not moving through a sky, so the same sheet held still reads as a flat
/// cracked patch — which is what the owner saw on 2026-09-20, having asked for
/// something "shiny and reflective, like a set of oakleys, without any
/// transparency".
///
/// So the shell drops the sheet for these faces and gives them a material the
/// room's own reflection probe can work with: a dark tint, nearly smooth, and
/// metallic enough that almost nothing diffuse survives. What is then seen is
/// the probe, the key light's highlight, and a Fresnel rim at grazing angles.
/// The game is untouched and still draws the authored sheet.
fn canopy_material() -> crate::hardware::shell_world::textures::Material {
    use crate::hardware::shell_world::textures::{Material, Pixels};
    Material {
        // **Not a diffuse colour**, which is the trap here: with `metallic`
        // this high the shader's `f0` is `mix(0.04, base, metallic)`, so this
        // is the *tint of the reflection*. A first attempt used a near-black
        // 26/255, which is about 1% linear, and the lens reflected nothing --
        // it came out as a black hole in the head, the very thing the keying
        // fix was for. A cool grey at roughly a third linear gives dark glass
        // that still carries the room.
        base: Pixels::constant([140, 150, 168, 255], true),
        // Occlusion 1, roughness 0.10, metallic 0.90. A little roughness picks
        // a blurrier mip of the probe, which keeps a lamp from reflecting as a
        // single hard pixel; the rooms are mostly dark with bright fixtures.
        orm: Pixels::constant([255, 26, 230, 255], false),
        ..Material::simple(None)
    }
}

pub struct Model {
    pub meshes: Vec<ResidentMesh>,
    pub height: f32,
    /// Across the stand, metres at scale 1. The Dropship's row trims a Mech
    /// by this, since a chassis wider than the gap merges with its neighbour.
    pub width: f32,
    pub radius: f32,
    /// Where a welder works on it, and which way the sparks fly, in model
    /// space. See [`weld_site`].
    pub weld: ([f32; 3], [f32; 3]),
}

/// The configuration's leg sections, left and right (`SECTION_NAMES`).
const LEGS: [u8; 2] = [6, 7];

/// **Where a welder works on a Mech**, in model space (metres at scale 1,
/// +Y its front, +Z up), and the way its sparks spray.
///
/// The owner's placement of 2026-09-24: on the far side of the leg that is
/// not on the camera's left. A garage turns a Mech's -X to the camera's
/// right, so that is the leg whose points lie furthest to -X. The weld is on
/// that leg's outer side, a little behind its middle so the leg hides the
/// torch, at the height of its knee, and the sparks fly outward and a little
/// toward the camera. Measured from the leg's own sections, because legs sit
/// at different spreads on different chassis; a Mech whose legs carry no
/// sections is worked on at a third of its width.
pub fn weld_site(
    points: impl Iterator<Item = (Option<u8>, [f32; 3])>,
    width: f32,
    height: f32,
) -> ([f32; 3], [f32; 3]) {
    let mut legs = [([f32::MAX; 3], [f32::MIN; 3], [0f32; 3], 0usize); 2];
    for (section, p) in points {
        let Some(leg) = section.and_then(|s| LEGS.iter().position(|&l| l == s)) else {
            continue;
        };
        let (lo, hi, sum, n) = &mut legs[leg];
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
            sum[i] += p[i];
        }
        *n += 1;
    }
    let outward = {
        let d = [-1., 0.35, 0.15f32];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d.map(|x| x / l)
    };
    let far = legs
        .iter()
        .filter(|l| l.3 > 0)
        .min_by(|a, b| (a.2[0] / a.3 as f32).total_cmp(&(b.2[0] / b.3 as f32)));
    let point = match far {
        Some((lo, hi, sum, n)) => [
            lo[0] - 0.05,
            sum[1] / *n as f32 - 0.15,
            lo[2] + (hi[2] - lo[2]) * 0.45,
        ],
        None => [-width / 3., -0.15, height * 0.2],
    };
    (point, outward)
}
impl Model {
    pub fn check_clearance(&self) -> Result<(), String> {
        if self.height > 18. || self.radius > 9. {
            Err(format!(
                "Mech exceeds roster stand: {:.2} m high, {:.2} m rotation radius",
                self.height, self.radius
            ))
        } else {
            Ok(())
        }
    }
    pub fn upload(
        world: &World,
        h: &Hardware,
        preview: &MechPreview,
        selectable: bool,
    ) -> Result<Self, String> {
        if let Some(remade) = preview.remade() {
            return Self::upload_remade(world, h, remade, selectable);
        }
        let (faces, sections, textures) = preview.shell_geometry();
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for f in faces {
            for p in &f.positions[..f.corners] {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(v);
                    hi[i] = hi[i].max(v);
                }
            }
        }
        if faces.is_empty() {
            return Err("empty live model".into());
        }
        let centre = [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5];
        let local = |p: &mercs_render::math::Vec3| {
            [
                (p.x - centre[0]) / 100.,
                -(p.z - centre[2]) / 100.,
                (p.y - centre[1]) / 100.,
            ]
        };
        let weld = weld_site(
            faces
                .iter()
                .zip(sections)
                .flat_map(|(f, s)| f.positions[..f.corners].iter().map(move |p| (*s, local(p)))),
            (hi[0] - lo[0]) / 100.,
            (hi[1] - lo[1]) / 100.,
        );
        // Keyed by the image **and** by the finish, because one cloud sheet
        // serves both a Mech's windscreen and anything else drawn from it, and
        // the three finishes want three different materials. See [`Finish`].
        let mut groups: BTreeMap<(Option<usize>, Finish), Mesh> = BTreeMap::new();
        for (f, section) in faces.iter().zip(sections) {
            let points: Vec<_> = f.positions[..f.corners]
                .iter()
                .map(|p| {
                    Vec3::new(
                        (p.x - centre[0]) / 100.,
                        -(p.z - centre[2]) / 100.,
                        (p.y - centre[1]) / 100.,
                    )
                })
                .collect();
            if points.len() < 3 {
                continue;
            }
            let normal = points[1]
                .minus(points[0])
                .cross(points[2].minus(points[0]))
                .normalised();
            if normal.length() < 0.01 {
                continue;
            }
            let mut uv = f.texels[..f.corners].to_vec();
            let mut finish = Finish::Solid;
            if let Some(i) = f.image {
                finish = Finish::of(f.channel, &textures[i]);
                if !f.texels_normalised {
                    mercs_render::texture::normalise_face(
                        &textures[i],
                        f.channel,
                        // Not keyed, which is what a windscreen wants and what
                        // the world pass hands it. The scroll and the heading
                        // are zero because a Mech on a stand is not moving
                        // through a sky; what matters here is the keying.
                        mercs_render::texture::SkyAnimation::reflecting([0., 0.], 0.),
                        &mut uv,
                    );
                }
            }
            let mesh = groups.entry((f.image, finish)).or_insert(Mesh {
                vertices: vec![],
                indices: vec![],
            });
            let start = mesh.vertices.len() as u32;
            for (p, uv) in points.iter().zip(uv) {
                mesh.vertices.push(Vertex {
                    position: [p.x, p.y, p.z],
                    normal: [normal.x, normal.y, normal.z],
                    // A canopy takes the material's own tint rather than the
                    // chassis paint it is authored with, so every Mech's
                    // glass reads the same.
                    colour: if finish == Finish::Canopy {
                        [1., 1., 1., 0.]
                    } else {
                        [
                            f32::from(f.albedo[0]) / 255.,
                            f32::from(f.albedo[1]) / 255.,
                            f32::from(f.albedo[2]) / 255.,
                            0.,
                        ]
                    },
                    uv,
                    section: if selectable {
                        section.map_or(255, u32::from)
                    } else {
                        255
                    },
                });
            }
            for i in 1..points.len() - 1 {
                mesh.indices
                    .extend([start, start + i as u32, start + i as u32 + 1]);
            }
        }
        let mut meshes = Vec::new();
        for ((index, finish), mesh) in groups {
            if mesh.indices.is_empty() {
                continue;
            }
            if finish == Finish::Canopy {
                meshes.push(world.upload_material(h, &mesh, &canopy_material())?);
                continue;
            }
            let image = index.map(|i| {
                let t = &textures[i];
                // A face that does not key is uploaded solid, whatever its
                // sheet says: the shader's cutout is the only alpha this
                // pipeline has.
                let alpha = finish == Finish::Keyed;
                image::RgbaImage::from_raw(
                    t.width as u32,
                    t.height as u32,
                    t.texels
                        .iter()
                        .flat_map(|p| {
                            [
                                p[0],
                                p[1],
                                p[2],
                                if alpha {
                                    mercs_render::texture::device_alpha(p[3])
                                } else {
                                    255
                                },
                            ]
                        })
                        .collect(),
                )
                .unwrap()
            });
            meshes.push(world.upload(h, &mesh, image.as_ref())?);
        }
        Ok(Self {
            meshes,
            height: (hi[1] - lo[1]) / 100.,
            width: (hi[0] - lo[0]) / 100.,
            radius: faces
                .iter()
                .flat_map(|f| &f.positions[..f.corners])
                .map(|p| ((p.x - centre[0]).powi(2) + (p.z - centre[2]).powi(2)).sqrt() / 100.)
                .fold(0., f32::max),
            weld,
        })
    }
}

/// **How many triangles of `preview` carry each section** (0 to 7, then
/// the untagged at 8), as the room and the studio upload it: the remade
/// Mech's parts (not the cockpit's), else the archive's faces. For the
/// instruments, which ask whether a section the picture never shows is
/// tagged at all.
#[must_use]
pub fn section_census(preview: &MechPreview) -> [usize; 9] {
    let mut counts = [0; 9];
    let slot = |section: &Option<u8>| section.map_or(8, |s| usize::from(s).min(8));
    if let Some(remade) = preview.remade() {
        for (part, section) in remade
            .mech
            .package
            .parts
            .iter()
            .zip(&remade.sections)
            .filter(|(part, _)| !part.cockpit)
        {
            counts[slot(section)] += part.indices.len() / 3;
        }
    } else {
        let (faces, sections, _) = preview.shell_geometry();
        for (face, section) in faces.iter().zip(sections) {
            counts[slot(section)] += face.corners.saturating_sub(2);
        }
    }
    counts
}

impl Model {
    /// **A remade Mech's upload** (ADR 0043): its armour as one mesh wearing
    /// the dressed albedo, the package's normal map and its ORM, and its glass
    /// as another wearing [`canopy_material`], the shell's approved glass (the
    /// mission's sky-reflecting glass belongs to missions, where there is a
    /// sky). Centred, scaled and turned exactly as [`Model::upload`] turns the
    /// archive's, so stands, cameras and picking are unchanged.
    fn upload_remade(
        world: &World,
        h: &Hardware,
        remade: &crate::hangar::RemadePreview,
        selectable: bool,
    ) -> Result<Self, String> {
        use crate::hardware::shell_world::textures::{Material, Pixels};
        let package = &remade.mech.package;
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in package
            .parts
            .iter()
            .filter(|part| !part.cockpit)
            .flat_map(|part| &part.positions)
        {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        if lo[0] > hi[0] {
            return Err("empty remade model".into());
        }
        let centre = [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5];
        let local = |p: &[f32; 3]| {
            [
                (p[0] - centre[0]) / 100.,
                -(p[2] - centre[2]) / 100.,
                (p[1] - centre[1]) / 100.,
            ]
        };
        let turn = |n: &[f32; 3]| [n[0], -n[2], n[1]];
        let weld = weld_site(
            package
                .parts
                .iter()
                .zip(&remade.sections)
                .flat_map(|(part, s)| part.positions.iter().map(move |p| (*s, local(p)))),
            (hi[0] - lo[0]) / 100.,
            (hi[1] - lo[1]) / 100.,
        );
        let (mut armour, mut glass) = (
            Mesh {
                vertices: vec![],
                indices: vec![],
            },
            Mesh {
                vertices: vec![],
                indices: vec![],
            },
        );
        // The windscreen's coating tints what the canopy reflects: the
        // canopy's base is its reflection's tint (`canopy_material`), and the
        // vertex colour multiplies it. Clear leaves it as it was.
        let [r, g, b] = remade.mech.dress.bay_tint();
        // Not the cockpit variants: drawn from the cockpit alone.
        for (part, section) in package
            .parts
            .iter()
            .zip(&remade.sections)
            .filter(|(part, _)| !part.cockpit)
        {
            let mesh = if part.glass { &mut glass } else { &mut armour };
            let start = mesh.vertices.len() as u32;
            let colour = if part.glass {
                [r, g, b, 0.]
            } else {
                [1., 1., 1., 0.]
            };
            for ((p, n), uv) in part.positions.iter().zip(&part.normals).zip(&part.uvs) {
                mesh.vertices.push(Vertex {
                    position: local(p),
                    normal: turn(n),
                    colour,
                    uv: *uv,
                    section: if selectable {
                        section.map_or(255, u32::from)
                    } else {
                        255
                    },
                });
            }
            mesh.indices.extend(part.indices.iter().map(|i| start + i));
        }
        let mut meshes = Vec::new();
        if !armour.indices.is_empty() {
            meshes.push(world.upload_material(
                h,
                &armour,
                &Material {
                    base: Pixels::rgba(remade.mech.albedo(), true),
                    normal: Pixels::rgba(&package.normal, false),
                    orm: Pixels::rgba(&package.orm, false),
                    ..Material::simple(None)
                },
            )?);
        }
        if !glass.indices.is_empty() {
            meshes.push(world.upload_material(h, &glass, &canopy_material())?);
        }
        let positions = package.parts.iter().flat_map(|part| &part.positions);
        Ok(Self {
            meshes,
            height: (hi[1] - lo[1]) / 100.,
            width: (hi[0] - lo[0]) / 100.,
            radius: positions
                .map(|p| ((p[0] - centre[0]).powi(2) + (p[2] - centre[2]).powi(2)).sqrt() / 100.)
                .fold(0., f32::max),
            weld,
        })
    }
}

#[cfg(test)]
mod weld_tests {
    use super::*;

    /// **The weld is on the outer side of the leg furthest to -X**, a little
    /// behind its middle, at its knee; without legs, a third of the width
    /// across.
    #[test]
    fn the_weld_is_beside_the_far_leg() {
        let mut points = Vec::new();
        for (section, x) in [(6u8, 1.0f32), (7, -1.0)] {
            for dx in [-0.4, 0.4] {
                for y in [-0.3, 0.3] {
                    for z in [0.0, 4.0] {
                        points.push((Some(section), [x + dx, y, z]));
                    }
                }
            }
        }
        points.push((Some(1), [-5., 0., 8.]));
        let (point, outward) = weld_site(points.into_iter(), 6., 10.);
        assert!((point[0] - -1.45).abs() < 1e-5, "{point:?}");
        assert!((point[1] - -0.15).abs() < 1e-5);
        assert!((point[2] - 1.8).abs() < 1e-5);
        assert!(outward[0] < -0.9 && outward[1] > 0.);
        let (point, _) = weld_site(std::iter::empty(), 6., 10.);
        assert_eq!(point, [-2., -0.15, 2.]);
    }
}

#[cfg(test)]
mod canopy_tests {
    use super::*;
    use mercs_render::texture::ANIMATED_SKY_CHANNEL;

    /// **The canopy is the sky channel, it carries alpha, and it must not
    /// key.** A measurement first: this is the mechanism behind the owner's
    /// report that a Mech's cockpit glass in the shell shows the inside of the
    /// Mech through it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_shell_canopy_does_not_key_against_the_hull() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let chassis: std::collections::BTreeSet<_> = crate::assembly::spawnable_mechs(&bytes)
            .into_iter()
            .map(|m| m.chassis)
            .collect();
        let (mut with_canopy, mut clear_fraction, mut examined) = (0, 0.0_f64, 0);
        let mut still_keying = Vec::new();
        for name in &chassis {
            let Some(preview) = MechPreview::build(&bytes, name) else {
                continue;
            };
            let (faces, _, textures) = preview.shell_geometry();
            let canopy: Vec<_> = faces
                .iter()
                .filter(|f| f.channel == ANIMATED_SKY_CHANNEL)
                .collect();
            if canopy.is_empty() {
                continue;
            }
            with_canopy += 1;
            for face in canopy {
                let Some(i) = face.image else { continue };
                examined += 1;
                let texture = &textures[i];
                // The sheet is mostly clear: that is why keying makes a hole.
                let clear = texture.texels.iter().filter(|p| p[3] == 0).count();
                clear_fraction += clear as f64 / texture.texels.len().max(1) as f64;
                if keys_against_the_hull(face.channel, texture) {
                    still_keying.push(name.clone());
                }
                // And it is given glass rather than the sheet it is authored
                // with, which is what stops it reading as cracked plating.
                assert_eq!(
                    Finish::of(face.channel, texture),
                    Finish::Canopy,
                    "{name} canopy face took the wrong finish"
                );
            }
        }
        println!(
            "{with_canopy} chassis carry a canopy, {examined} canopy faces bound to an image,              the sheet {:.0}% clear on average",
            100. * clear_fraction / f64::from(examined.max(1))
        );
        assert!(with_canopy >= 50, "only {with_canopy} chassis had a canopy");
        still_keying.sort();
        still_keying.dedup();
        assert!(
            still_keying.is_empty(),
            "these key against the hull: {still_keying:?}"
        );
    }
}
