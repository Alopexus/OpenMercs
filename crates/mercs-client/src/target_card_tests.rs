//! **What a target's card says of it**, against the readout over its box:
//! the name of a Mech nobody has named yet, and the weapons of a unit that
//! cannot fire any. Archive-backed where the missions are read.
use crate::designations::{Side, card_name};

/// **A Mech labelled `Unknown Mech` reads so on its card**, on every page
/// drawn from it, and gives no variant code: `sig1scn1`'s are Timber Wolves
/// and the like, which the pages named by their chassis while the readout
/// over the box said *Unknown Mech*. A Mech with a label of its own is
/// still named by its chassis.
#[test]
fn an_unknown_mechs_card_reads_as_its_label_does() {
    for side in [Side::InnerSphere, Side::Clan] {
        for (label, shown) in [
            ("Unknown Mech", "UNKNOWN MECH"),
            ("UNKNOWN MECH", "UNKNOWN MECH"),
            ("  Unknown Mech ", "UNKNOWN MECH"),
        ] {
            assert_eq!(
                card_name("TIMBRWLF", "tbr00std", label, &[], side),
                (shown.to_owned(), None),
                "{label:?} from {side:?}"
            );
        }
        // A unit with no catalogue row reads its own label, as before.
        assert_eq!(
            card_name("DROPA", "kdk00std", "Unknown Dropship", &[], side),
            ("UNKNOWN DROPSHIP".to_owned(), None)
        );
    }
    assert_eq!(
        card_name("TIMBRWLF", "tbr00std", "SJ Mad Cat", &[], Side::InnerSphere).0,
        "MAD CAT"
    );
    // A pilot's own name in a net game is not a label that hides a Mech.
    assert_eq!(
        card_name("CATAPULT", "cat00std", "Unknowns", &[], Side::InnerSphere).0,
        "CATAPULT"
    );
}

/// The mission `scene` built as a flight is.
fn flown(bytes: &[u8], path: &str, scene: &str) -> crate::Client {
    let sound = crate::audio::SoundHost::null(bytes);
    let crate::MissionBuild { client, .. } =
        crate::build_mission(bytes, path, &[scene.to_owned()], None, None, sound)
            .unwrap_or_else(|| panic!("{scene} builds"));
    client
}

/// **Every actor the archive labels `Unknown`, and what each page's card
/// calls it** (its 108 mission scenes): the card's name is the label, as the
/// readout over its box, with no variant code, and so is its line in the
/// combat log. Beside them, every Clan design a mission before the naming
/// (`designations::before_the_clans`) labels otherwise: the pages name those
/// as the readout does not, and there are none.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_unknown_label_reads_unknown_on_its_card() {
    use crate::{assembly, designations};
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let resources = assembly::bwd_resources(&bytes);
    let (mut unknown, mut wrong, mut named) = (0, Vec::new(), Vec::new());
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        if closure.is_empty() {
            continue;
        }
        let before = designations::before_the_clans(&scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let is_unknown = |label: &str| label.trim().to_ascii_lowercase().starts_with("unknown");
        let mut build = false;
        for member in &groups.members {
            let clan = designations::piloted_clan(&member.chassis_resource, &member.configuration)
                == Some(true);
            if is_unknown(&member.label_a) {
                build = true;
                println!(
                    "unknown: {scene} {} {:?} pilot {:?} is a {} on {}",
                    if before { "before" } else { "AFTER" },
                    member.label_a,
                    member.label_b,
                    member.chassis_resource,
                    member.configuration
                );
            } else if before && clan {
                println!(
                    "named: {scene} {:?} pilot {:?} group {} is a {} on {}",
                    member.label_a,
                    member.label_b,
                    member.group_index,
                    member.chassis_resource,
                    member.configuration
                );
                named.push(format!("{scene} {:?}", member.label_a));
            }
        }
        if !build {
            continue;
        }
        let mut client = flown(&bytes, &path, &scene);
        for index in 0..client.actor_labels.len() {
            let label = client.actor_labels[index].clone();
            if !is_unknown(&label) {
                continue;
            }
            let handle = client.runtime.actor_handles[index];
            client.runtime.pilots[0].lock = handle;
            if let Some(flags) = handle.and_then(|h| client.runtime.world.flags(h)) {
                assert!(!flags.contains(mercs_sim::sensors::ContactFlags::IDENTITY_CONCEALED));
            }
            let Some(card) = crate::hud_cards(&client).target else {
                println!("unknown: {scene} actor {index} {label:?}: no card");
                continue;
            };
            unknown += 1;
            let expected = label.trim().to_ascii_uppercase();
            let shown = (
                card.name.clone(),
                card.designation.clone(),
                card.short_label(),
            );
            println!("unknown: {scene} actor {index} {label:?}: card {shown:?}");
            if shown != (expected.clone(), None, expected) {
                wrong.push(format!("{scene} {label:?}: {shown:?}"));
            }
        }
    }
    println!(
        "unknown: {unknown} actors, {} wrong; {} Clan designs named before the naming: {named:?}",
        wrong.len(),
        named.len()
    );
    assert!(unknown > 0);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// **What every actor whose chassis authors no muzzle carries, and whether
/// it ever fires** (`docs/behavior/weapons-without-a-muzzle.md`: in the
/// original it cannot): each scene that spawns one, flown for
/// `MERCS_CENSUS_SECONDS` (20) with the player's Mech held 150 m from it,
/// its sight open to it, and the volleys its weapons opened counted. Beside
/// it, what its card lists. `MERCS_CENSUS_CHASSIS` names other chassis by
/// their first letters (`TANK`, the armed vehicles, the control), and
/// `MERCS_CENSUS_FIRED_ON=1` has the player fire on each all the while, its
/// armour kept whole.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn which_units_without_a_muzzle_fire() {
    use crate::assembly;
    use mercs_app::runner::Simulation;
    use mercs_sim::weapons::SlotPhase;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let seconds: usize = std::env::var("MERCS_CENSUS_SECONDS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(20);
    let resources = assembly::bwd_resources(&bytes);
    let idle = mercs_app::input::ActionState::default();
    let mut listed = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        if closure.is_empty() {
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let wanted = std::env::var("MERCS_CENSUS_CHASSIS").unwrap_or("VEHICLE,DUMBFUCK".to_owned());
        let bare = |chassis: &str| {
            let chassis = chassis.to_ascii_uppercase();
            wanted.split(',').any(|w| chassis.starts_with(w))
        };
        if !groups.members.iter().any(|m| bare(&m.chassis_resource)) {
            continue;
        }
        let mut client = flown(&bytes, &path, &scene);
        let trucks: Vec<usize> = (0..client.runtime.ai.len())
            .filter(|&i| bare(&client.actor_chassis[client.runtime.ai[i].actor_index]))
            .collect();
        let fired_on = std::env::var("MERCS_CENSUS_FIRED_ON").is_ok_and(|v| v.trim() == "1");
        for slot in trucks {
            let whole = client.runtime.ai[slot].mech.clone();
            let mut volleys = 0;
            let mut firing = Vec::new();
            for _ in 0..seconds * 181 {
                let at = client.runtime.ai[slot].mech.position;
                let me = &mut client.sim.runtime.pilots[0].mech;
                me.position.x = at.x + 15_000.0;
                me.position.z = at.z;
                let mut actions = idle;
                if fired_on {
                    // Facing it, `-X` from where he stands.
                    me.heading_degrees = -90.0;
                    me.heat.current = 0.0;
                    actions.fire_all = true;
                    let truck = &mut client.sim.runtime.ai[slot].mech;
                    truck.sections = whole.sections;
                }
                Simulation::step(&mut client, &actions);
                let now: Vec<bool> = client.runtime.ai[slot]
                    .mech
                    .slots
                    .iter()
                    .map(|s| s.phase == SlotPhase::Firing)
                    .collect();
                volleys += now
                    .iter()
                    .enumerate()
                    .filter(|(k, on)| **on && !firing.get(*k).copied().unwrap_or(false))
                    .count();
                firing = now;
            }
            let actor = &client.runtime.ai[slot];
            let (index, group) = (actor.actor_index, actor.group);
            let (state, powered, dead) = (
                actor.rules.state,
                actor.mech.power.running(),
                actor.mech.destroyed,
            );
            client.runtime.pilots[0].lock = client.runtime.actor_handles[index];
            let muzzles = client
                .models
                .get(&client.actor_chassis[index])
                .map(|m| m.fire_origins.iter().flatten().count());
            let weapons = crate::hud_cards(&client)
                .target
                .map(|card| card.weapons)
                .unwrap_or_default();
            println!(
                "bare: {scene} actor {index} {:?} {} on {} group {group}: {muzzles:?} muzzles, state {state:?}, powered {powered}, destroyed {dead}, {volleys} volleys in {seconds} s; its card lists {weapons:?}",
                client.actor_labels[index],
                client.actor_chassis[index],
                client.actor_configurations[index],
            );
            if muzzles == Some(0) && !weapons.is_empty() {
                listed.push(format!(
                    "{scene} {:?}: {weapons:?}",
                    client.actor_labels[index]
                ));
            }
        }
    }
    assert!(listed.is_empty(), "weapons no unit can fire: {listed:#?}");
}
