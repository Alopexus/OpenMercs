//! **How many lancemates a mission takes** (ADR 0330): none on `sol1` to
//! `sol6`, `sig2`, `sig3`, `sig4`, `out1`, `out2`, `out3`, `mcc4` and `spa3`,
//! one on fifteen more, the whole lance everywhere else.
//!
//! **What the original does.** Each scene's briefing authors a limit
//! ([`mercs_formats::starmates`]). Its duty screen counts the crewed wingmen
//! and an assigned aerotech against it (`0x1002504D`). As the screen opens
//! (`0x1002330D`), a lance over the limit loses the aerotech, and if that is
//! not enough every wingman, their Mechs unassigned, with nothing said. Any
//! way on from there to the mission is then refused while the lance is over
//! it (`0x100236DE`, `0x10025ABD`, `0x10025B74`, `0x1005AC14`): *You can
//! assign only n starmates for this mission*. No shell mode is excepted, the
//! linear career's included.
//!
//! **Here** nobody is unassigned and nothing is refused: the lance is cut to
//! the limit at the launch, the first assigned in crew order flying, and the
//! screens before it say who stays. The limit is over the company's own
//! pilots alone, so in co-op the other players always fly. Settled before the
//! launch and written in it, so a recording needs no rule of its own.

use crate::career::Contract;
use crate::progression::ResourceSource;

/// The lance places beside the commander, and what a mission that authors no
/// limit takes. The original's own most is two wingmen (`0x100250C1`).
pub const LANCE: usize = 3;

/// The lancemates a scene takes whose briefing authors `limit`.
#[must_use]
pub fn lancemates(limit: Option<i32>) -> usize {
    limit.map_or(LANCE, |limit| {
        usize::try_from(limit).unwrap_or(0).min(LANCE)
    })
}

/// The lancemates `contract`'s mission takes. A generated contract has no
/// briefing resource, and so no limit.
#[must_use]
pub fn of(contract: &Contract, source: &impl ResourceSource) -> usize {
    lancemates(
        contract
            .generated
            .is_none()
            .then(|| source.starmate_limit(&contract.scenario))
            .flatten(),
    )
}

/// *no lancemates*, *one lancemate*, *3 lancemates*.
#[must_use]
pub fn words(lancemates: i32) -> String {
    match lancemates {
        i32::MIN..=0 => "no lancemates".to_owned(),
        1 => "one lancemate".to_owned(),
        n => format!("{n} lancemates"),
    }
}

/// **What the screens before a mission say of its limit**: `None` where it
/// takes the whole lance, else the limit and who of the lance stays.
#[must_use]
pub fn line(lancemates: usize, staying: &[&str]) -> Option<String> {
    if lancemates >= LANCE {
        return None;
    }
    let allows = format!(
        "This mission allows {}",
        words(i32::try_from(lancemates).unwrap_or(i32::MAX))
    );
    Some(match staying {
        [] => format!("{allows}."),
        [one] => format!("{allows}: {one} stays behind."),
        [most @ .., last] => format!("{allows}: {} and {last} stay behind.", most.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_and_one_are_kept_and_the_rest_is_the_whole_lance() {
        for (limit, takes) in [
            (Some(-1), 0),
            (Some(0), 0),
            (Some(1), 1),
            (Some(2), 2),
            (Some(3), 3),
            (Some(4), 3),
            (None, 3),
        ] {
            assert_eq!(lancemates(limit), takes, "{limit:?}");
        }
    }

    #[test]
    fn the_line_names_who_stays() {
        assert_eq!(line(3, &[]), None);
        assert_eq!(
            line(1, &[]).as_deref(),
            Some("This mission allows one lancemate.")
        );
        assert_eq!(
            line(1, &["Ann"]).as_deref(),
            Some("This mission allows one lancemate: Ann stays behind.")
        );
        assert_eq!(
            line(0, &["Ann", "Bo", "Cy"]).as_deref(),
            Some("This mission allows no lancemates: Ann, Bo and Cy stay behind.")
        );
    }
}
