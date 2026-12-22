//! **The MercNet maps' ground follows the server's rules** (item 6 of the
//! next ten; the owner's answer to checklist 20: "I would still like to add
//! relief on the mercnet maps (relief present for enhanced servers, flat
//! for classic rules servers)").
//!
//! A net game's simulation runs on the match's ruleset, the server's and
//! the client's prediction alike (`mercs_net::msg::ServerWelcome::ruleset`,
//! `mercs-client`'s `net_play::rules`), and a ruleset's relief is on or off
//! with it: Enhanced's `GroundRelief::Detailed`, Classic's `Flat`. So once the
//! maps have floor rows, an Enhanced-rules server raises the ground on the
//! nine open maps and a Classic-rules one keeps the original's flat floor on
//! all thirteen. The arenas and the maze (`FAL1`, `FRE7`, `FRE8`, `FREA`)
//! stay flat under either: recipe 8 holds them flat (`FRE7` has no floor to
//! raise, and `FRE8` floors in asphalt, which takes none).
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test mercnet_relief -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::Ruleset;
use mercs_server::world_view;
use mercs_session::Session;

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match on MercNet map `id` for four pilots under `ruleset`, as
/// `mercs-server --map <id> --rules <...>` assembles it.
fn map(path: &str, bytes: &[u8], id: &str, ruleset: Ruleset) -> Session {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), id).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "cat00std", ruleset)
        .expect("the configuration");
    let seats =
        mercs_server::map_seats(bytes, &map, 4, &["cat00std".to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, &[])
        .expect("the match assembles")
        .session
}

/// The open maps, which take relief under Enhanced's rules.
const RAISED: [&str; 9] = [
    "BAS1", "BAS2", "BAS3", "BAS4", "FRE1", "FRE2", "FRE3", "FRE5", "FREB",
];

/// The arenas and the maze, flat under either ruleset.
const FLAT: [&str; 4] = ["FAL1", "FRE7", "FRE8", "FREA"];

/// The highest ground on rings of 1, 1.5 and 2 km round the first pilot's
/// start, 48 points each, world units above the floor plane.
fn highest_round_the_start(session: &Session) -> f32 {
    let field = world_view::relief_field(session).expect("the relief is on");
    let [cx, cz] = world_view::mech_centres(session)[0];
    let mut highest = 0.0f32;
    for radius in [100_000.0f32, 150_000.0, 200_000.0] {
        for k in 0..48 {
            let angle = k as f32 * std::f32::consts::TAU / 48.0;
            let (x, z) = (cx + radius * angle.cos(), cz + radius * angle.sin());
            if let Some(height) = field.height_at(x, z) {
                highest = highest.max(height.abs());
            }
        }
    }
    highest
}

/// **Enhanced raises the open maps; Classic keeps every map flat; the
/// arenas stay flat under both.** Under Enhanced's rules each of the nine
/// open maps has its relief under the match and ground more than 2 m off
/// the floor plane within 2 km of a start (the control that the field is
/// not flat everywhere); under Classic's none of the thirteen has any.
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn an_enhanced_server_raises_the_mercnet_maps_and_a_classic_one_keeps_them_flat() {
    let (path, bytes) = archive();
    for id in RAISED.iter().chain(FLAT.iter()) {
        let classic = map(&path, &bytes, id, Ruleset::CLASSIC);
        assert!(
            !classic.runtime.relief_active(),
            "{id}: a Classic-rules match has relief"
        );
        assert!(world_view::relief_field(&classic).is_none(), "{id}");

        let enhanced = map(&path, &bytes, id, Ruleset::ENHANCED);
        if FLAT.contains(id) {
            assert!(
                !enhanced.runtime.relief_active(),
                "{id}: an arena has relief under Enhanced's rules"
            );
            println!("{id}: flat under both rulesets");
            continue;
        }
        assert!(
            enhanced.runtime.relief_active(),
            "{id}: no relief under Enhanced's rules"
        );
        let field = world_view::relief_field(&enhanced).expect("the relief is on");
        let highest = highest_round_the_start(&enhanced);
        println!(
            "{id}: Enhanced's relief, bound {:.1} m, the highest ground within 2 km of a start {:.1} m; Classic flat",
            field.bound() / 100.0,
            highest / 100.0
        );
        assert!(
            highest > 200.0,
            "{id}: the ground within 2 km of a start stays under 2 m ({highest} units)"
        );
    }
}
