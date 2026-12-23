//! The ending, research item R5 of
//! [the campaign plan](../../../docs/PLAN_CAMPAIGN.md), read 2026-09-11 from
//! `0x1001EC9A`, the routine the selector posts when a successor is `DEATH`,
//! and the shell's own end-career menu item, which does the same.
//!
//! In career mode the routine sets the selector to 4, writes a score record
//! (the player's name, the unit's, and the net worth), and plays one of two
//! media items by net worth: `mrich` when the balance plus the valuation of
//! everything owned reaches 15,000,000, `mpoorw` below it. In the linear
//! Mercenary mode it plays `mend`. The media are video, milestone 7's; the
//! ending screen names them until then.

use crate::career::{Career, Contract, Mode};
use crate::lab;
use crate::progression::DEATH;
use crate::ruleset::Preset;

/// The threshold between the two career endings.
pub const RICH_THRESHOLD: i32 = 15_000_000;

/// The media item each ending plays.
pub const RICH_ENDING: &str = "mrich";
pub const POOR_ENDING: &str = "mpoorw";
pub const LINEAR_ENDING: &str = "mend";
/// The death film: a pilot shot by the man who finds him.
pub const DEATH_ENDING: &str = "mdeath";

/// How a career-ending mission was lost, by what the save keeps of it. A
/// pilot killed is in neither: his death film ends the session before any
/// settlement, and no ending follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// He came out of it in his Mech: an objective failed, the time ran out
    /// or he left the area. The original's reports do not tell these apart.
    InHisMech,
    /// He ejected, and the Mech is gone.
    OnFoot,
}

/// **What a defeat plays and says** in place of the company's worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Defeat {
    /// One of the original's films, never the rich ending's.
    pub film: &'static str,
    /// The ending's line for each [`Loss`].
    in_his_mech: &'static str,
    on_foot: &'static str,
}

impl Defeat {
    #[must_use]
    pub const fn line(&self, loss: Loss) -> &'static str {
        match loss {
            Loss::InHisMech => self.in_his_mech,
            Loss::OnFoot => self.on_foot,
        }
    }

    const fn either(film: &'static str, line: &'static str) -> Self {
        Self {
            film,
            in_his_mech: line,
            on_foot: line,
        }
    }
}

/// **The contracts a defeat ends a career on, and how** (ADR 0327): the film
/// follows what the original's own report of the loss (the scene's `DBFF`)
/// says became of the pilot. He dies in it, and it is the death film; he
/// lives, and it is the poor one: a man in a dark room with a beer, watching
/// other people's Mechs on a screen.
pub const DEFEATS: [(&str, Defeat); 11] = [
    // "MISSION FAILED - YOU ARE EXECUTED": a bondsman who broke his oath to
    // Clan Wolf. SIG5 is SIG2's mission on another chain.
    ("sig2cam1", RECAPTURED),
    ("sig5cam1", RECAPTURED),
    // The same sentence, once the pirates' DropShip is destroyed (SIG3), or
    // the JumpShip driven off (SIG4).
    ("sig3cam1", LEFT_ON_SIGURD),
    ("sig4cam1", LEFT_ON_SIGURD),
    // "YOU ARE MAROONED": the Dread Legion offers him for ransom, and the
    // Combine will not pay. He lives, on Gravenhague.
    (
        "gra4cam1",
        Defeat {
            film: POOR_ENDING,
            in_his_mech: "Marooned on Gravenhague. The Combine would not pay your ransom.",
            on_foot: "On foot on Gravenhague, the last DropShip gone, and nobody to pay your ransom.",
        },
    ),
    // "YOU ARE CAPTURED": twenty years of hard labor for the raids and eight
    // civilians. IVA5 is the same escape after a worse campaign, and its
    // report the same words.
    ("iva3cam1", CAPTURED),
    ("iva5cam1", CAPTURED),
    // "YOU ARE DEAD": the pirates behind the Jandex job take the Mech and
    // sell him into slavery, where he is killed two years later.
    (
        "masbcam1",
        Defeat::either(
            DEATH_ENDING,
            "Ambushed on Pitkin and sold into slavery. You were dead in two years.",
        ),
    ),
    // "YOU DIE IN SPACE WHEN YOUR OXYGEN RUNS OUT": the command center or the
    // engines lost, and the rescue ships with them. The same report for both.
    ("spa1cam1", ADRIFT),
    ("spa2cam1", ADRIFT),
    // "MISSION FAILED" and no word of the pilot: the Jaguars break the line,
    // and others hold Luthien. The story's own film (`mend`) is a victory, at
    // Tukayyid, by a Mech that stands at its end over the Clans' wrecks: not
    // for the man who lost the line.
    (
        "lut4cam1",
        Defeat {
            film: POOR_ENDING,
            in_his_mech: "The Jaguars broke your line. Luthien was held without you.",
            on_foot: "Your Mech lost and the line with it. Luthien was held without you.",
        },
    ),
];

const RECAPTURED: Defeat = Defeat::either(
    DEATH_ENDING,
    "Recaptured on Sigurd. Clan Wolf executes a bondsman who breaks his oath.",
);
const LEFT_ON_SIGURD: Defeat = Defeat::either(
    DEATH_ENDING,
    "Left behind on Sigurd. Clan Wolf executes a bondsman who breaks his oath.",
);
const CAPTURED: Defeat = Defeat {
    film: POOR_ENDING,
    in_his_mech: "Captured on New Ivaarsen. Twenty years of hard labor, and no company left.",
    on_foot: "Taken on foot on New Ivaarsen. Twenty years of hard labor, and no company left.",
};
const ADRIFT: Defeat = Defeat::either(
    DEATH_ENDING,
    "The Ice Ship falls into the sun. Your air ran out long before.",
);
/// A definition that is not in the table, as an add-on's. Its pilot lives:
/// one killed has had the death film already.
const ANY_OTHER: Defeat = Defeat::either(
    POOR_ENDING,
    "Defeated. The company did not survive its last mission.",
);

/// The [`Defeat`] of the contract called `definition`.
#[must_use]
pub fn defeat_of(definition: &str) -> Defeat {
    DEFEATS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(definition))
        .map_or(ANY_OTHER, |(_, defeat)| *defeat)
}

/// **Whether an abort of a mission whose failure ends the career goes back
/// to before it**, on this one line (ADR 0327). Classic's abort is the
/// original's: a failure, and the career's end.
#[must_use]
pub const fn abort_flies_again(preset: Preset) -> bool {
    !matches!(preset, Preset::Classic)
}

/// **Whether a defeat ends the career as [`DEFEATS`] has it**, on this one
/// line (ADR 0327): its film and its words, before the balance is asked
/// about, and the story's last battle among them. The original picks the film
/// by the company's worth, and gives the story's end to a lost `LUT4CAM1`.
#[must_use]
pub const fn defeat_has_its_own_ending(preset: Preset) -> bool {
    !matches!(preset, Preset::Classic)
}

/// Whether losing `contract` is the end: its first failure successor is
/// `DEATH`. In the archive, `SIG2CAM1` to `SIG5CAM1`, `GRA4`, `IVA3`, `IVA5`,
/// `MASB`, `SPA1`, `SPA2` and the story's last, `LUT4`.
#[must_use]
pub fn failure_is_the_end(contract: &Contract) -> bool {
    contract
        .failure_successors
        .first()
        .is_some_and(|name| name.eq_ignore_ascii_case(DEATH))
}

/// **Which contracts a defeat ends the career on, outside Classic**, on this
/// one line: every one whose failure does, the story's last battle too. With
/// `&& contract.campaign_type_selector != 4` a lost `LUT4CAM1` has the
/// story's end again, as the original gives it.
#[must_use]
pub fn defeat_is_the_end(contract: &Contract) -> bool {
    failure_is_the_end(contract)
}

/// How `career` was defeated, where it ended on a mission it lost; `None`
/// where it did not, or retired. Read from what the save keeps, so a finished
/// career loaded again answers the same: an ejected commander has no Mech.
#[must_use]
pub fn loss(career: &Career, contract: &Contract) -> Option<Loss> {
    (career.terminated
        && career.mode == Mode::MercenaryCommander
        && !(career.free_play_unlocked && contract.campaign_type_selector == 4)
        && !contract.last_mission_success
        && defeat_is_the_end(contract))
    .then(|| match career.player().and_then(|p| p.assigned_mech) {
        Some(_) => Loss::InHisMech,
        None => Loss::OnFoot,
    })
}

/// The net worth the ending is judged on, `0x1004A8F8` plus the balance:
/// every owned Mech at the lab's valuation for the career's year, and
/// every owned item at its stored value.
#[must_use]
pub fn net_worth(career: &Career, career_year: i32) -> i32 {
    let mechs: i32 = career
        .hangar
        .iter()
        .map(|mech| lab::valuation(mech, career_year))
        .fold(0i32, i32::wrapping_add);
    let items: i32 = career
        .inventory
        .iter()
        .map(|item| item.value)
        .fold(0i32, i32::wrapping_add);
    career.balance.wrapping_add(mechs).wrapping_add(items)
}

/// Which ending a career has earned.
#[must_use]
pub fn resource(career: &Career, career_year: i32) -> &'static str {
    match career.mode {
        Mode::Mercenary => LINEAR_ENDING,
        Mode::MercenaryCommander => {
            if net_worth(career, career_year) < RICH_THRESHOLD {
                POOR_ENDING
            } else {
                RICH_ENDING
            }
        }
    }
}

/// Replacement-Mech gate at 0x1004AC2C; see campaign-cinematics.md.
pub fn can_afford_replacement(career: &Career, contract: &Contract) -> bool {
    !career.hangar.is_empty()
        || net_worth(career, contract.campaign_year)
            >= contract
                .offered
                .mechs
                .iter()
                .fold(100_000_000, |least, mech| {
                    least.min(lab::valuation(mech, contract.campaign_year))
                })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{Item, ItemClass};

    /// **Every defeat has a film that is not a victory's**, words for both
    /// ways of losing, and no name twice; one nobody listed takes the poor
    /// film.
    #[test]
    fn a_defeat_is_never_shown_as_a_victory() {
        for (index, (name, defeat)) in DEFEATS.iter().enumerate() {
            assert!([DEATH_ENDING, POOR_ENDING].contains(&defeat.film), "{name}");
            for loss in [Loss::InHisMech, Loss::OnFoot] {
                assert!(!defeat.line(loss).is_empty(), "{name}");
            }
            assert!(DEFEATS[..index].iter().all(|(other, _)| other != name));
            assert_eq!(defeat_of(&name.to_uppercase()), *defeat);
        }
        assert_eq!(defeat_of("mymod").film, POOR_ENDING);
    }

    #[test]
    fn the_threshold_is_strict_and_the_linear_mode_has_its_own_ending() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 14_999_999);
        assert_eq!(resource(&career, 3050), POOR_ENDING);
        career.inventory.push(Item {
            class: ItemClass::Weapon,
            catalog_index: 0,
            value: 1,
            installed: None,
            damaged: false,
        });
        assert_eq!(net_worth(&career, 3050), 15_000_000);
        assert_eq!(resource(&career, 3050), RICH_ENDING);
        let linear = Career::new(Mode::Mercenary, "s", "u", "p", 0);
        assert_eq!(resource(&linear, 3050), LINEAR_ENDING);
    }
}
