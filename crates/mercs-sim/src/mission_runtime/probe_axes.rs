//! Axes for the obstacle fan shared by pilot autopilot and AI steering.
//! A one-bit difference in a host sine can change how many rays hit a wall.
//! Keep the original f32 angle conversion and ray arithmetic, but use one
//! evaluation order on every platform for the two direction components.

#[allow(clippy::cast_possible_truncation)]
pub(super) fn of(degrees: f32) -> (f32, f32) {
    // Integrated headings are within one turn. Reduce only unwrapped inputs,
    // preserving the original rounded radians even at the cardinal points.
    let degrees = if degrees.abs() > 360.0 {
        degrees % 360.0
    } else {
        degrees
    };
    let radians = f64::from(degrees.to_radians());
    let quadrant = (radians * std::f64::consts::FRAC_2_PI).round();
    // The low part keeps the small residual near multiples of pi/2.
    let x =
        (radians - quadrant * std::f64::consts::FRAC_PI_2) - quadrant * 6.123_233_995_736_766e-17;
    let z = x * x;
    // Taylor polynomials on [-pi/4, pi/4]. The first omitted terms are
    // bounded by (pi/4)^15/15! and (pi/4)^16/16!, below 2.1e-14.
    let s = 1.0 / 39_916_800.0 - z / 6_227_020_800.0;
    let s = 1.0 / 362_880.0 - z * s;
    let s = 1.0 / 5_040.0 - z * s;
    let s = 1.0 / 120.0 - z * s;
    let s = 1.0 / 6.0 - z * s;
    let sin = (x * (1.0 - z * s)) as f32;
    let c = 1.0 / 479_001_600.0 - z / 87_178_291_200.0;
    let c = 1.0 / 3_628_800.0 - z * c;
    let c = 1.0 / 40_320.0 - z * c;
    let c = 1.0 / 720.0 - z * c;
    let c = 1.0 / 24.0 - z * c;
    let c = 0.5 - z * c;
    let cos = (1.0 - z * c) as f32;
    match (quadrant as i32).rem_euclid(4) {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_probe_keeps_the_recorded_side_of_the_wall() {
        // The second ray at the last steering refresh before the 70 s
        // checkpoint in the Classic sig2scn1 flight. One bit in sine
        // changes this ray from a wall hit to a miss.
        let degrees = std::hint::black_box(f32::from_bits(1_125_570_839));
        let (sin, cos) = of(degrees);
        let length = 1.2843645_f32 * 5000.0;
        let lateral = -length / 2.0;
        let x = f32::from_bits(3_338_498_233) + (lateral * cos + length * sin);
        let z = f32::from_bits(1_191_214_878) + (length * cos - lateral * sin);
        assert_eq!((x.to_bits(), z.to_bits()), (3_335_460_825, 1_189_176_765));
        assert_eq!(
            (sin.to_bits(), cos.to_bits()),
            (1_056_532_699, 3_210_711_703)
        );
    }

    #[test]
    fn probe_axes_cover_both_directions_and_quadrant_boundaries() {
        for step in -36_000..=36_000 {
            let degrees = step as f32 / 100.0;
            let (s, c) = of(degrees);
            let (wide_s, wide_c) = f64::from(degrees.to_radians()).sin_cos();
            assert!((f64::from(s) - wide_s).abs() <= 3.0e-8, "{degrees}: sin");
            assert!((f64::from(c) - wide_c).abs() <= 3.0e-8, "{degrees}: cos");
        }
        assert_eq!(of(765.0), of(45.0));
        assert_eq!(of(-765.0), of(-45.0));
    }
}
