//! **Spawns set on the ground: the census of every mission's start** (wave
//! 5, G10; `mercs_sim::spawn_drop`, `RULE` version 46, a placeholder).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spawn_ground:: -- --ignored --nocapture
//! ```
//!
//! Every scene that carries a `STAR` is assembled as the client assembles
//! it (the player at his spawn, the world installed, the actors measured)
//! and flown idle twice, the ground relief off:
//! - **[`SpawnDrop::Fall`]**, the original's drop: each ground actor (raw
//!   class 1, 4, 5, 6) and the player that starts more than the ground-follow
//!   band over its support falls by the map's gravity; the tick it lands and
//!   where are recorded;
//! - **[`SpawnDrop::OnSupport`]**, the correction: the same actors are set
//!   down before the first update, so on tick 1 every one is supported, none
//!   falls, and each stands where the fall would have landed it.
//!
//! The research read's census (`stage8-gra1-spawns-sides.md`, 149 actors over
//! 3 m in 62 scenes, the 40 `mis` players at 100 m) is a reading of the
//! archive by a script; this one is the runtime's own: its placement, its
//! support query, its gravity.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::spawn_drop::SpawnDrop;
use mercs_sim::weapons::WeaponClass;

/// The longest any fall in the archive takes, with room: mou1's Clint drops
/// 371 m at 0.8 g, about 1,770 ticks.
const FALL_LIMIT: i32 = 2_600;

/// How far a fall must be for the census's "more than 3 m" table.
const TABLE_DROP: f32 = 300.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The client's stand-ins as far as a start needs: the player at his spawn,
/// the spawn grace on.
fn stand_ins() -> StandIns {
    StandIns {
        spawn_fall_is_harmless: true,
        ..crate::common::stand_ins()
    }
}

/// One scene assembled as the client assembles it, under `rule`, with each
/// AI slot's label.
fn assemble(bytes: &[u8], scene: &str, rule: SpawnDrop) -> Option<(MissionRuntime, Vec<String>)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.spawn_drop = rule;
    let labels = runtime
        .ai
        .iter()
        .map(|actor| {
            let label = report
                .actor_labels
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            let chassis = report
                .actor_chassis
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            if label.trim().is_empty() {
                chassis.to_owned()
            } else {
                format!("{label} ({chassis})")
            }
        })
        .collect();
    Some((runtime, labels))
}

/// One actor that the original's rule drops at the start.
#[derive(Debug, Clone)]
struct Fall {
    scene: String,
    /// `None` for the player.
    slot: Option<usize>,
    who: String,
    class: i32,
    /// Its height as placed, and where the settle puts it.
    from: f32,
    to: f32,
    /// Under the original's drop: the tick it landed and the height it
    /// landed at, if it landed within [`FALL_LIMIT`].
    landed: Option<(i32, f32)>,
}

impl Fall {
    fn drop_m(&self) -> f32 {
        (self.from - self.to) / 100.0
    }
}

/// What one scene showed under both rules.
#[derive(Debug, Default)]
struct Scene {
    falls: Vec<Fall>,
    /// Under the settle: ground actors (and the player) not supported on
    /// tick 1, and any of them unsupported on ticks 1 to 300 with a
    /// downward velocity faster than a walk-off's first tick.
    unsupported_at_one: Vec<String>,
    fell_after: Vec<String>,
}

fn mech_of(runtime: &MissionRuntime, slot: Option<usize>) -> &mercs_sim::mech::MechState {
    match slot {
        None => &runtime.pilots[0].mech,
        Some(slot) => &runtime.ai[slot].mech,
    }
}

fn census(bytes: &[u8], scene: &str) -> Option<Scene> {
    let mut seen = Scene::default();
    let input = MechInput::default();

    // **The settle**, which also says who would have fallen and to where.
    let (mut settled, labels) = assemble(bytes, scene, SpawnDrop::OnSupport)?;
    settled.step(&input);
    for set in &settled.spawns_set_down {
        // The one pilot is `None` here, as the census has always kept him.
        let slot = set.slot.ai();
        let mech = mech_of(&settled, slot);
        seen.falls.push(Fall {
            scene: scene.to_owned(),
            slot,
            who: slot.map_or_else(|| "player".to_owned(), |slot| labels[slot].clone()),
            class: mech.spec.actor_class,
            from: set.from,
            to: set.to,
            landed: None,
        });
    }
    let ground = |runtime: &MissionRuntime| -> Vec<Option<usize>> {
        std::iter::once(None)
            .chain((0..runtime.ai.len()).map(Some))
            .filter(|slot| {
                let mech = mech_of(runtime, *slot);
                mercs_sim::spawn_drop::is_ground_actor(mech) && !mech.destroyed
            })
            .collect()
    };
    for slot in ground(&settled) {
        if !mech_of(&settled, slot).supported {
            seen.unsupported_at_one.push(format!("{slot:?}"));
        }
    }
    for _ in 1..300 {
        settled.step(&input);
        for slot in ground(&settled) {
            let mech = mech_of(&settled, slot);
            // Faster than about a metre's free fall: not a step down a slope.
            if !mech.supported
                && mech.motion_y.velocity < -0.8
                && !seen.fell_after.contains(&format!("{slot:?}"))
            {
                seen.fell_after.push(format!("{slot:?}"));
            }
        }
    }

    // **The original's drop**: each of them falls; when does it land, and
    // where?
    if !seen.falls.is_empty() {
        let (mut falling, _) = assemble(bytes, scene, SpawnDrop::Fall)?;
        let mut left_ground = vec![false; seen.falls.len()];
        let start = falling.tick;
        while falling.tick - start < FALL_LIMIT && seen.falls.iter().any(|f| f.landed.is_none()) {
            falling.step(&input);
            let tick = falling.tick - start;
            for (n, fall) in seen.falls.iter_mut().enumerate() {
                let mech = mech_of(&falling, fall.slot);
                if !mech.supported {
                    left_ground[n] = true;
                } else if left_ground[n] && fall.landed.is_none() {
                    fall.landed = Some((tick, mech.position.y));
                }
            }
        }
    }
    Some(seen)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_starts_with_its_ground_actors_on_their_support() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every scene with a STAR");
    let mut all: Vec<Fall> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    let mut scenes_with_falls = 0;
    println!("scene\tslot\twho\tclass\tfrom\tto\tdrop_m\tlanded_tick\tlanded_y");
    for scene in &scenes {
        let Some(seen) = census(&bytes, scene) else {
            println!("{scene}\t(does not assemble)");
            continue;
        };
        if !seen.unsupported_at_one.is_empty() {
            failures.push(format!(
                "{scene}: unsupported on tick 1 under the settle: {:?}",
                seen.unsupported_at_one
            ));
        }
        if !seen.fell_after.is_empty() {
            println!(
                "{scene}: falling in ticks 2 to 300 under the settle (after the start): {:?}",
                seen.fell_after
            );
        }
        if seen.falls.iter().any(|f| f.from - f.to > TABLE_DROP) {
            scenes_with_falls += 1;
        }
        for fall in &seen.falls {
            let (tick, y) = fall
                .landed
                .map_or((String::from("-"), String::from("-")), |(t, y)| {
                    (t.to_string(), format!("{y:.1}"))
                });
            println!(
                "{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{tick}\t{y}",
                fall.scene,
                fall.slot
                    .map_or_else(|| "player".to_owned(), |s| s.to_string()),
                fall.who,
                fall.class,
                fall.from,
                fall.to,
                fall.drop_m()
            );
            match fall.landed {
                Some((_, y)) if (y - fall.to).abs() > 1.0 => failures.push(format!(
                    "{scene} {:?} {}: the fall lands at {y:.1}, the settle sets it at {:.1}",
                    fall.slot, fall.who, fall.to
                )),
                None => failures.push(format!(
                    "{scene} {:?} {}: no landing within {FALL_LIMIT} ticks under the drop",
                    fall.slot, fall.who
                )),
                _ => {}
            }
        }
        all.extend(seen.falls);
    }
    let over_table = all.iter().filter(|f| f.from - f.to > TABLE_DROP).count();
    let players = all.iter().filter(|f| f.slot.is_none()).count();
    println!(
        "spawn census: {} set down ({} over 3 m in {scenes_with_falls} scenes; {players} players), every one supported on tick 1",
        all.len(),
        over_table
    );
    for failure in &failures {
        println!("FAILED {failure}");
    }
    assert!(failures.is_empty(), "{} failures", failures.len());
    assert!(
        all.iter().any(|f| f.scene.eq_ignore_ascii_case("gra1scn1")),
        "gra1's raised enemies are among them"
    );
}

/// **Every emplacement's height over the support under it** (fixes-37, the
/// owner's checklist 35 on mcc3scn1: "The Rebel Artilery units on top of the
/// butte are each placed slightly above the ground ... we should probably
/// settle them properly on the surface"). An emplacement (raw class 3) never
/// translates and the start does not set it down (`spawn_drop`), so it stands
/// at its marker's height for the mission: this lists, scene by scene, each
/// one's feet over the surface the settle would ask
/// ([`mercs_sim::support::SupportSurface::settling_height`]), the archive's
/// world with no relief, and the flyers (raw classes 2 and 8) beside them.
/// A census, not a check: it prints and asserts only that mcc3's three are
/// found.
///
/// ```text
/// tools/archive-one.sh <out> mercs-app -- spawn_ground::emplacement_census
/// ```
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn emplacement_census() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let input = MechInput::default();
    let (mut count, mut floating, mut sunk) = (0, 0, 0);
    let mut flyers = 0;
    let mut mcc3 = 0;
    println!("emplacement\tscene\tslot\twho\tfeet_cm");
    for scene in &scenes {
        let Some((mut runtime, labels)) = assemble(&bytes, scene, SpawnDrop::OnSupport) else {
            continue;
        };
        runtime.step(&input);
        for (slot, actor) in runtime.ai.iter().enumerate() {
            let mech = &actor.mech;
            if matches!(mech.spec.actor_class, 2 | 8) {
                flyers += 1;
            }
            if !mech.is_emplacement() || mech.destroyed {
                continue;
            }
            let at = mech.support_query();
            let surface = runtime.support.settling_height(at.x, at.z, at.y);
            let feet = mech.position.y - mech.resting_height() - surface;
            count += 1;
            if feet > 1.0 {
                floating += 1;
            } else if feet < -1.0 {
                sunk += 1;
            }
            if scene.eq_ignore_ascii_case("mcc3scn1") {
                mcc3 += 1;
            }
            println!("emplacement\t{scene}\t{slot}\t{}\t{feet:.1}", labels[slot]);
        }
    }
    println!(
        "emplacement census: {count} emplacements in {} scenes; {floating} more than 1 cm over their surface, \
         {sunk} more than 1 cm under it; {flyers} flyers (raw classes 2 and 8)",
        scenes.len()
    );
    assert_eq!(mcc3, 3, "mcc3scn1's three artillery turrets");
    // **Under `RULE` 110's `Settled`** (Enhanced, `mercs_sim::actor_rest`):
    // mcc3's and lut3's three are set on their surfaces and stand there,
    // tra2's turret parked 4 km up stays.
    for (scene, set) in [("mcc3scn1", 3), ("lut3scn1", 3), ("tra2scn1", 0)] {
        let (mut runtime, _) = assemble(&bytes, scene, SpawnDrop::OnSupport).expect(scene);
        runtime.actor_rest = mercs_sim::actor_rest::ActorRest::Settled;
        runtime.step(&input);
        let emplacements: Vec<_> = runtime
            .spawns_set_down
            .iter()
            .filter(|s| {
                s.slot
                    .ai()
                    .is_some_and(|slot| runtime.ai[slot].mech.is_emplacement())
            })
            .collect();
        assert_eq!(emplacements.len(), set, "{scene}: {emplacements:?}");
        for s in emplacements {
            let mech = &runtime.ai[s.slot.ai().expect("an AI slot")].mech;
            let at = mech.support_query();
            let feet = mech.position.y
                - mech.resting_height()
                - runtime.support.settling_height(at.x, at.z, at.y);
            assert!(
                feet.abs() <= 1.0,
                "{scene}: {s:?} stands {feet:.1} off its surface"
            );
            println!("settled {scene} {s:?}");
        }
    }
}
