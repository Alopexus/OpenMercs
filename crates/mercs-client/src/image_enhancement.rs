//! **Who may switch Image Enhancement** (tester feedback item 19): the
//! pilot of a Clan Mech, and nobody else.
//!
//! The answer is the chassis being flown, and nothing but it: not the
//! employer, not the equipment fitted, not the target, not the design's
//! name, not the HUD or the ruleset. It is settled once, when the mission
//! is built, from what was actually seated (a multiplayer host that
//! substitutes the seat's Mech decides it by the Mech it gave).
//!
//! **What the gate covers.** The pilot's toggle, by whichever key, button
//! or switch sends it. A refused toggle changes nothing: not the view, not
//! light amplification, not a sound; the message bar says why. Light
//! amplification is its own control and stays every pilot's. The Enhanced
//! HUD's ordnance view draws outlined by its own rule
//! (`Client::enhancing`), and the self-test's lever sets the view for a
//! diagnostic frame; neither is the pilot's toggle and neither is gated.

/// The line the message bar shows a pilot whose Mech has no such system.
pub(crate) const REFUSAL: &str = "Image Enhancement requires a Clan Mech.";

/// What a chassis is, for this gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chassis {
    Clan,
    InnerSphere,
    /// No table knows it: a vehicle, an aircraft, or an add-on's chassis
    /// under a key nothing lists. Not eligible, and said to be unknown
    /// rather than called Inner Sphere.
    Unknown,
}

impl Chassis {
    #[must_use]
    pub(crate) fn eligible(self) -> bool {
        self == Self::Clan
    }
}

/// **The chassis a pilot flies**, by its chassis resource (`timbrwlf`,
/// `COMMANDO`) and, where that names nothing, by its configuration's key
/// (`tbr00std`; an add-on's variant keeps its chassis's first three
/// letters). The campaign catalogue's technology base decides where it has
/// the chassis (`0` is Clan), and the designations table for the remade
/// Clan chassis the catalogue predates.
#[must_use]
pub(crate) fn chassis(resource: &str, configuration: &str) -> Chassis {
    match crate::designations::piloted_clan(resource, configuration) {
        Some(true) => Chassis::Clan,
        Some(false) => Chassis::InnerSphere,
        None => Chassis::Unknown,
    }
}

/// What a toggle did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Toggle {
    Engaged,
    Disengaged,
    /// The Mech has no such system. Nothing changed.
    Refused,
}

/// The view's next state for one press, and what the press did.
#[must_use]
pub(crate) fn toggle(eligible: bool, on: bool) -> (bool, Toggle) {
    match (eligible, on) {
        (false, _) => (on, Toggle::Refused),
        (true, false) => (true, Toggle::Engaged),
        (true, true) => (false, Toggle::Disengaged),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clan_chassis_is_eligible_and_nothing_else_is() {
        // By the chassis resource, as a mission seats it.
        assert_eq!(chassis("timbrwlf", "tbr00std"), Chassis::Clan);
        assert_eq!(chassis("TIMBRWLF", "TBR00STD"), Chassis::Clan);
        assert_eq!(chassis("commando", "cmd00std"), Chassis::InnerSphere);
        assert_eq!(chassis("commando", "ply00std"), Chassis::InnerSphere);
        assert_eq!(chassis("atlas", "atl00std"), Chassis::InnerSphere);
        // The chassis decides, whatever is fitted or whatever it is called:
        // a Commando on a Timber Wolf's configuration is a Commando, and a
        // Timber Wolf on a Commando's is a Timber Wolf.
        assert_eq!(chassis("commando", "tbr00std"), Chassis::InnerSphere);
        assert_eq!(chassis("timbrwlf", "cmd00std"), Chassis::Clan);
        // An add-on's variant of a Clan chassis keeps the chassis's key.
        assert_eq!(chassis("", "tbrzkeel"), Chassis::Clan);
        assert_eq!(chassis("", "cmdzkeel"), Chassis::InnerSphere);
        // A resource the catalogue cuts at eight characters still matches.
        assert_eq!(chassis("highlander", "hil00std"), Chassis::InnerSphere);
        // Nothing lists it: unknown, and not eligible.
        assert_eq!(chassis("turretb", ""), Chassis::Unknown);
        assert_eq!(chassis("", "zzz00std"), Chassis::Unknown);
        assert_eq!(
            chassis("stuka", "aro00std"),
            Chassis::Unknown,
            "an aircraft"
        );
        assert!(Chassis::Clan.eligible());
        assert!(!Chassis::InnerSphere.eligible() && !Chassis::Unknown.eligible());
    }

    /// Every chassis of the campaign catalogue and every remade Clan chassis
    /// answers, and the two tables agree where both know a chassis.
    #[test]
    fn every_catalogue_chassis_is_answered_by_its_technology_base() {
        let mut clan = 0;
        for row in mercs_campaign::catalog::CHASSIS.iter() {
            let configuration = format!("{}00std", row.key);
            let answer = chassis(row.stem, &configuration);
            match row.technology_base {
                0 => {
                    assert_eq!(answer, Chassis::Clan, "{}", row.stem);
                    clan += 1;
                }
                1 => assert_eq!(answer, Chassis::InnerSphere, "{}", row.stem),
                _ => assert_eq!(answer, Chassis::Unknown, "{}", row.stem),
            }
        }
        assert_eq!(clan, 20);
        // The remade Clan chassis the catalogue predates, by configuration.
        for key in ["bhm", "mrd", "rfl", "vxn", "whm"] {
            assert_eq!(chassis("", &format!("{key}00std")), Chassis::Clan, "{key}");
        }
    }

    #[test]
    fn a_refused_toggle_changes_nothing() {
        assert_eq!(toggle(true, false), (true, Toggle::Engaged));
        assert_eq!(toggle(true, true), (false, Toggle::Disengaged));
        assert_eq!(toggle(false, false), (false, Toggle::Refused));
        // A view a diagnostic set stays as it was: the press is not a way
        // out of it either.
        assert_eq!(toggle(false, true), (true, Toggle::Refused));
        assert!(REFUSAL.contains("Clan Mech"));
    }

    /// A mission built for `mech` as a replay builds it, under `ruleset`.
    fn seated(
        bytes: &[u8],
        mech: &str,
        ruleset: mercs_campaign::ruleset::Ruleset,
    ) -> crate::MissionBuild {
        let header = crate::flight_record::Header {
            version: crate::flight_record::FORMAT_VERSION,
            archive_bytes: bytes.len() as u64,
            arguments: vec!["mcc1scn1".to_owned(), "--mech".to_owned(), mech.to_owned()],
            requested_mech: Some(mech.to_owned()),
            launch: None,
            ruleset: crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&ruleset)),
            speech: false,
            path_fly_on: Some(80_000.0),
            autopilot_throttles_up: true,
            remade_sheets: Vec::new(),
            relief_recipe: None,
            relief_features: None,
            follow_relief: false,
            roof_tiers: None,
            addons: None,
        };
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let flight = crate::flight_record::Flight::new(header);
        let sound = crate::audio::SoundHost::null(bytes);
        let mut built = crate::replay_mission(bytes, &path, flight, sound)
            .unwrap_or_else(|| panic!("mcc1scn1 builds for {mech}"));
        built.client.flight_playback = None;
        built
    }

    /// **The gate in real seats, under both presets**: a Timber Wolf toggles
    /// the view on and off; a Commando's press leaves the view, light
    /// amplification, the computer's messages and its voice queue exactly as
    /// they were and puts the reason on the bar. A new mission starts with
    /// the view off whatever the last one left.
    #[test]
    #[ignore = "needs original MW2.PRJ; set MERCS_PRJ"]
    fn only_a_clan_seat_toggles_the_view_in_a_built_mission() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive should be readable");
        for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            // Clan: on, off, on.
            let mut clan = seated(&bytes, "timbrwlf", ruleset);
            let client = &mut clan.client;
            assert!(
                client.image_enhancement_eligible,
                "{}",
                client.player_chassis
            );
            // What was asked for is what was seated, by its chassis.
            assert_eq!(
                (
                    client.player_chassis.as_str(),
                    client.player_configuration.as_str()
                ),
                ("timbrwlf", "tbr00std")
            );
            assert!(!client.image_enhancement);
            let spoken = client.runtime.messages_of(0).len();
            assert_eq!(client.toggle_image_enhancement(), Toggle::Engaged);
            assert!(client.image_enhancement);
            assert_eq!(
                client.runtime.messages_of(0).len(),
                spoken + 1,
                "it says so"
            );
            assert_eq!(client.toggle_image_enhancement(), Toggle::Disengaged);
            assert!(!client.image_enhancement);
            assert_eq!(
                client.runtime.messages_of(0).len(),
                spoken + 1,
                "and not on the way out"
            );
            assert_eq!(client.toggle_image_enhancement(), Toggle::Engaged);
            assert!(
                !client
                    .runtime
                    .message_bar
                    .lines()
                    .iter()
                    .flatten()
                    .any(|l| *l == REFUSAL)
            );

            // Inner Sphere: the same press, any number of times.
            let mut sphere = seated(&bytes, "commando", ruleset);
            let client = &mut sphere.client;
            assert!(
                !client.image_enhancement_eligible,
                "{}",
                client.player_chassis
            );
            assert!(
                !client.image_enhancement,
                "a new mission starts with the view off"
            );
            assert_eq!(
                (
                    client.player_chassis.as_str(),
                    client.player_configuration.as_str()
                ),
                ("commando", "cmd00std")
            );
            assert_eq!(
                chassis(&client.player_chassis, &client.player_configuration),
                Chassis::InnerSphere,
                "a chassis the tables know, and not Clan"
            );
            // Light amplification is its own control and is left pressed.
            client.light_amplification_pressed = true;
            let messages = client.runtime.messages_of(0).len();
            let queued = client.runtime.spoken.len();
            for _ in 0..3 {
                assert_eq!(client.toggle_image_enhancement(), Toggle::Refused);
            }
            assert!(!client.image_enhancement);
            assert!(client.light_amplification_pressed);
            assert_eq!(
                client.runtime.messages_of(0).len(),
                messages,
                "no computer line"
            );
            assert_eq!(client.runtime.spoken.len(), queued, "no voice");
            assert!(
                client
                    .runtime
                    .message_bar
                    .lines()
                    .iter()
                    .flatten()
                    .any(|l| *l == REFUSAL),
                "{:?}",
                client.runtime.message_bar.lines()
            );
            // The Enhanced HUD's ordnance view keeps its own rule, and with
            // no missile in flight neither seat is in the outlined view.
            assert!(!client.enhancing(crate::ViewMode::Chase));
        }
    }
}
