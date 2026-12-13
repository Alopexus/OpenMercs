//! **The training maps' dressing** (lane wr3-dress, 2026-12-06;
//! `mercs_dressing::training`): with its lever off the four maps and every
//! other scatter as before, to the bit; the takes' kinds; the levels nested.

mod support;
use support::native;

use mercs_dressing::biome::Biome;
use mercs_dressing::props::{self, Form, Kind};
use mercs_dressing::scatter::{Area, Layer, LibraryKey, Placement, Scatter, Settings};
use mercs_dressing::training::{Choice, LEVELS, SCENES, Take};
use mercs_terrain::hash::fnv1a64;
use mercs_terrain::mask::MaskInputs;

fn open(half: f64) -> Area {
    Area {
        min: [-half, -half],
        max: [half, half],
    }
}

/// Every placement's numbers and names, hashed: the scatter's own
/// fingerprint test's form.
fn fingerprint(placed: &[Placement]) -> String {
    let mut bytes = Vec::new();
    for p in placed {
        for v in [
            p.position[0],
            p.position[2],
            p.yaw,
            p.scale,
            p.rank,
            p.reach,
        ] {
            bytes.extend_from_slice(&v.to_bits().to_le_bytes());
        }
        bytes.extend_from_slice(p.recipe.as_bytes());
        bytes.extend_from_slice(&p.variant.to_le_bytes());
    }
    format!("{:016x}", fnv1a64(&bytes))
}

fn as_flown(scene: &str) -> Vec<Placement> {
    Scatter::for_scene(scene, &MaskInputs::default(), Settings::default())
        .unwrap()
        .place(&open(60_000.0), |_, _| 0.0)
}

fn take(scene: &str, choice: Choice) -> Vec<Placement> {
    Scatter::for_training(scene, &MaskInputs::default(), Settings::default(), choice)
        .unwrap()
        .place(&open(60_000.0), |_, _| 0.0)
}

/// **With the lever off, nothing moved**: the four training maps' scatter
/// and four other biomes' (the desert's `sig2`, the burnt forest's `lut3`,
/// the rock's `mou1`, the desert's `gra4`), over a 1.2 km square with no
/// masks, as the scatter of the round's base (`c6739905`) placed them: each
/// row logged by this test's body at that commit.
#[test]
fn every_map_scatters_as_before_with_the_lever_off() {
    let pinned: [(&str, usize, &str); 8] = [
        (
            "tra1scn1",
            5_434,
            native("08b770b63a602551", "0486cd1947cce341"),
        ),
        (
            "tra2scn1",
            5_542,
            native("af1d5634705a60c8", "1f83a72d36061ad6"),
        ),
        (
            "tra3scn1",
            6_038,
            native("679eae734b01a09b", "83e0cd055b2fb280"),
        ),
        (
            "tra4scn1",
            6_425,
            native("8ea85eda14478b4a", "bcfe6e34cdd6574f"),
        ),
        ("sig2scn1", 5_506, "e76d7ceb3112906a"),
        ("lut3scn1", 5_848, "3fe78a969027e61e"),
        (
            "mou1scn1",
            5_893,
            native("6834edc25ab02721", "607528449c0cb3cc"),
        ),
        ("gra4scn1", 4_518, "882c026ce85dfaa9"),
    ];
    let mut got = Vec::new();
    for (scene, _, _) in pinned {
        let placed = as_flown(scene);
        got.push((scene, placed.len(), fingerprint(&placed)));
    }
    for ((scene, n, print), (_, m, f)) in pinned.iter().zip(&got) {
        assert_eq!((*n, *print), (*m, f.as_str()), "{scene}");
    }
}

/// **The default, R4, on the four training maps** (the owner's "R4.",
/// 2026-12-06; `training::DEFAULT`, the lever unset): over the same square
/// with no masks, each map's take as this test's body logged it at the
/// commit that made R4 the default (lane wr4-defaults; the take's code is
/// lane wr3-dress's, unchanged).
#[test]
fn the_default_take_is_r4_as_pinned() {
    let pinned: [(&str, usize, &str); 4] = [
        (
            "tra1scn1",
            6_817,
            native("f46d286cb482bb59", "a4ab6ce23a4d7b9a"),
        ),
        (
            "tra2scn1",
            6_856,
            native("bb189ea35039d066", "18d05a663ad1dff7"),
        ),
        (
            "tra3scn1",
            7_358,
            native("b78160a81d21c084", "eb8afaf13fac7779"),
        ),
        (
            "tra4scn1",
            7_867,
            native("d98f8bedbcecbc12", "7e2ae0d8b126754d"),
        ),
    ];
    let unset = mercs_dressing::training::choice_under(None)
        .unwrap()
        .expect("a take where the lever is unset");
    assert_eq!(unset, mercs_dressing::training::DEFAULT);
    let mut got = Vec::new();
    for (scene, _, _) in pinned {
        let choice = mercs_dressing::training::for_scene(scene, Some(unset)).expect("a tra map");
        let placed = take(scene, choice);
        println!(
            "R4_PIN {scene}: {} placements, {}",
            placed.len(),
            fingerprint(&placed)
        );
        got.push((scene, placed.len(), fingerprint(&placed)));
    }
    for ((scene, n, print), (_, m, f)) in pinned.iter().zip(&got) {
        assert_eq!((*n, *print), (*m, f.as_str()), "{scene}");
    }
}

/// **The Graphics page's dressing density thins the take** as it thins
/// every scatter: R4 at a lower density is a subset of R4 at a higher one,
/// and smaller.
#[test]
fn the_density_thins_the_default_take() {
    let at = |density: f64| {
        Scatter::for_training(
            "tra1scn1",
            &MaskInputs::default(),
            Settings {
                density,
                ..Settings::default()
            },
            mercs_dressing::training::DEFAULT,
        )
        .unwrap()
        .place(&open(60_000.0), |_, _| 0.0)
    };
    let (full, half, quarter) = (at(1.0), at(0.5), at(0.25));
    println!(
        "R4 density 1 / 0.5 / 0.25: {} / {} / {}",
        full.len(),
        half.len(),
        quarter.len()
    );
    assert!(half.len() < full.len() && quarter.len() < half.len());
    assert!(half.iter().all(|p| full.contains(p)));
    assert!(quarter.iter().all(|p| half.contains(p)));
}

/// **No take places a live tree**: take R's set holds no conifer and no
/// broadleaf, and neither take's scatter places one at any level; each
/// places dead snags, rocks, brush and tufts.
#[test]
fn the_training_set_holds_no_live_conifer() {
    let set = props::training_set();
    assert_eq!(set.biome, Biome::Rock);
    let kinds: Vec<Kind> = set.recipes.iter().map(|r| r.kind()).collect();
    assert!(!kinds.contains(&Kind::Conifer) && !kinds.contains(&Kind::Broadleaf));
    for kind in [
        Kind::Snag,
        Kind::Shrub,
        Kind::Grass,
        Kind::Rock,
        Kind::Stone,
    ] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    for t in [Take::R, Take::D] {
        for level in LEVELS {
            let placed = take("tra3scn1", Choice { take: t, level });
            assert!(
                placed
                    .iter()
                    .all(|p| !matches!(p.kind, Kind::Conifer | Kind::Broadleaf)),
                "{t:?}{level}"
            );
            for layer in Layer::ALL {
                assert!(
                    placed.iter().any(|p| p.layer == layer),
                    "{t:?}{level}: no {}",
                    layer.name()
                );
            }
            assert!(placed.iter().any(|p| p.kind == Kind::Snag), "{t:?}{level}");
        }
    }
}

/// **Each level holds the one below** (each cluster a lower level takes
/// stands at the higher, its members where they were), the tufts the same
/// at every level, and more rocks, snags and brush the higher; take R
/// leans its rocks to boulders and outcrops; take D is the desert's set.
#[test]
fn a_level_holds_the_level_below() {
    for t in [Take::R, Take::D] {
        let at: Vec<Vec<Placement>> = LEVELS
            .iter()
            .map(|&level| take("tra1scn1", Choice { take: t, level }))
            .collect();
        let count = |p: &[Placement], layer: Layer| p.iter().filter(|p| p.layer == layer).count();
        for pair in at.windows(2) {
            assert!(pair[0].iter().all(|p| pair[1].contains(p)), "{t:?}");
            assert_eq!(count(&pair[0], Layer::Grass), count(&pair[1], Layer::Grass));
            for layer in [Layer::Tree, Layer::Shrub, Layer::Rock] {
                assert!(
                    count(&pair[1], layer) > count(&pair[0], layer),
                    "{t:?} {layer:?}"
                );
            }
        }
        let rocks = count(&at[0], Layer::Rock) as f64;
        let rocks4 = count(&at[2], Layer::Rock) as f64;
        println!(
            "TAKE {t:?}: {} {} {} placements at levels 1, 2, 4; rocks x{:.2} at 4",
            at[0].len(),
            at[1].len(),
            at[2].len(),
            rocks4 / rocks
        );
    }
    let r = take(
        "tra1scn1",
        Choice {
            take: Take::R,
            level: 1,
        },
    );
    let named = |name: &str| r.iter().filter(|p| p.recipe == name).count();
    println!(
        "TAKE R1 rocks: {} boulders, {} outcrops, {} scree",
        named("rock_boulder"),
        named("rock_outcrop"),
        named("rock_scree")
    );
    // Today's rock biome on the same ground, for the shares.
    let today = as_flown("tra1scn1");
    let was = |name: &str| today.iter().filter(|p| p.recipe == name).count();
    println!(
        "TODAY rocks: {} boulders, {} outcrops, {} scree",
        was("rock_boulder"),
        was("rock_outcrop"),
        was("rock_scree")
    );
    assert!(named("rock_boulder") > named("rock_scree") / 2);
    assert!(named("rock_outcrop") > was("rock_outcrop"));
    let d = Scatter::for_training(
        "tra1scn1",
        &MaskInputs::default(),
        Settings::default(),
        Choice {
            take: Take::D,
            level: 1,
        },
    )
    .unwrap();
    assert_eq!(d.library(), LibraryKey::Biome(Biome::Desert));
    let desert = props::set(Biome::Desert);
    for p in d.place(&open(60_000.0), |_, _| 0.0) {
        assert!(
            desert
                .recipes
                .iter()
                .chain(desert.pieces)
                .any(|r| r.name == p.recipe),
            "{}",
            p.recipe
        );
    }
}

/// **The lever reaches no other map**, and its multipliers are one on the
/// maps it does not name.
#[test]
fn a_scene_that_names_no_multiplier_scatters_as_before() {
    for scene in SCENES.iter().chain(&["sig2scn1", "lut3scn1", "mou1scn1"]) {
        let s = Scatter::for_scene(scene, &MaskInputs::default(), Settings::default()).unwrap();
        assert_eq!(s.multipliers(), [1.0; 4], "{scene}");
        assert_eq!(s.library(), LibraryKey::Biome(s.biome()), "{scene}");
    }
    let r = Scatter::for_training(
        "tra2scn1",
        &MaskInputs::default(),
        Settings::default(),
        Choice {
            take: Take::R,
            level: 4,
        },
    )
    .unwrap();
    assert_eq!(r.library(), LibraryKey::TrainingR);
    assert_eq!(r.multipliers(), [3.0, 2.0, 1.0, 4.0]);
}

/// **Take R's rocks are the rock library's own**: its boulders, scree and
/// outcrops grown from the same seeds as the rock biome's, to the byte.
#[test]
fn take_rs_rocks_are_the_rock_librarys_own() {
    let training = props::set_props_form(0, &props::training_set(), Form::Legacy);
    let rock = props::biome_props(0, Biome::Rock);
    let mut shared = 0;
    for prop in &training {
        if let Some(same) = rock.iter().find(|r| r.name == prop.name) {
            assert!(same == prop, "{}", prop.name);
            shared += 1;
        }
    }
    // Boulder, scree and outcrop, three variants each.
    assert_eq!(shared, 9);
    assert!(training.iter().any(|p| p.recipe == "snag_dry"));
    assert!(training.iter().any(|p| p.recipe == "brush_desert"));
    assert!(training.iter().any(|p| p.recipe == "grass_dry"));
}
