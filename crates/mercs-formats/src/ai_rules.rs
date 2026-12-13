use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const RULE_LEN: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiRuleTable {
    pub state_count: u16,
    pub states: Vec<AiRuleState>,
    /// Bytes retained by the PRJ resource after the declared table.
    pub trailing_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiRuleState {
    pub state: i16,
    pub rules: Vec<AiTransitionRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AiTransitionRule {
    pub condition_opcode: u16,
    pub selector_a: u16,
    pub selector_b: i16,
    pub gate_opcode: u8,
    pub destination_state: i16,
    pub destination_selector: u16,
    /// Observed as zero in all declared Titanium AIT rules.
    pub unknown_0b: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiRuleError {
    TruncatedHeader,
    TruncatedStateDirectory,
    RuleCountOverflow,
    TruncatedRules { required: usize, actual: usize },
}

impl Display for AiRuleError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => write!(formatter, "AIT table header is truncated"),
            Self::TruncatedStateDirectory => write!(formatter, "AIT state directory is truncated"),
            Self::RuleCountOverflow => write!(formatter, "AIT rule count overflows the host size"),
            Self::TruncatedRules { required, actual } => write!(
                formatter,
                "AIT rules require {required} bytes, found {actual}"
            ),
        }
    }
}

impl Error for AiRuleError {}

/// Parses one packed transition table from an `AIT` PRJ resource.
///
/// Some original resources retain bytes beyond their declared state/rule
/// table. They are reported as trailing storage and are not interpreted.
pub fn parse(bytes: &[u8]) -> Result<AiRuleTable, AiRuleError> {
    if bytes.len() < 2 {
        return Err(AiRuleError::TruncatedHeader);
    }
    let state_count = u16_at(bytes, 0);
    let directory_len = usize::from(state_count)
        .checked_mul(4)
        .and_then(|size| size.checked_add(2))
        .ok_or(AiRuleError::RuleCountOverflow)?;
    if bytes.len() < directory_len {
        return Err(AiRuleError::TruncatedStateDirectory);
    }

    let mut descriptors = Vec::with_capacity(usize::from(state_count));
    let mut total_rules = 0_usize;
    for index in 0..usize::from(state_count) {
        let offset = 2 + index * 4;
        let state = i16_at(bytes, offset);
        let rule_count = usize::from(u16_at(bytes, offset + 2));
        total_rules = total_rules
            .checked_add(rule_count)
            .ok_or(AiRuleError::RuleCountOverflow)?;
        descriptors.push((state, rule_count));
    }

    let table_len = total_rules
        .checked_mul(RULE_LEN)
        .and_then(|size| size.checked_add(directory_len))
        .ok_or(AiRuleError::RuleCountOverflow)?;
    if bytes.len() < table_len {
        return Err(AiRuleError::TruncatedRules {
            required: table_len,
            actual: bytes.len(),
        });
    }

    let mut rule_offset = directory_len;
    let mut states = Vec::with_capacity(descriptors.len());
    for (state, rule_count) in descriptors {
        let mut rules = Vec::with_capacity(rule_count);
        for _ in 0..rule_count {
            rules.push(AiTransitionRule {
                condition_opcode: u16_at(bytes, rule_offset),
                selector_a: u16_at(bytes, rule_offset + 2),
                selector_b: i16_at(bytes, rule_offset + 4),
                gate_opcode: bytes[rule_offset + 6],
                destination_state: i16_at(bytes, rule_offset + 7),
                destination_selector: u16_at(bytes, rule_offset + 9),
                unknown_0b: bytes[rule_offset + 11],
            });
            rule_offset += RULE_LEN;
        }
        states.push(AiRuleState { state, rules });
    }

    Ok(AiRuleTable {
        state_count,
        states,
        trailing_bytes: bytes.len() - table_len,
    })
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn i16_at(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_grouped_rules_and_unaligned_destination_fields() {
        let bytes = [
            2, 0, // state count
            3, 0, 1, 0, // state 3, one rule
            8, 0, 1, 0, // state 8, one rule
            2, 0, 0x40, 0, 0xe8, 3, 0, 5, 0, 0x25, 0, 0, 7, 0, 1, 0x42, 0xfe, 0xff, 4, 0xff, 0xff,
            1, 0x22, 0, 0xaa, 0xbb, // retained resource storage
        ];

        let table = parse(&bytes).unwrap();
        assert_eq!(table.state_count, 2);
        assert_eq!(table.trailing_bytes, 2);
        assert_eq!(table.states[0].state, 3);
        assert_eq!(table.states[0].rules[0].selector_b, 1000);
        assert_eq!(table.states[0].rules[0].destination_state, 5);
        assert_eq!(table.states[0].rules[0].destination_selector, 0x25);
        assert_eq!(table.states[1].rules[0].selector_b, -2);
        assert_eq!(table.states[1].rules[0].destination_state, -1);
    }

    #[test]
    fn accepts_the_observed_negative_state_sentinel() {
        let bytes = [
            1, 0, 0xff, 0xff, 1, 0, 5, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 0,
        ];
        let table = parse(&bytes).unwrap();
        assert_eq!(table.states[0].state, -1);
        assert_eq!(table.states[0].rules[0].condition_opcode, 5);
    }

    #[test]
    fn rejects_truncated_directories_and_rules() {
        assert_eq!(parse(&[]), Err(AiRuleError::TruncatedHeader));
        assert_eq!(
            parse(&[1, 0, 3, 0]),
            Err(AiRuleError::TruncatedStateDirectory)
        );
        assert_eq!(
            parse(&[1, 0, 3, 0, 1, 0]),
            Err(AiRuleError::TruncatedRules {
                required: 18,
                actual: 6
            })
        );
    }
}
