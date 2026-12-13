//! **Census of every mission spawn by raw actor class**, and which of them
//! [`mercs_assets::mission_runtime::actor_mechs`] builds, which is every one.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration corpus_actor_classes:: -- --ignored --nocapture
//! ```
//!
//! One row a spawn: scene, group and its allegiance, the spawn's role and
//! objective-kind mask, the chassis and configuration, the chassis's raw `GP`
//! class, what the `MEK` authors (sections, weapons, tonnage) and whether an
//! actor is built. See `docs/behavior/non-mech-movement-classes.md`.

use crate::common::archive;
use mercs_assets::{chassis, mission_runtime as assembly};
use mercs_formats::{bwd, mek, prj_directory};
use mercs_sim::weapons::WeaponClass;
use std::collections::BTreeMap;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn content<'a>(
    archive: &'a [u8],
    group: &prj_directory::PrjGroupIndex,
    name: &str,
) -> Option<&'a [u8]> {
    let id = group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))?
        .resource_id;
    let entry = group.resources.iter().find(|e| e.id == id)?;
    prj_directory::resource_content(archive, entry).ok()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_spawn_by_raw_class() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let mek_group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group");
    let mgeo_group = prj_directory::parse_group(&bytes, "MGEO").expect("MGEO group");
    let mut definitions = BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        if let Some(bytes) = content(&bytes, &mgeo_group, &symbol.name)
            && let Some(record) = chassis::model_definition(bytes)
        {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    let scenes = assembly::mission_scenes(&resources);
    let mut by_class: BTreeMap<i32, (usize, usize)> = BTreeMap::new();
    let mut unresolved = 0usize;
    let mut non_mech_scenes: BTreeMap<String, usize> = BTreeMap::new();
    let mut non_mech_pairs: BTreeMap<(i32, String, String), usize> = BTreeMap::new();
    let mut total = 0usize;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let built = assembly::actor_mechs(&bytes, &groups, &catalog, 1.0);
        for (index, member) in groups.members.iter().enumerate() {
            total += 1;
            let allegiance = groups
                .groups
                .iter()
                .find(|g| g.index == member.group_index)
                .and_then(|g| g.allegiance);
            let mask = closure
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&member.resource))
                .and_then(|(_, content)| {
                    let file = bwd::parse(content).ok()?;
                    let records = bwd::actor_spawn_records(content, &file).ok()?;
                    records
                        .into_iter()
                        .find(|r| r.chunk_offset == member.chunk_offset)
                        .map(|r| r.authored_kind_mask)
                });
            let class = content(&bytes, &bwd_group, &member.chassis_resource)
                .and_then(|c| chassis::actor_data_from_bwd(c, &lookup).ok())
                .map(|a| a.actor_class);
            let config =
                content(&bytes, &mek_group, &member.configuration).and_then(|c| mek::parse(c).ok());
            let is_built = built.iter().any(|b| b.member_index == index);
            let Some(class) = class else {
                unresolved += 1;
                println!(
                    "{scene:<9} g{} UNRESOLVED chassis {:?} config {:?}",
                    member.group_index, member.chassis_resource, member.configuration
                );
                continue;
            };
            let entry = by_class.entry(class).or_default();
            entry.0 += 1;
            if is_built {
                entry.1 += 1;
            }
            if class != 1 {
                *non_mech_scenes.entry(scene.clone()).or_default() += 1;
                *non_mech_pairs
                    .entry((
                        class,
                        member.chassis_resource.to_ascii_lowercase(),
                        member.configuration.to_ascii_lowercase(),
                    ))
                    .or_default() += 1;
                let (pieces, weapons, tonnage, name) = config
                    .as_ref()
                    .map(|c| {
                        (
                            c.pieces.len(),
                            c.weapons.len(),
                            c.tonnage,
                            c.display_name.clone(),
                        )
                    })
                    .unwrap_or((0, 0, 0, "NO MEK".into()));
                println!(
                    "{scene:<9} g{} {:<10} role {} mask {:>#06x} class {class} {:<9} {:<9} pieces {pieces} weapons {weapons} tons {tonnage} {name:?} labels {:?}/{:?} built {is_built}",
                    member.group_index,
                    format!("{allegiance:?}"),
                    member.role,
                    mask.unwrap_or_default(),
                    member.chassis_resource,
                    member.configuration,
                    member.label_a,
                    member.label_b,
                );
            }
        }
    }
    println!("mission scenes {}, spawns {total}", scenes.len());
    println!("by class (spawns, built): {by_class:?}");
    println!("unresolved chassis {unresolved}");
    println!("scenes with non-Mech spawns: {}", non_mech_scenes.len());
    for ((class, chassis, config), count) in &non_mech_pairs {
        println!("  class {class} {chassis:<9} {config:<9} x{count}");
    }
    assert_eq!((scenes.len(), total, unresolved), (108, 572, 0));
    assert_eq!(non_mech_scenes.len(), 37);
    let counts: Vec<(i32, usize)> = by_class.iter().map(|(c, (n, _))| (*c, *n)).collect();
    assert_eq!(
        counts,
        vec![(1, 471), (2, 18), (3, 27), (4, 31), (5, 11), (8, 14)]
    );
    // Every spawn of every class builds.
    for (class, (spawns, built)) in &by_class {
        assert_eq!(built, spawns, "class {class}");
    }
}
