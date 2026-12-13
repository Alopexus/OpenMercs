use super::*;
use crate::progression::AuthoredPerson;
use mercs_formats::{
    campaign::Definition,
    mek::{self, MekConfig},
};
struct Source {
    catalog: Catalog,
    missing: bool,
}
impl Source {
    fn new() -> Self {
        Self {
            catalog: Catalog {
                environments: vec!["test".into(); 55],
                planets: vec!["Test planet".into(); 15],
                planet_homes: (0..15).map(|i| (i % 3, i * 3)).collect(),
                factions: (0..7)
                    .map(|i| (format!("Faction {i}"), format!("F{i}"), format!("F{i}")))
                    .collect(),
                pilots: (0..13).map(|i| format!("Pilot {i}")).collect(),
                chassis: [11, 10, 8, 18]
                    .into_iter()
                    .map(|n| vec![("tst".into(), "testmech".into()); n])
                    .collect(),
                debrief_success: String::new(),
                debrief_failure: String::new(),
            },
            missing: false,
        }
    }
}
impl ResourceSource for Source {
    fn definition(&self, _: &str) -> Option<Definition> {
        None
    }
    fn person(&self, _: &str) -> Option<AuthoredPerson> {
        None
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        mek::parse(&vec![0; mek::FIXED_LEN + mek::TRAILER_LEN]).ok()
    }
    fn random_catalog(&self) -> Option<&Catalog> {
        Some(&self.catalog)
    }
    fn random_bwd(&self, _: &str) -> Option<Vec<u8>> {
        (!self.missing).then(|| resources::Bwd::new().finish())
    }
}
#[test]
fn crt_sequence_and_endpoint_are_host_independent() {
    let mut rng = Rng(1);
    assert_eq!(
        [rng.next(), rng.next(), rng.next(), rng.next(), rng.next()],
        [41, 18467, 6334, 26500, 19169]
    );
    for seed in 0..100_000 {
        assert!((1..=3).contains(&Rng(seed).range(1, 3)));
    }
}
#[test]
fn packing_skips_the_origin_and_uses_integer_transforms() {
    let placed = pack(&(0..24).collect::<Vec<_>>());
    assert_eq!(placed.len(), 5);
    assert_eq!(placed[0], (0, -89500, -89500));
    assert!(
        !placed
            .iter()
            .any(|(_, x, z)| x.abs() < 35500 && z.abs() < 35500)
    );
    let mut b = resources::Bwd::new();
    b.begin(100, 200);
    b.end();
    let bytes = b.finish();
    assert_eq!(&bytes[20..24], &1_i32.to_le_bytes());
    assert_eq!(&bytes[44..48], &100_i32.to_le_bytes());
}
#[test]
fn generated_offers_are_repeatable_distinct_and_bounded() {
    let source = Source::new();
    let a = generate("RAN1CAM1", 3044, 1, &source).unwrap();
    assert_eq!(a, generate("RAN1CAM1", 3044, 1, &source).unwrap());
    assert_ne!(a, generate("RAN1CAM1", 3044, 10000, &source).unwrap());
    assert_eq!(a.resources.len(), 5);
    assert_eq!(a.year, 3044);
    assert!(a.briefing.starts_with("Search and destroy"));
    assert!(
        generate("RAN1CAM1", 3044, 65000, &source)
            .unwrap()
            .briefing
            .starts_with("Defend")
    );
    assert!(
        generate("RAN1CAM1", 3044, 10000, &source)
            .unwrap()
            .briefing
            .starts_with("Reconnaissance")
    );
    for year in [3044, 3046, 3048, 3050, 3054, -1] {
        for seed in [1, 10000, 65000] {
            let g = generate("RANACAM1", year, seed, &source).unwrap();
            assert!(g.resources.contains_key("ran0scn1"));
            let mut count = 0;
            for (name, bytes) in &g.resources {
                let parsed = mercs_formats::bwd::parse(bytes).unwrap();
                if name.starts_with("en") {
                    let spawns: Vec<_> =
                        parsed.chunks.iter().filter(|c| c.tag == "GPS\0").collect();
                    assert!((1..=3).contains(&spawns.len()));
                    count += spawns.len();
                    for c in spawns {
                        let chunk = mercs_formats::bwd::chunk_bytes(bytes, c).unwrap();
                        assert!(
                            (1..=5)
                                .contains(&i16::from_le_bytes(chunk[16..18].try_into().unwrap()))
                        );
                    }
                }
            }
            assert!((1..=6).contains(&count));
        }
    }
}
#[test]
fn missing_resources_and_unsupported_catalogs_refuse_generation() {
    let mut source = Source::new();
    source.missing = true;
    assert!(
        generate("RAN1CAM1", 3044, 1, &source)
            .unwrap_err()
            .contains("missing")
    );
    assert!(generate("RAN1CAM1", 3043, 1, &source).is_err());
    assert!(Catalog::from_shell(b"synthetic unsupported image").is_err());
}
