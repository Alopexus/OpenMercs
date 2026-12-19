//! **The match host and its bots** (the multiplayer plan's phases 3 and 4;
//! ADR 0112, *The server and its bots*).
//!
//! - [`host`]: one match's session (ADR 0111) stepped at the original's
//!   tick on a thread of its own; every client's handshake, input queue and
//!   orders; each client's snapshot at the snapshot rate, built through the
//!   audience from the runtime.
//! - [`world_view`]: **every read of the runtime and every call that steps
//!   the session**, so the simulation's change to many pilots lands in one
//!   file.
//! - [`bot`]: a headless client that flies a recorded flight's inputs
//!   through the network, decodes and interpolates what it is sent, and
//!   counts what happened.
//! - [`convert`]: the wire's input and orders and the simulation's,
//!   field for field.
//! - [`score`]: the server's tally of the match's score, what the clients
//!   are sent of it and what the console says of each kill.
//! - [`status`]: the server's status as one snapshot, which the
//!   full-screen console draws and a graphical server can read (ADR 0154).
//! - [`console`]: the console's commands, shared by the plain console and
//!   the full-screen one; [`screen`]: the full-screen console.
//! - [`launch`]: how a server starts (its options, the config file, the
//!   log, the match's assembly, the host's start, the end's lines), for the
//!   headless binary and the client's server window alike (ADR 0159);
//!   [`addresses`]: the address it binds by default and this machine's
//!   addresses a friend joins at (ADR 0291).
//! - [`listing`]: the server on the master's list (`--master`, ADR 0157),
//!   on a thread of its own; [`nat`]: through the host's router (ADR
//!   0160); [`mapping`]: the game port mapped on it (ADR 0162).
//! - [`power`]: the process asks Windows not to throttle it, behind
//!   `MERCS_POWER_THROTTLE` (ADR 0175), for this server and the client.
//!
//! The binaries: `mercs-server` (the dedicated server) and `mercs-bot`.

pub mod addresses;
mod arena;
pub mod bans;
pub mod bot;

/// The resolved profile is immutable for the lifetime of a game process.
/// A broken profile must never negotiate as a vanilla one.
pub fn content_offer() -> Result<mercs_net::content::Offer, String> {
    let profile = mercs_addons::active()?;
    Ok(mercs_net::content::Offer {
        digest: profile.gameplay_digest(),
        summary: profile.gameplay_summary(),
    })
}
pub mod cli;
pub mod console;
pub mod convert;
pub mod design;
pub mod host;
pub mod lab_edits;
pub mod launch;
pub mod listing;
pub mod log;
pub mod mapping;
pub mod nat;
pub mod power;
pub mod rewind;
pub mod score;
pub mod screen;
pub mod status;
pub mod world_view;

use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::Hash;
use mercs_session::net_game::MatchSettings;

/// **A match's settings** on `scene` with the archive's own
/// `configuration` (`tbr00std`, `atl00std`, ...) as the first pilot's Mech
/// and no lance, under `ruleset`. `None` when the archive has no such
/// configuration.
#[must_use]
pub fn match_settings(
    archive: &[u8],
    scene: &str,
    configuration: &str,
    ruleset: Ruleset,
) -> Option<MatchSettings> {
    let config = mercs_assets::mission_runtime::authored_config(archive, configuration)?;
    let chassis_key = configuration.get(..3)?.to_owned();
    let mech = Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        identity: Some(1),
        chassis_key,
        designation: configuration.to_owned(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: Some(0),
        pending_change: false,
        lab_committed: false,
        config,
    };
    Some(MatchSettings::new(Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: LanceSlot {
            mech,
            person: Some(0),
            person_name: "Pilot".to_owned(),
            attributes: [1, 500, 300, 400, 1, 0, 0, 0],
            livery: None,
        },
        lance: Vec::new(),
        star_index: 0,
        ruleset,
    }))
}

/// **How many pilots `settings`' scene seats** ([`world_view::seats`]):
/// assembled once with one pilot to count. `None` when it does not
/// assemble.
#[must_use]
pub fn seats(archive: &[u8], settings: &MatchSettings) -> Option<usize> {
    let assembled = mercs_session::net_game::assemble(archive, settings)?;
    Some(world_view::seats(&assembled.session))
}

/// Resolve a MercNet ID and the welcome's map hash. Local maps retain the
/// exact file hash. Active layouts bind the profile, ID and template file.
pub fn find_map(
    archive_path: &std::path::Path,
    id: &str,
) -> Result<(mercs_assets::mwm::MercNetMap, Hash), String> {
    resolve_map(archive_path, id, mercs_addons::active()?, None)
}

/// Resolve a map with the same archive bytes used by this session.
pub fn find_map_in(
    archive_path: &std::path::Path,
    id: &str,
    bytes: &[u8],
) -> Result<(mercs_assets::mwm::MercNetMap, Hash), String> {
    resolve_map(archive_path, id, mercs_addons::active()?, Some(bytes))
}

fn resolve_map(
    archive_path: &std::path::Path,
    id: &str,
    profile: &mercs_addons::Resolved,
    bytes: Option<&[u8]>,
) -> Result<(mercs_assets::mwm::MercNetMap, Hash), String> {
    if let Some(layout) = profile.maps().get(&id.to_ascii_uppercase()) {
        let template = if layout.team() { "BAS1" } else { "FRE2" };
        let (base, hash) = local_map(archive_path, template)?;
        let read;
        let archive = match bytes {
            Some(bytes) => bytes,
            None => {
                read = std::fs::read(archive_path).map_err(|e| e.to_string())?;
                &read
            }
        };
        return arena::build(id, layout, base, hash, profile.gameplay_digest(), archive);
    }
    local_map(archive_path, id)
}

fn local_map(
    archive_path: &std::path::Path,
    id: &str,
) -> Result<(mercs_assets::mwm::MercNetMap, Hash), String> {
    let maps = mercs_assets::mwm::maps_beside_archive(archive_path);
    let path = maps
        .iter()
        .find(|p| {
            p.file_stem()
                .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(id))
        })
        .ok_or_else(|| {
            let ids: Vec<String> = maps
                .iter()
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect();
            format!(
                "no map {id} in the Missions directory beside {} (found: {})",
                archive_path.display(),
                if ids.is_empty() {
                    "none".to_owned()
                } else {
                    ids.join(", ")
                }
            )
        })?;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let map = mercs_assets::mwm::MercNetMap::from_bytes(path, &bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((map, mercs_net::identity::sha256(&bytes)))
}

/// **`pilots` seats on `map`**, one per start while the starts last and
/// then round them again, in group order (as `MercNetMap::seat` asks): on a
/// free-for-all map each pilot his own start up to eight, and a seat past
/// them in his start's formation but in a group of his own (the ninth to
/// sixteenth, `mwm::own_groups`, which the assembly applies; ADR 0133), on a
/// team map the squads filled in turn. Seat `p` flies `mechs[p % mechs.len()]`, an
/// archive configuration (`tbr00std`) the archive's spawns fly, on
/// [`chosen_chassis`].
pub fn map_seats(
    archive: &[u8],
    map: &mercs_assets::mwm::MercNetMap,
    pilots: usize,
    mechs: &[String],
) -> Result<Vec<mercs_assets::mwm::Seat>, String> {
    let starts = map.starts();
    if starts.is_empty() {
        return Err(format!("map {} has no starts", map.id));
    }
    if mechs.is_empty() {
        return Err("no Mech for the seats".to_owned());
    }
    let spawnable = mercs_assets::mission_runtime::spawnable_mechs(archive);
    let chassis_of = |configuration: &str| {
        chosen_chassis(&spawnable, configuration)
            .ok_or_else(|| format!("{configuration}: no Mech the archive's spawns fly"))
    };
    let mut groups: Vec<u8> = (0..pilots)
        .map(|p| starts[p % starts.len()].group)
        .collect();
    groups.sort_unstable();
    groups
        .into_iter()
        .enumerate()
        .map(|(p, group)| {
            let (chassis, configuration) = chassis_of(&mechs[p % mechs.len()])?;
            Ok(mercs_assets::mwm::Seat {
                group,
                chassis,
                configuration,
                label: format!("Pilot {p}"),
            })
        })
        .collect()
}

/// **The chassis a configuration chosen by code flies** (`--mech`, so a
/// joiner's slot and an AI bot's): the chassis table's for its three-letter
/// key, as a campaign's launch takes it (`mercs_session::launch::chassis_of`),
/// and the spawns' pairing only where the table has no row, the first by
/// chassis name. The spawns fly some configurations on another chassis too
/// (a scripted "Crippled Atlas" carries a Centurion's loadout), and the
/// first of those by name seated a Centurion's pilot in an Atlas. A scene's
/// own seats are not chosen here: they fly what the scene spawns. With the
/// configuration as the spawns name it; `None` where no spawn flies it.
#[must_use]
pub fn chosen_chassis(
    spawnable: &[mercs_assets::mission_runtime::SpawnableMech],
    configuration: &str,
) -> Option<(String, String)> {
    let paired = spawnable
        .iter()
        .find(|m| m.configuration.eq_ignore_ascii_case(configuration))?;
    let chassis = configuration
        .get(..3)
        .and_then(mercs_campaign::catalog::chassis_by_key)
        .map_or_else(
            || paired.chassis.clone(),
            |row| {
                row.stem
                    .chars()
                    .take(8)
                    .collect::<String>()
                    .to_ascii_lowercase()
            },
        );
    Some((chassis, paired.configuration.clone()))
}

/// **The last `bots` of `seats` named for the AI bots they seat** (ADR
/// 0269): `Bot 1`, `Bot 2`... in seat order, the label the seat's star
/// record carries (`MercNetMap::seat`) and the score board's name for it.
/// The bots are the last seats so that every pilot slot is its seat's index,
/// as a client's copy of the match takes it (it builds every seat of the
/// welcome as a pilot's and its own slot as that seat).
#[must_use]
pub fn ai_bot_seats(
    mut seats: Vec<mercs_assets::mwm::Seat>,
    bots: usize,
) -> Vec<mercs_assets::mwm::Seat> {
    let first = seats.len().saturating_sub(bots);
    for (b, seat) in seats[first..].iter_mut().enumerate() {
        seat.label = bot_name(b);
    }
    seats
}

/// **Bot `b`'s name** (ADR 0269): `Bot 1` for the first.
#[must_use]
pub fn bot_name(b: usize) -> String {
    format!("Bot {}", b + 1)
}

/// **The welcome's seats** ([`mercs_net::msg::ServerWelcome::seats`]) for
/// a match on a MercNet map assembled with `seats`.
#[must_use]
pub fn welcome_seats(seats: &[mercs_assets::mwm::Seat]) -> Vec<mercs_net::msg::WelcomeSeat> {
    seats
        .iter()
        .map(|s| mercs_net::msg::WelcomeSeat {
            group: s.group,
            chassis: s.chassis.clone(),
            configuration: s.configuration.clone(),
            label: s.label.clone(),
        })
        .collect()
}

/// The seats a welcome names, as `net_game::assemble_map` takes them.
#[must_use]
pub fn seats_of_welcome(seats: &[mercs_net::msg::WelcomeSeat]) -> Vec<mercs_assets::mwm::Seat> {
    seats
        .iter()
        .map(|s| mercs_assets::mwm::Seat {
            group: s.group,
            chassis: s.chassis.clone(),
            configuration: s.configuration.clone(),
            label: s.label.clone(),
        })
        .collect()
}

/// The archive's SHA-256, which the handshake compares.
#[must_use]
pub fn archive_hash(archive: &[u8]) -> Hash {
    mercs_net::identity::sha256(archive)
}

/// **A Custom ruleset from a file's bytes** (`mercs-server --rules custom
/// --rules-from <file>`; ADR 0143): a career save's rules (the player's
/// own, as the client's settings left them), or a ruleset's own bytes
/// (`save::encode_ruleset`, as a recorded flight keeps them). The welcome
/// carries it to every client, whose own rules never reach the match.
pub fn ruleset_from_bytes(bytes: &[u8]) -> Result<Ruleset, String> {
    match mercs_campaign::save::decode(bytes) {
        Ok(save) => Ok(save.ruleset),
        Err(as_save) => mercs_campaign::save::decode_ruleset(bytes).map_err(|as_rules| {
            format!("neither a career save ({as_save:?}) nor a ruleset ({as_rules:?})")
        }),
    }
}

/// A ruleset preset by name: `classic` or `enhanced`.
#[must_use]
pub fn ruleset_named(name: &str) -> Option<Ruleset> {
    match name.to_ascii_lowercase().as_str() {
        "classic" => Some(Ruleset::CLASSIC),
        "enhanced" => Some(Ruleset::ENHANCED),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_ruleset_reads_from_its_bytes_and_nothing_else_does() {
        let mut custom = Ruleset::ENHANCED;
        custom.rules.durability_scale = 2.0;
        assert_eq!(
            custom.rules.preset(),
            mercs_campaign::ruleset::Preset::Custom
        );
        let bytes = mercs_campaign::save::encode_ruleset(&custom);
        let read = ruleset_from_bytes(&bytes).expect("a ruleset's bytes");
        assert_eq!(read.rules, custom.rules);
        assert!(ruleset_from_bytes(b"not a ruleset").is_err());
    }
}
