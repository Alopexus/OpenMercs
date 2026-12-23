//! Readable names and owner-selected colours; catalog and gameplay are unchanged.
use mercs_formats::mek::{CriticalSlotCode, MekConfig, decode_critical_slot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabCategory {
    Energy,
    Ballistic,
    Missile,
    Equipment,
}

pub(super) fn weapon_category(index: usize) -> LabCategory {
    match index {
        0..=9 | 28 | 30..=42 | 61 | 63..=65 => LabCategory::Missile,
        10..=19 | 29 | 43..=50 | 62 => LabCategory::Ballistic,
        20..=27 | 51..=60 => LabCategory::Energy,
        _ => LabCategory::Equipment,
    }
}

pub(super) fn weapon_label(index: usize) -> String {
    let Some(row) = mercs_campaign::catalog::SHELL_WEAPONS.get(index) else {
        return "Unknown weapon".into();
    };
    let short = &row.name[2..];
    if index == 49 {
        return "Ultra AC/5".into();
    }
    if index < 35 {
        match short {
            "ppc" => return "ER PPC".into(),
            "llas" => return "ER large laser".into(),
            "mlas" => return "ER medium laser".into(),
            "slas" => return "ER small laser".into(),
            _ => {}
        }
    }
    let named = match short {
        "mgun" => "Machine gun",
        "gauss" => "Gauss rifle",
        "flame" => "Flamer",
        "ppc" => "PPC",
        "ippcx" => "ER PPC",
        "llasx" => "ER large laser",
        "llas" => "Large laser",
        "mlas" => "Medium laser",
        "slas" => "Small laser",
        "lplas" => "Large pulse laser",
        "mplas" => "Medium pulse laser",
        "splas" => "Small pulse laser",
        "narc" => "NARC",
        "ams" => "AMS",
        "arrow" => "Arrow IV",
        "nuke" => "Nuclear missile",
        "infern" => "Inferno",
        "torped" => "Torpedo",
        "ssrm2i" => "Streak SRM 2 Inferno",
        "srm2i" => "SRM 2 Inferno",
        "a20x" => "LB-X AC/20",
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    for (prefix, name) in [("ssrm", "Streak SRM"), ("lrm", "LRM"), ("srm", "SRM")] {
        if let Some(size) = short.strip_prefix(prefix) {
            return format!("{name} {size}");
        }
    }
    if let Some(size) = short.strip_prefix("ac") {
        if let Some(size) = size.strip_suffix('x') {
            return format!("LB-X AC/{size}");
        }
        if let Some(size) = size.strip_suffix('u') {
            return format!("Ultra AC/{size}");
        }
        return format!("AC/{size}");
    }
    row.name.into()
}

/// The technology a weapon table row is marked with: `Clan` for base 0,
/// `Inner Sphere` otherwise. The Mechlab's inventory line and the store's
/// details say it alike.
pub(super) fn technology(row: &mercs_campaign::catalog::ShellWeapon) -> &'static str {
    if row.technology_base == 0 {
        "Clan"
    } else {
        "Inner Sphere"
    }
}

/// [`technology`] of the weapon table's row `index`.
pub(super) fn technology_at(index: usize) -> Option<&'static str> {
    mercs_campaign::catalog::SHELL_WEAPONS
        .get(index)
        .map(technology)
}

/// A mass in the weapon table's hundredths of a ton, as the Mechlab's
/// inventory line prints it (`1.00 T`).
pub(super) fn tons(hundredths: i32) -> String {
    format!("{:.2} T", hundredths as f32 / 100.0)
}

pub(super) fn critical_weapon(code: u16, config: &MekConfig) -> Option<usize> {
    match decode_critical_slot(code) {
        CriticalSlotCode::Weapon { weapon_class, .. } => Some(usize::from(weapon_class)),
        CriticalSlotCode::Ammunition { .. } => config
            .ammunition
            .iter()
            .find(|a| a.ammunition_code == u32::from(code))
            .map(|a| (a.weapon_code / 100) as usize),
        _ => None,
    }
}
