#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **What holds a mission's end once its enemies are dead** (wave 5's G13;
//! the owner's stage 10 answers Q8, "killing all three hostile mechs on
//! spa3scn1 isn't ending the mission", and Q15, "I destroyed the rebel
//! leader and all of the other hostiles but the mission wouldn't end" on
//! bet3scn1).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration mission_holds:: -- --ignored --nocapture
//! ```
//!
//! `MERCS_HOLDS_SCENES=spa3scn1,bet3scn1` (the default) names the scenes
//! whose tables are printed in full: every group's records with their keys,
//! what each key binds in the closure and in the whole archive, and every
//! actor with its group, chassis, contact flags and start.

use std::collections::BTreeMap;

use mercs_assets::mission as mission_assets;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::mtbl;
use mercs_sim::unbound_targets::{BindingCorrections, UnboundTargets};

use crate::common::{archive, stand_ins};
use crate::helicopters::flight;

/// Every registration key in the archive's `BWD` group, with the resource
/// names that register it.
fn archive_keys(bytes: &[u8]) -> BTreeMap<String, Vec<String>> {
    let mut keys: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, resource) in assembly::bwd_resources(bytes) {
        for (key, _) in mission_assets::registrations_from_bwd(&resource, &name) {
            let names = keys.entry(key.to_ascii_uppercase()).or_default();
            if !names.contains(&name) {
                names.push(name.clone());
            }
        }
    }
    keys
}

fn requirement(r: mtbl::ObjectiveRequirement) -> &'static str {
    match r {
        mtbl::ObjectiveRequirement::Mandatory => "M",
        mtbl::ObjectiveRequirement::Optional => "O",
        mtbl::ObjectiveRequirement::Neither => "N",
        mtbl::ObjectiveRequirement::Unknown(_) => "?",
    }
}

/// Print one scene's tables, keys and actors.
pub(crate) fn dump(bytes: &[u8], scene: &str, keys: &BTreeMap<String, Vec<String>>) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let names: Vec<&str> = closure.iter().map(|(n, _)| n.as_str()).collect();
    println!("{scene}: closure {names:?}");
    let mut closure_keys: BTreeMap<String, usize> = BTreeMap::new();
    for (name, resource) in &closure {
        let registered = mission_assets::registrations_from_bwd(resource, name);
        // Each resource's chunks and what it registers under which key, so
        // a resource included but registering nothing under its own name is
        // seen as such.
        let tags: Vec<String> = mercs_formats::bwd::parse(resource)
            .map(|file| file.chunks.iter().map(|c| c.tag.clone()).collect())
            .unwrap_or_default();
        let mut by_key: BTreeMap<String, usize> = BTreeMap::new();
        for (key, _) in &registered {
            *by_key.entry(key.clone()).or_default() += 1;
        }
        println!("{scene}: resource {name}: chunks {tags:?} registers {by_key:?}");
        for (key, _) in registered {
            *closure_keys.entry(key.to_ascii_uppercase()).or_default() += 1;
        }
    }
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    for group in groups.groups.iter().filter(|g| !g.members.is_empty()) {
        println!(
            "{scene}: group {} allegiance {:?} team {:?} formation {:?} members {:?}",
            group.index, group.allegiance, group.team_identity, group.formation_name, group.members
        );
    }
    let Some(f) = flight(bytes, scene, stand_ins()) else {
        println!("{scene}: does not assemble");
        return;
    };
    let runtime = &f.runtime;
    println!(
        "{scene}: the player at {:?}, player star {:?}; chassis {:?}, the player's {:?}",
        runtime.pilots[0].mech.position,
        runtime.mission.player_star(),
        f.chassis,
        f.player_chassis
    );
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let handle = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten();
        println!(
            "{scene}: AI {slot} actor {} group {} chassis {:?} at ({:.0}, {:.0}, {:.0}) handle {:?} flags {:?} durability {:.0}",
            actor.actor_index,
            actor.group,
            f.chassis.get(actor.actor_index),
            actor.mech.position.x,
            actor.mech.position.y,
            actor.mech.position.z,
            handle,
            handle.and_then(|h| runtime.world.flags(h)),
            actor
                .mech
                .sections
                .iter()
                .map(|s| s.internal + s.front_armor + s.rear_armor)
                .sum::<f32>(),
        );
    }
    for table in assembly::mission_tables(&closure) {
        let star = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == table.group_index);
        println!(
            "{scene}: table group {} deadline {} ok {:?} fail {:?} (star {star:?})",
            table.group_index,
            table.group_deadline_seconds,
            table.success_token,
            table.failure_token
        );
        for (r, record) in table.records.iter().enumerate() {
            let deps: Vec<String> = record
                .dependencies
                .iter()
                .filter(|d| d.relation != mtbl::DependencyRelation::Unused)
                .map(|d| format!("{:?} {}.{}", d.relation, d.group, d.record))
                .collect();
            let bound = star
                .and_then(|s| runtime.bound.get(s))
                .and_then(|b| b.get(r))
                .map(|b| {
                    b.handles()
                        .iter()
                        .map(|h| {
                            let p = runtime.world.position(*h);
                            format!(
                                "{h:?}@{:?}",
                                p.map(|p| (p.x as i32, p.y as i32, p.z as i32))
                            )
                        })
                        .collect::<Vec<_>>()
                });
            let upper = record.key.to_ascii_uppercase();
            println!(
                "{scene}:   {r:2} kind {:#x} {} {:?} {:?} dl {} deps {deps:?} -> {}.{} key {:?} (closure {}, archive {:?}) bound {bound:?} desc {:?} ok {:?} fail {:?}",
                record.kind_mask,
                requirement(record.requirement),
                record.visibility,
                record.dependency_mode,
                record.deadline_seconds,
                record.target_group,
                record.target_record,
                record.key,
                closure_keys.get(&upper).copied().unwrap_or(0),
                keys.get(&upper),
                record.description,
                record.success_token,
                record.failure_token,
            );
        }
    }
}

/// Why a record that asks its targets a question bound none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unbound {
    /// The key is empty or `Null`: both builds bind nothing by design.
    Unkeyed,
    /// No resource of the scene's closure registers under the key, so both
    /// builds' registrar never sees it.
    NothingRegisters,
    /// The closure registers under the key, but no registration's mask meets
    /// the record's.
    NoCompatibleMask,
    /// A compatible registration exists and this project placed nothing for
    /// it (an assembly that drops a spawn the original keeps).
    RegisteredNotPlaced,
}

/// One record that bound nothing.
#[derive(Debug, Clone)]
pub(crate) struct UnboundRecord {
    pub(crate) scene: String,
    pub(crate) group: i32,
    pub(crate) record: usize,
    pub(crate) kind_mask: u32,
    pub(crate) mandatory: bool,
    pub(crate) player: bool,
    pub(crate) why: Unbound,
    pub(crate) key: String,
    /// The normalised masks the closure registers under the key.
    pub(crate) masks: Vec<u32>,
    /// Every record that names this one in its dependencies or as its
    /// control's target, as `group.record`.
    pub(crate) dependents: Vec<String>,
}

/// Every record of `scene` whose kind asks its bound targets a question and
/// which bound none.
pub(crate) fn unbound_records(bytes: &[u8], scene: &str) -> Vec<UnboundRecord> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let mut registered: BTreeMap<String, Vec<mission_assets::Registration>> = BTreeMap::new();
    for (name, resource) in &closure {
        for (key, registration) in mission_assets::registrations_from_bwd(resource, name) {
            registered
                .entry(key.to_ascii_uppercase())
                .or_default()
                .push(registration);
        }
    }
    let Some(f) = flight(bytes, scene, stand_ins()) else {
        return Vec::new();
    };
    let runtime = &f.runtime;
    let tables = assembly::mission_tables(&closure);
    let player = runtime.mission.player_star();
    let spec = &runtime.mission.spec;
    let mut found = Vec::new();
    for (star, star_spec) in spec.stars.iter().enumerate() {
        let Some(table) = tables
            .iter()
            .find(|t| t.group_index == star_spec.group_index)
        else {
            continue;
        };
        for (record, objective) in star_spec.objectives.iter().enumerate() {
            if mercs_sim::targets::quantifier(objective.kind_mask).is_none() {
                continue;
            }
            let empty = runtime
                .bound
                .get(star)
                .and_then(|b| b.get(record))
                .is_none_or(|b| b.is_empty());
            if !empty {
                continue;
            }
            let key = table
                .records
                .get(record)
                .map(|r| r.key.clone())
                .unwrap_or_default();
            let why = if !mission_assets::key_binds(&key) {
                Unbound::Unkeyed
            } else {
                match registered.get(&key.to_ascii_uppercase()) {
                    None => Unbound::NothingRegisters,
                    Some(list)
                        if !list.iter().any(|r| {
                            mercs_sim::targets::masks_are_compatible(
                                objective.kind_mask,
                                r.normalized_kind_mask,
                            )
                        }) =>
                    {
                        Unbound::NoCompatibleMask
                    }
                    Some(_) => Unbound::RegisteredNotPlaced,
                }
            };
            let mut masks: Vec<u32> = registered
                .get(&key.to_ascii_uppercase())
                .map(|list| list.iter().map(|r| r.normalized_kind_mask).collect())
                .unwrap_or_default();
            masks.sort_unstable();
            masks.dedup();
            let group = u8::try_from(star_spec.group_index).unwrap_or(u8::MAX);
            let me = mercs_sim::mission::Reference {
                group,
                record: u8::try_from(record).unwrap_or(u8::MAX),
            };
            let mut dependents = Vec::new();
            for other in &spec.stars {
                for (r, o) in other.objectives.iter().enumerate() {
                    if o.dependencies.iter().any(|d| d.reference == me)
                        || o.control_target == Some(me)
                    {
                        dependents.push(format!("{}.{r}", other.group_index));
                    }
                }
            }
            found.push(UnboundRecord {
                scene: scene.to_string(),
                group: star_spec.group_index,
                record,
                kind_mask: objective.kind_mask,
                mandatory: objective.requirement == mercs_sim::mission::Requirement::Mandatory,
                player: player == Some(star),
                why,
                key,
                masks,
                dependents,
            });
        }
    }
    found
}

/// **Census: every record of the 108 mission scenes that asks its targets a
/// question and bound none**, why, and what depends on it. Both builds'
/// evaluator answers such a record on its first evaluation (its target flag
/// starts true and no per-target loop runs: success, or failure for a
/// protect); this project kept it pending.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_record_that_bound_nothing() {
    let bytes = archive();
    let mut all = Vec::new();
    for scene in crate::helicopters::scenes(&bytes) {
        all.extend(unbound_records(&bytes, &scene));
    }
    let mut by_why: BTreeMap<Unbound, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<u32, usize> = BTreeMap::new();
    for row in &all {
        *by_why.entry(row.why).or_default() += 1;
        *by_kind.entry(row.kind_mask).or_default() += 1;
        println!(
            "unbound: {} group {} record {} kind {:#x} {} {} {:?} key {:?} masks {:x?} dependents {:?}",
            row.scene,
            row.group,
            row.record,
            row.kind_mask,
            if row.mandatory { "M" } else { "O/N" },
            if row.player { "player's" } else { "other" },
            row.why,
            row.key,
            row.masks,
            row.dependents,
        );
    }
    let scenes: std::collections::BTreeSet<&str> = all.iter().map(|r| r.scene.as_str()).collect();
    println!(
        "unbound census: {} records in {} scenes; by why {by_why:?}; by kind {by_kind:x?}",
        all.len(),
        scenes.len()
    );
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_tables_keys_and_actors_of_the_scenes_asked_for() {
    let bytes = archive();
    let keys = archive_keys(&bytes);
    let scenes = std::env::var("MERCS_HOLDS_SCENES").unwrap_or_else(|_| "spa3scn1,bet3scn1".into());
    for scene in scenes.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        dump(&bytes, scene, &keys);
    }
}

/// One scene assembled with the shipped stand-ins, a record that bound
/// nothing answered under `unbound`.
fn runtime_under(
    bytes: &[u8],
    scene: &str,
    unbound: UnboundTargets,
) -> Option<mercs_sim::mission_runtime::MissionRuntime> {
    runtime_with(bytes, scene, unbound, BindingCorrections::Corrected)
}

/// [`runtime_under`] with G14's binding corrections under `corrections`.
fn runtime_with(
    bytes: &[u8],
    scene: &str,
    unbound: UnboundTargets,
    corrections: BindingCorrections,
) -> Option<mercs_sim::mission_runtime::MissionRuntime> {
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut f = flight(bytes, scene, shipped)?;
    f.runtime.path_fly_on = Some(256_000.0);
    f.runtime.unbound_targets = unbound;
    // The records bound under another key, as the client binds them.
    mercs_sim::unbound_targets::rebind(&mut f.runtime, scene, &f.registrations);
    // And the bindings corrected (G14), as the client corrects them.
    mercs_sim::unbound_targets::correct(&mut f.runtime, scene, &f.registrations, corrections);
    Some(f.runtime)
}

/// Every record's first differing status between two rules flown idle in
/// lockstep for `ticks`, and the player's star's end under each.
type Lockstep = (
    BTreeMap<(i32, usize), (i32, String)>,
    [Option<(i32, mercs_sim::mission::Status)>; 2],
);

fn lockstep(bytes: &[u8], scene: &str, rules: [UnboundTargets; 2], ticks: i32) -> Option<Lockstep> {
    use mercs_sim::mech::MechInput;
    let mut before = runtime_under(bytes, scene, rules[0])?;
    let mut after = runtime_under(bytes, scene, rules[1])?;
    let input = MechInput::default();
    let whole_before = before.pilots[0].mech.sections;
    let whole_after = after.pilots[0].mech.sections;
    let mut first: BTreeMap<(i32, usize), (i32, String)> = BTreeMap::new();
    let mut ends = [None, None];
    let player = after.mission.player_star();
    for _ in 0..ticks {
        before.step(&input);
        after.step(&input);
        before.pilots[0].mech.sections = whole_before;
        after.pilots[0].mech.sections = whole_after;
        for (g, (a, b)) in before
            .mission
            .objectives
            .iter()
            .zip(&after.mission.objectives)
            .enumerate()
        {
            for (r, (x, y)) in a.iter().zip(b).enumerate() {
                let key = (before.mission.spec.stars[g].group_index, r);
                if x.status != y.status && !first.contains_key(&key) {
                    first.insert(
                        key,
                        (after.tick, format!("{:?} -> {:?}", x.status, y.status)),
                    );
                }
            }
        }
        for (n, runtime) in [&before, &after].into_iter().enumerate() {
            if let Some(star) = player
                && ends[n].is_none()
                && runtime.mission.stars[star].status.is_terminal()
            {
                ends[n] = Some((runtime.tick, runtime.mission.stars[star].status));
            }
        }
    }
    Some((first, ends))
}

/// **Census, flown: every scene with a record that bound nothing, idle for
/// `MERCS_TICKS` (20,000) under both rules in lockstep**: each record whose
/// status differs, the tick it first does, and each star's end. Random
/// mission templates (`mis*`) are left out: a random contract binds the
/// generator's resources, not the archive's (see the client's
/// `random_contracts_bind_their_records`).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_scene_that_bound_nothing_idle_under_both_rules() {
    let bytes = archive();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let mut scenes: Vec<String> = Vec::new();
    for scene in crate::helicopters::scenes(&bytes) {
        if scene.starts_with("mis") {
            continue;
        }
        if !unbound_records(&bytes, &scene).is_empty() {
            scenes.push(scene);
        }
    }
    use UnboundTargets::{Corrected, Pending, Recovered};
    for rules in [
        [Pending, Recovered],
        [Pending, Corrected],
        [Recovered, Corrected],
    ] {
        let mut moved = 0;
        for scene in &scenes {
            let Some((first, ends)) = lockstep(&bytes, scene, rules, ticks) else {
                continue;
            };
            if !first.is_empty() || ends[0] != ends[1] {
                moved += 1;
            }
            println!(
                "idle {scene} {:?} -> {:?}: ends {:?} and {:?}; records that differ (group.record: first tick, before -> after) {first:?}",
                rules[0], rules[1], ends[0], ends[1]
            );
        }
        println!(
            "idle census {:?} -> {:?}: {} scenes with a record that bound nothing, {ticks} ticks each; {moved} move",
            rules[0],
            rules[1],
            scenes.len()
        );
    }
}

/// **mcc7's "Do not destroy POW Barracks" under each rule** (G13's
/// follow-up; the owner: "probably a safe bet that optional objectives
/// shouldn't be failing at tick 1"). Its records 3 and 15 are keyed
/// `mcc7are1`, which the 16-bit scene never includes; it places
/// `mcc4are1`, the same camp (the 8-bit build's archive includes `mcc7are1`
/// and binds both to the camp's three barracks). Under `Recovered` (the
/// 16-bit build) both fail on the first pass; under `Corrected` both are
/// bound to the three barracks, stand through 20,000 idle ticks, and fail
/// the step one of them is destroyed; under `Pending` they bind nothing and
/// wait.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc7s_pow_barracks_fail_only_when_destroyed() {
    use mercs_sim::mech::MechInput;
    use mercs_sim::mission::Status;
    let bytes = archive();
    let input = MechInput::default();
    let mut results = Vec::new();
    for rule in [
        UnboundTargets::Pending,
        UnboundTargets::Recovered,
        UnboundTargets::Corrected,
    ] {
        let mut runtime = runtime_under(&bytes, "mcc7scn1", rule).expect("mcc7 assembles");
        let star = runtime.mission.player_star().expect("a player's star");
        let bound: Vec<usize> = [3usize, 15]
            .iter()
            .map(|&r| runtime.bound[star][r].len())
            .collect();
        let whole = runtime.pilots[0].mech.sections;
        for _ in 0..20_000 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let idle: Vec<Status> = [3usize, 15]
            .iter()
            .map(|&r| runtime.mission.objectives[star][r].status)
            .collect();
        // One of record 15's buildings destroyed, as a hit that takes its
        // last hit point.
        let handles: Vec<_> = runtime.bound[star][15].handles().to_vec();
        let piece = runtime
            .scenery_statics
            .iter()
            .position(|link| link.is_some_and(|l| handles.contains(&l.handle)));
        let destroyed = piece.is_some_and(|index| runtime.destroy_static_for_review(index));
        for _ in 0..10 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let after: Vec<Status> = [3usize, 15]
            .iter()
            .map(|&r| runtime.mission.objectives[star][r].status)
            .collect();
        println!(
            "mcc7 {rule:?}: records 3 and 15 bound {bound:?}; after 20,000 idle ticks {idle:?}; a barracks destroyed {destroyed}: {after:?}"
        );
        results.push((rule, bound, idle, destroyed, after));
    }
    let corrected = &results[2];
    assert_eq!(
        corrected.1,
        vec![3, 3],
        "bound to the camp's three barracks"
    );
    assert!(
        corrected.2.iter().all(|s| *s == Status::Active),
        "standing through the idle run: {:?}",
        corrected.2
    );
    assert!(corrected.3, "one of them destroyed");
    assert!(
        corrected.4.iter().all(|s| *s == Status::Failed),
        "failed once one is destroyed: {:?}",
        corrected.4
    );
    let recovered = &results[1];
    assert!(
        recovered.2.iter().all(|s| *s == Status::Failed),
        "both builds fail them at once: {:?}",
        recovered.2
    );
    let pending = &results[0];
    assert_eq!(pending.1, vec![0, 0]);
    assert!(pending.2.iter().all(|s| *s == Status::Active));
}

/// **spa3 and bet3 end when their enemies are dead, as both builds**
/// (G13): the player's records that bind the scene's hostile Mechs are
/// destroyed from tick 400; under `Recovered` the star succeeds as the last
/// of them dies, under `Pending` (this project before `RULE` 61) it does
/// not (spa3 runs on to its scripted nuke at 240 s, which fails it). bet5,
/// which binds every record it asks about, ends the same under both.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa3_and_bet3_end_when_their_enemies_are_dead() {
    use crate::objective_endings::{Script, fly_with};
    use mercs_sim::mission::Status;
    use mercs_sim::objective_repairs::ObjectiveRepairs;
    let bytes = archive();
    let cases: [(&str, &[usize], &[usize]); 3] = [
        // spa3: records 1, 3 and 4 bind the three Mechs; 5 is the shown
        // "Destroy all enemy Mechs" that record 7 grants.
        ("spa3scn1", &[1, 3, 4], &[2, 5, 7]),
        // bet3: records 2, 3, 6 and 16 bind the five hostiles; 1 and 4 are
        // the shown objectives records 9 and 10 grant.
        ("bet3scn1", &[2, 3, 6, 16], &[1, 4, 5, 10]),
        ("bet5scn1", &[2, 3, 5, 6], &[1, 4, 10]),
    ];
    for (scene, kill, watch) in cases {
        let mut seen = Vec::new();
        for unbound in [
            UnboundTargets::Pending,
            UnboundTargets::Recovered,
            UnboundTargets::Corrected,
        ] {
            seen.push(fly_with(
                &bytes,
                &Script {
                    scene,
                    goto: &[],
                    kill,
                    kill_from: 400,
                    watch,
                    ticks: 50_000,
                    label: "the hostiles destroyed",
                },
                ObjectiveRepairs::Corrected,
                unbound,
            ));
        }
        let (pending, recovered) = (&seen[0], &seen[1]);
        assert!(
            matches!(recovered.ended, Some((t, Status::Succeeded)) if t < 1_000),
            "{scene} ends as its hostiles die: {recovered:?}"
        );
        assert_eq!(
            seen[2].ended, recovered.ended,
            "the correction ends it alike"
        );
        if scene == "bet5scn1" {
            assert_eq!(pending.ended, recovered.ended, "bet5 binds everything");
        } else {
            assert!(
                !matches!(pending.ended, Some((_, Status::Succeeded))),
                "{scene} under Pending does not succeed: {pending:?}"
            );
        }
    }
}

/// **The resources asked for, straight from the archive**
/// (`MERCS_HOLDS_RESOURCES=mcc7are1,mcc4are1`): each one's chunks, every
/// target it registers (chunk, family, authored and normalised kind masks)
/// and every static object record (placement key, hit points, kind mask),
/// and which mission scenes include it. A diagnostic (G13's follow-up: what
/// mcc7's "Do not destroy POW Barracks" names).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_resources_asked_for() {
    use mercs_formats::bwd;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let names = std::env::var("MERCS_HOLDS_RESOURCES").unwrap_or_else(|_| "mcc7are1".into());
    let scenes = crate::helicopters::scenes(&bytes);
    for name in names.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some(resource) = resources.get(&name.to_ascii_lowercase()) else {
            println!("resource {name}: not in the archive");
            continue;
        };
        let Ok(file) = bwd::parse(resource) else {
            println!("resource {name}: does not parse");
            continue;
        };
        let tags: Vec<&str> = file.chunks.iter().map(|c| c.tag.as_str()).collect();
        println!("resource {name}: {} chunks {tags:?}", tags.len());
        for record in bwd::target_registrations(resource, &file).unwrap_or_default() {
            println!(
                "resource {name}: registers {:?} at {} ({}) authored {:#x} normalised {:#x} key {:?}",
                record.family,
                record.chunk_offset,
                record.chunk_tag,
                record.authored_kind_mask,
                record.normalized_kind_mask,
                record.key_source
            );
        }
        for record in bwd::static_object_records(resource, &file).unwrap_or_default() {
            println!(
                "resource {name}: static at {} placement {} hit points {} kind {:#x}",
                record.chunk_offset,
                record.placement_key,
                record.hit_points,
                record.authored_kind_mask
            );
        }
        let including: Vec<&String> = scenes
            .iter()
            .filter(|scene| {
                assembly::closure_of(&resources, scene)
                    .iter()
                    .any(|(n, _)| n.eq_ignore_ascii_case(name))
            })
            .collect();
        println!("resource {name}: in the closure of {including:?}");
    }
}

/// **G14's census, by the archive harness**: every campaign scene of the
/// archive `MERCS_PRJ` names, assembled with the shipped stand-ins under
/// the head's unbound rule (`Corrected`, [`REBINDS`] bound) and flown idle
/// `MERCS_TICKS` (20,000): each record decided on its first evaluation and
/// each pending record whose first evaluation would decide at once
/// (`mercs_app::objective_census`). Run against the 16-bit archive and the
/// 8-bit build's own (`MERCS_PRJ` pointed at it) to set the two side by
/// side; `MERCS_CENSUS_SCENES` narrows the scenes, `MERCS_CENSUS_RULE`
/// picks the unbound rule. A diagnostic.
///
/// [`REBINDS`]: mercs_sim::unbound_targets::REBINDS
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_first_decisions_of_the_archive() {
    use mercs_app::objective_census;
    let bytes = archive();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let label = std::env::var("MERCS_CENSUS_LABEL").unwrap_or_else(|_| "archive".into());
    let only: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES").ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .collect()
    });
    // `MERCS_CENSUS_RULE=recovered` flies both builds' rule for a record
    // that bound nothing (a protect fails at once), `pending` the rule
    // before `RULE` 61.
    let rule = match std::env::var("MERCS_CENSUS_RULE").as_deref() {
        Ok("recovered") => UnboundTargets::Recovered,
        Ok("pending") => UnboundTargets::Pending,
        _ => UnboundTargets::Corrected,
    };
    // `MERCS_CENSUS_CORRECTIONS=authored` leaves G14's binding corrections out.
    let corrections = if std::env::var("MERCS_CENSUS_CORRECTIONS").as_deref() == Ok("authored") {
        BindingCorrections::Authored
    } else {
        BindingCorrections::Corrected
    };
    let resources = assembly::bwd_resources(&bytes);
    println!("{}", objective_census::HEADER);
    for scene in crate::helicopters::scenes(&bytes) {
        let lower = scene.to_ascii_lowercase();
        if lower.starts_with("mis") || only.as_ref().is_some_and(|o| !o.contains(&lower)) {
            continue;
        }
        let Some(mut runtime) = runtime_with(&bytes, &scene, rule, corrections) else {
            println!("census-skip\t{label}\t{scene}\tdoes not assemble");
            continue;
        };
        let closure = assembly::closure_of(&resources, &scene);
        let tables = assembly::mission_tables(&closure);
        let idle = objective_census::fly_idle(&mut runtime, ticks);
        for line in objective_census::rows(&label, &scene, &runtime, &tables, &idle) {
            println!("{line}");
        }
        for line in objective_census::table_rows(&label, &scene, &runtime, &tables, &idle) {
            println!("{line}");
        }
    }
}

/// **mcc7's "Do not destroy POW Barracks" hidden until it fails** (G14; the
/// owner: "If it's authored as a hidden objective we'll keep it hidden
/// until failed."): under `HiddenFailures::Shown` (both presets) record 15
/// stands hidden and out of the objectives list through 20,000 idle ticks,
/// and on the pass a barracks is destroyed it is failed and listed; under
/// `Authored` (both builds) it fails unlisted. Record 3, its hidden twin,
/// has no description and is named by nothing: it stays hidden either way.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc7s_barracks_record_is_hidden_until_it_fails() {
    use mercs_sim::hidden_failures::{self, HiddenFailures};
    use mercs_sim::mech::MechInput;
    use mercs_sim::mission::Status;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let tables = assembly::mission_tables(&assembly::closure_of(&resources, "mcc7scn1"));
    let listed = |runtime: &mercs_sim::mission_runtime::MissionRuntime| -> Vec<String> {
        let text = mercs_app::hud::objectives_text(&runtime.mission, runtime.tick, &tables);
        text.lines
            .iter()
            .take(usize::from(text.count))
            .map(|row| {
                let end = row.iter().position(|&c| c == 0).unwrap_or(row.len());
                String::from_utf8_lossy(&row[..end]).into_owned()
            })
            .collect()
    };
    let input = MechInput::default();
    for rule in [HiddenFailures::Authored, HiddenFailures::Shown] {
        let mut runtime =
            runtime_under(&bytes, "mcc7scn1", UnboundTargets::Corrected).expect("mcc7 assembles");
        let named = hidden_failures::apply(&mut runtime.mission, "mcc7scn1", rule);
        let star = runtime.mission.player_star().expect("a player's star");
        let whole = runtime.pilots[0].mech.sections;
        for _ in 0..20_000 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let before = runtime.mission.objectives[star][15];
        let list_before = listed(&runtime);
        let piece = hidden_failures::destroy_one_for_review(&mut runtime, 0, 15);
        let mut failed_at = None;
        for _ in 0..10 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
            if failed_at.is_none() && runtime.mission.objectives[star][15].status == Status::Failed
            {
                failed_at = Some(runtime.tick);
            }
        }
        let after = runtime.mission.objectives[star][15];
        let list_after = listed(&runtime);
        println!(
            "mcc7 {rule:?}: named {named:?}; idle: record 15 {:?} shown {}, list {list_before:?}; barracks piece {piece:?} destroyed, failed at {failed_at:?}: record 15 {:?} shown {}, record 3 {:?} shown {}; list {list_after:?}; the star {:?}",
            before.status,
            before.visible,
            after.status,
            after.visible,
            runtime.mission.objectives[star][3].status,
            runtime.mission.objectives[star][3].visible,
            runtime.mission.stars[star].status,
        );
        assert_eq!(before.status, Status::Active);
        assert!(!before.visible, "hidden while it holds");
        assert!(!list_before.iter().any(|l| l.contains("POW Barracks")));
        assert!(piece.is_some(), "a barracks destroyed");
        assert_eq!(after.status, Status::Failed);
        assert!(!runtime.mission.objectives[star][3].visible);
        assert!(
            !runtime.mission.stars[star].status.is_terminal(),
            "optional: the mission runs on"
        );
        let shown = rule == HiddenFailures::Shown;
        assert_eq!(after.visible, shown, "{rule:?}");
        assert_eq!(
            list_after
                .iter()
                .any(|l| l.contains("Do not destroy POW Barracks") && l.contains("Failed")),
            shown,
            "{rule:?}: {list_after:?}"
        );
    }
}

/// **dom1's hidden "inspect the Leader" tied to the Leader** (G14's
/// follow-up; the owner: "tie it to the leader."): under
/// `BindingCorrections::Authored` (both builds) group 0's record 18 binds
/// nothing (the Leader's spawn authors the mask `0x6`, the record asks
/// `0x8`), succeeds on the first pass and its success line is committed at
/// once; corrected, it binds the Leader (the actor "Destroy Leader", record
/// 9, binds), holds through the idle run with no line, and succeeds, its
/// line committed, on the pass the player inspects him.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn dom1s_leader_record_succeeds_when_he_is_inspected() {
    use mercs_sim::mech::MechInput;
    use mercs_sim::mission::Status;
    use mercs_sim::movement::Vector3;
    let bytes = archive();
    let input = MechInput::default();
    for corrections in [BindingCorrections::Authored, BindingCorrections::Corrected] {
        let mut runtime = runtime_with(&bytes, "dom1scn1", UnboundTargets::Corrected, corrections)
            .expect("dom1 assembles");
        runtime.speech = true;
        let star = runtime.mission.player_star().expect("a player's star");
        let bound: Vec<_> = runtime.bound[star][18].handles().to_vec();
        let leader = runtime.bound[star][9].handles()[0];
        let line = runtime.objective_sounds[star][18].0;
        let whole = runtime.pilots[0].mech.sections;
        let mut heard: Vec<i32> = Vec::new();
        let mut decided = None;
        let watch = |runtime: &mercs_sim::mission_runtime::MissionRuntime,
                     heard: &mut Vec<i32>,
                     decided: &mut Option<(i32, Status)>| {
            if line >= 0 && runtime.spoken.iter().any(|l| l.head == line) {
                heard.push(runtime.tick);
            }
            let status = runtime.mission.objectives[star][18].status;
            if decided.is_none() && status.is_terminal() {
                *decided = Some((runtime.tick, status));
            }
        };
        for _ in 0..2_000 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
            watch(&runtime, &mut heard, &mut decided);
        }
        let idle = runtime.mission.objectives[star][18].status;
        // The player beside the Leader, holding him, inspects.
        let at = runtime.world.position(leader).expect("the Leader stands");
        let x = at.x + 300.0;
        let y = runtime.support.height_below(x, at.z, at.y + 100_000.0);
        runtime.pilots[0].mech.position = Vector3 { x, y, z: at.z };
        runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
        runtime.pilots[0].lock = Some(leader);
        runtime.pilots[0].restriction_bypass = true;
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        watch(&runtime, &mut heard, &mut decided);
        runtime.request_inspect(0);
        let inspected_at = runtime.tick + 1;
        let mut results = Vec::new();
        for _ in 0..5 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
            results.push((runtime.tick, runtime.pilots[0].acquisition_result));
            watch(&runtime, &mut heard, &mut decided);
        }
        println!(
            "dom1 {corrections:?}: record 18 bound {bound:?} (the Leader {leader:?}), line {line}; after 2,000 idle ticks {idle:?}; decided {decided:?}; inspected at {inspected_at}, results {results:?}; its line committed at {heard:?}"
        );
        assert_eq!(
            results[0],
            (
                inspected_at,
                mercs_sim::sensors::AcquisitionResult::NewlyIdentified
            ),
            "the inspection identifies the Leader"
        );
        assert!(line >= 0, "gene023S resolves to a sound");
        if corrections == BindingCorrections::Authored {
            assert!(bound.is_empty(), "both builds bind nothing");
            assert_eq!(decided, Some((1, Status::Succeeded)), "at the first pass");
            assert_eq!(heard.first(), Some(&1), "its line at the first pass");
        } else {
            assert_eq!(bound, vec![leader], "tied to the Leader");
            assert_eq!(idle, Status::Active, "held through the idle run");
            assert!(
                matches!(decided, Some((t, Status::Succeeded)) if t >= inspected_at),
                "succeeds on the inspection: {decided:?}"
            );
            assert_eq!(
                heard.first().copied(),
                decided.map(|d| d.0),
                "its line then, not before"
            );
        }
    }
}

/// **mcc4's "Do not destroy POW Barracks" narrowed to the three barracks**
/// (G14's follow-up; the owner: "It should be narrowed to the 3 barracks,
/// yes."): the 16-bit archive binds group 0's records 3 and 15 to all 32 of
/// the camp's buildings, so under `Authored` (both builds) destroying any of
/// them fails record 15, mandatory, and the mission; corrected they bind the
/// three barracks the 8-bit archive binds, a non-barracks building of the
/// camp destroyed leaves them holding, and a barracks destroyed fails them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc4s_barracks_record_fails_only_for_a_barracks() {
    use mercs_sim::mech::MechInput;
    use mercs_sim::mission::Status;
    use mercs_sim::unbound_targets::MCC7_POW_BARRACKS;
    let bytes = archive();
    let input = MechInput::default();
    let barracks = |p: mercs_sim::movement::Vector3| {
        MCC7_POW_BARRACKS
            .iter()
            .any(|[x, z]| (p.x - x).abs() <= 1.0 && (p.z - z).abs() <= 1.0)
    };
    for corrections in [BindingCorrections::Authored, BindingCorrections::Corrected] {
        let authored = runtime_with(
            &bytes,
            "mcc4scn1",
            UnboundTargets::Corrected,
            BindingCorrections::Authored,
        )
        .expect("mcc4 assembles");
        let mut runtime = runtime_with(&bytes, "mcc4scn1", UnboundTargets::Corrected, corrections)
            .expect("mcc4 assembles");
        let star = runtime.mission.player_star().expect("a player's star");
        let camp: Vec<_> = authored.bound[star][15].handles().to_vec();
        let bound: Vec<usize> = [3usize, 15]
            .iter()
            .map(|&r| runtime.bound[star][r].len())
            .collect();
        let piece_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime,
                        want_barracks: bool| {
            (0..runtime.scenery_statics.len()).find(|&i| {
                runtime.scenery_statics[i].is_some_and(|link| {
                    camp.contains(&link.handle)
                        && runtime
                            .world
                            .position(link.handle)
                            .is_some_and(|p| barracks(p) == want_barracks)
                })
            })
        };
        let status = |runtime: &mercs_sim::mission_runtime::MissionRuntime| -> Vec<Status> {
            [3usize, 15]
                .iter()
                .map(|&r| runtime.mission.objectives[star][r].status)
                .collect()
        };
        let whole = runtime.pilots[0].mech.sections;
        for _ in 0..400 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let idle = status(&runtime);
        let other = piece_of(&runtime, false);
        let other_down = other.is_some_and(|i| runtime.destroy_static_for_review(i));
        for _ in 0..10 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let after_other = status(&runtime);
        let star_after_other = runtime.mission.stars[star].status;
        let one = piece_of(&runtime, true);
        let one_down = one.is_some_and(|i| runtime.destroy_static_for_review(i));
        for _ in 0..10 {
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
        }
        let after_barracks = status(&runtime);
        println!(
            "mcc4 {corrections:?}: records 3 and 15 bound {bound:?} (the camp {}); idle {idle:?}; a non-barracks building (piece {other:?}) destroyed {other_down}: {after_other:?}, the star {star_after_other:?}; a barracks (piece {one:?}) destroyed {one_down}: {after_barracks:?}, the star {:?}",
            camp.len(),
            runtime.mission.stars[star].status
        );
        assert_eq!(camp.len(), 32, "the 16-bit archive binds the whole camp");
        assert!(idle.iter().all(|s| *s == Status::Active));
        assert!(other_down && one_down);
        if corrections == BindingCorrections::Authored {
            assert_eq!(bound, vec![32, 32]);
            assert!(
                after_other.iter().all(|s| *s == Status::Failed),
                "any building fails it"
            );
        } else {
            assert_eq!(bound, vec![3, 3], "the three barracks");
            assert!(
                after_other.iter().all(|s| *s == Status::Active),
                "another building leaves it holding: {after_other:?}"
            );
            assert!(
                after_barracks.iter().all(|s| *s == Status::Failed),
                "a barracks fails it: {after_barracks:?}"
            );
        }
    }
}

/// **Every identification objective of the archive, for the Enhanced HUD's
/// mark** (lane `hudmark`, 2026-12-08; ADR 0250): each record of the player's
/// star whose kind asks *has it been identified?* (`TARGETS_DISCOVERED` `0x8`,
/// `GROUP_DISCOVERY` `0x20`), with what it binds: the family of each target,
/// whether it is listed (a description) and shown at the start, whether it can
/// be destroyed (an actor; a static with hit points) and whether another record
/// of the star asks for it destroyed. One tab-separated row a record. A
/// diagnostic: `MERCS_CENSUS_SCENES` narrows the scenes.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_identification_objectives_of_the_archive() {
    use mercs_sim::ai::TargetFamily;
    use mercs_sim::mission::kind;
    let bytes = archive();
    let only: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES").ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .collect()
    });
    let resources = assembly::bwd_resources(&bytes);
    println!(
        "scene\tstar\trecord\tkind\trequirement\tlisted\tstart_visible\tdescription\ttargets\tfamilies\tdestroyable\tdestroy_objective_too\tpositions"
    );
    let mut records = 0;
    let mut scenes_with = 0;
    for scene in crate::helicopters::scenes(&bytes) {
        let lower = scene.to_ascii_lowercase();
        if lower.starts_with("mis") || only.as_ref().is_some_and(|o| !o.contains(&lower)) {
            continue;
        }
        let Some(runtime) = runtime_with(
            &bytes,
            &scene,
            UnboundTargets::Corrected,
            BindingCorrections::Corrected,
        ) else {
            println!("{scene}\tdoes not assemble");
            continue;
        };
        let tables = assembly::mission_tables(&assembly::closure_of(&resources, &scene));
        let Some(star) = runtime.mission.player_star() else {
            continue;
        };
        let spec = &runtime.mission.spec.stars[star];
        let table = tables.iter().find(|t| t.group_index == spec.group_index);
        let mut any = false;
        for (record, objective) in spec.objectives.iter().enumerate() {
            if objective.kind_mask & (kind::TARGETS_DISCOVERED | kind::GROUP_DISCOVERY) == 0 {
                continue;
            }
            any = true;
            records += 1;
            let handles = runtime.bound[star][record].handles();
            let description = table
                .and_then(|t| t.records.get(record))
                .map_or("", |r| r.description.trim());
            let families: Vec<String> = handles
                .iter()
                .map(|h| format!("{:?}", h.family()))
                .collect();
            let destroyable = handles
                .iter()
                .map(|h| match h.family() {
                    Some(TargetFamily::Actor) => "actor".to_owned(),
                    Some(TargetFamily::StaticWorldObject) => runtime
                        .world
                        .statics
                        .get(i32::from(h.slot()))
                        .map_or("?".to_owned(), |s| format!("static hp {}", s.hit_points)),
                    Some(TargetFamily::NavigationMarker) => "marker".to_owned(),
                    None => "?".to_owned(),
                })
                .collect::<Vec<_>>();
            let also_destroyed = spec.objectives.iter().enumerate().any(|(other, o)| {
                other != record
                    && o.kind_mask
                        & (kind::TARGET_STATUS | kind::ALL_TARGETS_PASS | kind::PROTECT_TARGETS)
                        != 0
                    && runtime.bound[star][other]
                        .handles()
                        .iter()
                        .any(|h| handles.contains(h))
            });
            let positions: Vec<String> = handles
                .iter()
                .map(|h| {
                    runtime.world.position(*h).map_or("?".to_owned(), |p| {
                        format!("({:.0},{:.0},{:.0})", p.x / 100.0, p.y / 100.0, p.z / 100.0)
                    })
                })
                .collect();
            println!(
                "{scene}\t{star}\t{record}\t{:#x}\t{:?}\t{}\t{}\t{description}\t{}\t{}\t{}\t{also_destroyed}\t{}",
                objective.kind_mask,
                objective.requirement,
                !description.is_empty(),
                objective.visible,
                handles.len(),
                families.join("+"),
                destroyable.join("+"),
                positions.join(" "),
            );
        }
        if any && std::env::var("MERCS_CENSUS_AROUND").is_ok() {
            around(&bytes, &scene, &runtime, table);
        }
        scenes_with += usize::from(any);
    }
    println!("identification census: {records} records in {scenes_with} scenes");
}

/// **What stands in a scene beside the things to identify**
/// (`MERCS_CENSUS_AROUND`): the star's lines, and every actor and named static
/// with what the readout calls it, what an inspection shows and its flags. How
/// `mercs_app::identify` sorts a record is read from this and the briefing.
#[cfg(feature = "instruments")]
fn around(
    bytes: &[u8],
    scene: &str,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    table: Option<&mtbl::MissionTable>,
) {
    for (record, line) in table.iter().flat_map(|t| t.records.iter().enumerate()) {
        if !line.description.trim().is_empty() {
            println!("  line {record}: {}", line.description.trim());
        }
    }
    if let Some(star) = runtime.mission.player_star() {
        for (record, spec) in runtime.mission.spec.stars[star]
            .objectives
            .iter()
            .enumerate()
        {
            println!(
                "  record {record}: kind {:#x} after {:?} controls {:?} visible {} binds {}",
                spec.kind_mask,
                spec.dependencies
                    .iter()
                    .map(|d| d.reference)
                    .collect::<Vec<_>>(),
                spec.control_target,
                spec.visible,
                runtime.bound[star]
                    .get(record)
                    .map_or(0, |b| b.handles().len()),
            );
        }
    }
    for (slot, marker) in runtime.world.markers.iter().enumerate() {
        println!(
            "  marker {slot} {:?} at ({:.0},{:.0},{:.0})",
            String::from_utf8_lossy(&marker.name).trim_end_matches('\0'),
            marker.position.x / 200.0,
            marker.position.y / 200.0,
            marker.position.z / 200.0,
        );
    }
    let Some(f) = flight(bytes, scene, stand_ins()) else {
        return;
    };
    let at = |handle| {
        runtime.world.position(handle).map_or(String::new(), |p| {
            format!("({:.0},{:.0},{:.0})", p.x / 200.0, p.y / 200.0, p.z / 200.0)
        })
    };
    let to_find = |handle| {
        let star = runtime.mission.player_star()?;
        runtime.mission.spec.stars[star]
            .objectives
            .iter()
            .enumerate()
            .find(|(record, objective)| {
                objective.kind_mask & 0x28 != 0
                    && runtime.bound[star][*record].handles().contains(&handle)
            })
            .map(|(record, _)| record)
    };
    for (index, handle) in runtime.actor_handles.iter().enumerate() {
        let Some(handle) = *handle else { continue };
        println!(
            "  actor {index} find {:?} group {} chassis {} label {:?} pilot {:?} flags {:#x} at {}",
            to_find(handle),
            runtime
                .ai
                .iter()
                .find(|a| a.actor_index == index)
                .map_or(-1, |a| i32::from(a.group)),
            f.chassis[index],
            f.labels[index],
            f.pilots[index],
            runtime.world.flags(handle).map_or(0, |flags| flags.0),
            at(handle),
        );
    }
    for placed in &f.statics {
        let find = to_find(placed.handle);
        if find.is_none() && placed.name.trim().is_empty() {
            continue;
        }
        println!(
            "  static find {find:?} {} key {} name {:?} contents {:?} hp {} flags {:#x} side {:?} at {}",
            placed.resource,
            placed.placement_key,
            placed.name,
            placed.contents,
            placed.hit_points,
            runtime
                .world
                .flags(placed.handle)
                .map_or(0, |flags| flags.0),
            runtime
                .world
                .statics
                .get(i32::from(placed.handle.slot()))
                .and_then(|s| s.allegiance),
            at(placed.handle),
        );
    }
}
