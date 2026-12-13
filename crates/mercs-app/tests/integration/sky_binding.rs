//! Archive census for the recovered missing-channel draw rejection (S1).
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use std::collections::BTreeMap;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn missing_sky_channels_are_omitted_before_both_renderers() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(path).expect("read archive");
    let resources = assembly::bwd_resources(&bytes);
    let mut affected = BTreeMap::new();
    let mut dome_scenes = 0;
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let built = world::assemble(&bytes, &closure);
        if !built.resources.iter().any(|resource| resource.backdrop) {
            continue;
        }
        dome_scenes += 1;
        let mut omitted = BTreeMap::new();
        for (channel, reason) in &built.backdrop_unbound {
            assert_eq!(
                *reason,
                mercs_assets::face_images::Unbound::RegistryIdUnbound,
                "{scene}"
            );
            assert!(
                built
                    .registry
                    .id(*channel)
                    .is_none_or(|state| state.state < 0),
                "{scene}: must be an absent/disabled registry slot, not a corrupt image"
            );
            *omitted.entry(*channel).or_insert(0_usize) += 1;
        }
        let mut bound = BTreeMap::new();
        for face in &built.backdrop_faces {
            assert!(
                face.image.is_some(),
                "{scene}: unexpected authored flat face"
            );
            *bound.entry(face.channel).or_insert(0_usize) += 1;
        }
        println!(
            "{scene}: drawn={} bound={bound:x?} omitted={omitted:x?}",
            built.backdrop_faces.len()
        );
        if !omitted.is_empty() {
            affected.insert(scene.clone(), omitted);
        }
        if scene.eq_ignore_ascii_case("buz1scn1") {
            assert!(built.backdrop_faces.is_empty());
            assert!(built.backdrop.is_empty());
            assert_eq!(built.backdrop_unbound.len(), 19);
        }
        assert_eq!(
            built.backdrop.len(),
            built
                .backdrop_faces
                .iter()
                .map(|f| f.corners - 2)
                .sum::<usize>()
        );
    }
    println!(
        "dome scenes={dome_scenes}; affected={} {affected:x?}",
        affected.len()
    );
    assert_eq!(dome_scenes, 67);
    let expected: BTreeMap<String, BTreeMap<u16, usize>> = EXPECTED
        .iter()
        .map(|(scene, channels)| ((*scene).to_owned(), channels.iter().copied().collect()))
        .collect();
    assert_eq!(affected, expected);
}

// Independently counted from the saved stage-A per-face archive dump.
const EXPECTED: &[(&str, &[(u16, usize)])] = &[
    ("big1scn1", &[(0x17C, 1)]),
    (
        "buz1scn1",
        &[
            (0x15D, 2),
            (0x16C, 6),
            (0x16D, 6),
            (0x17C, 1),
            (0x17D, 1),
            (0x18C, 1),
            (0x18D, 2),
        ],
    ),
    ("dom1scn1", &[(0x17C, 1)]),
    ("dou1scn1", &[(0x17C, 1)]),
    ("dow2scn1", &[(0x17C, 1)]),
    ("gra1scn1", &[(0x17C, 1), (0x18C, 1)]),
    ("gra2scn1", &[(0x17C, 1), (0x17D, 1), (0x18C, 1)]),
    ("gra3scn1", &[(0x17C, 1), (0x18C, 1)]),
    ("gra4scn1", &[(0x17C, 1), (0x18C, 1)]),
    ("gra5scn1", &[(0x17C, 1), (0x17D, 1), (0x18C, 1)]),
    ("iva1scn1", &[(0x17C, 1)]),
    ("iva2scn1", &[(0x17C, 1)]),
    ("iva3scn1", &[(0x17C, 1)]),
    ("iva4scn1", &[(0x17C, 1)]),
    ("iva5scn1", &[(0x17C, 1)]),
    ("lut1scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("lut2scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("lut3scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("lut4scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("lut5scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("lut6scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("mcc2scn1", &[(0x17D, 1)]),
    ("med1scn1", &[(0x17C, 1)]),
    ("mou1scn1", &[(0x17C, 1)]),
    ("myb1scn1", &[(0x17C, 1)]),
    ("out3scn1", &[(0x17D, 1), (0x18C, 1)]),
    ("rec1scn1", &[(0x17C, 1)]),
    ("rec2scn1", &[(0x17C, 1)]),
    ("rev1scn1", &[(0x17C, 1)]),
    ("rog1scn1", &[(0x17C, 1)]),
    (
        "sol1scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x17C, 1), (0x18D, 2)],
    ),
    (
        "sol2scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x17C, 1), (0x18D, 2)],
    ),
    (
        "sol3scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x18C, 1), (0x18D, 2)],
    ),
    (
        "sol4scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x17C, 1), (0x18D, 2)],
    ),
    (
        "sol5scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x17C, 1), (0x18D, 2)],
    ),
    (
        "sol6scn1",
        &[(0x15D, 2), (0x16C, 6), (0x16D, 6), (0x17C, 1), (0x18D, 2)],
    ),
    ("spa2scn1", &[(0x15D, 1)]),
    ("sur1scn1", &[(0x17C, 1)]),
    ("tra1scn1", &[(0x17C, 1)]),
    ("tra3scn1", &[(0x17D, 1)]),
    ("wol1scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("wol2scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("wol3scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("wol4scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("wol5scn1", &[(0x17C, 1), (0x17D, 1)]),
    ("wou1scn1", &[(0x17C, 1)]),
];
