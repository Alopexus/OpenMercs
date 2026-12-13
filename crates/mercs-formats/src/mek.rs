use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const HEADER_LEN: usize = 24;
pub const PIECE_COUNT: usize = 8;
pub const PIECE_LEN: usize = 40;
pub const FIXED_LEN: usize = HEADER_LEN + PIECE_COUNT * PIECE_LEN;
pub const VARIABLE_RECORD_LEN: usize = 8;
pub const TRAILER_LEN: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CriticalSlotCode {
    Empty,
    Weapon {
        equipment_code: u16,
        weapon_class: u16,
        instance: u16,
    },
    InstalledEquipment {
        equipment_code: u16,
        family_code: u16,
        instance: u16,
        family: Option<InstalledEquipmentFamily>,
    },
    Ammunition {
        ammunition_code: u16,
        weapon_code: u16,
        weapon_class: u16,
        instance: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstalledEquipmentFamily {
    Masc,
    TargetingComputer,
    Ecm,
    ArtemisIv,
    ActiveProbe,
    Tag,
    Shoulder,
    UpperArmActuator,
    LowerArmActuator,
    HandActuator,
    Hip,
    UpperLegActuator,
    LowerLegActuator,
    FootActuator,
    Sensors,
    Cockpit,
    Gyro,
    Engine,
    LifeSupport,
    HeatSink,
    JumpJet,
    EndoSteel,
    FerroFibrousArmor,
    Case,
}

impl InstalledEquipmentFamily {
    pub fn from_family_code(code: u16) -> Option<Self> {
        Some(match code {
            7000 => Self::Masc,
            7050 => Self::TargetingComputer,
            7100 => Self::Ecm,
            7150 => Self::ArtemisIv,
            7200 => Self::ActiveProbe,
            7250 => Self::Tag,
            7300 => Self::Shoulder,
            7350 => Self::UpperArmActuator,
            7400 => Self::LowerArmActuator,
            7450 => Self::HandActuator,
            7500 => Self::Hip,
            7550 => Self::UpperLegActuator,
            7600 => Self::LowerLegActuator,
            7650 => Self::FootActuator,
            7700 => Self::Sensors,
            7750 => Self::Cockpit,
            7800 => Self::Gyro,
            7850 => Self::Engine,
            7900 => Self::LifeSupport,
            8000 => Self::HeatSink,
            8500 => Self::JumpJet,
            9000 => Self::EndoSteel,
            9500 => Self::FerroFibrousArmor,
            9550 => Self::Case,
            _ => return None,
        })
    }

    pub fn family_code(self) -> u16 {
        match self {
            Self::Masc => 7000,
            Self::TargetingComputer => 7050,
            Self::Ecm => 7100,
            Self::ArtemisIv => 7150,
            Self::ActiveProbe => 7200,
            Self::Tag => 7250,
            Self::Shoulder => 7300,
            Self::UpperArmActuator => 7350,
            Self::LowerArmActuator => 7400,
            Self::HandActuator => 7450,
            Self::Hip => 7500,
            Self::UpperLegActuator => 7550,
            Self::LowerLegActuator => 7600,
            Self::FootActuator => 7650,
            Self::Sensors => 7700,
            Self::Cockpit => 7750,
            Self::Gyro => 7800,
            Self::Engine => 7850,
            Self::LifeSupport => 7900,
            Self::HeatSink => 8000,
            Self::JumpJet => 8500,
            Self::EndoSteel => 9000,
            Self::FerroFibrousArmor => 9500,
            Self::Case => 9550,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Masc => "masc",
            Self::TargetingComputer => "targeting_computer",
            Self::Ecm => "ecm",
            Self::ArtemisIv => "artemis_iv",
            Self::ActiveProbe => "active_probe",
            Self::Tag => "tag",
            Self::Shoulder => "shoulder",
            Self::UpperArmActuator => "upper_arm_actuator",
            Self::LowerArmActuator => "lower_arm_actuator",
            Self::HandActuator => "hand_actuator",
            Self::Hip => "hip",
            Self::UpperLegActuator => "upper_leg_actuator",
            Self::LowerLegActuator => "lower_leg_actuator",
            Self::FootActuator => "foot_actuator",
            Self::Sensors => "sensors",
            Self::Cockpit => "cockpit",
            Self::Gyro => "gyro",
            Self::Engine => "engine",
            Self::LifeSupport => "life_support",
            Self::HeatSink => "heat_sink",
            Self::JumpJet => "jump_jet",
            Self::EndoSteel => "endo_steel",
            Self::FerroFibrousArmor => "ferro_fibrous_armor",
            Self::Case => "case",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MekConfig {
    pub tonnage: i32,
    pub movement: i32,
    pub jump: i32,
    pub base_cooling: i32,
    pub weapon_count: u32,
    pub ammunition_count: u32,
    pub pieces: Vec<MekPiece>,
    pub weapons: Vec<MekWeapon>,
    pub ammunition: Vec<MekAmmunition>,
    pub display_name: String,
    pub trailer_unknown: [i32; 5],
    pub trailing_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MekPiece {
    pub armor: i32,
    pub rear_armor: i32,
    pub internal: i32,
    pub critical_slots: [u16; 12],
    pub critical_slot_count: i16,
    pub location_metadata: u16,
}

impl MekPiece {
    pub fn active_critical_slots(&self) -> &[u16] {
        let count = usize::try_from(self.critical_slot_count)
            .unwrap_or_default()
            .min(self.critical_slots.len());
        &self.critical_slots[..count]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MekWeapon {
    pub equipment_code: u32,
    pub weapon_class: u32,
    pub instance: u32,
    pub mount_metadata: u32,
}

impl MekWeapon {
    pub fn constructor_selector(&self) -> u32 {
        match (self.mount_metadata & 0x0f00) >> 8 {
            value @ 0..=4 => value,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MekAmmunition {
    pub ammunition_code: u32,
    pub weapon_code: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MekError {
    Truncated,
    NegativeCount,
    CountTooLarge,
    InvalidCriticalSlotCount,
    InvalidDisplayName,
}

impl Display for MekError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(formatter, "truncated MEK configuration"),
            Self::NegativeCount => write!(formatter, "negative MEK variable-record count"),
            Self::CountTooLarge => {
                write!(formatter, "MEK variable-record count is implausibly large")
            }
            Self::InvalidCriticalSlotCount => write!(formatter, "invalid MEK critical-slot count"),
            Self::InvalidDisplayName => write!(formatter, "invalid MEK display-name field"),
        }
    }
}

impl Error for MekError {}

pub fn parse(bytes: &[u8]) -> Result<MekConfig, MekError> {
    if bytes.len() < FIXED_LEN + TRAILER_LEN {
        return Err(MekError::Truncated);
    }
    let raw_weapon_count = i32_at(bytes, 16);
    let raw_ammunition_count = i32_at(bytes, 20);
    if raw_weapon_count < 0 || raw_ammunition_count < 0 {
        return Err(MekError::NegativeCount);
    }
    let weapon_count = usize::try_from(raw_weapon_count).map_err(|_| MekError::CountTooLarge)?;
    let ammunition_count =
        usize::try_from(raw_ammunition_count).map_err(|_| MekError::CountTooLarge)?;
    if weapon_count > 1024 || ammunition_count > 1024 {
        return Err(MekError::CountTooLarge);
    }
    let variable_count = weapon_count
        .checked_add(ammunition_count)
        .ok_or(MekError::CountTooLarge)?;
    let trailer_offset = FIXED_LEN
        .checked_add(variable_count * VARIABLE_RECORD_LEN)
        .ok_or(MekError::CountTooLarge)?;
    let end = trailer_offset
        .checked_add(TRAILER_LEN)
        .ok_or(MekError::CountTooLarge)?;
    if end > bytes.len() {
        return Err(MekError::Truncated);
    }

    let mut pieces = Vec::with_capacity(PIECE_COUNT);
    for index in 0..PIECE_COUNT {
        let offset = HEADER_LEN + index * PIECE_LEN;
        let mut critical_slots = [0_u16; 12];
        for (slot, value) in critical_slots.iter_mut().enumerate() {
            *value = u16_at(bytes, offset + 12 + slot * 2);
        }
        let critical_slot_count = i16_at(bytes, offset + 36);
        if !(0..=12).contains(&critical_slot_count) {
            return Err(MekError::InvalidCriticalSlotCount);
        }
        pieces.push(MekPiece {
            armor: i32_at(bytes, offset),
            rear_armor: i32_at(bytes, offset + 4),
            internal: i32_at(bytes, offset + 8),
            critical_slots,
            critical_slot_count,
            location_metadata: u16_at(bytes, offset + 38),
        });
    }

    let mut weapons = Vec::with_capacity(weapon_count);
    let weapon_offset = FIXED_LEN;
    for index in 0..weapon_count {
        let offset = weapon_offset + index * VARIABLE_RECORD_LEN;
        let equipment_code = u32_at(bytes, offset);
        weapons.push(MekWeapon {
            equipment_code,
            weapon_class: equipment_code / 100,
            instance: equipment_code % 100,
            mount_metadata: u32_at(bytes, offset + 4),
        });
    }

    let mut ammunition = Vec::with_capacity(ammunition_count);
    let ammunition_offset = weapon_offset + weapon_count * VARIABLE_RECORD_LEN;
    for index in 0..ammunition_count {
        let offset = ammunition_offset + index * VARIABLE_RECORD_LEN;
        ammunition.push(MekAmmunition {
            ammunition_code: u32_at(bytes, offset),
            weapon_code: u32_at(bytes, offset + 4),
        });
    }

    let raw_name = &bytes[trailer_offset..trailer_offset + 30];
    let name_end = raw_name.iter().position(|byte| *byte == 0).unwrap_or(30);
    if !raw_name[..name_end]
        .iter()
        .all(|byte| byte.is_ascii_graphic() || byte.is_ascii_whitespace())
    {
        return Err(MekError::InvalidDisplayName);
    }
    let mut trailer_unknown = [0_i32; 5];
    for (index, value) in trailer_unknown.iter_mut().enumerate() {
        *value = i32_at(bytes, trailer_offset + 30 + index * 4);
    }

    Ok(MekConfig {
        tonnage: i32_at(bytes, 0),
        movement: i32_at(bytes, 4),
        jump: i32_at(bytes, 8),
        base_cooling: i32_at(bytes, 12),
        weapon_count: raw_weapon_count as u32,
        ammunition_count: raw_ammunition_count as u32,
        pieces,
        weapons,
        ammunition,
        display_name: String::from_utf8_lossy(&raw_name[..name_end])
            .trim_end()
            .to_owned(),
        trailer_unknown,
        trailing_bytes: bytes.len() - end,
    })
}

pub fn decode_critical_slot(code: u16) -> CriticalSlotCode {
    match code {
        0 | u16::MAX => CriticalSlotCode::Empty,
        1..=6999 => CriticalSlotCode::Weapon {
            equipment_code: code,
            weapon_class: code / 100,
            instance: code % 100,
        },
        7000..=9999 => {
            let family_code = (code / 50) * 50;
            CriticalSlotCode::InstalledEquipment {
                equipment_code: code,
                family_code,
                instance: code % 50,
                family: InstalledEquipmentFamily::from_family_code(family_code),
            }
        }
        _ => {
            let weapon_code = code - 10000;
            CriticalSlotCode::Ammunition {
                ammunition_code: code,
                weapon_code,
                weapon_class: weapon_code / 100,
                instance: weapon_code % 100,
            }
        }
    }
}

fn i16_at(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("validated field"),
    )
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("validated field"),
    )
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated field"),
    )
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated field"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; FIXED_LEN + 2 * VARIABLE_RECORD_LEN + TRAILER_LEN + 8];
        bytes[0..4].copy_from_slice(&75_i32.to_le_bytes());
        bytes[4..8].copy_from_slice(&4_i32.to_le_bytes());
        bytes[8..12].copy_from_slice(&2_i32.to_le_bytes());
        bytes[12..16].copy_from_slice(&20_i32.to_le_bytes());
        bytes[16..20].copy_from_slice(&1_i32.to_le_bytes());
        bytes[20..24].copy_from_slice(&1_i32.to_le_bytes());
        bytes[24..28].copy_from_slice(&40_i32.to_le_bytes());
        bytes[28..32].copy_from_slice(&10_i32.to_le_bytes());
        bytes[32..36].copy_from_slice(&25_i32.to_le_bytes());
        bytes[36..38].copy_from_slice(&7_u16.to_le_bytes());
        bytes[60..62].copy_from_slice(&12_i16.to_le_bytes());
        bytes[62..64].copy_from_slice(&3_u16.to_le_bytes());
        bytes[FIXED_LEN..FIXED_LEN + 4].copy_from_slice(&3501_u32.to_le_bytes());
        bytes[FIXED_LEN + 4..FIXED_LEN + 8].copy_from_slice(&u32::MAX.to_le_bytes());
        bytes[FIXED_LEN + 8..FIXED_LEN + 12].copy_from_slice(&13501_u32.to_le_bytes());
        bytes[FIXED_LEN + 12..FIXED_LEN + 16].copy_from_slice(&3501_u32.to_le_bytes());
        let trailer = FIXED_LEN + 16;
        bytes[trailer..trailer + 12].copy_from_slice(b"TEST CHASSIS");
        bytes
    }

    #[test]
    fn parses_fixed_and_variable_configuration_records() {
        let config = parse(&fixture()).unwrap();
        assert_eq!(config.tonnage, 75);
        assert_eq!(config.pieces[0].armor, 40);
        assert_eq!(config.pieces[0].critical_slots[0], 7);
        assert_eq!(config.pieces[0].critical_slot_count, 12);
        assert_eq!(config.pieces[0].location_metadata, 3);
        assert_eq!(config.weapons[0].weapon_class, 35);
        assert_eq!(config.weapons[0].instance, 1);
        assert_eq!(config.weapons[0].constructor_selector(), 0);
        assert_eq!(config.ammunition[0].weapon_code, 3501);
        assert_eq!(config.display_name, "TEST CHASSIS");
        assert_eq!(config.trailing_bytes, 8);
    }

    #[test]
    fn decodes_critical_slot_code_classes() {
        assert_eq!(decode_critical_slot(0), CriticalSlotCode::Empty);
        assert_eq!(decode_critical_slot(u16::MAX), CriticalSlotCode::Empty);
        assert_eq!(
            decode_critical_slot(3501),
            CriticalSlotCode::Weapon {
                equipment_code: 3501,
                weapon_class: 35,
                instance: 1,
            }
        );
        assert_eq!(
            decode_critical_slot(8503),
            CriticalSlotCode::InstalledEquipment {
                equipment_code: 8503,
                family_code: 8500,
                instance: 3,
                family: Some(InstalledEquipmentFamily::JumpJet),
            }
        );
        assert_eq!(
            decode_critical_slot(14801),
            CriticalSlotCode::Ammunition {
                ammunition_code: 14801,
                weapon_code: 4801,
                weapon_class: 48,
                instance: 1,
            }
        );
    }

    #[test]
    fn maps_every_recovered_installed_equipment_family() {
        let families = [
            InstalledEquipmentFamily::Masc,
            InstalledEquipmentFamily::TargetingComputer,
            InstalledEquipmentFamily::Ecm,
            InstalledEquipmentFamily::ArtemisIv,
            InstalledEquipmentFamily::ActiveProbe,
            InstalledEquipmentFamily::Tag,
            InstalledEquipmentFamily::Shoulder,
            InstalledEquipmentFamily::UpperArmActuator,
            InstalledEquipmentFamily::LowerArmActuator,
            InstalledEquipmentFamily::HandActuator,
            InstalledEquipmentFamily::Hip,
            InstalledEquipmentFamily::UpperLegActuator,
            InstalledEquipmentFamily::LowerLegActuator,
            InstalledEquipmentFamily::FootActuator,
            InstalledEquipmentFamily::Sensors,
            InstalledEquipmentFamily::Cockpit,
            InstalledEquipmentFamily::Gyro,
            InstalledEquipmentFamily::Engine,
            InstalledEquipmentFamily::LifeSupport,
            InstalledEquipmentFamily::HeatSink,
            InstalledEquipmentFamily::JumpJet,
            InstalledEquipmentFamily::EndoSteel,
            InstalledEquipmentFamily::FerroFibrousArmor,
            InstalledEquipmentFamily::Case,
        ];
        for family in families {
            assert_eq!(
                InstalledEquipmentFamily::from_family_code(family.family_code()),
                Some(family)
            );
            assert!(!family.label().is_empty());
        }
        assert_eq!(InstalledEquipmentFamily::from_family_code(7950), None);
    }

    #[test]
    fn clamps_constructor_selector_like_the_legacy_loader() {
        let weapon = MekWeapon {
            equipment_code: 3501,
            weapon_class: 35,
            instance: 1,
            mount_metadata: 0x0400,
        };
        assert_eq!(weapon.constructor_selector(), 4);
        assert_eq!(
            MekWeapon {
                mount_metadata: u32::MAX,
                ..weapon
            }
            .constructor_selector(),
            0
        );
    }

    #[test]
    fn rejects_counts_that_exceed_the_resource() {
        let mut bytes = fixture();
        bytes[16..20].copy_from_slice(&100_i32.to_le_bytes());
        assert_eq!(parse(&bytes), Err(MekError::Truncated));
    }

    #[test]
    fn rejects_a_critical_slot_count_beyond_the_stored_array() {
        let mut bytes = fixture();
        bytes[60..62].copy_from_slice(&13_i16.to_le_bytes());
        assert_eq!(parse(&bytes), Err(MekError::InvalidCriticalSlotCount));
    }
}
