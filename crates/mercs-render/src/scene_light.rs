//! The 16-bit mission's three authored lights, in world coordinates.
//! See docs/reverse-engineering/scene-authored-lighting.md.
use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedLight {
    pub colour: [f32; 3],
    /// Normalised travel direction, or an absolute world position.
    pub vector: Vec3,
    pub point: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLight {
    pub ambient: [f32; 3],
    pub lights: [FixedLight; 2],
}

impl Default for SceneLight {
    fn default() -> Self {
        Self {
            ambient: [0.2; 3],
            lights: [
                FixedLight {
                    colour: [0.2; 3],
                    vector: Vec3::new(0., -1., 0.),
                    point: false,
                },
                FixedLight {
                    colour: [0.2; 3],
                    vector: Vec3::new(0., 100., 0.),
                    point: true,
                },
            ],
        }
    }
}

impl SceneLight {
    /// RGB Lambert, without the legacy stand-in's absolute value.
    #[must_use]
    pub fn at(self, normal: Vec3, position: Vec3) -> [f32; 3] {
        let mut sum = self.ambient;
        for light in self.lights {
            let direction = if light.point {
                light.vector.minus(position).normalised()
            } else {
                Vec3::new(-light.vector.x, -light.vector.y, -light.vector.z)
            };
            let cosine = normal.dot(direction).max(0.);
            for (channel, colour) in sum.iter_mut().zip(light.colour) {
                *channel += colour * cosine;
            }
        }
        sum
    }

    /// The original ground drawer uses |direction.y|, and treats points as ambient.
    #[must_use]
    pub fn ground(self) -> [f32; 3] {
        let mut sum = self.ambient;
        for light in self.lights {
            let cosine = if light.point {
                1.
            } else {
                light.vector.y.abs()
            };
            for (channel, colour) in sum.iter_mut().zip(light.colour) {
                *channel += colour * cosine;
            }
        }
        sum.map(|c| c.clamp(0., 1.))
    }

    /// Five vec4 rows shared by every GPU mission pipeline. Point positions
    /// are rebased about the eye; directions remain world-aligned.
    #[must_use]
    pub fn uniform(light: Option<Self>, eye: Vec3) -> [f32; 20] {
        let Some(light) = light else {
            return [0.; 20];
        };
        let mut out = [0.; 20];
        out[..3].copy_from_slice(&light.ambient);
        out[3] = 1.;
        for (i, source) in light.lights.iter().enumerate() {
            let at = if source.point {
                source.vector.minus(eye)
            } else {
                source.vector
            };
            let k = 4 + i * 8;
            out[k..k + 4].copy_from_slice(&[at.x, at.y, at.z, f32::from(source.point)]);
            out[k + 4..k + 7].copy_from_slice(&source.colour);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions_are_signed_and_point_positions_rebase() {
        let light = SceneLight {
            ambient: [0.; 3],
            lights: [
                FixedLight {
                    colour: [1., 0., 0.],
                    vector: Vec3::new(0., -1., 0.),
                    point: false,
                },
                FixedLight {
                    colour: [0., 0., 1.],
                    vector: Vec3::new(0., 10., 0.),
                    point: true,
                },
            ],
        };
        assert_eq!(
            light.at(Vec3::new(0., 1., 0.), Vec3::new(0., 0., 0.)),
            [1., 0., 1.]
        );
        assert_eq!(
            light.at(Vec3::new(0., -1., 0.), Vec3::new(0., 0., 0.)),
            [0.; 3]
        );
        let rows = SceneLight::uniform(Some(light), Vec3::new(0., 5., 0.));
        assert_eq!(rows[5], -1.);
        assert_eq!(rows[13], 5.);
        assert_eq!(light.ground(), [1., 0., 1.]);
    }
}
