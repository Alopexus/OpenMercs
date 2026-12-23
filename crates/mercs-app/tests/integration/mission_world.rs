//! Assembles each mission's own world out of its own closure.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration mission_world:: -- --ignored --nocapture
//! ```
//!
//! **What is asserted is Stage 4's gate applied to a mission closure**: a world
//! assembles, and every placed geometry identifier in it resolves. The offline
//! viewer has asserted that since Stage 4 against the largest resource in the
//! archive; this asserts it against the closures the client actually loads, which
//! is a different set and the one that matters now.
//!
//! **What is reported and not asserted is the ground**, and the distinction is the
//! point of this file. The first version of it asserted that a majority of a
//! mission's spawns stand over assembled ground, on the reasoning that a world in
//! the wrong frame could not manage that. Two missions fail it and the frame is not
//! why:
//!
//! - `bet3scn1` puts all five spawns over ground at a mean of **600 units**, six
//!   metres, which is as clean a fit as this measurement can produce;
//! - `dou1scn1` and `dom1scn1` put **one of five and one of eight** over ground,
//!   under every candidate frame equally.
//!
//! The reason is that a map is a set of placed models and not a lattice —
//! `mercs_formats::bwd` says so directly, "no BWD chunk family carries a lattice, an
//! elevation array, or a cell record". `gra3are1` is *two* placements spanning 166
//! kilometres; `dou1are1` is 145 placements with nothing under its spawns at all.
//! **What holds a Mech up is not answered here**, and an assertion that pretended
//! otherwise would fail for a reason it did not name. See Stage 8 in the Phase 4
//! execution plan.

use crate::common::archive;
use mercs_app::geometry;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

/// Scenes that place a lance and engage, from the archive sweep in the client
/// handover, plus the slice mission the M4 gate is measured on.
const SCENES: [&str; 6] = [
    "bet3scn1", "dou1scn1", "gra3scn1", "bet5scn1", "dom1scn1", "lut4scn1",
];

/// How far above an actor's own height to start the downward ray.
///
/// A Mech is about 1,150 units tall, so this clears one standing on anything the
/// archive places without reaching over a hill it is standing behind.
const RAY_START_ABOVE: f32 = 20_000.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// **The archive authors a pilot for some actors and not others**, and the
/// assembled report carries both cases.
///
/// The owner asked on 2026-09-12 whether lance mates show their pilot's name
/// rather than their Mech's. They show both: an actor has two authored names
/// and the readout draws each on its own line — `0x10065B20` pushes the
/// actor's `+0x126` through its text call and `0x10065DCD` pushes `+0x110`
/// through the same one afterwards. This project drew only the second.
///
/// What this pins is the half a unit test cannot: that the second string is
/// **really there in the shipped data**, on real scenes, and that it is a
/// person's name rather than another copy of the unit's. The specification's
/// own figure is that 239 of 469 records leave it empty, so both outcomes are
/// expected and finding only one of them would mean the field is not being
/// read.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_shipped_actors_author_pilots_beside_their_unit_names() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);

    let mut named = 0usize;
    let mut anonymous = 0usize;
    let mut samples: Vec<(String, String)> = Vec::new();

    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        assert!(!closure.is_empty(), "{scene} resolved to nothing");
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((_, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            continue;
        };
        assert_eq!(
            report.actor_pilots.len(),
            report.actor_labels.len(),
            "{scene}: the pilot and unit tables are not parallel"
        );
        for (unit, pilot) in report.actor_labels.iter().zip(&report.actor_pilots) {
            if pilot.trim().is_empty() {
                anonymous += 1;
            } else {
                named += 1;
                if samples.len() < 8 {
                    samples.push((unit.clone(), pilot.clone()));
                }
            }
        }
    }

    println!("actors with a pilot authored: {named}, without: {anonymous}");
    for (unit, pilot) in &samples {
        println!("    {unit:<20} flown by {pilot}");
    }
    assert!(
        named > 0,
        "no shipped actor authored a pilot, so `+0x4C` is not being read"
    );
    assert!(
        anonymous > 0,
        "every shipped actor authored a pilot, which contradicts the corpus \
         figure of 239 empty in 469 — the field being read is probably not `+0x4C`"
    );
    // A pilot is a person and a unit is a machine, so the two strings should
    // not simply be the same field read twice.
    assert!(
        samples.iter().any(|(unit, pilot)| unit != pilot),
        "every pilot equals its unit name, so one of the two is being read twice"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_assembles_a_world_with_no_holes_in_it() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        assert!(!closure.is_empty(), "{scene} resolved to nothing");
        let world = world::assemble(&bytes, &closure);

        println!("--- {scene}");
        for resource in &world.resources {
            println!(
                "    {:<12} {:>4} placed  {:>4} instances  {:>6} triangles  {}",
                resource.name,
                resource.placed,
                resource.instances,
                resource.triangles,
                if resource.backdrop { "backdrop" } else { "" }
            );
        }
        println!(
            "    {} solid triangles, {} backdrop",
            world.triangles.len(),
            world.backdrop.len()
        );

        assert!(
            !world.triangles.is_empty(),
            "{scene} assembled no solid world geometry at all"
        );
        // **Stage 4's gate, on a mission closure.** A placed identifier that
        // resolves to nothing is a hole in the world.
        assert_eq!(
            world.unresolved_geometry(),
            0,
            "{scene} has placed geometry that resolved to nothing"
        );
        // **The backdrop has to be found, and separately.** It is the one piece of
        // a world nothing should stand on or collide with, and it is separated by
        // measured extent rather than by name — so a scene that produced no
        // backdrop at all would mean that test had stopped working.
        assert!(
            world.resources.iter().any(|r| r.backdrop),
            "{scene} assembled no backdrop, so the extent test found nothing"
        );
        assert!(
            world.resources.iter().any(|r| !r.backdrop),
            "{scene} is all backdrop, so the extent test caught the world too"
        );
    }
}

/// **A static object stands in the body its record names, and takes its size.**
///
/// Two separate claims and the test would be worth much less without both. That
/// each contact gets an extent is a claim about the join; that the contact's
/// position lands *inside* the sphere it was measured from is a claim about the
/// **frame** — a static placed through the scene basis and drawn through it would
/// agree by construction, but one placed through a different transform from the
/// one the triangles took would sit a whole map away from its own building and
/// still be given its radius.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_static_object_takes_the_extent_of_the_body_it_stands_in() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    let mut scenes_with_statics = 0;
    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("{scene} should assemble into a runnable mission");
        };
        let measured = geometry::measure_statics(&world, &mut runtime, &report);
        println!(
            "{scene:<10} {:>3} statics, {measured:>3} measured",
            report.statics.len()
        );
        if report.statics.is_empty() {
            continue;
        }
        scenes_with_statics += 1;

        // **Every static that stands on geometry the world assembled gets one.**
        // The two that can fall short are a placement with no geometry identifier
        // and one whose identifier resolves to nothing, and the second is a hole
        // in the archive rather than in the join: `gra1are1` has exactly one.
        assert!(
            measured + world.unresolved_geometry() >= report.statics.len(),
            "{scene} left {} of {} statics unmeasured against {} unresolved geometry              identifiers, so the shortfall is in the join rather than in the archive",
            report.statics.len() - measured,
            report.statics.len(),
            world.unresolved_geometry()
        );

        for placed in &report.statics {
            let Some(contact) = runtime.world.statics.get(i32::from(placed.handle.slot())) else {
                panic!("{scene}: {} has a handle naming no contact", placed.name);
            };
            let Some(body) = world
                .bodies
                .get(&(placed.resource.clone(), placed.placement_key))
            else {
                continue;
            };
            assert_eq!(
                contact.extent, body.radius as i32,
                "{scene}: {} took an extent that is not its body's sphere",
                placed.name
            );
            assert!(
                contact.extent > 0,
                "{scene}: {} has a body of no size, so it can never be identified                  any further away than a point",
                placed.name
            );
            // The frame check. The contact stands at the placement's origin and
            // the sphere is centred on the *box* of the same instance's vertices,
            // so the two are not the same point — but a building whose contact is
            // further from its own geometry than the geometry is wide is a
            // building the simulation and the renderer disagree about.
            //
            // **Not for an object a path task moves**, which starts on its path
            // and not on the ground: `dom1scn1`'s dropship opens a million units
            // off the map and takes twelve minutes to fly in.
            if world.path_tasks.iter().any(|task| {
                task.resource == placed.resource && task.subtree.contains(&placed.placement_key)
            }) {
                continue;
            }
            let height = world.ground_height_at(
                contact.position.x,
                contact.position.z,
                contact.position.y + RAY_START_ABOVE,
            );
            assert!(
                height.is_some(),
                "{scene}: {} stands over no assembled geometry at all, which is what                  a static placed in the wrong frame looks like",
                placed.name
            );
        }
    }
    assert!(
        scenes_with_statics > 0,
        "none of the measured scenes places a static object, so this test asserted nothing"
    );
}

/// **A placed actor takes the extent its own chassis authors.**
///
/// The parallel of the static assertion above, and it is worth as little without
/// its second half. That every placed actor's contact gets a nonzero extent is a
/// claim about the join — `world.actors[..].chassis_extent` had **no writer of a
/// real value** until 2026-09-12, and every chassis identified at a flat 200 m.
/// It was written before that, twice, and both writers wrote the literal `0.0`:
/// `mercs_assets::instantiate` and the client's campaign assembly. That the
/// figure it gets is that actor's **own** `collision_radius` is the claim that
/// catches a join off by one slot: a lance of four Mechs would take four
/// plausible extents under a shifted pairing and still pass a bare nonzero test.
///
/// The actor's extent is `MGEO` field 6 and not the model's bounding sphere — the
/// arm reads the movement object's `+0xE1C` — so this asserts against the spec and
/// not against anything `mercs-app` measured. See
/// `mercs_app::geometry::measure_actor_extents`.
///
/// This is objective-bearing rather than cosmetic: `TARGETS_DISCOVERED` and
/// `GROUP_DISCOVERY` read the flag this range gates.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_placed_actor_takes_the_extent_its_chassis_authors() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    let mut scenes_with_actors = 0;
    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("{scene} should assemble into a runnable mission");
        };

        // **The client's own path**, not a private helper: `measure_actors` is
        // what fills these, so a caller that stopped calling it would fail here.
        geometry::measure_actors(&bytes, &mut runtime, &report);

        // Every actor that has a contact at all: the player, then the AI's.
        // The class comes along so the loop below can assert what the builders
        // guarantee rather than assume it — see the class-1 note there.
        let mut expected: Vec<(usize, f32, i32)> = Vec::new();
        if let Some(index) = runtime.pilots[0].actor_index {
            let spec = &runtime.pilots[0].mech.spec;
            expected.push((index, spec.collision_radius, spec.actor_class));
        }
        for actor in &runtime.ai {
            let spec = &actor.mech.spec;
            expected.push((actor.actor_index, spec.collision_radius, spec.actor_class));
        }
        // **Reported, not asserted: the contacts with no Mech behind them.** A
        // scene registers actor contacts this project builds no Mech for, and
        // those keep the zero — a flat 200 m — because the extent is the
        // chassis's and no specification was built to read one off.
        //
        // **That is not a gap in the join or in the spawn path.** The builders
        // in `mercs_assets::mission_runtime` build every authored class, so a
        // residual is a spawn whose pair did not resolve or whose configuration
        // mounts no weapon.
        //
        // It is printed because the *identification range* those contacts keep
        // is wrong in the original's terms and by a lot more than a Mech's
        // spread: the archive authors them up to 12,000, which is 320 m against
        // the 200 m they get. See the stand-in on
        // `mercs_app::geometry::measure_actor_extents`.
        println!(
            "{scene:<10} {:>3} contacts, {:>3} spawns, {:>3} with a chassis spec",
            runtime.world.actors.len(),
            report.actor_chassis.len(),
            expected.len()
        );
        if expected.is_empty() {
            continue;
        }
        scenes_with_actors += 1;
        // Contacts actually reached, which is not the same as specifications in
        // hand: a spawn that registered no target is skipped below.
        let mut measured = 0;

        for (actor_index, radius, actor_class) in expected {
            let chassis = report
                .actor_chassis
                .get(actor_index)
                .map_or("?", String::as_str);
            let Some(Some(handle)) = runtime.actor_handles.get(actor_index).copied() else {
                // A spawn that registered no target has no contact to measure,
                // which is a property of the mission rather than of the join.
                continue;
            };
            let Some(contact) = runtime.world.actors.get(i32::from(handle.slot())) else {
                panic!("{scene}: {chassis} has a handle naming no contact");
            };
            assert_eq!(
                contact.chassis_extent, radius,
                "{scene}: {chassis} took an extent that is not its own chassis's \
                 collision radius"
            );
            measured += 1;
            // **Everything with a specification is a class the archive
            // authors**, which since classes 2, 5 and 8 were built is every
            // class but 6 and 7. The claim is that a builder's filter has not
            // moved without this noticing.
            assert!(
                matches!(actor_class, 1..=5 | 8),
                "{scene}: {chassis} of class {actor_class} reached a chassis \
                 specification, so the class filter in \
                 `mercs_assets::mission_runtime` has moved"
            );
            // **A built actor has a width**, and one identifying at the bare
            // 20,000 is exactly the fault this closed.
            assert!(
                contact.chassis_extent > 0.0,
                "{scene}: {chassis} is an actor identifying at the bare 20,000, so its \
                 extent never reached the contact"
            );
            // The consequence, stated where it can fail: the range is strictly
            // longer than the flat one every chassis shared before this. It can
            // be strict because the width above is asserted rather than exempted.
            let range =
                mercs_sim::sensors::classic_actor_identification_range(contact.chassis_extent);
            assert!(
                range > mercs_sim::sensors::IDENTIFICATION_RANGE_BASE,
                "{scene}: {chassis} identifies no further than a chassis of no width"
            );
        }

        assert!(
            measured > 0,
            "{scene} has chassis specifications and not one of them reached a contact, \
             so `measure_actors` is no longer filling the field the identification \
             range is built from"
        );
    }
    assert!(
        scenes_with_actors > 0,
        "none of the measured scenes places an actor with a chassis spec, so this test \
         asserted nothing"
    );
}

/// **The coverage table, re-measured against the rule rather than against the
/// drawn geometry — and the old column kept beside the new one.**
///
/// The first version of this test measured "how many spawns have any drawn
/// triangle under them" and reported one of eight on two maps, which read as a
/// world that was mostly holes. It was measuring the wrong thing. The support
/// query keeps candidates from node kinds `0` and `5` only, and 14,980 of the
/// archive's 18,903 placements are neither — so a world *is* mostly scenery an
/// actor walks through the base of, standing on the flat plane at `Y = 0`, and
/// that plane is not a hole. It is the ground, and it is the same surface the
/// renderer draws.
///
/// Both columns are printed because the numbers this project published before
/// the rule landed were the left one, and a figure that is replaced without its
/// predecessor beside it is a figure nobody can check.
///
/// **Still no assertion on the coverage**, and now for a stronger reason than
/// before: a spawn standing on the ground plane is not a defect to be thresholded
/// away. What *is* asserted is the property that would catch a broken join — that
/// wherever the support query answers with something other than the plane, there
/// is drawn geometry under the spawn to justify it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_each_mission_puts_under_its_spawns() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    println!(
        "{:<10} {:>9} {:>9} {:>14} {:>14}  mean height",
        "scene", "boxes", "polygons", "drawn under", "support under"
    );
    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((runtime, _report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("{scene} should assemble into a runnable mission");
        };

        let mut spawns = vec![runtime.pilots[0].mech.position];
        spawns.extend(runtime.ai.iter().map(|actor| actor.mech.position));

        // The old column: any drawn triangle under the spawn at all.
        let drawn = spawns
            .iter()
            .filter(|p| {
                world
                    .ground_height_at(p.x, p.z, p.y + RAY_START_ABOVE)
                    .is_some()
            })
            .count();
        // The new column: what the recovered query actually answers with.
        let heights: Vec<f32> = spawns
            .iter()
            .map(|p| world.support.height_at(p.x, p.z, p.y))
            .collect();
        let supported = heights.iter().filter(|h| **h != 0.0).count();
        let mean = if supported == 0 {
            0.0
        } else {
            heights.iter().filter(|h| **h != 0.0).sum::<f32>() / supported as f32
        };
        println!(
            "{scene:<10} {:>9} {:>9} {:>8} of {:<3} {:>8} of {:<3}  {mean:>10.0}",
            world.support.boxes().len(),
            world.support.polygons().len(),
            drawn,
            spawns.len(),
            supported,
            spawns.len()
        );

        // **A spawn the query lifts must have something drawn under it.** The
        // support surface is built from the same instances the renderer draws, so
        // a height with no geometry beneath it would mean the two came apart —
        // which is precisely the failure a frame error produces and precisely
        // what a coverage count cannot see.
        for (spawn, height) in spawns.iter().zip(&heights) {
            if *height == 0.0 {
                continue;
            }
            assert!(
                world
                    .ground_height_at(spawn.x, spawn.z, spawn.y + RAY_START_ABOVE)
                    .is_some(),
                "{scene}: the support query put a spawn on {height} with no drawn \
                 geometry under it, so the walked ground and the drawn ground have \
                 come apart"
            );
        }
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn how_much_of_each_mission_has_ground_under_it() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    println!("{:<10} {:>12}  {:>18}", "scene", "over ground", "mean drop");
    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((runtime, _report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("{scene} should assemble into a runnable mission");
        };

        let mut spawns = vec![runtime.pilots[0].mech.position];
        spawns.extend(runtime.ai.iter().map(|actor| actor.mech.position));

        let drops: Vec<f32> = spawns
            .iter()
            .filter_map(|p| {
                world
                    .ground_height_at(p.x, p.z, p.y + RAY_START_ABOVE)
                    .map(|height| p.y - height)
            })
            .collect();
        let mean = if drops.is_empty() {
            f32::NAN
        } else {
            drops.iter().map(|d| d.abs()).sum::<f32>() / drops.len() as f32
        };
        println!(
            "{scene:<10} {:>6} of {:<4} {:>18.0}",
            drops.len(),
            spawns.len(),
            mean
        );
    }

    // **No assertion, deliberately.** See the module note: what holds a Mech up is
    // Stage 8's open item, and a threshold here would be a number invented to make
    // a measurement look like a rule.
}

/// **A parked fighter stands on its path, not on its block.** `tra2scn1`'s
/// three `Fighter` statics each author a placement at the same spot and a type 5
/// task, `"2;oneshot,rotate,aero<n>"`, over a path whose points do not move. The
/// original sets the fighter's local position to the path's point; unmoved, all
/// three stood on one spot 180,000 units from the airfield the mission sends the
/// player to. See `mercs_formats::path_task` and
/// `mercs_assets::scene::resolve_closure`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_parked_fighter_stands_where_its_path_task_leaves_it() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "tra2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let Some((runtime, report)) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
    else {
        panic!("tra2scn1 should assemble into a runnable mission");
    };
    // The paths author x 41800 and z 190700, 185000 and 180000; this project's
    // basis negates z.
    let mut fighters: Vec<(f32, f32)> = report
        .statics
        .iter()
        .filter(|placed| placed.name == "Fighter")
        .map(|placed| {
            let contact = runtime
                .world
                .statics
                .get(i32::from(placed.handle.slot()))
                .expect("a fighter's contact");
            (contact.position.x, contact.position.z)
        })
        .collect();
    fighters.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(
        fighters,
        vec![
            (41800.0, -190700.0),
            (41800.0, -185000.0),
            (41800.0, -180000.0)
        ],
        "the fighters do not stand on their paths' points"
    );
}

/// **A hover truck drives its path, and its contact and collider go with it.**
/// `tra3scn1`'s six `Hover Truck` statics each author a type 5 task,
/// `"<n>;oneshot,rotate,truck<n>"`, on a two-point path 429,500 units long
/// over 72,800 ticks. Before the task runtime they stood where their blocks
/// put them for the whole mission. See `mercs_sim::path_motion`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_hover_truck_drives_its_path_carrying_its_contact_and_collider() {
    const TICKS: i32 = 1_810;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "tra3scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let Some((mut runtime, report)) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
    else {
        panic!("tra3scn1 should assemble into a runnable mission");
    };
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    assert_eq!(runtime.path_tasks.len(), 6, "six trucks, six tasks");

    let trucks: Vec<_> = report
        .statics
        .iter()
        .filter(|placed| placed.name == "Hover Truck")
        .map(|placed| placed.handle)
        .collect();
    assert_eq!(trucks.len(), 6);
    let at = |runtime: &mercs_sim::mission_runtime::MissionRuntime, handle| {
        runtime
            .world
            .statics
            .get(i32::from(mercs_sim::ai::TargetHandle::slot(handle)))
            .expect("a truck's contact")
            .position
    };
    let colliders: Vec<usize> = trucks
        .iter()
        .map(|handle| {
            runtime
                .scenery_statics
                .iter()
                .position(|link| link.is_some_and(|link| link.handle == *handle))
                .expect("a truck's collider")
        })
        .collect();
    let before: Vec<_> = trucks.iter().map(|h| at(&runtime, *h)).collect();
    let spheres_before: Vec<_> = colliders
        .iter()
        .map(|i| runtime.scenery[*i].sphere_centre)
        .collect();

    for _ in 0..TICKS {
        runtime.step(&mercs_sim::mech::MechInput::default());
    }

    // 429,500 units over 72,800 ticks, trailing its target by the filter's
    // 54.3 ticks.
    let speed = 429_500.0 / 72_800.0;
    let expected = speed * (TICKS as f32 - 1.0 - 54.3);
    for (index, handle) in trucks.iter().enumerate() {
        let after = at(&runtime, *handle);
        let moved = |a: Vector3, b: Vector3| {
            ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
        };
        let travelled = moved(after, before[index]);
        assert!(
            (travelled - expected).abs() < 0.02 * expected,
            "truck {index} travelled {travelled}, expected about {expected}"
        );
        let sphere = runtime.scenery[colliders[index]].sphere_centre;
        let carried = Vector3 {
            x: sphere.x - spheres_before[index].x,
            y: sphere.y - spheres_before[index].y,
            z: sphere.z - spheres_before[index].z,
        };
        let contact = Vector3 {
            x: after.x - before[index].x,
            y: after.y - before[index].y,
            z: after.z - before[index].z,
        };
        // A rotating truck swings its box's midpoint about its origin, so
        // the two agree to the truck's own size and not exactly.
        assert!(
            moved(carried, contact) < 2_000.0,
            "truck {index}'s collider moved {carried:?} while its contact moved {contact:?}"
        );
    }
}

/// **A path's points are where the object goes, whatever block it was placed
/// in.** `wol1scn1`'s two Jaguar DropShips are path tasks in resources the
/// scene places in blocks at their paths' first points, 3 km up. The paths are
/// world positions, and they end on the landing zones where the mission spawns
/// each DropShip's Elementals (groups 5 and 6). Composed with the block as
/// well, they came down twice as far out and stopped 3 km up, past the draw
/// distance, so the mission's "Destroy all Clan DropShips" had nothing within
/// reach. Found while looking into the owner's `wol1scn1` flight of
/// 2026-09-24. See `WorldPathTask::space`'s builder.
///
/// The census behind it: every mover in the archive is unparented, and every
/// one whose block is not at the origin stands at its path's first point in
/// eight scenes of eleven, so this is a rule of the paths and not of one
/// mission.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn wol1s_dropships_come_down_over_their_landing_zones() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "wol1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let Some((mut runtime, report)) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
    else {
        panic!("wol1scn1 should assemble into a runnable mission");
    };
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
    runtime.step(&mercs_sim::mech::MechInput::default());

    let mut dropships: Vec<Vector3> = report
        .statics
        .iter()
        .filter(|placed| placed.name == "Jaguar Drop-Ship")
        .map(|placed| {
            runtime
                .world
                .statics
                .get(i32::from(placed.handle.slot()))
                .expect("a DropShip's contact")
                .position
        })
        .collect();
    dropships.sort_by(|a, b| b.x.total_cmp(&a.x));
    // Where groups 5 and 6 spawn their Elementals: the landing zones.
    let zones = [(79_000.0, -19_300.0), (32_900.0, -100_600.0)];
    assert_eq!(dropships.len(), zones.len());
    for (ship, (x, z)) in dropships.iter().zip(zones) {
        assert!(
            (ship.x - x).abs() < 1.0 && (ship.z - z).abs() < 1.0,
            "a DropShip starts over ({}, {}), not over its landing zone ({x}, {z})",
            ship.x,
            ship.z
        );
        assert!(
            ship.y > 150_000.0 && ship.y <= 300_000.0,
            "and it starts descending from its path's first height, not {}",
            ship.y
        );
    }
}

/// **Every mission scene's world, walked once** (the tests' audit, C70): three
/// censuses that each assembled all 108 worlds now share one assembly per scene,
/// and each keeps its own assertions as a named block. A failing assertion's
/// message begins with the name of the test it came from.
///
/// `no_object_the_loader_hides_is_drawn`: **nothing the loader hides at load is
/// drawn.** The load-time scan takes every category `0x70` object out of the
/// world before the first frame (`world::HIDDEN_AT_LOAD`). Drawn, `browscr1` put
/// 21 small triangles 50 m up in the sky of every `sol` and `wol` scene, which
/// the owner saw in `wol1scn1` (2026-09-24). The control is that such placements
/// exist: without it, a scene list that stopped resolving them would pass by
/// drawing nothing at all.
///
/// `every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one`:
/// **every path task a mission loads reaches the world, and none turns its
/// resource into a backdrop.** 78 of the archive's 87 type 5 tasks sit in
/// resources a mission scene loads (`corpus_path_tasks` has the rest). An object
/// starts on its path, and a path can start far off the map (`dom1scn1`'s
/// dropship a million units out) which, measured with the rest of its resource,
/// once made the resource a skydome.
///
/// `only_the_sky_is_a_backdrop_in_every_mission_scene`: **only the sky is
/// re-centred on the camera.** The original moves one object under the camera
/// each frame, the backdrop `[0x100B0080]` (`0x10055758`;
/// `docs/formats/poly.md`, *The backdrop is re-centred on the camera*). A
/// mission area that also carries landscape reaching far out is still ground,
/// and its buildings stand where they were placed.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_world_walk() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    // no_object_the_loader_hides_is_drawn
    let mut hidden = std::collections::BTreeSet::new();
    // every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one
    let mut tasks = 0usize;
    let mut distinct = std::collections::BTreeSet::new();
    let mut undrawn = std::collections::BTreeSet::new();
    // only_the_sky_is_a_backdrop_in_every_mission_scene
    let mut backdrops = std::collections::BTreeMap::<String, Vec<String>>::new();
    let mut scenes = 0;
    for scene in assembly::mission_scenes(&resources) {
        scenes += 1;
        let closure = assembly::closure_of(&resources, &scene);
        let world = world::assemble(&bytes, &closure);
        // no_object_the_loader_hides_is_drawn: found in the records, since a
        // placement that draws nothing is in none of the world's maps.
        for (name, data) in closure.iter() {
            let Ok(file) = mercs_formats::bwd::parse(data) else {
                continue;
            };
            let Ok(chunks) = mercs_formats::bwd_scene::scene_chunks(data, &file) else {
                continue;
            };
            for chunk in chunks {
                if chunk.bytes.get(..4) != Some(b"OBJ\0".as_slice()) {
                    continue;
                }
                let Ok(record) = mercs_formats::bwd_scene::read_placement(chunk) else {
                    continue;
                };
                if record.flags & 0xF0 != u32::from(world::HIDDEN_AT_LOAD) {
                    continue;
                }
                let pair = (name.to_ascii_uppercase(), record.authored_instance_key);
                assert!(
                    !world.placement_faces.contains_key(&pair),
                    "no_object_the_loader_hides_is_drawn: {scene}: {pair:?} is hidden at load and drew {:?}",
                    world.placement_faces.get(&pair)
                );
                hidden.insert(pair);
            }
        }
        // every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one
        tasks += world.path_tasks.len();
        distinct.extend(world.path_tasks.iter().map(|t| (t.resource.clone(), t.key)));
        for task in &world.path_tasks {
            assert!(
                world
                    .resources
                    .iter()
                    .any(|r| r.name.eq_ignore_ascii_case(&task.resource) && !r.backdrop),
                "every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one: {scene}: {}'s task sits in a backdrop",
                task.resource
            );
            let drawn = world
                .placement_faces
                .contains_key(&(task.resource.clone(), task.key));
            // A card whose image identifier nothing binds, which the
            // original submits nothing for (N02, `world_repairs`).
            let omitted = world
                .omitted_images
                .iter()
                .any(|o| o.resource == task.resource && o.key == task.key);
            assert!(
                drawn || omitted,
                "every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one: {scene}: {} {} moves nothing drawn",
                task.resource,
                task.key
            );
            if !drawn {
                undrawn.insert((task.resource.clone(), task.key));
            }
        }
        // only_the_sky_is_a_backdrop_in_every_mission_scene
        let named: Vec<&str> = world
            .resources
            .iter()
            .filter(|r| r.backdrop)
            .map(|r| r.name.as_str())
            .collect();
        // The original binds one and refuses a second; no scene offers two.
        assert!(
            named.len() <= 1,
            "only_the_sky_is_a_backdrop_in_every_mission_scene: {scene}: {named:?}"
        );
        for name in named {
            backdrops
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(scene.clone());
        }
        if scene.eq_ignore_ascii_case("sig2scn1") {
            let area = world
                .resources
                .iter()
                .find(|r| r.name.eq_ignore_ascii_case("sig2are1"))
                .expect("sig2scn1 loads sig2are1");
            assert!(
                !area.backdrop,
                "only_the_sky_is_a_backdrop_in_every_mission_scene: sig2are1's compound is ground"
            );
            assert!(
                world.triangles.len() > 5_000,
                "only_the_sky_is_a_backdrop_in_every_mission_scene: its walls and buildings stand in the world: {}",
                world.triangles.len()
            );
        }
    }
    // no_object_the_loader_hides_is_drawn
    let scripted = hidden
        .iter()
        .filter(|(resource, _)| resource.ends_with("SCRI"))
        .count();
    assert!(
        scripted >= 9,
        "no_object_the_loader_hides_is_drawn: the nine sol and wol script anchors should be found, not {scripted}: {hidden:?}"
    );
    // every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one:
    // `lut2are2`, `lut2are3` and `mcc4are4` are each loaded by two scenes.
    assert_eq!(
        (distinct.len(), tasks),
        (78, 87),
        "every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one"
    );
    // **One task moves only what the original draws nothing of**:
    // `lut2are2`'s smoke card `SMO1_3`, as on `sig2scn1`'s towers.
    assert_eq!(
        undrawn,
        std::collections::BTreeSet::from([("LUT2ARE2".to_owned(), 13)]),
        "every_mission_path_task_reaches_the_world_and_no_backdrop_carries_one"
    );
    // only_the_sky_is_a_backdrop_in_every_mission_scene
    for (name, scenes) in &backdrops {
        println!(
            "backdrop {name}: {} scenes, e.g. {:?}",
            scenes.len(),
            &scenes[..scenes.len().min(4)]
        );
    }
    let counts: Vec<(&str, usize)> = backdrops
        .iter()
        .map(|(n, s)| (n.as_str(), s.len()))
        .collect();
    assert_eq!(
        counts,
        [("skydom1", 2), ("skydome", 60), ("skydomf", 5)],
        "only_the_sky_is_a_backdrop_in_every_mission_scene"
    );
    assert_eq!(
        scenes, 108,
        "only_the_sky_is_a_backdrop_in_every_mission_scene"
    );
}

/// **A moving dropship holds a Mech up.** `dou1scn1`'s dropship is a path
/// task, and its hull is a box collider of a supporting kind; the support index
/// is built once and leaves it out, so the runtime hands the surface its box
/// again every tick. A Mech put on the hull stands on the hull's top while the
/// hull is under it, wherever the task has carried it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_moving_dropship_holds_a_mech_up() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "dou1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let Some((mut runtime, report)) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
    else {
        panic!("dou1scn1 should assemble into a runnable mission");
    };
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
    let hull = runtime
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|collider| collider.scenery))
        .find(|index| runtime.scenery[*index].contributes_support)
        .expect("a supporting collider the task moves");

    runtime.step(&mercs_sim::mech::MechInput::default());
    let deck = runtime.scenery[hull];
    runtime.pilots[0].mech.position = Vector3 {
        x: (deck.min.x + deck.max.x) * 0.5,
        y: deck.max.y,
        z: (deck.min.z + deck.max.z) * 0.5,
    };
    runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;

    let (mut checked, mut tops) = (0, Vec::new());
    for _ in 0..600 {
        runtime.step(&mercs_sim::mech::MechInput::default());
        let target = runtime.scenery[hull];
        let (x, z) = (
            runtime.pilots[0].mech.position.x,
            runtime.pilots[0].mech.position.z,
        );
        if x < target.min.x || x > target.max.x || z < target.min.z || z > target.max.z {
            break;
        }
        checked += 1;
        tops.push(target.max.y);
        // **Supported**, which is the difference the surface makes: without it
        // the collider alone stops the Mech sinking into the hull, and it hangs
        // there unsupported with its drive gated off.
        assert!(
            runtime.pilots[0].mech.supported,
            "unsupported on the deck at tick {checked}"
        );
        assert!(
            (runtime.pilots[0].mech.position.y - target.max.y).abs()
                <= mercs_sim::movement::GROUND_FOLLOW_BAND,
            "the Mech at {} left the deck at {}",
            runtime.pilots[0].mech.position.y,
            target.max.y
        );
    }
    assert!(
        checked > 100,
        "the Mech was on the deck for {checked} ticks"
    );
    let (low, high) = tops.iter().fold((f32::MAX, f32::MIN), |(lo, hi), top| {
        (lo.min(*top), hi.max(*top))
    });
    println!("the deck's top ran from {low} to {high} over {checked} ticks");
}

/// **The parked fighters are enemy targets, and on the radar.** Each
/// `Fighter` authors contact flag `0x0400`, eligible as a local-player
/// contact, inside an `AFFL` naming team identity 1 — the side `tra2scn1`'s
/// `STAR` gives its opposing group, so the static allegiance query
/// (`0x1002A7DC`) makes them enemies. The target keys walk actors and then
/// statics (`0x10066C17`, option word `0x8`), and the radar pass draws a
/// static whose flags carry `0x1400` (`0x10050041`). The hangar and the
/// power plant author no eligibility and are neither.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_parked_fighters_are_enemy_targets_on_the_radar() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "tra2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let Some((mut runtime, report)) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
    else {
        panic!("tra2scn1 should assemble into a runnable mission");
    };
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
    let handles = |name: &str| -> Vec<mercs_sim::ai::TargetHandle> {
        report
            .statics
            .iter()
            .filter(|placed| placed.name == name)
            .map(|placed| placed.handle)
            .collect()
    };
    let fighters = handles("Fighter");
    assert_eq!(fighters.len(), 3);
    for handle in &fighters {
        let object = runtime
            .world
            .statics
            .get(i32::from(handle.slot()))
            .expect("a fighter's contact");
        assert_eq!(
            object.allegiance,
            Some(mercs_sim::ai::ActorAllegiance::Opposing)
        );
    }

    // Stand the player by the airfield, as the mission's route brings him.
    runtime.pilots[0].mech.position = Vector3 {
        x: 30_000.0,
        y: 0.0,
        z: -185_000.0,
    };
    let mut cycled = Vec::new();
    for _ in 0..16 {
        if let Some(handle) = runtime.step_target(0, true) {
            cycled.push(handle);
        }
    }
    for handle in &fighters {
        assert!(
            cycled.contains(handle),
            "the target key never reaches {handle:?}"
        );
    }
    for building in handles("Hanger").iter().chain(&handles("Power Plant")) {
        assert!(
            !cycled.contains(building),
            "an ineligible building was targeted"
        );
    }
    let nearest = runtime.target_nearest_enemy(0).expect("a nearest enemy");
    assert!(
        fighters.contains(&nearest),
        "the nearest enemy is {nearest:?}"
    );

    let sources = mercs_app::hud::HudSources {
        scene: "",
        actor_names: &report.actor_labels,
        actor_pilots: &report.actor_pilots,
        player_chassis: "",
        statics: &report.statics,
        objectives_shown: false,
        objective_tables: &[],
        radar_mode: 1,
        radar_range: 200_000.0,
        pane_modes: [0; mercs_render::hud::PANE_COUNT],
        tracking: None,
        group_teams: &[],
    };
    let state = mercs_app::hud::state_from_runtime(&runtime, None, &sources);
    let enemy_statics = state
        .contacts
        .iter()
        .flatten()
        .filter(|contact| {
            contact.kind == mercs_render::hud::TargetKind::Static
                && contact.relation == mercs_render::hud::Relation::Enemy
        })
        .count();
    assert_eq!(enemy_statics, 3, "the radar draws the three fighters");
    assert_eq!(
        state.target.map(|target| target.relation),
        Some(mercs_render::hud::Relation::Enemy)
    );
}

/// **`lut4scn1`'s fighters fly on**, this project's departure, and stop where
/// they are authored to without it.
///
/// The three "Draconis Aerotech" end their one-shot paths 40,000 units up and
/// beyond the mission's `VIEW` far of 80,000 from the player, where the
/// original is read to cull them; this client draws farther, so with
/// `path_fly_on` set they carry on along their last segment instead of
/// hanging in the sky. See `mercs_sim::path_motion::PathMotion::fly_on`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn lut4s_fighters_fly_on_past_where_their_paths_end() {
    const TICKS: i32 = 3_000;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "lut4scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let far = closure
        .iter()
        .find_map(|(_, resource)| mercs_formats::bwd::parse_view(resource))
        .expect("lut4scn1 authors a VIEW")
        .far as f32;
    let mut travelled = Vec::new();
    for fly_on in [Some(far), None] {
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("lut4scn1 should assemble into a runnable mission");
        };
        world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
        runtime.path_fly_on = fly_on;
        let fighters: Vec<_> = report
            .statics
            .iter()
            .filter(|placed| placed.name == "Draconis Aerotech")
            .map(|placed| placed.handle)
            .collect();
        assert_eq!(fighters.len(), 3);
        let at = |runtime: &mercs_sim::mission_runtime::MissionRuntime, handle| {
            runtime
                .world
                .statics
                .get(i32::from(mercs_sim::ai::TargetHandle::slot(handle)))
                .expect("a fighter's contact")
                .position
        };
        // `aero2` ends at tick 1,639 and `aero1` at 2,003.
        for _ in 0..2_100 {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
        let ended: Vec<_> = fighters.iter().map(|h| at(&runtime, *h)).collect();
        for _ in 2_100..TICKS {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
        let moved: Vec<f32> = fighters
            .iter()
            .zip(&ended)
            .map(|(h, before)| {
                let after = at(&runtime, *h);
                ((after.x - before.x).powi(2)
                    + (after.y - before.y).powi(2)
                    + (after.z - before.z).powi(2))
                .sqrt()
            })
            .collect();
        println!(
            "fly on {fly_on:?}: moved {moved:?} over the last {} ticks",
            TICKS - 2_100
        );
        travelled.push(moved);
    }
    // Flying on, the two that had ended keep their speed, 220 and 470 units a
    // tick; `aero3` is still on its path either way.
    let flying = &travelled[0];
    assert!(
        flying.iter().filter(|&&d| d > 150_000.0).count() >= 2,
        "{flying:?}"
    );
    let classic = &travelled[1];
    assert_eq!(
        classic.iter().filter(|&&d| d == 0.0).count(),
        2,
        "without it the two that ended hold: {classic:?}"
    );
}
