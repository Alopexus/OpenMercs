//! **The fighter a hired aerotech pilot is drawn in** (ADR 0322): off
//! by default, a look for the owner to decide on from stills.
//!
//! Every pilot's configuration is the same `aro00std`, and the original's
//! table finds the Stuka for all of them; the fighter each one is said to fly
//! is only in his record's text. `MERCS_HIRED_FIGHTER_MODEL=own` draws that
//! one. **The drawing alone**: his height, his collision radius, his muzzles
//! and what a shot meets stay the Stuka's, so a flight and its recording are
//! the same whichever is drawn.

use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::mission_runtime::AssemblyReport;
use mercs_campaign::career::Launch;
use mercs_campaign::progression::ResourceSource;
use mercs_sim::mission_runtime::MissionRuntime;
use std::collections::HashMap;

/// **`MERCS_HIRED_FIGHTER_MODEL=own`**, or one of the eight fighters' names:
/// what a hired aerotech pilot is drawn in. Anything else, and by default, the
/// Stuka.
pub const LEVER: &str = "MERCS_HIRED_FIGHTER_MODEL";

/// The eight fighters: the name in a pilot's record, and the archive's model.
/// (The shell's own table spells the second `riever`, which names no model.)
const FIGHTERS: [(&str, &str); 8] = [
    ("Stuka", "stuka"),
    ("Reiver", "reiver"),
    ("Slayer", "slayer"),
    ("Thrush", "thrush"),
    ("Chippewa", "chippewa"),
    ("Stingray", "stingray"),
    ("Shilone", "shilone"),
    ("Sholagar", "sholagar"),
];

/// The fighter called `name`: its label and its model.
fn fighter(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.trim();
    FIGHTERS
        .into_iter()
        .find(|(said, model)| said.eq_ignore_ascii_case(name) || model.eq_ignore_ascii_case(name))
}

/// The fighter the lever asks for `pilot`, whose record is read with
/// `text_of`: `None` where nothing is to change.
fn asked(
    lever: Option<&str>,
    pilot: &str,
    text_of: impl FnOnce(&str) -> Option<String>,
) -> Option<(&'static str, &'static str)> {
    let lever = lever?;
    if lever.eq_ignore_ascii_case("own") {
        fighter(&text_of(pilot)?)
    } else {
        fighter(lever)
    }
}

/// What the record of the pilot called `name` says he flies.
fn text_of(bytes: &[u8], name: &str) -> Option<String> {
    let archive = mercs_shell::archive::Archive::open(bytes.to_vec()).ok()?;
    (0..10)
        .filter_map(|n| archive.person(&format!("aerotec{n}")))
        .find(|record| record.name == name)
        .map(|record| record.text_a)
}

/// **Draw him in the fighter asked for**: his chassis's name in `report`,
/// which the client draws from, and its model among `models`, after the
/// session has measured him as the Stuka.
pub fn dress(
    bytes: &[u8],
    launch: Option<&Launch>,
    runtime: &MissionRuntime,
    report: &mut AssemblyReport,
    models: &mut HashMap<String, ChassisModel>,
) {
    let lever = std::env::var(LEVER).ok();
    let Some(pilot) = launch.and_then(|launch| launch.aerotech.as_ref()) else {
        return;
    };
    let Some(slot) = runtime.hired_fighter.map(|fighter| fighter.slot) else {
        return;
    };
    let Some((label, stem)) = asked(lever.as_deref(), &pilot.person_name, |name| {
        text_of(bytes, name)
    }) else {
        return;
    };
    let index = runtime.ai[slot].actor_index;
    let model = chassis_model::geometry_placed(
        bytes,
        stem,
        chassis_model::NEAREST_DETAIL_LEVEL,
        mercs_app::geometry::root_place(runtime),
    );
    if model.is_empty() {
        println!("hired fighter: the archive has no model {stem}; the Stuka's is drawn");
        return;
    }
    models.insert(stem.to_owned(), model);
    if let Some(name) = report.actor_chassis.get_mut(index) {
        stem.clone_into(name);
    }
    if let Some(shown) = report.actor_labels.get_mut(index) {
        label.clone_into(shown);
    }
    println!(
        "hired fighter: {} is drawn in the {label} ({LEVER}; the Stuka by default)",
        pilot.person_name
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off, nothing changes; `own` draws the record's fighter; a fighter's name draws that one, and any other word none.
    #[test]
    fn the_lever_draws_his_own_fighter_and_nothing_by_default() {
        let record = |text: &'static str| move |_: &str| Some(text.to_owned());
        assert_eq!(asked(None, "Kell", record("Thrush")), None);
        for (said, model) in FIGHTERS {
            assert_eq!(
                asked(Some("own"), "Kell", record(said)),
                Some((said, model))
            );
            assert_eq!(asked(Some(model), "Kell", |_| None), Some((said, model)));
        }
        assert_eq!(asked(Some("own"), "Kell", |_| None), None);
        assert_eq!(asked(Some("off"), "Kell", record("Thrush")), None);
    }

    /// **The archive's ten pilots each name a fighter it can draw**, and how
    /// far each differs from the Stuka is printed.
    #[test]
    #[ignore = "needs original MW2.PRJ (MERCS_PRJ)"]
    fn every_pilot_names_a_fighter_the_archive_draws() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let archive = mercs_shell::archive::Archive::open(bytes.clone()).unwrap();
        for n in 0..10 {
            let record = archive.person(&format!("aerotec{n}")).expect("the record");
            let own = asked(Some("own"), &record.name, |name| text_of(&bytes, name));
            println!("aerotec{n}\t{}\t{:?}\t{own:?}", record.name, record.text_a);
            assert!(own.is_some());
        }
        let config = archive.mek("aro00std").expect("his configuration");
        for (label, stem) in FIGHTERS {
            let model = chassis_model::geometry(&bytes, stem, chassis_model::NEAREST_DETAIL_LEVEL);
            assert!(!model.is_empty(), "{stem}");
            let volume = mercs_app::geometry::actor_volume(&model).expect("it has vertices");
            let half = volume.half_extents;
            let built = mercs_assets::mission_runtime::fighter_from_config(
                &bytes,
                stem,
                &config,
                &mercs_session::assembly::catalog,
                1.0,
            );
            let spec = built.as_ref().map(|mech| &mech.spec);
            println!(
                "{label}\t{:.1} x {:.1} x {:.1} m\t{} faces\tradius {:?}\trest {:?}\tmovement {:?}",
                half.x / 50.0,
                half.y / 50.0,
                half.z / 50.0,
                model.faces.len(),
                spec.map(|spec| spec.collision_radius),
                spec.map(|spec| spec.rest_height),
                spec.map(|spec| spec.movement),
            );
        }
    }
}
