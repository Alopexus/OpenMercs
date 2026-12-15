//! **A recorded flight replayed with nothing drawn** (ADR 0111): the
//! mission built again as the recording says, and its inputs handed to the
//! steps, as the client's `--replay-check` does, with no window, no sound
//! device and no GPU (`mercs-headless`).
//!
//! The recording's launch, ruleset, relief recipe and its levers and roof
//! tiers' layout are pinned for the build, as the client pins them, and the
//! ruleset is taken with no override; the runtime's recorded settings (the
//! speech, the path's end, the autopilot's throttle) are put back after it.
//! **A flight that collided with remade terrain sheets is refused**: their
//! packages are found beside the client (ADR 0049), and a mission assembled
//! here collides with the original's.
//!
//! **No sound host is needed.** The runtime clears the sounds and the
//! spoken lines it asked for at the start of every step and reads neither
//! back, so the requests a client hears go nowhere here and change nothing.

use crate::assembly::{self, Assembled};
use crate::flight_record::{self, Flight, Playback};
use crate::rules::FlightRules;

/// **The recorded flight's mission, built to replay it**, its playback in
/// the session; or the reason the recording cannot be replayed here.
pub fn assemble(bytes: &[u8], flight: Flight) -> Result<Assembled, String> {
    let header = flight.header.clone();
    if header.archive_bytes != bytes.len() as u64 {
        eprintln!(
            "flight: recorded against an archive of {} bytes, this one is {}; it may not replay",
            header.archive_bytes,
            bytes.len()
        );
    }
    if header.addons.is_some() {
        return Err("replay this flight in the client with its matching ADDONS profile".into());
    }
    if !header.remade_sheets.is_empty() {
        return Err(format!(
            "the recording collides with {} remade terrain sheet(s), whose packages are the client's; replay it in the client",
            header.remade_sheets.len()
        ));
    }
    let decoded = |hex: &str, what: &str| {
        flight_record::from_hex(hex).map_err(|e| format!("the recording's {what}: {e}"))
    };
    let launch = header
        .launch
        .as_deref()
        .map(|hex| {
            decoded(hex, "launch").and_then(|bytes| {
                mercs_campaign::save::decode_launch(&bytes).map_err(|e| format!("its launch: {e}"))
            })
        })
        .transpose()?;
    let ruleset = decoded(&header.ruleset, "ruleset").and_then(|bytes| {
        mercs_campaign::save::decode_ruleset(&bytes).map_err(|e| format!("its ruleset: {e}"))
    })?;
    let recipe = crate::relief_recipe::of_recording(header.relief_recipe)?;
    let features = crate::relief_recipe::features_of_recording(header.relief_features.as_deref())?;
    let tier_layout = crate::roof_tier_layout::of_recording(header.roof_tiers)?;
    // The recording's ruleset with no override, as the client's pin has it.
    let rules = FlightRules::of(ruleset);
    let repairs = crate::world_repair::options(&rules);
    crate::relief_recipe::pin(Some(recipe));
    crate::roof_tier_layout::pin(Some(tier_layout));
    crate::relief_recipe::pin_features(Some(features));
    let built = assembly::assemble(
        bytes,
        &header.arguments,
        header.requested_mech.clone(),
        launch.as_ref(),
        &rules,
        repairs,
    );
    crate::relief_recipe::pin(None);
    crate::roof_tier_layout::pin(None);
    crate::relief_recipe::pin_features(None);
    let mut built = built.ok_or_else(|| "the recording's mission did not assemble".to_owned())?;
    let runtime = &mut built.session.runtime;
    runtime.follow_relief = header.follow_relief;
    runtime.speech = header.speech;
    runtime.path_fly_on = header.path_fly_on;
    runtime.autopilot_throttles_up = header.autopilot_throttles_up;
    println!(
        "flight: replaying {:.0} s of {}",
        flight.end_tick as f32 / flight_record::CHECKPOINT_TICKS as f32,
        built.scene
    );
    built.session.flight_playback = Some(Playback::new(flight));
    Ok(built)
}

/// **A recorded flight flown to its end**: every step with the recording's
/// inputs and actions; whether every checkpoint matched (the playback says
/// which drifted, and where, and its last line says how it fared).
pub fn fly(built: &mut Assembled) -> bool {
    let idle = mercs_app::input::ActionState::default();
    let Some(end) = built
        .session
        .flight_playback
        .as_ref()
        .map(|playback| playback.flight.end_tick)
    else {
        return false;
    };
    while built.session.runtime.tick < end {
        built.session.step(&idle);
    }
    built
        .session
        .flight_playback
        .as_ref()
        .is_some_and(|playback| playback.diverged_at.is_none() && playback.matched > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every standard flight replays with nothing drawn** (ADR 0111):
    /// the eleven recordings of `tools/perf/standard-run`, each built again
    /// from its header and flown to its end here, match every one of their
    /// checkpoints, as the client's `--replay-check` does. The environment
    /// is the test's (the replay reads the levers a single-player flight
    /// reads), so it holds the lever lock.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn every_standard_flight_replays_with_nothing_drawn() {
        let _levers = crate::lever_lock();
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(path).expect("the archive");
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        let mut flights: Vec<_> = std::fs::read_dir(&folder)
            .expect("the standard runs")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.to_string_lossy().ends_with(".flight.json"))
            .collect();
        flights.sort();
        assert_eq!(flights.len(), 11, "the eleven standard flights");
        for path in flights {
            let flight = Flight::load(&path).expect("the recording");
            let checkpoints = flight.checkpoints.len();
            let mut built = assemble(&bytes, flight).expect("the recording replays here");
            assert!(
                fly(&mut built),
                "{}: every checkpoint matches",
                path.display()
            );
            let playback = built
                .session
                .flight_playback
                .as_ref()
                .expect("its playback");
            assert_eq!(playback.matched, checkpoints, "{}", path.display());
        }
    }

    /// **An Enhanced flight of bet3 made before layout 3 replays with no
    /// tiers** (ADR 0173, the city census's finding 1): bet3 and bet5 took
    /// tiers at layout 3, so a recording naming no layout (as every flight
    /// of bet3 made before wrote: one that raises no tiers names none) or
    /// layout 2 replays bare, as it was flown; one naming 3 raises them, as
    /// a flight of bet3 now does and records. bet2 is the control: its
    /// older recordings keep their tiers. The standard replays and the soak
    /// fly no tiers, so they cannot show this. mcc4 and mcc7 took tiers at
    /// layout 4 (ADR 0180): an older recording of mcc4 (none, 2 or 3)
    /// replays bare, the owner's flight of 2026-11-08 among them.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn an_older_enhanced_recording_of_bet3_replays_with_no_tiers() {
        let _levers = crate::lever_lock();
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(path).expect("the archive");
        let ruleset = mercs_campaign::ruleset::Ruleset::ENHANCED;
        let rules = FlightRules::of(ruleset);
        assert!(rules.roof_tiers, "Enhanced raises the tiers");
        let header = |scene: &str, roof_tiers: Option<u64>| flight_record::Header {
            version: flight_record::FORMAT_VERSION,
            archive_bytes: bytes.len() as u64,
            arguments: vec![scene.to_owned(), "--mech".to_owned(), "catapult".to_owned()],
            requested_mech: Some("catapult".to_owned()),
            launch: None,
            ruleset: flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&ruleset)),
            speech: true,
            path_fly_on: None,
            autopilot_throttles_up: true,
            remade_sheets: Vec::new(),
            relief_recipe: None,
            relief_features: None,
            follow_relief: false,
            roof_tiers,
            addons: None,
        };
        let replayed = |scene: &str, roof_tiers: Option<u64>| {
            let built = assemble(&bytes, Flight::new(header(scene, roof_tiers)))
                .expect("the recording assembles");
            println!(
                "tiers: {scene} recorded at {roof_tiers:?}: replayed at layout {}, tiers {}",
                built.tier_layout, built.roof_tiers
            );
            (built.tier_layout, built.roof_tiers)
        };
        // A flight now: layout 4, tiers on bet3, bet5, mcc4 and mcc7.
        for scene in ["bet3scn1", "bet5scn1", "mcc4scn1", "mcc7scn1"] {
            let now = assembly::assemble(
                &bytes,
                &[scene.to_owned(), "--mech".to_owned(), "catapult".to_owned()],
                Some("catapult".to_owned()),
                None,
                &rules,
                crate::world_repair::options(&rules),
            )
            .expect("the mission assembles");
            println!(
                "tiers: {scene} flown now: layout {}, tiers {}",
                now.tier_layout, now.roof_tiers
            );
            assert_eq!(
                (now.tier_layout, now.roof_tiers),
                (mercs_terrain::roofs::TIER_VERSION, true),
                "{scene} flown now"
            );
        }
        assert_eq!(mercs_terrain::roofs::TIER_VERSION, 4);
        assert_eq!(replayed("bet3scn1", None), (1, false), "before any layout");
        assert_eq!(replayed("bet3scn1", Some(2)), (2, false), "layout 2");
        assert_eq!(replayed("bet3scn1", Some(3)), (3, true), "layout 3");
        assert_eq!(replayed("bet5scn1", None), (1, false), "bet5 before");
        assert_eq!(replayed("bet2scn1", Some(2)), (2, true), "bet2 kept");
        assert_eq!(replayed("bet2scn1", None), (1, true), "bet2's first");
        assert_eq!(replayed("bet3scn1", Some(4)), (4, true), "bet3 at 4");
        assert_eq!(replayed("mcc4scn1", None), (1, false), "mcc4 before");
        assert_eq!(replayed("mcc4scn1", Some(3)), (3, false), "mcc4 at 3");
        assert_eq!(replayed("mcc4scn1", Some(4)), (4, true), "mcc4 at 4");
        assert_eq!(replayed("mcc7scn1", Some(3)), (3, false), "mcc7 at 3");
    }
}
