//! Same layout compiler for the dedicated host, graphical client and bots.
use mercs_addons::Arena;
use mercs_assets::mwm::MercNetMap;
use mercs_net::msg::Hash;

pub(super) fn build(
    id: &str,
    layout: &Arena,
    base: MercNetMap,
    template: Hash,
    profile: Hash,
    archive: &[u8],
) -> Result<(MercNetMap, Hash), String> {
    let mut areas = Vec::new();
    if layout.team() {
        // The two mission tables bind the opposing compound, not the nav.
        for (name, &[x, z]) in ["bas1are3", "bas1are2"].into_iter().zip(&layout.objectives) {
            areas.push((name, x * 100, z * 100));
        }
    }
    for area in &layout.scenery {
        let [x, z] = area.at;
        areas.push((area.area.as_str(), x * 100, z * 100));
    }
    let world = mercs_campaign::random_contract::arena_world(areas);
    let map = base.arena(id, &layout.title, world, &layout.starts, &layout.objectives)?;
    map.check_arena_resources(archive)?;
    let mut identity = b"OpenMercs arena v1\0".to_vec();
    identity.extend(map.id.as_bytes());
    identity.extend(template);
    identity.extend(profile);
    Ok((map, mercs_net::identity::sha256(&identity)))
}

#[test]
#[ignore = "needs MW2.PRJ and Missions; set MERCS_PRJ"]
fn crosswind_replays_both_modes() {
    use mercs_addons::{Package, Resolved};
    use mercs_app::input::ActionState;
    use mercs_campaign::ruleset::Ruleset;
    use mercs_session::{flight_record::state_hash, net_game};
    use mercs_sim::mission::{Requirement, kind};
    use std::path::Path;
    let prj = std::env::var("MERCS_PRJ").unwrap();
    let path = Path::new(&prj);
    let bytes = std::fs::read(path).unwrap();
    let package = Package::open(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/crosswind"),
    )
    .unwrap();
    let profile = Resolved::resolve(vec![package]).unwrap();
    assert_eq!(profile.maps().len(), 2);
    assert_ne!(profile.gameplay_digest(), [0; 32]);
    assert!(
        crate::resolve_map(
            Path::new("missing/MW2.PRJ"),
            "ZCWF",
            &Resolved::default(),
            Some(&bytes)
        )
        .is_err()
    );
    for (id, team) in [("zcwf", false), ("zcwt", true)] {
        let (map, hash) = crate::resolve_map(path, id, &profile, Some(&bytes)).unwrap();
        let (other, other_hash) =
            crate::resolve_map(path, &map.id, &profile, Some(&bytes)).unwrap();
        assert_eq!(hash, other_hash);
        assert_eq!(map.archive, other.archive);
        assert_ne!(
            hash,
            crate::local_map(path, if team { "BAS1" } else { "FRE2" })
                .unwrap()
                .1
        );
        assert_eq!(map.free_for_all(), !team);
        assert_eq!(map.starts().len(), if team { 2 } else { 8 });
        let mechs = ["cat00std".to_owned()];
        let seated = crate::launch::map_seats(
            &bytes,
            &map,
            Some("2"),
            if team { 0 } else { 2 },
            &mechs,
            team,
        )
        .unwrap();
        let settings = crate::match_settings(&bytes, &map.scene(), &mechs[0], Ruleset::ENHANCED)
            .unwrap()
            .with_options(mercs_sim::match_options::MatchOptions {
                team_game: team,
                ..Default::default()
            });
        let play = |map: &MercNetMap| {
            let mut built =
                net_game::assemble_match(&bytes, &settings, map, &seated.seats, &seated.bots)
                    .unwrap();
            let session = &mut built.session;
            assert_eq!(session.runtime.team_game(), team);
            assert!(session.runtime.relief_active());
            assert!(
                built
                    .closure
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case("mesa1"))
            );
            assert_eq!(session.runtime.bots.len(), seated.bots.len());
            let layout = &profile.maps()[&map.id];
            for (pilot, [x, z, _]) in session.runtime.pilots.iter().zip(&layout.starts) {
                assert_eq!(
                    (pilot.mech.position.x as i32, pilot.mech.position.z as i32),
                    (x * 100, -z * 100)
                );
            }
            for _ in 0..181 {
                session.step_pilots(&[ActionState::default(); 2]);
            }
            let runtime = &session.runtime;
            if team {
                for group in 0..2 {
                    let index = runtime
                        .mission
                        .spec
                        .stars
                        .iter()
                        .position(|s| s.group_index == group)
                        .unwrap();
                    let goal = runtime.mission.spec.stars[index]
                        .objectives
                        .iter()
                        .position(|o| {
                            o.requirement == Requirement::Mandatory
                                && o.kind_mask & kind::ALL_TARGETS_PASS != 0
                        })
                        .unwrap();
                    assert!(!runtime.bound[index][goal].handles().is_empty());
                }
            }
            state_hash(runtime)
        };
        // Client prediction uses assemble_map with the same welcome seats.
        let predicted = net_game::assemble_map(&bytes, &settings, &other, &seated.seats).unwrap();
        assert!(predicted.session.runtime.relief_active());
        assert_eq!(predicted.session.runtime.team_game(), team);
        drop(predicted);
        let first = play(&map);
        assert_eq!(first, play(&other));
        eprintln!("{id} 181 ticks {first:016x}");
    }
}
