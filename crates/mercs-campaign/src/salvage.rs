//! Salvage gate, fixed yield judgement and copy-based recovery transactions.
//! [The salvage specification](../../../docs/behavior/campaign-salvage.md)
//! reads the table compiled into the debrief constructor at `0x1001EDE1`,
//! keyed by the definition's three-letter prefix and the digit after it.
//! The screen behind the button, the file and the yield rule are milestone
//! 4's, beside the hangar whose capacity it enforces.

mod recovery;
pub use recovery::*;

/// Whether the debrief for this definition may offer the salvage button.
///
/// The table as compiled, case-insensitively on the prefix; a prefix the
/// table does not name is not allowed, which is the routine's default. The
/// digit is the fourth character, `0` when it is not a digit, which is how
/// `atoi` reads it.
#[must_use]
pub fn allowed(definition: &str) -> bool {
    let lower = definition.to_ascii_lowercase();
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

/// The contract that adds a Kodiak to the pile outright, `out` mission 3;
/// the loader's award and the gate's override for it.
#[must_use]
pub fn awards_kodiak(definition: &str) -> bool {
    let lower = definition.to_ascii_lowercase();
    lower.starts_with("out") && lower.chars().nth(3) == Some('3')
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

    #[test]
    fn the_kodiak_is_out_three_alone() {
        assert!(
            awards_kodiak("out3cam1") && !awards_kodiak("out2cam1") && !awards_kodiak("sol3cam1")
        );
    }
}
