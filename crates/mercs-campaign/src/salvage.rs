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
/// 0294, the owner's decision of 2026-12-19): a contract whose own
/// evaluation promises salvage ([`promised_by_its_evaluation`]) offers it
/// where the table refuses its scene. The table itself is the original's.
#[must_use]
pub fn contract_allowed(contract: &Contract, mode: Mode) -> bool {
    mode == Mode::MercenaryCommander
        && (allowed(&contract.scenario) || promised_by_its_evaluation(contract))
}

/// **ADR 0294: the contract's own evaluation promises salvage.** Its
/// *ComStar contract evaluation* declares `Salvage Rights:` and the
/// declaration is the audited one ([`crate::terms::promises_salvage`]).
/// The evaluation sits on a contract's first definition, so its later
/// missions keep the table's answer. A generated contract's evaluation is
/// the generator's, and its gate stays the table's.
#[must_use]
pub fn promised_by_its_evaluation(contract: &Contract) -> bool {
    contract.generated.is_none()
        && crate::terms::promises_salvage(
            &contract.definition,
            crate::terms::declared(&contract.body_text)
                .salvage_rights
                .as_deref(),
        )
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
