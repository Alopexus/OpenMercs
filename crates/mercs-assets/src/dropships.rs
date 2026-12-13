//! **Which DropShips are shaped for atmospheric flight** (wave 5, R13).
//!
//! The owner, asked whether a DropShip waiting in the air should circle as
//! the waiting fighters do: "Depends on the dropship type. The large
//! ovaloid type dropships typically land vertically and should not circle.
//! However the dropships that are capable of atmospheric flight (these look
//! more like very large aerotech craft) can run a patrol circle when idle
//! also, yes."
//!
//! Every DropShip model the archive places, read from its shape (R13's
//! contact sheet, `imports/remake/world/r13/dropships-1/dropships-sheet.png`
//! on the share, every model at one scale, side-on and from above; the
//! owner confirms it before it is flown):
//!
//! | Model | Placed as | Shape | Kind |
//! | --- | --- | --- | --- |
//! | `DROPA` | AI actor, raw class 2: iva3, iva5, rev1, sig1 (two) | a flat lifting body 87 m long and 23 m tall, swept wings, twin fins, engines aft, a wedge nose (parts `PA1*`) | **aerodyne** |
//! | `DROPZ` | AI actor, raw class 8: gra2, sig3, sig4, wol1 | the same mesh as `DROPA` | **aerodyne** |
//! | `V_BDROPA` | structure: rog1, random `drpshp5` | `DROPA`'s hull, landed | aerodyne (never flies) |
//! | `V_1DROPX` | structure: dow2 | the lifting body and fins, crashed nose-down | aerodyne (never flies) |
//! | `V_BDROPB` | structure: random `drpshp4` | a 35 m sphere on legs | ovaloid |
//! | `V_BDROPC` | structure, and path tasks: 15 scenes, random `drpshp3` | an 83 m sphere on legs | ovaloid |
//! | `V_BDROPD` | structure: random `drpshp2` | a 94 m sphere on legs | ovaloid |
//! | `V_BDROPE` | structure, and path tasks: big1, buz1, rec2, random `drpshp1` | a 139 m tall egg with a spire, on legs | ovaloid |
//!
//! Only AI actors circle (`mercs_sim::craft_patrol`); the ovaloids are all
//! structures, flown by path tasks if at all, which no patrol touches. So
//! the list that matters is the actors': [`AERODYNES`].

/// The DropShip actors (`MGEO` symbols, as a spawn names its chassis)
/// shaped for atmospheric flight.
pub const AERODYNES: [&str; 2] = ["DROPA", "DROPZ"];

/// Whether the chassis an actor was spawned from is an aerodyne DropShip.
#[must_use]
pub fn is_aerodyne(chassis: &str) -> bool {
    AERODYNES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(chassis))
}

/// The actor indices whose chassis, `actor_chassis[index]`, is an aerodyne
/// DropShip.
#[must_use]
pub fn aerodynes(actor_chassis: &[String]) -> Vec<usize> {
    actor_chassis
        .iter()
        .enumerate()
        .filter(|(_, chassis)| is_aerodyne(chassis))
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_dropship_actors_are_aerodynes_by_name_in_any_case() {
        assert!(is_aerodyne("dropz") && is_aerodyne("DROPA"));
        assert!(!is_aerodyne("AIRCRFTC") && !is_aerodyne("V_BDROPC") && !is_aerodyne(""));
        let names = ["catapult", "dropz", "", "aircrftc", "DropA"].map(str::to_owned);
        assert_eq!(aerodynes(&names), vec![1, 4]);
    }
}
