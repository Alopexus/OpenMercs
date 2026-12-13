//! **The original's difficulty, at assembly** (wave 5, D6; ADR 0061 and
//! `RULE` version 39, placeholders): every actor's front and rear armour by
//! its standing and the level, structure never, a static object never; the
//! player's cooling by the level; EASY's pilot record 0.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration difficulty:: -- --ignored --nocapture
//! ```
//!
//! Each scene is assembled with no multiplier (this project before 39) and
//! at each level, and every actor is compared with itself: the ratio of its
//! armour is the factor the original's constructor `0x1002F9E0` applies
//! (the player x4; allegiance 0 x3/x3/x4; everyone else x1/x3/x4).

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::difficulty::Difficulty;
use mercs_sim::mech::{EMPLACEMENT_CLASS, MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins(difficulty: Option<Difficulty>) -> StandIns {
    StandIns {
        difficulty,
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// The eight sections' front armour, rear armour and structure, summed.
fn totals(mech: &MechState) -> (f32, f32, f32) {
    let sections: &[mercs_sim::damage::SectionDurability; SECTION_COUNT] = &mech.spec.sections;
    sections.iter().fold((0.0, 0.0, 0.0), |t, s| {
        (t.0 + s.front_armor, t.1 + s.rear_armor, t.2 + s.internal)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Player,
    Friendly,
    Opposing,
    Neutral,
    Unnamed,
}

const LEVELS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

fn expected(standing: Standing, level: Difficulty) -> f32 {
    use mercs_sim::difficulty::Standing as S;
    level.armour_multiplier(match standing {
        Standing::Player => S::Player,
        Standing::Friendly => S::Friendly,
        _ => S::Other,
    })
}

struct Assembled {
    scene: String,
    groups: mercs_assets::groups::GroupAssembly,
    runtimes: Vec<MissionRuntime>,
}

/// One scene with no multiplier and at each level, or `None` when it does
/// not assemble.
fn assemble(bytes: &[u8], scene: &str) -> Option<Assembled> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let mut runtimes = Vec::new();
    for level in [None, Some(LEVELS[0]), Some(LEVELS[1]), Some(LEVELS[2])] {
        let (runtime, _) =
            assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins(level))?;
        runtimes.push(runtime);
    }
    Some(Assembled {
        scene: scene.to_string(),
        groups,
        runtimes,
    })
}

fn standing_of(groups: &mercs_assets::groups::GroupAssembly, group: u8) -> Standing {
    use mercs_formats::star::StarAllegiance;
    match groups
        .groups
        .iter()
        .find(|g| g.index == group)
        .and_then(|g| g.allegiance)
    {
        Some(StarAllegiance::PlayerAligned) => Standing::Friendly,
        Some(StarAllegiance::Opposing) => Standing::Opposing,
        Some(StarAllegiance::Neutral) => Standing::Neutral,
        _ => Standing::Unnamed,
    }
}

/// What the corpus walk found, by kind.
#[derive(Debug, Default)]
struct Census {
    scenes: usize,
    players: usize,
    friendly: usize,
    opposing: usize,
    neutral: usize,
    unnamed: usize,
    emplacements: usize,
    vehicles: usize,
    statics: usize,
    ai_pilots_cleared: usize,
    ai_pilots_nonzero_authored: usize,
}

/// Assert one scene's rule and add what it holds to the census; print the
/// table when asked.
fn check(a: &Assembled, census: &mut Census, print: bool) {
    let base = &a.runtimes[0];
    census.scenes += 1;
    let mut rows = vec![(
        "player".to_string(),
        Standing::Player,
        &base.pilots[0].mech,
        [0, 1, 2].map(|i| &a.runtimes[i + 1].pilots[0].mech),
    )];
    for (index, actor) in base.ai.iter().enumerate() {
        rows.push((
            format!("ai {index} class {}", actor.mech.spec.actor_class),
            standing_of(&a.groups, actor.group),
            &actor.mech,
            [0, 1, 2].map(|i| &a.runtimes[i + 1].ai[index].mech),
        ));
    }
    if print {
        println!(
            "{}: front armour + rear armour (structure) per actor, none / EASY / MEDIUM / HARD",
            a.scene
        );
    }
    for (label, standing, none, levels) in &rows {
        let at_none = totals(none);
        match standing {
            Standing::Player => census.players += 1,
            Standing::Friendly => census.friendly += 1,
            Standing::Opposing => census.opposing += 1,
            Standing::Neutral => census.neutral += 1,
            Standing::Unnamed => census.unnamed += 1,
        }
        if none.spec.actor_class == EMPLACEMENT_CLASS {
            census.emplacements += 1;
        }
        if none.is_shared_family_vehicle() {
            census.vehicles += 1;
        }
        let mut line = format!(
            "  {label:<16} {standing:<9?} {:>5.0} ({:>4.0})",
            at_none.0 + at_none.1,
            at_none.2
        );
        for (level, mech) in LEVELS.iter().zip(levels) {
            let at = totals(mech);
            let factor = expected(*standing, *level);
            line += &format!(" | {:>5.0} ({:>4.0}) x{factor}", at.0 + at.1, at.2);
            for (what, before, after) in [("front", at_none.0, at.0), ("rear", at_none.1, at.1)] {
                assert!(
                    (after - before * factor).abs() <= 1e-3 * before.abs().max(1.0),
                    "{} {label} {standing:?} {level:?}: {what} {before} -> {after}, not x{factor}",
                    a.scene
                );
            }
            assert_eq!(
                at.2, at_none.2,
                "{} {label}: structure moved at {level:?}",
                a.scene
            );
            assert_eq!(
                mech.spec.armour_multiplier, factor,
                "{} {label}: recorded factor",
                a.scene
            );
            // The live sections are the spec's: a shot meets the scaled armour.
            assert_eq!(
                mech.sections, mech.spec.sections,
                "{} {label}: live",
                a.scene
            );
        }
        if print {
            println!("{line}");
        }
    }
    // The player's cooling; every AI actor's untouched.
    let cooling = base.pilots[0].mech.heat.dissipation_per_tick;
    for (level, factor) in LEVELS.iter().zip([1.4f32, 1.0, 0.9]) {
        let runtime = &a.runtimes[match level {
            Difficulty::Easy => 1,
            Difficulty::Medium => 2,
            Difficulty::Hard => 3,
        }];
        let at = runtime.pilots[0].mech.heat.dissipation_per_tick;
        assert!(
            (at - cooling * factor).abs() < 1e-6,
            "{}: player cooling at {level:?}",
            a.scene
        );
        for (index, actor) in runtime.ai.iter().enumerate() {
            assert_eq!(
                actor.mech.heat.dissipation_per_tick, base.ai[index].mech.heat.dissipation_per_tick,
                "{}: AI {index}'s cooling moved at {level:?}",
                a.scene
            );
            let authored = base.ai[index].config.pilot_index;
            let flown = actor.config.pilot_index;
            if *level == Difficulty::Easy {
                assert_eq!(flown, 0, "{}: AI {index} on EASY", a.scene);
                if authored != 0 {
                    census.ai_pilots_cleared += 1;
                }
            } else {
                assert_eq!(flown, authored, "{}: AI {index} at {level:?}", a.scene);
            }
        }
    }
    census.ai_pilots_nonzero_authored +=
        base.ai.iter().filter(|a| a.config.pilot_index != 0).count();
    // A static object is never scaled.
    let statics: Vec<i32> = base.world.statics.iter().map(|s| s.hit_points).collect();
    for runtime in &a.runtimes[1..] {
        let at: Vec<i32> = runtime.world.statics.iter().map(|s| s.hit_points).collect();
        assert_eq!(
            at, statics,
            "{}: a static object's hit points moved",
            a.scene
        );
    }
    census.statics += statics.iter().filter(|h| **h > 0).count();
}

/// **One real scene, every actor, at each level**: `sig2scn1`, the
/// probe's scene, with its own player roster, its allies and its turrets.
/// The table is the report's evidence.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn each_actor_of_a_real_scene_spawns_with_its_level_s_armour() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "sig2scn1".to_string());
    let assembled = assemble(&bytes, &scene).expect("the scene assembles");
    let mut census = Census::default();
    check(&assembled, &mut census, true);
    println!("{census:?}");
    assert!(
        census.friendly > 0,
        "the control: {scene} has a friendly actor"
    );
    assert!(
        census.opposing > 0,
        "the control: {scene} has an opposing actor"
    );
}

/// **Every mission scene in the archive**: the same rule for every actor,
/// with the census of what the walk reached, so a kind the rule claims (a
/// neutral, an emplacement, a vehicle, a static object, a pilot record EASY
/// clears) is shown to have been met rather than assumed.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_scene_s_actors_take_the_original_s_factors() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut census = Census::default();
    let mut skipped = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        match assemble(&bytes, &scene) {
            Some(assembled) => check(&assembled, &mut census, false),
            None => skipped.push(scene),
        }
    }
    println!("{census:?}");
    println!("not assembled: {skipped:?}");
    assert!(
        census.scenes > 90,
        "the walk reached the corpus: {}",
        census.scenes
    );
    for (kind, count) in [
        ("friendly", census.friendly),
        ("opposing", census.opposing),
        ("neutral", census.neutral),
        ("emplacement", census.emplacements),
        ("vehicle or craft (classes 2, 4, 5, 8)", census.vehicles),
        ("static object with hit points", census.statics),
        ("pilot record EASY clears", census.ai_pilots_cleared),
    ] {
        assert!(count > 0, "the control: the corpus has a {kind}");
    }
}

/// **The player's heat over a fixed firing sequence** at each level: an
/// alpha strike of every weapon aboard every 100 ticks for 1,000 ticks,
/// through the heat kernel, from the player's spawned state. EASY ends
/// cooler than MEDIUM and HARD hotter, by the cooling alone.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_player_s_heat_over_a_fixed_firing_sequence() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "sig2scn1".to_string());
    let assembled = assemble(&bytes, &scene).expect("the scene assembles");
    let mut ends = Vec::new();
    for (label, runtime) in ["none", "EASY", "MEDIUM", "HARD"]
        .iter()
        .zip(&assembled.runtimes)
    {
        let mech = &runtime.pilots[0].mech;
        let alpha: f32 = mech
            .spec
            .weapons
            .iter()
            .map(|w| w.class.heat_per_shot * w.class.projectiles_per_cycle.max(1) as f32)
            .sum();
        let mut heat = mech.heat;
        let mut peak = 0.0f32;
        let mut samples = Vec::new();
        for tick in 0..1_000 {
            if tick % 100 == 0 {
                heat.input += alpha;
            }
            mercs_sim::heat::update(&mut heat, tick, 1, false);
            peak = peak.max(heat.current);
            if (tick + 1) % 250 == 0 {
                samples.push(heat.current);
            }
        }
        println!(
            "{label:<6} cooling {:.5}/tick, alpha {alpha:.1}: heat at 250/500/750/1000 {:.1?}, peak {peak:.1}",
            mech.heat.dissipation_per_tick, samples
        );
        ends.push(heat.current);
    }
    assert_eq!(
        ends[0], ends[2],
        "MEDIUM's cooling is this project's before 39"
    );
    assert!(ends[1] < ends[2], "EASY ends cooler");
    assert!(ends[3] > ends[2], "HARD ends hotter");
}
