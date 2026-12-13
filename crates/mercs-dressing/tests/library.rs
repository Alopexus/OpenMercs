//! The prop library's guarantees: the same seed gives the same bytes, every
//! level keeps to its triangle budget, every mesh is well formed and stands
//! on the ground, and the package is what the remade Mechs' reader takes.

mod support;
use support::native;

use std::sync::OnceLock;

use mercs_dressing::biome::Biome;
use mercs_dressing::package::{self, Library, Sizes};
use mercs_dressing::props::{self, Kind, LEVELS};
use mercs_dressing::scatter;

/// Small maps keep the tests quick; the meshes do not depend on map size.
const SMALL: Sizes = Sizes {
    bark: 32,
    rock: 32,
    foliage: 128,
};

fn libraries() -> &'static Vec<Library> {
    static BUILT: OnceLock<Vec<Library>> = OnceLock::new();
    BUILT.get_or_init(|| {
        Biome::ALL
            .iter()
            .map(|&b| package::build(0, b, SMALL))
            .collect()
    })
}

#[test]
fn the_same_seed_builds_the_same_library() {
    for library in libraries() {
        let again = package::build(0, library.biome, SMALL);
        assert!(
            again == *library,
            "{} rebuilt differently",
            library.biome.name()
        );
        assert_eq!(again.fingerprint(), library.fingerprint());
        assert_eq!(again.glb(), library.glb());
        assert_eq!(again.manifest(), library.manifest());
    }
}

#[test]
fn another_seed_builds_another_library() {
    let a = &libraries()[0];
    let b = package::build(1, a.biome, SMALL);
    assert_ne!(a.fingerprint(), b.fingerprint());
    for (pa, pb) in a.props.iter().zip(&b.props) {
        assert_ne!(
            pa.levels[0][0].mesh, pb.levels[0][0].mesh,
            "{} ignores the library seed",
            pa.name
        );
    }
    // Variants of one recipe differ from each other.
    let variants: Vec<_> = a
        .props
        .iter()
        .filter(|p| p.recipe == a.props[0].recipe)
        .collect();
    assert!(variants.len() >= 2);
    assert_ne!(variants[0].levels[0][0].mesh, variants[1].levels[0][0].mesh);
}

/// **The fingerprints at [`SMALL`] sizes, pinned.** A change here is a
/// change to every package: make it deliberately, bump
/// `props::GENERATOR_VERSION` with it, and update these. They hold in both
/// debug and release builds (checked when pinned; see `rng.rs` on `powi`),
/// on Windows x86-64. The burnt forest's took the volcanic set's place in
/// D3 (the owner's biome call): a new biome's name seeds new props, and the
/// other four are unchanged, so the generator's version stands.
#[test]
fn the_fingerprints_are_pinned() {
    let found: Vec<(&str, String)> = libraries()
        .iter()
        .map(|l| (l.biome.name(), format!("{:016x}", l.fingerprint())))
        .collect();
    println!("{found:?}");
    // Version 2 (item 11, ADR 0201): the foliage atlas's sixteen cells
    // moved every card's coordinates, and the grassland gained its ground
    // cover; the seeds kept version 1's streams (`props::SEED_VERSION`), so
    // no other prop's shape moved. Version 3: every biome but the
    // grassland gained its set pieces after its recipes; the grassland's
    // fingerprint is version 2's (c2136a3436fb4fcc), the control. Version
    // 4: the desert's tumbleweed's cards radiating from its centre (every
    // other biome's fingerprint version 3's, the control). Version 5: the
    // rock biome's bedded outcrop and the ice's shard clusters (the
    // desert's, the grassland's and the burnt forest's fingerprints version
    // 4's, the control). Version 6: the grassland's variety (ADR 0201
    // section 10: eight more atlas cells, nine more ground-cover kinds,
    // three bushes, each fan's variants its own); every other biome's
    // fingerprint version 5's, the control. Version 7: the desert's
    // ribcage keeps every rib at every level and is half the size (ADR
    // 0201 section 11); every other biome's fingerprint version 6's, the
    // control. Version 8: every biome's grass tufts fanned out wider than
    // tall and the grassland's fans lower (ADR 0206 section 6), so every
    // biome's fingerprint moved; no control.
    assert_eq!(props::GENERATOR_VERSION, 8);
    assert_eq!(props::SEED_VERSION, 1);
    let pinned = [
        ("desert", native("c65fccc2b4f82516", "1b1fb111d907776d")),
        ("ice", native("a746d56c4b6de22b", "986cda3dead4241b")),
        ("grassland", native("1596677eb92ff101", "478c36ef5c224afd")),
        ("rock", native("b50f43ec88776bac", "34e1f67a58dcb2ac")),
        (
            "burnt_forest",
            native("e8e9a767162ceffb", "43a5b1a2277fe628"),
        ),
    ];
    for ((b, f), (pb, pf)) in found.iter().zip(pinned) {
        assert_eq!((*b, f.as_str()), (pb, pf));
    }
}

#[test]
fn every_level_keeps_to_its_budget_and_coarsens() {
    for library in libraries() {
        for prop in &library.props {
            let budget = prop.kind.budget();
            let counts: Vec<u32> = (0..LEVELS).map(|l| prop.triangles(l)).collect();
            println!(
                "{:<10} {:<22} {counts:?} of {budget:?}",
                library.biome.name(),
                prop.name
            );
            for l in 0..LEVELS {
                assert!(counts[l] > 0, "{} level {l} is empty", prop.name);
                assert!(
                    counts[l] <= budget[l],
                    "{} level {l} has {} triangles, over its {}",
                    prop.name,
                    counts[l],
                    budget[l]
                );
            }
            assert!(
                counts[1] < counts[0] && counts[2] <= counts[1],
                "{} does not coarsen: {counts:?}",
                prop.name
            );
            match prop.kind {
                Kind::Rock => assert_eq!(counts, [1280, 320, 80]),
                Kind::Stone => assert_eq!(counts, [320, 80, 20]),
                _ => {}
            }
        }
    }
}

#[test]
fn every_mesh_is_well_formed_and_stands_on_the_ground() {
    for library in libraries() {
        // Five recipes of three variants, the grassland's four of ground
        // cover and every other biome's set pieces (item 11), and the
        // grassland's nine more kinds and three bushes (section 10).
        let recipes = match library.biome {
            Biome::Grassland => 21,
            Biome::Rock => 6,
            Biome::Ice | Biome::BurntForest => 7,
            Biome::Desert => 8,
        };
        assert_eq!(
            library.props.len(),
            recipes * 3,
            "{}: {recipes} recipes, three variants",
            library.biome.name()
        );
        for prop in &library.props {
            for (l, level) in prop.levels.iter().enumerate() {
                for part in level {
                    part.mesh
                        .check()
                        .unwrap_or_else(|e| panic!("{} level {l}: {e}", prop.name));
                }
            }
            let (lo, hi) = prop.bounds();
            let height = hi[1];
            let (low, high) = match prop.kind {
                Kind::Broadleaf | Kind::Conifer => (5.0, 22.0),
                Kind::Snag => (3.0, 14.0),
                // A bush (ADR 0201 section 10): an upright one up to about
                // 5 m.
                Kind::Shrub if prop.recipe.starts_with("bush_") => (0.3, 6.0),
                Kind::Shrub => (0.3, 2.5),
                Kind::Grass => (0.15, 1.0),
                Kind::Rock => (0.5, 5.0),
                Kind::Stone => (0.1, 1.5),
                Kind::Succulent => (0.25, 1.0),
                // Tall wispy grass and bracken (section 10) to about 3 m.
                Kind::Cover => (0.1, 3.2),
                // A bedded outcrop's scarp stands up to about 7 m.
                Kind::Piece => (0.2, 8.0),
            };
            assert!(
                (low..=high).contains(&height),
                "{} stands {height:.2} m, outside {low}..{high}",
                prop.name
            );
            // A dipping outcrop sinks its low end as far as its high side's
            // foot rose, twice its breadth's share of the dip.
            let deepest = if prop.kind == Kind::Piece {
                -6.0
            } else {
                -0.35
            };
            assert!(
                lo[1] > deepest && lo[1] <= 0.01,
                "{}'s foot is at {:.3} m",
                prop.name,
                lo[1]
            );
            assert!(
                lo[0]
                    .abs()
                    .max(hi[0].abs())
                    .max(lo[2].abs())
                    .max(hi[2].abs())
                    < 12.0
            );
        }
    }
}

/// The scatter widens G2's masks by each kind's reach, so a prop's whole
/// footprint stays off a road or a structure: every vertex of every level
/// must lie within it.
#[test]
fn every_prop_stands_within_its_kinds_reach() {
    let mut past = Vec::new();
    for library in libraries() {
        for prop in &library.props {
            let mut widest: f32 = 0.0;
            for level in &prop.levels {
                for part in level {
                    for p in &part.mesh.positions {
                        widest = widest.max((p[0] * p[0] + p[2] * p[2]).sqrt());
                    }
                }
            }
            let set = props::set(library.biome);
            let recipe = set
                .recipes
                .iter()
                .chain(set.pieces)
                .find(|r| r.name == prop.recipe)
                .expect("the prop's recipe");
            let reach = scatter::recipe_reach(recipe) as f32;
            println!(
                "{} {} ({}): {widest:.2} m of {reach} m",
                library.biome.name(),
                prop.name,
                prop.kind.name()
            );
            if widest > reach {
                past.push(format!(
                    "{} {} reaches {widest:.2} m, past its kind's {reach} m",
                    library.biome.name(),
                    prop.name
                ));
            }
        }
    }
    assert!(past.is_empty(), "{past:#?}");
}

/// The package's model is what `mercs_client::remake::glb_meshes` takes:
/// named, unmoved, unparented nodes of one triangle primitive each, finite
/// positions within its bound, and a node for every part the manifest names.
#[test]
fn the_package_is_what_the_remade_reader_takes() {
    let library = &libraries()[2];
    let glb = library.glb();
    let word = |at: usize| u32::from_le_bytes(glb[at..at + 4].try_into().unwrap());
    assert_eq!(&glb[..4], b"glTF");
    assert_eq!(word(4), 2);
    assert_eq!(word(8) as usize, glb.len());
    let json_len = word(12) as usize;
    assert_eq!(word(16), 0x4E4F_534A);
    let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
    let bin_at = 20 + json_len;
    assert_eq!(word(bin_at + 4), 0x004E_4942);
    assert_eq!(
        word(bin_at) as usize,
        doc["buffers"][0]["byteLength"].as_u64().unwrap() as usize
    );
    let mut names = std::collections::BTreeSet::new();
    for node in doc["nodes"].as_array().unwrap() {
        for k in ["translation", "rotation", "scale", "matrix", "children"] {
            assert!(node.get(k).is_none(), "{node} is moved or parented");
        }
        let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
        let prims = mesh["primitives"].as_array().unwrap();
        assert_eq!(prims.len(), 1);
        assert_eq!(prims[0]["mode"], 4);
        let pos = &doc["accessors"][prims[0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
        for v in pos["min"]
            .as_array()
            .unwrap()
            .iter()
            .chain(pos["max"].as_array().unwrap())
        {
            assert!(v.as_f64().unwrap().abs() < 100_000.0);
        }
        for a in ["NORMAL", "TEXCOORD_0", "_SWAY"] {
            let acc = &doc["accessors"][prims[0]["attributes"][a].as_u64().unwrap() as usize];
            assert_eq!(
                acc["count"], pos["count"],
                "{a} does not match the positions"
            );
        }
        names.insert(node["name"].as_str().unwrap().to_owned());
    }
    let manifest = library.manifest();
    assert_eq!(manifest["format"], package::FORMAT);
    let mut listed = 0;
    let mut cards = 0;
    for p in manifest["props"].as_array().unwrap() {
        for l in p["levels"].as_array().unwrap() {
            for n in l["nodes"].as_array().unwrap() {
                assert!(
                    names.contains(n["node"].as_str().unwrap()),
                    "{n} is not in the model"
                );
                listed += 1;
            }
        }
        // A tree's card, beside its levels (D3).
        if let Some(node) = p["impostor"]["node"].as_str() {
            assert!(names.contains(node), "{node} is not in the model");
            listed += 1;
            cards += 1;
        }
    }
    assert_eq!(listed, names.len());
    assert_eq!(cards, 6, "grassland's two trees, three variants each");
}

/// **Every tree has a card** (D3), and only the trees: it covers part of
/// its cell and none of the rest, stands on the cell's foot, is as tall as
/// the tree's level 1 to a texel and a half, and its mesh is one quad facing
/// `+z`.
#[test]
fn every_tree_has_a_card_drawn_from_its_level_one() {
    use mercs_dressing::impostor::{self, Atlas, CELL};
    for library in libraries() {
        let atlas = &library.impostors;
        let trees: Vec<_> = library
            .props
            .iter()
            .filter(|p| impostor::has_impostor(p.kind))
            .collect();
        assert_eq!(atlas.cards.len(), trees.len(), "{}", library.biome.name());
        assert_eq!(atlas.width % CELL, 0);
        assert_eq!(atlas.albedo.len(), (atlas.width * atlas.height) as usize);
        for (card, prop) in atlas.cards.iter().zip(&trees) {
            assert_eq!(card.prop, prop.name);
            let [u0, v0, u1, v1] = card.uv;
            assert!(0.0 <= u0 && u0 < u1 && u1 <= 1.0 && 0.0 <= v0 && v0 < v1 && v1 <= 1.0);
            let (w, h) = (atlas.width as f32, atlas.height as f32);
            let mut inside = 0usize;
            for y in (v0 * h) as u32..(v1 * h) as u32 {
                for x in (u0 * w) as u32..(u1 * w) as u32 {
                    inside += usize::from(atlas.albedo[(y * atlas.width + x) as usize][3] >= 128);
                }
            }
            assert!(inside > 200, "{}: {inside} texels covered", prop.name);
            let top = prop.levels[impostor::SOURCE_LEVEL]
                .iter()
                .flat_map(|part| part.mesh.positions.iter().map(|p| p[1]))
                .fold(0.0f32, f32::max);
            let texel = card.height / ((v1 - v0) * h);
            assert!(
                (card.height - top).abs() <= texel * 1.5,
                "{}: card {} m, tree {top} m",
                prop.name,
                card.height
            );
            let mesh = Atlas::mesh(card);
            mesh.check().unwrap();
            assert_eq!(mesh.triangles(), 2);
            assert!(mesh.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
        }
    }
    // Deterministic, as the rest of the library is.
    let again = package::build(0, Biome::Grassland, SMALL);
    assert_eq!(
        again.impostor_fingerprint(),
        libraries()[2].impostor_fingerprint()
    );
}

#[test]
fn the_maps_are_the_remade_convention() {
    for library in libraries() {
        for (m, maps) in &library.maps {
            let n = (maps.size * maps.size) as usize;
            assert_eq!(maps.albedo.len(), n);
            assert_eq!(maps.normal.len(), n);
            assert_eq!(maps.orm.len(), n);
            // Normals face out of the surface; metal is zero.
            assert!(maps.normal.iter().all(|p| p[2] >= 128));
            assert!(maps.orm.iter().all(|p| p[2] == 0));
            let opaque = maps.albedo.iter().all(|p| p[3] == 255);
            assert_eq!(opaque, !m.cutout(), "{} {}", library.biome.name(), m.name());
        }
    }
}

/// **The cache** (D3): a biome missing from it is built and written whole,
/// then read back as it was built; asked again, it is read, not built.
#[test]
fn the_cache_builds_a_biome_once_and_reads_it_back_as_built() {
    use mercs_dressing::cache::{self, Cache, Source};
    let root =
        std::env::temp_dir().join(format!("mercs-dressing-cache-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cache = Cache::at(&root);
    assert!(!cache.holds(Biome::Rock, 0, SMALL));
    let (folder, source, _) = cache.ensure(Biome::Rock, 0, SMALL).expect("built");
    assert_eq!(source, Source::Built);
    assert!(cache.holds(Biome::Rock, 0, SMALL));
    let (again, source, _) = cache.ensure(Biome::Rock, 0, SMALL).expect("read");
    assert_eq!(
        (again.as_path(), source),
        (folder.as_path(), Source::Cached)
    );
    // Another size is another folder.
    assert_ne!(
        cache.folder(Biome::Rock, 0, Sizes::DEFAULT),
        cache.folder(Biome::Rock, 0, SMALL)
    );
    let loaded = cache::load(&folder).expect("read back");
    let library = &libraries()[3];
    assert_eq!(library.biome, Biome::Rock);
    assert_eq!(loaded.glb, library.glb());
    for (maps, (m, built)) in loaded.materials.iter().zip(&library.maps) {
        assert_eq!(maps.name, m.name());
        assert_eq!((maps.width, maps.height), (built.size, built.size));
        assert_eq!(maps.albedo, built.albedo);
        assert_eq!(maps.normal, built.normal);
        assert_eq!(maps.orm, built.orm);
    }
    let impostor = &loaded.materials[3];
    assert_eq!(impostor.albedo, library.impostors.albedo);
    assert_eq!(impostor.normal, library.impostors.normal);
    // Nothing but the package beside it: the temporary folder was renamed.
    let siblings = std::fs::read_dir(folder.parent().unwrap()).unwrap().count();
    assert_eq!(siblings, 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// **The city's street trees** (the city uplift): three crowns of three
/// leafy broadleaves each, every one within its recipe's height and with a
/// card; built alike twice; their maps the grassland's; and cached as
/// `city-trees` beside the biomes' folders, read back as built.
#[test]
fn the_city_trees_are_six_crowns_of_three_with_the_grasslands_maps() {
    use mercs_dressing::cache::{self, CITY_TREES, Cache, Source};
    use mercs_dressing::props::{Build, CITY_VARIANTS, Form};
    let city = package::build_city(0, SMALL, Form::Legacy);
    assert_eq!(
        city.props.len(),
        props::CITY_TREES.len() * CITY_VARIANTS as usize
    );
    for (k, prop) in city.props.iter().enumerate() {
        let recipe = &props::CITY_TREES[k / CITY_VARIANTS as usize];
        assert_eq!(
            prop.name,
            format!("{}_{}", recipe.name, k as u32 % CITY_VARIANTS)
        );
        assert_eq!(prop.kind, Kind::Broadleaf, "{}", prop.name);
        let Build::Street { height, .. } = recipe.build else {
            panic!("{} is no street tree", recipe.name);
        };
        let (_, high) = prop.bounds();
        // The crown's top within the recipe's height (metres), give or take
        // its leaves.
        let metres = high[1];
        assert!(
            metres > height[0] * 0.8 && metres < height[1] * 1.25,
            "{}: {metres} m",
            prop.name
        );
        assert!(
            city.impostors.cards.iter().any(|c| c.prop == prop.name),
            "{}: no card",
            prop.name
        );
    }
    assert!(package::build_city(0, SMALL, Form::Legacy) == city);
    let grassland = package::build(0, Biome::Grassland, SMALL);
    assert_eq!(city.maps, grassland.maps);

    let root =
        std::env::temp_dir().join(format!("mercs-dressing-city-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cache = Cache::at(&root);
    let (folder, source, _) = cache.ensure_city(0, SMALL, Form::Legacy).expect("built");
    assert_eq!(source, Source::Built);
    assert_eq!(
        folder.file_name().and_then(|n| n.to_str()),
        Some(CITY_TREES)
    );
    assert_eq!(
        folder.parent(),
        cache.folder(Biome::Grassland, 0, SMALL).parent()
    );
    let (_, source, _) = cache.ensure_city(0, SMALL, Form::Legacy).expect("read");
    assert_eq!(source, Source::Cached);
    assert_eq!(cache::load(&folder).expect("read back").glb, city.glb());
    let _ = std::fs::remove_dir_all(&root);
}
