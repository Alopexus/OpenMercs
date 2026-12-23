//! **Whether finding a thing is the task**, for the Enhanced HUD's mark on what
//! an objective asks to identify (ADR 0250).
//!
//! The mark (NOT SCANNED and the count on the target box, the ring on the radar
//! and the compass, the count on the objective's line) helps where a mission
//! sends the pilot to something whose place is known. Where the task is to tell
//! the thing from its neighbours by inspecting them, the mark answers the
//! question the mission asks: `tra3scn1` hides two loads of ammunition among six
//! hover trucks, and only those two wore it. Such a thing is marked once it has
//! been identified and not before.
//!
//! [`SORTED`] is every identification record of the archive with the reason for
//! its side, read from the scene's briefing, its objective lines and what stands
//! there (`mission_holds::the_identification_objectives_of_the_archive`, with
//! `MERCS_CENSUS_AROUND`). To move one, change its [`Finding`] here.

/// What the mission asks of a thing to identify.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// Finding it is the task: no mark before it has been identified.
    Search,
    /// Its place or its name is given: marked from the start.
    Known,
}

/// One scene's identification records and which side they are on.
#[derive(Debug, Clone, Copy)]
pub struct Sorted {
    pub scene: &'static str,
    /// The records of the player's star, by index.
    pub records: &'static [usize],
    pub finding: Finding,
    pub why: &'static str,
}

const fn search(scene: &'static str, records: &'static [usize], why: &'static str) -> Sorted {
    Sorted {
        scene,
        records,
        finding: Finding::Search,
        why,
    }
}

const fn known(scene: &'static str, records: &'static [usize], why: &'static str) -> Sorted {
    Sorted {
        scene,
        records,
        finding: Finding::Known,
        why,
    }
}

/// **The archive's 24 identification records, in 16 scenes.** Each thing of a
/// search says what it is when it is inspected (the quoted word), which is how
/// the pilot learns that this was the one.
pub const SORTED: [Sorted; 16] = [
    search(
        "bet3scn1",
        &[7, 8],
        "\"Identify and destroy the rebel leaders\": one of three SRM Carriers (\"Tank Leader\") and a Panther (\"Rebel Leader Evers\") among the rebels",
    ),
    search(
        "bet5scn1",
        &[7, 8],
        "\"Identify and target the rebel leaders\": the same two among the same rebels (\"Tank Leader\", \"Rebel Leader Evers\")",
    ),
    search(
        "dom1scn1",
        &[18],
        "\"Identify and destroy the force commander\": one of five that all read Unknown Mech (\"Commander\")",
    ),
    known(
        "gra2scn1",
        &[6],
        "the briefing and the line name the Mech to inspect, the Legion's only Catapult",
    ),
    known(
        "gra5scn1",
        &[1],
        "the briefing puts the cache in the liner's hull, and its crates are the one thing there that can be a target beside three Mechs",
    ),
    search(
        "lut3scn1",
        &[1],
        "\"Search the nav points. Find the Smoke Jaguar Commander\": one of six Jaguar Mechs (\"SJ Commander\")",
    ),
    search(
        "lut6scn1",
        &[1],
        "\"Find the Jaguar Commander\": one of five Jaguar Mechs (\"SJ Commander\")",
    ),
    search(
        "mcc2scn1",
        &[3],
        "\"Find Sho-Sa Varus by inspecting buildings and 'Mechs\" (\"Sho-Sa Varus\")",
    ),
    search(
        "mcc4scn1",
        &[10],
        "the briefing names the Rising Sun Hotel and not its place, in a city of buildings (\"Rebels\")",
    ),
    search(
        "mcc7scn1",
        &[10],
        "the same hotel in the same city (\"Rebels\")",
    ),
    search(
        "med1scn1",
        &[1],
        "one of six Supply Vehicles carries the explosives (\"Unreported Shipment!\")",
    ),
    known(
        "rec2scn1",
        &[2, 3, 4, 5],
        "\"Go to Nav Alpha and identify the enemy DropShips\": all four, and nothing else there looks like one",
    ),
    known(
        "sur1scn1",
        &[5],
        "Nav Alpha stands beside it, and the line and the readout both name it, Chemical Plant",
    ),
    search(
        "tra3scn1",
        &[7, 8],
        "\"Identify the trucks carrying ammunition\": two of six Hover Trucks (\"Ammunition\")",
    ),
    search(
        "wol3scn1",
        &[10],
        "\"Find the Clan Commander\", who must not be destroyed: one of five Jaguar Mechs (\"Jaguar Commander\")",
    ),
    known(
        "wou1scn1",
        &[1, 2, 3],
        "\"Identify the damaged 'Mechs near Nav Alpha\": the scene's nav point stands on them, and all three of its Rasalhague Mechs are asked for",
    ),
];

/// **How `record` of the player's star in `scene` is to be marked.** A record
/// [`SORTED`] does not hold (an add-on's scene, or none known) is a
/// [`Finding::Search`]: a mark that is missing costs an inspection, one that is
/// there gives the answer away.
#[must_use]
pub fn finding(scene: &str, record: usize) -> Finding {
    SORTED
        .iter()
        .find(|row| row.scene.eq_ignore_ascii_case(scene) && row.records.contains(&record))
        .map_or(Finding::Search, |row| row.finding)
}
