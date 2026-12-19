//! **A unit's faction and its pilot's rank** as the Enhanced HUD writes them
//! (E7; the owner's answer 1, `docs/PLAN_ENHANCED_HUD.md`, *What the census
//! found*): the target page's faction and rank lines, the scratchpad's rank
//! after the pilot, the HUD's target panel's rank. Presentation only: the
//! game names neither, and nothing reads them back.
//!
//! **The faction** is read as the census proposed and the owner left to
//! stand, from what the unit's spawn record authors: the prefix its name
//! carries (`DC Atlas`, `SJ Mad Cat`, `Rebels`), then the one its pilot line
//! carries (`sig2scn1`'s Clan Mechs are painted as team 4, Smoke Jaguar, and
//! their pilot line says `Clan Wolf`; `iva2scn1`'s helicopters are team 7
//! and `Draconis ISF`), then its group's team identity (`STAR` `+0x00`,
//! which picks its camouflage and its insignia). The Federated Commonwealth
//! is one team, so Davion and Steiner cannot be told apart. Over the
//! archive's 572 spawn records every one reads a faction
//! (`every_unit_reads_a_faction`).
//!
//! **The rank** is the pilot's skill (`AiConfiguration::skill`, 1 the best to
//! 6), on the scale set from the code's own thresholds (`manoeuvre.rs`'s
//! `SkillFlags`): 1 Elite (the elite flag), 2 Veteran, 3 Regular (still
//! precise), 4 and 5 Green (not precise), 6 Novice (no torso twist).

/// **The eight teams' names**, by the team identity (0 to 7), as their
/// insignia are (`mercs_assets::camouflage`: `THFEDCOM` to `THPIRAT1`); the
/// sixth as the game spells it (`HANSON'S ROUGHRIDERS`, the shell's and the
/// briefings' own).
const TEAMS: [&str; 8] = [
    "FEDERATED COMMONWEALTH",
    "DRACONIS COMBINE",
    "FREE RASALHAGUE REPUBLIC",
    "CLAN WOLF",
    "CLAN SMOKE JAGUAR",
    "CLAN GHOST BEAR",
    "HANSON'S ROUGHRIDERS",
    "PIRATE",
];

/// **The prefixes the archive's names and pilot lines carry**, a word or
/// several at the start, compared without case, the longer first, and the
/// faction each names: every one the census over the 572 spawn records found
/// (`Rogue`, `DL` and `Unknown` name no side, and fall to the team).
const PREFIXES: &[(&[&str], &str)] = &[
    (&["CLAN", "SMOKE", "JAGUAR"], TEAMS[4]),
    (&["CLAN", "GHOST", "BEAR"], TEAMS[5]),
    (&["CLAN", "WOLF"], TEAMS[3]),
    (&["SMOKE", "JAGUAR"], TEAMS[4]),
    (&["GHOST", "BEAR"], TEAMS[5]),
    (&["DC"], TEAMS[1]),
    (&["DRACONIS"], TEAMS[1]),
    (&["FC"], TEAMS[0]),
    (&["FRR"], TEAMS[2]),
    (&["WOLF"], TEAMS[3]),
    (&["SJ"], TEAMS[4]),
    (&["JAGUAR"], TEAMS[4]),
    (&["GB"], TEAMS[5]),
    (&["ROUGHRIDER"], TEAMS[6]),
    (&["ROUGHRIDERS"], TEAMS[6]),
    (&["PIRATE"], TEAMS[7]),
    (&["PIRATES"], TEAMS[7]),
    (&["REBEL"], "REBEL"),
    (&["REBELS"], "REBEL"),
    (&["MERC"], "MERCENARY"),
    (&["MERCENARY"], "MERCENARY"),
];

/// The faction `words` begin with, if a prefix says.
fn prefixed(words: &str) -> Option<&'static str> {
    let words: Vec<&str> = words.split_whitespace().collect();
    PREFIXES
        .iter()
        .find(|(prefix, _)| {
            prefix.len() <= words.len()
                && prefix
                    .iter()
                    .zip(&words)
                    .all(|(p, w)| w.eq_ignore_ascii_case(p))
        })
        .map(|(_, faction)| *faction)
}

/// **A unit's faction**: from its authored `label`'s prefix, else its
/// `pilot` line's, else its team's. `None` where none says (no `STAR`
/// record covered its group).
#[must_use]
pub(crate) fn faction(label: &str, pilot: &str, team: Option<u32>) -> Option<&'static str> {
    prefixed(label)
        .or_else(|| prefixed(pilot))
        .or_else(|| TEAMS.get(usize::try_from(team?).ok()?).copied())
}

/// What a Clan's faction reads before the campaign has named the Clans.
pub(crate) const UNKNOWN: &str = "UNKNOWN";

/// **Whether a faction is one of the Clans'**: Clan Wolf, Clan Smoke
/// Jaguar, Clan Ghost Bear.
#[must_use]
pub(crate) fn is_clan(faction: &str) -> bool {
    TEAMS[3..=5].contains(&faction)
}

/// **A faction as the target page shows it**: a Clan's reads
/// [`UNKNOWN`] while the campaign has not named the Clans
/// (`crate::designations::before_the_clans`), as the original's own labels
/// read `Unknown Mech` then; any other as it is.
#[must_use]
pub(crate) fn shown(faction: Option<&'static str>, clans_named: bool) -> Option<&'static str> {
    match faction {
        Some(clan) if !clans_named && is_clan(clan) => Some(UNKNOWN),
        other => other,
    }
}

/// **How many of a label's first words name a Clan**: a prefix of
/// [`PREFIXES`] whose faction is a Clan's (`Wolf Dropship`, `SJ Mad Cat`,
/// `Smoke Jaguar Naga`, `GB Kodiak`), or the word `Clan` (`Clan Dasher`).
/// `None` for any other label (`Pirate Catapult`, `Unknown Mech`, and
/// `Wolf's Dragoons`, whose first word is not `Wolf`).
#[must_use]
pub(crate) fn clan_prefix(label: &str) -> Option<usize> {
    let words: Vec<&str> = label.split_whitespace().collect();
    PREFIXES
        .iter()
        .find(|(prefix, _)| {
            prefix.len() <= words.len()
                && prefix
                    .iter()
                    .zip(&words)
                    .all(|(p, w)| w.eq_ignore_ascii_case(p))
        })
        .filter(|(_, faction)| is_clan(faction))
        .map(|(prefix, _)| prefix.len())
        .or_else(|| {
            words
                .first()
                .filter(|w| w.eq_ignore_ascii_case("CLAN"))
                .map(|_| 1)
        })
}

/// **A pilot's rank**, the first board's five (its pips one to five).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rank {
    Novice,
    Green,
    Regular,
    Veteran,
    Elite,
}

impl Rank {
    /// **The rank a skill reads**, clamped as the simulation clamps it
    /// (`mercs_sim::manoeuvre::clamp_skill`, 1 to 6, 1 the best).
    #[must_use]
    pub(crate) fn of_skill(skill: i8) -> Self {
        match mercs_sim::manoeuvre::clamp_skill(skill) {
            1 => Self::Elite,
            2 => Self::Veteran,
            3 => Self::Regular,
            4 | 5 => Self::Green,
            _ => Self::Novice,
        }
    }

    /// Its word, in capitals.
    #[must_use]
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Novice => "NOVICE",
            Self::Green => "GREEN",
            Self::Regular => "REGULAR",
            Self::Veteran => "VETERAN",
            Self::Elite => "ELITE",
        }
    }

    /// How many of the board's five pips it lights.
    #[must_use]
    pub(crate) fn pips(self) -> usize {
        self as usize + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The name's prefix, the pilot line's, then the team**: a `Wolf` name
    /// on a Smoke Jaguar team reads Clan Wolf, as does `sig2scn1`'s Clan
    /// Dasher by its pilot line; an unprefixed name its team's; a team with
    /// no `STAR` record nothing.
    #[test]
    fn the_prefix_then_the_pilot_then_the_team() {
        assert_eq!(faction("DC Atlas", "", Some(7)), Some("DRACONIS COMBINE"));
        assert_eq!(faction("Wolf Masakari", "", Some(4)), Some("CLAN WOLF"));
        assert_eq!(faction("Rebels", "", Some(7)), Some("REBEL"));
        assert_eq!(
            faction("Clan Dasher", "Clan Wolf", Some(4)),
            Some("CLAN WOLF")
        );
        assert_eq!(
            faction("Clan Turret", "", Some(4)),
            Some("CLAN SMOKE JAGUAR")
        );
        assert_eq!(
            faction("Smoke Jaguar Naga", "", Some(4)),
            Some("CLAN SMOKE JAGUAR")
        );
        assert_eq!(
            faction("Helicopter", "Draconis ISF", Some(7)),
            Some("DRACONIS COMBINE")
        );
        assert_eq!(
            faction("Dead-Eye", "", Some(6)),
            Some("HANSON'S ROUGHRIDERS")
        );
        assert_eq!(faction("DL Jenner", "", Some(7)), Some("PIRATE"));
        assert_eq!(faction("Mech", "", None), None);
    }

    /// **The scale on the code's thresholds**: 1 Elite to 6 Novice, what
    /// the simulation clamps clamped here too.
    #[test]
    fn the_rank_scale() {
        let ranks: Vec<Rank> = (0..=7).map(Rank::of_skill).collect();
        assert_eq!(
            ranks,
            [
                Rank::Elite,
                Rank::Elite,
                Rank::Veteran,
                Rank::Regular,
                Rank::Green,
                Rank::Green,
                Rank::Novice,
                Rank::Novice
            ]
        );
        assert_eq!(Rank::Elite.pips(), 5);
        assert_eq!(Rank::Novice.pips(), 1);
    }

    /// **Every placed unit in the archive, by the faction it reads**: each
    /// scene's spawn records with their group's team, the name's prefix
    /// against the team's (the census's 26 disagreements), and the ranks
    /// their skills read. Asserts every unit reads a faction.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn every_unit_reads_a_faction() {
        use mercs_assets::mission_runtime as assembly;
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("the PRJ");
        let resources = assembly::bwd_resources(&bytes);
        let mut by_faction: std::collections::BTreeMap<(String, String), usize> =
            std::collections::BTreeMap::new();
        let mut ranks: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let mut disagree = Vec::new();
        let mut none = Vec::new();
        let mut units = 0;
        for scene in assembly::mission_scenes(&resources) {
            let closure = assembly::closure_of(&resources, &scene);
            if closure.is_empty() {
                continue;
            }
            let assembly = mercs_assets::groups::assemble(&closure, |_| None);
            for member in &assembly.members {
                units += 1;
                let team = assembly
                    .groups
                    .get(usize::from(member.group_index))
                    .and_then(|g| g.team_identity);
                let read = faction(&member.label_a, &member.label_b, team);
                let by_team = faction("", "", team);
                if read != by_team {
                    disagree.push(format!(
                        "{scene} team {team:?} {:?} reads {read:?}",
                        member.label_a
                    ));
                }
                match read {
                    Some(f) => {
                        let first = member.label_a.split_whitespace().next().unwrap_or("");
                        *by_faction
                            .entry((f.to_owned(), first.to_owned()))
                            .or_default() += 1;
                    }
                    None => none.push(format!("{scene} {:?}", member.label_a)),
                }
                let skill =
                    mercs_sim::ai::AiConfiguration::from_serialized_state(member.serialized_state)
                        .skill;
                *ranks.entry(Rank::of_skill(skill).word()).or_default() += 1;
                if member.role == 0 {
                    println!("PLAYER {scene} team {team:?} {:?}", member.label_a);
                }
                if std::env::var("MERCS_CENSUS_LABELS").is_ok() {
                    println!(
                        "LABEL {scene} group {} team {team:?} {:?} pilot {:?} skill {skill}",
                        member.group_index, member.label_a, member.label_b
                    );
                }
            }
        }
        println!("{units} units");
        for ((f, first), n) in &by_faction {
            println!("{f:26} {first:14} {n}");
        }
        println!("{} read another faction than their team's:", disagree.len());
        for line in &disagree {
            println!("  {line}");
        }
        println!("ranks {ranks:?}");
        assert!(none.is_empty(), "units with no faction: {none:?}");
    }
}
