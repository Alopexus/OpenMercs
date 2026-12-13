//! Runs one original scene as a fight and asserts that shots leave, land, and
//! show up on the HUD.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --test integration mission_fight:: -- --ignored --nocapture
//! ```
//!
//! **Why this exists.** Three faults sat in the shipped client at once, each
//! invisible to the whole suite and each obvious within seconds of flying it:
//! every shot the player fired struck the player on the tick it left the barrel,
//! every projectile in the world travelled along the ground, and the damage
//! silhouette was a constant. None of them is reachable from a kernel test,
//! because each is a *join* between two parts that are individually correct —
//! the shot source against the target list, the muzzle against the actor origin,
//! the HUD state against the Mech. This is the smallest thing that exercises the
//! joins on real data.
//!
//! It asserts directions rather than figures. The scene, the stand-ins and the
//! weapon are all choices, so the numbers move; what must not move is that the
//! player's shots survive, that they fly at the height they were fired from, and
//! that damage reaches both sides and the HUD.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::relief_install::Recipe;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

/// A scene that engages from the opening seconds and trades damage both
/// ways under the corrected marker frame: `med1scn1`, the AI firing 66 and
/// landing on the player within the run.
///
/// It was `bet3scn1` until 2026-09-12, when the markers were taken into the
/// scene's frame (`mercs_assets::instantiate::marker_position`) and every
/// spawn moved to its mirror position. On `bet3scn1` the AI still fires
/// eighty times but its shots stop on the world between the lances, and the
/// player is never hurt; `iva2scn1`, `wol1scn1` and `rec1scn1` open with no
/// AI shot at all, and `lut1scn1` and `mcc1scn1` pass as this one does.
///
/// Overridable through `MERCS_SCENE`, because which weapons a fight fields is a
/// property of the scene and some questions only one scene can answer — the
/// target-heat payload reaches nothing on a scene whose actors carry no flamer
/// and no PPC, and reporting a no-op there says nothing either way.
const DEFAULT_SCENE: &str = "med1scn1";

fn scene() -> String {
    std::env::var("MERCS_SCENE").unwrap_or_else(|_| DEFAULT_SCENE.to_string())
}

/// Long enough for a lance to close and trade: about 220 seconds at 182 Hz.
const TICKS: u32 = 40_000;

/// The chassis's own weapons, exactly as the client binds them.
fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// A catalog record's own name, for a report that would otherwise print an index.
fn name_of(index: u32) -> Option<&'static str> {
    mercs_sim::weapon_catalog::entry_at(index).map(|record| record.name)
}

fn stand_ins() -> StandIns {
    StandIns {
        // **The original's difficulty at its shipped level** (D6, `RULE`
        // version 39): every fight is flown under it now, so this one is.
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// **An original scene fights and the damage reaches the HUD**, over the flat
/// floor.
///
/// **And the same fight over the ground relief** (ADR 0048), at the starting
/// strength (the tests' audit, C143: it was
/// `an_original_scene_fights_over_the_ground_relief`): every claim above
/// still holds with the rule on, and the relief was under it. The plan's G3
/// acceptance: `mission_fight` passing with the rule on. Each setting prints
/// its name before it runs, so a failure's captured output names it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_original_scene_fights_and_the_damage_reaches_the_hud() {
    for (name, relief) in [
        (
            "an_original_scene_fights_and_the_damage_reaches_the_hud",
            None,
        ),
        ("an_original_scene_fights_over_the_ground_relief", Some(1.0)),
    ] {
        println!("fight: {name} (relief {relief:?})");
        fight(relief);
    }
}

/// **The relief's tiles built ahead change nothing** (ADR 0048): a fight
/// over the relief at the 30° cap, its tiles built as things come near, and
/// the same fight with every tile within a kilometre of every actor built
/// before the first tick, agree at every checkpoint. So the order the tiles
/// are built in, and how many there are, cannot change a result, which is
/// the plan's claim for a tile that depends only on its coordinates. The
/// control: the fight over the flat floor differs from both.
///
/// **Under recipes 2 and 3** (N16). Recipe 2 at strength 5 is the fight
/// this was written for: its shots land on the relief, 200-250 m ahead of
/// the player where the ground dips (9 cm at 200 m, 4 m at 250 m). Under
/// recipe 3 the ground there is level with the floor to the centimetre at
/// 200 m and 12 cm down at 250 m (a different function: other noise, other
/// regions, rounder masks), so at strengths 5, 10 and 20 no shot meets the
/// relief. Recipe 3's case is held at strength 20
/// by the fight differing from the flat floor's instead (the Mechs stand
/// and walk on it). Measured with the ground-ahead line `checkpoints`
/// prints.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_relief_built_ahead_changes_nothing_in_a_fight() {
    let bytes = archive();
    let scene = scene();
    let flat = checkpoints(&bytes, &scene, None, false);
    println!("flat  {:x?}", flat.0);
    for (strength, recipe, shots_meet_it) in [(5.0, Recipe::V2, true), (20.0, Recipe::V3, false)] {
        let relief = Some((strength, recipe));
        let lazy = checkpoints(&bytes, &scene, relief, false);
        let ahead = checkpoints(&bytes, &scene, relief, true);
        let label = format!("strength {strength}, {recipe:?}");
        println!("{label}: lazy  {:x?}", lazy.0);
        println!("{label}: ahead {:x?}", ahead.0);
        println!(
            "{label}: relief tiles ensured: {} lazily, {} built ahead; {} and {} shots landed on the relief",
            lazy.1, ahead.1, lazy.2, ahead.2
        );
        assert!(
            ahead.1 > lazy.1,
            "{label}: building ahead built no more tiles"
        );
        if shots_meet_it {
            assert!(
                lazy.2 > 0,
                "{label}: no shot met the relief, so it took no part in the fight"
            );
        }
        assert_eq!(
            lazy.0, ahead.0,
            "{label}: the tiles built ahead changed the fight"
        );
        assert_ne!(lazy.0, flat.0, "{label}: the relief changed nothing at all");
    }
}

/// A fight's state hashed every 2,000 ticks over 20,000, how many relief
/// tiles were ensured by its end, and how many shots landed on the relief.
fn checkpoints(
    bytes: &[u8],
    scene: &str,
    relief: Option<(f32, Recipe)>,
    ahead: bool,
) -> (Vec<u64>, usize, u64) {
    let mut runtime = fight_mission(bytes, scene, relief);
    if ahead {
        let mut centres = vec![runtime.pilots[0].mech.position];
        centres.extend(runtime.ai.iter().map(|actor| actor.mech.position));
        for centre in centres {
            runtime.build_relief_ahead(centre, 100_000.0);
        }
    }
    let input = MechInput {
        throttle: 0.6,
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };
    let mut hashes = Vec::new();
    let mut on_relief = 0;
    for tick in 1..=20_000u32 {
        on_relief += runtime.step(&input).relief_impacts;
        if tick % 2_000 == 0 {
            hashes.push(state_hash(&runtime));
        }
    }
    println!(
        "  at tick {}: the player at {:?}, destroyed {}; {} of {} AI Mechs destroyed",
        runtime.tick,
        runtime.pilots[0].mech.position,
        runtime.pilots[0].mech.destroyed,
        runtime.ai.iter().filter(|a| a.mech.destroyed).count(),
        runtime.ai.len()
    );
    // Where the player's shots come down: the ground ahead of where it ends.
    if let Some(field) = runtime.support.relief() {
        let p = runtime.pilots[0].mech.position;
        let line: Vec<String> = (0..12)
            .map(|i| {
                let z = p.z + i as f32 * 5_000.0;
                format!("{:.0}", field.height_at(p.x, z).unwrap_or(0.0))
            })
            .collect();
        println!(
            "  the ground ahead of the player every 50 m: {}",
            line.join(" ")
        );
    }
    let ensured = runtime
        .relief_census()
        .map_or(0, |(_, ensured, _, _)| ensured);
    (hashes, ensured, on_relief)
}

/// The fight's state as one number: the tick, the random stream, every
/// Mech's place, heading and sections, the live shots.
fn state_hash(runtime: &MissionRuntime) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    fold(runtime.tick as u64);
    let (uniform, gaussian) = runtime.random.cursors();
    fold(uniform as u64);
    fold(gaussian as u64);
    for mech in std::iter::once(&runtime.pilots[0].mech).chain(runtime.ai.iter().map(|a| &a.mech)) {
        for v in [
            mech.position.x,
            mech.position.y,
            mech.position.z,
            mech.heading_degrees,
        ] {
            fold(u64::from(v.to_bits()));
        }
        for section in &mech.sections {
            for v in [section.front_armor, section.rear_armor, section.internal] {
                fold(u64::from(v.to_bits()));
            }
        }
    }
    fold(runtime.projectiles.live() as u64);
    hash
}

/// The fight's mission, in its own world, with the relief under it at
/// `relief`'s strength when it names one.
pub(crate) fn fight_mission(
    bytes: &[u8],
    scene: &str,
    relief: Option<(f32, Recipe)>,
) -> MissionRuntime {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted: the control.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    let stand_ins = StandIns {
        ground_relief: relief.is_some(),
        ..stand_ins()
    };
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins)
        .expect("the scene should assemble into a runnable mission");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    if let Some((strength, recipe)) = relief {
        let (installed, _) = mercs_app::relief_install::install_sharing_under(
            &scene_world,
            &mut runtime,
            scene,
            [],
            strength,
            recipe,
        )
        .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        println!("{installed}");
    }
    runtime
}

fn fight(relief: Option<f32>) {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = scene();
    let closure = assembly::closure_of(&resources, &scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted: the control.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    let stand_ins = StandIns {
        ground_relief: relief.is_some(),
        ..stand_ins()
    };
    let (mut runtime, report) = assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins)
        .expect("the scene should assemble into a runnable mission");
    assert!(report.actors_live > 1, "a fight needs more than one actor");
    measure_actors(&bytes, &mut runtime, &report);
    // **The fight happens in the mission's own world**, which is what Stage 8's
    // exit gate requires this test to be re-measured in: every landing rate this
    // project published before was measured on an empty plane, so none of them was
    // the game's number. The world supplies three things at once — what an actor
    // stands on, what stops a shot, and what its legs have to walk around.
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    if let Some(strength) = relief {
        let installed =
            mercs_app::relief_install::install(&scene_world, &mut runtime, &scene, strength)
                .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        println!("{installed}");
    }
    assert!(
        runtime.actor_volumes.iter().flatten().count() > 1,
        "the actors should be hit in their own chassis boxes, not in a fallback cube"
    );
    // **Before a single tick.** Comparing this with the same dump at the end is
    // what separates "the archive authors these records complete" from "they
    // complete on the first update", and those want different fixes. See the
    // handover's item 7.
    dump_objectives(&runtime, "before tick zero");
    // **The loadout is the chassis's own, not one weapon repeated.** This is what
    // binding the catalog changed: a Timber Wolf carries ten weapons across four
    // families, and while every Mech fired one representative energy weapon there
    // was nothing here to tell apart. A binding that silently fell back to a
    // single class would still fight, still land hits, and still pass every other
    // assertion in this test.
    let weapons = &runtime.pilots[0].mech.spec.weapons;
    println!("player carries {} weapons", weapons.len());
    for weapon in weapons {
        println!(
            "  {:>5} damage, {:>4} heat, {:>4} speed, {:>5} lifetime, recycle {:>4}{}",
            weapon.class.damage_per_projectile,
            weapon.class.heat_per_shot,
            weapon.class.projectile_speed,
            weapon.class.lifetime_ticks,
            weapon.class.recycle_ticks,
            if weapon.class.repeats_on_hold {
                ""
            } else {
                ", one per press"
            },
        );
    }
    assert!(
        weapons.len() > 1,
        "a Timber Wolf carries more than one weapon"
    );

    // **The chassis carries real ammunition bins.** A Timber Wolf mounts machine
    // guns and LRM20s, both of which draw rounds, so a loadout with no bins at all
    // would mean the archive's ammunition records never reached the Mech.
    println!("ammunition bins:");
    for bin in &runtime.pilots[0].mech.ammunition {
        let name =
            mercs_sim::weapon_catalog::entry_at(bin.class_index).map_or("?", |record| record.name);
        println!("  {name:>10}: {} rounds", bin.rounds);
    }
    assert!(
        !runtime.pilots[0].mech.ammunition.is_empty(),
        "this chassis mounts ballistic and missile weapons and should carry rounds"
    );
    assert!(
        runtime.pilots[0]
            .mech
            .ammunition
            .iter()
            .all(|bin| bin.rounds > 0 || bin.rounds == mercs_sim::ammunition::UNLIMITED),
        "a bin was built empty, which would mean a weapon that can never fire"
    );
    let distinct = weapons
        .iter()
        .map(|weapon| {
            (
                weapon.class.recycle_ticks,
                weapon.class.lifetime_ticks,
                weapon.class.projectile_speed.to_bits(),
            )
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        distinct.len() > 1,
        "every weapon on the chassis is identical, which is the stand-in's          signature rather than a real loadout"
    );
    assert!(
        weapons.iter().any(|weapon| !weapon.class.repeats_on_hold),
        "nothing on this chassis fires one cycle per press, so the recovered          repeat flag is reaching nothing"
    );

    let built = runtime.pilots[0].mech.spec.sections;
    let input = MechInput {
        throttle: 0.6,
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };

    let mut fired = 0u64;
    let mut ai_fired = 0u64;
    // **Whether the alpha strike is exercised on this scene at all**, which
    // `lut4scn1` does not do: its mode-2 pilots are all parked in `dead`. See
    // `MissionRuntime::alpha_strike_weapons`.
    let mut alpha_strikes = 0u64;
    let mut impacts = 0u64;
    let mut scenery_impacts = 0u64;
    let mut relief_impacts = 0u64;
    let mut scenery_destroyed = 0u64;
    let (mut critical_hits, mut weapons_destroyed, mut ammunition_explosions) = (0u64, 0u64, 0u64);
    let destructible_at_start = runtime
        .scenery_statics
        .iter()
        .flatten()
        .filter(|link| {
            runtime
                .world
                .statics
                .get(i32::from(link.handle.slot()))
                .is_some_and(|object| object.hit_points > 0)
        })
        .count();
    let mut peak_live = 0usize;
    // How many times a projectile the *player* fired was seen in flight, counted
    // once per tick per projectile. Sourcing the player's shots to anything but
    // their own world handle makes each one strike the player on the tick it is
    // created — inside the very same `step` — so not one is ever observable here,
    // however many the AI has in the air.
    let player_source = runtime.player_shot_source();
    let mut player_projectile_sightings = 0usize;
    // **The lowest any projectile was ever seen at, on the tick it was
    // created.** A shot leaves the barrel at a fire origin, so a *new*
    // projectile below the lowest origin in the scene is the ground-level
    // fault returning.
    //
    // **It used to be the lowest a projectile ever reached over its whole
    // flight, and weapon convergence invalidated that** (2026-09-11,
    // ADR 0018). A Mech now aims *down* at what its crosshair is over and an
    // AI actor aims down at its target's centre mass, so a shot that misses
    // carries on into the ground and a shot at anything below the muzzle
    // descends by design. The guard is re-pointed at what it was always for —
    // where a shot **starts** — rather than deleted, because the fault it
    // catches has not gone anywhere: a lost muzzle still puts every shot in
    // the world at zero.
    let mut lowest = f32::MAX;
    // And the lowest a projectile ever reached, kept for the report: it is a
    // useful number and it is no longer an assertion.
    let mut lowest_in_flight = f32::MAX;
    // The lowest fire origin any actor in this scene authors, which is the floor
    // the assertion below is measured against. **Derived, not a constant**: it is
    // whatever the archive's own chassis say, and a Timber Wolf's arms sit well
    // under the eight metres the stand-in used to put every shot at.
    let lowest_origin = runtime
        .actor_muzzles
        .iter()
        .flatten()
        .flat_map(|origins| origins.locations.iter().flatten())
        .map(|origin| origin.y)
        .fold(f32::MAX, f32::min)
        .min(800.0);
    // **What the scene can cook the player with.** Six of the sixty-six records
    // carry heat to whatever they strike — both flamers, all three PPCs and the
    // nuke — so on a scene fielding none of them the payload is unreachable and a
    // heat figure measured here says nothing about it either way. Reported rather
    // than asserted for exactly that reason: `bet3scn1` fields none.
    let cooking: Vec<(usize, &'static str)> = runtime
        .ai
        .iter()
        .enumerate()
        .flat_map(|(index, actor)| {
            actor
                .mech
                .spec
                .weapons
                .iter()
                .filter(|mount| mount.class.target_heat_payload != 0.0)
                .map(move |mount| (index, mount.catalog_index.and_then(name_of).unwrap_or("?")))
        })
        .collect();

    let mut peak_heat = 0.0f32;
    let mut heating_impacts = 0u64;
    // Sightings of a heat-carrying projectile in flight, counted once per tick per
    // projectile. **This is what separates "never fired" from "never landed."** A
    // payload that is bound, carried and simply missing everything reads the same
    // as one that never left the barrel if only impacts are counted.
    let mut heating_sightings = 0usize;
    // **The tick the player dies on, if it does.** Every AI star's objective binds
    // `Actor#0`, so this is the tick their orders complete and they stand down —
    // and everything after it is a mission that has already ended.
    let mut player_died_at: Option<u32> = None;
    for tick in 0..TICKS {
        let step = runtime.step(&input);
        if player_died_at.is_none() {
            let player = mercs_sim::ai::TargetHandle::new(mercs_sim::ai::TargetFamily::Actor, 0);
            if runtime
                .world
                .flags(player)
                .is_some_and(mercs_sim::objectives::is_destroyed)
            {
                player_died_at = Some(tick);
            }
        }
        fired += step.fired;
        ai_fired += step.ai_fired;
        alpha_strikes += step.alpha_strikes;
        impacts += step.impacts;
        scenery_impacts += step.scenery_impacts;
        relief_impacts += step.relief_impacts;
        scenery_destroyed += step.scenery_destroyed;
        critical_hits += step.critical_hits;
        weapons_destroyed += step.weapons_destroyed;
        ammunition_explosions += step.ammunition_explosions;
        peak_live = peak_live.max(step.live_projectiles);
        peak_heat = peak_heat.max(runtime.pilots[0].mech.heat.current);
        heating_impacts += step.heating_impacts;
        for projectile in runtime.projectiles.iter() {
            lowest_in_flight = lowest_in_flight.min(projectile.position.y);
            // **Where it left the barrel, with its one tick of travel undone.**
            // A projectile is only ever visible from out here *after* the
            // update has integrated it once, and a shot aimed down covers its
            // own speed in that tick — 44 units on the scene this defaults to,
            // which is enough to put a birth below the muzzle it came from.
            // Subtracting the velocity it is carrying reconstructs the muzzle
            // to within the acceleration term, which is zero for everything
            // that does not fall.
            //
            // **Over the ground relief the floor is not at zero** (ADR 0048):
            // a Mech in a dip fires from below the flat floor's muzzle
            // height, and one on a rise from above it. So the birth is
            // measured from the relief under it, which is zero with the rule
            // off, and the guard keeps asking where a shot starts.
            if projectile.elapsed_ticks <= 1 {
                let born = Vector3 {
                    y: projectile.position.y - projectile.velocity.y,
                    ..projectile.position
                };
                let ground = runtime
                    .support
                    .relief()
                    .and_then(|field| field.height_at(born.x, born.z))
                    .unwrap_or(0.0);
                lowest = lowest.min(born.y - ground);
            }
            if projectile.heat_payload != 0.0 {
                heating_sightings += 1;
            }
            if projectile.source == player_source {
                player_projectile_sightings += 1;
            }
        }
    }

    println!("{scene}: {} actors placed", report.actors_live);
    println!("  player fired {fired}, AI fired {ai_fired}, {impacts} impacts");
    {
        let mut pilots: std::collections::BTreeMap<u8, (i32, usize)> =
            std::collections::BTreeMap::new();
        for actor in &runtime.ai {
            let index = actor.config.pilot_index;
            let entry = pilots
                .entry(index)
                .or_insert((mercs_sim::pilot::record(index).mode, 0));
            entry.1 += 1;
        }
        println!("  pilots (record, mode, actors): {pilots:?}");
        println!("  {alpha_strikes} alpha-strike selections");
    }
    println!(
        "  {scenery_impacts} of those stopped on the world: {} colliders, {} support boxes, {} support polygons",
        runtime.scenery.len(),
        runtime.support.boxes().len(),
        runtime.support.polygons().len()
    );
    // **Buildings blow up.** Each collider a `GT\0\0` record names carries the
    // record's hit points, and a shot, a splash or a hard enough collision
    // takes them; at zero the object bursts and is removed. Reported rather
    // than asserted because whether the fight's fire crosses a building is
    // the scene's business.
    println!(
        "  {scenery_destroyed} static objects destroyed, of {destructible_at_start} with hit points behind a collider at the start ({} statics placed, {} with hit points, {} behind a collider); destroyed: {:?}",
        report.statics.len(),
        report.statics.iter().filter(|s| s.hit_points > 0).count(),
        runtime.scenery_statics.iter().flatten().count(),
        report
            .statics
            .iter()
            .filter(|placed| {
                runtime.world.flags(placed.handle).is_some_and(|flags| {
                    flags.contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B)
                })
            })
            .map(|placed| (placed.name.as_str(), placed.hit_points))
            .collect::<Vec<_>>()
    );
    println!(
        "  {peak_live} projectiles in the pool at once, lowest at birth {lowest}, \
         lowest in flight {lowest_in_flight}"
    );
    // **Breaches roll criticals.** A weapon hit destroys the weapon; an
    // ammunition hit with rounds in the bin explodes it and, the option on in
    // the shipped data, kills the Mech. Reported rather than asserted: whether
    // a breach lands on a bin is the dice's business.
    println!(
        "  {critical_hits} critical hits, {weapons_destroyed} weapons destroyed, {ammunition_explosions} ammunition explosions; the player carries {} rounds in {} bins",
        runtime.pilots[0]
            .mech
            .ammunition
            .iter()
            .map(|bin| bin.rounds.max(0))
            .sum::<i32>(),
        runtime.pilots[0].mech.ammunition.len()
    );
    println!("  {player_projectile_sightings} sightings of a player projectile in flight");
    println!("  the player's heat peaked at {peak_heat:.2}");
    if cooking.is_empty() {
        println!("  no actor here carries a weapon that heats its target");
    } else {
        println!(
            "  {} mounts here heat their target: {cooking:?}",
            cooking.len()
        );
    }
    println!(
        "  {heating_sightings} sightings of a heat-carrying projectile,          {heating_impacts} impacts delivered heat"
    );

    // **What each actor brought and whether it fought.** A scene decides which
    // recovered rules are reachable at all, and a figure measured without this says
    // nothing: a payload no actor carries, one carried by an actor that never fires,
    // and one that is not bound at all are three different things that produce the
    // same zero. Reported rather than asserted, because which actors engage is a
    // property of the scene and not a claim this test makes.
    println!(
        "stars: {} declared, current objective per star {:?}",
        runtime.mission.spec.stars.len(),
        runtime.mission.current_objective,
    );
    println!(
        "  star group_index per star: {:?}",
        runtime
            .mission
            .spec
            .stars
            .iter()
            .map(|star| star.group_index)
            .collect::<Vec<_>>()
    );
    println!(
        "  objectives declared per star: {:?}",
        runtime
            .mission
            .spec
            .stars
            .iter()
            .map(|star| star.objectives.len())
            .collect::<Vec<_>>()
    );
    println!(
        "player died at tick {player_died_at:?} of {TICKS}; every AI star's objective binds Actor#0"
    );
    dump_objectives(&runtime, "at the end of the run");
    println!("  live record per group: {:?}", runtime.ai_live_record);
    println!("actors on this scene, and what they did:");
    for (index, actor) in runtime.ai.iter().enumerate() {
        let chassis = report
            .actor_chassis
            .get(actor.actor_index)
            .map_or("?", String::as_str);
        let carried: Vec<&str> = actor
            .mech
            .spec
            .weapons
            .iter()
            .map(|mount| mount.catalog_index.and_then(name_of).unwrap_or("?"))
            .collect();
        let away = actor.mech.position;
        let here = runtime.pilots[0].mech.position;
        let distance =
            ((away.x - here.x).powi(2) + (away.y - here.y).powi(2) + (away.z - here.z).powi(2))
                .sqrt();
        println!(
            "       targets working {:#06x} persistent {:#06x}  manoeuvre {}",
            actor.rules.targets.working, actor.rules.targets.persistent, actor.manoeuvre.current,
        );
        let merged = actor.layers.merged(actor.rules.state);
        if merged.is_empty() {
            println!("       no rules at all for state {}", actor.rules.state);
        }
        for rule in &merged {
            println!(
                "       rule {:?} a={:#06x} b={} gate {:?} -> state {} sel {:#06x}",
                rule.condition,
                rule.selector_a,
                rule.operand_b,
                rule.gate,
                rule.destination_state,
                rule.destination_selector,
            );
        }
        println!(
            "  {index:>2} {chassis:<10} group {} state {} {:>7.0} units away  {}",
            actor.group,
            actor.rules.state,
            distance,
            carried.join(" ")
        );
    }

    assert!(fired > 0, "the player never got a shot away");
    assert!(ai_fired > 0, "no AI actor ever fired");

    // **The player's shots have to survive leaving the barrel.**
    assert!(
        player_projectile_sightings > 0,
        "not one of the player's {fired} shots was ever seen in flight, which is \
         what a projectile dying inside its own launcher looks like"
    );
    assert!(peak_live > 0, "the pool was never occupied at all");

    // **Every actor's muzzles came from its own chassis.** Without this the whole
    // scene falls back to one height on the centre line and the check below is
    // measuring the stand-in rather than the recovery.
    let measured = runtime.actor_muzzles.iter().flatten().count();
    assert!(
        measured > 1,
        "only {measured} of {} actors got fire origins from their chassis",
        runtime.actor_muzzles.len()
    );

    // **A Mech does not fire everything from one point.** The player's own chassis
    // authors an origin per body location, and if they had all collapsed to one
    // height the per-mount path would be dead while still looking measured.
    let player_origins = runtime.actor_muzzles[runtime.pilots[0].actor_index.expect("placed")]
        .expect("the player's chassis authors fire origins");
    let heights: Vec<f32> = player_origins
        .locations
        .iter()
        .flatten()
        .map(|origin| origin.y)
        .collect();
    assert!(
        heights
            .iter()
            .any(|height| (height - heights[0]).abs() > 1.0),
        "every one of the player's fire origins is at the same height: {heights:?}"
    );

    // **Nothing *starts* on the ground.** An actor's position is the point its
    // feet stand on, so a lost muzzle puts every shot in the world at zero.
    // Where a shot *ends* is no longer this test's business; see the note on
    // `lowest`. Over the relief a muzzle stands a few metres off its feet,
    // where the ground can be a little higher than under them: a metre's
    // slack, a 3 m offset over an 18° slope, against the starting strength's
    // 6.8° at most.
    let slack = if relief.is_some() { 100.0 } else { 0.0 };
    assert!(
        lowest >= lowest_origin - 1.0 - slack,
        "a projectile was born at {lowest}, below the lowest fire origin in the scene, \
         {lowest_origin}"
    );
    assert!(
        lowest_origin > 100.0,
        "the lowest fire origin is {lowest_origin}, which is on the floor"
    );

    assert!(impacts > 0, "nothing hit anything over {TICKS} ticks");

    // **The assertions below are about `DEFAULT_SCENE`.** `MERCS_SCENE` makes this
    // a diagnostic over any mission in the archive, and two of those do not
    // satisfy them — recorded here rather than weakened away, because each says
    // something and neither says this test is wrong:
    //
    // - `lut4scn1` fails "nothing starts on the ground" with a projectile at
    //   `-3320`. It fails identically on an empty plane, so it predates the world
    //   reaching the simulation and is a fire origin or a spawn below zero rather
    //   than anything about terrain;
    // - `dou1scn1` fails "no AI actor took any damage from the player" once the
    //   world is in. Its four actors sit 380 to 1,350 metres away in states 5 and
    //   10 and never close — the open question the combat handover records — so
    //   whether one of the player's shots reaches anybody is luck, and the change
    //   re-rolled it. The player's position is identical either way and so are
    //   every actor's, which is what says this is the scene and not the geometry.

    // **Damage reaches both sides.** The player is a placed actor, so the AI can
    // hit them, and the AI actors are real Mechs, so the player can hit those.
    let player_hurt = runtime.pilots[0]
        .mech
        .sections
        .iter()
        .zip(&built)
        .any(|(now, was)| now.front_armor < was.front_armor || now.rear_armor < was.rear_armor);
    assert!(player_hurt, "the player took no damage in a fight");

    let ai_hurt = runtime.ai.iter().any(|actor| {
        actor
            .mech
            .sections
            .iter()
            .zip(&actor.mech.spec.sections)
            .any(|(now, was)| now.front_armor < was.front_armor || now.rear_armor < was.rear_armor)
    });
    assert!(ai_hurt, "no AI actor took any damage from the player");

    // **And it reaches the HUD.** This is the mapping the client draws from; it
    // used to be a constant, so a Mech being shot to pieces read as untouched.
    let hud = mercs_app::hud::state_from_mech(&runtime.pilots[0].mech, Some(0));
    for (index, section) in hud.sections.iter().enumerate() {
        println!(
            "  section {index}: armour {:.3}, internal {:.3}",
            section.armour, section.internal
        );
    }
    assert!(
        hud.sections.iter().any(|section| section.armour < 1.0),
        "the silhouette reads as undamaged after a fight the player lost armour in"
    );

    // **And over the relief, the relief was there**, and with the rule off,
    // nowhere.
    let census = runtime.relief_census();
    println!("  relief: census {census:?}, {relief_impacts} shots landed on it");
    match relief {
        Some(_) => assert!(
            census.is_some_and(|(built, ensured, targets, _)| built > 0
                && ensured > 0
                && targets > 0),
            "the relief was installed and built nothing"
        ),
        None => {
            assert_eq!(census, None, "a relief under a flight with the rule off");
            assert_eq!(relief_impacts, 0);
        }
    }
}

/// **Tapping a fire group walks a real chassis through its whole loadout.**
///
/// Every weapon the archive ships sits in group 0 - the `MEK` mount selector is
/// zero on all 1,376 of them - so on an authored Mech one group key reaches
/// everything. That makes this the end-to-end check that the group path finds
/// real mounts: a Timber Wolf carries ten weapons across four families, and
/// tapping should put shots through most of them rather than pumping slot 0.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn tapping_a_fire_group_walks_a_real_loadout() {
    use std::collections::BTreeSet;

    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = scene();
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
            .expect("the scene should assemble");
    measure_actors(&bytes, &mut runtime, &report);

    let carried = runtime.pilots[0].mech.spec.weapons.len();
    assert!(carried > 1, "this chassis carries {carried} weapons");
    assert!(
        runtime.pilots[0]
            .mech
            .spec
            .weapons
            .iter()
            .all(|mount| mount.group == 0),
        "the archive puts every mount in group 0, so one key should reach them all"
    );

    // Press and release, with enough ticks between presses for recycles to clear.
    let press = MechInput {
        fire_group: Some(0),
        ..MechInput::default()
    };
    //
    // **Shots are collected on every tick, not just the press.** A real weapon's
    // cadence is tens of ticks, so the slot enters its firing phase on the press
    // and emits its first projectile well after the key is back up. Sampling only
    // the press tick reports nothing at all, which is how this test first read.
    let mut fired: BTreeSet<usize> = BTreeSet::new();
    let collect = |runtime: &MissionRuntime, fired: &mut BTreeSet<usize>| {
        fired.extend(
            runtime.pilots[0]
                .mech
                .last_shots
                .iter()
                .map(|shot| shot.slot),
        );
    };
    for _ in 0..60 {
        runtime.step(&press);
        collect(&runtime, &mut fired);
        for _ in 0..200 {
            runtime.step(&MechInput::default());
            collect(&runtime, &mut fired);
        }
    }

    println!(
        "group 0 reached {} of {carried} slots: {fired:?}",
        fired.len()
    );
    assert!(
        fired.len() > carried / 2,
        "the group walked only {} of {carried} slots, which is not a ripple",
        fired.len()
    );
}

/// Every star's objectives, their status and their kind mask.
///
/// A group with no eligible record gets no order, and an actor with no order
/// carries only the spawn default — whose rules for the states these actors sit
/// in lead back to those same states. So this table is the top of the chain that
/// ends in an actor standing in a field. See the handover.
fn dump_objectives(runtime: &mercs_sim::mission_runtime::MissionRuntime, when: &str) {
    println!("objectives {when}:");
    // Who `Actor#N` actually is, and whether the world reads it as destroyed.
    // Every AI star's `ALL_TARGETS_PASS` record binds `Actor#0`, so this line is
    // the one that says whether that record is answering about the right body.
    let owners: Vec<String> = runtime
        .actor_handles
        .iter()
        .enumerate()
        .filter_map(|(index, handle)| handle.map(|h| format!("idx{index}->slot{}", h.slot())))
        .collect();
    println!("  actor_index -> world slot: {}", owners.join(" "));
    let slots: Vec<String> = (0..6u8)
        .map(|slot| {
            let handle = mercs_sim::ai::TargetHandle::new(mercs_sim::ai::TargetFamily::Actor, slot);
            match runtime.world.flags(handle) {
                Some(flags) => format!(
                    "#{slot}:{}",
                    if mercs_sim::objectives::is_destroyed(flags) {
                        "DESTROYED"
                    } else {
                        "alive"
                    }
                ),
                None => format!("#{slot}:unresolved"),
            }
        })
        .collect();
    println!("  Actor slots: {}", slots.join(" "));
    println!(
        "  player is actor_index {:?}; AI actor_indexes {:?}",
        runtime.pilots[0].actor_index,
        runtime
            .ai
            .iter()
            .map(|actor| actor.actor_index)
            .collect::<Vec<_>>()
    );
    for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
        let rows: Vec<String> = spec
            .objectives
            .iter()
            .enumerate()
            .map(|(index, objective)| {
                let bound = runtime
                    .bound
                    .get(star)
                    .and_then(|star| star.get(index))
                    .map(|bound| {
                        let handles: Vec<String> = bound
                            .handles()
                            .iter()
                            .map(|handle| {
                                format!(
                                    "{:?}#{}{}",
                                    handle.family(),
                                    handle.slot(),
                                    if handle.is_invalid() { "!" } else { "" }
                                )
                            })
                            .collect();
                        if handles.is_empty() {
                            "none".to_string()
                        } else {
                            handles.join(",")
                        }
                    })
                    .unwrap_or_else(|| "-".to_string());
                format!(
                    "{index}:{:?}/mask{:#x}/binds[{bound}]",
                    runtime.mission.objectives[star][index].status, objective.kind_mask
                )
            })
            .collect();
        println!(
            "  star {star} group {} eligible {:?}  {}",
            spec.group_index,
            runtime.mission.current_objective[star],
            rows.join(" ")
        );
    }
}

/// **The one shipped loadout that can splash, doing it.**
///
/// Everything about the effect table is unit-tested against the module's own
/// `.data`, and the splash sweep is tested against a runtime built by hand. This
/// is the join: a chassis out of the archive, its authored weapons, the effect
/// index those weapons select, and damage arriving at a Mech that never fired a
/// shot.
///
/// **Exactly one chassis in the whole spawnable roster reaches it.** A scan of
/// all 62 chassis/configuration pairs the archive's own spawns put together
/// finds two mounted weapons selecting a splashing effect, and both are on the
/// **Naga** — `ArrowIV`, effect 35. Every other Mech in the game carries
/// weapons whose impacts are inert, which is why the determinism soak's
/// fingerprint does not move for this work and why that is the correct answer
/// rather than a null result.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_one_chassis_that_carries_a_splashing_weapon_splashes() {
    use mercs_sim::effects::SPLASH_INDICES;

    let bytes = archive();

    // Every pair the archive's own spawns author, and which of them can splash.
    let roster = assembly::spawnable_mechs(&bytes);
    let mut carriers: Vec<String> = Vec::new();
    for entry in &roster {
        let Some(mech) =
            assembly::mech_from_pair(&bytes, &entry.chassis, &entry.configuration, &catalog, 1.0)
        else {
            continue;
        };
        if mech.spec.weapons.iter().any(|mount| {
            let effect = mount.class.impact_effect;
            effect >= 0 && SPLASH_INDICES.contains(&(effect as usize))
        }) {
            carriers.push(entry.configuration.clone());
        }
    }
    println!(
        "{} spawnable pairs, {} of them carry a splashing weapon: {carriers:?}",
        roster.len(),
        carriers.len()
    );
    assert_eq!(
        carriers.len(),
        1,
        "the roster's splashing carriers moved: {carriers:?}"
    );

    // Build that chassis and fire it at nothing in particular. The blast lands
    // wherever the shot dies, and what matters is that damage reaches a Mech
    // through the effect pool rather than through the impact dispatcher.
    let configuration = &carriers[0];
    let entry = roster
        .iter()
        .find(|entry| entry.configuration == *configuration)
        .expect("the carrier is in the roster");
    let mech =
        assembly::mech_from_pair(&bytes, &entry.chassis, &entry.configuration, &catalog, 1.0)
            .expect("the carrier builds");

    let splashing: Vec<i32> = mech
        .spec
        .weapons
        .iter()
        .map(|mount| mount.class.impact_effect)
        .filter(|effect| *effect >= 0 && SPLASH_INDICES.contains(&(*effect as usize)))
        .collect();
    println!(
        "{} ({}) carries {} weapons, {} selecting effect {:?}",
        entry.display_name,
        entry.configuration,
        mech.spec.weapons.len(),
        splashing.len(),
        splashing
    );

    let mut runtime = MissionRuntime::new(
        mech,
        mercs_sim::movement::ClassicGravity::default(),
        mercs_sim::projectiles::ProjectilePool::new(),
        mercs_sim::mission::MissionState::new(
            mercs_sim::mission::MissionSpec { stars: Vec::new() },
            0,
        ),
        Vec::new(),
        mercs_sim::world::World::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        stand_ins(),
    );

    // **The pool is bound from the archive's own effect library**, not from a
    // fixture. `mw2_sht1` is the one library any shipped scene includes, and the
    // spawn below can only land because that library binds a slot to the effect
    // this chassis's weapon selects -- so the test now covers the authoring as
    // well as the sweep. A fixture pool would have hidden a library that bound
    // nothing to index 35.
    let resources = assembly::bwd_resources(&bytes);
    let library =
        mercs_assets::effects::effect_library(&assembly::closure_of(&resources, "mw2_sht1"));
    let effect = splashing[0];
    assert!(
        library.slots_for(effect as usize) > 0,
        "the archive's effect library binds no appearance to effect {effect},          so the original could never draw or spawn it"
    );
    println!(
        "the library binds {} slots to effect {effect}, and none to {:?}",
        library.slots_for(effect as usize),
        library.unbound_indices()
    );
    runtime.effects = library.pool();
    // Past the start-up, or the dispatcher refuses the blast whole
    // (`[0x100AD36C]`); this measures the splash, not the mission's start.
    runtime.open_damage_gate();

    // Put the blast on the Mech directly, which is what a shot that lands short
    // does and what all four of the captured splash events were.
    let before: Vec<f32> = runtime.pilots[0]
        .mech
        .sections
        .iter()
        .map(|section| section.front_armor)
        .collect();
    let position = runtime.pilots[0].mech.position;
    assert!(
        matches!(
            runtime.effects.spawn(effect, position, Some(u32::MAX)),
            mercs_sim::effects::SpawnOutcome::Created(_)
        ),
        "the blast must really be in the pool for the shares below to mean anything"
    );

    // **Short, because armour saturates and the ratio stops tracking damage.**
    // Run to the effect's full 181-tick life and the head and centre torso are
    // stripped to nothing, so the loss each section reports is what it *had*
    // rather than what it took -- which reads as a head share of 0.6 and a torso
    // share of 2.5. Forty ticks of a rate of 1/8 delivers 2.5 to a limb and half
    // that to the head, which every section on this chassis can absorb.
    let mut hits = 0u64;
    for _ in 0..40 {
        hits += runtime.step(&MechInput::default()).splash_hits;
    }
    let lost: Vec<f32> = runtime.pilots[0]
        .mech
        .sections
        .iter()
        .zip(&before)
        .map(|(section, was)| was - section.front_armor)
        .collect();
    println!("effect {effect} splashed on {hits} actor-ticks; armour lost {lost:?}");

    assert!(hits > 0, "the archive's own blast reached nobody");
    assert!(
        runtime.pilots[0]
            .mech
            .sections
            .iter()
            .all(|section| section.front_armor > 0.0),
        "a section ran out of armour, so the shares below are measuring what it          had rather than what it took"
    );
    // **The whole distribution, not just the head.** Expressed as multiples of
    // one limb's share, the static path predicts a specific shape and not merely
    // a total: location code 2 always lands on the left torso and code 4 always
    // on the right, while code 3 is drawn across all three. So the two side
    // torsos take `1 + 1/3` and the centre takes `1/3`.
    //
    // The captured events behind `docs/behavior/damage-resolution.md` measured
    // `0.500, 1.311, 0.328, 1.361, 1.000` on the original. That capture was
    // taken before the static path was read, so this is a three-way agreement:
    // a prediction from the listing, a measurement of the original, and this
    // reproduction.
    let limbs: f32 = lost[4..8].iter().sum::<f32>() / 4.0;
    assert!(limbs > 0.0, "nothing was damaged: {lost:?}");
    let shares: Vec<f32> = lost.iter().map(|amount| amount / limbs).collect();
    println!("  shares of one limb: {shares:?}");

    // The draw is random, so the three torso figures carry sampling noise over
    // forty ticks. The head and the limbs do not and are held tight.
    for (index, (expected, tolerance)) in [
        (0.5, 0.001),     // head
        (4.0 / 3.0, 0.2), // left torso
        (1.0 / 3.0, 0.2), // centre torso
        (4.0 / 3.0, 0.2), // right torso
        (1.0, 0.001),
        (1.0, 0.001),
        (1.0, 0.001),
        (1.0, 0.001),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            (shares[index] - expected).abs() < tolerance,
            "location {} took {} of a limb's share, not {expected}: {shares:?}",
            index + 1,
            shares[index]
        );
    }
    // And the torso sum is exact whatever the draw did, which is the property
    // the capture called out as the one that makes this a mechanism.
    let torso: f32 = shares[1..4].iter().sum();
    assert!(
        (torso - 3.0).abs() < 1e-3,
        "the three torso sections took {torso}, not three"
    );
}
