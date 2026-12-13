//! The per-mission sky and ground parameters, found where the original finds
//! them: beside the archive, not inside it.
//!
//! `mercs_formats::skygnd` parses the bytes. This is the join that locates
//! them, and it is a separate concern because it is the only place in the
//! project where an asset comes from the **install directory** rather than from
//! `MW2.PRJ`. Everything else this project reads is a resource in the archive;
//! `SKYGND.PAR` is a plain-text file the original opens by name from the
//! install root.
//!
//! **The archive's own path is what locates it**, because that is the only
//! thing a caller already has that points into the install. The original opens
//! it relative to its working directory and this project is not run from one,
//! so the sibling rule is this project's convention rather than a recovered
//! behaviour — and it is the convention that cannot be wrong for a stock
//! install, where the two files are in the same directory.

use std::path::{Path, PathBuf};

pub use mercs_formats::skygnd::{MissionParameters, Parameters, Sky};

/// The file's name in the install root, in the case the original ships it.
///
/// Looked up case-insensitively below, because a file copied off the disc onto
/// a case-sensitive filesystem may carry any case and the original's own opener
/// runs on a filesystem that does not distinguish them.
pub const FILE_NAME: &str = "SKYGND.PAR";

/// Where the parameters sit relative to an archive path, or `None` if the
/// archive path has no directory to look in.
#[must_use]
pub fn path_beside(archive: &Path) -> Option<PathBuf> {
    let directory = archive.parent()?;
    // The shipped case first, so the common path is one `stat`.
    let shipped = directory.join(FILE_NAME);
    if shipped.is_file() {
        return Some(shipped);
    }
    let entries = std::fs::read_dir(directory).ok()?;
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(FILE_NAME))
        })
}

/// Read and parse the parameters beside an archive.
///
/// **An absent file is an empty set, not an error.** The original installs
/// compiled fallbacks when it cannot find a record, and those fallbacks do not
/// author a background colour — the three globals stay at their `.bss` zero. So
/// a missing file is a case the original has and handles, and a caller that
/// refuses to run without one would be stricter than the thing it reproduces.
#[must_use]
pub fn read_beside(archive: &Path) -> Parameters {
    let Some(path) = path_beside(archive) else {
        return Parameters::default();
    };
    match std::fs::read(&path) {
        Ok(bytes) => mercs_formats::skygnd::parse(&bytes),
        Err(_) => Parameters::default(),
    }
}

/// The 16-bit authored lights, explicitly selected for both presentation presets.
/// Missing records start from the binary's compiled table, never the last mission.
#[must_use]
pub fn lighting_for(parameters: &Parameters, scene: &str) -> mercs_render::scene_light::SceneLight {
    use mercs_render::{
        math::Vec3,
        scene_light::{FixedLight, SceneLight},
    };
    let Some((ambient, lights)) = parameters
        .for_scene(scene)
        .and_then(MissionParameters::scene_lights)
    else {
        return SceneLight::default();
    };
    SceneLight {
        ambient,
        lights: lights.map(|l| {
            let vector = Vec3::new(l.vector[0], l.vector[1], -l.vector[2]);
            FixedLight {
                colour: l.colour,
                vector: if l.point { vector } else { vector.normalised() },
                point: l.point,
            }
        }),
    }
}

/// What the frame is filled with before anything is drawn.
///
/// **The engine fills the whole viewport with a flat colour at the top of every
/// frame** — `0x10004DBA` from `0x100473C5`, four screen-space vertices, no
/// texture — and the backdrop is composited over it. That is what belongs
/// behind the gaps in the cloud sheet and under the panorama ring's own fade,
/// and it is why this module exists.
///
/// **Black where nothing is authored, and that is the original's answer too.**
/// The colour globals live in `.bss` and the compiled fallback branch at
/// `0x10053E67` does not write them, so a mission with no record — or a record
/// with no `sky` key, which 14 of the 94 shipped records are — really is drawn
/// against black. Substituting a pleasant blue there would be inventing a
/// value the original does not have.
#[must_use]
pub fn background_for(parameters: &Parameters, scene: &str) -> [u8; 4] {
    let rgb = parameters
        .for_scene(scene)
        .and_then(|record| record.sky)
        .map_or([0, 0, 0], Sky::rgb);
    [rgb[0], rgb[1], rgb[2], 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene with no record is drawn against black, which is what the
    /// original's uninitialised globals give it.
    #[test]
    fn a_scene_with_no_record_is_drawn_against_black() {
        let parameters = Parameters::default();
        assert_eq!(background_for(&parameters, "bet1scn1"), [0, 0, 0, 255]);
    }

    /// And a scene with one is drawn against its own colour, alpha opaque.
    #[test]
    fn a_scenes_own_colour_reaches_the_frame_opaque() {
        let parameters = mercs_formats::skygnd::parse(b"mission=bet1 sky=64,64,255\n");
        assert_eq!(background_for(&parameters, "bet1scn1"), [64, 64, 255, 255]);
    }

    /// An archive path with no directory component asks for nothing rather than
    /// reading the process's working directory, which is not the install.
    #[test]
    fn an_archive_path_with_no_directory_locates_nothing() {
        assert_eq!(path_beside(Path::new("")), None);
    }

    /// A missing file is an empty set and not a panic.
    #[test]
    fn a_missing_file_reads_as_no_parameters() {
        let absent = Path::new("no-such-directory-8f3a/MW2.PRJ");
        assert_eq!(read_beside(absent), Parameters::default());
    }
}

#[cfg(test)]
mod scene_light_tests {
    use super::*;
    use mercs_render::{
        math::Vec3,
        raster::{Face, Lighting},
        submit::face_light,
    };
    #[test]
    fn authored_rgb_reaches_faces_and_the_ground_consumer() {
        let parameters = mercs_formats::skygnd::parse(
            b"mission=test amb=10,20,30 wa=100,50,0,D,0,0,-1 wb=0,0,100,D,0,1,0",
        );
        let scene = lighting_for(&parameters, "testscn1");
        // The archive's Z is reflected once into the scene's right-handed basis.
        assert_eq!(scene.lights[0].vector, Vec3::new(0., 0., 1.));
        let mut face = Face::triangle(
            [
                Vec3::new(0., 0., 0.),
                Vec3::new(0., 1., 0.),
                Vec3::new(1., 0., 0.),
            ],
            [255; 3],
        );
        let lighting = Lighting {
            scene: Some(scene),
            ..Lighting::default()
        };
        let (lit, _) = face_light(&face, &lighting);
        for (actual, expected) in lit.into_iter().zip([110. / 255., 70. / 255., 30. / 255.]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        face.ground_light = true;
        let (ground, _) = face_light(&face, &lighting);
        for (actual, expected) in ground
            .into_iter()
            .zip([10. / 255., 20. / 255., 130. / 255.])
        {
            assert!((actual - expected).abs() < 1e-6);
        }
        assert_eq!(
            lighting_for(&parameters, "none"),
            mercs_render::scene_light::SceneLight::default()
        );
        assert_eq!(parameters.for_scene("testscn1").unwrap().fog_colour(), None);
    }

    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn all_eight_night_families_reach_a_darker_draw_term() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let parameters = read_beside(Path::new(&archive));
        let authored: Vec<_> = parameters
            .missions
            .iter()
            .filter(|r| r.scene_lights().is_some())
            .collect();
        assert_eq!(authored.len(), 79);
        let nights = [
            "bet2", "bet4", "tra3", "mcc2", "sol3", "gra2", "gra5", "out3",
        ];
        for record in authored {
            let light = lighting_for(&parameters, &record.mission);
            let primary =
                light.ambient.iter().sum::<f32>() + light.lights[0].colour.iter().sum::<f32>();
            assert_eq!(
                primary < 1.3,
                nights.contains(&record.mission.as_str()),
                "{}: {primary}",
                record.mission
            );
            let face = Face::triangle(
                [
                    Vec3::new(0., 0., 0.),
                    Vec3::new(0., 0., 1.),
                    Vec3::new(1., 0., 0.),
                ],
                [255; 3],
            );
            let (rgb, _) = face_light(
                &face,
                &Lighting {
                    scene: Some(light),
                    ..Lighting::default()
                },
            );
            assert!(rgb.iter().all(|c| c.is_finite() && *c >= 0. && *c <= 1.));
        }
    }
}
