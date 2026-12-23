// **What a career's debrief may offer as salvage, the whole archive over**
// (ADR 0308). Every mission scene a definition flies whose salvage the
// career mode's gate allows (`salvage::contract_allowed`), built with the
// client's own `build_mission` and a career's launch; then every actor of
// it destroyed in turn, by the player, and handed to the client's own
// `mission_recovery`, which is what the debrief's pile is. A wreck the
// recovery keeps is an offer; its configuration says whether it is a Mech
// a player may own.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --release --bin mercs-client salvage_census_tests -- --ignored --nocapture --test-threads=1
// ```

use super::*;
use mercs_campaign::career::Mode;
use mercs_campaign::progression::ResourceSource;
use mercs_shell::Screen;
use mercs_shell::shell::View;
use std::collections::BTreeMap;

fn archive() -> Archive {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    Archive::open(std::fs::read(path).unwrap()).unwrap()
}

/// Every definition the career mode's gate lets offer salvage, by the scene
/// it flies (lower case), the definitions in name order.
fn salvage_scenes(source: &Archive) -> BTreeMap<String, Vec<String>> {
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut scenes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if mercs_campaign::progression::is_random(&name) {
            continue;
        }
        let Ok(contract) = mercs_campaign::progression::load_definition(&name, source) else {
            continue;
        };
        if !mercs_campaign::salvage::contract_allowed(&contract, Mode::MercenaryCommander) {
            continue;
        }
        scenes
            .entry(contract.scenario.to_ascii_lowercase())
            .or_default()
            .push(name);
    }
    for definitions in scenes.values_mut() {
        definitions.sort();
        definitions.dedup();
    }
    scenes
}

/// A career Mech of `configuration` for a launch's seat.
fn seat(source: &Archive, identity: i32, configuration: &str) -> mercs_campaign::career::LanceSlot {
    mercs_campaign::career::LanceSlot {
        mech: mercs_campaign::career::Mech {
            identity: Some(identity),
            chassis_key: configuration[..3].into(),
            designation: configuration.into(),
            era_year: 3050,
            technology_base: 0,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: source.mek(configuration).unwrap(),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        },
        person: None,
        person_name: "Census pilot".into(),
        attributes: [0; 8],
        livery: None,
    }
}

/// `scene` launched as a career launches it, a Timber Wolf and a lance of
/// three.
fn flown(source: &Archive, scene: &str) -> (crate::Client, Flight) {
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let launch = Launch {
        generated: None,
        crest: None,
        scene: scene.into(),
        player: seat(source, 10, "tbr00std"),
        lance: vec![
            seat(source, 11, "tbr00std"),
            seat(source, 12, "tbr00std"),
            seat(source, 13, "tbr00std"),
        ],
        aerotech: None,
        star_index: 0,
        ruleset: mercs_campaign::ruleset::Ruleset::ENHANCED,
    };
    let sound = crate::audio::SoundHost::null(&bytes);
    let Some(MissionBuild {
        client, closure, ..
    }) = build_mission(&bytes, &path, &[], None, Some(&launch), sound)
    else {
        panic!("{scene}: the mission should build");
    };
    let flight = Flight {
        launch,
        career_flies: career_lance_reaches(&closure),
        abandoned: false,
        flies_again: false,
        over_since: None,
    };
    (client, flight)
}

/// One actor of a built mission, as the census reads it.
#[derive(Debug, Clone)]
struct Wreck {
    ai: usize,
    class: i32,
    configuration: String,
    chassis: String,
    label: String,
    own_group: bool,
    allegiance: Option<mercs_sim::ai::ActorAllegiance>,
}

/// Actor `ai` destroyed with its centre torso gone, killed by the player,
/// and the recovery read; then put back as it was. The recovery's record for
/// it, if it keeps one.
fn killed_by_the_player(
    client: &mut crate::Client,
    flight: &Flight,
    ai: usize,
) -> Option<mercs_campaign::salvage::Recovery> {
    let by = client.runtime.player_shot_source();
    let index = client.runtime.ai[ai].actor_index;
    let handle = client.runtime.actor_handles.get(index).copied().flatten();
    let saved = client.runtime.ai[ai].mech.clone();
    let killer = handle.and_then(|h| client.runtime.killed_by.get(&h.0).copied());
    {
        let mech = &mut client.runtime.ai[ai].mech;
        mech.sections[2].front_armor = 0.0;
        mech.sections[2].internal = 0.0;
        mech.sections_at_death = Some(mech.sections);
        mech.destroyed = true;
    }
    if let Some(h) = handle {
        client.runtime.killed_by.insert(h.0, Some(by));
    }
    let mut records = mission_recovery(client, flight);
    client.runtime.ai[ai].mech = saved;
    if let Some(h) = handle {
        match killer {
            Some(k) => client.runtime.killed_by.insert(h.0, k),
            None => client.runtime.killed_by.remove(&h.0),
        };
    }
    assert!(records.len() <= 1, "one wreck, one record: {records:?}");
    records.pop()
}

fn wrecks(client: &crate::Client) -> Vec<Wreck> {
    let runtime = &client.runtime;
    runtime
        .ai
        .iter()
        .enumerate()
        .map(|(ai, actor)| {
            let index = actor.actor_index;
            let text = |list: &Vec<String>| list.get(index).cloned().unwrap_or_default();
            Wreck {
                ai,
                class: actor.mech.spec.actor_class,
                configuration: text(&client.actor_configurations).to_ascii_lowercase(),
                chassis: text(&client.actor_chassis).to_ascii_lowercase(),
                label: text(&client.actor_labels),
                own_group: actor.group == runtime.pilots[0].group,
                allegiance: runtime
                    .actor_handles
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|h| runtime.world.actors.get(i32::from(h.slot())))
                    .and_then(|o| o.allegiance),
            }
        })
        .collect()
}

/// An offer the census found: the scene, the actor, the record's chassis
/// and whether the salvage screen resolves it into a wreck.
#[derive(Debug, Clone)]
struct Offer {
    scene: String,
    wreck: Wreck,
    record: String,
    resolves: bool,
}

/// **The census** (step one): every actor a won mission's debrief could
/// offer as salvage, on every scene a definition with salvage rights flies,
/// and of those the offers whose configuration is no Mech a player may own
/// (its key has no chassis row). Since ADR 0308 there are none.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn census_of_what_a_debrief_may_offer_as_salvage() {
    let source = archive();
    let scenes = salvage_scenes(&source);
    let definitions: usize = scenes.values().map(Vec::len).sum();
    println!(
        "salvage census: {} scenes flown by {definitions} definitions with salvage",
        scenes.len()
    );
    let mut offers: Vec<Offer> = Vec::new();
    let mut actors = 0;
    for (scene, flown_by) in &scenes {
        let (mut client, flight) = flown(&source, scene);
        let found = wrecks(&client);
        actors += found.len();
        let mut here = 0;
        for wreck in found {
            let Some(record) = killed_by_the_player(&mut client, &flight, wreck.ai) else {
                continue;
            };
            here += 1;
            let resolves =
                mercs_campaign::salvage::Candidate::from_record(&record, 0, &source).is_some();
            println!(
                "salvage census: {scene} offers ai {:>2} class {} {:<9} on {:<9} {:<26} own {} {:?}: record {} ({}), chassis row for the configuration {}",
                wreck.ai,
                wreck.class,
                wreck.configuration,
                wreck.chassis,
                format!("{:?}", wreck.label),
                wreck.own_group,
                wreck.allegiance,
                record.chassis,
                if resolves {
                    "resolves"
                } else {
                    "does not resolve"
                },
                mercs_campaign::catalog::a_players_mech(&wreck.configuration),
            );
            offers.push(Offer {
                scene: scene.clone(),
                wreck,
                record: record.chassis,
                resolves,
            });
        }
        println!(
            "salvage census: {scene} ({}) {here} offer(s)",
            flown_by.join(" ")
        );
    }
    let not_mechs: Vec<&Offer> = offers
        .iter()
        .filter(|o| !mercs_campaign::catalog::a_players_mech(&o.wreck.configuration))
        .collect();
    let mut by_scene: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for o in &not_mechs {
        by_scene.entry(&o.scene).or_default().push(format!(
            "{} {:?} as {}{}",
            o.wreck.configuration,
            o.wreck.label,
            o.record,
            if o.resolves { "" } else { " (unresolved)" }
        ));
    }
    // A Mech's configuration flown on another Mech's chassis: offered as
    // the chassis's stock Mech (item 70's pairing), counted apart.
    let other_chassis = offers
        .iter()
        .filter(|o| {
            mercs_campaign::catalog::a_players_mech(&o.wreck.configuration)
                && !o
                    .record
                    .eq_ignore_ascii_case(&format!("{}00", &o.wreck.configuration[..3]))
        })
        .map(|o| format!("{}:{}:{}", o.scene, o.wreck.configuration, o.record))
        .collect::<Vec<_>>();
    println!(
        "salvage census: {actors} actors, {} offers, {} not a Mech a player may own, on {} scene(s)",
        offers.len(),
        not_mechs.len(),
        by_scene.len()
    );
    for (scene, list) in &by_scene {
        println!("salvage census: not a Mech: {scene}: {}", list.join("; "));
    }
    println!(
        "salvage census: a Mech's configuration offered as another chassis: {other_chassis:?}"
    );
    assert!(
        not_mechs.is_empty(),
        "a debrief offers {} wreck(s) that are no Mech a player may own: {by_scene:?}",
        not_mechs.len()
    );
    assert!(
        offers.len() > 100,
        "the census found too few offers to mean anything"
    );
}

/// **The Clans' Jenner is recorded as the Jenner IIC it is** (`RULE` 155,
/// ADR 0329): `dom1scn1`'s, killed by the player, leaves one hostile wreck
/// credited to him, under its chassis's key, and the record resolves to the
/// Jenner IIC's own configuration. Under the rule before
/// (`MERCS_CLAN_JENNER=isjenner`) it was the Inner Sphere's Jenner. The
/// mission itself offers no salvage.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_clans_jenner_leaves_a_jenner_iic() {
    let source = archive();
    let (mut client, flight) = flown(&source, "dom1scn1");
    let wreck = wrecks(&client)
        .into_iter()
        .find(|w| w.configuration == "jnr00std")
        .expect("dom1scn1's Clan Jenner");
    println!("the Clans' Jenner: {wreck:?}");
    let record = killed_by_the_player(&mut client, &flight, wreck.ai).expect("its record");
    let candidate =
        mercs_campaign::salvage::Candidate::from_record(&record, 0, &source).expect("resolves");
    println!(
        "the Clans' Jenner: record {}, {}",
        record.chassis, candidate.mech.designation
    );
    assert_eq!(wreck.chassis, "jenner");
    assert_eq!(record.chassis, "jnr00");
    assert_eq!(record.label, "Unknown Mech");
    assert!(
        candidate.mech.designation.eq_ignore_ascii_case("jnr00std"),
        "{}",
        candidate.mech.designation
    );
}

/// A company of its own, in a folder of its own.
fn scratch_store(name: &str) -> SaveStore {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "mercs-salvage-census-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    SaveStore::new(root)
}

/// A new career company, deployed on its first story contract, ready to fly
/// any definition put in its place.
fn deployed(source: &Archive, store: &SaveStore) -> Shell {
    let mut shell = Shell::new(store.clone());
    shell.form.unit_name = "Census".into();
    shell.form.player_name = "Pilot".into();
    assert_eq!(shell.form.mode, Mode::MercenaryCommander);
    assert!(matches!(shell.found_company(source), Effect::Saved(_)));
    shell.finish_cinematic();
    let story = shell
        .contract
        .as_ref()
        .unwrap()
        .offers
        .iter()
        .position(|o| o.launchable && !o.random)
        .expect("a story offer");
    shell.select_offer(story);
    shell.accept_offer(source);
    assert!(
        matches!(shell.depart(source), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
    shell
}

/// **One case end to end** (step one): Luthien's first mission
/// (`lut1cam1`, which the gate lets offer salvage), launched by a career,
/// built by the client, the first enemy of the Mech class whose
/// configuration is no Mech a player may own killed by the player with its
/// head shot off (the other seven sections whole, so a Mech would be
/// storable outright), the mission won and returned to the shell. Before
/// ADR 0308 the debrief offered the Elemental's wreck as `isb00` and a
/// career could store it; this prints what the career then held. Since,
/// the recovery keeps no record for it and the debrief offers no pile.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_elemental_killed_by_the_player_is_no_salvage() {
    let source = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let store = scratch_store("case");
    let mut shell = deployed(&source, &store);
    shell.contract =
        Some(mercs_campaign::progression::load_definition("lut1cam1", &source).unwrap());
    let Effect::Launch(launch) = shell.launch() else {
        panic!("no launch: {:?}", shell.take_notice());
    };
    let launch = *launch;
    assert!(
        launch.scene.eq_ignore_ascii_case("lut1scn1"),
        "{}",
        launch.scene
    );
    let sound = crate::audio::SoundHost::null(&bytes);
    let Some(MissionBuild {
        mut client,
        closure,
        ..
    }) = build_mission(&bytes, &path, &[], None, Some(&launch), sound)
    else {
        panic!("lut1scn1: the mission should build");
    };
    let flight = Flight {
        launch: launch.clone(),
        career_flies: career_lance_reaches(&closure),
        abandoned: false,
        flies_again: false,
        over_since: None,
    };
    let wreck = wrecks(&client)
        .into_iter()
        .find(|w| {
            w.class == 1
                && w.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                && !mercs_campaign::catalog::a_players_mech(&w.configuration)
                // On a chassis the table names, as the recovery finds its row:
                // the turrets' chassis has none, and they were never offered.
                && mercs_campaign::catalog::CHASSIS.iter().any(|row| {
                    row.stem
                        .chars()
                        .take(8)
                        .collect::<String>()
                        .eq_ignore_ascii_case(&w.chassis)
                })
        })
        .expect("lut1scn1 fields an enemy of the Mech class that is no Mech on a named chassis");
    println!("salvage case: lut1scn1 ai {} {wreck:?}", wreck.ai);
    {
        let by = client.runtime.player_shot_source();
        let index = client.runtime.ai[wreck.ai].actor_index;
        let handle = client.runtime.actor_handles[index].unwrap();
        let mech = &mut client.runtime.ai[wreck.ai].mech;
        mech.sections[0].front_armor = 0.0;
        mech.sections[0].rear_armor = 0.0;
        mech.sections[0].internal = 0.0;
        mech.sections_at_death = Some(mech.sections);
        mech.destroyed = true;
        client.runtime.killed_by.insert(handle.0, Some(by));
    }
    let resources = assembly::bwd_resources(&bytes);
    let result = crate::checklist_saves::scene_result(&resources, &launch.scene, true);
    let returned = returned_from(&client, &flight, result, launch.ruleset);
    drop(client);
    let recovery: Vec<(String, String)> = returned
        .recovery
        .iter()
        .map(|r| (r.chassis.clone(), r.label.clone()))
        .collect();
    println!("salvage case: the recovery's records {recovery:?}");
    assert!(matches!(shell.mission_returned(returned), Effect::Saved(_)));
    assert_eq!(shell.screen, Screen::Debrief);
    let gate = shell.debrief.as_ref().unwrap().salvage_allowed;
    let pile = shell.has_salvage();
    println!("salvage case: the debrief's gate {gate}, a pile {pile}");
    assert!(gate, "lut1cam1 pays salvage");
    if pile {
        let career = shell.career.clone().unwrap();
        assert_eq!(
            shell.open_salvage(&source),
            Effect::None,
            "{:?}",
            shell.notice
        );
        let View::Salvage(view) = shell.view(&source) else {
            panic!("not the salvage screen");
        };
        for w in &view.wrecks {
            println!(
                "salvage case: the pile offers {:?}, {} t, storable {}, {} part(s), lost {:?}",
                w.name, w.tonnage, w.storable, w.parts, w.lost
            );
        }
        let stored = shell.store_salvage();
        println!(
            "salvage case: STORE MECH: {stored:?} {:?}",
            shell.take_notice()
        );
        let accepted = shell.accept_salvage_leaving_the_rest();
        println!(
            "salvage case: ACCEPT: {accepted:?} {:?}",
            shell.take_notice()
        );
        let after = shell.career.clone().unwrap();
        let before: Vec<_> = career.hangar.iter().map(|m| m.identity).collect();
        if let Some(mech) = after.hangar.iter().find(|m| !before.contains(&m.identity)) {
            println!(
                "salvage case: the hangar holds {} ({}), chassis key {}, display name {:?}, {} t, era {}, {} section(s), {} weapon(s), repair reference {}",
                mech.designation,
                mercs_campaign::catalog::chassis_by_key(&mech.chassis_key)
                    .map_or("no chassis row", |row| row.stem),
                mech.chassis_key,
                mech.config.display_name,
                mech.config.tonnage,
                mech.era_year,
                mech.config.pieces.len(),
                mech.config.weapons.len(),
                mech.repair_config.is_some()
            );
            let year = shell.contract.as_ref().unwrap().campaign_year;
            println!(
                "salvage case: valued {} in {year}",
                mercs_campaign::lab::valuation(mech, year)
            );
            shell.screen = Screen::Hangar;
            if let View::Hangar(bay) = shell.view(&source) {
                for row in bay
                    .owned
                    .iter()
                    .filter(|r| r.mech.identity == mech.identity)
                {
                    println!(
                        "salvage case: the Mech bay lists {:?} (model {:?}, {}), {} t, value {}, repair {}, sells for {}",
                        row.mech.display_name,
                        row.mech.model,
                        row.mech.designation,
                        row.mech.tonnage,
                        row.mech.value,
                        row.mech.repair_cost,
                        row.price
                    );
                }
            }
            let reference = mech
                .repair_config
                .clone()
                .unwrap_or_else(|| mech.config.clone());
            let plan = mercs_campaign::lab::repair_plan(&after, mech, &reference, [true; 8]);
            println!(
                "salvage case: repair: charge {}, {} need(s), refusal {:?}",
                plan.charge,
                plan.needs.len(),
                plan.refusal
            );
            let (mut sold, mut offered) = (
                after.clone(),
                shell.contract.as_ref().unwrap().offered.clone(),
            );
            println!(
                "salvage case: sale {:?}",
                mercs_campaign::lab::bay_sell(
                    &mut sold,
                    &mut offered,
                    mech.identity.unwrap(),
                    year
                )
                .map(|_| sold.balance - after.balance)
            );
            let mut flying = launch.clone();
            flying.player.mech = mech.clone();
            let sound = crate::audio::SoundHost::null(&bytes);
            match build_mission(&bytes, &path, &[], None, Some(&flying), sound) {
                Some(built) => println!(
                    "salvage case: launched in it on {}: chassis {}, configuration {}, {} t, {} weapon(s)",
                    flying.scene,
                    built.client.player_chassis,
                    built.client.player_configuration,
                    built.client.runtime.pilots[0].mech.spec.tonnage,
                    built.client.runtime.pilots[0].mech.spec.weapons.len()
                ),
                None => println!("salvage case: a launch in it does not build"),
            }
        }
    }
    assert!(
        recovery.is_empty(),
        "the recovery keeps a record for {}: {recovery:?}",
        wreck.configuration
    );
    assert!(!pile, "the debrief offers a pile");

    // **A career saved before ADR 0308 with one stored** (step 4): the
    // record the recovery kept for this wreck before (`isb00`, the row of
    // the chassis it stands on), on a pile saved with the career, stored and
    // accepted as then; then the career loaded again. It is left as it is:
    // the load keeps it, and it flies, repairs and sells as before.
    let mut career = shell.career.clone().unwrap();
    let mut sections = [[5, 5, 5]; 8];
    sections[0] = [0; 3];
    career.pending_salvage = vec![mercs_campaign::salvage::Recovery {
        chassis: "isb00".into(),
        label: wreck.label.clone(),
        sections,
        rolls: [99; 96],
        gift: false,
        company: None,
        name: None,
    }];
    let owned: Vec<_> = career.hangar.iter().map(|m| m.identity).collect();
    shell.career = Some(career);
    assert_eq!(
        shell.open_salvage(&source),
        Effect::None,
        "{:?}",
        shell.notice
    );
    assert_eq!(shell.store_salvage(), Effect::None, "{:?}", shell.notice);
    assert!(matches!(
        shell.accept_salvage_leaving_the_rest(),
        Effect::Saved(_)
    ));
    let mut resumed = Shell::new(store.clone());
    resumed.install(store.load(mercs_shell::saves::AUTOSAVE).unwrap());
    assert_eq!(
        resumed.career, shell.career,
        "the load keeps the career as saved"
    );
    let career = resumed.career.as_ref().unwrap();
    let held = career
        .hangar
        .iter()
        .find(|m| !owned.contains(&m.identity))
        .expect("the stored wreck is in the hangar");
    assert!(
        !mercs_campaign::catalog::a_players_mech(&held.designation),
        "{}: what an earlier build stored is no Mech a player may own",
        held.designation
    );
    let year = resumed.contract.as_ref().unwrap().campaign_year;
    let (mut sold, mut offered) = (
        career.clone(),
        resumed.contract.as_ref().unwrap().offered.clone(),
    );
    let credit =
        mercs_campaign::lab::bay_sell(&mut sold, &mut offered, held.identity.unwrap(), year)
            .map(|_| sold.balance - career.balance);
    println!(
        "salvage case: a career saved holding {} ({:?}) loads with it, valued {}, sells for {credit:?}",
        held.designation,
        held.config.display_name,
        mercs_campaign::lab::valuation(held, year)
    );
    assert!(credit.is_ok_and(|c| c > 0), "it still sells");
}
