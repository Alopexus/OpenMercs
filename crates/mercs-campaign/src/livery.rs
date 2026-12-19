//! A Mech's livery (ADR 0043): the camouflage scheme, the unit number and the
//! windscreen's coating the player chose for it in the MechLab, for when it
//! is drawn remade.
//!
//! Only choices are kept. A Mech with none wears [`COMPANY_SCHEME`], the
//! company's own, and its roster number ([`roster_number`]): the default is
//! derived, never stored, so a career with no choices saves exactly as it did
//! before liveries existed. A scheme is kept by name, and a name the build
//! does not know is kept and drawn as the default, so a save outlives a
//! renamed scheme without losing the choice.
use crate::career::{Career, Identity};

/// The most bytes a scheme's name may take.
pub const NAME_MAX: usize = 32;

/// What an owned Mech wears until the player chooses otherwise: the company's
/// scheme (the owner's, 2026-09-26; the Roughriders are the player's unit).
pub const COMPANY_SCHEME: &str = "roughriders";

/// The highest unit number two digits can show.
pub const NUMBER_MAX: u8 = 99;

/// **The camouflage schemes the game offers**, by name, in the order the
/// client's authored file lists them (`assets/remake/schemes.json`). What a
/// design may wear ([`Livery::offered`]), so a server can refuse a name the
/// game has no paint for; the client's test holds this list to the file.
pub const SCHEMES: [&str; 11] = [
    "woodland",
    "desert",
    "winter",
    "roughriders",
    "tiger desert",
    "night",
    "crimson",
    "industrial",
    "urban",
    "naval",
    "savanna",
];

/// **The windscreen coatings the game offers**, by name, in the order of
/// the client's authored file (`assets/remake/visors.json`), as
/// [`SCHEMES`] is kept.
pub const VISORS: [&str; 9] = [
    "clear", "gold", "amber", "emerald", "cobalt", "rose", "violet", "smoke", "dark",
];

/// One Mech's choices. `None` is "the default" for each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Livery {
    pub scheme: Option<String>,
    pub number: Option<u8>,
    /// The windscreen's coating, by name. Its default, and the coatings
    /// themselves, are the client's authored data, as the schemes are.
    pub visor: Option<String>,
}

/// A scheme's or a coating's name: 1 to [`NAME_MAX`] bytes of lowercase
/// letters, digits, spaces and hyphens.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ' || b == b'-')
}

impl Livery {
    /// Nothing chosen: nothing to keep.
    pub fn is_default(&self) -> bool {
        self.scheme.is_none() && self.number.is_none() && self.visor.is_none()
    }

    /// A scheme's and a coating's name are plain names, as the schemes and
    /// the coatings are named; a number is at most [`NUMBER_MAX`].
    pub fn valid(&self) -> bool {
        self.scheme.as_deref().is_none_or(plain_name)
            && self.visor.as_deref().is_none_or(plain_name)
            && self.number.is_none_or(|n| n <= NUMBER_MAX)
    }

    /// **Every choice is one the game offers**: a scheme among [`SCHEMES`],
    /// a coating among [`VISORS`], a number of two digits. What a design's
    /// livery is held to (a career keeps an unknown name, [`Self::valid`]).
    pub fn offered(&self) -> bool {
        self.valid()
            && self.scheme.as_deref().is_none_or(|s| SCHEMES.contains(&s))
            && self.visor.as_deref().is_none_or(|v| VISORS.contains(&v))
    }
}

/// **A Mech's default unit number**: its place among the career's owned
/// Mechs, from 1, held at [`NUMBER_MAX`]. `None` for a Mech the career does
/// not own.
pub fn roster_number(career: &Career, identity: Identity) -> Option<u8> {
    career
        .hangar
        .iter()
        .filter_map(|mech| mech.identity)
        .position(|owned| owned == identity)
        .map(|at| u8::try_from(at + 1).unwrap_or(NUMBER_MAX).min(NUMBER_MAX))
}

/// What a Mech wears, the default filled in: its scheme's name and its
/// number, or `None` for a Mech the career does not own.
pub fn worn(career: &Career, identity: Identity) -> Option<(String, u8)> {
    let default = roster_number(career, identity)?;
    let livery = career.liveries.get(&identity);
    Some((
        livery
            .and_then(|l| l.scheme.clone())
            .unwrap_or_else(|| COMPANY_SCHEME.to_owned()),
        livery.and_then(|l| l.number).unwrap_or(default),
    ))
}

/// The windscreen's coating a Mech's owner chose, or `None` for the default
/// (the client's) and for a Mech the career does not own.
pub fn visor(career: &Career, identity: Identity) -> Option<String> {
    roster_number(career, identity)?;
    career.liveries.get(&identity)?.visor.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_livery_is_valid_only_as_the_schemes_are_named() {
        assert!(Livery::default().valid());
        for name in ["roughriders", "tiger desert", "original-3"] {
            assert!(
                Livery {
                    scheme: Some(name.into()),
                    number: Some(7),
                    visor: Some(name.into()),
                }
                .valid(),
                "{name}"
            );
        }
        for name in ["", "Roughriders", "a/b", &"x".repeat(NAME_MAX + 1)] {
            assert!(
                !Livery {
                    scheme: Some(name.into()),
                    ..Livery::default()
                }
                .valid(),
                "{name}"
            );
            assert!(
                !Livery {
                    visor: Some(name.into()),
                    ..Livery::default()
                }
                .valid(),
                "{name}"
            );
        }
        assert!(
            !Livery {
                number: Some(100),
                ..Livery::default()
            }
            .valid()
        );
    }
}
