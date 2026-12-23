//! **A co-op mission's assembly** (ADR 0222 §7): single player's mission
//! from the commander's launch, the lance spawned as single player spawns it,
//! and then each lance place a person flies handed from its AI actor to a
//! pilot of its own, in the player's group at that place's formation slot,
//! flying the launch's configuration. Nothing single player calls is edited:
//! [`assemble_coop`] mirrors [`assembly::assemble_on`] with one call more
//! between the scene's start and the controllers.

use mercs_assets::mission_runtime as built;
use mercs_campaign::career::Launch;
use mercs_maths::Maths;
use mercs_sim::mission_runtime::{MissionRuntime, Pilot};

use crate::assembly::{self, Assembled, Configured, Relief, Started};
use crate::levers::Seal;
use crate::net_game::MatchSettings;

/// Who flies what in a co-op mission: each person's pilot index beside the
/// lance place they fly, in lance order; and the places asked for that no
/// pilot could be seated in (a Mech that did not build, a scene that flies
/// no career Mech).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoopSeating {
    pub pilots: Vec<(usize, usize)>,
    pub unseated: Vec<usize>,
    /// Each person's pilot beside the formation slot their lance place
    /// holds, what the commander's lance orders address (ADR 0222 §8).
    pub slots: Vec<(usize, i32)>,
    /// Each person's pilot beside what they fly (ADR 0222 §12): their
    /// career Mech, or a craft of the scene's on the four scenes that
    /// author their own player.
    pub crafts: Vec<(usize, SeatCraft)>,
}

impl CoopSeating {
    /// The pilot flying lance place `lance_index`.
    #[must_use]
    pub fn pilot_of(&self, lance_index: usize) -> Option<usize> {
        self.pilots
            .iter()
            .find(|(_, place)| *place == lance_index)
            .map(|(pilot, _)| *pilot)
    }

    /// What pilot `pilot` flies: their career Mech unless the scene gave
    /// them a craft of its own.
    #[must_use]
    pub fn craft_of(&self, pilot: usize) -> &SeatCraft {
        self.crafts
            .iter()
            .find(|(p, _)| *p == pilot)
            .map_or(&SeatCraft::Career, |(_, craft)| craft)
    }
}

/// **What a seated person flies** (ADR 0222 §12, coop Q1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatCraft {
    /// The Mech of their lance place, the career's: what every scene that
    /// includes `userstar` seats, and `mcc4scn1` and `out3scn1` (the
    /// owner's answer: "their own career Mechs").
    Career,
    /// A configuration of the archive on its chassis, not the career's:
    /// more of `sig2scn1`'s Pegasuses, `sig4scn1`'s three mediums, and the
    /// loan on any scene ([`loaned`], ADR 0332). Nothing of it comes home.
    Configuration {
        chassis: String,
        designation: String,
    },
}

/// The craft of a person whose lance place carries the loan
/// ([`mercs_campaign::coop::loan`]), which is not the career's.
#[must_use]
pub fn loaned(bytes: &[u8], seat: &mercs_campaign::career::LanceSlot) -> Option<SeatCraft> {
    mercs_campaign::coop::is_loan(&seat.mech).then(|| SeatCraft::Configuration {
        chassis: crate::launch::chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation),
        designation: seat.mech.designation.clone(),
    })
}

/// **Where the `nth` guest of a scene that authors its own player
/// stands**: metres ahead of the commander and to his right, in his own
/// frame, facing his heading. The owner's pass 8 (2026-11-30): on sig2 the
/// guest stood at the `sline` formation's slot 2, 200 m east of him and
/// outside the prison compound's fence; "they should spawn inside next to
/// the host player". The four scenes' formations spread their slots 85 to
/// 400 m, so every one has its spots, each measured against the archive's
/// walls (a wall here: anything 2 to 8 m above the ground, what a Mech's
/// body meets; the archive test `own_roster` checks them, and that a
/// straight path from him reaches each without a wall): sig2 inside the
/// fence 24 m behind him and clear of the two structures 20 m to his sides;
/// out3 ahead of him (he starts in a doorway facing out, its lintel over 8
/// m; the bay behind him is walled off from where he stands); mcc4 and sig4
/// in the open. Every two are 16.5 m or more apart, for two Atlases are 16.2
/// (out3's were 15, and two of them began inside one another; ADR 0330).
/// `None` past the table: the formation's slot, as before.
#[must_use]
pub fn own_roster_spot(scene: &str, nth: usize) -> Option<(f32, f32)> {
    let spots: &[(f32, f32)] = match scene.to_ascii_lowercase().as_str() {
        "sig2scn1" => &[(20.0, 10.0), (20.0, -10.0), (-10.0, 15.0)],
        "out3scn1" => &[(17.0, -3.0), (22.0, -19.0), (30.0, 8.0)],
        "mcc4scn1" | "sig4scn1" => &[(0.0, -20.0), (0.0, 20.0), (-20.0, 0.0)],
        _ => &[],
    };
    spots.get(nth).copied()
}

/// **The crafts the guests of a scene that authors its own player fly**,
/// by the order they are seated in (ADR 0222 §12, the owner's answers of
/// 2026-11-29, night): `sig2scn1` more of the commander's ZEU-6S Pegasus
/// (the scene's own player configuration on its chassis), `sig4scn1` a
/// VND-1R Vindicator, a TBT-5N Trebuchet and an HBK-4G Hunchback in the
/// archive's standard configurations (`vin00std`, `tre00std`, `hch00std`,
/// read from the archive's `MEK` group on 2026-11-30; who flies which was
/// not asked, so by seat order), every other scene the career's Mech.
#[must_use]
pub fn own_roster_craft(
    bytes: &[u8],
    scene: &str,
    report: &built::AssemblyReport,
    nth: usize,
) -> SeatCraft {
    const SIG4: [&str; 3] = ["vin00std", "tre00std", "hch00std"];
    if scene.eq_ignore_ascii_case("sig2scn1") {
        return SeatCraft::Configuration {
            chassis: report.player_chassis.clone(),
            designation: report.player_configuration.clone(),
        };
    }
    if scene.eq_ignore_ascii_case("sig4scn1")
        && let Some(designation) = SIG4.get(nth)
    {
        return SeatCraft::Configuration {
            chassis: crate::launch::chassis_of(bytes, &designation[..3], designation),
            designation: (*designation).to_owned(),
        };
    }
    SeatCraft::Career
}

/// **A co-op mission, assembled from its settings and the lance places
/// people fly** (`people`, indices into the launch's lance): the levers
/// sealed, the match's ruleset, a net game's world (`World::multiplayer`,
/// friend and foe from the authored sides, as [`crate::net_game::assemble_pilots`]
/// makes them), the commander pilot 0 and each person a pilot after him in
/// lance order. `None`, said, when the scene does not assemble.
#[must_use]
pub fn assemble_coop(
    bytes: &[u8],
    settings: &MatchSettings,
    people: &[usize],
) -> Option<(Assembled, CoopSeating)> {
    let _seal = Seal::new();
    let rules = settings.rules();
    let repairs = crate::world_repair::options(&rules);
    let (
        Started {
            mut runtime,
            mut report,
            world,
            scene,
            closure,
            ..
        },
        seating,
    ) = start_coop(bytes, &settings.launch, people, &rules, repairs, &mut ())?;
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let Configured { controller, .. } = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let Relief { relief_recipe, .. } =
        assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let (tier_layout, roof_tiers) =
        assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    let mut assembled = Assembled {
        session: crate::Session::new(runtime, controller),
        scene,
        closure,
        report,
        world,
        relief_recipe,
        tier_layout,
        roof_tiers: roof_tiers.is_some(),
    };
    assembled
        .session
        .runtime
        .set_match_options(settings.options);
    let world = &mut assembled.session.runtime.world;
    world.relations = Some(mercs_sim::world::GroupRelations::of_authored_sides(
        &world.authored_sides(),
    ));
    world.multiplayer = true;
    Some((assembled, seating))
}

/// **A co-op mission started** (the scene's start, before its
/// configuration): the commander alone at the player's spawn, each person
/// seated in their lance place ([`seat_people`]) with their chassis in the
/// report's `pilot_chassis` at their pilot's index (a missing one falls back
/// to the player's: the owner's pass 3 found a guest's Sentinel given the
/// commander's Commando's cockpit, and its hit volumes the same), a net
/// game's world with friend and foe from the authored sides. The host's
/// assembly ([`assemble_coop`]) and **a client's presentation copy**
/// (`mercs-client`'s build hook, under its own rules and hooks) both start
/// here, so the guest sees the match the host simulates. `None` when the
/// scene does not start.
pub fn start_coop(
    bytes: &[u8],
    launch: &Launch,
    people: &[usize],
    rules: &crate::rules::FlightRules,
    repairs: mercs_app::world_repairs::AssembleOptions,
    hooks: &mut dyn assembly::WorldHooks,
) -> Option<(Started, CoopSeating)> {
    let beneath = std::collections::BTreeMap::new();
    let mut started = assembly::start_on(
        bytes,
        &beneath,
        &[],
        Some(launch),
        rules,
        repairs,
        &[built::Occupant::Pilot],
        hooks,
    )?;
    let lance_actors = started.lance_actors.clone();
    let seating = if crate::launch::career_lance_reaches(&started.closure) {
        let seating = seat_people(
            &mut started.runtime,
            bytes,
            launch,
            &lance_actors,
            people,
            rules.durability,
        );
        // **The seated people's sections lost before are lost from the
        // start**, as the commander's and the AI lance's are (`start_on`'s
        // settle ran before the seating built each person's Mech again: a
        // guest launched with a zeroed section lost it at the first step as
        // if a shot had, thrown and rolled). Again, for them: a section
        // already settled is marked and passed over.
        if !seating.pilots.is_empty() {
            started.runtime.settle_launch_damage();
        }
        seating
    } else {
        let scene = started.scene.clone();
        let seating = seat_own_roster(
            &mut started.runtime,
            &mut started.report,
            bytes,
            launch,
            &scene,
            people,
            rules.durability,
        );
        // These actors were appended after apply_launch. Give wear_launch
        // the same actor-to-lance mapping as for career deployments.
        for &(pilot, place) in &seating.pilots {
            if let Some(actor) = started.runtime.pilots[pilot].actor_index {
                started.lance_actors.push((actor, place));
            }
        }
        // **A career Mech's lost sections lost from the start** (mcc4,
        // out3), as above; single player never settles these scenes, so
        // only when a seated Mech has one: the settle reaches every pilot
        // and the AI of their group (sig2's truck), which must not move.
        let runtime = &started.runtime;
        let lost_before = seating.pilots.iter().any(|&(p, _)| {
            let mech = &runtime.pilots[p].mech;
            (0..mercs_sim::mech::SECTION_COUNT)
                .any(|s| mech.sections[s].internal <= 0.0 && !mech.destroyed_marks[s])
        });
        if lost_before {
            started.runtime.settle_launch_damage();
        }
        seating
    };
    // Each seated person's chassis at their pilot's index.
    for &(pilot, place) in &seating.pilots {
        let Some(seat) = launch.lance.get(place) else {
            continue;
        };
        let chassis = match seating.craft_of(pilot) {
            SeatCraft::Career => {
                crate::launch::chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation)
            }
            SeatCraft::Configuration { chassis, .. } => chassis.clone(),
        };
        let fill = started.report.player_chassis.clone();
        let list = &mut started.report.pilot_chassis;
        if list.len() <= pilot {
            list.resize(pilot + 1, fill);
        }
        list[pilot] = chassis;
    }
    // **Each pilot's Mech named by its person** (the owner's pass 3: the
    // commander targeted read "Mech", single player never labelling the
    // player's own): the target readout's label and the pilot a scan shows,
    // the commander's from the launch's player, each person's from their
    // lance place.
    for p in 0..started.runtime.pilots.len() {
        let name = if p == 0 {
            Some(launch.player.person_name.clone())
        } else {
            seating
                .pilots
                .iter()
                .find(|(q, _)| *q == p)
                .and_then(|&(_, place)| launch.lance.get(place))
                .map(|seat| seat.person_name.clone())
        };
        let (Some(actor), Some(name)) = (started.runtime.pilots[p].actor_index, name) else {
            continue;
        };
        if name.trim().is_empty() {
            continue;
        }
        for labels in [
            &mut started.report.actor_labels,
            &mut started.report.actor_pilots,
        ] {
            if labels.len() <= actor {
                labels.resize(actor + 1, String::new());
            }
            labels[actor].clone_from(&name);
        }
    }
    let world = &mut started.runtime.world;
    world.relations = Some(mercs_sim::world::GroupRelations::of_authored_sides(
        &world.authored_sides(),
    ));
    world.multiplayer = true;
    Some((started, seating))
}

/// **Each person's lance place handed from its AI actor to a pilot.** The
/// actor single player spawned for the place (`lance_actors`, from
/// [`crate::launch::apply_launch`]) leaves the AI; its world object, its
/// placement and the tables parallel to `actors` stay, now the pilot's. The
/// pilot's Mech is built again from the launch's configuration under **the
/// player's** difficulty standing (a lance mate is the friendly's), and
/// stands where the actor stood, starting up as pilot 0 does.
fn seat_people(
    runtime: &mut MissionRuntime,
    bytes: &[u8],
    launch: &Launch,
    lance_actors: &[(usize, usize)],
    people: &[usize],
    durability: f32,
) -> CoopSeating {
    let mut seating = CoopSeating::default();
    let mut people = people.to_vec();
    people.sort_unstable();
    people.dedup();
    for place in people {
        let Some(seat) = launch.lance.get(place) else {
            seating.unseated.push(place);
            continue;
        };
        let Some(&(actor_index, _)) = lance_actors.iter().find(|(_, l)| *l == place) else {
            println!("coop: lance place {place} has no Mech in this scene; nobody is seated");
            seating.unseated.push(place);
            continue;
        };
        let Some(ai) = runtime.ai.iter().position(|a| a.actor_index == actor_index) else {
            seating.unseated.push(place);
            continue;
        };
        let chassis =
            crate::launch::chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation);
        let Some(mut mech) = built::mech_from_config(
            bytes,
            &chassis,
            &seat.mech.flown_config(),
            &assembly::catalog,
            durability,
        ) else {
            seating.unseated.push(place);
            continue;
        };
        if let Some(levels) = seat.mech.repair_levels.or_else(|| {
            built::authored_config(bytes, &seat.mech.designation)
                .map(|c| mercs_campaign::lab::repair_levels(&c))
        }) {
            mech.undamaged =
                crate::launch::undamaged_from(&levels, &mech.spec.sections, durability);
        }
        crate::launch::take_player_difficulty(&mut mech, runtime);
        let actor = runtime.ai.remove(ai);
        crate::launch::inherit_mission_spawn(&mut mech, &actor.mech);
        let mut pilot = Pilot::new(mech);
        pilot.group = actor.group;
        pilot.actor_index = Some(actor_index);
        // **The fire modes saved on his Mech** (tester feedback item 32),
        // as the commander's are (`apply_launch`): read under a mode a
        // group (`RULE` 135 on), every group in chain fire where none is
        // set.
        pilot.group_fire_by_group = seat.mech.group_fire;
        // And his weapons' groups (item 29, `RULE` 142).
        crate::launch::apply_weapon_sets(&mut pilot.mech, &seat.mech);
        crate::launch::apply_damaged_parts(&mut pilot.mech, &seat.mech);
        if let Some(handle) = runtime.actor_handles.get(actor_index).copied().flatten()
            && let Some(object) = runtime.world.actors.get_mut(i32::from(handle.slot()))
        {
            object.is_player = true;
        }
        runtime.pilots.push(pilot);
        let index = runtime.pilots.len() - 1;
        println!(
            "coop: lance {} ({}) is pilot {index}, in group {}",
            place + 1,
            seat.person_name,
            actor.group
        );
        seating.pilots.push((index, place));
        seating.slots.push((index, actor.formation_slot));
        let craft = loaned(bytes, seat).unwrap_or(SeatCraft::Career);
        seating.crafts.push((index, craft));
    }
    seating
}

/// **Each person seated in a scene that authors its own player** (ADR 0222
/// §12, coop Q1): `mcc4scn1`, `out3scn1`, `sig2scn1` and `sig4scn1` include
/// no `userstar`, so single player's launch spawned no lance actor to hand
/// over ([`crate::launch::career_lance_reaches`]). Each person is spawned
/// as a pilot of their own, in lance order: their craft
/// ([`own_roster_craft`]) built under the player's difficulty standing, in
/// the commander's group, standing beside him at the scene's spot
/// ([`own_roster_spot`]) and holding the formation's next free slot for his
/// lance orders (sig2's line after the commander and the Hover Truck, slots
/// 2 to 4; the others after the commander alone), on the world as a player, with the tables parallel
/// to `actors` grown as [`crate::launch`]'s `spawn_lance` grows them. Then
/// **the scene's scripted attack orders that name the commander also name
/// them** ([`extend_attack_orders`]); its protect lists stay as authored
/// (the owner's answer, 2026-11-30: a guest lost never fails "defend the
/// truck"). With nobody seated, nothing moves.
fn seat_own_roster(
    runtime: &mut MissionRuntime,
    report: &mut built::AssemblyReport,
    bytes: &[u8],
    launch: &Launch,
    scene: &str,
    people: &[usize],
    durability: f32,
) -> CoopSeating {
    let mut seating = CoopSeating::default();
    let mut people = people.to_vec();
    people.sort_unstable();
    people.dedup();
    let group = runtime.pilots[0].group;
    let Some(formation) = report.player_formation else {
        println!("coop: {scene}'s player group has no placement; nobody is seated");
        seating.unseated = people;
        return seating;
    };
    let mut added = Vec::new();
    for place in people {
        let Some(seat) = launch.lance.get(place) else {
            seating.unseated.push(place);
            continue;
        };
        let nth = seating.pilots.len();
        let craft = own_roster_craft(bytes, scene, report, nth);
        let (chassis, config, designation, levels) = match &craft {
            SeatCraft::Career => (
                crate::launch::chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation),
                Some(seat.mech.flown_config()),
                seat.mech.designation.clone(),
                seat.mech.repair_levels,
            ),
            SeatCraft::Configuration {
                chassis,
                designation,
            } => (
                chassis.clone(),
                built::authored_config(bytes, designation),
                designation.clone(),
                None,
            ),
        };
        let Some(config) = config else {
            println!(
                "coop: {designation} is not in the archive; lance {} is unseated",
                place + 1
            );
            seating.unseated.push(place);
            continue;
        };
        let Some(mut mech) =
            built::mech_from_config(bytes, &chassis, &config, &assembly::catalog, durability)
        else {
            println!(
                "coop: {designation} could not be built on {chassis}; lance {} is unseated",
                place + 1
            );
            seating.unseated.push(place);
            continue;
        };
        if let Some(levels) = levels.or_else(|| {
            built::authored_config(bytes, &designation)
                .map(|c| mercs_campaign::lab::repair_levels(&c))
        }) {
            mech.undamaged =
                crate::launch::undamaged_from(&levels, &mech.spec.sections, durability);
        }
        crate::launch::take_player_difficulty(&mut mech, runtime);
        let Some((slot, placement)) = formation.seat(nth) else {
            println!(
                "coop: {scene}'s player group has no slot left; lance {} is unseated",
                place + 1
            );
            seating.unseated.push(place);
            continue;
        };
        // Beside the commander where the scene has spots
        // ([`own_roster_spot`]; the slot still addresses his lance orders),
        // facing his heading (heading 0 faces +z, 90 +x; centimetres).
        let commander = &runtime.pilots[0].mech;
        let (position, heading_degrees) = match own_roster_spot(scene, nth) {
            Some((ahead, right)) => {
                let h = commander.heading_degrees.to_radians();
                let (ahead, right) = (ahead * 100.0, right * 100.0);
                (
                    mercs_sim::movement::Vector3 {
                        x: commander.position.x + h.sine() * ahead + h.cosine() * right,
                        y: commander.position.y,
                        z: commander.position.z + h.cosine() * ahead - h.sine() * right,
                    },
                    commander.heading_degrees,
                )
            }
            None => (
                mercs_sim::movement::Vector3 {
                    x: placement.x,
                    y: placement.y,
                    z: placement.z,
                },
                placement.heading_degrees,
            ),
        };
        crate::launch::inherit_mission_spawn(&mut mech, &runtime.pilots[0].mech);
        mech.position = position;
        mech.heading_degrees = heading_degrees;
        mech.previous_heading_degrees = heading_degrees;
        let Ok(handle) = runtime.world.push_actor(mercs_sim::world::ActorObject {
            position,
            // The local-player contact bit the shell's spawn chunk gives
            // every lance slot (`spawn_lance`), what the radar draws.
            flags: mercs_sim::sensors::ContactFlags::LOCAL_PLAYER_CONTACT,
            group: u32::from(group),
            allegiance: Some(mercs_sim::ai::ActorAllegiance::PlayerAligned),
            group_leader_is_player: false,
            is_player: true,
            chassis_extent: 0.0,
            ai_state: 0,
            working_target: 0,
            heading_degrees,
            present: true,
            discovered_by: 0,
        }) else {
            println!(
                "coop: the world's actor table is full; lance {} is unseated",
                place + 1
            );
            seating.unseated.push(place);
            continue;
        };
        let placed = mercs_sim::formation::MemberPlacement {
            x: position.x,
            y: position.y,
            z: position.z,
            heading_degrees,
        };
        let actor_index = runtime.seat_actor(placed, handle);
        report.actor_chassis.push(chassis.clone());
        report
            .actor_labels
            .push(config.display_name.trim().to_owned());
        report.actor_pilots.push(seat.person_name.clone());
        report.actor_configurations.push(designation.clone());
        let mut pilot = Pilot::new(mech);
        pilot.group = group;
        pilot.actor_index = Some(actor_index);
        // The loan flies as a career Mech does, from its lance place, and is
        // not one: nothing of it comes home.
        let craft = match craft {
            SeatCraft::Career => loaned(bytes, seat).unwrap_or(SeatCraft::Career),
            supplied => supplied,
        };
        // **The fire modes saved on his career Mech** (item 32); a craft of
        // the scene's starts every group in chain fire.
        if craft == SeatCraft::Career {
            pilot.group_fire_by_group = seat.mech.group_fire;
            crate::launch::apply_weapon_sets(&mut pilot.mech, &seat.mech);
            crate::launch::apply_damaged_parts(&mut pilot.mech, &seat.mech);
        }
        runtime.pilots.push(pilot);
        let index = runtime.pilots.len() - 1;
        println!(
            "coop: lance {} ({}) is pilot {index}, flying {designation} on {chassis} at \
             ({:.0}, {:.0}) facing {heading_degrees:.0}, formation slot {slot} of group {group}",
            place + 1,
            seat.person_name,
            position.x,
            position.z,
        );
        added.push(handle);
        seating.pilots.push((index, place));
        seating.slots.push((index, slot as i32));
        seating.crafts.push((index, craft));
    }
    let lengths = [
        runtime.actor_handles.len(),
        report.actor_chassis.len(),
        report.actor_labels.len(),
        report.actor_pilots.len(),
    ];
    debug_assert!(
        lengths.iter().all(|&l| l == runtime.actors.len()),
        "the tables parallel to actors disagree: {} placements against {lengths:?}",
        runtime.actors.len()
    );
    extend_attack_orders(runtime, &added);
    seating
}

/// **The scene's attack orders that name the commander also name each
/// person spawned beside him** (coop Q1, the owner's answer of
/// 2026-11-30): an objective is bound once at assembly to the handles its
/// key registered (`mercs_assets::mission_runtime`), so a pilot spawned
/// after it is in none. Every record whose kind sends its group's actors
/// to attack (the assignment's *Target* state: kinds 1, 2 and 8) and whose
/// bound list holds the commander's handle gains `added` after its own;
/// the assignment takes the first handle not taken, so the authored
/// targets come first. Protect and reach records are left as authored.
/// Returns how many records were extended.
pub fn extend_attack_orders(
    runtime: &mut MissionRuntime,
    added: &[mercs_sim::targets::Handle],
) -> usize {
    if added.is_empty() {
        return 0;
    }
    let Some(commander) = runtime.pilots[0]
        .actor_index
        .and_then(|i| runtime.actor_handles.get(i).copied().flatten())
    else {
        return 0;
    };
    let attack = Some(mercs_sim::ai::AiState::Target as i16);
    let mut extended = 0;
    for (star, records) in runtime.bound.iter_mut().enumerate() {
        for (record, targets) in records.iter_mut().enumerate() {
            let kind = runtime
                .kinds
                .get(star)
                .and_then(|k| k.get(record))
                .copied()
                .unwrap_or(0);
            if mercs_sim::ai::classic_assignment_state(kind) != attack
                || !targets.handles().contains(&commander)
            {
                continue;
            }
            for &handle in added {
                targets.append(handle);
            }
            extended += 1;
            println!(
                "coop: star {star} record {record} (kind {kind:#x}) attacks the guests too: \
                 {} handles",
                targets.len()
            );
        }
    }
    extended
}
