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
/// What a defeat that ends the career plays outside Classic (ADR 0327).
pub const DEFEAT_ENDING: &str = "mdeath";
/// What the ending says of it, where the others name the company's worth.
pub const DEFEAT_LINE: &str = "Defeated: the company did not survive its last mission.";

/// **Whether an abort of a mission whose failure ends the career goes back
/// to before it**, on this one line (ADR 0327). Classic's abort is the
/// original's: a failure, and the career's end.
#[must_use]
pub const fn abort_flies_again(preset: Preset) -> bool {
    !matches!(preset, Preset::Classic)
}

/// **Whether a defeat that ends the career plays [`DEFEAT_ENDING`]**, on
/// this one line (ADR 0327). The original picks by the company's worth.
#[must_use]
pub const fn defeat_plays_the_death_film(preset: Preset) -> bool {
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

/// Whether `career` ended on a mission it lost, and not by retiring once
/// the story was over (selector 4, which asks). Read from what the save
/// keeps, so a finished career loaded again answers the same.
#[must_use]
pub fn by_defeat(career: &Career, contract: &Contract) -> bool {
    career.terminated
        && career.mode == Mode::MercenaryCommander
        && contract.campaign_type_selector != 4
        && !contract.last_mission_success
        && failure_is_the_end(contract)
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
