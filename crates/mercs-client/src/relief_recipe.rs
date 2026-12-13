//! **Which recipe a flight's ground relief is built by**: moved into
//! the simulation's session (`mercs_session::relief_recipe`, ADR 0111);
//! re-exported here, with the tests that fly the client's replays.

pub use mercs_session::relief_recipe::*;

#[cfg(test)]
use mercs_app::relief_install::{Cliffs, Features, Recipe};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_names_a_recipe_or_takes_the_current_one() {
        assert_eq!(from_lever(None), Recipe::CURRENT);
        assert_eq!(from_lever(Some(" 1 ")), Recipe::V1);
        assert_eq!(from_lever(Some("2")), Recipe::V2);
        assert_eq!(from_lever(Some("3")), Recipe::V3);
        assert_eq!(from_lever(Some("4")), Recipe::V4);
        assert_eq!(from_lever(Some("5")), Recipe::V5);
        assert_eq!(from_lever(Some("6")), Recipe::V6);
        assert_eq!(from_lever(Some("7")), Recipe::V7);
        assert_eq!(from_lever(Some("8")), Recipe::V8);
        assert_eq!(from_lever(Some("9")), Recipe::V9);
        assert_eq!(from_lever(Some("10")), Recipe::V10);
        assert_eq!(from_lever(Some("11")), Recipe::V11);
        assert_eq!(from_lever(Some("12")), Recipe::V12);
        assert_eq!(from_lever(Some("13")), Recipe::CURRENT);
        assert_eq!(from_lever(Some("strong")), Recipe::CURRENT);
    }

    /// A recording made before N09 names no recipe and replays under the
    /// first; one naming a recipe this build lacks is refused.
    #[test]
    fn a_recording_names_its_recipe_or_is_the_first_s() {
        assert_eq!(of_recording(None), Ok(Recipe::V1));
        assert_eq!(of_recording(Some(1)), Ok(Recipe::V1));
        assert_eq!(of_recording(Some(2)), Ok(Recipe::V2));
        assert_eq!(of_recording(Some(3)), Ok(Recipe::V3));
        assert_eq!(of_recording(Some(4)), Ok(Recipe::V4));
        assert_eq!(of_recording(Some(5)), Ok(Recipe::V5));
        assert_eq!(of_recording(Some(6)), Ok(Recipe::V6));
        assert_eq!(of_recording(Some(7)), Ok(Recipe::V7));
        assert_eq!(of_recording(Some(8)), Ok(Recipe::V8));
        assert_eq!(of_recording(Some(9)), Ok(Recipe::V9));
        assert_eq!(of_recording(Some(10)), Ok(Recipe::V10));
        assert_eq!(of_recording(Some(11)), Ok(Recipe::V11));
        assert_eq!(of_recording(Some(12)), Ok(Recipe::V12));
        let refused = of_recording(Some(13)).unwrap_err();
        assert!(refused.contains("recipe 13"), "{refused}");
        assert!(refused.contains("knows 1 to 12"), "{refused}");
    }

    /// Recipe 5's levers: the lever's text, a recording's, and the pin.
    #[test]
    fn the_features_read_from_the_lever_a_recording_and_the_pin() {
        assert_eq!(features_from_lever(None), Features::DEFAULT);
        assert_eq!(features_from_lever(Some("2,1,0.25")).size, 2.0);
        assert_eq!(features_from_lever(Some("tall")), Features::DEFAULT);
        assert_eq!(features_of_recording(None), Ok(Features::DEFAULT));
        let levers = Features {
            size: 1.5,
            sharpness: 0.25,
            density: 0.75,
            ..Features::DEFAULT
        };
        assert_eq!(features_of_recording(Some(&levers.to_string())), Ok(levers));
        assert!(features_of_recording(Some("x,y")).is_err());
        // Recipe 6's recording carries the cliffs after the shapes (R9).
        let cliffed = Features {
            cliffs: Cliffs {
                height: 1.5,
                frequency: 0.25,
                steepness: 0.75,
            },
            ..levers
        };
        assert_eq!(
            features_of_recording(Some(&cliffed.recording_text())),
            Ok(cliffed)
        );
        assert_eq!(cliffs_from_lever(None), Cliffs::DEFAULT);
        assert_eq!(cliffs_from_lever(Some("2")).height, 2.0);
        assert_eq!(cliffs_from_lever(Some("low")), Cliffs::DEFAULT);
        pin_features(Some(levers));
        assert_eq!(features_in_force(), levers);
        pin_features(None);
        assert_eq!(
            features_in_force(),
            features_from_lever(std::env::var(FEATURES_LEVER).ok().as_deref())
        );
    }

    #[test]
    fn a_pin_wins_over_the_lever_and_clears() {
        pin(Some(Recipe::V1));
        assert_eq!(in_force(), Recipe::V1);
        pin(None);
        assert_eq!(in_force(), from_lever(std::env::var(LEVER).ok().as_deref()));
    }

    /// **A flight past the cap replays over the ground it was recorded on**
    /// (N09, N16): the standard script on `sig2scn1` recorded at strength 20
    /// under each recipe, with the committed ground-on recording's ruleset
    /// otherwise. Each replays every checkpoint; the three recipes fly
    /// different flights (the recipe reaches the simulation); a recipe-2 and
    /// a recipe-3 recording whose field is struck replay under the first
    /// recipe and drift (the control: without the field a replay would be
    /// over other ground); and one naming recipe 5 is refused, not replayed.
    /// Recipe 4 (T5) flies another flight from recipe 3's: its rise keeps
    /// 500 m where recipe 3's is 414 m at 20. Recipe 5 (R8) another again,
    /// and recipe 5 under other levers another: a recording names its
    /// levers, and one whose levers are struck drifts. Recipe 6 (R9): its
    /// recording names its cliffs after its shapes and replays every
    /// checkpoint, struck of its recipe it drifts, and where its cliffs reach the
    /// flight (taller ones moving it) struck of its levers too; one
    /// naming a recipe past the newest is refused.
    /// A recording past the first recipe is the relief's format.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_flight_past_the_cap_replays_over_its_own_recipe() {
        use crate::flight_record::{self, Flight};
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive");
        let committed = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/perf/standard-run/enhanced-ground-on.flight.json");
        let header = Flight::load(&committed)
            .expect("the committed recording")
            .header;
        let mut ruleset = mercs_campaign::save::decode_ruleset(
            &flight_record::from_hex(&header.ruleset).expect("hex"),
        )
        .expect("its ruleset");
        ruleset.rules.ground_relief_strength = 20.0;
        let folder = std::env::temp_dir().join(format!("n09-recipes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let record_with = |recipe: Recipe, features: Features| {
            let out = folder.join(format!(
                "recipe-{}-{}.flight.json",
                recipe.version(),
                features.size
            ));
            crate::campaign::pin_ruleset(Some(ruleset));
            pin(Some(recipe));
            pin_features(Some(features));
            let written = crate::standard_run::record(&bytes, &path, &out);
            pin_features(None);
            pin(None);
            crate::campaign::pin_ruleset(None);
            assert!(written, "recipe {}: recorded", recipe.version());
            Flight::load(&out).expect("it reads back")
        };
        let record = |recipe: Recipe| record_with(recipe, Features::DEFAULT);
        let replay = |flight: Flight| {
            let end = flight.end_tick;
            let sound = crate::audio::SoundHost::null(&bytes);
            let mut built = crate::replay_mission(&bytes, &path, flight, sound)?;
            while built.client.runtime.tick < end {
                built.client.step(&ActionState::default());
            }
            built.client.flight_playback.take()
        };
        let one = record(Recipe::V1);
        let two = record(Recipe::V2);
        let three = record(Recipe::V3);
        let four = record(Recipe::V4);
        let five = record(Recipe::V5);
        let shaped = record_with(
            Recipe::V5,
            Features {
                size: 2.0,
                ..Features::DEFAULT
            },
        );
        let six = record(Recipe::V6);
        let cliffed = record_with(
            Recipe::V6,
            Features {
                cliffs: Cliffs {
                    height: 2.0,
                    frequency: 1.0,
                    ..Cliffs::DEFAULT
                },
                ..Features::DEFAULT
            },
        );
        assert_eq!(six.header.relief_recipe, Some(6));
        assert_eq!(
            six.header.relief_features.as_deref(),
            Some(Features::DEFAULT.recording_text().as_str())
        );
        // **Whether the cliffs reach this flight is the scene's**: on
        // `sig2scn1` the standard script fights in the canyon, whose floor
        // is authored sheets, and recipe 6 may fly recipe 5's flight. Said,
        // not asserted; the struck levers' control below runs where they do.
        let cliffs_reach = six.checkpoints != cliffed.checkpoints;
        println!(
            "recipe 6 {} recipe 5's flight; its taller cliffs {} it",
            if five.checkpoints == six.checkpoints {
                "flies"
            } else {
                "moves"
            },
            if cliffs_reach { "move" } else { "leave" }
        );
        assert_eq!(five.header.relief_recipe, Some(5));
        assert_eq!(
            five.header.relief_features.as_deref(),
            Some(Features::DEFAULT.to_string().as_str())
        );
        assert_eq!(four.header.relief_features, None, "recipe 4 reads none");
        assert_ne!(
            four.checkpoints, five.checkpoints,
            "recipe 5 moves the flight"
        );
        assert_ne!(
            five.checkpoints, shaped.checkpoints,
            "recipe 5's levers move the flight"
        );
        assert_eq!(four.header.relief_recipe, Some(4));
        assert_eq!(four.header.version, flight_record::RELIEF_VERSION);
        assert_ne!(
            three.checkpoints, four.checkpoints,
            "recipe 4 moves the flight"
        );
        assert_eq!(one.header.relief_recipe, Some(1));
        assert!(
            one.header.version < flight_record::RELIEF_VERSION,
            "recipe 1 keeps the format"
        );
        assert_eq!(two.header.relief_recipe, Some(2));
        assert_eq!(two.header.version, flight_record::RELIEF_VERSION);
        assert_eq!(three.header.relief_recipe, Some(3));
        assert_eq!(three.header.version, flight_record::RELIEF_VERSION);
        assert_ne!(
            one.checkpoints, two.checkpoints,
            "the recipe moves the flight"
        );
        assert_ne!(
            two.checkpoints, three.checkpoints,
            "recipe 3 moves the flight"
        );
        for flight in [
            one.clone(),
            two.clone(),
            three.clone(),
            four.clone(),
            five.clone(),
            shaped.clone(),
            six.clone(),
            cliffed.clone(),
        ] {
            let label = format!("recipe {:?}", flight.header.relief_recipe);
            let count = flight.checkpoints.len();
            let playback = replay(flight).expect("its mission builds");
            assert_eq!(playback.diverged_at, None, "{label}: no drift");
            assert_eq!(playback.matched, count, "{label}: every checkpoint");
            println!("{label}: {} of {count} checkpoints", playback.matched);
        }
        for recorded in [&two, &three, &four, &five, &six] {
            let mut struck = recorded.clone();
            struck.header.relief_recipe = None;
            let drifted = replay(struck).expect("its mission builds");
            assert!(
                drifted.diverged_at.is_some(),
                "recipe {:?}: the struck field's control drifts",
                recorded.header.relief_recipe
            );
            println!(
                "recipe {:?} struck: drifted at tick {:?}",
                recorded.header.relief_recipe, drifted.diverged_at
            );
        }
        let mut struck = shaped.clone();
        struck.header.relief_features = None;
        let drifted = replay(struck).expect("its mission builds");
        assert!(
            drifted.diverged_at.is_some(),
            "recipe 5 at size 2: the struck levers' control drifts"
        );
        println!(
            "recipe 5 at size 2, levers struck: drifted at tick {:?}",
            drifted.diverged_at
        );
        if cliffs_reach {
            let mut struck = cliffed.clone();
            struck.header.relief_features = None;
            let drifted = replay(struck).expect("its mission builds");
            assert!(
                drifted.diverged_at.is_some(),
                "recipe 6 with taller cliffs: the struck levers' control drifts"
            );
            println!(
                "recipe 6 with taller cliffs, levers struck: drifted at tick {:?}",
                drifted.diverged_at
            );
        }
        let mut unknown = four;
        // Past the newest (7 is bet1scn1's river since item 11, 8 the
        // arenas held flat again since item 6 of the next ten).
        unknown.header.relief_recipe = Some(Recipe::NEWEST.version() + 1);
        assert!(replay(unknown).is_none(), "an unknown recipe is refused");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
