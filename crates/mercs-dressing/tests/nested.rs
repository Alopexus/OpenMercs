//! **The nested library** (N10, `props::Form::Nested`): each coarser level a
//! subset of the finer one, every level but the last carrying morph targets
//! that land on the next, and the legacy library left byte for byte.

mod support;
use support::native;

use std::sync::OnceLock;

use mercs_dressing::biome::Biome;
use mercs_dressing::continuity;
use mercs_dressing::package::{self, Library, Sizes};
use mercs_dressing::props::{Form, Kind, LEVELS};

/// The library tests' sizes: the meshes do not depend on them.
const SMALL: Sizes = Sizes {
    bark: 32,
    rock: 32,
    foliage: 128,
};

fn both() -> &'static Vec<(Library, Library)> {
    static BUILT: OnceLock<Vec<(Library, Library)>> = OnceLock::new();
    BUILT.get_or_init(|| {
        Biome::ALL
            .iter()
            .map(|&b| {
                (
                    package::build_form(0, b, SMALL, Form::Legacy),
                    package::build_form(0, b, SMALL, Form::Nested),
                )
            })
            .collect()
    })
}

/// Level 0 is the legacy level 0 for every prop but a grass tuft (whose
/// leans alternate within its subsets); shrubs and rocks keep every legacy
/// level; every level keeps its budget and is well formed, targets and all;
/// and only the last level carries no morph.
#[test]
fn the_nested_library_keeps_the_legacy_shapes_and_adds_the_morphs() {
    for (legacy, nested) in both() {
        assert_eq!(legacy.props.len(), nested.props.len());
        for (old, new) in legacy.props.iter().zip(&nested.props) {
            assert_eq!(old.name, new.name);
            let kept_levels = match new.kind {
                // The ground cover's levels are nested in both forms (item
                // 11): the legacy form only drops their morphs.
                Kind::Shrub
                | Kind::Rock
                | Kind::Stone
                | Kind::Succulent
                | Kind::Cover
                | Kind::Piece => LEVELS,
                Kind::Grass => 0,
                Kind::Broadleaf | Kind::Conifer | Kind::Snag => 1,
            };
            for l in 0..LEVELS {
                if l < kept_levels {
                    assert_eq!(old.levels[l].len(), new.levels[l].len(), "{} {l}", new.name);
                    for (a, b) in old.levels[l].iter().zip(&new.levels[l]) {
                        assert_eq!(a.mesh.positions, b.mesh.positions, "{} {l}", new.name);
                        assert_eq!(a.mesh.indices, b.mesh.indices, "{} {l}", new.name);
                        assert_eq!(a.mesh.uvs, b.mesh.uvs, "{} {l}", new.name);
                    }
                }
                // Trees' coarser wood is the legacy wood too.
                if matches!(new.kind, Kind::Broadleaf | Kind::Conifer | Kind::Snag) {
                    assert_eq!(
                        old.levels[l][0].mesh.positions, new.levels[l][0].mesh.positions,
                        "{} {l}'s wood",
                        new.name
                    );
                }
                let budget = new.kind.budget()[l];
                assert!(
                    new.triangles(l) <= budget,
                    "{} level {l} over budget",
                    new.name
                );
                for part in &new.levels[l] {
                    part.mesh
                        .check()
                        .unwrap_or_else(|e| panic!("{} level {l}: {e}", new.name));
                    assert_eq!(
                        part.mesh.morph.is_some(),
                        l + 1 < LEVELS,
                        "{} level {l}: a morph only short of the last level",
                        new.name
                    );
                }
                for part in &old.levels[l] {
                    assert!(part.mesh.morph.is_none(), "the legacy form has no targets");
                }
            }
        }
    }
}

/// **A fully morphed level draws the next level**: no silhouette change at
/// the switch for a tree, a shrub or a rock, at any of eight azimuths;
/// a grass blade's texture (a tuft's, or a dry grass clump's) lies on its
/// straightened trapezoid a little differently (the residual's only
/// source, bounded here). The positive
/// control is the legacy library's own switch, which the instrument sees.
#[test]
fn a_fully_morphed_level_draws_the_next_level() {
    let mut worst_grass = 0.0f64;
    for (legacy, nested) in both() {
        for (old, new) in legacy.props.iter().zip(&nested.props) {
            let before = continuity::boundaries(old, &legacy.maps);
            let after = continuity::boundaries(new, &nested.maps);
            for (b, a) in before.iter().zip(&after) {
                assert!(b.residual_worst.is_none(), "the legacy form has no morph");
                let residual = a.residual_worst.expect("a nested level morphs");
                // A dry grass clump's tapered cards (item 11) are blades
                // too, and so are the meadow's other grasses (section 10).
                if new.kind == Kind::Grass || new.name.starts_with("grass_") {
                    worst_grass = worst_grass.max(residual.block);
                    assert!(residual.block < 0.12, "{}: {residual:?}", new.name);
                } else {
                    assert!(
                        residual.pixel < 2e-3 && residual.block < 2e-3,
                        "{} from level {}: {residual:?}",
                        new.name,
                        a.level
                    );
                }
                // The instrument sees a hard switch (rocks change least).
                assert!(
                    b.switch_mean.block > 0.01,
                    "{} from level {}: {:?}",
                    old.name,
                    b.level,
                    b.switch_mean
                );
            }
        }
    }
    println!("worst grass residual {worst_grass:.4}");
}

/// A nested tree's cards are subsets: every coarser card a finer card's, by
/// foot and direction; the legacy library's trees draw theirs afresh where
/// a level thins them (a level with room for every card keeps them, which
/// is why the conifers' first switch is small). (A shrub's are nested in
/// both forms, but pressed onto the ground, so the foot test misses some;
/// the residual test holds them.)
#[test]
fn a_nested_trees_coarser_cards_are_its_finer_cards() {
    let mut legacy_least = 1.0f64;
    for (legacy, nested) in both() {
        for (old, new) in legacy.props.iter().zip(&nested.props) {
            if !matches!(new.kind, Kind::Broadleaf | Kind::Conifer | Kind::Snag) {
                continue;
            }
            for l in 0..LEVELS - 1 {
                if let Some(shared) = continuity::shared_cards(&new.levels[l], &new.levels[l + 1]) {
                    assert!(
                        (shared - 1.0).abs() < 1e-9,
                        "{} level {}: {shared}",
                        new.name,
                        l + 1
                    );
                }
                if matches!(old.kind, Kind::Broadleaf | Kind::Conifer | Kind::Snag)
                    && let Some(shared) =
                        continuity::shared_cards(&old.levels[l], &old.levels[l + 1])
                {
                    legacy_least = legacy_least.min(shared);
                }
            }
        }
    }
    println!("the legacy trees' least shared share: {legacy_least:.3}");
    assert!(legacy_least < 0.2, "the control: {legacy_least}");
}

/// The nested package carries its targets in the model and names its form;
/// the legacy package's model and manifest are the reviewed ones (their
/// fingerprints stay pinned in `library.rs`). Pinned here too.
#[test]
fn the_nested_package_carries_its_targets_and_its_fingerprints_are_pinned() {
    let found: Vec<(&str, String)> = both()
        .iter()
        .map(|(_, n)| (n.biome.name(), format!("{:016x}", n.fingerprint())))
        .collect();
    println!("{found:?}");
    for (legacy, nested) in both() {
        assert!(legacy.manifest().get("lod_form").is_none());
        assert_eq!(nested.manifest()["lod_form"], "nested1");
        let text = |l: &Library| {
            let glb = l.glb();
            let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
            String::from_utf8_lossy(&glb[20..20 + len]).into_owned()
        };
        assert!(!text(legacy).contains("_MORPH"));
        for key in [
            "_MORPH_POSITION",
            "_MORPH_NORMAL",
            "_MORPH_UV",
            "_MORPH_SWAY",
        ] {
            assert!(text(nested).contains(key), "{key}");
        }
        assert_eq!(
            legacy.maps, nested.maps,
            "the maps are the same in both forms"
        );
    }
    let pinned = [
        // Generator version 2 (item 11): the atlas's sixteen cells, and
        // the grassland's ground cover. Version 3: every other biome's set
        // pieces (the grassland's unchanged, the control). Version 4: the
        // desert's tumbleweed radiating (every other biome's, the control).
        // Version 5: the rock's bedded outcrop and the ice's shard clusters
        // (the desert's, the grassland's and the burnt forest's, the
        // control). Version 6: the grassland's variety (ADR 0201 section
        // 10; every other biome's, the control). Version 7: the desert's
        // ribcage, every rib at every level and half the size (ADR 0201
        // section 11; every other biome's, the control). Version 8: every
        // biome's grass tufts fanned out and the grassland's fans lower
        // (ADR 0206 section 6); every biome moved, no control.
        ("desert", native("7167fbe18a7bccfd", "7255d88926f78b11")),
        ("ice", native("cc72a2ca45737d5b", "e8f309c0bc4f92d1")),
        ("grassland", native("8c3ca12753a055cd", "91e18bd6303dde9a")),
        ("rock", native("488e7adfc5625eb6", "68d518c4110ae3bb")),
        (
            "burnt_forest",
            native("c5379f588e13589e", "31fd8d2ed5bcd644"),
        ),
    ];
    for ((b, f), (pb, pf)) in found.iter().zip(pinned) {
        assert_eq!((*b, f.as_str()), (pb, pf));
    }
}

/// The cache keeps the forms apart: the legacy folder is the reviewed one.
#[test]
fn the_cache_keeps_the_two_forms_in_their_own_folders() {
    use mercs_dressing::cache::Cache;
    let cache = Cache::at("root");
    let legacy = cache.folder_form(Biome::Desert, 0, Sizes::DEFAULT, Form::Legacy);
    assert_eq!(legacy, cache.folder(Biome::Desert, 0, Sizes::DEFAULT));
    assert!(legacy.ends_with("p2-g8-s0-512-1024-2048/desert"));
    let nested = cache.folder_form(Biome::Desert, 0, Sizes::DEFAULT, Form::Nested);
    assert!(nested.ends_with("p2-g8-s0-512-1024-2048-nested1/desert"));
}
