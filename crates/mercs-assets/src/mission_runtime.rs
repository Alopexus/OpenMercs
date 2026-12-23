//! Assembling a [`MissionRuntime`] from original assets.
//!
//! Specified by
//! [ADR 0009](../../../docs/decisions/0009-mission-aggregate-ownership.md), which
//! puts the aggregate in `mercs-sim` and this — turning archive bytes into a
//! populated one — here. `mercs-sim` depends on nothing, so it cannot read an
//! archive; this crate already bridges the two in [`crate::chassis`] and
//! [`crate::groups`], and this is the same bridge at mission scale.
//!
//! **What is not here: choosing which mission.** A caller supplies the closure it
//! wants assembled. Picking one is a caller's business — the soak picks the scene
//! with the most populated groups, which is a soak's reason and not a general one.
//!
//! Nothing here decides a stand-in either. The weapon catalog arrives as a
//! closure and [`StandIns`] arrives from the caller, so the quantities this
//! project has not recovered stay visible at the call site rather than being
//! buried in an assembler.

use std::collections::BTreeMap;

use mercs_formats::{bwd, bwd_graph, bwd_scene, mek, mtbl, prj_directory, star};
use mercs_sim::ai::{ActorAllegiance, SPAWN_RULE_PROFILE, TargetFamily, TargetHandle};
use mercs_sim::formation::{GroupPlacement, MemberPlacement};
use mercs_sim::mech::MechState;
use mercs_sim::mission::MissionState;
use mercs_sim::mission_runtime::{AiActor, MissionRuntime, StandIns};
use mercs_sim::movement::{ClassicGravity, PowerState, Vector3};
use mercs_sim::objectives::Observer;
use mercs_sim::projectiles::ProjectilePool;
use mercs_sim::sensors::ContactFlags;
use mercs_sim::targets::BoundTargets;

use crate::chassis::WeaponCatalog;
use crate::groups::GroupAssembly;
use crate::instantiate::{self, PlacedTarget};
use crate::scene;
use crate::{chassis, mission as mission_assets};

/// One closure's resources, as `(authored name, bytes)` in ingest order.
pub type Closure = [(String, Vec<u8>)];

/// Every `BWD` resource in the archive, keyed by folded name.
///
/// The fold is `bwd_graph`'s, because that is the form a reference inside a `BWD`
/// is written in and therefore the form a closure walk resolves against.
#[must_use]
pub fn bwd_resources(archive: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let Ok(group) = prj_directory::parse_group(archive, "BWD") else {
        return BTreeMap::new();
    };
    let by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> = group
        .resources
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();
    let mut resources = BTreeMap::new();
    for symbol in &group.symbols {
        let Some(entry) = by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(archive, entry) else {
            continue;
        };
        resources.insert(bwd_graph::fold_name(&symbol.name), content.to_vec());
    }
    resources
}

/// The resource closure of one scene, in the order the graph walk visits it.
///
/// Ingest order matters: registration order across the closure is what assigns
/// world handles, so two callers that disagree about it disagree about which
/// actor is which.
#[must_use]
pub fn closure_of(resources: &BTreeMap<String, Vec<u8>>, scene: &str) -> Vec<(String, Vec<u8>)> {
    bwd_graph::build(scene, |wanted| resources.get(wanted).cloned())
        .visits
        .iter()
        .filter_map(|visit| {
            resources
                .get(&visit.folded_name)
                .map(|bytes| (visit.authored_name.clone(), bytes.clone()))
        })
        .collect()
}

/// Scenes that carry a `STAR` chunk, which is what makes one a candidate mission.
#[must_use]
pub fn mission_scenes(resources: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    resources
        .iter()
        .filter(|(_, resource)| {
            bwd::parse(resource)
                .is_ok_and(|file| file.chunks.iter().any(|chunk| chunk.tag == "STAR"))
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// One chassis and configuration the archive's own spawns pair together.
///
/// **Authored pairs only.** A `BWD` chassis carries the geometry and a `MEK`
/// carries the loadout, and nothing in either names the other — the pairing lives
/// in the spawn records, so this is read out of them rather than guessed from the
/// names. `timbrwlf` flies `tbr00std` because a mission says so.
#[derive(Debug, Clone)]
pub struct SpawnableMech {
    /// The `BWD` chassis resource: geometry, collision extents, fire origins.
    pub chassis: String,
    /// The `MEK` configuration: tonnage, engine, jump rating, loadout, armour.
    pub configuration: String,
    /// What the configuration calls itself.
    pub display_name: String,
    pub tonnage: i32,
    /// The authored jump rating. Zero is a chassis with no jump jets, which is
    /// most of them.
    pub jump: i32,
    /// How many spawns across the archive use this pair. Zero for a
    /// profile variant inheriting its base configuration's pairing.
    pub spawns: usize,
}

/// Every chassis/configuration pair any mission in the archive spawns a Mech
/// from, in configuration order.
///
/// **For a caller choosing what to fly**, which is the one thing a mission
/// assembler deliberately does not do: a scene names the player's Mech and this
/// is how a harness offers a different one without inventing a pairing. It walks
/// every scene's spawn table, so it is a whole-archive sweep and wants calling
/// once.
///
/// Non-Mech classes are dropped, on the same `actor_class != 1` test
/// [`actor_mechs`] uses — the archive spawns aircraft, turrets and buildings
/// through the same records.
#[must_use]
pub fn spawnable_mechs(archive: &[u8]) -> Vec<SpawnableMech> {
    let resources = bwd_resources(archive);
    let mut counted: BTreeMap<(String, String), usize> = BTreeMap::new();
    for scene in mission_scenes(&resources) {
        let closure = closure_of(&resources, &scene);
        if closure.is_empty() {
            continue;
        }
        for member in &crate::groups::assemble(&closure, |_| None).members {
            *counted
                .entry((
                    member.chassis_resource.to_ascii_lowercase(),
                    member.configuration.to_ascii_lowercase(),
                ))
                .or_default() += 1;
        }
    }

    let (Ok(bwd_group), Ok(mek_group), Ok(mgeo_group)) = (
        prj_directory::parse_group(archive, "BWD"),
        prj_directory::parse_group(archive, "MEK"),
        prj_directory::parse_group(archive, "MGEO"),
    ) else {
        return Vec::new();
    };
    let definitions = model_definitions(archive, &mgeo_group);

    let mut out = Vec::new();
    for ((chassis, configuration), spawns) in counted {
        let (Some(actor), Some(config)) = (
            actor_data(archive, &bwd_group, &chassis, &definitions),
            mek_config(archive, &mek_group, &configuration),
        ) else {
            continue;
        };
        if actor.actor_class != 1 || config.weapons.is_empty() {
            continue;
        }
        out.push(SpawnableMech {
            chassis,
            display_name: config.display_name.clone(),
            tonnage: config.tonnage,
            jump: config.jump,
            configuration,
            spawns,
        });
    }
    // Only reuse chassis/configuration pairs actually flown by this archive.
    if let Ok(profile) = mercs_addons::active() {
        for (alias, variant) in profile.variants() {
            if resource_named(&mek_group, alias).is_some() {
                continue;
            }
            let Some(config) = mek_config(archive, &mek_group, alias) else {
                continue;
            };
            let pairs: Vec<_> = out
                .iter()
                .filter(|m| m.configuration == variant.base())
                .map(|m| SpawnableMech {
                    chassis: m.chassis.clone(),
                    configuration: alias.to_owned(),
                    display_name: config.display_name.clone(),
                    tonnage: config.tonnage,
                    jump: config.jump,
                    spawns: 0,
                })
                .collect();
            out.extend(pairs);
        }
    }
    out.sort_by(|a, b| a.configuration.cmp(&b.configuration));
    out
}

/// Build one Mech from a named chassis and configuration.
///
/// The caller is expected to have taken the pair from [`spawnable_mechs`], which
/// is what keeps the geometry and the loadout ones the archive actually puts
/// together. Answers `None` when either name is absent, when the pair does not
/// decode, or when it is not a Mech.
pub fn mech_from_pair<C: WeaponCatalog>(
    archive: &[u8],
    chassis: &str,
    configuration: &str,
    catalog: &C,
    durability_scale: f32,
) -> Option<MechState> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let mek_group = prj_directory::parse_group(archive, "MEK").ok()?;
    let mgeo_group = prj_directory::parse_group(archive, "MGEO").ok()?;
    let definitions = model_definitions(archive, &mgeo_group);

    let actor = actor_data(archive, &bwd_group, chassis, &definitions)?;
    let config = mek_config(archive, &mek_group, configuration)?;
    if actor.actor_class != 1 || config.weapons.is_empty() {
        return None;
    }
    let (mut spec, _) = chassis::from_mek(&config, catalog, actor).ok()?;
    mercs_sim::mech::scale_durability(&mut spec, durability_scale);
    Some(with_walk_cycle(
        with_ammunition_loads(MechState::new(spec, ClassicGravity::default()), &config),
        archive,
        chassis,
    ))
}

/// **A chassis's authored actor data** by its resource name: its actor
/// class, torso-pan limit, and the collision radius and vertical extent the
/// sweeps measure it by. `None` where the archive does not name it or it
/// does not decode.
#[must_use]
pub fn chassis_actor_data(archive: &[u8], chassis: &str) -> Option<chassis::ChassisActorData> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let mgeo_group = prj_directory::parse_group(archive, "MGEO").ok()?;
    let definitions = model_definitions(archive, &mgeo_group);
    actor_data(archive, &bwd_group, chassis, &definitions)
}

/// A Mech from a configuration in hand rather than a resource name: the
/// campaign's owned Mech, damage and customisation included, on the
/// chassis resource it stands on. As [`mech_from_pair`], with the
/// configuration supplied.
pub fn mech_from_config<C: WeaponCatalog>(
    archive: &[u8],
    chassis: &str,
    config: &mek::MekConfig,
    catalog: &C,
    durability_scale: f32,
) -> Option<MechState> {
    built_from_config(archive, chassis, config, catalog, durability_scale, 1)
}

/// **[`mech_from_config`] for a raw class 2 craft**: a hired aerotech's
/// fighter (`RULE` 149). `None` for a chassis of any other class.
#[must_use]
pub fn fighter_from_config<C: WeaponCatalog>(
    archive: &[u8],
    chassis: &str,
    config: &mek::MekConfig,
    catalog: &C,
    durability_scale: f32,
) -> Option<MechState> {
    built_from_config(archive, chassis, config, catalog, durability_scale, 2)
}

/// A chassis of raw class `class` with `config` on it.
fn built_from_config<C: WeaponCatalog>(
    archive: &[u8],
    chassis: &str,
    config: &mek::MekConfig,
    catalog: &C,
    durability_scale: f32,
    class: i32,
) -> Option<MechState> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let mgeo_group = prj_directory::parse_group(archive, "MGEO").ok()?;
    let definitions = model_definitions(archive, &mgeo_group);
    let actor = actor_data(archive, &bwd_group, chassis, &definitions)?;
    if actor.actor_class != class {
        return None;
    }
    let (mut spec, _) = chassis::from_mek(config, catalog, actor).ok()?;
    mercs_sim::mech::scale_durability(&mut spec, durability_scale);
    Some(with_walk_cycle(
        with_ammunition_loads(MechState::new(spec, ClassicGravity::default()), config),
        archive,
        chassis,
    ))
}

/// The closure's mission tables in star order, the order [`assemble`]
/// builds the specification's stars in, for a caller that wants what the
/// tables carry and the runtime does not: the objectives' text.
#[must_use]
pub fn mission_tables(closure: &Closure) -> Vec<mtbl::MissionTable> {
    let mut tables: BTreeMap<i32, mtbl::MissionTable> = BTreeMap::new();
    for (_, resource) in closure {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "MTBL" {
                continue;
            }
            let Ok(chunk_bytes) = bwd::chunk_bytes(resource, chunk) else {
                continue;
            };
            if let Ok(table) = mtbl::parse(chunk_bytes) {
                tables.insert(table.group_index, table);
            }
        }
    }
    tables.into_values().collect()
}

/// The `MGEO` model definitions, by upper-case symbol.
///
/// Its own function because three readers want it and building it twice inside
/// one call is the whole `MGEO` group walked twice.
fn model_definitions(
    archive: &[u8],
    mgeo_group: &prj_directory::PrjGroupIndex,
) -> BTreeMap<String, mercs_formats::mgeo::MgeoRecord> {
    let mut definitions = BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        let Some(entry) = mgeo_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(archive, entry) else {
            continue;
        };
        if let Some(record) = chassis::model_definition(content) {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    definitions
}

fn resource_named<'a>(
    group: &'a prj_directory::PrjGroupIndex,
    name: &str,
) -> Option<&'a prj_directory::PrjResourceEntry> {
    let id = group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
        .map(|s| s.resource_id)?;
    group.resources.iter().find(|e| e.id == id)
}

/// **The chassis's walk cycle as the simulation steps it** (`RULE` 130,
/// ADR 0256): its `ANIM` keys and its period on `TSK` binding 0
/// ([`crate::chassis_animation::animation`]); none for a chassis whose
/// resource has no reverse node or that binds no animation. **And whether
/// the chassis is a Clan design** ([`chassis::is_clan`]), which its MASC's
/// mark asks (`RULE` 148).
fn with_walk_cycle(mut mech: MechState, archive: &[u8], chassis: &str) -> MechState {
    mech.clan = chassis::is_clan(chassis);
    mech.gait_cycle = crate::chassis_animation::animation(archive, chassis)
        .and_then(|cycle| mercs_sim::animation::GaitCycle::new(cycle.keys, cycle.period));
    mech
}

fn actor_data(
    archive: &[u8],
    bwd_group: &prj_directory::PrjGroupIndex,
    chassis_name: &str,
    definitions: &BTreeMap<String, mercs_formats::mgeo::MgeoRecord>,
) -> Option<chassis::ChassisActorData> {
    let entry = resource_named(bwd_group, chassis_name)?;
    let content = prj_directory::resource_content(archive, entry).ok()?;
    chassis::actor_data_from_bwd(content, &|name: &str| {
        definitions.get(&name.to_ascii_uppercase()).copied()
    })
    .ok()
}

/// **A configuration as the archive authors it**, by its resource name:
/// the undamaged record a career Mech's repair restores when the career
/// holds no levels of its own (the shell's repair reference does the same).
#[must_use]
pub fn authored_config(archive: &[u8], configuration: &str) -> Option<mek::MekConfig> {
    let mek_group = prj_directory::parse_group(archive, "MEK").ok()?;
    mek_config(archive, &mek_group, configuration)
}

fn mek_config(
    archive: &[u8],
    mek_group: &prj_directory::PrjGroupIndex,
    configuration: &str,
) -> Option<mek::MekConfig> {
    let read = |name| {
        let entry = resource_named(mek_group, name)?;
        let content = prj_directory::resource_content(archive, entry).ok()?;
        mek::parse(content).ok()
    };
    if let Some(variant) = mercs_addons::active()
        .ok()
        .and_then(|a| a.variant(configuration))
        && resource_named(mek_group, configuration).is_none()
    {
        return variant.apply(read(variant.base())?);
    }
    read(configuration)
}

/// The player's Mech, and which group ends the mission.
#[derive(Debug, Clone)]
pub struct PlayerMech {
    pub mech: MechState,
    /// The group the player's spawn belongs to.
    ///
    /// **This is what ends the mission**, and it is carried rather than dropped: a
    /// mission that waited for every group to resolve would never finish.
    pub group: u8,
    pub chassis_resource: String,
    pub configuration: String,
}

/// What assembly found, for a caller that wants to report or assert on it.
///
/// Returned rather than printed. An assembler that logs is one a test cannot
/// check and a client cannot quieten.
#[derive(Debug, Clone, PartialEq)]
pub struct AssemblyReport {
    pub tables: usize,
    pub stars: usize,
    /// Whether the mission-table read produced no anomalies.
    pub tables_clean: bool,
    pub markers_live: usize,
    pub actors_live: usize,
    pub refused: usize,
    pub unplaced: usize,
    /// Handles bound across every objective of every star.
    pub bound_handles: usize,
    /// Stars whose asking group has a resolvable formation anchor.
    pub anchors_resolved: usize,
    pub player_group: u8,
    pub player_chassis: String,
    pub player_configuration: String,
    /// **Every pilot's chassis resource** (phase 2), `[p]` pilot `p`'s:
    /// `[0]` is [`Self::player_chassis`], and single player seats one.
    pub pilot_chassis: Vec<String>,
    /// The chassis resource each placed actor was spawned from, parallel to the
    /// runtime's `actors`. Empty where the spawn named nothing resolvable.
    ///
    /// Carried in the report rather than on the runtime because it is a *name*: a
    /// client wants it to load a model, and `mercs-sim` has no business knowing
    /// that archive resources have names.
    pub actor_chassis: Vec<String>,
    /// What the HUD calls each placed actor: the spawn record's `+0x36`
    /// label, parallel to `actor_chassis`. Empty where the record authored
    /// none, which the readout draws as `Mech`.
    pub actor_labels: Vec<String>,
    /// **Who is flying it**: the spawn record's `+0x4C`, parallel to
    /// `actor_labels`, and the actor's `+0x126` at run time.
    ///
    /// The target readout draws **both** names — `0x10065B20` pushes `+0x126`
    /// through the same text call `0x10065DCD` pushes `+0x110` through, and it
    /// does it first — so a pilot is a line of the readout and not a field the
    /// original merely carries. This project drew only the unit name until
    /// 2026-09-12.
    ///
    /// **Empty in 239 of the 469 shipped records**, which is the reason the
    /// readout can draw nothing here and why an empty one is not a fault: half
    /// the archive's actors have no pilot authored.
    pub actor_pilots: Vec<String>,
    /// **Each placed actor's `MEK` configuration** (the spawn record's
    /// `+0x2D`), parallel to `actor_chassis`: what the Enhanced HUD keys a
    /// Mech's designation on, with its weapons. Empty where the spawn named
    /// none.
    pub actor_configurations: Vec<String>,
    /// **The player's group as a later member would join it**: its placement,
    /// rebased formation and appended count. The campaign's lance mates are
    /// seated through this, in the slots after the group's authored members.
    /// See [`crate::groups::JoiningFormation`].
    pub player_formation: Option<crate::groups::JoiningFormation>,
    /// Static world objects placed, in the order they were instantiated.
    ///
    /// Carried for the same reason as `actor_chassis` and used the same way: it
    /// names the *geometry* each contact stands on, which is what a caller needs
    /// to measure the extent the identification range is built from.
    pub statics: Vec<PlacedStatic>,
    /// Static registrations whose `GT\0\0` record named a placement this closure
    /// does not resolve, and which were therefore not placed.
    ///
    /// Zero across the shipped archive. It is reported rather than asserted here
    /// because a modified archive is allowed to be wrong and an assembler is not
    /// the place to decide that.
    pub statics_unresolved: usize,
    /// **Every handle the closure registered, by its upper-cased key**, with
    /// its normalised kind mask: what a record keyed so would bind (wave 5's
    /// G13, so a record whose key names a resource the scene does not
    /// include can be bound to the one it does; `mercs_sim::unbound_targets`).
    pub registrations: BTreeMap<String, Vec<(TargetHandle, u32)>>,
}

/// One placed static world object, and the placement that gives it a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedStatic {
    /// The handle its contact received.
    ///
    /// **Carried rather than left to positional pairing**, because the static
    /// namespace can refuse an entry when it is full and one refusal would shift
    /// every later pairing by one — an extent measured from the wrong building,
    /// with nothing in either list to say so. This is the same rule the actor
    /// spawns follow through `per_entry`.
    pub handle: TargetHandle,
    /// The resource whose `GT\0\0` record produced it, upper-cased.
    pub resource: String,
    /// That record's own chunk offset, which is what identifies it within the
    /// resource — an offset is unique in a resource and not across a closure.
    pub chunk_offset: u64,
    /// The authored instance key of the placement it stands on. Not rebased; see
    /// [`bwd::StaticObjectRecord::placement_key`].
    pub placement_key: i16,
    /// The authored instance key of its **destroyed form**, `GT +0x0A`, or
    /// negative for none: the loader hides that placement (`0x1005F27B`) and
    /// the removal shows it in place of the standing one (`0x1005F301`).
    /// See `docs/formats/bwd-contact-records.md`.
    pub destroyed_placement_key: i16,
    /// Its hit points, `GT +0x18`; zero for one that cannot be damaged.
    pub hit_points: i32,
    /// The description the record carries, which is what a player is shown:
    /// `GT +0x20`, static-contact `+0x14`, the target readout's name line
    /// (`0x10065CD2`).
    pub name: String,
    /// **What it carries**, `GT +0x36`, static-contact `+0x2A`: the text an
    /// inspection puts in the target readout for two seconds (`0x10065AE8`).
    /// Empty in 1,680 of the 1,826 shipped records, which the readout draws
    /// as `Contents unknown`.
    pub contents: String,
}

/// Where each placement in one resource stands, keyed by its **authored**
/// instance key.
///
/// Authored rather than rebased, because that is what a `GT\0\0` record stores:
/// the `MON\0` namespace base is added by the resolver and the record predates it.
/// A key that two placements in one resource share would be a defect in the
/// archive rather than a case to resolve by precedence, so the first wins and the
/// caller sees a static that did not place rather than one placed at the wrong
/// building.
///
/// **Takes the resolution rather than the bytes**, because a resource's
/// placements depend on the `BLKX` accumulator standing when its `INCL` was read
/// and that is a property of the closure walk and not of the resource. 224 of the
/// archive's `GT\0\0` chunks sit inside a resource an include places, so resolving
/// one here from the compiled default would stand those contacts at the world
/// origin while the buildings they belong to were drawn inside the compound. See
/// [`scene::resolve_closure`].
fn static_placement_origins(resolved: &bwd_scene::SceneResolution) -> BTreeMap<i16, [f32; 3]> {
    let origins = scene::placement_origins(resolved, scene::SCENE_BASIS);
    let mut by_key = BTreeMap::new();
    for placement in &resolved.placements {
        let Some(Some(origin)) = origins.get(placement.index) else {
            continue;
        };
        by_key
            .entry(placement.record.authored_instance_key)
            .or_insert(*origin);
    }
    by_key
}

/// Build a Mech for **every** spawn whose authored pair resolves.
///
/// Returned in `assembly.members` order, each carrying the member index it came
/// from so a caller can join it back to a placement and a world handle. A spawn
/// whose chassis or configuration does not resolve is absent rather than
/// substituted.
pub fn actor_mechs<C: WeaponCatalog>(
    archive: &[u8],
    assembly: &GroupAssembly,
    catalog: &C,
    durability_scale: f32,
) -> Vec<SpawnedMech> {
    let Ok(bwd_group) = prj_directory::parse_group(archive, "BWD") else {
        return Vec::new();
    };
    let Ok(mek_group) = prj_directory::parse_group(archive, "MEK") else {
        return Vec::new();
    };
    let Ok(mgeo_group) = prj_directory::parse_group(archive, "MGEO") else {
        return Vec::new();
    };

    let mut definitions = BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        let Some(entry) = mgeo_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(archive, entry) else {
            continue;
        };
        if let Some(record) = chassis::model_definition(content) {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    let mut built = Vec::new();
    for (member_index, member) in assembly.members.iter().enumerate() {
        let Some(bwd_id) = bwd_group
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&member.chassis_resource))
            .map(|s| s.resource_id)
        else {
            continue;
        };
        let Some(bwd_entry) = bwd_group.resources.iter().find(|e| e.id == bwd_id) else {
            continue;
        };
        let Ok(bwd_content) = prj_directory::resource_content(archive, bwd_entry) else {
            continue;
        };
        let (Some(config), Ok(actor)) = (
            mek_config(archive, &mek_group, &member.configuration),
            chassis::actor_data_from_bwd(bwd_content, &lookup),
        ) else {
            continue;
        };
        // Every authored class is built. Class 1 is every Mech, confirmed
        // against the archive; class 3 every emplacement, which `MechState`
        // runs through its own arm; classes 2, 4, 5 and 8 share the Mech's
        // callback family and differ in their vertical rule and reverse
        // coupling. Classes 6 and 7 author no chassis. See
        // `docs/behavior/non-mech-movement-classes.md` and
        // `docs/behavior/class-3-emplacements.md`.
        if !matches!(actor.actor_class, 1..=5 | 8) || config.weapons.is_empty() {
            continue;
        }
        if let Ok((mut spec, _)) = chassis::from_mek(&config, catalog, actor) {
            // **The balance lever, applied to the built spec** and not to the
            // converter: `from_mek` keeps producing what the `MEK` authored.
            // See `mercs_sim::mission_runtime::StandIns::durability_scale`
            // and ADR 0014.
            mercs_sim::mech::scale_durability(&mut spec, durability_scale);
            built.push(SpawnedMech {
                mech: with_walk_cycle(
                    with_ammunition_loads(MechState::new(spec, ClassicGravity::default()), &config),
                    archive,
                    &member.chassis_resource,
                ),
                member_index,
                group: member.group_index,
                chassis_resource: member.chassis_resource.clone(),
                configuration: member.configuration.clone(),
            });
        }
    }
    built
}

/// A Mech built for one spawn.
#[derive(Debug, Clone)]
pub struct SpawnedMech {
    pub mech: MechState,
    /// Index into `assembly.members`.
    pub member_index: usize,
    pub group: u8,
    pub chassis_resource: String,
    pub configuration: String,
}

/// Build the player's Mech from the first spawn whose authored pair resolves.
///
/// The pair is the spawn's own: a chassis `BWD` and a `MEK` configuration, both
/// named by the spawn record rather than inferred from a name prefix.
pub fn player_mech<C: WeaponCatalog>(
    archive: &[u8],
    assembly: &GroupAssembly,
    catalog: &C,
    durability_scale: f32,
) -> Option<PlayerMech> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let mek_group = prj_directory::parse_group(archive, "MEK").ok()?;
    let mgeo_group = prj_directory::parse_group(archive, "MGEO").ok()?;

    let mut definitions = BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        let entry = mgeo_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)?;
        let Ok(content) = prj_directory::resource_content(archive, entry) else {
            continue;
        };
        if let Some(record) = chassis::model_definition(content) {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    for member in &assembly.members {
        let bwd_id = bwd_group
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&member.chassis_resource))
            .map(|s| s.resource_id)?;
        let Some(bwd_entry) = bwd_group.resources.iter().find(|e| e.id == bwd_id) else {
            continue;
        };
        let Ok(bwd_content) = prj_directory::resource_content(archive, bwd_entry) else {
            continue;
        };
        let (Some(config), Ok(actor)) = (
            mek_config(archive, &mek_group, &member.configuration),
            chassis::actor_data_from_bwd(bwd_content, &lookup),
        ) else {
            continue;
        };
        // Class 1 is every Mech, confirmed against the archive — see
        // `docs/behavior/non-mech-movement-classes.md`.
        if actor.actor_class != 1 || config.weapons.is_empty() {
            continue;
        }
        if let Ok((mut spec, _)) = chassis::from_mek(&config, catalog, actor) {
            mercs_sim::mech::scale_durability(&mut spec, durability_scale);
            return Some(PlayerMech {
                mech: with_walk_cycle(
                    with_ammunition_loads(MechState::new(spec, ClassicGravity::default()), &config),
                    archive,
                    &member.chassis_resource,
                ),
                group: member.group_index,
                chassis_resource: member.chassis_resource.clone(),
                configuration: member.configuration.clone(),
            });
        }
    }
    None
}

/// `sol1scn1`'s three champions' markers, in the resource `name`, where the
/// DOS release has them under `RULE` 154 (`mercs_sim::arena_starts`): the
/// position alone, as authored, before the resource's own placement.
fn set_arena_starts(
    rule: mercs_sim::arena_starts::ArenaStarts,
    name: &str,
    records: &mut [bwd::NavigationMarkerRecord],
) {
    if let Some([x, y, z]) = mercs_sim::arena_starts::position(rule, name) {
        for record in records {
            record.position_x = x;
            record.position_y = y;
            record.position_z = z;
        }
    }
}

/// Assemble a runnable mission from one scene's closure.
///
/// Returns `None` only when no spawn in the closure names a buildable Mech, since
/// a mission with no player has no group whose resolution can end it.
/// What a scene's closure authors about its world, or the compiled defaults.
///
/// **One `PLNT` per closure**, measured across the whole archive: sixty-eight
/// resources carry the record, one per map, and every mission scene's closure
/// contains exactly one of them. A closure with none — which no shipped scene is —
/// gets what the module's `.data` is compiled with, which is the honest fallback
/// rather than a stand-in.
///
/// Both fields are dead-on-shipped-data in the same way: every one of the
/// sixty-eight records overwrites both, so a reimplementation that takes the
/// compiled values is using numbers the original never runs with.
///
/// See `docs/formats/bwd-environment-records.md` for the record and for the
/// authored distributions.
/// **Whether a life-support critical kills on this map**, from the closure's
/// own `PLNT +0x38`.
///
/// Read apart from [`planet_environment`] because it is a simulation rule
/// rather than a world constant, and because its polarity is a negation — see
/// [`mercs_formats::bwd::PlanetRecord::life_support_critical_is_fatal`]. A
/// closure with no `PLNT` gets `false`, which is what every shipped record
/// authors anyway.
#[must_use]
pub fn planet_life_support_is_fatal(closure: &Closure) -> bool {
    closure
        .iter()
        .find_map(|(_, resource)| bwd::parse_planet(resource))
        .is_some_and(|planet| planet.life_support_critical_is_fatal())
}

/// **The map's slope limit**, from the closure's own `PLNT +0x34`
/// (`mercs_sim::slope_pull::slope_limit`: scaled where positive, else the
/// compiled 0.125), for the drive's slope pull (`RULE` 99, ADR 0174). A
/// closure with no `PLNT` keeps the compiled limit.
#[must_use]
pub fn planet_slope_limit(closure: &Closure) -> f32 {
    mercs_sim::slope_pull::slope_limit(
        closure
            .iter()
            .find_map(|(_, resource)| bwd::parse_planet(resource))
            .map_or(0, |planet| planet.slope_limit),
    )
}

#[must_use]
pub fn planet_environment(closure: &Closure) -> (ClassicGravity, f32) {
    closure
        .iter()
        .find_map(|(_, resource)| bwd::parse_planet(resource))
        .map_or(
            (
                ClassicGravity::default(),
                mercs_sim::movement::CLIMB_CORRECTION_DIVISOR,
            ),
            |planet| {
                // The store is guarded on the field being positive, so a
                // non-positive one leaves the compiled divisor standing.
                let divisor = if planet.climb_divisor > 0 {
                    planet.climb_divisor as f32
                } else {
                    mercs_sim::movement::CLIMB_CORRECTION_DIVISOR
                };
                (
                    ClassicGravity::from_authored(planet.gravity_multiplier),
                    divisor,
                )
            },
        )
}

pub fn assemble<C: WeaponCatalog>(
    archive: &[u8],
    closure: &Closure,
    assembly: &GroupAssembly,
    catalog: &C,
    stand_ins: StandIns,
) -> Option<(MissionRuntime, AssemblyReport)> {
    assemble_pilots(archive, closure, assembly, catalog, stand_ins, 1)
}

/// **A mission with `pilots` pilots** (phase 2's commit 6): [`assemble`],
/// with the first `pilots` spawns that are Mechs, in spawn order, each a
/// pilot's, pilot 0 the first as single player's one player is. Each is
/// marked the player on his world actor, his group's actors take him as
/// their leader, his armour and cooling are the player's standing, he
/// starts where his group placed him, and only an actor of no pilot's group
/// engages at will. The mission's star and the lance are pilot 0's group's
/// (the census's D12 and D7, its recommendations). `None` when the scene
/// has fewer Mech spawns than pilots: a net game places every pilot or
/// refuses (D10).
pub fn assemble_pilots<C: WeaponCatalog>(
    archive: &[u8],
    closure: &Closure,
    assembly: &GroupAssembly,
    catalog: &C,
    stand_ins: StandIns,
    pilots: usize,
) -> Option<(MissionRuntime, AssemblyReport)> {
    let seats = vec![Occupant::Pilot; pilots.max(1)];
    assemble_seats(archive, closure, assembly, catalog, stand_ins, &seats)
}

/// **Who sits in one of a match's seats** (phase 2): a pilot, or a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupant {
    /// A pilot, seated as [`assemble_pilots`] seats one.
    Pilot,
    /// **A bot** (the census's D11, its recommendation): an AI actor
    /// standing in the seat, every AI law already its own.
    Bot,
}

/// **[`assemble_pilots`] with each seat's occupant** (phase 2's D11): the
/// scene's Mech spawns in spawn order, one per seat. A pilot's spawn is
/// seated as [`assemble_pilots`] seats one, pilot 0 the first pilot's; a
/// bot's stays the AI actor it is, standing where its group placed it (the
/// seat's start), engaging at will whatever group it is in, and is listed
/// in `MissionRuntime::bots` in seat order, so it scores as a pilot does.
/// `None` when the scene has fewer Mech spawns than seats, or no seat is a
/// pilot's.
pub fn assemble_seats<C: WeaponCatalog>(
    archive: &[u8],
    closure: &Closure,
    assembly: &GroupAssembly,
    catalog: &C,
    stand_ins: StandIns,
    seats: &[Occupant],
) -> Option<(MissionRuntime, AssemblyReport)> {
    let resolutions = scene::resolve_closure(closure);
    // Markers and mission tables, gathered across the closure. The marker join is
    // by chunk offset rather than by order, because an offset is what a
    // registration carries.
    let mut markers: BTreeMap<String, Vec<bwd::NavigationMarkerRecord>> = BTreeMap::new();
    let mut tables: BTreeMap<i32, mtbl::MissionTable> = BTreeMap::new();
    for ((name, resource), resolved) in closure.iter().zip(&resolutions) {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        if let Ok(mut records) = bwd::navigation_markers(resource, &file) {
            set_arena_starts(assembly.arena_starts, name, &mut records);
            if let Some(resolution) = &resolved.resolution {
                scene::transform_markers(&mut records, resolution);
            }
            let by_offset: BTreeMap<u64, _> = records
                .iter()
                .map(|record| (record.chunk_offset, record.clone()))
                .collect();
            for (key, registration) in mission_assets::registrations_from_bwd(resource, name) {
                if registration.family != mercs_sim::targets::Family::NavigationMarker {
                    continue;
                }
                if let Some(record) = by_offset.get(&registration.chunk_offset) {
                    markers
                        .entry(key.to_ascii_uppercase())
                        .or_default()
                        .push(record.clone());
                }
            }
        }
        for chunk in &file.chunks {
            if chunk.tag != "MTBL" {
                continue;
            }
            let Ok(chunk_bytes) = bwd::chunk_bytes(resource, chunk) else {
                continue;
            };
            if let Ok(table) = mtbl::parse(chunk_bytes) {
                tables.insert(table.group_index, table);
            }
        }
    }

    let table_list: Vec<mtbl::MissionTable> = tables.values().cloned().collect();
    let (spec, table_report) = mission_assets::mission_from_tables(&table_list);
    let objective_keys: Vec<mission_assets::ObjectiveKeys> = table_list
        .iter()
        .map(mission_assets::keys_from_mtbl)
        .collect();

    // Place every group at the marker its objective zero binds. A group with no
    // bound marker is placed at the origin, which is what the original does.
    // **lut1scn1's Boom groups** stand at their bait's position under `RULE`
    // 146's DOS placement (`mercs_sim::trap_markers`), their own markers'
    // headings kept; at their own markers under both Windows releases'. Under
    // the columns' rule their nukes deal the sweep alone: the groups are
    // named to the runtime by the marker that makes them the trap's.
    let mut placement_by_spawn: BTreeMap<(String, u64), MemberPlacement> = BTreeMap::new();
    // The group and side each spawn belongs to. An actor instantiated without an
    // allegiance is invisible to every AI search, so the `STAR` record's answer has
    // to reach the world object rather than stopping at the assembly.
    let mut side_by_spawn: BTreeMap<(String, u64), (u32, Option<ActorAllegiance>)> =
        BTreeMap::new();
    let allegiance_by_group: BTreeMap<u8, Option<ActorAllegiance>> = assembly
        .groups
        .iter()
        .map(|group| {
            let allegiance = group.allegiance.and_then(|side| match side {
                star::StarAllegiance::PlayerAligned => Some(ActorAllegiance::PlayerAligned),
                star::StarAllegiance::Opposing => Some(ActorAllegiance::Opposing),
                star::StarAllegiance::Neutral => Some(ActorAllegiance::Neutral),
                // A value the `STAR` reader could not name is not a side, and
                // guessing one would put an actor on a team the archive never
                // assigned it to.
                star::StarAllegiance::Unknown(_) => None,
            });
            (group.index, allegiance)
        })
        .collect();
    let mut actors = Vec::new();
    let mut actor_spawns: Vec<(String, u64)> = Vec::new();
    // The `assembly.members` index each placed actor came from, so a Mech built
    // for that spawn joins back to this placement and its world handle.
    let mut actor_members: Vec<usize> = Vec::new();
    // Each group's placement, kept for a member that joins after assembly.
    let mut group_placements: BTreeMap<u8, GroupPlacement> = BTreeMap::new();
    let mut sweep_only_nuke_groups: Vec<u8> = Vec::new();
    for group in assembly.groups.iter().filter(|g| !g.members.is_empty()) {
        let placement = tables
            .get(&i32::from(group.index))
            .and_then(|table| mission_assets::keys_from_mtbl(table).keys.first().cloned())
            .filter(|key| mission_assets::key_binds(key))
            .and_then(|key| {
                if mercs_sim::trap_markers::sweep_only_group(assembly.trap_markers, &key) {
                    sweep_only_nuke_groups.push(group.index);
                }
                let own = markers.get(&key.to_ascii_uppercase())?.first()?.clone();
                // The DOS release's marker is the Boom group's own, its heading
                // and all, at its bait's position.
                let at = mercs_sim::trap_markers::position_key(assembly.trap_markers, &key);
                Some(
                    match markers
                        .get(&at.to_ascii_uppercase())
                        .and_then(|r| r.first())
                    {
                        Some(bait) if !at.eq_ignore_ascii_case(&key) => {
                            bwd::NavigationMarkerRecord {
                                position_x: bait.position_x,
                                position_y: bait.position_y,
                                position_z: bait.position_z,
                                ..own
                            }
                        }
                        _ => own,
                    },
                )
            })
            .map_or(GroupPlacement::ORIGIN, |record| {
                // In the scene's frame, as every marker is; see
                // `instantiate::marker_position`.
                let [x, y, z] = instantiate::marker_position(&record);
                GroupPlacement {
                    x,
                    y,
                    z,
                    heading_degrees: instantiate::marker_heading_degrees(&record),
                }
            });
        group_placements.insert(group.index, placement);
        for (actor_index, member) in assembly.place(group.index, placement) {
            let spawn = &assembly.members[actor_index];
            let key = (spawn.resource.to_ascii_uppercase(), spawn.chunk_offset);
            placement_by_spawn.insert(key.clone(), member);
            side_by_spawn.insert(
                key.clone(),
                (
                    u32::from(spawn.group_index),
                    allegiance_by_group
                        .get(&spawn.group_index)
                        .copied()
                        .flatten(),
                ),
            );
            actor_spawns.push(key);
            actor_members.push(actor_index);
            actors.push(member);
        }
    }

    // The world, built in registration order across the closure.
    let mut entries: Vec<(String, mission_assets::Registration, PlacedTarget)> = Vec::new();
    // The resource each entry came from, parallel to `entries`. A registration
    // carries only a chunk offset, and an offset is unique within a resource
    // rather than across the closure, so the pair is what identifies a spawn.
    let mut entry_resource: Vec<String> = Vec::new();
    // Every static object this closure places, as `(entry index, identity)`. The
    // handle is joined on after instantiation rather than assumed from order.
    let mut statics: Vec<(usize, PlacedStatic)> = Vec::new();
    let mut statics_unresolved = 0usize;
    // **Resolved over the whole closure, in ingest order**, because where a
    // placement stands depends on the `BLKX` accumulator standing when its
    // resource's `INCL` was read. `mercs_app::world` assembles the drawn geometry
    // through this same function for the same reason: the two walks are separate
    // but the rule is one, so a building and the contact standing on it cannot
    // disagree about where they are.
    // **A static contact's side is looked up by team identity**, not by group:
    // the `STAR` loader stores each record's allegiance under its group
    // (`0x100701B0`) and again under its team identity (`0x100701D0`), and the
    // static query `0x1002A7DC` reads the second with the `AFFL` value. A
    // record later in the table overwrites an earlier one of the same team,
    // as the loop does. See `docs/formats/bwd-contact-records.md`.
    let mut allegiance_by_team: BTreeMap<u32, Option<ActorAllegiance>> = BTreeMap::new();
    for group in &assembly.groups {
        if let Some(team) = group.team_identity {
            allegiance_by_team.insert(
                team,
                allegiance_by_group.get(&group.index).copied().flatten(),
            );
        }
    }
    for ((name, resource), resolved) in closure.iter().zip(&resolutions) {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        // The `AFFL` value each `GT\0\0` inherits, per resource.
        let affiliation_by_offset: BTreeMap<u64, i32> = bwd::affiliation_scope(resource, &file)
            .map(|events| {
                events
                    .into_iter()
                    .filter_map(|event| match event {
                        bwd::AffiliationScopeEvent::StaticContact {
                            chunk_offset,
                            group_index,
                        } => Some((chunk_offset, group_index)),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let markers_by_offset: BTreeMap<u64, _> = bwd::navigation_markers(resource, &file)
            .map(|mut records| {
                set_arena_starts(assembly.arena_starts, name, &mut records);
                if let Some(resolution) = &resolved.resolution {
                    scene::transform_markers(&mut records, resolution);
                }
                records
                    .into_iter()
                    .map(|record| (record.chunk_offset, record))
                    .collect()
            })
            .unwrap_or_default();
        // A static contact has no position of its own — the runtime record is
        // fully mapped and there is no coordinate in it. Its `GT\0\0` record names
        // a placement in this same resource, and the placement is where it stands.
        // **An actor's contact flags are its spawn record's `+0x22`, verbatim**
        // (`docs/formats/bwd-contact-records.md`): `0x0400` on 450 of the 469
        // shipped records, and `0x0C00` on nineteen — sixteen `DUMBFUCK`
        // emitters and `spa2scn1`'s three hidden Mechs — which the player's
        // target keys and radar exclude.
        let spawn_flags_by_offset: BTreeMap<u64, u16> = bwd::actor_spawn_records(resource, &file)
            .map(|records| {
                records
                    .into_iter()
                    .map(|record| (record.chunk_offset, record.authored_flags))
                    .collect()
            })
            .unwrap_or_default();
        let statics_by_offset: BTreeMap<u64, bwd::StaticObjectRecord> =
            bwd::static_object_records(resource, &file)
                .map(|records| {
                    records
                        .into_iter()
                        .map(|record| (record.chunk_offset, record))
                        .collect()
                })
                .unwrap_or_default();
        let origin_by_placement_key: BTreeMap<i16, [f32; 3]> = match resolved.resolution.as_ref() {
            // Skipped for a resource that authors no static at all, which is most
            // of them. The resolution itself is not skipped: the accumulator has
            // to reach the resources that follow this one either way.
            Some(resolution) if !statics_by_offset.is_empty() => {
                static_placement_origins(resolution)
            }
            _ => BTreeMap::new(),
        };
        for (key, registration) in mission_assets::registrations_from_bwd(resource, name) {
            let target = match registration.family {
                mercs_sim::targets::Family::NavigationMarker => markers_by_offset
                    .get(&registration.chunk_offset)
                    .map(|record| PlacedTarget::Marker(instantiate::marker_from_record(record))),
                mercs_sim::targets::Family::Actor => {
                    let key = (name.to_ascii_uppercase(), registration.chunk_offset);
                    let (group, allegiance) = side_by_spawn.get(&key).copied().unwrap_or((0, None));
                    placement_by_spawn
                        .get(&key)
                        .map(|member| PlacedTarget::Placed {
                            family: TargetFamily::Actor,
                            position: Vector3 {
                                x: member.x,
                                y: member.y,
                                z: member.z,
                            },
                            flags: ContactFlags(
                                spawn_flags_by_offset
                                    .get(&registration.chunk_offset)
                                    .copied()
                                    .unwrap_or_default(),
                            ),
                            group,
                            allegiance,
                            hit_points: 0,
                        })
                }
                mercs_sim::targets::Family::StaticWorldObject => statics_by_offset
                    .get(&registration.chunk_offset)
                    .and_then(|record| {
                        // A registration whose record names a placement the closure
                        // does not resolve is reported, not placed at a guessed
                        // coordinate: an objective bound only to it then stays
                        // pending, which is visible, where a static at the origin
                        // would be a building in the middle of the map.
                        let Some(origin) = origin_by_placement_key.get(&record.placement_key)
                        else {
                            statics_unresolved += 1;
                            return None;
                        };
                        statics.push((
                            entries.len(),
                            PlacedStatic {
                                handle: TargetHandle(0),
                                resource: name.to_ascii_uppercase(),
                                chunk_offset: registration.chunk_offset,
                                placement_key: record.placement_key,
                                destroyed_placement_key: record.secondary_placement_key,
                                hit_points: i32::from(record.hit_points),
                                name: record.name.clone(),
                                contents: record.alternate_name.clone(),
                            },
                        ));
                        Some(PlacedTarget::Placed {
                            family: TargetFamily::StaticWorldObject,
                            position: Vector3 {
                                x: origin[0],
                                y: origin[1],
                                z: origin[2],
                            },
                            // Verbatim. The loader performs no masking, no
                            // normalization and no defaulting on this path, and
                            // `normalize_target_kind_mask` belongs to the
                            // objective-kind mask rather than to this word.
                            flags: ContactFlags(record.contact_flags),
                            group: 0,
                            // Negative, the default outside any `AFFL`, is
                            // neutral. A team no `STAR` record names reads the
                            // global array's zero, player-aligned: it is
                            // uninitialised data and nothing clears it.
                            allegiance: match affiliation_by_offset
                                .get(&record.chunk_offset)
                                .copied()
                                .unwrap_or(bwd::UNAFFILIATED_GROUP_INDEX)
                            {
                                team if team < 0 => Some(ActorAllegiance::Neutral),
                                team => allegiance_by_team
                                    .get(&(team as u32))
                                    .copied()
                                    .unwrap_or(Some(ActorAllegiance::PlayerAligned)),
                            },
                            hit_points: i32::from(record.hit_points),
                        })
                    }),
            };
            if let Some(target) = target {
                entries.push((key, registration, target));
                entry_resource.push(name.to_ascii_uppercase());
            }
        }
    }
    let (world, _handles_by_key, instantiation, per_entry) = instantiate::instantiate(&entries);

    // Which handle each spawn received. Every join below goes through this rather
    // than through a positional index: the world is built in closure-registration
    // order and the placements in group-and-member order, and pairing those two by
    // position pairs an actor with somebody else's handle.
    let mut handle_by_spawn: BTreeMap<(String, u64), TargetHandle> = BTreeMap::new();
    for (index, handle) in per_entry.iter().enumerate() {
        let Some(handle) = handle else { continue };
        if handle.family() != Some(TargetFamily::Actor) {
            continue;
        }
        handle_by_spawn.insert(
            (entry_resource[index].clone(), entries[index].1.chunk_offset),
            *handle,
        );
    }

    // Bind each objective to the handles its key registered, with the registrar's
    // own two rules: the key case-insensitively, and a nonzero mask intersection.
    let mut bound: Vec<Vec<BoundTargets>> = Vec::new();
    let mut kinds: Vec<Vec<u32>> = Vec::new();
    let mut bound_handles = 0usize;
    for (star_index, star) in spec.stars.iter().enumerate() {
        let mut star_bound = Vec::new();
        let mut star_kinds = Vec::new();
        for (objective_index, objective) in star.objectives.iter().enumerate() {
            // The objective's authored key, positionally aligned with its
            // objectives because both come from the same table in the same order.
            let key_for_objective = objective_keys
                .get(star_index)
                .and_then(|keys| keys.keys.get(objective_index))
                .filter(|key| mission_assets::key_binds(key))
                .cloned();
            let mut targets = BoundTargets::new();
            let Some(objective_key) = key_for_objective else {
                star_bound.push(targets);
                star_kinds.push(objective.kind_mask);
                continue;
            };
            for (index, (key, registration, _)) in entries.iter().enumerate() {
                let Some(handle) = per_entry[index] else {
                    continue;
                };
                if !key.eq_ignore_ascii_case(&objective_key) {
                    continue;
                }
                if !mercs_sim::targets::masks_are_compatible(
                    objective.kind_mask,
                    registration.normalized_kind_mask,
                ) {
                    continue;
                }
                if !targets.append(handle) {
                    break;
                }
            }
            bound_handles += targets.len();
            star_bound.push(targets);
            star_kinds.push(objective.kind_mask);
        }
        bound.push(star_bound);
        kinds.push(star_kinds);
    }

    // The group each star asks its questions as, and the anchor a proximity
    // question measures from. The anchor is the spawn that claimed it — the
    // authored `+0x0D == 1` flag — and not the group's first member, which is a
    // different thing as soon as the anchor sits at a nonzero formation slot.
    let anchor_by_group: BTreeMap<u8, TargetHandle> = assembly
        .groups
        .iter()
        .filter_map(|group| {
            let member = assembly.members.get(group.anchor?)?;
            let handle = handle_by_spawn
                .get(&(member.resource.to_ascii_uppercase(), member.chunk_offset))?;
            Some((group.index, *handle))
        })
        .collect();
    let observers: Vec<Observer> = spec
        .stars
        .iter()
        .map(|star| {
            // The discovery mask reads only the index's low five bits, which
            // truncation keeps. The anchor is another matter: an index that
            // does not fit names no group, and must not borrow the anchor of
            // the group its low byte happens to spell.
            let anchor = u8::try_from(star.group_index)
                .ok()
                .and_then(|group| anchor_by_group.get(&group).copied());
            Observer {
                group: star.group_index as u8,
                anchor,
            }
        })
        .collect();

    // Parallel to `actors`, so an impact on a placed actor reaches the world
    // object that actor is. `None` where the spawn registered no target.
    let actor_handles: Vec<Option<TargetHandle>> = actor_spawns
        .iter()
        .map(|key| handle_by_spawn.get(key).copied())
        .collect();

    // The nine `AIT` profiles, which are a session's rather than a mission's — the
    // original loads them once at startup. Read here because `mercs-sim` reads no
    // archive.
    let profiles = crate::ai::RuleProfiles::from_archive(archive);

    // Every spawn that resolves gets a Mech. The first is the player's, because
    // its group is what ends the mission; the rest are the AI's.
    let mut mechs = actor_mechs(archive, assembly, catalog, stand_ins.durability_scale);
    // **The player flies a Mech**, so no other class is ever taken for the
    // first spawn, whatever order the groups authored it in.
    // Every pilot past the first likewise, in spawn order (phase 2), and a
    // bot's seat passed over, its spawn left an AI actor's (D11).
    let mut seated = Vec::with_capacity(seats.len());
    let mut bot_members = Vec::new();
    let mut cursor = 0;
    for occupant in seats {
        let next_mech = cursor + mechs[cursor..].iter().position(|m| m.mech.is_mech())?;
        match occupant {
            Occupant::Pilot => seated.push(mechs.remove(next_mech)),
            Occupant::Bot => {
                bot_members.push(mechs[next_mech].member_index);
                cursor = next_mech + 1;
            }
        }
    }
    if seated.is_empty() {
        return None;
    }
    // **The original's difficulty, at spawn** (`mercs_sim::difficulty`): the
    // player's armour x4 and his cooling by the level, each AI actor's armour
    // by its group's allegiance, EASY's pilot record 0 below. Every pilot
    // stands as the player.
    let difficulty = stand_ins.difficulty;
    for pilot in &mut seated {
        mercs_sim::difficulty::apply_at_spawn(
            &mut pilot.mech,
            difficulty,
            mercs_sim::difficulty::Standing::Player,
        );
    }
    let pilot_groups: Vec<u8> = seated.iter().map(|pilot| pilot.group).collect();
    let mut seated = seated.into_iter();
    let player = seated.next()?;
    let others: Vec<_> = seated.collect();

    // Each AI actor starts where its group placed it and facing where the group
    // faces. `MechState::new` starts at the origin, so a runtime that skipped this
    // would pile every actor on top of the player.
    let mut ai = Vec::new();
    // Who will stand in each of the lance's points, gathered on the way past and
    // assigned once the player's group is known. See `mercs_sim::lance_voices`.
    let mut voices: Vec<(u8, i32, u16)> = Vec::new();
    for spawned in mechs {
        let Some(actor_index) = actor_members
            .iter()
            .position(|member| *member == spawned.member_index)
        else {
            continue;
        };
        let placement = actors[actor_index];
        let member_index = spawned.member_index;
        let mut mech = spawned.mech;
        mech.position = Vector3 {
            x: placement.x,
            y: placement.y,
            z: placement.z,
        };
        mech.heading_degrees = placement.heading_degrees;
        mech.previous_heading_degrees = placement.heading_degrees;
        // Friendly (`STAR` allegiance 0) or everyone else, `0x1002A7C1`.
        mercs_sim::difficulty::apply_at_spawn(
            &mut mech,
            difficulty,
            mercs_sim::difficulty::Standing::of(
                allegiance_by_group.get(&spawned.group).copied().flatten(),
            ),
        );
        let mut actor = AiActor::new(mech, spawned.group, actor_index);
        // The eight halfwords the record authored, through the spawn path's
        // substitutions and scales. Before this every actor shared one invented
        // firing modulus and one invented range for all three sentinels.
        let mut serialized = assembly.members[member_index].serialized_state;
        // **EASY flies every AI actor on pilot record 0**: `0x10073393`
        // zeroes slot 6 after the copy, enemy or ally.
        if difficulty.is_some_and(mercs_sim::difficulty::Difficulty::clears_ai_pilot_records) {
            serialized[6] = 0;
        }
        actor.config = mercs_sim::ai::AiConfiguration::from_serialized_state(serialized);
        // The formation slot the group handed out, which is both the index into
        // the formation and the addressee every report of this actor's is spoken
        // to. A member the group could not seat keeps the zero the record opens
        // at, which is not an addressee.
        actor.formation_slot = assembly.members[member_index]
            .slot
            .and_then(|slot| i32::try_from(slot).ok())
            .unwrap_or(0);
        // **A lancemate spawns holding fire**, `0x10007FA1`: the spawn path sets
        // the standing permission to acquire to *this actor is not in the
        // player's group*. Everybody else engages freely, and the player's
        // *Engage at Will* is what lets a lancemate off the leash.
        actor.engage_at_will =
            !pilot_groups.contains(&spawned.group) || bot_members.contains(&member_index);
        voices.push((
            spawned.group,
            actor.formation_slot,
            actor.config.voice_index,
        ));
        // The spawn path installs the no-order default into rule slot 0, and every
        // actor carries it underneath whatever an order later gives it. Without it
        // the entry guard refuses every state and the actor never moves.
        actor.install_spawn_profile(profiles.table(SPAWN_RULE_PROFILE));
        ai.push(actor);
    }

    // Parallel to `actors`, for a caller that wants to draw each one.
    // **What the HUD calls an actor**, which is not its chassis resource.
    // `0x10065DCD` draws the actor's `+0x110`, the spawn record's `+0x36`
    // label, and substitutes `Mech` when it is empty; the resource name this
    // project was showing is the file the model comes out of, so an Elemental
    // read `bodyarmr` where the archive authors *SJ Elemental*.
    let actor_labels: Vec<String> = actor_members
        .iter()
        .map(|member| {
            assembly
                .members
                .get(*member)
                .map(|spawn| spawn.label_a.clone())
                .unwrap_or_default()
        })
        .collect();
    // **And who is flying each one**, `+0x4C`, which the readout draws above
    // the unit name. See `AssemblyReport::actor_pilots`.
    let actor_pilots: Vec<String> = actor_members
        .iter()
        .map(|member| {
            assembly
                .members
                .get(*member)
                .map(|spawn| spawn.label_b.clone())
                .unwrap_or_default()
        })
        .collect();

    let actor_chassis: Vec<String> = actor_members
        .iter()
        .map(|member| {
            assembly
                .members
                .get(*member)
                .map(|spawn| spawn.chassis_resource.clone())
                .unwrap_or_default()
        })
        .collect();
    let actor_configurations: Vec<String> = actor_members
        .iter()
        .map(|member| {
            assembly
                .members
                .get(*member)
                .map(|spawn| spawn.configuration.clone())
                .unwrap_or_default()
        })
        .collect();

    let mut registrations: BTreeMap<String, Vec<(TargetHandle, u32)>> = BTreeMap::new();
    for (index, (key, registration, _)) in entries.iter().enumerate() {
        if let Some(handle) = per_entry[index] {
            registrations
                .entry(key.to_ascii_uppercase())
                .or_default()
                .push((handle, registration.normalized_kind_mask));
        }
    }
    let report = AssemblyReport {
        tables: table_list.len(),
        stars: spec.stars.len(),
        tables_clean: table_report.is_clean(),
        markers_live: world.live_count(TargetFamily::NavigationMarker),
        actors_live: world.live_count(TargetFamily::Actor),
        refused: instantiation.refused.len(),
        unplaced: instantiation.unplaced,
        bound_handles,
        anchors_resolved: observers.iter().filter(|o| o.anchor.is_some()).count(),
        player_group: player.group,
        player_chassis: player.chassis_resource.clone(),
        player_configuration: player.configuration.clone(),
        pilot_chassis: std::iter::once(&player)
            .chain(&others)
            .map(|pilot| pilot.chassis_resource.clone())
            .collect(),
        actor_chassis,
        actor_labels,
        actor_pilots,
        actor_configurations,
        player_formation: group_placements
            .get(&player.group)
            .and_then(|placement| assembly.joining(player.group, *placement)),
        statics: statics
            .into_iter()
            .filter_map(|(entry, mut placed)| {
                placed.handle = per_entry.get(entry).copied().flatten()?;
                Some(placed)
            })
            .collect(),
        statics_unresolved,
        registrations,
    };

    // Which placement the player occupies, so their Mech's position is published
    // into it and an impact on it reaches their own armour.
    let player_actor_index = actor_members
        .iter()
        .position(|member| *member == player.member_index);
    let other_actor_indices: Vec<Option<usize>> = others
        .iter()
        .map(|pilot| {
            actor_members
                .iter()
                .position(|member| *member == pilot.member_index)
        })
        .collect();

    // The player's own world object has to say so. The reactive acquisition and the
    // player-force iterable both read it, and an unmarked player is an actor the AI
    // treats as any other — which is not wrong so much as silent.
    let mut world = world;
    for index in std::iter::once(player_actor_index)
        .chain(other_actor_indices.iter().copied())
        .flatten()
    {
        if let Some(handle) = actor_handles[index]
            && let Some(actor) = world.actors.get_mut(i32::from(handle.slot()))
        {
            actor.is_player = true;
        }
    }
    // Every actor of the player's group has the player as its group leader, which is
    // what the single-player player-force selector expands to.
    for (index, handle) in actor_handles.iter().enumerate() {
        let Some(handle) = handle else { continue };
        let Some(member) = actor_members.get(index) else {
            continue;
        };
        let same_group = assembly
            .members
            .get(*member)
            .is_some_and(|spawn| pilot_groups.contains(&spawn.group_index));
        if same_group && let Some(actor) = world.actors.get_mut(i32::from(handle.slot())) {
            actor.group_leader_is_player = true;
        }
    }
    // **Every spawn resets the actor's contact flags**, the player's too: the
    // spawner writes `+0x14 = (flags & ~0x4007) | 0x10` (`0x10051FD6`–
    // `0x10052006`), so an actor starts marked powered down. The lifecycle's
    // running arm takes the mark when its start-up ends, and an AI's first
    // state change takes it sooner and restarts the start-up; until then the
    // player's sensors do not show it and no AI assignment takes it. See
    // `mercs_sim::mission_runtime::step_lifecycle_flags`.
    for handle in actor_handles.iter().flatten() {
        if let Some(actor) = world.actors.get_mut(i32::from(handle.slot())) {
            actor.flags = mercs_sim::sensors::classic_actor_flag_reset(actor.flags);
        }
    }

    // **The map's own gravity, which is authored and was going unread.** `PLNT`
    // `+0x08` carries a `16.16` multiplier and the closure of every mission scene
    // contains exactly one resource that has one; the six shipped values run from
    // 0.3 to 1.2 and only twenty-one of the sixty-eight maps author the 1.0 that
    // the compiled default happens to be. It is not only a fall rate:
    // `classic_movement_capacity` divides by it, so a low-gravity world is a
    // faster Mech as well as a longer jump.
    //
    // A closure with no `PLNT` keeps the compiled default, which is what the
    // module's own `.data` holds before a map overwrites it.
    let (gravity, climb_divisor) = planet_environment(closure);

    let mut runtime = MissionRuntime::new(
        player.mech,
        gravity,
        ProjectilePool::new(),
        MissionState::new(spec, 0).for_player_group(i32::from(player.group)),
        actors,
        world,
        actor_handles,
        bound,
        kinds,
        observers,
        stand_ins,
    );
    // **And whether a life-support critical kills here**, the other simulation
    // rule the same record carries. It is a negation and no shipped map turns
    // it on; see `planet_life_support_is_fatal`.
    runtime.life_support_critical_is_fatal = planet_life_support_is_fatal(closure);
    // lut1scn1's trap on its bait, its nukes' sweep alone (RULE 146).
    runtime.sweep_only_nuke_groups = sweep_only_nuke_groups;
    // **The completion sounds**, per star and per record, resolved from the
    // tables' **names** — which is what the materialiser does and what
    // `docs/formats/bwd-mtbl.md` reads: the co-stored `i16` is never
    // consulted on that path.
    //
    // **Two namespaces, not one**, and that is the correction the third
    // campaign flight produced. The name goes to the archive's `SNDS`
    // symbols first and then to the loose `keating` directory beside the
    // archive, which the module scans at load and which holds the training
    // instructor's whole part — nine files no archive symbol names. Reading
    // the identifier instead, as this did, silenced exactly those lines and
    // left the computer's own, whose names *are* archive symbols, playing;
    // the owner reported that split. See [`crate::loose_sounds`].
    let symbols = sound_symbols(archive);
    let loose = crate::loose_sounds::registry();
    let sound = |name: &str| -> i32 {
        let name = name.trim().trim_end_matches('\0');
        if name.is_empty() {
            return -1;
        }
        symbols
            .get(&name.to_ascii_uppercase())
            .copied()
            .or_else(|| loose.resolve(name))
            .unwrap_or(-1)
    };
    runtime.objective_sounds = table_list
        .iter()
        .map(|table| {
            table
                .records
                .iter()
                .map(|r| (sound(&r.success_token), sound(&r.failure_token)))
                .collect()
        })
        .collect();
    runtime.star_sounds = table_list
        .iter()
        .map(|t| (sound(&t.success_token), sound(&t.failure_token)))
        .collect();
    // **The player starts where his group put him** — behind
    // [`StandIns::place_player_at_spawn`], because nothing did before this and
    // turning it on moves every mission's opening. Every AI actor took its
    // group's placement above and the player's Mech kept `MechState::new`'s
    // origin, so a mission begins with the pilot at the world origin and
    // everything the mission authored — his own lance included — at the marker
    // his group was placed at. On `lut4scn1` that hides: the hostiles stand
    // within about 20,000 units of the origin and a fight happens anyway. On
    // `sig2scn1`, the one scene that authors a lancemate, the group's marker is
    // 105,000 units away and the wingman is over the horizon.
    //
    // The placement is the player's own spawn record's, through the same
    // formation arithmetic every other member goes through; the player is his
    // group's anchor, so it resolves to the marker itself.
    if stand_ins.place_player_at_spawn
        && let Some(placement) =
            player_actor_index.and_then(|index| runtime.actors.get(index).copied())
    {
        runtime.pilots[0].mech.position = Vector3 {
            x: placement.x,
            y: placement.y,
            z: placement.z,
        };
        runtime.pilots[0].mech.heading_degrees = placement.heading_degrees;
        runtime.pilots[0].mech.previous_heading_degrees = placement.heading_degrees;
    }
    // **The player spawns powered down**, as every actor does: the spawn path
    // writes `+0xDD4 = 0` (`0x10038271`) for the local player too, and the
    // lifecycle dispatch's start-up arms take six to eight seconds to bring
    // it to running. So a mission opens with the reactor spinning up and
    // `Reactor, Sensors, and Weapons on-line` said at once, the HUD's
    // start-up set, a Mech that neither moves nor fires, and the HUD's beeps
    // when the reactor is up. `MechState`'s own default stays running,
    // because a Mech built without a mission has no spawn to come from.
    runtime.pilots[0].mech.power = PowerState::at_spawn();
    // **The player's arrival is free**, behind
    // [`StandIns::spawn_fall_is_harmless`]; the actors take it below, after they
    // are installed. Both builds drop an actor its marker puts above its
    // ground (a stand-in for their landing-damage gate, not for the support's
    // coverage, as this said before G10); since `RULE` 46 the runtime sets
    // every spawn on its ground on the first step (`mercs_sim::spawn_drop`),
    // so the grace matters only to the drop.
    if stand_ins.spawn_fall_is_harmless {
        runtime.pilots[0].mech.spawn_landing_grace = true;
    }
    // Every Mech, not only the runtime: the vertical acceleration and the movement
    // capacity are both read off the Mech's own copy.
    //
    // **The AI actors are not installed yet** (`runtime.ai = ai` is below),
    // so the loop here reaches none of them, and every one was built on the
    // compiled 1.0 and 100,000. The runtime hands them the map's at every
    // step under `ActorGravity::Map` (G9, `RULE` 43); a recording made
    // before keeps them as they were (`mercs_sim::actor_gravity`). The loop
    // stays, a no-op, so this assembly is what such a recording was flown
    // with.
    runtime.pilots[0].mech.gravity = gravity;
    runtime.pilots[0].mech.climb_divisor = climb_divisor;
    // **Every pilot past the first** (phase 2), seated after pilot 0 in
    // spawn order and given all the above: his spawn's placement, the
    // reactor down, the arrival's grace, the map's gravity.
    for (pilot, actor_index) in others.into_iter().zip(other_actor_indices) {
        let mut seat = mercs_sim::mission_runtime::Pilot::new(pilot.mech);
        seat.group = pilot.group;
        seat.actor_index = actor_index;
        let mech = &mut seat.mech;
        if stand_ins.place_player_at_spawn
            && let Some(placement) =
                actor_index.and_then(|index| runtime.actors.get(index).copied())
        {
            mech.position = Vector3 {
                x: placement.x,
                y: placement.y,
                z: placement.z,
            };
            mech.heading_degrees = placement.heading_degrees;
            mech.previous_heading_degrees = placement.heading_degrees;
        }
        mech.power = PowerState::at_spawn();
        if stand_ins.spawn_fall_is_harmless {
            mech.spawn_landing_grace = true;
        }
        mech.gravity = gravity;
        mech.climb_divisor = climb_divisor;
        runtime.pilots.push(seat);
    }
    runtime.climb_divisor = climb_divisor;
    // The slope pull's limit (`RULE` 99): read whatever the rule, used only
    // under it.
    runtime.slope_limit = planet_slope_limit(closure);
    for actor in &mut runtime.ai {
        actor.mech.gravity = gravity;
        actor.mech.climb_divisor = climb_divisor;
    }
    // **The effect pool is bound from the world, not allocated.** Each `XPLO` in
    // the closure gives one slot a scene node and stamps the effect index that
    // node serves, and the spawner only ever takes a slot already carrying the
    // index it wants -- so the concurrency limit is per index and authored, and
    // an index the closure binds nothing to can never spawn at all. A closure
    // that includes no effect library gets a pool that spawns nothing, which is
    // what the original does with one. See
    // `docs/formats/bwd-effect-bindings.md`.
    runtime.effects = crate::effects::effect_library(closure).pool();
    // **And the projectile pool likewise**: each `BTHG` binds one entry to
    // the weapon type its halfword names, and the creator takes only an
    // entry of the firing class's type. See `ProjectilePool::bind`.
    runtime.projectiles.bind(
        crate::effects::projectile_library(closure)
            .slots
            .iter()
            .map(|slot| i32::try_from(slot.effect_index).unwrap_or(-1)),
    );
    runtime.pilots[0].group = player.group;
    // **A lancemate speaks in its own pilot's voice**, `0x10008149`: the spawn
    // path assigns the record's voice index to the actor's formation slot, for an
    // actor whose group index is the local player's and no other. Every shipped
    // `GPS\0` record authors index `0`, so an archive mission's whole lance
    // speaks as Repear; the campaign shell is what authors them apart.
    for (group, slot, voice) in voices {
        if group == player.group {
            runtime.lance_voices.assign(slot, i32::from(voice));
        }
    }
    // **What each group is holding, and how many templates the closure loaded**
    // — the original's `0x1024F5D8 + group * 0x3C` and `[0x100A720C]`. The menu
    // reads the first and is refused against the second.
    runtime.formation_count = assembly.templates.len();
    for group in &assembly.groups {
        if let Some(index) = group.formation_index {
            runtime.group_formation.insert(group.index, index);
        }
    }
    runtime.ai = ai;
    // The actors' half of the spawn grace above, once they are installed.
    if stand_ins.spawn_fall_is_harmless {
        for actor in &mut runtime.ai {
            actor.mech.spawn_landing_grace = true;
        }
    }
    runtime.ai_profiles = profiles.into_tables();
    // **The bots, in seat order** (D11): each the AI actor its seat's
    // spawn became.
    runtime.bots = bot_members
        .iter()
        .filter_map(|member| {
            runtime
                .ai
                .iter()
                .position(|actor| actor_members.get(actor.actor_index) == Some(member))
        })
        .map(mercs_sim::mission_runtime::Bot::new)
        .collect();
    runtime.pilots[0].actor_index = player_actor_index;
    // Each bot takes its seat, once the pilots have theirs.
    for b in 0..runtime.bots.len() {
        let index = runtime.bots[b].ai;
        runtime.seat_bot(index);
    }
    // **The aerodyne DropShips** (R13): the actors that circle while they
    // wait under `CraftPatrol::Aerodynes`, by the chassis each was spawned
    // from (`crate::dropships`).
    runtime.craft_aerodynes = crate::dropships::aerodynes(&report.actor_chassis);
    Some((runtime, report))
}

/// The archive's `SNDS` symbols, upper-cased, as a name-to-identifier map.
///
/// The materialiser resolves a mission table's sound by name against archive
/// group `SNDS`, case-insensitively, and the archive stores those names in
/// lower case against upper-case symbol entries — so both sides are folded
/// here. An archive whose group will not parse gives an empty map, which
/// leaves every name to the loose registry and then to `-1`.
fn sound_symbols(archive: &[u8]) -> BTreeMap<String, i32> {
    let Ok(group) = prj_directory::parse_group(archive, "SNDS") else {
        return BTreeMap::new();
    };
    group
        .symbols
        .iter()
        .map(|symbol| {
            (
                symbol.name.to_ascii_uppercase(),
                i32::from(symbol.resource_id),
            )
        })
        .collect()
}

// Preserve MEK ammunition record order, including bins without a mounted weapon.
fn with_ammunition_loads(mut mech: MechState, config: &mek::MekConfig) -> MechState {
    mech.ammunition_loads = config
        .ammunition
        .iter()
        .map(|a| {
            let class = a.weapon_code / 100;
            let count = config
                .ammunition
                .iter()
                .filter(|b| b.weapon_code / 100 == class)
                .count() as i32;
            let rounds = mech
                .ammunition
                .iter()
                .find(|b| b.class_index == class)
                .map_or(0, |b| {
                    if b.rounds < 0 {
                        b.rounds
                    } else {
                        b.rounds / count.max(1)
                    }
                });
            mercs_sim::ammunition::Load {
                code: a.ammunition_code as u16,
                class_index: class,
                rounds,
            }
        })
        .collect();
    mech
}
