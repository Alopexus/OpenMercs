//! **How a damaged section looks on the shell's Mech models**: darker in
//! proportion to its wear, with scorched patches that spread across it as the
//! wear rises, until a destroyed section is charred nearly all over.
//!
//! This is presentation and nothing in it is recovered. Until 2026-09-23 the
//! models blended any damaged section 60% towards a flat red, one level for a
//! scratch and for a section hanging by a thread; the owner asked for the
//! damage to show in proportion, as darkening and battle wear rather than red.
//!
//! The wear is [`mercs_shell::shell::section_wear`], 0 to 255. The pattern is
//! value noise over the model's own coordinates (the GPU path's, in metres), so
//! it stays on the hull as the Mech turns rather than crawling over it.
//!
//! **Three copies, one formula.** `hardware/shell_world.wgsl` carries the same
//! noise and the same [`worn`] per pixel, and `hardware/remade.wgsl` its lines
//! as they are, for a remade Mech's damaged sections in a mission (a test
//! holds the two shaders equal); the software preview samples the noise once
//! per face, at the face's centre, since its mask pass carries one value per
//! face. Change one and change the others.

/// A hash of a lattice point to 0..1, the shader's `wear_hash`.
fn hash(p: [f32; 3]) -> f32 {
    let d = p[0] * 127.1 + p[1] * 311.7 + p[2] * 74.7;
    (d.sin() * 43_758.547).rem_euclid(1.0)
}

/// Trilinear value noise with a smoothstep fade, the shader's `wear_noise`.
fn noise(p: [f32; 3]) -> f32 {
    let i = p.map(f32::floor);
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u = f.map(|t| t * t * (3.0 - 2.0 * t));
    let corner = |x: f32, y: f32, z: f32| hash([i[0] + x, i[1] + y, i[2] + z]);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let face = |z: f32| {
        lerp(
            lerp(corner(0., 0., z), corner(1., 0., z), u[0]),
            lerp(corner(0., 1., z), corner(1., 1., z), u[0]),
            u[1],
        )
    };
    lerp(face(0.), face(1.), u[2])
}

/// Where the scorch lies, 0..1, at a point in model metres: two octaves,
/// stretched so the thresholds in [`worn`] cover the whole hull.
#[must_use]
pub fn scorch_at(p: [f32; 3]) -> f32 {
    let coarse = noise([p[0] * 1.3, p[1] * 1.3, p[2] * 1.3]);
    let fine = noise([p[0] * 3.7 + 5.2, p[1] * 3.7 + 1.3, p[2] * 3.7 + 7.7]);
    ((0.65 * coarse + 0.35 * fine - 0.25) / 0.5).clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a charred patch keeps of the colour under it: dark, a little warm.
pub const CHARRED: [f32; 3] = [0.17, 0.15, 0.13];

/// A colour `wear` (0..1) worn, at a point whose scorch is `scorch`: soot
/// takes up to 45% off everywhere, and wherever the scorch lies below the
/// wear the colour goes to [`CHARRED`], with a soft edge.
#[must_use]
pub fn worn(colour: [f32; 3], wear: f32, scorch: f32) -> [f32; 3] {
    if wear <= 0.0 {
        return colour;
    }
    let soot = 1.0 - 0.45 * wear;
    let charred = smoothstep(scorch - 0.12, scorch + 0.12, wear * 1.05);
    std::array::from_fn(|c| {
        let sooted = colour[c] * soot;
        sooted + (colour[c] * CHARRED[c] - sooted) * charred
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    /// Over a patch of hull, the mean darkening rises with the wear, an
    /// intact section is untouched, and a destroyed one is nearly all charred
    /// and no redder than it started.
    #[test]
    fn more_wear_is_darker_and_destroyed_is_charred() {
        let grey = [0.6, 0.6, 0.6];
        let points: Vec<[f32; 3]> = (0..4_000)
            .map(|n| {
                let n = n as f32;
                [n * 0.013 % 3.0, n * 0.029 % 5.0, n * 0.007 % 2.0]
            })
            .collect();
        let mean = |wear: f32| {
            points
                .iter()
                .map(|&p| luminance(worn(grey, wear, scorch_at(p))))
                .sum::<f32>()
                / points.len() as f32
        };
        assert_eq!(worn(grey, 0.0, 0.3), grey);
        let levels: Vec<f32> = [0.0, 0.1, 0.3, 0.5, 0.75, 1.0].map(mean).to_vec();
        println!("mean luminance by wear: {levels:?}");
        for pair in levels.windows(2) {
            assert!(pair[1] < pair[0], "proportional: {levels:?}");
        }
        assert!(
            levels[5] < 0.6 * 0.25,
            "destroyed reads charred: {levels:?}"
        );
        assert!(
            levels[1] > 0.6 * 0.8,
            "a light wear is a light darkening: {levels:?}"
        );
        let destroyed = worn(grey, 1.0, 0.5);
        assert!(destroyed[0] <= grey[0] * CHARRED[0] + 1e-6);
        assert!(destroyed[0] >= destroyed[2], "warm, not red: {destroyed:?}");
    }

    /// The pattern is a property of the hull: the same point always scorches
    /// the same, and it is neither uniform nor all at one level.
    #[test]
    fn the_scorch_is_fixed_to_the_hull_and_varied() {
        let p = [1.25, -0.5, 3.75];
        assert_eq!(scorch_at(p), scorch_at(p));
        let samples: Vec<f32> = (0..500)
            .map(|n| scorch_at([n as f32 * 0.071, n as f32 * 0.037, 1.0]))
            .collect();
        let low = samples.iter().filter(|s| **s < 0.3).count();
        let high = samples.iter().filter(|s| **s > 0.7).count();
        assert!(low > 25 && high > 25, "spread: {low} low, {high} high");
    }
}
