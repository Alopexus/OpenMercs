//! **The desert city's succulents** (ADR 0180 as amended, round thirteen):
//! the recipes' props, their levels and their package.

use std::collections::HashMap;
use std::sync::OnceLock;

use mercs_dressing::cache::{self, CITY_SUCCULENTS, CITY_TREES, Cache, Source};
use mercs_dressing::continuity;
use mercs_dressing::mesh::{Mesh, add, cross, dot, sub};
use mercs_dressing::package::{self, Library, SUCCULENT_MAP, Sizes};
use mercs_dressing::props::{self, Build, CITY_VARIANTS, Form, Kind, LEVELS, Material};
use mercs_dressing::succulent::BARREL_SUNK;

const SMALL: Sizes = Sizes {
    bark: 64,
    rock: 64,
    foliage: 128,
};

/// The package in the legacy form and the client's (nested, full).
fn both() -> &'static [Library; 2] {
    static BOTH: OnceLock<[Library; 2]> = OnceLock::new();
    BOTH.get_or_init(|| {
        [
            package::build_succulents(0, Form::Legacy),
            package::build_succulents(0, Form::NestedFull),
        ]
    })
}

fn rosette(name: &str) -> bool {
    let recipe = props::CITY_SUCCULENTS
        .iter()
        .find(|r| name.starts_with(r.name))
        .expect("a succulent's recipe");
    matches!(recipe.build, Build::Rosette(_))
}

/// The directed edges of `mesh`'s triangles by their welded ends (positions
/// to a tenth of a millimetre), and how often each is used.
fn edges(mesh: &Mesh) -> HashMap<([i64; 3], [i64; 3]), u32> {
    let weld = |k: u32| mesh.positions[k as usize].map(|v| (f64::from(v) * 1e4).round() as i64);
    let mut out = HashMap::new();
    for t in mesh.indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *out.entry((weld(a), weld(b))).or_insert(0) += 1;
        }
    }
    out
}

/// **Four recipes of three, every level within its budget and coarser than
/// the last, every leaf a closed solid**: each triangle's edge met once the
/// other way round (a barrel open only round its foot, under the soil), and
/// every face looking the way its vertices' normals do, in both forms.
#[test]
fn the_succulents_are_closed_solids_within_their_budgets() {
    for library in both() {
        assert_eq!(
            library.props.len(),
            props::CITY_SUCCULENTS.len() * CITY_VARIANTS as usize
        );
        for (k, prop) in library.props.iter().enumerate() {
            let recipe = &props::CITY_SUCCULENTS[k / CITY_VARIANTS as usize];
            assert_eq!(
                prop.name,
                format!("{}_{}", recipe.name, k as u32 % CITY_VARIANTS)
            );
            assert_eq!(prop.kind, Kind::Succulent);
            let counts: Vec<u32> = (0..LEVELS).map(|l| prop.triangles(l)).collect();
            println!("{} {:?}: {counts:?}", prop.name, library.form);
            let budget = Kind::Succulent.budget();
            for l in 0..LEVELS {
                assert!(counts[l] <= budget[l], "{}: {counts:?}", prop.name);
            }
            assert!(
                counts[0] >= 250 && counts[1] < counts[0] && counts[2] < counts[1],
                "{}: {counts:?}",
                prop.name
            );
            for (l, level) in prop.levels.iter().enumerate() {
                assert_eq!(level.len(), 1);
                let mesh = &level[0].mesh;
                assert_eq!(level[0].material, Material::Rock, "{}", prop.name);
                mesh.check()
                    .unwrap_or_else(|e| panic!("{} level {l}: {e}", prop.name));
                let used = edges(mesh);
                let mut open = 0;
                for (&(a, b), &n) in &used {
                    assert_eq!(n, 1, "{} level {l}: an edge used {n} times", prop.name);
                    if !used.contains_key(&(b, a)) {
                        // Only a barrel's foot, sunk in the soil, is open.
                        assert!(
                            !rosette(&prop.name) && a[1] < 0 && b[1] < 0,
                            "{} level {l}: an open edge {a:?} {b:?}",
                            prop.name
                        );
                        open += 1;
                    }
                }
                assert_eq!(open > 0, !rosette(&prop.name), "{}", prop.name);
                for t in mesh.indices.chunks_exact(3) {
                    let [p, q, r] = [0, 1, 2].map(|i| mesh.positions[t[i] as usize]);
                    let normals = t
                        .iter()
                        .fold([0.0; 3], |s, &i| add(s, mesh.normals[i as usize]));
                    assert!(
                        dot(cross(sub(q, p), sub(r, p)), normals) > 0.0,
                        "{} level {l}: a face looks inward",
                        prop.name
                    );
                }
            }
        }
    }
    assert!(package::build_succulents(0, Form::NestedFull) == both()[1]);
}

/// **They fit the tree planter's soil** (1.42 m square, ADR 0180): a
/// rosette spreads 0.45 to 0.7 m from its foot and stands 0.2 to 0.9 m
/// tall, nothing under the soil; a barrel is at most 0.27 m round and 0.2
/// to 0.65 m tall, its foot ring alone sunk.
#[test]
fn the_succulents_fit_a_planter_and_stand_on_its_soil() {
    for prop in &both()[1].props {
        let mesh = &prop.levels[0][0].mesh;
        let (lo, hi) = prop.bounds();
        let widest = mesh
            .positions
            .iter()
            .map(|p| p[0].hypot(p[2]))
            .fold(0.0f32, f32::max);
        println!(
            "{}: {widest:.2} m round, {:.2} m tall, {:.3} m low",
            prop.name, hi[1], lo[1]
        );
        if rosette(&prop.name) {
            assert!((0.45..=0.7).contains(&widest), "{}", prop.name);
            assert!((0.2..=0.9).contains(&hi[1]), "{}", prop.name);
            assert!(lo[1] >= -1e-4, "{}: {}", prop.name, lo[1]);
        } else {
            assert!(widest <= 0.27, "{}", prop.name);
            assert!((0.2..=0.65).contains(&hi[1]), "{}", prop.name);
            assert!(
                (lo[1] + BARREL_SUNK).abs() < 1e-4,
                "{}: {}",
                prop.name,
                lo[1]
            );
            let sunk = mesh.positions.iter().filter(|p| p[1] < 0.0).count();
            assert!(sunk <= 44, "{}: {sunk} under the soil", prop.name);
        }
    }
}

/// **A level fully morphed draws the next one** (N10's check, as the
/// shrubs' and rocks'): every level but the last morphs in the nested form
/// and none in the legacy one, and the instrument sees almost nothing
/// turn over where a morphed level meets the next.
#[test]
fn a_succulents_fully_morphed_level_draws_the_next() {
    let [legacy, nested] = both();
    for (old, new) in legacy.props.iter().zip(&nested.props) {
        for l in 0..LEVELS {
            assert!(old.levels[l][0].mesh.morph.is_none());
            assert_eq!(new.levels[l][0].mesh.morph.is_some(), l + 1 < LEVELS);
            // The levels themselves are the legacy form's.
            let mut bare = new.levels[l][0].mesh.clone();
            bare.morph = None;
            assert!(bare == old.levels[l][0].mesh, "{} level {l}", new.name);
        }
        for b in continuity::boundaries(new, &nested.maps) {
            let residual = b.residual_worst.expect("a nested level morphs");
            println!(
                "{} from level {}: switch {:.4}, residual {:.5} / {:.5}",
                new.name, b.level, b.switch_mean.block, residual.pixel, residual.block
            );
            assert!(
                residual.pixel < 5e-3 && residual.block < 5e-3,
                "{} from level {}: {residual:?}",
                new.name,
                b.level
            );
        }
    }
}

/// **Their map's look** ([`mercs_dressing::maps::succulent`]): the agave
/// blue-grey (its blue over its red), the aloe's tips redder than green,
/// the barrels' crests brighter than their grooves, and the package's map
/// the one map its props read, the others flat and tiny.
#[test]
fn the_succulents_map_holds_their_look() {
    let library = &both()[1];
    let [(_, bark), (_, rock), (_, foliage)] = &library.maps[..] else {
        panic!("three maps");
    };
    assert_eq!((bark.size, foliage.size, rock.size), (8, 8, SUCCULENT_MAP));
    assert!(library.impostors.cards.is_empty());
    let n = rock.size as usize;
    let mean = |u: [f32; 2], v: [f32; 2]| -> [f64; 3] {
        let (mut sum, mut count) = ([0.0f64; 3], 0.0);
        for y in 0..n {
            for x in 0..n {
                let (uu, vv) = (x as f32 / n as f32, y as f32 / n as f32);
                if (u[0]..u[1]).contains(&uu) && (v[0]..v[1]).contains(&vv) {
                    let c = rock.albedo[y * n + x];
                    for k in 0..3 {
                        sum[k] += f64::from(c[k]);
                    }
                    count += 1.0;
                }
            }
        }
        sum.map(|s| s / count)
    };
    let agave = mean([0.05, 0.2], [0.3, 0.8]);
    assert!(
        agave[2] > agave[0] + 10.0 && agave[1] > agave[0],
        "{agave:?}"
    );
    let aloe_tip = mean([0.3, 0.45], [0.85, 0.95]);
    assert!(aloe_tip[0] > aloe_tip[1] + 30.0, "{aloe_tip:?}");
    for column in [2.0, 3.0] {
        let groove = mean([(column + 0.08) / 4.0, (column + 0.15) / 4.0], [0.3, 0.8]);
        let crest = mean([(column + 0.85) / 4.0, (column + 0.92) / 4.0], [0.3, 0.8]);
        assert!(
            crest.iter().sum::<f64>() > groove.iter().sum::<f64>() + 120.0,
            "{groove:?} {crest:?}"
        );
    }
    println!("agave {agave:.0?}, aloe tip {aloe_tip:.0?}");
}

/// **Cached as `city-succulents` beside the city trees' folder**, built
/// once and read back as built.
#[test]
fn the_succulents_are_cached_beside_the_city_trees() {
    let root = std::env::temp_dir().join(format!(
        "mercs-dressing-succulent-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let cache = Cache::at(&root);
    let (folder, source, _) = cache
        .ensure_succulents(0, SMALL, Form::NestedFull)
        .expect("built");
    assert_eq!(source, Source::Built);
    assert_eq!(
        folder.file_name().and_then(|n| n.to_str()),
        Some(CITY_SUCCULENTS)
    );
    let (trees, _, _) = cache
        .ensure_city(0, SMALL, Form::NestedFull)
        .expect("built");
    assert_eq!(trees.file_name().and_then(|n| n.to_str()), Some(CITY_TREES));
    assert_eq!(folder.parent(), trees.parent());
    let (_, source, _) = cache
        .ensure_succulents(0, SMALL, Form::NestedFull)
        .expect("read");
    assert_eq!(source, Source::Cached);
    let loaded = cache::load(&folder).expect("read back");
    assert_eq!(loaded.glb, both()[1].glb());
    let _ = std::fs::remove_dir_all(&root);
}
