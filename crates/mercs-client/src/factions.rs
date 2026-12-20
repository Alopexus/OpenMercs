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

/// **A unit the paint would misname, and its true line** (one row of
/// [`TRUE_LINES`]): the scenes it is placed on, its authored label
/// (`None`: any label), its authored pilot line, and the line the target
/// page writes for it.
struct TrueLine {
    scenes: &'static [&'static str],
    label: Option<&'static str>,
    pilot: &'static str,
    line: &'static str,
}

/// The six Solaris VII arenas of `SOL1CAM1`'s championship.
const SOLARIS_ARENAS: &[&str] = &[
    "sol1scn1", "sol2scn1", "sol3scn1", "sol4scn1", "sol5scn1", "sol6scn1",
];

/// **The true lines of the units that are not Clan and whose line the
/// paint would give** (the owner's decision of 2026-12-20: "the militia,
/// the solaris champions and Dead-Eye all get a true line"; ADR 0304). No
/// prefix in their labels or pilot lines names a side, and their groups'
/// paint names a Clan, or another side than their own. Each line is the
/// archive's own word for the unit, quoted in the ADR; the wording, for the
/// owner to change, is here and nowhere else. Held to the archive's casts
/// by `the_true_lines_hold_to_the_archive`.
const TRUE_LINES: &[TrueLine] = &[
    // `gra1scn1`'s three tanks of Drevenshire's defence force (pilot line
    // `Gravenhague Militia`), painted Ghost Bear.
    TrueLine {
        scenes: &["gra1scn1"],
        label: Some("Town MBT"),
        pilot: "Gravenhague Militia",
        line: "GRAVENHAGUE MILITIA",
    },
    // The Solaris champions by their pilot lines, on every paint.
    TrueLine {
        scenes: SOLARIS_ARENAS,
        label: None,
        pilot: "FedCom Champion",
        line: TEAMS[0],
    },
    TrueLine {
        scenes: SOLARIS_ARENAS,
        label: None,
        pilot: "Widow Champion",
        line: "SOLARIS VII",
    },
    TrueLine {
        scenes: SOLARIS_ARENAS,
        label: None,
        pilot: "Champion",
        line: "SOLARIS VII",
    },
    // Sergeant "Dead-Eye" Unther of Hanson's Roughriders: `tra3scn1`
    // places a second copy of his Catapult, painted Clan Wolf.
    TrueLine {
        scenes: &["tra1scn1", "tra2scn1", "tra3scn1", "tra4scn1"],
        label: Some("Dead-Eye"),
        pilot: "",
        line: TEAMS[6],
    },
    // `rev1scn1`'s DropShip, the Oberon Confederation Raiders' own (the
    // briefing's "their DropShip"), painted Smoke Jaguar.
    TrueLine {
        scenes: &["rev1scn1"],
        label: Some("Wolf Dropship"),
        pilot: "",
        line: TEAMS[7],
    },
];

/// **The true line of a unit the paint would misname** ([`TRUE_LINES`]):
/// by its scene, its authored `label` (before any veiling) and its
/// authored `pilot` line; `None` for every other unit.
#[must_use]
pub(crate) fn true_line(scene: &str, label: &str, pilot: &str) -> Option<&'static str> {
    TRUE_LINES
        .iter()
        .find(|row| {
            row.scenes.iter().any(|s| s.eq_ignore_ascii_case(scene))
                && row.label.is_none_or(|l| l == label)
                && row.pilot == pilot
        })
        .map(|row| row.line)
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

    /// **Every unit whose faction line the paint gives** (no prefix in its
    /// label, as shown, or its pilot line), over the archive's mission
    /// scenes: its scene, whether the campaign has named the Clans there,
    /// its group, team, label, pilot, chassis and what the line reads.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn census_of_the_lines_the_paint_gives() {
        use mercs_assets::mission_runtime as assembly;
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("the PRJ");
        let resources = assembly::bwd_resources(&bytes);
        let (mut scenes, mut units, mut painted) = (0, 0, 0);
        let mut by: std::collections::BTreeMap<(bool, &str), usize> =
            std::collections::BTreeMap::new();
        for scene in assembly::mission_scenes(&resources) {
            let closure = assembly::closure_of(&resources, &scene);
            if closure.is_empty() {
                continue;
            }
            scenes += 1;
            let named = !crate::designations::before_the_clans(&scene);
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            for member in &groups.members {
                units += 1;
                if member.role == 0 {
                    continue;
                }
                let team = groups
                    .groups
                    .get(usize::from(member.group_index))
                    .and_then(|g| g.team_identity);
                let label = crate::designations::shown_label(&member.label_a, named);
                if prefixed(&label).is_some() || prefixed(&member.label_b).is_some() {
                    continue;
                }
                painted += 1;
                let read = shown(faction(&label, &member.label_b, team), named);
                let kind = match read {
                    Some(UNKNOWN) => "UNKNOWN",
                    Some(f) if is_clan(f) => "CLAN",
                    Some(_) => "OTHER",
                    None => "NONE",
                };
                *by.entry((named, kind)).or_default() += 1;
                let allegiance = groups
                    .groups
                    .get(usize::from(member.group_index))
                    .and_then(|g| g.allegiance);
                println!(
                    "PAINT {scene} {} group {} team {team:?} allegiance {allegiance:?} resource {} label {:?} shown {label:?} pilot {:?} chassis {} config {} role {} reads {read:?}",
                    if named { "after" } else { "BEFORE" },
                    member.group_index,
                    member.resource,
                    member.label_a,
                    member.label_b,
                    member.chassis_resource,
                    member.configuration,
                    member.role
                );
            }
        }
        println!(
            "paint census: {scenes} scenes, {units} units, {painted} lines from the paint; by (named, reads) {by:?}"
        );
    }

    /// **A true line by scene, authored label and pilot line**: the
    /// militia's tanks, a champion on any label, Dead-Eye on the training
    /// scenes; not the same words on another scene, nor another label.
    #[test]
    fn a_true_line_by_scene_label_and_pilot() {
        // The wording is the table's alone: only which rows answer is tested.
        let row = |scene, label, pilot| {
            let line = true_line(scene, label, pilot)?;
            TRUE_LINES
                .iter()
                .position(|row| row.line == line && row.pilot == pilot)
        };
        assert_eq!(row("gra1scn1", "Town MBT", "Gravenhague Militia"), Some(0));
        assert_eq!(row("GRA1SCN1", "Town MBT", "Gravenhague Militia"), Some(0));
        assert_eq!(row("sol6scn1", "UrbanMech", "FedCom Champion"), Some(1));
        assert_eq!(row("sol3scn1", "Victor", "Widow Champion"), Some(2));
        assert_eq!(row("sol4scn1", "Dragon", "Champion"), Some(3));
        assert_eq!(row("tra3scn1", "Dead-Eye", ""), Some(4));
        assert_eq!(row("rev1scn1", "Wolf Dropship", ""), Some(5));
        for (scene, label, pilot) in [
            ("gra1scn1", "DL Crab", ""),
            ("gra2scn1", "Town MBT", "Gravenhague Militia"),
            ("sig1scn1", "Unknown Mech", "Star Colonel VanLaw"),
            ("wol1scn1", "Wolf Dropship", ""),
            ("bet4scn1", "Armored Scout", "Free Militia"),
            ("sol3scn1", "Victor", ""),
            ("tra3scn1", "RoughRider Thug", ""),
        ] {
            assert_eq!(true_line(scene, label, pilot), None, "{scene} {label}");
        }
        // No true line names a Clan, so none is veiled before the naming.
        assert!(TRUE_LINES.iter().all(|row| !is_clan(row.line)));
        assert!(
            TRUE_LINES
                .iter()
                .all(|row| shown(Some(row.line), false) == Some(row.line))
        );
    }

    /// **The true lines hold to the archive's casts** (the archive's 108
    /// mission scenes): each row of `TRUE_LINES` takes exactly the units it
    /// was written for (3 militia tanks, 6 + 6 + 6 champions, 5 Dead-Eyes,
    /// 1 DropShip), each a unit whose line the paint would give; and before
    /// the campaign names the Clans the units still read `UNKNOWN` are the
    /// Clans' alone (`sig1scn1`'s eight, `dom1scn1`'s Jenner) and
    /// `med1scn1`'s two hidden nuke markers, which no target key reaches.
    /// Prints each unit's line before the Clans were veiled, before this
    /// table, and now. A changed cast fails it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_true_lines_hold_to_the_archive() {
        use mercs_assets::mission_runtime as assembly;
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("the PRJ");
        let resources = assembly::bwd_resources(&bytes);
        let mut taken = vec![0_usize; TRUE_LINES.len()];
        let mut unknown = Vec::new();
        for scene in assembly::mission_scenes(&resources) {
            let closure = assembly::closure_of(&resources, &scene);
            if closure.is_empty() {
                continue;
            }
            let named = !crate::designations::before_the_clans(&scene);
            let groups = mercs_assets::groups::assemble(&closure, |_| None);
            for member in &groups.members {
                if member.role == 0 {
                    continue;
                }
                let team = groups
                    .groups
                    .get(usize::from(member.group_index))
                    .and_then(|g| g.team_identity);
                let (label, pilot) = (member.label_a.as_str(), member.label_b.as_str());
                let shown_label = crate::designations::shown_label(label, named);
                let painted = shown(faction(&shown_label, pilot, team), named);
                let row = TRUE_LINES.iter().position(|row| {
                    row.scenes.iter().any(|s| s.eq_ignore_ascii_case(&scene))
                        && row.label.is_none_or(|l| l == label)
                        && row.pilot == pilot
                });
                let now = shown(true_line(&scene, label, pilot).or(painted), named);
                if let Some(row) = row {
                    taken[row] += 1;
                    assert!(
                        prefixed(&shown_label).is_none() && prefixed(pilot).is_none(),
                        "{scene} {label:?} {pilot:?}: its line is the prefix's, not the paint's"
                    );
                    println!(
                        "TRUE {scene} group {} team {team:?} label {label:?} pilot {pilot:?}: before the veil {:?}, before the table {painted:?}, now {now:?}",
                        member.group_index,
                        faction(label, pilot, team)
                    );
                }
                if now == Some(UNKNOWN) {
                    unknown.push(format!("{scene} {label}"));
                }
            }
        }
        println!("true lines: units taken by row {taken:?}; UNKNOWN now {unknown:?}");
        assert_eq!(taken, [3, 6, 6, 6, 5, 1]);
        let mut expected = vec!["dom1scn1 Unknown Mech".to_owned()];
        expected.extend(["med1scn1 Boom"; 2].map(str::to_owned));
        expected.extend(["sig1scn1 Unknown Mech"; 6].map(str::to_owned));
        expected.extend(["sig1scn1 Unknown Drop-Ship"; 2].map(str::to_owned));
        expected.sort();
        unknown.sort();
        assert_eq!(unknown, expected);
    }

    /// **The target page of one militia tank, one champion and Dead-Eye's
    /// copy, before and now** (a picture instrument): each mission built
    /// as a flight is, the unit locked, the Enhanced target page drawn from
    /// the client's own HUD state and card, once with the line the paint
    /// gave and once as built; written as `target-pages.png` to
    /// `MERCS_FACTION_PAGES`, and nothing done when it is not set.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_target_pages_before_and_now() {
        use crate::instrument::{Align, Canvas, GlyphAtlas};
        let Ok(out) = std::env::var("MERCS_FACTION_PAGES") else {
            return;
        };
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("MW2.PRJ");
        let (w, h) = (512_u32, 384_u32);
        let cases = [
            ("gra1scn1", "Town MBT", None),
            ("sol3scn1", "Victor", None),
            ("tra3scn1", "Dead-Eye", Some(3)),
        ];
        let (label, gap) = (34_u32, 16_u32);
        let (sw, sh) = (2 * (w + gap), cases.len() as u32 * (h + label + gap));
        let mut sheet = vec![[16_u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (row, (scene, wanted, team)) in cases.into_iter().enumerate() {
            let sound = crate::audio::SoundHost::null(&bytes);
            let crate::MissionBuild { mut client, .. } =
                crate::build_mission(&bytes, &path, &[scene.to_owned()], None, None, sound)
                    .unwrap_or_else(|| panic!("{scene} builds"));
            let index = (0..client.actor_labels.len())
                .find(|&i| {
                    client.actor_labels[i] == wanted
                        && team.is_none_or(|t| client.team_of_actor(i) == Some(t))
                })
                .unwrap_or_else(|| panic!("{scene}: no {wanted:?}"));
            client.runtime.pilots[0].lock = client.runtime.actor_handles[index];
            let hud = client.hud_original();
            assert!(
                hud.target.is_some(),
                "{scene}: the locked unit is the HUD's target"
            );
            let cards = crate::hud_cards(&client);
            let mut card = cards.target.expect("the locked actor's card");
            let pilot = client.actor_pilots[index].as_str();
            let painted = shown(
                faction(wanted, pilot, client.team_of_actor(index)),
                client.clans_named,
            );
            let built = card.faction;
            for (column, line, when) in [(1_u32, built, "now"), (0, painted, "before")] {
                card.faction = line;
                let card = &card;
                let mut atlas = GlyphAtlas::new();
                let mut canvas = Canvas::new((w, h), &mut atlas);
                crate::enhanced_hud::target_page(&mut canvas, &hud, Some(card), false);
                let instances = std::mem::take(&mut canvas.instances);
                let panels = std::mem::take(&mut canvas.panels);
                let mut frame = vec![[0_u8, 0, 0, 255]; (w * h) as usize];
                crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
                let (ox, oy) = (column * (w + gap), row as u32 * (h + label + gap));
                for y in 0..h {
                    for x in 0..w {
                        sheet[((oy + label + y) * sw + ox + x) as usize] =
                            frame[(y * w + x) as usize];
                    }
                }
                let mut text = Canvas::new((sw, sh), &mut labels);
                text.text(
                    [ox as f32 + 4.0, oy as f32 + 24.0],
                    18.0,
                    &format!("{scene} {wanted}, {when}: {:?}", card.faction),
                    [220, 220, 220, 255],
                    Align::Left,
                );
                let found = std::mem::take(&mut text.instances);
                let found_panels = std::mem::take(&mut text.panels);
                crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
                println!("pages: {scene} {wanted} {when}: {:?}", card.faction);
            }
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("target-pages.png"), png).expect("a PNG");
    }

    /// **The units that are not Clan read a true line, in a flight**: the
    /// mission built as a flight is, each unit locked in turn, the target
    /// page's card reads its line, not its group's paint; a Clan Mech
    /// before the naming (`sig1scn1`) still reads `UNKNOWN`.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_units_that_are_not_clan_read_a_true_line_in_a_flight() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("MW2.PRJ");
        // Scene, the unit's authored label, its pilot line, its team
        // (`None`: any); the line its card reads is its row's in
        // `TRUE_LINES` (the wording is the table's alone), or `UNKNOWN`
        // for the Clan Mech, the control.
        let cases: [(&str, &str, &str, Option<u32>); 7] = [
            ("gra1scn1", "Town MBT", "Gravenhague Militia", None),
            ("sol3scn1", "Victor", "Widow Champion", None),
            ("sol4scn1", "Centurion", "FedCom Champion", None),
            ("sol4scn1", "Dragon", "Champion", None),
            ("tra3scn1", "Dead-Eye", "", Some(3)),
            ("rev1scn1", "Wolf Dropship", "", None),
            ("sig1scn1", "Unknown Mech", "Star Colonel VanLaw", None),
        ];
        let mut wrong = Vec::new();
        for (scene, label, pilot, team) in cases {
            let line = true_line(scene, label, pilot).unwrap_or(UNKNOWN);
            let sound = crate::audio::SoundHost::null(&bytes);
            let crate::MissionBuild { mut client, .. } =
                crate::build_mission(&bytes, &path, &[scene.to_owned()], None, None, sound)
                    .unwrap_or_else(|| panic!("{scene} builds"));
            let shown_label = crate::designations::shown_label(label, client.clans_named);
            let index = (0..client.actor_labels.len())
                .find(|&i| {
                    client.actor_labels[i] == shown_label
                        && client.actor_pilots.get(i).map_or("", String::as_str) == pilot
                        && team.is_none_or(|t| client.team_of_actor(i) == Some(t))
                })
                .unwrap_or_else(|| panic!("{scene}: no {label:?} of pilot {pilot:?}"));
            let handle = client.runtime.actor_handles[index];
            client.runtime.pilots[0].lock = handle;
            let cards = crate::hud_cards(&client);
            let card = cards.target.expect("the locked actor's card");
            let painted = shown(
                faction(&shown_label, pilot, client.team_of_actor(index)),
                client.clans_named,
            );
            println!(
                "{scene}: actor {index} {label:?} pilot {pilot:?} team {:?}: card {:?} faction {:?} (the paint's {painted:?})",
                client.team_of_actor(index),
                card.name,
                card.faction
            );
            if card.faction != Some(line) {
                wrong.push(format!("{scene} {label}: {:?}, not {line:?}", card.faction));
            }
            // Every true line replaces a line the paint gave wrongly.
            if line != UNKNOWN {
                assert_ne!(painted, Some(line), "{scene} {label}");
            }
        }
        assert!(wrong.is_empty(), "lines: {wrong:?}");
    }
}
