//! **How far a splash reaches: the effect model's stored sphere** (wave 5,
//! D7; `RULE` version 40 and its ADR section, placeholders; the owner's Q4
//! of stage 7, "Yes, with the original's measure.").
//!
//! **What both original builds do.** The effect update hands the splash
//! sweep the radius three ways (16-bit `0x100128DF`, 8-bit `0x1000CEBD`):
//! indices 22 and 35 grow theirs with age, and every other damaging effect
//! takes `[[node]+0x6C]+0x40`, the stored bounding-sphere radius of the
//! model its pool slot draws (16-bit `0x10012945`, 8-bit `0x1000CEC7`). The
//! loader builds that sphere once per model, after the placement's build
//! scale has been applied to the vertices: **the box round every vertex,
//! its centre the box's middle** (stored at `+0x34..+0x3C`), **and the
//! radius the farthest any vertex lies from that centre** (16-bit
//! `0x10003EFA`, the halving `[0x10087028]` = 0.5 at `0x10004023`, the
//! square root into `+0x40` at `0x10004120`; 8-bit `0x100027A0`, the `sar 1`
//! at `0x10002897`, the root into `+0x40` at `0x10002955`).
//!
//! **What the sweep measures that radius against.** The burst's own point,
//! the pool entry's `+0x08..+0x10` (16-bit `0x100128BB`-`0x100128D3`, 8-bit
//! `0x1000CEAA`-`0x1000CEB0`), less the struck actor's origin, its node's
//! `+0x50..+0x58` (V11's [`crate::splash_centre`]), within the radius plus
//! the actor's `+0xE1C` (`MGEO` field 6, its collision radius). **The box
//! centre is not where it measures from**: it only builds the radius. A
//! static object is the one target the sweep measures from its own box
//! centre (`0x10012D1A` through `0x10003C5E`).
//!
//! **This project took the farthest corner from the model's origin**, the
//! figure the debris mover's ground contact was handed
//! (`mercs_app::effects::BoundEffects::radii`). For effect 3, a missile's
//! impact (`XPL0_0`-`_7`, placed at a build scale of 4), that is 892.6
//! units, where the stored sphere is 564.3; for effect 13, the death blast
//! (`DEATH0_0`, `_1`), 2,112.8 against 1,906.1. Both archives author the
//! same models. [`SplashSphere::BoxCentre`] is the recovery, in both
//! presets; [`SplashSphere::Origin`] is every recording made before `RULE`
//! version 40.

/// Which of a slot's two radii a splash reaches by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashSphere {
    /// **This project's before `RULE` version 40**: the farthest corner from
    /// the model's origin.
    Origin,
    /// **Both original builds**: the model's stored sphere, the farthest
    /// vertex from the centre of the box round its vertices.
    #[default]
    BoxCentre,
}

impl SplashSphere {
    /// The radius under this rule, of a model whose sphere about its origin
    /// is `about_origin` and about its box centre `about_centre`.
    #[must_use]
    pub fn radius(self, about_origin: f32, about_centre: f32) -> f32 {
        match self {
            Self::Origin => about_origin,
            Self::BoxCentre => about_centre,
        }
    }

    /// The other rule, for the census.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Origin => Self::BoxCentre,
            Self::BoxCentre => Self::Origin,
        }
    }
}

/// **The model's stored sphere**, as both builds' loader builds it: the box
/// round `points`, and the farthest any of them lies from its middle. Zero
/// for no points.
#[must_use]
pub fn box_centred_radius(points: impl IntoIterator<Item = [f32; 3]>) -> f32 {
    let points: Vec<[f32; 3]> = points.into_iter().collect();
    let Some(first) = points.first() else {
        return 0.0;
    };
    let (mut low, mut high) = (*first, *first);
    for point in &points {
        for axis in 0..3 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    let centre = [0, 1, 2].map(|axis| (low[axis] + high[axis]) * 0.5);
    points
        .iter()
        .map(|point| {
            let d = [0, 1, 2].map(|axis| f64::from(point[axis] - centre[axis]));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0f64, f64::max) as f32
}

/// The farthest any of `points` lies from the origin: this project's radius
/// before `RULE` version 40, and still the debris mover's.
#[must_use]
pub fn origin_radius(points: impl IntoIterator<Item = [f32; 3]>) -> f32 {
    points
        .into_iter()
        .map(|[x, y, z]| (x * x + y * y + z * z).sqrt())
        .fold(0.0f32, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from `(0, 0, 0)` to `(2, 4, 4)`: its middle `(1, 2, 2)`, every
    /// corner 3 from it, the far corner 6 from the origin.
    #[test]
    fn the_stored_sphere_is_about_the_box_s_middle() {
        let corners = [
            [0.0, 0.0, 0.0],
            [2.0, 4.0, 4.0],
            [2.0, 0.0, 0.0],
            [0.0, 4.0, 4.0],
        ];
        assert_eq!(box_centred_radius(corners), 3.0);
        assert_eq!(origin_radius(corners), 6.0);
        assert_eq!(box_centred_radius([]), 0.0);
        assert_eq!(SplashSphere::BoxCentre.radius(6.0, 3.0), 3.0);
        assert_eq!(SplashSphere::Origin.radius(6.0, 3.0), 6.0);
        assert_eq!(SplashSphere::default(), SplashSphere::BoxCentre);
        assert_eq!(SplashSphere::Origin.other(), SplashSphere::BoxCentre);
    }

    /// A model symmetric about its origin has the same radius either way.
    #[test]
    fn a_model_centred_on_its_origin_reaches_as_far_either_way() {
        let corners = [[-3.0, -1.0, -2.0], [3.0, 1.0, 2.0]];
        assert_eq!(box_centred_radius(corners), origin_radius(corners));
    }
}
