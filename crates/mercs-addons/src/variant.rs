//! A package owns one variant. The package ID namespaces it, while the
//! eight-character alias fits the existing launch, save and STAR records.
use super::{Resolved, Result, check, label};
use mercs_formats::mek::MekConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    schema: u16,
    base: String,
    code: String,
    title: String,
    rear_shift: [i8; 3],
}

impl Variant {
    pub(crate) fn validate(&self) -> Result<()> {
        check(
            self.schema == 1 && matches!(self.base.as_str(), "tbr00std" | "atl00std"),
            "variant requires schema 1 and base tbr00std or atl00std",
        )?;
        check(
            self.code.len() == 4
                && self
                    .code
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "code requires four lowercase ASCII letters or digits",
        )?;
        check(
            label(&self.title) && self.title.len() <= 24 && self.title.is_ascii(),
            "title requires 1..24 printable ASCII characters",
        )?;
        check(
            self.rear_shift != [0; 3] && self.rear_shift.iter().all(|v| (-3..=3).contains(v)),
            "rear_shift needs at least one change, each in -3..3",
        )
    }

    pub(crate) fn alias(&self) -> String {
        format!("{}z{}", &self.base[..3], self.code)
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Shift existing points on the three torso sections only. Each
    /// section total and thus the lab allowance and mass stay invariant.
    /// Equipment, criticals, movement and all other sections are inherited.
    pub fn apply(&self, mut config: MekConfig) -> Option<MekConfig> {
        let tonnage = match self.base.as_str() {
            "tbr00std" => 75,
            "atl00std" => 100,
            _ => return None,
        };
        if config.tonnage != tonnage || config.pieces.len() != 8 || config.weapons.is_empty() {
            return None;
        }
        for (piece, delta) in config.pieces[1..=3].iter_mut().zip(self.rear_shift) {
            if piece.armor < 0 || piece.rear_armor < 0 {
                return None;
            }
            piece.armor = piece.armor.checked_sub(i32::from(delta))?;
            piece.rear_armor = piece.rear_armor.checked_add(i32::from(delta))?;
            if piece.armor < 1 || piece.rear_armor < 0 {
                return None;
            }
        }
        config.display_name.clone_from(&self.title);
        Some(config)
    }
}

impl Resolved {
    pub fn variants(&self) -> impl Iterator<Item = (&str, &Variant)> {
        self.variants.iter().map(|(alias, v)| (alias.as_str(), v))
    }

    pub fn variant(&self, alias: &str) -> Option<&Variant> {
        if self.variants.is_empty() || alias.len() != 8 {
            return None;
        }
        self.variants.get(&alias.to_ascii_lowercase())
    }
}
