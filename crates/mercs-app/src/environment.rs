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

use mercs_formats::skygnd::MISSION_KEY_LEN;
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

/// **MAS4CAM1 at night, a trial for the owner** (`MERCS_MAS4_NIGHT`): the
/// contract's scene, `rog1scn1`, flown under a night record the shipped
/// file holds, in both presets. Unset, nothing is touched and every frame is
/// as before; it is drawing only, so the simulation never reads it.
///
/// **Why a night is asked for.** Both builds' planet record for the scene
/// (`rog1plt1`'s `INIT`, `+0x10`) authors start phase 3, which both builds'
/// day clock turns into a 19:00 start (16-bit `0x10071264` stores it,
/// `0x1001F546` takes the fourth of the 5, 7, 17 and 19 hour thresholds as the
/// start; 8-bit `0x100642D4` and `0x10015F3D`), the night stage whose palette
/// slot 8 is `BROW0NNI`, black at the sky's entries. The 8-bit build's own
/// `SKYGND.PAR` (dated 1996) gives `rog1` the numbers of its `night` template;
/// the 16-bit build's gives it the daylight record twenty other keys share.
///
/// **Which night.** `mcc2`'s light, fog and sky by default: the one scene
/// with a night record in the 16-bit file that shares rog1's palette group
/// (`br0npal1`), its start phase 3 and its 8-bit `night` numbers. Its fog is
/// near-black and complete at 128,000, half rog1's own. Any other shipped
/// record whose light reads as night can be named instead (`bet2`, whose
/// light bet4 and tra3 share, is the one alternative shown). The scene's
/// ground keys stay its own.
pub const MAS4_NIGHT_LEVER: &str = "MERCS_MAS4_NIGHT";

/// The scene's mission key.
pub const MAS4_KEY: &str = "rog1";

/// The record the lever's `on` takes.
pub const MAS4_NIGHT_RECORD: &str = "mcc2";

/// What a night record lends besides its sky and its sky's drift: its
/// ambient, its two fixed lights and its fog.
pub const NIGHT_KEYS: [&str; 5] = ["amb", "wa", "wb", "fog", "density"];

/// The record a lever word names, or `None` for unset and off.
#[must_use]
pub fn mas4_night_record(word: Option<&str>) -> Option<String> {
    let word = word?.trim().to_ascii_lowercase();
    match word.as_str() {
        "" | "0" | "off" | "no" | "false" | "day" => None,
        "1" | "on" | "yes" | "true" | "night" => Some(MAS4_NIGHT_RECORD.to_owned()),
        _ => Some(word),
    }
}

/// Whether a record's light reads as a night's: in every channel the ambient
/// and both fixed lights together stay under half, the rule the night
/// windows and the weather table read (every shipped night record is under
/// 0.48, every day's at least 1).
#[must_use]
pub fn reads_night(record: &MissionParameters) -> bool {
    record.scene_lights().is_some_and(|(ambient, [a, b])| {
        (0..3).all(|c| ambient[c] + a.colour[c] + b.colour[c] < 0.5)
    })
}

/// Lay `night`'s light, fog and sky over `scene`'s record, which must be
/// MAS4CAM1's; the line that says what changed, or why nothing did.
pub fn lay_night_over(
    parameters: &mut Parameters,
    scene: &str,
    night: &str,
) -> Result<String, String> {
    if !scene
        .get(..MISSION_KEY_LEN)
        .is_some_and(|key| key.eq_ignore_ascii_case(MAS4_KEY))
    {
        return Err(format!("{scene} is not MAS4CAM1's scene ({MAS4_KEY}scn1)"));
    }
    let lender = parameters
        .get(night)
        .filter(|record| reads_night(record))
        .cloned()
        .ok_or_else(|| format!("{night} names no shipped record whose light reads as night"))?;
    let record = parameters
        .missions
        .iter_mut()
        .find(|record| record.mission.eq_ignore_ascii_case(MAS4_KEY))
        .ok_or_else(|| format!("no {MAS4_KEY} record to lay it over"))?;
    record.sky = lender.sky;
    record.sky_animation = lender.sky_animation;
    for key in NIGHT_KEYS {
        match lender.other.get(key) {
            Some(value) => record.other.insert(key.to_owned(), value.clone()),
            None => record.other.remove(key),
        };
    }
    Ok(format!(
        "{MAS4_NIGHT_LEVER}: {scene} flown under {}'s light, fog and sky ({}), its ground its own; a trial, no default",
        lender.mission,
        NIGHT_KEYS
            .iter()
            .filter_map(|key| record.other.get(*key).map(|v| format!("{key}={v}")))
            .chain(record.sky.map(|s| format!("sky={:?}", s.rgb())))
            .collect::<Vec<_>>()
            .join(" ")
    ))
}

/// [`lay_night_over`] as the lever asks, for a flight's parameters: `None`
/// when the lever is unset or off.
pub fn mas4_night_from_env(parameters: &mut Parameters, scene: &str) -> Option<String> {
    let night = mas4_night_record(std::env::var(MAS4_NIGHT_LEVER).ok().as_deref())?;
    Some(
        lay_night_over(parameters, scene, &night)
            .unwrap_or_else(|why| format!("{MAS4_NIGHT_LEVER}: not applied, {why}")),
    )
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

#[cfg(test)]
mod mas4_night_tests {
    use super::*;

    /// rog1's and mcc2's shipped records and gra1's day, word for word.
    const RECORDS: &[u8] = b"mission=mcc2 globalintensity=130 tile_ground=7000 grounddelta=10 ground_max=160000 shadowtable=15 gclip=1500,500000,500000 amb=10,10,10 wa=35,35,55,D,-1,-1,0 wb=0,0,30,D,1,1,0 fog=0,0,10 density=0,0,64000 sky=0,0,20 skyAnim=.01,.05\n\
mission=gra1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=252,236,143,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=0,0,0 density=0,0,0 sky=251,113,45 skyAnim=.01,.05\n\
mission=rog1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=255,255,200,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=200,200,200 density=24000,0,128000 sky=64,64,255 skyAnim=.01,.05\n";

    #[test]
    fn the_lever_names_a_night_or_nothing() {
        for off in [
            None,
            Some(""),
            Some("0"),
            Some("off"),
            Some(" OFF "),
            Some("day"),
        ] {
            assert_eq!(mas4_night_record(off), None, "{off:?}");
        }
        for on in ["1", "on", "night", " On "] {
            assert_eq!(mas4_night_record(Some(on)).as_deref(), Some("mcc2"), "{on}");
        }
        assert_eq!(mas4_night_record(Some("BET2")).as_deref(), Some("bet2"));
    }

    #[test]
    fn rog1_takes_the_night_records_light_fog_and_sky_and_keeps_its_ground() {
        let mut parameters = mercs_formats::skygnd::parse(RECORDS);
        let before = parameters.clone();
        assert!(!reads_night(parameters.get("rog1").unwrap()));
        let line = lay_night_over(&mut parameters, "rog1scn1", "mcc2").expect("laid");
        assert!(line.contains("mcc2"), "{line}");
        let rog1 = parameters.get("rog1").unwrap();
        let mcc2 = parameters.get("mcc2").unwrap();
        assert!(reads_night(rog1));
        assert_eq!(rog1.mission, "rog1");
        assert_eq!(rog1.sky, mcc2.sky);
        assert_eq!(rog1.sky_animation, mcc2.sky_animation);
        assert_eq!(rog1.scene_lights(), mcc2.scene_lights());
        assert_eq!(rog1.fog_colour(), mcc2.fog_colour());
        assert_eq!(rog1.density(), mcc2.density());
        assert_eq!(background_for(&parameters, "rog1scn1"), [0, 0, 20, 255]);
        assert_eq!(
            lighting_for(&parameters, "rog1scn1"),
            lighting_for(&parameters, "mcc2scn1")
        );
        // The ground and every key a night does not lend stay rog1's own.
        let own = before.get("rog1").unwrap();
        assert_eq!(rog1.tile_ground, own.tile_ground);
        assert_eq!(rog1.ground_max, own.ground_max);
        assert_eq!(rog1.ground_extent(), own.ground_extent());
        for (key, value) in &own.other {
            if !NIGHT_KEYS.contains(&key.as_str()) {
                assert_eq!(rog1.other.get(key), Some(value), "{key}");
            }
        }
        // Nothing else moved.
        for key in ["mcc2", "gra1"] {
            assert_eq!(parameters.get(key), before.get(key), "{key}");
        }
    }

    #[test]
    fn only_mas4s_scene_and_only_a_night() {
        let mut parameters = mercs_formats::skygnd::parse(RECORDS);
        let before = parameters.clone();
        assert!(lay_night_over(&mut parameters, "gra1scn1", "mcc2").is_err());
        assert!(lay_night_over(&mut parameters, "rog1scn1", "gra1").is_err());
        assert!(lay_night_over(&mut parameters, "rog1scn1", "none").is_err());
        assert_eq!(parameters, before);
    }

    /// The shipped file: rog1's own record is a day's, the eight night
    /// records are the ones the night windows know, and each lays over rog1
    /// as a night with rog1's ground untouched.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn the_shipped_nights_lay_over_rog1_and_leave_its_ground() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let shipped = read_beside(Path::new(&archive));
        let own = shipped.get("rog1").expect("rog1's record").clone();
        assert!(!reads_night(&own));
        let nights: Vec<&str> = shipped
            .missions
            .iter()
            .filter(|record| reads_night(record))
            .map(|record| record.mission.as_str())
            .collect();
        assert_eq!(
            nights,
            [
                "mcc2", "sol3", "bet2", "bet4", "gra2", "gra5", "out3", "tra3"
            ]
        );
        for night in nights {
            let mut parameters = shipped.clone();
            lay_night_over(&mut parameters, "rog1scn1", night).expect(night);
            let rog1 = parameters.get("rog1").unwrap();
            assert!(reads_night(rog1), "{night}");
            assert_eq!(rog1.ground_extent(), own.ground_extent(), "{night}");
            assert_eq!(
                lighting_for(&parameters, "rog1scn1"),
                lighting_for(&shipped, &format!("{night}scn1")),
                "{night}"
            );
        }
        // The lever's own word: mcc2's sky, 0,0,20, and its near-black fog
        // complete at 128,000, where rog1's own pale fog reaches 256,000.
        let mut parameters = shipped.clone();
        let night = mas4_night_record(Some("on")).unwrap();
        lay_night_over(&mut parameters, "rog1scn1", &night).unwrap();
        assert_eq!(background_for(&parameters, "rog1scn1"), [0, 0, 20, 255]);
        let rog1 = parameters.get("rog1").unwrap();
        assert_eq!(rog1.fog_colour(), Some([0, 0, 10]));
        assert_eq!(rog1.fog_distance(), Some(128_000.0));
        assert_eq!(own.fog_distance(), Some(256_000.0));
    }
}
