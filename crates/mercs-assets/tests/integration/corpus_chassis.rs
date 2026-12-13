//! Validates the chassis actor-data chain against the original archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`, which is not in this
//! repository and never will be. Run it against a legitimately owned copy:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_chassis:: -- --ignored --nocapture
//! ```
//!
//! The class histogram it asserts was published by an earlier investigation
//! that reached it through the disassembly rather than through this reader, so
//! agreement is a cross-check and not this code confirming itself.

use mercs_assets::chassis;
use mercs_formats::prj_directory;
use std::collections::BTreeMap;

/// Raw actor class against the number of chassis authoring it, from
/// `docs/behavior/articulated-controls-and-jump-jets.md`. Classes 6 and 7 have
/// dispatch entries but no authored record, and their absence is part of the
/// claim rather than a gap in it.
const PUBLISHED_CLASS_COUNTS: &[(i32, usize)] =
    &[(1, 67), (2, 24), (3, 13), (4, 6), (5, 13), (8, 2)];

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_chassis_resolves_its_class_and_torso_limit() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let bwd = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let mgeo = prj_directory::parse_group(&bytes, "MGEO").expect("MGEO group should parse");

    // The lookup the resolution needs, built once from the archive. `MGDF`
    // names are lower case and `MGEO` symbols upper, so the key is folded.
    let mut definitions = BTreeMap::new();
    for symbol in &mgeo.symbols {
        let Some(entry) = mgeo.resources.iter().find(|e| e.id == symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        if let Some(record) = chassis::model_definition(content) {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    println!("MGEO definitions: {}", definitions.len());
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    let mut classes: BTreeMap<i32, usize> = BTreeMap::new();
    let mut limits: BTreeMap<String, usize> = BTreeMap::new();
    let mut radii: BTreeMap<i32, Vec<f32>> = BTreeMap::new();
    let mut resolved = 0usize;
    let mut without_actor_data = 0usize;
    let mut unresolved: Vec<String> = Vec::new();

    for entry in &bwd.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        match chassis::actor_data_from_bwd(content, &lookup) {
            Ok(data) => {
                resolved += 1;
                *classes.entry(data.actor_class).or_default() += 1;
                *limits
                    .entry(format!("{}", data.torso_pan_limit_degrees))
                    .or_default() += 1;
                radii
                    .entry(data.actor_class)
                    .or_default()
                    .push(data.collision_radius);
            }
            // A world resource is not a chassis and carries neither record.
            // Only a resource that has one and not the other is a problem.
            Err(chassis::ChassisError::MissingActorClass)
            | Err(chassis::ChassisError::MissingModelDefinition)
            | Err(chassis::ChassisError::UnreadableBwd(_)) => without_actor_data += 1,
            Err(error) => unresolved.push(error.to_string()),
        }
    }

    println!("chassis resolved      : {resolved}");
    println!("resources without both: {without_actor_data}");
    println!("class counts          : {classes:?}");
    println!("torso-pan limits      : {limits:?}");
    for (class, values) in &radii {
        let mut sorted = values.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).expect("no NaN radius"));
        println!(
            "collision radius cls {class}: n={} min={} median={} max={}",
            sorted.len(),
            sorted[0],
            sorted[sorted.len() / 2],
            sorted[sorted.len() - 1]
        );
    }

    assert!(
        unresolved.is_empty(),
        "every MGDF name must resolve to an MGEO record; {} did not: {unresolved:?}",
        unresolved.len()
    );

    let expected: BTreeMap<i32, usize> = PUBLISHED_CLASS_COUNTS.iter().copied().collect();
    assert_eq!(
        classes, expected,
        "the class histogram must match the published table exactly"
    );

    // Distinct limits, on the basis this test walks. `mgeo.md` publishes **six**
    // distinct values for the same field and both figures are right: it counts
    // all 132 `MGEO` records, and 7 of those are named by no chassis at all —
    // among them the only record carrying 720. Stating the basis is the point;
    // comparing five against six without it would look like a refutation of a
    // specification that is correct.
    assert_eq!(definitions.len() - resolved, 7, "unreferenced MGEO records");
    assert_eq!(
        limits.keys().collect::<Vec<_>>(),
        vec!["0", "15", "361", "45", "90"],
        "five distinct limits across the 125 chassis that name a definition"
    );

    // **The collision radius, which is the same record two fields along.**
    //
    // The offset run that identifies it is in `COLLISION_RADIUS_FIELD`; what
    // this asserts is the corpus shape that has to hold if the identification
    // is right, because a radius and a unitless seventh field look identical
    // until you ask what the numbers are.
    //
    // Every one of the 125 is a whole number, which is what an authored world
    // distance looks like and what a scaled or packed quantity would not.
    let mechs = radii.get(&1).expect("class 1 is authored");
    assert_eq!(mechs.len(), 67, "class 1 chassis");
    for values in radii.values() {
        for radius in values {
            assert_eq!(radius.fract(), 0.0, "{radius} is not a whole unit");
            assert!(*radius >= 0.0, "{radius} is negative");
        }
    }

    // **Exactly one chassis in the archive authors zero**, and it is a class-3
    // stationary rather than a Mech. Recorded rather than tolerated: a zero
    // radius means the sweep separates to the other actor's radius alone, which
    // is the right answer for something that has no width of its own, and a
    // second one appearing would mean this reader had drifted onto a field that
    // is mostly zero.
    let zeroes: usize = radii.values().flatten().filter(|r| **r == 0.0).count();
    assert_eq!(zeroes, 1, "one authored zero radius, in class 3");
    assert!(
        radii.get(&3).expect("class 3 is authored").contains(&0.0),
        "the zero belongs to class 3"
    );

    // **A Mech's radius is a Mech's half-width**, which is the claim that makes
    // this a collision radius rather than a number. The 67 run from 100 to 890,
    // and the low end is the battle-armour records the class shares with Mechs —
    // `BODYARMR` authors 125 — so the band is checked rather than the extremes.
    // For comparison, the chassis models this project measures for the projectile
    // sweep give half-extents of 442 to 560.
    let mut sorted = mechs.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("no NaN radius"));
    assert_eq!(sorted[0], 100.0, "the smallest class-1 record");
    assert_eq!(
        sorted[sorted.len() - 1],
        890.0,
        "the largest class-1 record"
    );
    let walkers: Vec<f32> = sorted.iter().copied().filter(|r| *r >= 400.0).collect();
    assert_eq!(walkers.len(), 63, "class-1 records at Mech scale");
    assert!(
        walkers.iter().all(|r| (440.0..=890.0).contains(r)),
        "every Mech-scale radius is a plausible half-width: {walkers:?}"
    );

    // Every one is a whole number of degrees. That is what identifies the field
    // as an angle rather than the unitless quantity the format specification
    // could only record it as, and it is the claim this reader rests on.
    for value in limits.keys() {
        let degrees: f32 = value.parse().expect("limit should be numeric");
        assert_eq!(degrees.fract(), 0.0, "{degrees} is not a whole degree");
        assert!(
            (0.0..=720.0).contains(&degrees),
            "{degrees} is outside any plausible pan limit"
        );
    }
}

/// **Every weapon the archive ships resolves to a body location.**
///
/// A weapon's mount is not on its own record: its equipment code appears again as
/// one of the critical-slot codes of the location it is mounted in, and that join
/// is what says where its shots leave the Mech from. So the join has to hold over
/// the whole corpus, not on one chassis.
///
/// Three figures, and each says something different:
///
/// - **not one weapon of 1,370 fails to resolve.** A miss would be a silent
///   fallback to the caller's shared muzzle height for that weapon alone;
/// - **three resolve to two locations**, and each of the three pairs a torso with
///   the arm on the same side, so the side is never in doubt. First match wins,
///   which is the original's own scan order;
/// - **not one sits past its location's active slot count.** The classic path
///   scans all twelve codes and this reader does too, but the archive never
///   exercises the difference — so that behaviour is held by a unit test rather
///   than by this one.
///
/// The distribution is the corroboration: the two arms come out at 338 and 333
/// and the two side torsos at 252 and 269, near-symmetric pairs at exactly the
/// positions the record's own ordering puts them — and the head at 54 against one
/// weapon in each leg, which is the shape of a `BattleTech` loadout.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_weapon_resolves_to_one_body_location() {
    use mercs_formats::mek;

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");

    let mut weapons = 0usize;
    let mut unresolved = 0usize;
    let mut ambiguous = 0usize;
    let mut past_the_active_count = 0usize;
    let mut per_location = [0usize; 8];

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(config) = mek::parse(content) else {
            continue;
        };
        if config.pieces.len() != 8 {
            continue;
        }
        for weapon in &config.weapons {
            weapons += 1;
            let Ok(code) = u16::try_from(weapon.equipment_code) else {
                unresolved += 1;
                continue;
            };
            let holding: Vec<usize> = config
                .pieces
                .iter()
                .enumerate()
                .filter(|(_, piece)| piece.critical_slots.contains(&code))
                .map(|(index, _)| index)
                .collect();
            match holding.as_slice() {
                [] => unresolved += 1,
                [only] => {
                    per_location[*only] += 1;
                    if !config.pieces[*only].active_critical_slots().contains(&code) {
                        past_the_active_count += 1;
                    }
                }
                [first, ..] => {
                    ambiguous += 1;
                    per_location[*first] += 1;
                }
            }
        }
    }

    let names = [
        "head", "l torso", "c torso", "r torso", "l arm", "r arm", "l leg", "r leg",
    ];
    println!("weapon records: {weapons}");
    println!("  unresolved: {unresolved}, in two locations: {ambiguous}");
    println!("  past the active slot count: {past_the_active_count}");
    for (index, name) in names.into_iter().enumerate() {
        println!("  {index} {name:<8} {}", per_location[index]);
    }

    assert_eq!(weapons, 1_370, "the weapon corpus has moved");
    assert_eq!(
        unresolved, 0,
        "{unresolved} weapons have no location holding their code"
    );
    assert_eq!(ambiguous, 3, "the ambiguous weapons have moved");
    assert_eq!(
        past_the_active_count, 0,
        "the archive now uses the residue slots, so the all-twelve scan is observable"
    );
    // Near-symmetric left/right pairs at the ordering's own positions.
    assert_eq!((per_location[4], per_location[5]), (338, 333), "the arms");
    assert_eq!((per_location[1], per_location[3]), (252, 269), "the torsos");
    assert_eq!(
        (per_location[0], per_location[2]),
        (54, 122),
        "head and centre torso"
    );
    assert_eq!(
        (per_location[6], per_location[7]),
        (1, 1),
        "one weapon in each leg"
    );
}

/// **Every pair the archive's own spawns author builds a Mech**, and the jump
/// rating survives into the built chassis.
///
/// This is what `--mech` on the client flies, and its whole point is that a
/// harness can choose a jump-capable Mech to test a jump with — every mission in
/// the archive names the player one that mostly has none. A pair that listed but
/// would not build would be an offer the client could not keep.
#[test]
#[ignore]
fn every_spawnable_pair_builds_the_mech_it_advertises() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let roster = mercs_assets::mission_runtime::spawnable_mechs(&bytes);
    assert!(
        roster.len() > 40,
        "only {} spawnable pairs, which is too few to be the whole archive",
        roster.len()
    );

    let jump_capable = roster.iter().filter(|entry| entry.jump > 0).count();
    println!(
        "{} pairs, {jump_capable} of them with jump jets",
        roster.len()
    );

    for entry in &roster {
        let built = mercs_assets::mission_runtime::mech_from_pair(
            &bytes,
            &entry.chassis,
            &entry.configuration,
            &(mercs_sim::weapon_catalog::class
                as fn(u32) -> Option<mercs_sim::weapons::WeaponClass>),
            // The archive's own numbers: this corpus measures what the `MEK`
            // authored, not the shipped balance. See ADR 0014.
            1.0,
        );
        let Some(mech) = built else {
            panic!(
                "{} on {} is listed as spawnable and does not build",
                entry.configuration, entry.chassis
            );
        };
        assert_eq!(
            mech.spec.jump, entry.jump,
            "{} advertises jump {} and built {}",
            entry.configuration, entry.jump, mech.spec.jump
        );
        assert_eq!(mech.spec.actor_class, 1, "{} is not a Mech", entry.chassis);
        // The two extents the collision solver reads. A zero radius is an actor
        // nothing can hit and a zero clearance puts the swept segment on the floor.
        assert!(
            mech.spec.collision_radius > 0.0 && mech.spec.vertical_extent > 0.0,
            "{} on {} authors no collision extents",
            entry.configuration,
            entry.chassis
        );
        // **A jump rating has to reach the charge**, or `--mech` would offer a
        // Mech that still cannot leave the ground.
        assert_eq!(
            mech.jump_capable(),
            entry.jump > 0,
            "{} has jump {} and jump_capable() {}",
            entry.configuration,
            entry.jump,
            mech.jump_capable()
        );
    }

    assert!(
        jump_capable > 0,
        "no spawnable Mech has jump jets, so there is nothing to test a jump with"
    );
}

/// **Every weapon the original's `MEK` join places differently from a
/// first-match join**, the census behind `RULE` 98: the original scans every
/// location's twelve codes with no break, so the last location holding the
/// code wins, and stores a leg weapon as its side torso (6 to 1, 7 to 3).
///
/// Prints one line per moved weapon: configuration, its display name, the
/// equipment code, the first match and where the original puts it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_weapon_the_original_join_moves() {
    use mercs_formats::mek;
    use mercs_sim::mek_join::MekJoin;

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");
    let names = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];
    let (mut weapons, mut last_match, mut from_a_leg) = (0usize, 0usize, 0usize);
    let mut moved = Vec::new();
    for symbol in &group.symbols {
        let Some(entry) = group.resources.iter().find(|e| e.id == symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(config) = mek::parse(content) else {
            continue;
        };
        if config.pieces.len() != 8 {
            continue;
        }
        for weapon in &config.weapons {
            weapons += 1;
            let Ok(code) = u16::try_from(weapon.equipment_code) else {
                continue;
            };
            let holding = |piece: &mek::MekPiece| piece.critical_slots.contains(&code);
            let first = config.pieces.iter().position(holding);
            let last = config.pieces.iter().rposition(holding);
            let original =
                chassis::body_location(&config, weapon.equipment_code, MekJoin::Original);
            assert_eq!(
                chassis::body_location(&config, weapon.equipment_code, MekJoin::FirstMatch)
                    .map(usize::from),
                first,
                "the first match"
            );
            assert_eq!(
                original,
                last.map(|l| match l {
                    6 => 1,
                    7 => 3,
                    other => u8::try_from(other).expect("eight locations"),
                }),
                "the join's own reading"
            );
            if first == original.map(usize::from) {
                continue;
            }
            if first != last {
                last_match += 1;
            }
            if matches!(last, Some(6 | 7)) {
                from_a_leg += 1;
            }
            let name = |l: Option<usize>| l.map_or("none", |l| names[l]);
            moved.push(format!(
                "{:<9} {:<24} code {:>5}: {} -> {}",
                symbol.name,
                config.display_name,
                code,
                name(first),
                name(original.map(usize::from)),
            ));
        }
    }
    println!(
        "weapon records: {weapons}; moved by the original's join: {}",
        moved.len()
    );
    println!("  last match wins: {last_match}; a leg weapon to its side torso: {from_a_leg}");
    for line in &moved {
        println!("  {line}");
    }
    assert_eq!(weapons, 1_370, "the weapon corpus has moved");
    assert_eq!(
        (last_match, from_a_leg),
        (3, 2),
        "the moved weapons have changed"
    );
}

/// **Who carries the five weapons the original's join moves**: every spawn of
/// every mission scene whose configuration is one of the three
/// (`every_weapon_the_original_join_moves`), with the scene's player Mech
/// marked, and the campaign's offered configurations among them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_spawn_of_a_mech_the_original_join_moves() {
    use mercs_assets::mission_runtime as assembly;
    const MOVED: [&str; 3] = ["asafastd", "cat01std", "nga00std"];
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let resources = assembly::bwd_resources(&bytes);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let mut spawns: BTreeMap<String, usize> = BTreeMap::new();
    let mut player = Vec::new();
    let mut scenes = 0;
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        if closure.is_empty() {
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let players = assembly::player_mech(&bytes, &groups, &catalog, 1.0)
            .map(|p| p.configuration.to_ascii_lowercase());
        let mut here = BTreeMap::<String, usize>::new();
        for member in &groups.members {
            let configuration = member.configuration.to_ascii_lowercase();
            if MOVED.contains(&configuration.as_str()) {
                *here.entry(configuration).or_default() += 1;
            }
        }
        if let Some(configuration) = &players
            && MOVED.contains(&configuration.as_str())
        {
            player.push(format!("{scene} {configuration}"));
        }
        if !here.is_empty() {
            scenes += 1;
            println!("{scene:<9} {here:?} player {players:?}");
        }
        for (configuration, count) in here {
            *spawns.entry(configuration).or_default() += count;
        }
    }
    println!("{scenes} scenes spawn one of the three; spawns {spawns:?}");
    println!("player Mechs among them: {player:?}");
}
