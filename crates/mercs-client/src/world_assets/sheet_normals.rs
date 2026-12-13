//! Normal-only smoothing. Exact position welding joins UV seams without moving
//! geometry. Both sides of each geomorph endpoint use the same coarse normals.
use mercs_render::math::Vec3;
use std::collections::HashMap;

pub fn smooth(positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let key = |p: [f32; 3]| p.map(|v| if v == 0.0 { 0 } else { v.to_bits() });
    let mut sums: HashMap<[u32; 3], [f64; 3]> = HashMap::new();
    for triangle in triangles {
        let [a, b, c] = triangle.map(|i| positions[i as usize].map(f64::from));
        let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
        let n = cross(u, v);
        for &index in triangle {
            let sum = sums.entry(key(positions[index as usize])).or_default();
            for axis in 0..3 {
                sum[axis] += n[axis];
            }
        }
    }
    positions
        .iter()
        .map(|&p| {
            let n = sums.get(&key(p)).copied().unwrap_or([0.0, 1.0, 0.0]);
            let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
            if length > 1e-20 {
                n.map(|v| (v / length) as f32)
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// Cofactors transform a normal with triangle winding, including reflection
/// and nonuniform build scale. Translation never enters this direction.
pub fn placed(matrix: [[f64; 4]; 4], scale: [f32; 3], n: [f32; 3]) -> Vec3 {
    let column =
        |i: usize| [matrix[0][i], matrix[1][i], matrix[2][i]].map(|v| v * f64::from(scale[i]));
    let [a, b, c] = [column(0), column(1), column(2)];
    let cofactor = [cross(b, c), cross(c, a), cross(a, b)];
    let out: [f64; 3] =
        std::array::from_fn(|axis| (0..3).map(|i| cofactor[i][axis] * f64::from(n[i])).sum());
    Vec3::new(out[0] as f32, out[1] as f32, out[2] as f32).normalised()
}

/// Whether the remade sheets take smooth normals: not under the nearest
/// fetch, whose shader reads none, and not under Classic's look, which
/// shades the archive's way whatever the filter (K6,
/// `hardware::image_look::classic_images`); `MERCS_SHEET_NORMALS=flat` over
/// it.
pub fn requested() -> bool {
    crate::hardware::TextureFilter::from_env() != crate::hardware::TextureFilter::Nearest
        && !crate::hardware::image_look::classic_images()
        && !std::env::var("MERCS_SHEET_NORMALS")
            .is_ok_and(|v| matches!(v.trim(), "flat" | "off" | "0"))
}

/// The source and exact endpoint corner normals for one sheet triangle.
/// Level None is a full-resolution package without sidecars: identity morph.
pub fn corners(
    sub: &super::Substitute,
    level: Option<usize>,
    mut index: usize,
) -> Option<crate::hardware::world::SmoothNormalCorners> {
    if !sub.package.sheet {
        return None;
    }
    let primitives = sub.package.blocks.get(&sub.block)?;
    let all_levels = sub.package.lods.as_ref().and_then(|l| l.get(&sub.block));
    for (pi, primitive) in primitives.iter().enumerate() {
        let levels = level.and_then(|_| all_levels?.get(pi));
        let triangles = levels.map_or(primitive.triangles.as_slice(), |l| {
            l[level.unwrap()].triangles.as_slice()
        });
        if index < triangles.len() {
            let triangle = triangles[index];
            let source = levels.map_or(primitive.normals.as_slice(), |l| {
                l[level.unwrap()].normals.as_slice()
            });
            if source.len() != primitive.positions.len() {
                return None;
            }
            let source_normals = triangle.map(|i| source[i as usize]);
            let target_normals = match levels {
                Some(levels) => {
                    let at = level.unwrap();
                    let next = (at + 1).min(levels.len() - 1);
                    triangle.map(|i| levels[next].normals[levels[at].targets[i as usize] as usize])
                }
                None => source_normals,
            };
            return Some([source_normals, target_normals].map(|normals| {
                normals.map(|n| {
                    let n = placed(sub.world.rows, sub.scale, n);
                    [n.x, n.y, n.z]
                })
            }));
        }
        index -= triangles.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uv_seams_share_normals_without_moving_geometry() {
        let p = [
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 0., 1.],
            [0., 0., 0.],
            [0., 0., 1.],
            [-1., 1., 0.],
        ];
        let before = p;
        let n = smooth(&p, &[[0, 2, 1], [3, 5, 4]]);
        assert_eq!(p, before);
        assert_eq!(n[0], n[3]);
        assert_eq!(n[2], n[4]);
        assert!(n[0][0] > 0.0 && n[0][1] > 0.5);
        assert_ne!(n[0], n[1], "non-vacuous smoothing");
    }
    #[test]
    fn placement_handles_scale_reflection_and_far_translation() {
        let m = [
            [1., 0., 0., 640_000.],
            [0., 1., 0., -640_000.],
            [0., 0., -1., 320_000.],
            [0., 0., 0., 1.],
        ];
        assert_eq!(
            placed(m, [2., 3., 4.], [0., 1., 0.]),
            Vec3::new(0., -1., 0.)
        );
    }
}
