//! **The street lamps lighting what stands under them** (the city uplift,
//! stage 4, Enhanced): the block the instanced and remade passes read after
//! their own terms, `lamp_light.wgsl`'s `LampTerms`. Up to [`MOST`] lamps,
//! apart from the frame's point lights, so a fight's lights are never
//! crowded out by a street's. Which lamps and how faded is the client's
//! (`dressing::street_light::lamp_lights`); none draws as before.

use mercs_render::device::LampLight;
use mercs_render::math::Vec3;

/// The shader's part, appended to a pass's source.
pub const SHADER: &str = include_str!("lamp_light.wgsl");

/// The most lamps a pass takes (`LAMPS_MOST`).
pub const MOST: usize = 16;

/// The block's floats: a count row, then two rows a lamp.
pub const TERMS_FLOATS: usize = 4 + MOST * 2 * 4;

/// The block's bytes.
pub const TERMS_BYTES: u64 = TERMS_FLOATS as u64 * 4;

/// **The block for a view at `eye`**: each lamp's lens about the eye (taken
/// off in `f64`), its reach, its colour times its fade.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn floats(lamps: &[LampLight], eye: Vec3) -> [f32; TERMS_FLOATS] {
    let mut out = [0.0; TERMS_FLOATS];
    let lamps = &lamps[..lamps.len().min(MOST)];
    out[0] = lamps.len() as f32;
    let eye = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
    for (i, lamp) in lamps.iter().enumerate() {
        let at = 4 + i * 8;
        for k in 0..3 {
            out[at + k] = (lamp.lens[k] - eye[k]) as f32;
            out[at + 4 + k] = lamp.colour[k] * lamp.fade;
        }
        out[at + 3] = lamp.reach;
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **The block's layout** as the shader reads it, and no more than the
    /// handful.
    #[test]
    fn the_block_holds_the_handful_about_the_eye() {
        assert!(SHADER.contains("const LAMPS_MOST: u32 = 16u;"));
        assert!(SHADER.contains("lights: array<vec4<f32>, 32>,"));
        let lamp = LampLight {
            lens: [1.0e6 + 10.0, 850.0, -2.0e6],
            colour: [0.8, 0.5, 0.25],
            reach: 1800.0,
            fade: 0.5,
        };
        let block = floats(&[lamp; 20], Vec3::new(1.0e6, 0.0, -2.0e6));
        assert_eq!(block[0], 16.0);
        assert_eq!(
            &block[4..12],
            &[10.0, 850.0, 0.0, 1800.0, 0.4, 0.25, 0.125, 0.0]
        );
        assert_eq!(floats(&[], Vec3::new(0.0, 0.0, 0.0)), [0.0; TERMS_FLOATS]);
    }

    /// **Both passes' sources validate with the lamps in** (a shader that
    /// fails draws nothing, silently): every hole filled with a number.
    pub(crate) fn the_passes_validate_with_the_lamps() {
        let fill = |mut source: String| {
            while let Some(at) = source.find("{{") {
                let end = source[at..].find("}}").expect("a closed hole") + at + 2;
                source.replace_range(at..end, "0.5");
            }
            source.replace(
                "const LINEAR_LIGHT: bool = 0.5;",
                "const LINEAR_LIGHT: bool = true;",
            )
        };
        let receiving = super::super::shadow_map::receiving(true);
        // The props take only the lamps their copy is marked with (ADR
        // 0147's cull, `lamp_light_marked`); the remade Mechs take them all.
        for (what, source, call) in [
            (
                "instanced",
                super::super::instanced::SHADER,
                "lamp_light_marked(n, ",
            ),
            (
                "remade",
                super::super::remade::SHADER_TEMPLATE,
                "lamp_light(n, ",
            ),
        ] {
            let source = fill(source.to_owned() + &receiving + SHADER);
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
            assert!(source.contains(call), "{what} lights by the lamps");
        }
    }
}
