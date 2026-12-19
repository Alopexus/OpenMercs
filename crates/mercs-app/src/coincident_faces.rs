//! **One surface where a resource included again lays a sheet over its own
//! earlier copy** (a correction, both presets, drawing only).
//!
//! `med1scn1`'s roads round the clinic are one sheet, `TL1IVARD`, a flat
//! strip of `ASPHALT0` with a bend, laid by `MED1ARE8`, which the scene
//! includes four times under four transforms to make a square of streets
//! (all four under authored key 0). Where two
//! copies cross they lie in one plane over each other, the same image under
//! two texel mappings: four squares of 32.5 m by 13 to 32.5 m by the clinic,
//! and the two eastern copies' long north-south legs along 1.7 km. Both
//! original builds' depth buffers are 16-bit and compare `LESSEQUAL`, so a
//! tie resolves by draw order, stably; this project's finer buffer resolves
//! it by rounding, pixel by pixel, and the pavement shimmers as the eye
//! moves (both presets: the faces are the archive's, and Enhanced draws them
//! as Classic does). `buz1scn1`'s mesa top had the same fault between
//! different sheets and is mended by [`crate::buz1_mesa::clip_overlaps`];
//! this is the same cut for a model laid over another copy of itself.
//!
//! [`clip`]: where a scene includes one resource more than once, the first
//! inclusion's sheets are drawn whole, and every upward flat face of a
//! later inclusion's copy of **the same sheet** that shares its plane and
//! its surface (class and channel) with a face laid before it is replaced,
//! in the drawn faces alone, by the pieces those leave uncovered ([`Laid`]
//! is carried across the world's resources). Which copy the original's tie
//! shows is not read: this draws the first one laid, the face already in
//! the world's list when the next is assembled.
//! Each piece is cut within one triangle of the face's fan, so its texel
//! pairs are that triangle's mapping at its corners. The triangles the
//! support and the colliders are built from are left as they were, so
//! nothing the simulation reads moves and no recording changes.
//!
//! **What is left alone**: anything but a terrain sheet (a kind-5
//! placement, which nothing destroys), so no static's face is ever cut by a
//! face that may later be hidden; a sheet a path task moves or that hangs
//! from another; a model with parts (a wreck); two different models in one
//! plane, which may be a marking laid over a road on purpose; and copies
//! one inclusion lays itself. That last leaves `bet1scn1` to `bet5scn1`'s
//! city blocks as authored: `TL1CBLOK`'s kerb (`STREET00`) and road
//! (`STREET01`) faces overlap their neighbours' by 0.9 to 19.5 m2 at fifteen
//! places a scene, and the Enhanced city's kerbs, props and roof tiers are
//! read off those faces, so cutting them would move what the owner has
//! approved and what the roof tiers' collision stands on. [`Coincident::Authored`]
//! (`MERCS_WORLD_COINCIDENT=authored`) draws both, as authored: the control.

use std::collections::HashMap;

use mercs_assets::mesh::{MeshFace, MeshVertex};
use mercs_assets::scene::AssembledScene;

use crate::buz1_mesa::{LEAST_OVERLAP, UP, area2, cut_fan, face_pieces, overlap2};

/// **What a model laid over another copy of itself draws** where the two
/// coincide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Coincident {
    /// One surface: the first copy's (the correction, both presets).
    #[default]
    OneSurface,
    /// Both faces, as authored, shimmering under this project's depth
    /// buffer: the control.
    Authored,
}

/// **What [`clip`] did to one world**, for the load log and the tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    /// The faces cut, the pieces drawn in their place, and the area no
    /// longer drawn twice, square metres.
    pub clipped: usize,
    pub pieces: usize,
    pub hidden_m2: f64,
    /// Each model cut, as `RESOURCE POLY`, once.
    pub models: Vec<String>,
}

impl Applied {
    /// The load log's line, or `None` where nothing was cut.
    #[must_use]
    pub fn report(&self) -> Option<String> {
        (self.clipped > 0).then(|| {
            format!(
                "world repairs: {} faces of a sheet a resource included again lays over its own earlier copy drawn as one surface ({} pieces, {:.0} m2 no longer drawn twice: {}; MERCS_WORLD_COINCIDENT=authored draws both)",
                self.clipped,
                self.pieces,
                self.hidden_m2,
                self.models.join(", ")
            )
        })
    }
}

/// One upward flat face of a placed copy: its index, its surface word, its
/// height and its corners counter-clockwise in `(x, z)`.
struct Flat {
    face: usize,
    surface: u16,
    y: f32,
    ccw: Vec<[f64; 2]>,
}

/// The upward faces of `instance` that lie flat at one height.
fn flat_faces(assembled: &AssembledScene, instance: usize) -> Vec<Flat> {
    let inst = &assembled.instances[instance];
    let mut out = Vec::new();
    for (index, face) in inst.faces.iter().enumerate() {
        let corners: Vec<&MeshVertex> = face
            .live_indices()
            .iter()
            .filter_map(|&i| inst.vertices.get(i as usize))
            .collect();
        if corners.len() < 3 || corners.len() != face.corners {
            continue;
        }
        let y = corners[0].y;
        if corners.iter().any(|c| (c.y - y).abs() > 0.5) {
            continue;
        }
        let [a, b, c] = face.normal_corners.map(usize::from);
        let (a, b, c) = if a.max(b).max(c) < corners.len() {
            (a, b, c)
        } else {
            (0, 1, 2)
        };
        let (p, q, r) = (corners[a], corners[b], corners[c]);
        let ny = f64::from(q.z - p.z) * f64::from(r.x - p.x)
            - f64::from(q.x - p.x) * f64::from(r.z - p.z);
        if ny * UP <= 0.0 {
            continue;
        }
        let mut ccw: Vec<[f64; 2]> = corners
            .iter()
            .map(|c| [f64::from(c.x), f64::from(c.z)])
            .collect();
        if area2(&ccw) < 0.0 {
            ccw.reverse();
        }
        out.push(Flat {
            face: index,
            surface: face.surface_word,
            y,
            ccw,
        });
    }
    out
}

/// **What the world has laid so far**, by resource and model: each upward
/// flat face of every eligible copy already assembled (its inclusion,
/// surface, height and corners), whole as authored, for the copies a later
/// inclusion of the same resource lays to be cut by. Carried across a
/// world's resources, because a resource included twice lays its sheets
/// twice (`med1scn1`'s `MED1ARE8`, four times).
#[derive(Debug, Default)]
pub struct Laid {
    /// By resource (upper-cased) and model: each face's inclusion (the
    /// resource's place in the closure), surface, height and corners.
    by_model: HashMap<(String, i16), Vec<LaidFace>>,
}

/// One face [`Laid`] holds: the inclusion that laid it, its surface word,
/// its height and its corners counter-clockwise in `(x, z)`.
#[derive(Debug)]
struct LaidFace {
    inclusion: usize,
    surface: u16,
    y: f32,
    ccw: Vec<[f64; 2]>,
}

/// **One surface where a resource included again lays a sheet over its
/// own earlier copy** ([`Coincident::OneSurface`]), for `inclusion` (the
/// resource's place in the closure) of `resource`'s `assembled` scene: each
/// upward flat face of an `eligible` instance (a terrain sheet standing on
/// its own, moved by no task; a wreck's parts are never cut) that shares
/// its plane and its surface with a face an earlier inclusion of the same
/// resource laid with the same model ([`Laid`]) is replaced, in the drawn
/// faces alone, by the pieces those leave uncovered; then the instance's
/// faces, whole, join `laid`. `name_of` names a model for the log.
pub fn clip(
    assembled: &mut AssembledScene,
    eligible: &[bool],
    resource: &str,
    inclusion: usize,
    name_of: impl Fn(i16) -> Option<String>,
    laid: &mut Laid,
    applied: &mut Applied,
) {
    for i in 0..assembled.instances.len() {
        if !eligible.get(i).copied().unwrap_or(false) || !assembled.instances[i].parts.is_empty() {
            continue;
        }
        let model = assembled.instances[i].geometry_id;
        let key = (resource.to_ascii_uppercase(), model);
        let flats = flat_faces(assembled, i);
        let mut replace: HashMap<usize, Vec<MeshFace>> = HashMap::new();
        if let Some(before) = laid.by_model.get(&key) {
            for face in &flats {
                let over: Vec<&[[f64; 2]]> = before
                    .iter()
                    .filter(|w| {
                        w.inclusion < inclusion
                            && w.surface == face.surface
                            && (w.y - face.y).abs() <= 0.5
                    })
                    .filter(|w| overlap2(&face.ccw, &w.ccw) > 2.0 * LEAST_OVERLAP)
                    .map(|w| w.ccw.as_slice())
                    .collect();
                if over.is_empty() {
                    continue;
                }
                let inst = &mut assembled.instances[i];
                let original = inst.faces[face.face];
                let (pieces, kept_area2) =
                    cut_fan(&mut inst.vertices, original.live_indices(), face.y, &over);
                let pieces = face_pieces(original, &pieces);
                applied.clipped += 1;
                applied.pieces += pieces.len();
                applied.hidden_m2 += (area2(&face.ccw) - kept_area2) / 2.0 / 10_000.0;
                replace.insert(face.face, pieces);
            }
        }
        if !replace.is_empty() {
            let label = format!(
                "{} {}",
                resource.to_ascii_uppercase(),
                name_of(model).unwrap_or_else(|| format!("#{model}"))
            );
            if !applied.models.contains(&label) {
                applied.models.push(label);
            }
            let inst = &mut assembled.instances[i];
            let old = std::mem::take(&mut inst.faces);
            for (index, face) in old.into_iter().enumerate() {
                match replace.remove(&index) {
                    Some(pieces) => inst.faces.extend(pieces),
                    None => inst.faces.push(face),
                }
            }
        }
        laid.by_model
            .entry(key)
            .or_default()
            .extend(flats.into_iter().map(|face| LaidFace {
                inclusion,
                surface: face.surface,
                y: face.y,
                ccw: face.ccw,
            }));
    }
}

/// **Two drawn faces in one plane over each other**, as a world draws
/// them: each pair of upward flat faces of `faces` with one surface (the
/// same channel and image), within half a unit of one height, sharing more
/// than [`LEAST_OVERLAP`] of area, by their places in `faces` and the area
/// shared in square metres. The census's and the tests' measure, read off
/// the world's own drawn faces, independent of [`clip`].
#[must_use]
pub fn coinciding(faces: &[mercs_render::raster::Face]) -> Vec<(usize, usize, f64)> {
    struct Seen {
        index: usize,
        y: f32,
        key: (u16, Option<usize>),
        ccw: Vec<[f64; 2]>,
        lo: [f64; 2],
        hi: [f64; 2],
    }
    let mut seen: Vec<Seen> = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        let corners = &face.positions[..face.corners.min(face.positions.len())];
        if corners.len() < 3 {
            continue;
        }
        let y = corners[0].y;
        if corners.iter().any(|c| (c.y - y).abs() > 0.5) {
            continue;
        }
        // Upward in the scene's frame, as `clip` reads it.
        let up = {
            let (p, q, r) = (corners[0], corners[1], corners[2]);
            f64::from(q.z - p.z) * f64::from(r.x - p.x)
                - f64::from(q.x - p.x) * f64::from(r.z - p.z)
        };
        if up * UP <= 0.0 {
            continue;
        }
        let mut ccw: Vec<[f64; 2]> = corners
            .iter()
            .map(|c| [f64::from(c.x), f64::from(c.z)])
            .collect();
        if area2(&ccw) < 0.0 {
            ccw.reverse();
        }
        if area2(&ccw) < 2.0 * LEAST_OVERLAP {
            continue;
        }
        let lo = [
            ccw.iter().map(|p| p[0]).fold(f64::MAX, f64::min),
            ccw.iter().map(|p| p[1]).fold(f64::MAX, f64::min),
        ];
        let hi = [
            ccw.iter().map(|p| p[0]).fold(f64::MIN, f64::max),
            ccw.iter().map(|p| p[1]).fold(f64::MIN, f64::max),
        ];
        seen.push(Seen {
            index,
            y,
            key: (face.channel, face.image),
            ccw,
            lo,
            hi,
        });
    }
    seen.sort_by(|a, b| a.lo[0].total_cmp(&b.lo[0]));
    let mut out = Vec::new();
    for (k, a) in seen.iter().enumerate() {
        for b in &seen[k + 1..] {
            if b.lo[0] >= a.hi[0] {
                break;
            }
            if a.key != b.key || (a.y - b.y).abs() > 0.5 || b.lo[1] >= a.hi[1] || b.hi[1] <= a.lo[1]
            {
                continue;
            }
            let shared = overlap2(&a.ccw, &b.ccw);
            if shared > 2.0 * LEAST_OVERLAP {
                let (first, second) = (a.index.min(b.index), a.index.max(b.index));
                out.push((first, second, shared / 2.0 / 10_000.0));
            }
        }
    }
    out.sort_by_key(|&(a, b, _)| (a, b));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_assets::scene::{SCENE_BASIS, SceneInstance};

    /// A flat quad at height 0, facing up in the scene's frame, from
    /// `x0..x1` and `z0..z1`, its texels its corners' places over ten.
    fn quad(
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
        geometry_id: i16,
        placement: usize,
    ) -> SceneInstance {
        let corner = |x: f32, z: f32| MeshVertex {
            x,
            y: 0.0,
            z,
            texel_u: (x / 10.0) as i16,
            texel_v: (z / 10.0) as i16,
        };
        let vertices = vec![
            corner(x0, z0),
            corner(x0, z1),
            corner(x1, z1),
            corner(x1, z0),
        ];
        let mut face = MeshFace {
            indices: [0; mercs_assets::mesh::MAX_FACE_INDICES],
            corners: 4,
            surface_word: 0x51E3,
            class: mercs_formats::poly::SurfaceClass::Class5,
            biased_channel: 0x1E3,
            normal_corners: [0, 1, 2],
        };
        face.indices[..4].copy_from_slice(&[0, 1, 2, 3]);
        SceneInstance {
            placement,
            geometry_id,
            vertices,
            triangles: Vec::new(),
            faces: vec![face],
            build_scale: [1.0; 3],
            anisotropic: false,
            parts: Vec::new(),
        }
    }

    fn scene(instances: Vec<SceneInstance>) -> AssembledScene {
        AssembledScene {
            instances,
            skipped: Vec::new(),
            basis: SCENE_BASIS,
        }
    }

    fn drawn_area(instance: &SceneInstance) -> f64 {
        instance
            .faces
            .iter()
            .map(|f| {
                let ccw: Vec<[f64; 2]> = f
                    .live_indices()
                    .iter()
                    .map(|&i| {
                        let v = instance.vertices[i as usize];
                        [f64::from(v.x), f64::from(v.z)]
                    })
                    .collect();
                area2(&ccw).abs() / 2.0
            })
            .sum()
    }

    /// **A resource included twice** lays its strip twice, crossing: the
    /// first inclusion's is whole, the second's is cut to what the first
    /// leaves, and between them they draw only where they did.
    #[test]
    fn a_resource_included_again_draws_one_surface() {
        let mut first = scene(vec![quad(0.0, 10_000.0, 0.0, 3_000.0, 7, 0)]);
        let mut second = scene(vec![quad(4_000.0, 7_000.0, -5_000.0, 8_000.0, 7, 0)]);
        assert!(
            flat_faces(&first, 0).len() == 1 && flat_faces(&second, 0).len() == 1,
            "the quads face up"
        );
        let (mut laid, mut applied) = (Laid::default(), Applied::default());
        let road = |_| Some("ROAD".to_owned());
        clip(&mut first, &[true], "res", 3, road, &mut laid, &mut applied);
        assert_eq!(applied.clipped, 0, "nothing laid before the first");
        clip(
            &mut second,
            &[true],
            "RES",
            5,
            road,
            &mut laid,
            &mut applied,
        );
        assert_eq!(applied.clipped, 1);
        assert!(applied.pieces >= 2);
        // 3,000 by 3,000 units no longer drawn twice: 900 m2.
        assert!(
            (applied.hidden_m2 - 900.0).abs() < 1e-6,
            "{}",
            applied.hidden_m2
        );
        assert!((drawn_area(&first.instances[0]) - 30_000_000.0).abs() < 1.0);
        assert!((drawn_area(&second.instances[0]) - (39_000_000.0 - 9_000_000.0)).abs() < 1.0);
        assert_eq!(applied.models, vec!["RES ROAD".to_owned()]);
        assert!(
            applied
                .report()
                .is_some_and(|line| line.contains("RES ROAD"))
        );
    }

    /// The limits: copies one inclusion lays itself (the city blocks),
    /// copies two different resources lay, two different models, a copy not
    /// eligible (not a sheet, moved by a task, or hung from another), and a
    /// copy in another plane are each left whole.
    #[test]
    fn other_coincidences_are_left_alone() {
        let a = || quad(0.0, 10_000.0, 0.0, 3_000.0, 7, 0);
        let b = || quad(4_000.0, 7_000.0, -5_000.0, 8_000.0, 7, 1);
        let mut applied = Applied::default();

        let mut one = scene(vec![a(), b()]);
        clip(
            &mut one,
            &[true, true],
            "res",
            0,
            |_| None,
            &mut Laid::default(),
            &mut applied,
        );
        assert_eq!(applied.clipped, 0, "one inclusion's own copies");

        let mut laid = Laid::default();
        clip(
            &mut scene(vec![a()]),
            &[true],
            "one",
            0,
            |_| None,
            &mut laid,
            &mut applied,
        );
        clip(
            &mut scene(vec![b()]),
            &[true],
            "two",
            1,
            |_| None,
            &mut laid,
            &mut applied,
        );
        assert_eq!(applied.clipped, 0, "two resources");

        let mut laid = Laid::default();
        let mut other = b();
        other.geometry_id = 8;
        clip(
            &mut scene(vec![a()]),
            &[true],
            "res",
            0,
            |_| None,
            &mut laid,
            &mut applied,
        );
        clip(
            &mut scene(vec![other]),
            &[true],
            "res",
            1,
            |_| None,
            &mut laid,
            &mut applied,
        );
        assert_eq!(applied.clipped, 0, "two models");

        let mut laid = Laid::default();
        clip(
            &mut scene(vec![a()]),
            &[true],
            "res",
            0,
            |_| None,
            &mut laid,
            &mut applied,
        );
        clip(
            &mut scene(vec![b()]),
            &[false],
            "res",
            1,
            |_| None,
            &mut laid,
            &mut applied,
        );
        assert_eq!(applied.clipped, 0, "not eligible");

        let mut laid = Laid::default();
        let mut raised = b();
        for v in &mut raised.vertices {
            v.y = 10.0;
        }
        clip(
            &mut scene(vec![a()]),
            &[true],
            "res",
            0,
            |_| None,
            &mut laid,
            &mut applied,
        );
        clip(
            &mut scene(vec![raised]),
            &[true],
            "res",
            1,
            |_| None,
            &mut laid,
            &mut applied,
        );
        assert_eq!(applied.clipped, 0, "another plane");
        assert_eq!(applied.report(), None);
    }

    /// The census's measure sees the crossing as authored and not once cut.
    #[test]
    fn coinciding_reads_the_drawn_faces() {
        let face = |instance: &SceneInstance| {
            let mut f = mercs_render::raster::Face::triangle(
                [mercs_render::math::Vec3::new(0.0, 0.0, 0.0); 3],
                [0, 0, 0],
            );
            let corners: Vec<mercs_render::math::Vec3> = instance.faces[0]
                .live_indices()
                .iter()
                .map(|&i| {
                    let v = instance.vertices[i as usize];
                    mercs_render::math::Vec3::new(v.x, v.y, v.z)
                })
                .collect();
            f.positions[..corners.len()].copy_from_slice(&corners);
            f.corners = corners.len();
            f.channel = 0x1E3;
            f
        };
        let s = scene(vec![
            quad(0.0, 10_000.0, 0.0, 3_000.0, 7, 0),
            quad(4_000.0, 7_000.0, -5_000.0, 8_000.0, 7, 1),
        ]);
        let pairs = coinciding(&[face(&s.instances[0]), face(&s.instances[1])]);
        assert_eq!(pairs.len(), 1);
        assert!((pairs[0].2 - 900.0).abs() < 1e-6, "{pairs:?}");
    }
}
