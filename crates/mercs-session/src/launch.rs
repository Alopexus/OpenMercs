//! **A campaign launch put into an assembled mission** (ADR 0111): the
//! career's Mech in the scene's player's place and the crew's own Mechs
//! spawned beside it. Moved from the client's campaign with the rest of
//! the mission's assembly.

use mercs_assets::mission_runtime as assembly;
use mercs_campaign::career::Launch;
use mercs_maths::Maths;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::assembly::catalog;

/// The chassis resource a configuration stands on: the shell's chassis
/// catalog names it as the row's stem for the configuration's three-letter
/// key, restricted to the archive's eight-character names. Five compiled stems
/// are longer (see campaign-lab-transactions, Chassis stem versus archive name).
/// The spawn roster's pairing is
/// the fallback for a key the catalog lacks. The first flight found the
/// career's `ply00std` paired with nothing and the scene's Timber Wolf
/// flying in its place.
/// **A section's undamaged armour and structure** from repair levels
/// (front, rear, structure, as the career and the archive keep them), at the
/// durability scale, and never less than what it launches with.
pub(crate) fn undamaged_from(
    levels: &[[i32; 3]; 8],
    launched: &[mercs_sim::damage::SectionDurability; 8],
    durability: f32,
) -> [mercs_sim::damage::SectionDurability; 8] {
    std::array::from_fn(|i| {
        let [front, rear, internal] = levels[i].map(|v| v as f32 * durability);
        let now = launched[i];
        mercs_sim::damage::SectionDurability {
            front_armor: front.max(now.front_armor),
            rear_armor: rear.max(now.rear_armor),
            internal: internal.max(now.internal),
        }
    })
}

pub fn chassis_of(bytes: &[u8], chassis_key: &str, configuration: &str) -> String {
    if let Some(row) = mercs_campaign::catalog::chassis_by_key(chassis_key) {
        return row.stem.chars().take(8).collect();
    }
    let wanted = configuration.to_ascii_lowercase();
    assembly::spawnable_mechs(bytes)
        .iter()
        .filter(|m| m.configuration == wanted)
        .max_by_key(|m| m.spawns)
        .map(|m| m.chassis.clone())
        .unwrap_or_else(|| wanted.chars().take(5).collect())
}

/// The career's Mech in place of the scene's, and the crew's own Mechs
/// spawned beside it.
///
/// The player's Mech is built from the launch's own configuration, damage and
/// all, and stands where the scene put the player.
///
/// # The lance, which used to be a stand-in and is not one now
///
/// Until 2026-09-12 the lance was **the scene's own actors re-grouped**: the
/// heaviest hostiles the mission had placed were moved beside the player and
/// turned friendly. It was labelled and it was owed, and it was wrong in two
/// directions at once — the crew's Mechs never flew, and the mission lost the
/// hostiles it had authored, so a contract got easier in proportion to how many
/// people the player had hired.
///
/// The crew's own Mechs are spawned now, from the same `MekConfig` the player's
/// is built from and carrying their own damage. See [`spawn_lance`]. Each
/// pilot's deployed attribute block becomes the actor's AI configuration, as
/// an authored record's does; slot 7 is the voice.
pub fn apply_launch(
    runtime: &mut MissionRuntime,
    report: &mut assembly::AssemblyReport,
    bytes: &[u8],
    launch: &Launch,
    durability: f32,
) -> Vec<(usize, usize)> {
    let mech = &launch.player.mech;
    let chassis = chassis_of(bytes, &mech.chassis_key, &mech.designation);
    match assembly::mech_from_config(bytes, &chassis, &mech.flown_config(), &catalog, durability) {
        Some(mut built) => {
            inherit_mission_spawn(&mut built, &runtime.pilots[0].mech);
            // **What its repair would restore** (the owner's answer 6 to the
            // cockpit plan, and the owner's of 2026-10-02): the spec holds
            // the damage the Mech launches with, so the undamaged figures
            // come from the career's levels or, without them, the archive's
            // own record of the configuration, as the shell's repair
            // reference takes them; never less than it launches with.
            if let Some(levels) = mech.repair_levels.or_else(|| {
                assembly::authored_config(bytes, &mech.designation)
                    .map(|c| mercs_campaign::lab::repair_levels(&c))
            }) {
                built.undamaged = undamaged_from(&levels, &built.spec.sections, durability);
            }
            take_player_difficulty(&mut built, runtime);
            runtime.pilots[0].mech = built;
            // **The fire modes set for this Mech in the Mechlab** (tester
            // feedback item 23): the pilot starts with them, where the
            // scene's own Mech starts every group in chain fire. Read only
            // under a mode a group (`RULE` 135 on); a Mech with none set
            // holds the start's own, so a launch from before them flies as
            // it did.
            runtime.pilots[0].group_fire_by_group = mech.group_fire;
            // **And its weapons' groups** (tester feedback item 29), read
            // under `RULE` 142 only.
            apply_weapon_sets(&mut runtime.pilots[0].mech, mech);
            apply_damaged_parts(&mut runtime.pilots[0].mech, mech);
            if let Some(index) = runtime.pilots[0].actor_index
                && let Some(slot) = report.actor_chassis.get_mut(index)
            {
                slot.clone_from(&chassis);
            }
            report.player_chassis.clone_from(&chassis);
            report.player_configuration.clone_from(&mech.designation);
            println!(
                "launch: {} ({} on {}), {} tonnes, from the career",
                mech.config.display_name, mech.designation, chassis, mech.config.tonnage
            );
        }
        None => println!(
            "launch: {} could not be built on {chassis}; the scene's own Mech flies",
            mech.designation
        ),
    }
    let seated = spawn_lance(runtime, report, bytes, launch, durability);
    let spawned = seated.len();
    // **Only the voices now.** `seat_lance_with` is what `MERCS_LANCE` still
    // drives for a flight with no career behind it; a launch spawns its own and
    // asks it for nothing but the voice assignment, which it takes from each
    // player-group actor's own slot and configuration, as for an authored one.
    crate::assembly::seat_lance_with(runtime, 0, Vec::new());
    if spawned < launch.lance.len() {
        println!(
            "launch: {} of {} lance mates could not be built and did not fly",
            launch.lance.len() - spawned,
            launch.lance.len()
        );
    }
    seated
}

/// Whether the career's Mechs fly this scene at all: **only a scene that
/// includes `userstar`**.
///
/// The original's launch writer (`0x10052540`) puts the player's Mech and the
/// lance in a loose `userstar.bwd`, which replaces the archive's resource of
/// that name. That resource is the player's whole group in 104 of the 108
/// scenes. The other four (`mcc4scn1`, `out3scn1`, `sig2scn1`, `sig4scn1`)
/// author their own player roster and include no `userstar`, so the file never
/// reaches them: the player flies the scene's own Mech beside its own allies,
/// and no career Mech takes part. The ejection handler `0x1001DD8D` exempts
/// the same four from removing the player's Mech, for the same reason
/// (`Shell::remove_ejected_mech`).
///
/// This asks the closure rather than naming the four, because inclusion is
/// the original's own mechanism. Until 2026-09-23 the career's Mech and lance
/// were put into these scenes too; the owner chose the original's behaviour.
pub fn career_lance_reaches(closure: &[(String, Vec<u8>)]) -> bool {
    closure.iter().any(|(name, _)| {
        let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let stem = stem.split('.').next().unwrap_or(stem);
        stem.eq_ignore_ascii_case("userstar")
    })
}

/// **The player's difficulty factors on a Mech that replaces the
/// assembled player's** (the career's own, or an instant-action `--mech`):
/// his armour x4 and his cooling by the level, as the original applies to
/// the local player whatever he flies (`mercs_sim::difficulty`). Call once,
/// on the freshly built Mech.
pub fn take_player_difficulty(
    built: &mut mercs_sim::mech::MechState,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
) {
    mercs_sim::difficulty::apply_at_spawn(
        built,
        runtime.stand_ins().difficulty,
        mercs_sim::difficulty::Standing::Player,
    );
}

/// A loadout replacement keeps the mission's spawn lifecycle and environment.
/// Mech constructors intentionally default to running without landing grace;
/// those defaults belong to standalone Mechs, not a campaign deployment.
pub fn inherit_mission_spawn(
    built: &mut mercs_sim::mech::MechState,
    placed: &mercs_sim::mech::MechState,
) {
    built.position = placed.position;
    built.heading_degrees = placed.heading_degrees;
    built.previous_heading_degrees = placed.previous_heading_degrees;
    built.power = placed.power;
    built.spawn_landing_grace = placed.spawn_landing_grace;
    built.gravity = placed.gravity;
    built.climb_divisor = placed.climb_divisor;
}

/// **Spawn the crew's own Mechs beside the player**, one per lance slot.
///
/// # What a spawned actor has to be given
///
/// An actor is five parallel things in this runtime and all five have to grow
/// together, which is the whole reason this is not two lines: the `AiActor` that
/// steps, the `MemberPlacement` the world query and the swept volumes read, the
/// world `ActorObject` that carries the allegiance every acquisition test asks
/// about, the handle that joins the two, and the chassis name the client draws
/// from. A spawn that missed the fourth would be a Mech nothing could target;
/// one that missed the fifth would be a Mech drawn as whatever the scene's own
/// actor at that index happened to be.
///
/// # What it inherits from the spawn path rather than inventing
///
/// - **Powered down**, which `AiActor::new` gives it: the original's spawn sets
///   an actor starting up and it takes six to eight seconds, so a lance mate
///   walks out of the gate the same way an authored actor does.
/// - **The mission's first-landing policy and environment**, shared with the
///   player before seating: adding a career pilot must not bypass arrival grace.
/// - **Holding fire.** `engage_at_will` is false for anyone in the player's
///   group (`0x10007FA1`), and the player's *Engage at Will* is what lets them
///   off it.
/// - **The spawn rule profile** in layer slot 0. Without it the entry guard
///   refuses every state and the actor never moves — which is the original's
///   own behaviour for a profile that failed to load, so it is taken from
///   `MissionRuntime::spawn_profile` rather than defaulted to something
///   invented.
/// - **The pilot's configuration**: firing cadence, the three ranges, skill,
///   behaviour preset, pilot record and voice, from the deployed attribute
///   block through `AiConfiguration::from_serialized_state`. Until 2026-09-22
///   only the voice was applied and every crew member fought on the all-zero
///   record's defaults.
///
/// # Where they stand
///
/// **In the player's group's own formation**, as the original places them.
/// The shell writes the lance as `GPS\0` records in the player's group, the
/// player as its anchor (`0x10052540`), into the `userstar` resource that is
/// the player's whole group in 104 of the archive's 108 scenes. Each wingman
/// is appended after the group's members and takes the next slot, and the
/// group places it through its rebased template from the marker the group was
/// placed at — which is also where the player, as the anchor, stands. The
/// slot heading is absolute, as it is for an authored member, so a wingman
/// can face away from the player; that is the recovered arithmetic.
///
/// The four scenes with their own player roster are never launched into:
/// none includes `userstar`, so the original's shell never reached their
/// groups, and neither does this one ([`career_lance_reaches`]). Called
/// directly on one, as the formation test does, the lance takes the slots
/// after the scene's allies.
///
/// Until 2026-09-22 the lance stood abreast to the player's right at a fixed
/// spacing, on the claim that the spawn chunk's eight slots carried its
/// coordinates. They are the AI configuration; the record has no coordinate.
/// Returns each spawned mate's actor index beside its place in
/// `launch.lance`: a mate that could not be built shifts the formation slots
/// of the rest, so the slot cannot name the mate.
fn spawn_lance(
    runtime: &mut MissionRuntime,
    report: &mut assembly::AssemblyReport,
    bytes: &[u8],
    launch: &Launch,
    durability: f32,
) -> Vec<(usize, usize)> {
    let difficulty = runtime.stand_ins().difficulty;
    let formation = player_formation(runtime, report);
    let mut spawned = 0usize;
    let mut seated = Vec::new();

    for (index, seat) in launch.lance.iter().enumerate() {
        let chassis = chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation);
        let Some(mut mech) = assembly::mech_from_config(
            bytes,
            &chassis,
            &seat.mech.flown_config(),
            &catalog,
            durability,
        ) else {
            println!(
                "launch: lance mate {} could not be built on {chassis}",
                seat.mech.designation
            );
            continue;
        };
        // A lance mate launched damaged measures it as the player does.
        if let Some(levels) = seat.mech.repair_levels.or_else(|| {
            assembly::authored_config(bytes, &seat.mech.designation)
                .map(|c| mercs_campaign::lab::repair_levels(&c))
        }) {
            mech.undamaged = undamaged_from(&levels, &mech.spec.sections, durability);
        }
        apply_damaged_parts(&mut mech, &seat.mech);
        // **The original's difficulty, at spawn**: a lance mate is friendly,
        // x3 on EASY and MEDIUM, x4 on HARD (`mercs_sim::difficulty`).
        mercs_sim::difficulty::apply_at_spawn(
            &mut mech,
            difficulty,
            mercs_sim::difficulty::Standing::Friendly,
        );
        // By the count joined so far rather than the lance index: a mate that
        // could not be built writes no record, so the next takes its slot.
        let Some((slot, placement)) = formation.seat(spawned) else {
            println!(
                "launch: the player's group has no slot left for lance mate {}",
                seat.mech.designation
            );
            continue;
        };
        let Some(actor_index) = spawn_mate(runtime, report, seat, mech, &chassis, slot, placement)
        else {
            continue;
        };
        spawned += 1;
        seated.push((actor_index, index));
        println!(
            "launch: lance {} flies {} ({} on {}) at formation slot {slot}, \
             ({:.0}, {:.0}, {:.0}) facing {:.0}",
            index + 1,
            seat.mech.config.display_name,
            seat.mech.designation,
            chassis,
            placement.x,
            placement.y,
            placement.z,
            placement.heading_degrees,
        );
    }

    tables_agree(runtime, report);
    seated
}

/// Where the player's group stands, for a spawn that joins it.
fn player_formation(
    runtime: &MissionRuntime,
    report: &assembly::AssemblyReport,
) -> mercs_assets::groups::JoiningFormation {
    report.player_formation.unwrap_or_else(|| {
        // Unreachable from an assembled mission, whose player is always a
        // member of a placed group; a stack on the player is what a group
        // with no template does, and it is what this falls back to.
        println!("launch: the player's group has no placement; the lance stacks on the player");
        mercs_assets::groups::JoiningFormation {
            placement: mercs_sim::formation::GroupPlacement {
                x: runtime.pilots[0].mech.position.x,
                y: runtime.pilots[0].mech.position.y,
                z: runtime.pilots[0].mech.position.z,
                heading_degrees: runtime.pilots[0].mech.heading_degrees,
            },
            formation: None,
            appended_members: 1,
            has_leader: false,
            formation_frame: mercs_sim::formation::FormationFrame::Scene,
        }
    })
}

/// **One career actor spawned into the player's group** at formation `slot`:
/// the part of [`spawn_lance`] a wingman and a hired aerotech share. Returns
/// its actor index, or `None` where the world has no room for it.
fn spawn_mate(
    runtime: &mut MissionRuntime,
    report: &mut assembly::AssemblyReport,
    seat: &mercs_campaign::career::LanceSlot,
    mut mech: mercs_sim::mech::MechState,
    chassis: &str,
    slot: usize,
    placement: mercs_sim::formation::MemberPlacement,
) -> Option<usize> {
    let player_group = runtime.pilots[0].group;
    let profile = runtime.spawn_rule_profile();
    let difficulty = runtime.stand_ins().difficulty;
    let heading_degrees = placement.heading_degrees;
    let position = mercs_sim::movement::Vector3 {
        x: placement.x,
        y: placement.y,
        z: placement.z,
    };
    inherit_mission_spawn(&mut mech, &runtime.pilots[0].mech);
    mech.position = position;
    mech.heading_degrees = heading_degrees;
    mech.previous_heading_degrees = heading_degrees;

    let Ok(handle) = runtime.world.push_actor(mercs_sim::world::ActorObject {
        position,
        // **What the shell's spawn chunk authors**: `GPS +0x22 = 0x0400`
        // for every lance slot (`0x10052540`; *The record around the
        // block* in `campaign-personnel.md`). It is the local-player
        // contact bit, and the radar draws only an actor carrying it.
        // This was `NONE` until 2026-09-23, and no wingman was on the
        // radar.
        flags: mercs_sim::sensors::ContactFlags::LOCAL_PLAYER_CONTACT,
        group: u32::from(player_group),
        allegiance: Some(mercs_sim::ai::ActorAllegiance::PlayerAligned),
        group_leader_is_player: false,
        is_player: false,
        chassis_extent: 0.0,
        ai_state: 0,
        working_target: 0,
        heading_degrees,
        present: true,
        discovered_by: 0,
    }) else {
        println!("launch: the world's actor table is full; {chassis} did not fly");
        return None;
    };

    let placed = mercs_sim::formation::MemberPlacement {
        x: position.x,
        y: position.y,
        z: position.z,
        heading_degrees,
    };
    let actor_index = runtime.seat_actor(placed, handle);
    // Parallel to `actors`, and what the client draws this Mech from.
    report.actor_chassis.push(chassis.to_owned());
    // **And what the HUD calls it**, which is not the same thing.
    // `actor_chassis` is the resource a model comes out of — `commando` —
    // and `actor_labels` is the spawn record's `+0x36`, the name a readout
    // prints. A spawned Mech has no spawn record, so the career's own
    // display name stands in for one; without it the readout falls to its
    // empty-label default and every lance mate reads *Mech*, which is what
    // the owner saw on 2026-09-12.
    report
        .actor_labels
        .push(seat.mech.config.display_name.clone());
    // **And who is flying it**, which the readout draws above the unit
    // name. The career's crew member; an authored actor gets the same line
    // from its spawn record's `+0x4C`.
    report.actor_pilots.push(seat.person_name.clone());
    // **And what it was built from**, which its designation is keyed on.
    report
        .actor_configurations
        .push(seat.mech.designation.clone());

    let mut actor = mercs_sim::mission_runtime::AiActor::new(mech, player_group, actor_index);
    actor.formation_slot = slot as i32;
    actor.engage_at_will = false;
    // **All eight slots, through the spawn path's own conversion**, the
    // same one an authored actor's record takes. The shell's deploy chain
    // has already replaced a negative slot from the default table; a zero
    // survives it and is substituted here, as it is for a record.
    actor.config = mercs_sim::ai::AiConfiguration::from_serialized_state(seat.attributes);
    // **EASY flies every AI actor on pilot record 0**, the lance's too:
    // the career's records reach the `GPS` arm as any record does, and
    // `0x10073393` zeroes slot 6 there.
    if difficulty.is_some_and(mercs_sim::difficulty::Difficulty::clears_ai_pilot_records) {
        actor.config.pilot_index = 0;
    }
    actor.install_spawn_profile(profile);
    runtime.ai.push(actor);
    Some(actor_index)
}

/// The tables parallel to `actors`, after a spawn.
fn tables_agree(runtime: &MissionRuntime, report: &assembly::AssemblyReport) {
    // **Every table parallel to `actors` has to have grown with it.**
    //
    // An actor is an entry in each at one index: the placement the swept
    // volumes and the world query read, the handle that joins it to the world
    // object, the chassis the client draws from, and the label the HUD prints.
    // Each is a separate push above, and the failure if one is missed is not a
    // panic — it is a Mech drawn as the wrong chassis, or one the aim ray never
    // meets, or one the readout cannot name.
    //
    // **This check was written with three of the four in it**, and the one it
    // left out was `actor_labels`, so every spawned lance mate read *Mech* on
    // the HUD until the owner said so. **And it knew nothing of the runtime's
    // own tables** (ADR 0337), so no lance mate threw a part. The report's
    // tables are below and the runtime's in `MissionRuntime::actor_tables`; a
    // new one is a new line in its list.
    let mut lengths = vec![("placements", runtime.actors.len())];
    lengths.extend(runtime.actor_tables());
    lengths.extend([
        ("chassis", report.actor_chassis.len()),
        ("labels", report.actor_labels.len()),
        ("pilots", report.actor_pilots.len()),
    ]);
    let placements = lengths[0].1;
    for (what, length) in &lengths[1..] {
        if *length != placements {
            println!(
                "launch: the actor tables disagree after spawning the lance: \
                 {placements} placements against {length} {what}"
            );
        }
        debug_assert_eq!(*length, placements, "{what} disagrees with the placements");
    }
}

/// **The hired aerotech pilot's fighter** (`RULE` 149, ADR 0321), where the
/// launch carries one: at the leader's formation slot, 2 km behind the player
/// in every standard formation, whatever the size of the lance, on the
/// pilot's own attributes. He is already flying: the original leaves him
/// hanging where he was placed until his reactor starts, and nothing sees
/// him there. **He flies the fighter the seat names** under
/// `HiredModel::Own` (`RULE` 150, ADR 0322), else the Stuka: its box, its
/// height, its muzzles and its parts are then what the assembly measures him
/// by. What every fighter keeps is `hired_fighter::COLLISION_RADIUS`; the
/// weapons, the armour and the speed are the configuration's, the same bytes
/// for all ten pilots. Returns his actor index.
pub fn seat_aerotech(
    runtime: &mut MissionRuntime,
    report: &mut assembly::AssemblyReport,
    bytes: &[u8],
    launch: &Launch,
    durability: f32,
    model: mercs_sim::hired_fighter::HiredModel,
) -> Option<usize> {
    use mercs_sim::hired_fighter::{COLLISION_RADIUS, HiredModel};
    let seat = launch.aerotech.as_ref()?;
    let build = |chassis: &str| {
        assembly::fighter_from_config(bytes, chassis, &seat.mech.config, &catalog, durability)
    };
    let shared = chassis_of(bytes, &seat.mech.chassis_key, &seat.mech.designation);
    let named = mercs_campaign::hired_aerotech::fighter(&seat.mech.config.display_name);
    let own = named
        .filter(|_| model == HiredModel::Own)
        .and_then(|(_, chassis)| Some((chassis.to_owned(), build(chassis)?)));
    let (chassis, built) = match own {
        Some((chassis, mut mech)) => {
            mech.spec.collision_radius = COLLISION_RADIUS;
            (chassis, Some(mech))
        }
        None => {
            let built = build(&shared);
            (shared, built)
        }
    };
    let Some(mut mech) = built else {
        println!(
            "launch: the aerotech's {} could not be built on {chassis}",
            seat.mech.designation
        );
        return None;
    };
    let Some((slot, placement)) = player_formation(runtime, report).seat_leader() else {
        println!("launch: the player's group already has a leader; the aerotech stays behind");
        return None;
    };
    mercs_sim::difficulty::apply_at_spawn(
        &mut mech,
        runtime.stand_ins().difficulty,
        mercs_sim::difficulty::Standing::Friendly,
    );
    let actor_index = spawn_mate(runtime, report, seat, mech, &chassis, slot, placement)?;
    let ai = runtime.ai.len() - 1;
    let mech = &mut runtime.ai[ai].mech;
    mech.power = mercs_sim::movement::PowerState::default();
    let speed =
        mercs_sim::movement::classic_movement_capacity(mech.spec.movement, mech.pace_gravity())
            * mercs_sim::movement::CLASSIC_THROTTLE_FULL_SCALE;
    let heading = mech.heading_degrees.to_radians();
    mech.motion_x.velocity = speed * heading.sine();
    mech.motion_z.velocity = speed * heading.cosine();
    runtime.hired_fighter = Some(mercs_sim::hired_fighter::Fighter {
        model,
        ..mercs_sim::hired_fighter::Fighter::new(ai)
    });
    // The HUD names the one he flies, where that is not the one he is said to.
    let flown = mercs_campaign::hired_aerotech::FIGHTERS
        .into_iter()
        .find(|(_, stem)| *stem == chassis);
    if let (Some(_), Some((label, _)), Some(shown)) = (named, flown, report.actor_labels.last_mut())
    {
        label.clone_into(shown);
    }
    let shown = report.actor_labels.last().cloned().unwrap_or_default();
    tables_agree(runtime, report);
    println!(
        "launch: aerotech {} flies {} ({} on {chassis}) at formation slot {slot}, \
         ({:.0}, {:.0}, {:.0}) facing {:.0}",
        seat.person_name,
        shown,
        seat.mech.designation,
        placement.x,
        placement.y,
        placement.z,
        placement.heading_degrees,
    );
    Some(actor_index)
}

// Extra IA data travels inside the generated launch so restart and replay
// never have to reopen a design file. These keys are not BWD names.
const MODES: &str = "@openmercs/player-modes";
const ENEMIES: [&str; 3] = [
    "@openmercs/enemy1",
    "@openmercs/enemy2",
    "@openmercs/enemy3",
];

pub fn player_modes(launch: &mut Launch, modes: [bool; 5]) {
    if let Some(g) = &mut launch.generated {
        g.resources
            .insert(MODES.into(), modes.map(u8::from).to_vec());
    }
}

pub fn enemy_design(
    launch: &mut Launch,
    point: usize,
    mech: &mercs_campaign::career::Mech,
) -> Result<(), String> {
    let key = ENEMIES.get(point).ok_or("Unknown enemy slot.")?;
    let g = launch
        .generated
        .as_mut()
        .ok_or("Missing generated mission.")?;
    let (bytes, _) = mercs_campaign::save::encode_coop_mech(mech, &[]);
    g.resources.insert((*key).into(), bytes);
    Ok(())
}

pub(crate) fn apply_designs(
    runtime: &mut MissionRuntime,
    report: &assembly::AssemblyReport,
    bytes: &[u8],
    launch: &Launch,
    durability: f32,
) -> Option<()> {
    if launch.scene != mercs_campaign::instant_action::SCENE
        || launch.player.mech.identity.is_some()
    {
        return Some(());
    }
    let Some(g) = &launch.generated else {
        return Some(());
    };
    if let Some(modes) = g.resources.get(MODES) {
        let flags: [u8; 5] = modes.as_slice().try_into().ok()?;
        if flags.iter().any(|&x| x > 1) {
            return None;
        }
        runtime.pilots[0].group_fire_by_group = flags.map(|v| v == 1);
    }
    let difficulty = runtime.stand_ins().difficulty;
    for (i, key) in ENEMIES.iter().enumerate() {
        let Some(encoded) = g.resources.get(*key) else {
            continue;
        };
        let (_, empty) = mercs_campaign::save::encode_coop_mech(&launch.player.mech, &[]);
        let (mech, _) = mercs_campaign::save::decode_coop_mech(encoded, &empty).ok()?;
        let label = format!("Enemy {}", i + 1);
        let mut found = false;
        for actor in &mut runtime.ai {
            let index = actor.actor_index;
            if !report.actor_labels.get(index)?.eq_ignore_ascii_case(&label) {
                continue;
            }
            if !report
                .actor_configurations
                .get(index)?
                .eq_ignore_ascii_case(&mech.designation)
                || mech.config.tonnage != actor.mech.spec.tonnage
            {
                return None;
            }
            let mut replacement = assembly::mech_from_config(
                bytes,
                &report.actor_chassis[index],
                &mech.config,
                &catalog,
                durability,
            )?;
            inherit_mission_spawn(&mut replacement, &actor.mech);
            mercs_sim::difficulty::apply_at_spawn(
                &mut replacement,
                difficulty,
                mercs_sim::difficulty::Standing::Other,
            );
            actor.mech = replacement;
            found = true;
        }
        if !found {
            return None;
        }
    }
    Some(())
}

/// **Pilot `p` seated in a design after the match is assembled** (protocol
/// 30, a net game's joiner flying his own Mechlab design): the Mech built
/// from `mech`'s configuration on `chassis` as the launch builds the
/// player's ([`apply_launch`]: its own armour what a repair restores, the
/// player's difficulty standing, where his Mech stands and its start-up),
/// with what the load gives every Mech after the launch (the weapons' pace,
/// the machine guns' rounds, the ADDONS beam) and what its world install
/// gave his chassis (a hovercraft's sideways drive), then his weapons' groups
/// and fire modes. The server seats it and every client builds the same
/// into its copies, so the prediction flies the Mech the server steps.
/// `false`, with nothing changed, when there is no such pilot or the
/// configuration does not build on the chassis.
pub fn seat_design(
    runtime: &mut MissionRuntime,
    bytes: &[u8],
    chassis: &str,
    p: usize,
    mech: &mercs_campaign::career::Mech,
    durability: f32,
) -> bool {
    let Some(placed) = runtime.pilots.get(p).map(|pilot| &pilot.mech) else {
        return false;
    };
    let Some(mut built) =
        assembly::mech_from_config(bytes, chassis, &mech.flown_config(), &catalog, durability)
    else {
        return false;
    };
    let levels = mech
        .repair_levels
        .unwrap_or_else(|| mercs_campaign::lab::repair_levels(&mech.config));
    built.undamaged = undamaged_from(&levels, &built.spec.sections, durability);
    inherit_mission_spawn(&mut built, placed);
    built.hover_strafe = placed.hover_strafe;
    built.strafe_command = placed.strafe_command;
    take_player_difficulty(&mut built, runtime);
    built.set_weapon_pace(runtime.weapon_pace);
    built.set_machine_gun_rounds(runtime.machine_gun_rounds);
    if runtime.weapon_pace == mercs_sim::weapons::WeaponPace::Ranged
        && let Some(beam) = mercs_addons::active().ok().and_then(|a| a.beam())
    {
        crate::assembly::beam_mech(&mut built, beam);
    }
    apply_weapon_sets(&mut built, mech);
    apply_damaged_parts(&mut built, mech);
    runtime.refit_pilot(p, built, mech.group_fire)
}

/// **A slot's design as the server told it** (protocol 30,
/// `mercs_net::msg::SlotDesign`): the Mech record the server derived, read
/// and seated in pilot `p` of this copy of the match as the server seated it
/// ([`seat_design`]), on the chassis its configuration names. The base
/// configuration it flies, or why it was not seated.
pub fn seat_told_design(
    runtime: &mut MissionRuntime,
    bytes: &[u8],
    p: usize,
    record: &[u8],
    durability: f32,
) -> Result<String, String> {
    let mech = mercs_campaign::save::decode_coop_mech_alone(record)
        .map_err(|e| format!("the server's design record: {e:?}"))?;
    let chassis = chassis_of(bytes, &mech.chassis_key, &mech.designation);
    if seat_design(runtime, bytes, &chassis, p, &mech, durability) {
        Ok(mech.designation)
    } else {
        Err(format!(
            "{} does not build on {chassis} for pilot {p}",
            mech.designation
        ))
    }
}

/// **A career Mech's weapon sets on its seated slots** (tester feedback item
/// 29, `RULE` 142): each slot whose weapon (by its equipment code) has a set
/// in [`mercs_campaign::career::Mech::weapon_sets`] takes it; every other
/// keeps the set of its mount's one group, which the configuration seated.
/// Read only under the rule that gives a weapon several groups.
pub fn apply_weapon_sets(
    seated: &mut mercs_sim::mech::MechState,
    mech: &mercs_campaign::career::Mech,
) {
    for slot in &mut seated.slots {
        if let Some(set) = mech.weapon_sets.get(&u32::from(slot.mount.equipment_code)) {
            slot.groups = *set;
        }
    }
}

/// **A career Mech's damaged weapons, out of action from the start** (ADR
/// 0336): in the state a critical hit leaves a weapon in, so it neither fires
/// nor is chosen, and the display lists it as destroyed. The damaged sinks,
/// jets and CASE are off the configuration it is built from
/// ([`mercs_campaign::career::Mech::flown_config`]).
pub fn apply_damaged_parts(
    seated: &mut mercs_sim::mech::MechState,
    mech: &mercs_campaign::career::Mech,
) {
    for slot in &mut seated.slots {
        if mech.damaged_parts.contains(&slot.mount.equipment_code) {
            slot.destroyed = true;
        }
    }
}
