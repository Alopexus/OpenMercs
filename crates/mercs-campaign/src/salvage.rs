//! Salvage gate, fixed yield judgement and copy-based recovery transactions.
//! [The salvage specification](../../../docs/behavior/campaign-salvage.md)
//! reads the table compiled into the debrief constructor at `0x1001EDE1`,
//! keyed by the definition's three-letter prefix and the digit after it.
//! The screen behind the button, the file and the yield rule are milestone
//! 4's, beside the hangar whose capacity it enforces.

mod recovery;
pub use recovery::*;

use crate::career::{Contract, Mode};

/// Whether the debrief for this name may offer the salvage button.
///
/// The table as compiled, case-insensitively on the prefix; a prefix the
/// table does not name is not allowed, which is the routine's default. The
/// digit is the fourth character, `0` when it is not a digit, which is how
/// `atoi` reads it.
///
/// The name the original reads is career `+0x166`, which the campaign
/// loader fills with the definition header's **scene** (`ran%dscn1` for a
/// random contract), not the definition's own name; [`contract_allowed`]
/// asks with it.
#[must_use]
pub fn allowed(scene: &str) -> bool {
    let lower = scene.to_ascii_lowercase();
    let prefix: String = lower.chars().take(3).collect();
    let mission = lower
        .chars()
        .nth(3)
        .and_then(|c| c.to_digit(10))
        .unwrap_or(0);
    match prefix.as_str() {
        "bet" => matches!(mission, 1 | 3 | 4 | 5),
        "gra" => matches!(mission, 1 | 2 | 3 | 5),
        "iva" => mission == 1,
        "lut" => matches!(mission, 1 | 2 | 4 | 5 | 6),
        "mcc" => matches!(mission, 3 | 4 | 6 | 7),
        "tra" => mission == 4,
        "spa" | "wol" | "big" | "dou" | "dow" | "med" | "mou" | "myb" | "out" | "rev" | "rog"
        | "sur" | "sol" => true,
        // `buz`, `dom`, `rec`, `wou`, `ran` and every unnamed prefix.
        _ => false,
    }
}

/// The scene that adds a Kodiak to the pile outright, `out` mission 3;
/// the loader's award and the gate's override for it. The loader reads the
/// same career `+0x166` as the gate.
#[must_use]
pub fn awards_kodiak(scene: &str) -> bool {
    let lower = scene.to_ascii_lowercase();
    lower.starts_with("out") && lower.chars().nth(3) == Some('3')
}

/// **The debrief's gate for a contract**: the table read with the scene the
/// contract launches, in the career mode only. The constructor skips the
/// table and offers nothing when `shell_mode` (`+0x23BB`) is not 1, so the
/// linear mode's definitions, which fly the story scenes, offer none.
///
/// **A decided departure sits above the table, in both rulesets** (ADR
/// 0294, the owner's decisions of 2026-12-19): a contract whose own
/// evaluation promises salvage the table keeps on none of its missions
/// ([`a_promise_the_table_keeps_nowhere`]) offers it on the mission that
/// carries the evaluation. The table itself is the original's.
#[must_use]
pub fn contract_allowed(contract: &Contract, mode: Mode) -> bool {
    mode == Mode::MercenaryCommander
        && (allowed(&contract.scenario) || a_promise_the_table_keeps_nowhere(contract))
}

/// **ADR 0294: the contract's own evaluation promises salvage, and the
/// original's table keeps that promise on none of the contract's
/// missions.** Its *ComStar contract evaluation* declares `Salvage Rights:`
/// and the declaration is the audited one
/// ([`crate::terms::promises_salvage`]); the audited record of where the
/// table keeps each promise ([`crate::terms::AUDITED_SALVAGE_KEPT`]) has
/// none for it. Where the table keeps a promise on a later mission (the MCC
/// contract's on `MCC3`, the TRA contract's on `TRA4`) the first mission
/// keeps the table's answer. The evaluation sits on a contract's first
/// definition, so its later missions keep the table's answer too. A
/// generated contract's evaluation is the generator's, and its gate stays
/// the table's.
#[must_use]
pub fn a_promise_the_table_keeps_nowhere(contract: &Contract) -> bool {
    contract.generated.is_none()
        && crate::terms::promises_salvage(
            &contract.definition,
            crate::terms::declared(&contract.body_text)
                .salvage_rights
                .as_deref(),
        )
        && crate::terms::promise_kept_on_no_mission(&contract.definition)
}

/// **Why a won mission offers no salvage**, where its contract's
/// evaluation declares salvage rights and the original's table refuses the
/// scene (the owner's decision of 2026-12-19, both rulesets). Every refusal
/// of those contracts fits its briefing ([`AUDITED_WITHHELD`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withheld {
    /// The unit leaves the field: an evacuation, a retreat to the DropShip.
    Withdrew,
    /// A raid behind the lines, then away before the enemy gathers.
    Raid,
    /// A covert operation: a secret base, an ambush from hiding, an
    /// assassination.
    Covert,
    /// A training exercise.
    Training,
    /// An escape: prisoners breaking out and running for a DropShip.
    Escape,
}

/// **The debrief's line for each reason**, in place of "Salvage: none on
/// this contract." One line each, so a change of wording is one line here.
pub const WITHHELD_LINES: [(Withheld, &str); 5] = [
    (
        Withheld::Withdrew,
        "Salvage: none. The unit withdrew from the field.",
    ),
    (
        Withheld::Raid,
        "Salvage: none. A raid behind the lines leaves no time to recover anything.",
    ),
    (
        Withheld::Covert,
        "Salvage: none. A covert operation leaves nothing behind.",
    ),
    (
        Withheld::Training,
        "Salvage: none. Nothing is recovered from a training exercise.",
    ),
    (
        Withheld::Escape,
        "Salvage: none. The unit escaped and could not stop to recover anything.",
    ),
];

impl Withheld {
    /// The debrief's line ([`WITHHELD_LINES`]).
    #[must_use]
    pub fn line(self) -> &'static str {
        WITHHELD_LINES
            .iter()
            .find(|row| row.0 == self)
            .map_or("Salvage: none on this contract.", |row| row.1)
    }
}

/// **The audited reasons, by scene**, 2026-12-19: every scene a mission of
/// a contract whose evaluation declares salvage rights flies where the
/// gate refuses salvage, each checked against its briefing. Keyed on the
/// scene, as the gate is, so a second run or a failure branch that flies
/// the same scene (`TRAXCAM1`, `MCC5CAM1`'s successors, `SIG5CAM1` on
/// `SIG2SCN1`, `IVA5CAM1` on `IVA3SCN1`) carries the same reason.
/// `SIG1SCN1` would be a raid, but its contract's promise opens it
/// ([`a_promise_the_table_keeps_nowhere`]). `mercs-shell`'s `salvage_gate`
/// test holds this table to the archive both ways.
pub const AUDITED_WITHHELD: [(&str, Withheld); 15] = [
    // The governor's evacuation of Washkatin.
    ("bet2scn1", Withheld::Withdrew),
    // "We must leave Gravenhague."
    ("gra4scn1", Withheld::Withdrew),
    // "Destroy the landing field and then escape as quickly as possible."
    ("iva2scn1", Withheld::Raid),
    // "It is time for you to flee before you are captured."
    ("iva3scn1", Withheld::Withdrew),
    ("iva4scn1", Withheld::Raid),
    // "Sneak across the valley and find the Smoke Jaguar Commander."
    ("lut3scn1", Withheld::Covert),
    // "We must keep the base's location secure."
    ("mcc1scn1", Withheld::Covert),
    // "You'll start out hidden in a cave."
    ("mcc2scn1", Withheld::Covert),
    // "Avoid all enemies if possible."
    ("mcc5scn1", Withheld::Covert),
    // "Find the DropShip so we can get to your 'Mech and get off-planet."
    ("sig2scn1", Withheld::Escape),
    // "This run for the landing zone."
    ("sig3scn1", Withheld::Escape),
    ("sig4scn1", Withheld::Escape),
    // "Training Mission", "target practice", "Your training is nearly
    // complete."
    ("tra1scn1", Withheld::Training),
    ("tra2scn1", Withheld::Training),
    ("tra3scn1", Withheld::Training),
];

/// The audited reason for `scene` ([`AUDITED_WITHHELD`]), case-insensitively.
#[must_use]
pub fn withheld(scene: &str) -> Option<Withheld> {
    AUDITED_WITHHELD
        .iter()
        .find(|row| row.0.eq_ignore_ascii_case(scene))
        .map(|row| row.1)
}

/// **The reason a contract's won mission offers no salvage**, for the
/// debrief: the career mode, an authored contract, the gate refuses
/// ([`contract_allowed`]) and the scene has an audited reason. `None`
/// wherever salvage is offered, in the other mode, which offers none at
/// all, and for a generated contract. The caller asks only for a won
/// mission; a lost one offers no salvage and says no reason.
#[must_use]
pub fn contract_withheld(contract: &Contract, mode: Mode) -> Option<Withheld> {
    if mode != Mode::MercenaryCommander
        || contract.generated.is_some()
        || contract_allowed(contract, mode)
    {
        return None;
    }
    withheld(&contract.scenario)
}

/// The Kodiak award for a contract, by its scene, in the career mode only:
/// the button that opens the pile is never offered in the other.
#[must_use]
pub fn contract_awards_kodiak(contract: &Contract, mode: Mode) -> bool {
    mode == Mode::MercenaryCommander && awards_kodiak(&contract.scenario)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_as_compiled() {
        assert!(allowed("bet1cam1") && !allowed("bet2cam1") && allowed("BET5CAM1"));
        assert!(allowed("gra1cam1") && !allowed("gra4cam1"));
        assert!(allowed("iva1cam1") && !allowed("iva2cam1"));
        assert!(!allowed("lut3cam1") && allowed("lut6cam1"));
        assert!(!allowed("mcc1cam1") && allowed("mcc3cam1") && !allowed("mcc5cam1"));
        assert!(!allowed("tra1cam1") && allowed("tra4cam1"));
        assert!(allowed("spa9cam1") && allowed("sol1cam1") && allowed("out3cam1"));
        assert!(!allowed("ran1cam1") && !allowed("buz1cam1") && !allowed("wou2cam1"));
        assert!(!allowed("CAMP") && !allowed("novice9") && !allowed("xyz"));
    }

    /// The table read with scene names, as the debrief reads it: the
    /// Mercenary contracts' prefixes are scenes' (`big1scn1`), and a
    /// second run's definition (`betvcam1`) flies a numbered scene.
    #[test]
    fn the_table_reads_scene_names() {
        assert!(allowed("bet1scn1") && !allowed("bet2scn1") && allowed("bet5scn1"));
        assert!(allowed("big1scn1") && allowed("dow2scn1") && allowed("myb1scn1"));
        assert!(!allowed("sig1scn1") && !allowed("ran3scn1") && !allowed("mcc1scn1"));
        assert!(awards_kodiak("out3scn1") && !awards_kodiak("out2scn1"));
    }

    #[test]
    fn the_kodiak_is_out_three_alone() {
        assert!(
            awards_kodiak("out3cam1") && !awards_kodiak("out2cam1") && !awards_kodiak("sol3cam1")
        );
    }
}
