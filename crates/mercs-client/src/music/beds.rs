//! Which track belongs where.
//!
//! The owner assigned these on 2026-09-20, over the intended uses in the
//! [prompt pack](../../../../docs/design/shell-music/README.md). Three of the
//! delivered titles were never named there, and two of those he placed
//! himself with a rule rather than a room: see [`DEPLOYED_WORK`] and
//! [`BETWEEN_MISSIONS`].
//!
//! Tracks are identified by the **number their filename starts with**, not by
//! title. He has renamed two of them once already and expects to revise their
//! metadata again; the numbering has held across that, and a rule written
//! against a title would not have.
//!
//! This module decides only *what should be playing*. Fading, rotation and
//! the output device are [`super::Music`]'s, which keeps the assignment
//! itself readable and testable with no audio device present.

/// A track's number, as its filename begins.
pub type Number = u8;

/// The MechBay: Hangar, MechLab and Repair, undeployed.
///
/// 01 Idle Giants is the collection's reference take and the prompt pack's
/// MechBay cue; 03 Before Rollout is its loadout-preparation companion.
pub const MECHBAY: &[Number] = &[1, 3];

/// The office: Contracts, Personnel and the Store.
///
/// 06 Terms of Service is the pack's Office/Contracts cue. It is alone here
/// because the pack's second office direction, *Names on the Roster*, was
/// never generated, and because the owner moved 05 to the Dropship.
pub const OFFICE: &[Number] = &[6];

/// The starport: the Bridge, MercNet and Departure.
pub const SPACEPORT: &[Number] = &[7];

/// The Dropship, deployed.
pub const DROPSHIP: &[Number] = &[2, 8];

/// 04 Preemptive Tension, which the owner placed "on occasion" between the
/// missions of a multi-mission deployment.
///
/// *On occasion* is read here as **eligibility, not chance**: it joins the
/// Dropship rotation when that condition holds and is one of three tracks
/// there, rather than being drawn at random. A deterministic rule is
/// preferred because nothing else in this client rolls dice for presentation,
/// and because a track that appears unpredictably is one the owner cannot
/// check by flying to it.
pub const BETWEEN_MISSIONS: Number = 4;

/// 05 Repair and Rearm, which the owner asked to fade in "when making any
/// mechlab changes or repairs while on deployment in the dropship".
///
/// This is a rule about the *situation*, not the room, and it is applied as
/// one: while deployed, the MechLab and Repair screens route to the MechBay
/// scene rather than the Dropship one ([`crate::shell_environment::route`]),
/// so keying it on the room would never have fired.
pub const DEPLOYED_WORK: Number = 5;

/// **The main menu's track**: 01 Idle Giants (the owner, 2026-12-09: "add
/// Idle Giants to that main menu screen as well"). A track of the MechBay's
/// rotation too, here alone: the title is a one-track bed, so the shell's
/// music loops it (the same restart a `Cue::Single` takes at its end) rather
/// than going on to a playlist, which the title has not got.
pub const MAIN_MENU: Number = 1;

/// `MERCS_MENU_MUSIC=off` puts the old silence back on the main menu;
/// `MERCS_MENU_MUSIC=start` plays [`MAIN_MENU`] from its start every time, as
/// flown on checklist 9.
pub const MAIN_MENU_LEVER: &str = "MERCS_MENU_MUSIC";

/// Whether the main menu plays [`MAIN_MENU`], by the lever's value: on
/// unless it says `off`, `0`, `none` or `original` (the old: no music).
#[must_use]
pub fn main_menu_music(lever: Option<&str>) -> bool {
    !matches!(lever, Some("off" | "0" | "none" | "original"))
}

/// **Where the main menu's track starts on its first play** (the owner,
/// 2026-12-10: "We might have Idle giants fade in from it's 19 second mark for
/// the main menu to skip the intro on the first play. Upon looping, it can
/// play from the start."): 19 s in, the first time the track starts in a run
/// of the program. Every later start (back to the title from the saves, a
/// career or a mission) and every loop plays it from its start.
pub const MAIN_MENU_FROM_SECONDS: f32 = 19.0;

/// `MERCS_MENU_MUSIC_FROM=<seconds>`: another mark for that first play (`0`
/// is the start); an instrument too, since a mark near the end hears the loop.
pub const MAIN_MENU_FROM_LEVER: &str = "MERCS_MENU_MUSIC_FROM";

/// The fade the skipped first play comes in over. The track is quiet from
/// 16 s and its next phrase opens on a hit at 19.33 s (measured on the file,
/// 2026-12-11: about -30 dBFS in 20 ms windows from 18.8 s to 19.32 s, then
/// -16 to -11), so the fade rises through that third of a second and the hit
/// lands at the full level rather than being faded over.
pub const MAIN_MENU_FADE_IN_SECONDS: f32 = 0.3;

/// Where the first play starts, in seconds, by the two levers' values
/// ([`MAIN_MENU_LEVER`], [`MAIN_MENU_FROM_LEVER`]): `start` is 0, as flown; a
/// number of seconds is that mark; else [`MAIN_MENU_FROM_SECONDS`].
#[must_use]
pub fn main_menu_from(lever: Option<&str>, from: Option<&str>) -> f32 {
    if lever.map(str::trim) == Some("start") {
        return 0.0;
    }
    from.and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(MAIN_MENU_FROM_SECONDS, |v| v.max(0.0))
}

/// What the player is doing, reduced to what the assignment above asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Situation {
    /// The scene the client is showing, as `shell_environment::route` names
    /// it. `None` is a screen with no room, and plays nothing.
    pub room: Option<&'static str>,
    pub deployed: bool,
    /// The MechLab or the Repair screen: the screens on which a player
    /// changes or repairs a Mech.
    pub working: bool,
    /// Deployed, with a mission already flown this deployment — the contract
    /// under way is a successor to the one departed on.
    pub between_missions: bool,
    /// A briefing, a takeoff or an ending is speaking. Music gives way to all
    /// three; the prompt pack and the plan both require it.
    pub yielding: bool,
    /// The main menu is up: the title, or its Options page
    /// (`crate::shell_sound::heard_as`), with [`MAIN_MENU_LEVER`] not off.
    pub main_menu: bool,
    /// The player has the shell's music off: no bed plays, whatever the
    /// room. A [`Self::feature`] still does.
    pub muted: bool,
    /// **A screen with a track of its own**, by its number in the remade
    /// soundtrack: it plays in place of any bed, at the music level, with
    /// the shell's music off too.
    pub feature: Option<Number>,
}

/// What should be playing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cue {
    /// Nothing, and anything playing fades away.
    Silence,
    /// One track, which fades in over whatever the bed was.
    Single(Number),
    /// A room's rotation, in order. The player advances through it as each
    /// track ends, so re-entering a room does not restart the same one.
    Rotation(&'static [Number]),
    /// A rotation with a track that is only sometimes eligible. Kept separate
    /// from [`Cue::Rotation`] so the constant sets above can stay `'static`.
    Extended(Vec<Number>),
    /// A screen's own track, from the remade soundtrack rather than the
    /// shell's beds ([`Situation::feature`]).
    Feature(Number),
}

impl Cue {
    /// A name for the bed, stable across the forms one bed takes.
    ///
    /// The Dropship has two — with and without [`BETWEEN_MISSIONS`] — and
    /// they share a name deliberately, so that the rotation **continues**
    /// into the extra track instead of starting the bed again. Keyed on the
    /// track list instead, 04 would have sat third in a rotation that reset
    /// every time the condition changed, and "on occasion" would have meant
    /// "almost never".
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::Silence => "silence",
            Self::Single(_) => "single",
            Self::Feature(_) => "feature",
            Self::Rotation(MECHBAY) => "mechbay",
            Self::Rotation(OFFICE) => "office",
            Self::Rotation(SPACEPORT) => "spaceport",
            Self::Rotation(_) | Self::Extended(_) => "dropship",
        }
    }

    /// The tracks this cue can play, in rotation order.
    #[must_use]
    pub fn tracks(&self) -> &[Number] {
        match self {
            Self::Silence => &[],
            Self::Single(number) | Self::Feature(number) => std::slice::from_ref(number),
            Self::Rotation(numbers) => numbers,
            Self::Extended(numbers) => numbers,
        }
    }
}

/// The assignment, as one function.
#[must_use]
pub fn cue(situation: &Situation) -> Cue {
    // A screen's own track is part of the screen, not a bed behind it.
    if let Some(number) = situation.feature {
        return Cue::Feature(number);
    }
    if situation.muted {
        return Cue::Silence;
    }
    // Narration outranks every bed. A mission needs no rule here: the shell
    // app that drives this player is dropped before one is built, which takes
    // the output stream with it, and a fresh player is made on the way back.
    if situation.yielding {
        return Cue::Silence;
    }
    // The main menu has no room (`route` says `None` for it) and its own
    // track.
    if situation.main_menu {
        return Cue::Single(MAIN_MENU);
    }
    // The owner's rule, which is about the situation and so is read before
    // the room: repairs and lab work on deployment have their own track.
    if situation.deployed && situation.working {
        return Cue::Single(DEPLOYED_WORK);
    }
    match situation.room {
        Some("mechbay") => Cue::Rotation(MECHBAY),
        Some("office") => Cue::Rotation(OFFICE),
        Some("spaceport") => Cue::Rotation(SPACEPORT),
        Some("dropship") => {
            if situation.between_missions {
                let mut tracks = DROPSHIP.to_vec();
                tracks.push(BETWEEN_MISSIONS);
                Cue::Extended(tracks)
            } else {
                Cue::Rotation(DROPSHIP)
            }
        }
        // A room this rule does not know plays nothing, rather than guessing.
        // `route` returns four names; a fifth would arrive with a new scene,
        // and silence is the safe answer until it is assigned.
        _ => Cue::Silence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_room(room: &'static str) -> Situation {
        Situation {
            room: Some(room),
            ..Situation::default()
        }
    }

    #[test]
    fn each_room_plays_the_tracks_the_owner_assigned_it() {
        assert_eq!(cue(&in_room("mechbay")), Cue::Rotation(&[1, 3]));
        assert_eq!(cue(&in_room("office")), Cue::Rotation(&[6]));
        assert_eq!(cue(&in_room("spaceport")), Cue::Rotation(&[7]));
        assert_eq!(cue(&in_room("dropship")), Cue::Rotation(&[2, 8]));
    }

    /// Every one of the eight delivered tracks is reachable. A track nobody
    /// can hear is the failure this assignment is most likely to have, and it
    /// would be invisible in a flight.
    #[test]
    fn every_delivered_track_can_be_reached() {
        let mut heard: Vec<Number> = Vec::new();
        for room in ["mechbay", "office", "spaceport", "dropship"] {
            heard.extend_from_slice(cue(&in_room(room)).tracks());
        }
        heard.extend_from_slice(
            cue(&Situation {
                room: Some("dropship"),
                deployed: true,
                between_missions: true,
                ..Situation::default()
            })
            .tracks(),
        );
        heard.extend_from_slice(
            cue(&Situation {
                room: Some("mechbay"),
                deployed: true,
                working: true,
                ..Situation::default()
            })
            .tracks(),
        );
        heard.sort_unstable();
        heard.dedup();
        assert_eq!(heard, (1..=8).collect::<Vec<Number>>());
    }

    #[test]
    fn lab_and_repair_work_on_deployment_take_their_own_track() {
        let working = Situation {
            room: Some("mechbay"),
            deployed: true,
            working: true,
            ..Situation::default()
        };
        assert_eq!(cue(&working), Cue::Single(DEPLOYED_WORK));

        // The same screens undeployed are the MechBay's own bed. This is the
        // half of the rule that a room-keyed reading would have lost.
        let at_home = Situation {
            deployed: false,
            ..working
        };
        assert_eq!(cue(&at_home), Cue::Rotation(MECHBAY));
    }

    #[test]
    fn the_between_missions_track_joins_only_a_deployment_already_under_way() {
        let departed = Situation {
            room: Some("dropship"),
            deployed: true,
            ..Situation::default()
        };
        assert_eq!(cue(&departed), Cue::Rotation(DROPSHIP));
        assert!(!cue(&departed).tracks().contains(&BETWEEN_MISSIONS));

        let between = Situation {
            between_missions: true,
            ..departed
        };
        assert_eq!(cue(&between), Cue::Extended(vec![2, 8, 4]));
    }

    /// The Dropship's two forms are one bed, so the rotation carries into
    /// the between-missions track rather than starting over.
    #[test]
    fn the_dropships_two_forms_share_one_rotation() {
        let departed = Situation {
            room: Some("dropship"),
            deployed: true,
            ..Situation::default()
        };
        let between = Situation {
            between_missions: true,
            ..departed
        };
        assert_eq!(cue(&departed).key(), cue(&between).key());
        // And the four beds are still four.
        let keys: Vec<&str> = ["mechbay", "office", "spaceport", "dropship"]
            .map(|room| cue(&in_room(room)).key())
            .to_vec();
        assert_eq!(keys, ["mechbay", "office", "spaceport", "dropship"]);
    }

    #[test]
    fn narration_silences_the_bed() {
        assert_eq!(
            cue(&Situation {
                yielding: true,
                ..in_room("mechbay")
            }),
            Cue::Silence
        );
        // Even the override yields: a briefing over the Dropship's repair
        // work is still a briefing.
        assert_eq!(
            cue(&Situation {
                room: Some("mechbay"),
                deployed: true,
                working: true,
                yielding: true,
                ..Situation::default()
            }),
            Cue::Silence
        );
    }

    /// The player's switch silences every bed and leaves a screen's own
    /// track, which also plays over the narration's silence.
    #[test]
    fn the_shells_music_off_leaves_only_a_screens_own_track() {
        for situation in [
            in_room("mechbay"),
            Situation {
                main_menu: true,
                ..Situation::default()
            },
            Situation {
                deployed: true,
                working: true,
                ..in_room("mechbay")
            },
        ] {
            assert_ne!(cue(&situation), Cue::Silence);
            let muted = Situation {
                muted: true,
                ..situation
            };
            assert_eq!(cue(&muted), Cue::Silence);
            let feature = Situation {
                feature: Some(21),
                yielding: true,
                ..muted
            };
            assert_eq!(cue(&feature), Cue::Feature(21));
            assert_eq!(cue(&feature).tracks(), [21]);
        }
    }

    #[test]
    fn a_screen_with_no_room_and_a_room_with_no_assignment_play_nothing() {
        assert_eq!(cue(&Situation::default()), Cue::Silence);
        assert_eq!(
            cue(&in_room("a room authored after this rule")),
            Cue::Silence
        );
    }
}
