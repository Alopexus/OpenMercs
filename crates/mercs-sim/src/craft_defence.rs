//! **wol1's defenders engage the rescue helicopter near their platforms**
//! (wave 5, stage 12's R16, `RULE` version 67, a placeholder; the owner's
//! aside under stage 11's Q13: "the hostile clan mechs on wol1scn1 should
//! probably engage the friendly helicopter as it's approaching each of their
//! platforms, assuming that they haven't already engaged the player's
//! lance", and in the session: "I think that they should, but only if
//! they're not already engaging the player, and at a sensible engagement
//! distance to keep it reasonable for the player to defend the helicopter
//! as the mission is authored", Classic too: "It probably should, yes.").
//!
//! **What both builds do.** wol1scn1's rescue helicopter (`WOL1ARE5` #1,
//! a world placement of 500 hit points flown by a path task) lands on the
//! three hills the Clan holds, Nav Alpha, Beta and Gamma, where groups 1
//! (a Nova and a Kit Fox), 2 (a Summoner and a Timber Wolf) and 3 (a
//! Warhawk) stand powered down under a `0x400` hold. The archive's tables
//! (identical in both builds' archives) send one of them after it: group
//! 1's record 1, "destroy `wol1are5`", which their record change releases
//! once the player's own record 5 (a reach within 500 m of the group's
//! start) completes, and which the work assignment (16-bit `0x1000C4C4`)
//! hands to an idle or following actor as a `target` order on the
//! helicopter's handle. Groups 2 and 3 are ordered at the player alone. And
//! nothing else sends a Mech at a static object: the sighting every hold,
//! idle or follower carries is a reactive-nearest search of the hostile
//! **actors** (`DEFLT`'s selector `0x4201`, 16-bit `0x10009B73` into
//! `0x100098FF`, 8-bit `0x10006850` into `0x10006660`), and the reactive
//! acquisition answers only an actor in `attack` against it (16-bit
//! `0x1000A058`, 8-bit `0x10006BE0`). So in both builds a defender
//! engages the helicopter only when the player has reached Nav Alpha's
//! group, and only that group.
//!
//! [`CraftDefence::Engaged`] (both presets' column) lets each defender
//! group [`DEFENCES`] names **sight the helicopter as it sights a hostile
//! Mech**: inside the actor's own sighting range (its `GPS` range for the
//! `-1` operand while it is held, the `-2` one otherwise: 400 m for group
//! 1, 500 m for groups 2 and 3), the sighting forwarded to its group's
//! leader, who sends one actor that is in neither `target` nor `attack`
//! (so not one already engaging the player or his lance) after it, saving
//! what it was doing, exactly as the leader answers a sighting
//! (`0x1000C0C2`). One held actor so sent wakes and takes its start-up
//! first. And it lets go again, back to what it was doing, once the
//! helicopter is farther from it than that range: the helicopter flies on
//! to the next hill and the defender stays on its own.
//!
//! **The helicopter is the lowest priority** (R16r; the owner: "the
//! helicopter should be a low priority target to the enemy mechs compared
//! to the player and their lance"). A defender sights it only while no
//! hostile actor (the player or one of his lance) is inside that same
//! range, by the same search its own sighting makes (`DEFLT`'s
//! reactive-nearest of selector `0x4201`), so a hostile in range is left to
//! that sighting. And a defender on the helicopter, sent by the sighting or
//! by the table's own order (group 1's record 1), turns at once on the
//! nearest hostile actor that comes inside its range, entering `target` on
//! it as the reactive acquisition enters it on an attacker: one the
//! sighting sent keeps what it saved (it goes back to it when that fight
//! ends), one the order sent saves the order (it goes back to the
//! helicopter). A defender engaging the player or his lance never sights
//! the helicopter at all, nor does the leader send it (its dispatch takes
//! only an actor in neither `target` nor `attack`).
//! [`CraftDefence::Authored`] is both builds: every recording made before
//! version 67 and `MERCS_CRAFT_DEFENCE=authored`.

use crate::ai::{TargetFamily, TargetHandle};
use crate::movement::Vector3;
use mercs_maths::Maths;

/// **Whether wol1's defenders engage the helicopter on their own.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftDefence {
    /// Both builds: only the table's own order sends a defender at it.
    Authored,
    /// Each defender sights it inside its own sighting range.
    #[default]
    Engaged,
}

impl CraftDefence {
    /// Whether the defenders sight the craft.
    #[must_use]
    pub fn engaged(self) -> bool {
        self == Self::Engaged
    }
}

/// One defended craft: the scene, the player's record whose binding names
/// it (its first bound handle, which must be a static object), and the AI
/// groups that defend against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Defence {
    pub scene: &'static str,
    /// The player's group and record that bind the craft.
    pub craft_group: u8,
    pub craft_record: u8,
    pub defenders: &'static [u8],
}

/// **wol1scn1's rescue helicopter**, bound by the player's record 4,
/// "Defend Helicopter" (a protect of `wol1are5`), and the three hills'
/// groups.
pub const DEFENCES: [Defence; 1] = [Defence {
    scene: "wol1scn1",
    craft_group: 0,
    craft_record: 4,
    defenders: &[1, 2, 3],
}];

/// What a running mission needs: the craft's handle and its defenders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub craft: TargetHandle,
    pub defenders: Vec<u8>,
}

/// **The watch for `scene`**, from the craft's binding: `bound(group,
/// record)` answers the handles a record bound. `None` for a scene
/// [`DEFENCES`] does not name, or one whose record binds no static.
pub fn watch_for(
    scene: &str,
    bound: impl Fn(u8, u8) -> Option<Vec<TargetHandle>>,
) -> Option<Watch> {
    let defence = DEFENCES
        .iter()
        .find(|d| d.scene.eq_ignore_ascii_case(scene))?;
    let craft = bound(defence.craft_group, defence.craft_record)?
        .into_iter()
        .find(|h| h.family() == Some(TargetFamily::StaticWorldObject))?;
    Some(Watch {
        craft,
        defenders: defence.defenders.to_vec(),
    })
}

/// What one defender does about the craft this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Nothing.
    Nothing,
    /// It sights the craft: the sighting goes to its leader.
    Sights,
    /// It lets the craft go: back to what it was doing.
    LetsGo,
    /// It turns from the craft on the hostile actor inside its range (R16r:
    /// the craft is the lowest priority).
    Turns,
}

/// **One defender's answer**: `on_craft` whether its working target is the
/// craft and it is in `target` or `attack`, `excursion` whether it holds a
/// saved state (it was sent by a sighting, not by an order), `free`
/// whether it is in neither `target` nor `attack`, `distance` its
/// horizontal distance from the craft, `range` its sighting range and
/// `hostile` whether a hostile actor (the player or one of his lance) is
/// inside that range. A hostile in range always wins over the craft.
#[must_use]
pub fn answer(
    on_craft: bool,
    excursion: bool,
    free: bool,
    distance: f32,
    range: f32,
    hostile: bool,
) -> Answer {
    if on_craft {
        if hostile {
            Answer::Turns
        } else if excursion && distance > range {
            Answer::LetsGo
        } else {
            Answer::Nothing
        }
    } else if free && distance < range && !hostile {
        Answer::Sights
    } else {
        Answer::Nothing
    }
}

/// The horizontal distance the sighting compares, as the acquisition
/// resolves a target's.
#[must_use]
pub fn horizontal(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).squared() + (a.z - b.z).squared()).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watch_is_wol1s_helicopter_and_its_three_hills() {
        let heli = TargetHandle::new(TargetFamily::StaticWorldObject, 25);
        let actor = TargetHandle::new(TargetFamily::Actor, 3);
        let bound = |g: u8, r: u8| (g == 0 && r == 4).then(|| vec![actor, heli]);
        assert_eq!(
            watch_for("WOL1SCN1", bound),
            Some(Watch {
                craft: heli,
                defenders: vec![1, 2, 3]
            })
        );
        assert_eq!(watch_for("bet4scn1", bound), None, "another scene");
        assert_eq!(
            watch_for("wol1scn1", |_, _| Some(vec![actor])),
            None,
            "no static bound"
        );
    }

    /// A free defender sights it inside its range; one on it from a
    /// sighting lets go outside the range; one an order sent, or one
    /// engaging something else, does neither.
    #[test]
    fn a_defender_sights_inside_its_range_and_lets_go_outside_it() {
        let range = 40_000.0;
        assert_eq!(
            answer(false, false, true, 39_999.0, range, false),
            Answer::Sights
        );
        assert_eq!(
            answer(false, false, true, 40_001.0, range, false),
            Answer::Nothing
        );
        assert_eq!(
            answer(false, true, false, 10_000.0, range, false),
            Answer::Nothing,
            "engaging the player"
        );
        assert_eq!(
            answer(true, true, false, 40_001.0, range, false),
            Answer::LetsGo
        );
        assert_eq!(
            answer(true, true, false, 39_000.0, range, false),
            Answer::Nothing
        );
        assert_eq!(
            answer(true, false, false, 90_000.0, range, false),
            Answer::Nothing,
            "the table's order"
        );
    }

    /// **The craft is the lowest priority** (R16r): a hostile inside the
    /// range keeps a free defender off it, and turns one on it, sent by a
    /// sighting or by the order, at whatever distance the craft is; one
    /// engaging something else still never sights it.
    #[test]
    fn a_hostile_in_range_wins_over_the_craft() {
        let range = 40_000.0;
        assert_eq!(
            answer(false, false, true, 10_000.0, range, true),
            Answer::Nothing
        );
        assert_eq!(
            answer(false, true, true, 10_000.0, range, true),
            Answer::Nothing
        );
        for excursion in [true, false] {
            for distance in [10_000.0, 40_001.0] {
                assert_eq!(
                    answer(true, excursion, false, distance, range, true),
                    Answer::Turns,
                    "{excursion} {distance}"
                );
            }
        }
        for hostile in [false, true] {
            assert_eq!(
                answer(false, false, false, 10_000.0, range, hostile),
                Answer::Nothing,
                "engaging another"
            );
        }
    }
}
