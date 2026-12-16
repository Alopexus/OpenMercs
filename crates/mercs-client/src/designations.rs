//! **A Mech's name and designation** as the Enhanced HUD writes them
//! (`CATAPULT | CPLT-C1`; the owner, 2026-09-29), from the designations
//! survey's table (`docs/PLAN_ENHANCED_HUD.md`, *What the designations survey
//! found*; the data in `designations_table.rs`, generated).
//!
//! **Keyed on the chassis and the weapons**: the `MEK` configuration's first
//! three letters (a spawn's configuration, a career Mech's chassis key), and
//! the weapons it carries now, by the simulation's catalog names. A loadout
//! that is one of its chassis's configurations reads that configuration's
//! designation; any other, a refit or a campaign's stripped starting Mech,
//! reads its chassis's primary's with the owner's mark, `CUSTOM` (answer 5).
//! A Clan configuration's designation is its letter (`PRIME`, `A`). Only
//! BattleMechs have one; a vehicle, or a record the survey could not place,
//! has none.
//!
//! **An actor is named by the chassis it is** (W11, [`of_actor`]; the
//! owner's note of 2026-10-18, "Turrets on mcc1scn1 show as 'panther' when
//! targeted."): the archive puts Mech configurations on turrets, vehicles,
//! aircraft and DropShips (iva1's FC Turret flies `pnt00std`, mcc1's Hover
//! Truck `asa00std`), so the chassis comes from the actor's chassis
//! resource through the campaign catalog, and one with no catalog entry is
//! named by its authored label, as both originals' target readout names
//! every actor (the spawn's `+0x36`); a Mech on another chassis's loadout
//! reads its own chassis, `CUSTOM`.
//!
//! **A Clan Mech's name goes by the player's side** (the owner's answer 4):
//! flying a Clan Mech, every Clan Mech reads its Clan name (`TIMBER WOLF`);
//! flying an Inner Sphere Mech, most of the roster, its Inner Sphere
//! reporting name (`MAD CAT`), each with its configuration's letter. Both
//! from its Sarna page's title (the survey's), and the archive's own mission
//! labels use the reporting names (`Wolf Ryoken`, `SJ Masakari`,
//! `Clan Dasher`).
use crate::designations_table::CHASSIS;

/// **`MERCS_DESIGNATIONS_TRACE=1`**: at a mission's start, the player's
/// configuration and side and every placed actor's label and names (an
/// instrument; `main.rs`'s `designations_trace`).
pub(crate) const TRACE_LEVER: &str = "MERCS_DESIGNATIONS_TRACE";

/// Whether [`TRACE_LEVER`] is set.
#[must_use]
pub(crate) fn traced() -> bool {
    std::env::var(TRACE_LEVER).is_ok_and(|v| !v.trim().is_empty() && v.trim() != "0")
}

/// One chassis: its three-letter `MEK` key, its name (a Clan chassis's Clan
/// name), its Inner Sphere reporting name (empty where the Inner Sphere
/// calls it by its Clan name, as the Kodiak), whether it is a Clan design,
/// and its configurations, the primary first.
pub(crate) struct Chassis {
    pub key: &'static str,
    pub name: &'static str,
    pub reporting: &'static str,
    pub clan: bool,
    pub configurations: &'static [Configuration],
}

/// **Whose eyes a Mech is named through**: the side of the Mech the player
/// flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    InnerSphere,
    Clan,
}

/// **The side a configuration's Mech fights for**, by its chassis: Clan
/// where the table says so, the Inner Sphere otherwise (a record it does
/// not know, a vehicle).
#[must_use]
pub(crate) fn side_of(configuration: &str) -> Side {
    match chassis_of(configuration) {
        Some(chassis) if chassis.clan => Side::Clan,
        _ => Side::InnerSphere,
    }
}

/// **A configuration's chassis by its own name** (`tbr00std`, `Timber
/// Wolf`): a Clan chassis's Clan name, as its own pilot calls it; `None`
/// where the table has no such chassis. The MULTIPLAYER page's Mech list
/// (`net_shell`, ADR 0141).
#[must_use]
pub(crate) fn chassis_name(configuration: &str) -> Option<&'static str> {
    // The lobby, host picker and seat refusal share this label. The
    // chassis key still selects the original model and cockpit.
    if let Some(variant) = mercs_addons::active()
        .ok()
        .and_then(|a| a.variant(configuration))
    {
        return Some(variant.title());
    }
    chassis_of(configuration).map(|c| c.name)
}

/// One configuration's designation (empty where the chassis has none) and
/// its weapons, each by its catalog name with its count.
pub(crate) struct Configuration {
    pub designation: &'static str,
    pub weapons: &'static [(&'static str, u8)],
}

/// The owner's mark for a loadout no configuration carries (answer 5).
const CUSTOM: &str = "CUSTOM";

/// **The chassis of a configuration**, by its name's first three letters
/// (`CAT00STD`, `cat`).
fn chassis_of(configuration: &str) -> Option<&'static Chassis> {
    let key = configuration.get(..3)?.to_ascii_lowercase();
    CHASSIS.iter().find(|c| c.key == key)
}

/// The first eight characters of a chassis name, in lower case.
fn head(name: &str) -> String {
    name.trim()
        .chars()
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// **The keys of the chassis an actor is**, by its chassis resource's name
/// (`CATAPULT`, `CENTURIO`, `TURRETB`): every campaign catalog row whose stem
/// matches it on its first eight characters, case aside (the archive's names
/// are eight long and five stems longer: `centurion`, `highlander`, ...),
/// the first the chassis itself. Two rows share a stem: `commando` is the
/// Commando's (`cmd`) and the campaigns' starting Commando's (`ply`).
fn keys_named(resource: &str) -> Vec<&'static str> {
    let wanted = head(resource);
    if wanted.is_empty() {
        return Vec::new();
    }
    mercs_campaign::catalog::CHASSIS
        .iter()
        .filter(|row| head(row.stem) == wanted)
        .map(|row| row.key)
        .collect()
}

/// **The chassis an actor is**: the designations table's entry for the
/// first of [`keys_named`]. `None` for a chassis the catalog has no row for
/// (turrets, vehicles, aircraft, DropShips) or the table no entry.
fn chassis_named(resource: &str) -> Option<&'static Chassis> {
    let key = *keys_named(resource).first()?;
    CHASSIS.iter().find(|c| c.key == key)
}

/// **Whether the Mech a pilot flies is a Clan design** (item 19's gate):
/// by its chassis resource where the campaign catalogue names one, else by
/// its configuration's key. The catalogue's technology base answers for the
/// chassis it lists (`0` Clan, `1` Inner Sphere; an aircraft's `2` is
/// neither), and this table's own flag for a remade chassis the catalogue
/// predates. `None` where nothing knows the chassis.
#[must_use]
pub(crate) fn piloted_clan(resource: &str, configuration: &str) -> Option<bool> {
    let key = keys_named(resource)
        .first()
        .copied()
        .map(str::to_owned)
        .or_else(|| configuration.get(..3).map(str::to_ascii_lowercase))?;
    match mercs_campaign::catalog::chassis_by_key(&key) {
        Some(row) => match row.technology_base {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        },
        None => CHASSIS.iter().find(|c| c.key == key).map(|c| c.clan),
    }
}

/// **What an actor's card names it** (W11; the owner's note of 2026-10-18,
/// "Turrets on mcc1scn1 show as 'panther' when targeted."): the chassis it
/// is, found by its chassis resource ([`chassis_named`]), with the
/// designation its weapons make on that chassis (a configuration of any
/// catalog row of its stem, the starting Commando's `ply00std` among them,
/// is its own); **a Mech on another chassis's loadout** (big1's Pirate Atlas
/// on a Centurion's) reads its own chassis and its primary's designation
/// with the owner's mark, CUSTOM. `None` for a chassis with no catalog
/// entry, a turret, a vehicle, an aircraft or a DropShip, which the card
/// names by its authored label, as both originals' target readout does (the
/// actor's `+0x110`, the spawn's `+0x36`), with no designation.
#[must_use]
pub(crate) fn of_actor(
    chassis: &str,
    configuration: &str,
    weapons: &[&str],
    side: Side,
) -> Option<(String, Option<String>)> {
    let own = chassis_named(chassis)?;
    let keys = keys_named(chassis);
    if chassis_of(configuration).is_some_and(|c| keys.contains(&c.key)) {
        of(configuration, weapons, side)
    } else {
        Some(named(own, weapons, side, true))
    }
}

/// **The card's name and designation for an actor** (`card_of` in
/// `main.rs`): [`of_actor`]'s, else its authored `label` in capitals with
/// no designation.
#[must_use]
pub(crate) fn card_name(
    chassis: &str,
    configuration: &str,
    label: &str,
    weapons: &[&str],
    side: Side,
) -> (String, Option<String>) {
    of_actor(chassis, configuration, weapons, side)
        .unwrap_or_else(|| (label.trim().to_ascii_uppercase(), None))
}

/// **The HUD's and the dash's name for an actor** (the round twenty-four
/// fix; the owner, checklist 22: "when piloting a clan mech, all clan mechs
/// should get their clan designations on the dash and hud"): its authored
/// `label`, which the readout over the target's bracket, the cockpit's
/// target, inspect and lance pages and the tracking line show (the
/// original's readout, the actor's `+0x110`), with a Clan Mech's Inner
/// Sphere reporting name in it (`Wolf Ryoken`, `SJ Masakari`) turned to
/// its Clan name (`Wolf Stormcrow`) when the player flies a Clan Mech, as
/// its card names it ([`of_actor`]). Its chassis is the actor's own
/// (`chassis`, its resource). The archive spells two reporting names its own
/// way, and both are read: without the apostrophe (`GB Man O War`) and
/// cut at the hyphen (`SJ Cauldron`). Any other label (`Unknown Mech`), and
/// every label from an Inner Sphere Mech, as authored.
#[must_use]
pub(crate) fn hud_label(label: &str, chassis: &str, side: Side) -> String {
    let Some(own) =
        chassis_named(chassis).filter(|c| side == Side::Clan && c.clan && !c.reporting.is_empty())
    else {
        return label.to_owned();
    };
    let bare = own.reporting.replace('\'', "");
    let cut = own.reporting.split('-').next().unwrap_or(own.reporting);
    let found = [own.reporting, bare.as_str(), cut]
        .into_iter()
        .find_map(|form| word_in(label, form));
    match found {
        Some((at, len)) => {
            let found = &label[at..at + len];
            let name = if found.chars().any(char::is_lowercase) {
                own.name.to_owned()
            } else {
                own.name.to_ascii_uppercase()
            };
            format!("{}{name}{}", &label[..at], &label[at + len..])
        }
        None => label.to_owned(),
    }
}

/// Where `word` stands in `text` as whole words, case aside: its byte
/// offset and length.
fn word_in(text: &str, word: &str) -> Option<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let wanted = word.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut from = 0;
    while let Some(k) = lower[from..].find(&wanted) {
        let at = from + k;
        let end = at + wanted.len();
        let before = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        let after = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before && after {
            return Some((at, wanted.len()));
        }
        from = at + 1;
    }
    None
}

/// **A Mech's name and designation**, in capitals, as a pilot on `side`
/// names it: from its configuration's name and its weapons' catalog names
/// (every one mounted, a lost one among them: the design is what it was
/// built as). `None` where the configuration is no BattleMech's the table
/// knows; the designation `None` where the chassis has none.
#[must_use]
pub(crate) fn of(
    configuration: &str,
    weapons: &[&str],
    side: Side,
) -> Option<(String, Option<String>)> {
    Some(named(chassis_of(configuration)?, weapons, side, false))
}

/// `chassis`'s name as a pilot on `side` names it, and the designation of
/// the configuration `weapons` are, else (or when the loadout is
/// `foreign`, another chassis's) its primary's with the mark.
fn named(
    chassis: &Chassis,
    weapons: &[&str],
    side: Side,
    foreign: bool,
) -> (String, Option<String>) {
    let name = match side {
        Side::InnerSphere if !chassis.reporting.is_empty() => chassis.reporting,
        _ => chassis.name,
    };
    let mut carried: Vec<(&str, u8)> = Vec::new();
    for weapon in weapons {
        match carried.iter_mut().find(|(name, _)| name == weapon) {
            Some(entry) => entry.1 += 1,
            None => carried.push((weapon, 1)),
        }
    }
    carried.sort_unstable();
    let designation = chassis
        .configurations
        .iter()
        .find(|c| {
            let mut listed = c.weapons.to_vec();
            listed.sort_unstable();
            !foreign && listed == carried
        })
        .map(|c| c.designation.to_owned())
        .or_else(|| {
            let stock = chassis.configurations.first()?.designation;
            Some(if stock.is_empty() {
                CUSTOM.to_owned()
            } else {
                format!("{stock} {CUSTOM}")
            })
        })
        .filter(|d| !d.is_empty())
        .map(|d| d.to_ascii_uppercase());
    (name.to_ascii_uppercase(), designation)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The Catapult reads CPLT-C1, its sold alternate CPLT-C3**, and
    /// refitted, the primary's with the mark.
    #[test]
    fn a_loadout_reads_its_configuration() {
        let c1 = ["LRM15", "LRM15", "MLAS", "MLAS", "MLAS", "MLAS"];
        assert_eq!(
            of("CAT00STD", &c1, Side::InnerSphere),
            Some(("CATAPULT".to_owned(), Some("CPLT-C1".to_owned())))
        );
        let c3 = ["ArrowIV", "MLAS", "MLAS", "MLAS", "MLAS"];
        assert_eq!(
            of("cat01std", &c3, Side::InnerSphere).and_then(|d| d.1),
            Some("CPLT-C3".to_owned())
        );
        let refit = ["LRM15", "MLAS", "MLAS", "MLAS"];
        assert_eq!(
            of("CAT50STD", &refit, Side::InnerSphere).and_then(|d| d.1),
            Some("CPLT-C1 CUSTOM".to_owned())
        );
    }

    /// The primary loadout of the chassis keyed `key`, by catalog names.
    fn primary(key: &str) -> Vec<&'static str> {
        CHASSIS
            .iter()
            .find(|c| c.key == key)
            .expect("the chassis")
            .configurations[0]
            .weapons
            .iter()
            .flat_map(|(w, n)| std::iter::repeat_n(*w, usize::from(*n)))
            .collect()
    }

    /// **The card names the chassis the actor is** (W11; the owner's note
    /// "Turrets on mcc1scn1 show as 'panther' when targeted."): iva1's FC
    /// Turret on the Panther's loadout reads FC TURRET with no designation,
    /// as both originals' readout names it; the Catapult still reads
    /// CATAPULT | CPLT-C1; and each of the stage 6 research's thirteen
    /// spawns the card named after another chassis reads its own: a turret,
    /// vehicle, aircraft or DropShip its label, an Atlas or Orion on another
    /// chassis's loadout its own chassis, CUSTOM.
    #[test]
    fn the_card_names_the_chassis_the_actor_is() {
        let is = Side::InnerSphere;
        assert_eq!(
            card_name("turretb", "pnt00std", "FC Turret", &primary("pnt"), is),
            ("FC TURRET".to_owned(), None)
        );
        assert_eq!(
            card_name("CATAPULT", "cat00std", "catapult", &primary("cat"), is),
            ("CATAPULT".to_owned(), Some("CPLT-C1".to_owned()))
        );
        // The campaigns' starting Commando (`ply00std`, a catalog row of the
        // Commando's stem) reads its own configuration, as before.
        assert_eq!(
            Some(card_name(
                "commando",
                "ply00std",
                "commando",
                &primary("ply"),
                is
            )),
            of("ply00std", &primary("ply"), is)
        );
        let (name, designation) =
            card_name("atlas", "cen00std", "Pirate Atlas", &primary("cen"), is);
        assert_eq!(name, "ATLAS");
        assert!(
            designation.as_deref().is_some_and(|d| d.ends_with(CUSTOM)),
            "{designation:?}"
        );
        // The thirteen: chassis, configuration, the archive's label, and
        // what the card now reads (a chassis with a catalog row its name,
        // CUSTOM; any other its label).
        let spawns = [
            ("TURRETB", "pnt00std", "FC Turret", "FC TURRET", false),
            ("TURRETB", "cmd00std", "DC Turret", "DC TURRET", false),
            (
                "TURRETI",
                "tbr00std",
                "Mercenary Catapult",
                "MERCENARY CATAPULT",
                false,
            ),
            ("VEHICLEI", "asa00std", "Hover Truck", "HOVER TRUCK", false),
            ("VEHICLEI", "urb00std", "FC Truck", "FC TRUCK", false),
            ("TANKE", "thg00std", "DC Manticore", "DC MANTICORE", false),
            ("TANKE", "ori00std", "Town MBT", "TOWN MBT", false),
            ("AIRCRFTA", "cen00std", "Helicopter", "HELICOPTER", false),
            (
                "AIRCRFTC",
                "whk00std",
                "Smoke Jaguar Aerotech",
                "SMOKE JAGUAR AEROTECH",
                false,
            ),
            ("DROPA", "kdk00std", "Wolf Dropship", "WOLF DROPSHIP", false),
            ("ATLAS", "cen00std", "Pirate Atlas", "ATLAS", true),
            ("ATLAS", "urb00std", "Crippled Atlas", "ATLAS", true),
            ("ORION", "urb00std", "Damaged Orion", "ORION", true),
            // Two more the rule changes over the archive's spawns: dom1's
            // Jenner on the Jenner IIC's loadout reads its own chassis; the
            // Elementals' battle armour (`BODYARMR`, the catalog's one
            // non-Mech row, `isb`, which the table does not hold) its label.
            ("ISJENNER", "jnr00std", "Unknown Mech", "JENNER", true),
            (
                "BODYARMR",
                "elm00std",
                "SJ Elemental",
                "SJ ELEMENTAL",
                false,
            ),
        ];
        for (chassis, configuration, label, reads, mech) in spawns {
            let weapons = primary(&configuration[..3]);
            for side in [Side::InnerSphere, Side::Clan] {
                let (name, designation) = card_name(chassis, configuration, label, &weapons, side);
                assert_eq!(name, reads, "{chassis}/{configuration}");
                assert_eq!(
                    designation.as_deref().is_some_and(|d| d.ends_with(CUSTOM)),
                    mech,
                    "{chassis}/{configuration}: {designation:?}"
                );
                assert!(mech || designation.is_none(), "{chassis}/{configuration}");
            }
        }
    }

    /// **Every chassis of the table the catalog holds is found again by its
    /// resource's name**: the catalog row of its key, by its stem's first
    /// eight characters in either case (`CENTURIO`, `HIGHLAND`, `TREBUCHE`,
    /// `VINDICAT`, `WHITWORT`, `URBANMEC`), so no Mech a mission spawns on
    /// its own chassis loses its name (the eight the catalog lacks, the
    /// Stone Rhino and the IIC Marauder among them, no mission spawns on a
    /// chassis of their own); a name no row has finds nothing.
    #[test]
    fn every_chassis_is_found_by_its_resource_name() {
        let mut held = 0;
        for chassis in CHASSIS {
            let Some(row) = mercs_campaign::catalog::CHASSIS
                .iter()
                .find(|row| row.key == chassis.key)
            else {
                continue;
            };
            held += 1;
            let resource: String = row.stem.chars().take(8).collect();
            for name in [resource.to_ascii_uppercase(), resource.to_ascii_lowercase()] {
                assert!(chassis_named(&name).is_some(), "{name}");
                assert!(keys_named(&name).contains(&chassis.key), "{name}");
            }
        }
        assert_eq!(
            held,
            CHASSIS.len() - 8,
            "the table's chassis the catalog holds"
        );
        for name in [
            "CENTURIO", "HIGHLAND", "TREBUCHE", "VINDICAT", "WHITWORT", "URBANMEC",
        ] {
            assert!(chassis_named(name).is_some(), "{name}");
        }
        for name in ["TURRETB", "VEHICLEI", "AIRCRFTA", "DROPA", "TANKE", ""] {
            assert!(chassis_named(name).is_none(), "{name}");
        }
    }

    /// **A Clan Mech reads its configuration's letter**; a Mauler reads
    /// the variant its armament is (MAL-1Y); a vehicle reads nothing.
    #[test]
    fn clan_letters_armament_and_vehicles() {
        let wolf = CHASSIS
            .iter()
            .find(|c| c.key == "tbr")
            .expect("the Timber Wolf");
        let prime: Vec<&str> = wolf.configurations[0]
            .weapons
            .iter()
            .flat_map(|(w, n)| std::iter::repeat_n(*w, usize::from(*n)))
            .collect();
        assert_eq!(
            of("TBR00STD", &prime, Side::Clan),
            Some(("TIMBER WOLF".to_owned(), Some("PRIME".to_owned())))
        );
        let mauler = CHASSIS.iter().find(|c| c.key == "mau").expect("the Mauler");
        assert_eq!(mauler.configurations[0].designation, "MAL-1Y");
        assert_eq!(of("SVA00STD", &["LRM10"], Side::InnerSphere), None);
    }

    /// **A Clan Mech by the player's side** (answer 4): `sig2scn1`'s Fire
    /// Moth reads DASHER from an Inner Sphere Mech and FIRE MOTH from a
    /// Clan one, its letter either way; a chassis the Inner Sphere calls by
    /// its Clan name (the Kodiak) reads it on both sides; the Catapult is
    /// the Inner Sphere's and the Timber Wolf the Clans'.
    #[test]
    fn a_clan_mech_by_the_players_side() {
        let moth = CHASSIS
            .iter()
            .find(|c| c.key == "frm")
            .expect("the Fire Moth");
        let prime: Vec<&str> = moth.configurations[0]
            .weapons
            .iter()
            .flat_map(|(w, n)| std::iter::repeat_n(*w, usize::from(*n)))
            .collect();
        assert_eq!(
            of("FRM00STD", &prime, Side::InnerSphere),
            Some(("DASHER".to_owned(), Some("PRIME".to_owned())))
        );
        assert_eq!(
            of("FRM00STD", &prime, Side::Clan).map(|d| d.0),
            Some("FIRE MOTH".to_owned())
        );
        let kodiak = CHASSIS.iter().find(|c| c.key == "kdk").expect("the Kodiak");
        assert!(kodiak.clan && kodiak.reporting.is_empty());
        assert_eq!(side_of("CAT00STD"), Side::InnerSphere);
        assert_eq!(side_of("tbr00std"), Side::Clan);
        assert_eq!(side_of(""), Side::InnerSphere);
        // Every Clan chassis's two names differ where it has two.
        for chassis in CHASSIS.iter().filter(|c| !c.reporting.is_empty()) {
            assert!(chassis.clan, "{}", chassis.name);
            assert_ne!(chassis.name, chassis.reporting);
        }
    }

    /// **The HUD's and the dash's label by the player's side** (round
    /// twenty-four): flying a Clan Mech, a Clan Mech's reporting name in its
    /// authored label turns to its Clan name, in the label's own case;
    /// flying an Inner Sphere Mech, and for any other actor, the label as
    /// authored.
    #[test]
    fn the_hud_label_names_a_clan_mech_by_the_players_side() {
        assert_eq!(
            hud_label("Wolf Ryoken", "strmcrow", Side::Clan),
            "Wolf Stormcrow"
        );
        assert_eq!(
            hud_label("Wolf Ryoken", "STRMCROW", Side::InnerSphere),
            "Wolf Ryoken"
        );
        assert_eq!(
            hud_label("WOLF RYOKEN", "strmcrow", Side::Clan),
            "WOLF STORMCROW"
        );
        assert_eq!(
            hud_label("SJ Masakari", "warhawk", Side::Clan),
            "SJ Warhawk"
        );
        assert_eq!(
            hud_label("Mad Cat Prime", "timbrwlf", Side::Clan),
            "Timber Wolf Prime"
        );
        // An Inner Sphere Mech, a turret: as authored.
        assert_eq!(
            hud_label("Pirate Atlas", "atlas", Side::Clan),
            "Pirate Atlas"
        );
        assert_eq!(hud_label("FC Turret", "turretb", Side::Clan), "FC Turret");
        // A reporting name inside another word is not the name.
        assert_eq!(hud_label("Ryokens", "strmcrow", Side::Clan), "Ryokens");
        // The archive's own spellings: no apostrophe, cut at the hyphen.
        let stem = |key: &str| {
            mercs_campaign::catalog::CHASSIS
                .iter()
                .find(|row| row.key == key)
                .map(|row| row.stem)
                .unwrap_or_else(|| panic!("{key}"))
        };
        assert_eq!(
            hud_label("GB Man O War", stem("grg"), Side::Clan),
            "GB Gargoyle"
        );
        assert_eq!(
            hud_label("SJ Cauldron", stem("cau"), Side::Clan),
            "SJ Ebon Jaguar"
        );
        assert_eq!(
            hud_label("SJ Cauldron-Born", stem("cau"), Side::Clan),
            "SJ Ebon Jaguar"
        );
        assert_eq!(
            hud_label("Unknown Mech", stem("cau"), Side::Clan),
            "Unknown Mech"
        );
    }

    /// **The census of the Clan Mechs' labels** (round twenty-four, the
    /// owner's note of checklist 22): every scene of the archive, each
    /// placed actor whose chassis is a Clan design, its authored label (what
    /// the HUD's readout and the dash showed), its configuration, and the
    /// names its card gives it from either side. Prints one line an actor
    /// and the scene's own player's configuration.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn the_clan_mechs_labels_in_every_scene() {
        use crate::assembly;
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
        let resources = assembly::bwd_resources(&bytes);
        let scenes = assembly::mission_scenes(&resources);
        let rules = crate::campaign::flight_rules(None);
        let (mut lines, mut unknown) = (0, 0);
        for scene in &scenes {
            let closure = assembly::closure_of(&resources, scene);
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            let Some((runtime, report)) = assembly::assemble(
                &bytes,
                &closure,
                &groups,
                &crate::catalog,
                crate::stand_ins(&rules),
            ) else {
                println!("census: {scene}: did not assemble");
                continue;
            };
            for actor in &runtime.ai {
                let index = actor.actor_index;
                let Some(chassis) = report.actor_chassis.get(index) else {
                    continue;
                };
                let Some(own) = chassis_named(chassis).filter(|c| c.clan) else {
                    continue;
                };
                let label = report.actor_labels.get(index).map_or("", String::as_str);
                let configuration = report
                    .actor_configurations
                    .get(index)
                    .map_or("", String::as_str);
                let name = |side| of_actor(chassis, configuration, &[], side).map(|n| n.0);
                lines += 1;
                let after = hud_label(label, chassis, Side::Clan);
                println!(
                    "census: {scene} (player {:?}, {:?}) actor {index} group {} label {label:?} configuration {configuration:?} chassis {chassis:?} ({}/{:?}): IS card {:?}, Clan card {:?}; the HUD from a Clan Mech {after:?}{}",
                    report.player_configuration,
                    side_of(&report.player_configuration),
                    actor.group,
                    own.name,
                    own.reporting,
                    name(Side::InnerSphere),
                    name(Side::Clan),
                    if !own.reporting.is_empty() && word_in(label, own.reporting).is_none() {
                        "  (no reporting name in the label)"
                    } else {
                        ""
                    },
                );
                assert_eq!(hud_label(label, chassis, Side::InnerSphere), label);
                // From a Clan Mech every Clan Mech with two names reads its
                // Clan name, but the original's own `Unknown Mech`.
                if !own.reporting.is_empty() && label != "Unknown Mech" {
                    assert!(
                        word_in(&after, own.name).is_some(),
                        "{scene}: {label} {after}"
                    );
                } else if label == "Unknown Mech" {
                    unknown += 1;
                }
            }
        }
        println!(
            "census: {} scenes, {lines} Clan Mechs placed, {unknown} of them labelled Unknown Mech",
            scenes.len()
        );
        assert!(lines > 0);
    }
}
