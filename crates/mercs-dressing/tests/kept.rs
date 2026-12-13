//! **The snags' kept branches** (N21, `props::Form::NestedKept`): a dead
//! snag's coarser levels keep every branch and twig card of its level 0,
//! as cheaper tubes, so no branch grows out of its parent as the eye comes
//! near; every other prop is N10's nested library to the byte. And the
//! form the client draws by default, `Form::NestedFull`: level 0 at every
//! level.

mod support;
use support::native;

use std::sync::OnceLock;

use mercs_dressing::biome::Biome;
use mercs_dressing::continuity;
use mercs_dressing::package::{self, Library, Sizes};
use mercs_dressing::props::{Form, KEPT_SNAG_BUDGET, Kind, LEVELS, Part};

/// The library tests' sizes: the meshes do not depend on them.
const SMALL: Sizes = Sizes {
    bark: 32,
    rock: 32,
    foliage: 128,
};

/// Each biome's library as N10 nests it, with kept branches, and full.
fn forms() -> &'static Vec<[Library; 3]> {
    static BUILT: OnceLock<Vec<[Library; 3]>> = OnceLock::new();
    BUILT.get_or_init(|| {
        Biome::ALL
            .iter()
            .map(|&b| {
                [Form::Nested, Form::NestedKept, Form::NestedFull]
                    .map(|form| package::build_form(0, b, SMALL, form))
            })
            .collect()
    })
}

fn same_parts(a: &[Part], b: &[Part]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.material == y.material
                && x.mesh.positions == y.mesh.positions
                && x.mesh.normals == y.mesh.normals
                && x.mesh.uvs == y.mesh.uvs
                && x.mesh.sway == y.mesh.sway
                && x.mesh.indices == y.mesh.indices
                && x.mesh.morph == y.mesh.morph
        })
}

/// Only the snags differ: every other prop of every biome, every level and
/// every morph target, is N10's; the maps are the same; and the biomes that
/// place no snag are the same library to the fingerprint.
#[test]
fn every_prop_but_a_snag_is_n10s_to_the_byte() {
    for [nested, kept, full] in forms() {
        for other in [kept, full] {
            assert_eq!(nested.props.len(), other.props.len());
            assert_eq!(nested.maps, other.maps);
            for (a, b) in nested.props.iter().zip(&other.props) {
                assert_eq!(a.name, b.name);
                if a.kind == Kind::Snag {
                    continue;
                }
                for l in 0..LEVELS {
                    assert!(
                        same_parts(&a.levels[l], &b.levels[l]),
                        "{} level {l}",
                        a.name
                    );
                }
            }
            if !nested.props.iter().any(|p| p.kind == Kind::Snag) {
                assert_eq!(nested.fingerprint(), other.fingerprint());
            }
        }
    }
}

/// A kept snag: level 0 is N10's (and so the legacy one); every level keeps
/// to [`KEPT_SNAG_BUDGET`] and coarsens, carries every twig card level 0
/// has, morphs exactly onto the next (the census's residual) and keeps far
/// more of level 0's silhouette than N10's levels do, which is the control.
#[test]
fn a_kept_snag_keeps_every_branch_at_every_level() {
    let mut seen = 0;
    for [nested, kept, _] in forms() {
        for (old, new) in nested.props.iter().zip(&kept.props) {
            if new.kind != Kind::Snag {
                continue;
            }
            seen += 1;
            // Level 0 is N10's; only its morph targets differ.
            assert_eq!(old.levels[0].len(), new.levels[0].len());
            for (a, b) in old.levels[0].iter().zip(&new.levels[0]) {
                assert_eq!(a.mesh.positions, b.mesh.positions, "{}", new.name);
                assert_eq!(a.mesh.indices, b.mesh.indices, "{}", new.name);
                assert_eq!(a.mesh.uvs, b.mesh.uvs, "{}", new.name);
            }
            let counts: Vec<u32> = (0..LEVELS).map(|l| new.triangles(l)).collect();
            println!(
                "{:<16} N10 {:?} kept {counts:?}",
                new.name,
                (0..LEVELS).map(|l| old.triangles(l)).collect::<Vec<_>>()
            );
            for l in 0..LEVELS {
                assert!(counts[l] <= KEPT_SNAG_BUDGET[l], "{} level {l}", new.name);
                assert_eq!(new.kind.budget_in(Form::NestedKept), KEPT_SNAG_BUDGET);
                for part in &new.levels[l] {
                    part.mesh
                        .check()
                        .unwrap_or_else(|e| panic!("{} level {l}: {e}", new.name));
                    assert_eq!(part.mesh.morph.is_some(), l + 1 < LEVELS);
                }
                // Every twig card at every level, as level 0 lays it.
                let cards = |parts: &[Part]| -> Vec<[f32; 3]> {
                    parts
                        .iter()
                        .filter(|p| p.material.cutout())
                        .flat_map(|p| p.mesh.positions.clone())
                        .collect()
                };
                assert_eq!(
                    cards(&new.levels[l]),
                    cards(&new.levels[0]),
                    "{} level {l}'s cards",
                    new.name
                );
            }
            assert!(counts[1] < counts[0] && counts[2] < counts[1], "{counts:?}");
            for b in continuity::boundaries(new, &kept.maps) {
                let r = b.residual_worst.expect("a morph");
                assert!(
                    r.block < 0.01 && r.pixel < 0.01,
                    "{} from {}: {r:?}",
                    new.name,
                    b.level
                );
            }
            let ours = continuity::from_finest(new, &kept.maps);
            let theirs = continuity::from_finest(old, &nested.maps);
            println!(
                "{:<16} lost from level 0: N10 {:.3} {:.3}, kept {:.3} {:.3}",
                new.name, theirs[0].1, theirs[1].1, ours[0].1, ours[1].1
            );
            assert!(
                theirs[1].1 > 0.45,
                "the control: N10's level 2 loses {}",
                theirs[1].1
            );
            assert!(ours[0].1 < 0.2 && ours[1].1 < 0.3, "{}: {ours:?}", new.name);
        }
    }
    assert_eq!(
        seen, 6,
        "three snags in the desert and three in the burnt forest"
    );
}

/// The full form draws level 0 at every level, its morphs leaving every
/// vertex where it is.
#[test]
fn a_full_snag_is_its_level_zero_at_every_level() {
    for [_, _, full] in forms() {
        for prop in full.props.iter().filter(|p| p.kind == Kind::Snag) {
            for l in 1..LEVELS {
                for (a, b) in prop.levels[0].iter().zip(&prop.levels[l]) {
                    assert_eq!(a.mesh.positions, b.mesh.positions);
                    assert_eq!(a.mesh.indices, b.mesh.indices);
                }
            }
            for l in 0..LEVELS - 1 {
                for part in &prop.levels[l] {
                    let morph = part.mesh.morph.as_ref().expect("a morph");
                    assert_eq!(morph.positions, part.mesh.positions);
                }
            }
        }
    }
}

/// Each form keeps its own cache folder and names itself in its manifest, so
/// a cache built under N10 is never read as N21's; pinned fingerprints.
#[test]
fn the_kept_forms_have_their_own_folders_and_pinned_fingerprints() {
    use mercs_dressing::cache::Cache;
    let cache = Cache::at("root");
    let folder = |form| cache.folder_form(Biome::Desert, 0, Sizes::DEFAULT, form);
    assert!(folder(Form::Nested).ends_with("p2-g8-s0-512-1024-2048-nested1/desert"));
    assert!(folder(Form::NestedKept).ends_with("p2-g8-s0-512-1024-2048-nested2/desert"));
    assert!(folder(Form::NestedFull).ends_with("p2-g8-s0-512-1024-2048-nested2-full/desert"));
    let found: Vec<(&str, String, String)> = forms()
        .iter()
        .map(|[_, k, f]| {
            assert_eq!(k.manifest()["lod_form"], "nested2");
            assert_eq!(f.manifest()["lod_form"], "nested2-full");
            (
                k.biome.name(),
                format!("{:016x}", k.fingerprint()),
                format!("{:016x}", f.fingerprint()),
            )
        })
        .collect();
    println!("{found:?}");
    let pinned = [
        // Generator version 2 (item 11): the atlas's sixteen cells moved
        // every foliage card's coordinates; no prop's shape moved. Version
        // 3: the set pieces after each biome's recipes. Version 4: the
        // desert's tumbleweed radiating (the burnt forest's, the control).
        // Version 5: the rock's and the ice's pieces (both of these, the
        // control). Version 7: the desert's ribcage, every rib at every
        // level and half the size (the burnt forest's, the control).
        // Version 8: both biomes' grass tufts fanned out (ADR 0206
        // section 6); no control.
        (
            "desert",
            native("11d9ccb495cdec02", "21f1eafb4335f54a"),
            native("ad277fb3e3e4bb03", "141255b5d6ad53fc"),
        ),
        (
            "burnt_forest",
            native("4e9635c30dadc59b", "754ed5331d533f21"),
            native("fc5130c105f6b47f", "340e7c77eabcba45"),
        ),
    ];
    for (b, k, f) in pinned {
        let row = found.iter().find(|r| r.0 == b).unwrap();
        assert_eq!((row.1.as_str(), row.2.as_str()), (k, f), "{b}");
    }
}
