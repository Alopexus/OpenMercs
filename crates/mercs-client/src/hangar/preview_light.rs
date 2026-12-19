//! **The software preview's lights: a key, a fill and a rim**, which turn
//! with the preview's camera so the Mech turns under them as on a
//! photographer's turntable.
//!
//! The owner (tester plan 4, item 35): "improve its lighting in the
//! preview". Until then the preview drew under an ambient of 0.65 and a
//! world-fixed sun at 0.65 whose term takes the recovered law's `abs`, so a
//! face turned away from it was lit as one turned toward it: every side of
//! the Mech sat between 0.65 and 0.88 of its colour, and the silhouette and
//! the panel lines did not separate from each other or from the page.
//!
//! **How the three are drawn**: as [`PointLight`]s, which are one-sided
//! (a face takes a light only where its normal faces it) and coloured, set
//! far off in the light's direction with a box wide enough to hold the
//! whole Mech, so each falls on it as a parallel light. The sun's term is
//! turned off (`directional` 0). A face takes the ambient plus each light's
//! colour by its cosine, clamped to full per channel
//! (`mercs_render::raster::intensity_channels`).
//!
//! **Directions** are relative to the camera: azimuth 0 is from where the
//! camera stands, positive to the viewer's right, 180 from behind;
//! elevation is up from the Mech's middle. **The look is the owner's**:
//! every number here has a lever, and `MERCS_PREVIEW_LIGHTS=before` draws
//! the preview as it was.
//!
//! Presentation only: nothing here reaches a mission, the room's GPU draw
//! of the Mech bay, or the Mech's materials.

use mercs_render::math::Vec3;
use mercs_render::raster::{Lighting, PointLight};
use std::sync::OnceLock;

/// One light of the rig.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Its strength, the cosine's weight: a face square to it takes this
    /// much of its colour.
    pub intensity: f32,
    /// Degrees about the Mech from the camera: positive to the viewer's
    /// right, 180 from behind.
    pub azimuth: f32,
    /// Degrees above the Mech's middle.
    pub elevation: f32,
    /// Its tint, multiplied by [`Self::intensity`].
    pub colour: [f32; 3],
}

/// **The rig**: the floor every face takes, and the three lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub ambient: f32,
    pub key: Light,
    pub fill: Light,
    pub rim: Light,
}

/// The floor under every face (`MERCS_PREVIEW_AMBIENT`).
pub const AMBIENT: f32 = 0.24;
/// **The key**: warm, high and to the viewer's left, the side the turn
/// brings the Mech's face from (`MERCS_PREVIEW_KEY=intensity,azimuth,elevation`).
pub const KEY: Light = Light {
    intensity: 0.92,
    azimuth: -40.0,
    elevation: 35.0,
    colour: [1.0, 0.95, 0.86],
};
/// **The fill**: cool and low on the right, lifting the key's shadow side
/// without flattening it (`MERCS_PREVIEW_FILL`).
pub const FILL: Light = Light {
    intensity: 0.36,
    azimuth: 60.0,
    elevation: 5.0,
    colour: [0.80, 0.88, 1.0],
};
/// **The rim**: from behind and above on the right, so the edges turned
/// away from the camera catch a line of light against the dark page
/// (`MERCS_PREVIEW_RIM`).
pub const RIM: Light = Light {
    intensity: 0.85,
    azimuth: 155.0,
    elevation: 30.0,
    colour: [0.88, 0.94, 1.0],
};

/// The rig as committed, with no lever set.
pub const DEFAULT: Rig = Rig {
    ambient: AMBIENT,
    key: KEY,
    fill: FILL,
    rim: RIM,
};

/// **How far off a light stands**, in Mech heights: far enough that its
/// direction is the same, within a degree or so, across the whole Mech.
const DISTANCE: f32 = 60.0;

impl Rig {
    /// **The rig the preview draws under**: [`DEFAULT`] with each lever
    /// that is set, or `None` under `MERCS_PREVIEW_LIGHTS=before` (the
    /// preview's light before the rig). Read once.
    #[must_use]
    pub fn chosen() -> Option<Self> {
        static CHOSEN: OnceLock<Option<Rig>> = OnceLock::new();
        *CHOSEN.get_or_init(|| Self::from_levers(|name| std::env::var(name).ok()))
    }

    /// The rig from levers read by `lever`; a lever that does not parse
    /// leaves its default and says so.
    #[must_use]
    pub fn from_levers(lever: impl Fn(&str) -> Option<String>) -> Option<Self> {
        if lever("MERCS_PREVIEW_LIGHTS").is_some_and(|v| v.eq_ignore_ascii_case("before")) {
            return None;
        }
        let mut rig = DEFAULT;
        if let Some(value) = lever("MERCS_PREVIEW_AMBIENT") {
            match value.trim().parse::<f32>() {
                Ok(ambient) if (0.0..=1.0).contains(&ambient) => rig.ambient = ambient,
                _ => eprintln!("MERCS_PREVIEW_AMBIENT={value}: not 0..1, kept {AMBIENT}"),
            }
        }
        for (name, light) in [
            ("MERCS_PREVIEW_KEY", &mut rig.key),
            ("MERCS_PREVIEW_FILL", &mut rig.fill),
            ("MERCS_PREVIEW_RIM", &mut rig.rim),
        ] {
            let Some(value) = lever(name) else { continue };
            let numbers: Vec<f32> = value
                .split(',')
                .filter_map(|n| n.trim().parse::<f32>().ok())
                .collect();
            match numbers[..] {
                [intensity, azimuth, elevation] if intensity >= 0.0 => {
                    light.intensity = intensity;
                    light.azimuth = azimuth;
                    light.elevation = elevation;
                }
                _ => eprintln!(
                    "{name}={value}: wants intensity,azimuth,elevation; kept {},{},{}",
                    light.intensity, light.azimuth, light.elevation
                ),
            }
        }
        Some(rig)
    }

    /// **The three lights for a camera at `turn`** about a Mech whose drawn
    /// bounds are `bounds` (the preview's own `Hangar::station` puts the
    /// eye at `about + back × (sin turn, ·, cos turn)`).
    #[must_use]
    pub fn lights(&self, bounds: (Vec3, Vec3), turn: f32) -> [PointLight; 3] {
        let (lo, hi) = bounds;
        let centre = Vec3::new(
            (lo.x + hi.x) * 0.5,
            (lo.y + hi.y) * 0.5,
            (lo.z + hi.z) * 0.5,
        );
        let extent = (hi.x - lo.x).max(hi.y - lo.y).max(hi.z - lo.z).max(1.0);
        let distance = extent * DISTANCE;
        // Toward the camera, and the viewer's right, on the ground plane.
        let toward = Vec3::new(turn.sin(), 0.0, turn.cos());
        let right = Vec3::new(turn.cos(), 0.0, -turn.sin());
        [self.key, self.fill, self.rim].map(|light| {
            let (azimuth, elevation) = (light.azimuth.to_radians(), light.elevation.to_radians());
            let level = elevation.cos();
            let direction = Vec3::new(
                (toward.x * azimuth.cos() + right.x * azimuth.sin()) * level,
                elevation.sin(),
                (toward.z * azimuth.cos() + right.z * azimuth.sin()) * level,
            );
            PointLight {
                position: Vec3::new(
                    centre.x + direction.x * distance,
                    centre.y + direction.y * distance,
                    centre.z + direction.z * distance,
                ),
                // The box holds the whole Mech: no face is outside it.
                radius: distance + extent * 2.0,
                colour: light.colour.map(|c| c * light.intensity),
                falloff: false,
            }
        })
    }

    /// **The lighting a preview pass draws under** with `lights`: the
    /// ambient, no sun, and the three.
    #[must_use]
    pub fn lighting<'a>(&self, lights: &'a [PointLight]) -> Lighting<'a> {
        Lighting {
            ambient: self.ambient,
            directional: 0.0,
            dynamic: lights,
            ..Lighting::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lever<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            set.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn the_levers_set_each_light_and_before_turns_the_rig_off() {
        assert_eq!(Rig::from_levers(lever(&[])), Some(DEFAULT));
        assert_eq!(
            Rig::from_levers(lever(&[("MERCS_PREVIEW_LIGHTS", "before")])),
            None
        );
        let rig = Rig::from_levers(lever(&[
            ("MERCS_PREVIEW_KEY", "0.5, -20, 10"),
            ("MERCS_PREVIEW_AMBIENT", "0.3"),
            ("MERCS_PREVIEW_RIM", "nonsense"),
        ]))
        .unwrap();
        assert_eq!(
            (rig.key.intensity, rig.key.azimuth, rig.key.elevation),
            (0.5, -20.0, 10.0)
        );
        assert_eq!(rig.ambient, 0.3);
        assert_eq!(
            rig.rim, RIM,
            "a lever that does not parse keeps its default"
        );
        assert_eq!(rig.fill, FILL);
    }

    /// The key lights the side of the Mech on the viewer's left and the rim
    /// the side turned away, at every turn: the rig turns with the camera.
    #[test]
    fn the_lights_turn_with_the_camera() {
        let bounds = (
            Vec3::new(-300.0, 0.0, -200.0),
            Vec3::new(300.0, 1200.0, 200.0),
        );
        let centre = Vec3::new(0.0, 600.0, 0.0);
        for turn in [0.0f32, 1.0, 2.5, 4.0] {
            let [key, fill, rim] = DEFAULT.lights(bounds, turn);
            let toward = Vec3::new(turn.sin(), 0.0, turn.cos());
            let right = Vec3::new(turn.cos(), 0.0, -turn.sin());
            let to = |light: &PointLight| light.position.minus(centre).normalised();
            assert!(to(&key).dot(toward) > 0.5, "{turn}: the key is in front");
            assert!(to(&key).dot(right) < -0.3, "{turn}: the key is on the left");
            assert!(
                to(&fill).dot(right) > 0.5,
                "{turn}: the fill is on the right"
            );
            assert!(to(&rim).dot(toward) < -0.6, "{turn}: the rim is behind");
            // A face toward the camera takes the key; one turned away, the rim.
            let front = key.term(centre, toward)[0];
            let back = rim.term(centre, Vec3::new(-toward.x, 0.0, -toward.z))[0];
            assert!(front > 0.5 && back > 0.5, "{turn}: {front} {back}");
            assert_eq!(
                key.term(centre, Vec3::new(-toward.x, 0.0, -toward.z)),
                [0.0; 3]
            );
            // Every corner of the Mech is inside each light's box.
            for light in [key, fill, rim] {
                for corner in [bounds.0, bounds.1] {
                    let d = light.position.minus(corner);
                    assert!(d.x.abs().max(d.y.abs()).max(d.z.abs()) < light.radius);
                }
            }
        }
    }
}
