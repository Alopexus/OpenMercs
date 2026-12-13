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

/// The threshold between the two career endings.
pub const RICH_THRESHOLD: i32 = 15_000_000;

/// The media item each ending plays.
pub const RICH_ENDING: &str = "mrich";
pub const POOR_ENDING: &str = "mpoorw";
pub const LINEAR_ENDING: &str = "mend";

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
