//! **Every scene's CD track**, read through `mercs_assets::mission_music` and
//! held to the research census (kept outside the repository), which read the same chunks independently in both archives.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_mission_music:: -- --ignored --nocapture
//! ```
//!
//! 104 of the 108 scenes carry one `MUSI` naming CD tracks 2 to 22 (no 19:
//! that is the 8-bit media's `FRE6.MWM` only); the four training scenes carry
//! none and are silent. No device is opened.

use mercs_assets::mission_music::{self, Selection};
use mercs_assets::mission_runtime;
use mercs_formats::bwd;
use std::collections::BTreeSet;

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// The census, scene by scene; `0` is no `MUSI`.
#[rustfmt::skip]
const CENSUS: [(&str, u8); 108] = [
    ("bet1scn1", 2), ("bet2scn1", 3), ("bet3scn1", 10), ("bet4scn1", 3), ("bet5scn1", 10),
    ("big1scn1", 12), ("buz1scn1", 21), ("dom1scn1", 15), ("dou1scn1", 11), ("dow2scn1", 2),
    ("gra1scn1", 9), ("gra2scn1", 17), ("gra3scn1", 20), ("gra4scn1", 17), ("gra5scn1", 18),
    ("iva1scn1", 2), ("iva2scn1", 14), ("iva3scn1", 3), ("iva4scn1", 14), ("iva5scn1", 3),
    ("lut1scn1", 22), ("lut2scn1", 21), ("lut3scn1", 17), ("lut4scn1", 21), ("lut5scn1", 20),
    ("lut6scn1", 17), ("mcc1scn1", 10), ("mcc2scn1", 6), ("mcc3scn1", 12), ("mcc4scn1", 5),
    ("mcc5scn1", 6), ("mcc6scn1", 12), ("mcc7scn1", 5), ("med1scn1", 2), ("mis0scn1", 8),
    ("mis0scn2", 7), ("mis0scn3", 6), ("mis0scn4", 5), ("mis1scn1", 2), ("mis1scn2", 3),
    ("mis1scn3", 4), ("mis1scn4", 5), ("mis2scn1", 7), ("mis2scn2", 8), ("mis2scn3", 9),
    ("mis2scn4", 10), ("mis3scn1", 12), ("mis3scn2", 13), ("mis3scn3", 14), ("mis3scn4", 15),
    ("mis4scn1", 17), ("mis4scn2", 18), ("mis4scn3", 17), ("mis4scn4", 16), ("mis5scn1", 15),
    ("mis5scn2", 14), ("mis5scn3", 13), ("mis5scn4", 12), ("mis6scn1", 10), ("mis6scn2", 9),
    ("mis6scn3", 8), ("mis6scn4", 7), ("mis7scn1", 10), ("mis7scn2", 9), ("mis7scn3", 8),
    ("mis7scn4", 7), ("mis8scn1", 17), ("mis8scn2", 16), ("mis8scn3", 15), ("mis8scn4", 14),
    ("mis9scn1", 12), ("mis9scn2", 11), ("mis9scn3", 10), ("mis9scn4", 9), ("mou1scn1", 15),
    ("myb1scn1", 20), ("out1scn1", 14), ("out2scn1", 11), ("out3scn1", 17), ("out4scn1", 20),
    ("rec1scn1", 10), ("rec2scn1", 20), ("rev1scn1", 11), ("rog1scn1", 16), ("sig1scn1", 22),
    ("sig2scn1", 9), ("sig3scn1", 10), ("sig4scn1", 10), ("sol1scn1", 15), ("sol2scn1", 11),
    ("sol3scn1", 18), ("sol4scn1", 13), ("sol5scn1", 7), ("sol6scn1", 5), ("spa1scn1", 4),
    ("spa2scn1", 18), ("spa3scn1", 21), ("sur1scn1", 13), ("tra1scn1", 0), ("tra2scn1", 0),
    ("tra3scn1", 0), ("tra4scn1", 0), ("wol1scn1", 12), ("wol2scn1", 7), ("wol3scn1", 18),
    ("wol4scn1", 9), ("wol5scn1", 18), ("wou1scn1", 12),
];

#[test]
#[ignore = "requires MERCS_PRJ"]
fn every_scene_plays_its_recovered_cd_track_and_training_none() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = mission_runtime::bwd_resources(&bytes);
    let mut tracks = BTreeSet::new();
    for (scene, expected) in CENSUS {
        let resource = resources
            .get(scene)
            .unwrap_or_else(|| panic!("{scene} is not in the BWD group"));
        let selection = mission_music::selection(&bytes, resource);
        match expected {
            0 => assert_eq!(selection, Selection::NoMusic, "{scene}"),
            track => {
                assert_eq!(selection.track(), Some(track), "{scene}: {selection:?}");
                let Selection::Track { name, second, .. } = &selection else {
                    unreachable!()
                };
                assert!(
                    name.eq_ignore_ascii_case(&format!("TRACK{track}")),
                    "{scene}: the record {name} for track {track}"
                );
                assert_eq!(*second, 0, "{scene}: every shipped second integer is zero");
                tracks.insert(track);
            }
        }
    }
    assert_eq!(
        tracks,
        (2..=22).filter(|t| *t != 19).collect::<BTreeSet<u8>>(),
        "the tracks the 16-bit archive selects"
    );

    // **No scene left out**: every resource that carries a `MUSI` or a `STAR`
    // (a mission) is one the census names.
    let named: BTreeSet<&str> = CENSUS.iter().map(|(s, _)| *s).collect();
    let mut carriers = 0;
    for (name, resource) in &resources {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        let carries = file.chunks.iter().any(|c| c.tag == "MUSI");
        let mission = file.chunks.iter().any(|c| c.tag == "STAR");
        if carries {
            carriers += 1;
        }
        if carries || mission {
            assert!(named.contains(name.as_str()), "{name} is not in the census");
        }
    }
    assert_eq!(carriers, 104, "resources carrying a MUSI");
    println!("corpus_mission_music: 108 scenes, 104 MUSI, tracks {tracks:?}");
}

/// The `MUS` group's own records: `TRACK0` names track 0, which the
/// original's table-of-contents check refuses, so it is no music.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_mus_group_holds_track_zero_and_two_to_twenty_six() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let group = mercs_formats::prj_directory::parse_group(&bytes, "MUS").expect("MUS group");
    let mut seen = BTreeSet::new();
    for symbol in &group.symbols {
        let entry = group
            .resources
            .iter()
            .find(|r| r.id == symbol.resource_id)
            .expect("the symbol's resource");
        let content =
            mercs_formats::prj_directory::resource_content(&bytes, entry).expect("content");
        let (track, second) = mission_music::parse_record(content).expect("\"%d %d\"");
        assert_eq!(
            symbol.name.to_ascii_uppercase(),
            format!("TRACK{track}"),
            "a record's symbol names its own track"
        );
        assert_eq!(second, 0);
        seen.insert(track);
    }
    let mut expected: BTreeSet<i32> = (2..=26).collect();
    expected.insert(0);
    assert_eq!(seen, expected);
}
