//! **No hard seam where a face's steep material changes** (T6, wave 5; ADR
//! 0048 section 13). The owner, 2026-10-14, his Q25 of stage 1: "I did
//! notice some very harsh transitions in the terrain textures on lut4scn1
//! though as a result of a sudden incline, so I'd say even at those harsh
//! edges and sudden inclines on the geometry, we should smooth the
//! transition from one floor material to the other so that it's not a
//! sudden ugly swap at the seam line."
//!
//! **What swapped at a line** (T6's diagnosis, `imports/remake/world/t6`,
//! `lut4scn1` under the mask channel): an archive face takes the steep
//! material by its own flat normal, so its weight is one value over the
//! whole face, and the next face's another: on `lut4scn1`'s valley faces
//! (Luthien's band, 15-30°) a face at 0.7 of the stone sits against faces at
//! 0.25 and 0, edge to edge, and a face's foot against the floor's 0. The
//! remade sheets already take their weight from smooth corner normals, and
//! the relief ground from its corners' slopes, so on them the weight
//! changes across a triangle, not at its edge.
//!
//! **The rule**: each corner of an archive face carries the **steepness of
//! every face that meets there**, `|n_y|` averaged by area over the faces of
//! its chunk that share the corner's position, and a corner on the floor's
//! plane averages that with the floor's 1. An edge's steepness is the mean
//! of its two corners', the same seen from either face. A fragment reads its
//! face's own `|n_y|`, and within [`DEFAULT_WIDTH_M`] of an edge of its
//! polygon a share of the edge's growing linearly to all of it at the edge
//! (the edges in reach averaged near a corner; `world.wgsl`'s
//! `face_steepness`), so the steep material changes over that width either
//! side of an edge, not at it, and a face wider than twice it keeps its own
//! in its middle. **25 m since the owner flew T6's 5 m** (2026-10-15: "it's
//! better, but not nearly enough, lets make the blend about 5x more gradual
//! than it currently is"); `MERCS_SLOPE_SEAM_WIDTH=<metres>` sets it for a
//! flight, held to 0.5-200 m. A vertical cliff's foot on
//! the floor reads `0.5`, 60°, past every band, so a cliff still meets the
//! floor in a line; a face at 25° meets it at 18°. The light, the normal
//! maps and the triplanar rock keep the face's own normal; only the choice
//! of material moves. Steepness rather than the normal is averaged, so two
//! faces of a ridge keep their slope over it rather than cancelling to
//! flat.
//!
//! `MERCS_SLOPE_SEAM=hard` keeps each face's own weight (before T6).

use mercs_render::math::Vec3;
use std::collections::HashMap;

/// `MERCS_SLOPE_SEAM=smooth|hard`: see the module's account.
pub const LEVER: &str = "MERCS_SLOPE_SEAM";

/// **A corner that keeps its face's own steepness**: no value a steepness
/// can take, so the shader reads the face's flat normal there.
pub const KEEP: f32 = -1.0;

/// Whether the lever leaves the seams blended: anything but `hard`, `off`,
/// `0` or `false`.
#[must_use]
pub fn smooth(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "hard" | "off" | "0" | "false"
        )
    })
}

/// [`smooth`] as the environment sets it.
#[must_use]
pub fn smooth_in_force() -> bool {
    smooth(std::env::var(LEVER).ok().as_deref())
}

/// `MERCS_SLOPE_SEAM_WIDTH=<metres>`: how far either side of an edge the
/// steep material blends.
pub const WIDTH_LEVER: &str = "MERCS_SLOPE_SEAM_WIDTH";

/// **The blend's width either side of an edge, metres**: five times T6's 5 m
/// (the owner, 2026-10-15).
pub const DEFAULT_WIDTH_M: f32 = 25.0;

/// The width a lever's word names, metres: a number held to 0.5-200, else
/// [`DEFAULT_WIDTH_M`].
#[must_use]
pub fn width(word: Option<&str>) -> f32 {
    word.and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|w| w.is_finite())
        .map_or(DEFAULT_WIDTH_M, |w| w.clamp(0.5, 200.0))
}

/// [`width`] as the environment sets it, in world units (centimetres), as the
/// world shader takes it.
#[must_use]
pub fn width_in_force_units() -> f32 {
    width(std::env::var(WIDTH_LEVER).ok().as_deref()) * 100.0
}

/// A corner's place: its chunk's origin, bit for bit, and its position
/// from it to the hundredth of a unit.
type Key = ([u64; 3], [i64; 3]);

fn key(origin: [f64; 3], local: [f64; 3]) -> Key {
    (
        origin.map(f64::to_bits),
        local.map(|v| (v * 100.0).round() as i64),
    )
}

/// One face as the meshes add it: its chunk's origin, its corners in world
/// units, its normal and whether its corners take the averaged steepness.
#[derive(Clone)]
pub struct FaceIn<'a> {
    pub origin: [f64; 3],
    pub positions: &'a [Vec3],
    pub normal: Vec3,
    pub smoothed: bool,
}

/// **Each corner's steepness for the steep band**, in the order the meshes
/// add the faces' corners: the area-weighted `|n_y|` of the smoothed faces
/// that share its position in its chunk, averaged with 1 where it lies on
/// the floor's plane (`floor_y`, world units, within a hundredth of a unit);
/// [`KEEP`] for a corner of a face that is not smoothed.
#[must_use]
pub fn steepness<'a>(
    faces: impl Iterator<Item = FaceIn<'a>> + Clone,
    floor_y: Option<f32>,
) -> Vec<f32> {
    let mut sums: HashMap<Key, (f64, f64)> = HashMap::new();
    for face in faces.clone().filter(|f| f.smoothed) {
        let area = area_of(face.positions);
        let n = [face.normal.x, face.normal.y, face.normal.z].map(f64::from);
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(area > 0.0 && length > 0.0) {
            continue;
        }
        let up = (n[1] / length).abs();
        for p in face.positions {
            let sum = sums
                .entry(key(face.origin, local(*p, face.origin)))
                .or_default();
            sum.0 += up * area;
            sum.1 += area;
        }
    }
    let mut out = Vec::new();
    for face in faces {
        for p in face.positions {
            let value = if face.smoothed {
                sums.get(&key(face.origin, local(*p, face.origin))).map_or(
                    KEEP,
                    |(weighted, area)| {
                        let mut up = weighted / area;
                        if floor_y.is_some_and(|y| (p.y - y).abs() <= 0.01) {
                            up = 0.5 * (up + 1.0);
                        }
                        up.clamp(0.0, 1.0) as f32
                    },
                )
            } else {
                KEEP
            };
            out.push(value);
        }
    }
    out
}

fn local(p: Vec3, origin: [f64; 3]) -> [f64; 3] {
    [
        f64::from(p.x) - origin[0],
        f64::from(p.y) - origin[1],
        f64::from(p.z) - origin[2],
    ]
}

/// A polygon's area, from its fan's triangles.
fn area_of(positions: &[Vec3]) -> f64 {
    let p = |i: usize| [positions[i].x, positions[i].y, positions[i].z].map(f64::from);
    let mut sum = [0.0f64; 3];
    for i in 1..positions.len().saturating_sub(1) {
        let (a, b, c) = (p(0), p(i), p(i + 1));
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        sum = [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]];
    }
    0.5 * (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: [[f32; 3]; 3]) -> Vec<Vec3> {
        p.iter().map(|c| Vec3::new(c[0], c[1], c[2])).collect()
    }

    fn face(positions: &[Vec3], normal: [f32; 3]) -> FaceIn<'_> {
        FaceIn {
            origin: [0.0; 3],
            positions,
            normal: Vec3::new(normal[0], normal[1], normal[2]),
            smoothed: true,
        }
    }

    /// **The blend's width** is the owner's 25 m unless the lever names
    /// metres, held to 0.5-200; anything else keeps 25.
    #[test]
    fn the_seam_is_25_metres_unless_the_lever_names_another_width() {
        assert!((DEFAULT_WIDTH_M - 25.0).abs() < f32::EPSILON);
        assert!((width(None) - 25.0).abs() < f32::EPSILON);
        assert!((width(Some(" 5 ")) - 5.0).abs() < f32::EPSILON);
        assert!((width(Some("0.1")) - 0.5).abs() < f32::EPSILON);
        assert!((width(Some("900")) - 200.0).abs() < f32::EPSILON);
        assert!((width(Some("wide")) - 25.0).abs() < f32::EPSILON);
        assert!((width(Some("NaN")) - 25.0).abs() < f32::EPSILON);
    }

    /// Two faces meeting at an edge, one flat and one at 45°: the shared
    /// corners take the area-weighted mean of the two, the others their own
    /// face's, so the steepness changes across each face and is one value on
    /// the edge from both sides.
    #[test]
    fn an_edge_takes_the_mean_of_the_faces_that_meet_there() {
        let flat = v([[0.0, 10.0, 0.0], [100.0, 10.0, 0.0], [0.0, 10.0, 100.0]]);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let steep = v([
            [100.0, 10.0, 0.0],
            [0.0, 10.0, 100.0],
            [100.0, 110.0, 100.0],
        ]);
        let faces = [face(&flat, [0.0, 1.0, 0.0]), face(&steep, [-s, s, 0.0])];
        let out = steepness(faces.into_iter(), None);
        assert_eq!(out.len(), 6);
        assert_eq!(out[0], 1.0, "the flat face's own corner");
        let shared = out[1];
        assert_eq!(out[2], shared);
        assert_eq!(out[3], shared);
        assert_eq!(out[4], shared);
        let (a, b) = (area_of(&flat), area_of(&steep));
        assert!((b / a - 3.0_f64.sqrt()).abs() < 1e-9);
        let expected = (a + 0.5_f64.sqrt() * b) / (a + b);
        assert!((f64::from(shared) - expected).abs() < 1e-6, "{shared}");
        assert!((f64::from(out[5]) - 0.5_f64.sqrt()).abs() < 1e-6);
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn smoothing_follows_the_slopes_and_the_chunks() {
        // a_cliff_s_foot_on_the_floor_averages_with_the_floor
        // A vertical cliff's foot on the floor's plane reads half up: 60°,
        // past every band, so a cliff still meets the floor in a line; its top
        // keeps the cliff's 0.
        {
            let cliff: Vec<Vec3> = [
                [0.0, 0.0, 0.0],
                [100.0, 0.0, 0.0],
                [100.0, 500.0, 0.0],
                [0.0, 500.0, 0.0],
            ]
            .iter()
            .map(|c: &[f32; 3]| Vec3::new(c[0], c[1], c[2]))
            .collect();
            let out = steepness([face(&cliff, [0.0, 0.0, 1.0])].into_iter(), Some(0.0));
            assert_eq!(
                out,
                vec![0.5, 0.5, 0.0, 0.0],
                "a_cliff_s_foot_on_the_floor_averages_with_the_floor"
            );
        }
        // a_ridge_keeps_its_slope_over_the_crest
        // A ridge of two 30° faces keeps 30° over its crest (the normals would
        // cancel to flat there; the steepness does not).
        {
            let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
            let a = v([[0.0, 0.0, 0.0], [0.0, 0.0, 100.0], [100.0, 57.735, 50.0]]);
            let b = v([
                [200.0, 0.0, 0.0],
                [200.0, 0.0, 100.0],
                [100.0, 57.735, 50.0],
            ]);
            let out = steepness(
                [face(&a, [-s, c, 0.0]), face(&b, [s, c, 0.0])].into_iter(),
                None,
            );
            assert!(
                out.iter().all(|v| (v - c).abs() < 1e-5),
                "a_ridge_keeps_its_slope_over_the_crest: {out:?}"
            );
        }
        // unsmoothed_faces_and_other_chunks_stay_apart
        // A face that is not smoothed keeps its own; it adds nothing to its
        // neighbours; another chunk's corner at the same place is another
        // corner.
        {
            let flat = v([[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0]]);
            let wall = v([[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]]);
            let mut kept = face(&wall, [0.0, 0.0, 1.0]);
            kept.smoothed = false;
            let mut elsewhere = face(&wall, [0.0, 0.0, 1.0]);
            elsewhere.origin = [1.0, 0.0, 0.0];
            let out = steepness(
                [face(&flat, [0.0, 1.0, 0.0]), kept, elsewhere].into_iter(),
                None,
            );
            assert_eq!(
                &out[..3],
                &[1.0, 1.0, 1.0],
                "unsmoothed_faces_and_other_chunks_stay_apart"
            );
            assert_eq!(
                &out[3..6],
                &[KEEP; 3],
                "unsmoothed_faces_and_other_chunks_stay_apart"
            );
            assert_eq!(
                &out[6..],
                &[0.0, 0.0, 0.0],
                "unsmoothed_faces_and_other_chunks_stay_apart"
            );
        }
    }

    #[test]
    fn the_lever_keeps_the_seams_blended_unless_it_says_hard() {
        assert!(smooth(None));
        assert!(smooth(Some("smooth")));
        for hard in ["hard", " OFF ", "0", "false"] {
            assert!(!smooth(Some(hard)));
        }
    }
}
