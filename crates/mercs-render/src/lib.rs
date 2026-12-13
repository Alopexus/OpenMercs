//! Rendering backend.
//!
//! Authorised by [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md).
//! This crate draws what it is given and owns no game state. It consumes
//! `mercs-assets` and must never depend on `mercs-sim`.
//!
//! **The prototype backend is a software rasteriser with no dependencies at
//! all**: [`math`], [`raster`] and [`png`]. Hardware acceleration is the real
//! implementation and none of this should grow toward it. Rendering offscreen
//! to a PNG rather than to a window is deliberate — the output can be looked at
//! and compared, which a window cannot be.
//!
//! Above the rasteriser sit three things a playable view needs and a triangle
//! path cannot give: [`overlay`], a small 2D path that writes colour and never
//! depth; [`hud`], the minimum gauges drawn through it; and [`camera`], which
//! places the view. All three take **plain presentation values**, never a
//! simulation type — the mapping belongs to `mercs-app`, which owns both sides,
//! and it means each can be exercised with no simulation at all.
//!
//! A caution that does not transfer from the offline viewers: **a scene that
//! looks right confirms nothing.** The falsification rule belongs to the
//! offline rasteriser, which is deliberately GPU-free precisely so that it has
//! no driver or shader layer able to introduce errors of its own. Asset
//! questions go there, not here.

pub mod camera;
pub mod device;
pub mod device_laws;
pub mod fog_layer;
pub mod halo;
pub mod hud;
pub mod hud_canvas;
pub mod hud_cases;
pub mod hud_original;
pub mod math;
pub mod mesh2d;
pub mod overlay;
pub mod palette;
pub mod palette_shade;
pub mod png;
pub mod raster;
pub mod scene_light;
pub mod shadow;
pub mod software;
pub mod submit;
pub mod texture;

/// Presentation state interpolated between two simulation states.
///
/// [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md) fixes the
/// simulation step at one logical tick and decouples the render rate, so a
/// frame draws somewhere between the last two steps. **Interpolated values are
/// presentation-only and must never feed back into simulation state.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interpolation {
    /// Fraction between the previous and current simulation state, in `0..=1`.
    alpha: f32,
}

impl Interpolation {
    /// Clamps rather than asserting: a long frame or a clock adjustment can
    /// produce an out-of-range fraction, and a clamped frame is a presentation
    /// artefact for one frame where a panic is a crash.
    pub fn new(alpha: f32) -> Self {
        Self {
            alpha: if alpha.is_nan() {
                0.0
            } else {
                alpha.clamp(0.0, 1.0)
            },
        }
    }

    pub fn alpha(self) -> f32 {
        self.alpha
    }

    pub fn lerp(self, previous: f32, current: f32) -> f32 {
        previous + (current - previous) * self.alpha
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_clamps_instead_of_panicking() {
        assert_eq!(Interpolation::new(-0.5).alpha(), 0.0);
        assert_eq!(Interpolation::new(1.5).alpha(), 1.0);
        assert_eq!(Interpolation::new(f32::NAN).alpha(), 0.0);
    }

    #[test]
    fn interpolation_spans_the_two_states() {
        assert_eq!(Interpolation::new(0.0).lerp(10.0, 20.0), 10.0);
        assert_eq!(Interpolation::new(1.0).lerp(10.0, 20.0), 20.0);
        assert_eq!(Interpolation::new(0.5).lerp(10.0, 20.0), 15.0);
    }
}
