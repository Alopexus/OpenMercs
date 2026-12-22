//! Axes for the obstacle fan shared by pilot autopilot and AI steering.
//! A one-bit difference in a host sine changed how many rays hit a wall, and
//! was the first of them found (ADR 0317).

use mercs_maths::Maths;

/// The sine and cosine of a heading in degrees.
pub(super) fn of(degrees: f32) -> (f32, f32) {
    // Integrated headings are within one turn. Reduce only unwrapped inputs,
    // preserving the original rounded radians even at the cardinal points.
    let degrees = if degrees.abs() > 360.0 {
        degrees % 360.0
    } else {
        degrees
    };
    degrees.to_radians().sine_cosine()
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
