//! Planet presentation for the missions built by the Instant Action page.

use std::collections::BTreeMap;

use mercs_campaign::career::Launch;
use mercs_dressing::biome::{self, Biome};
use mercs_formats::bwd::{self, WeatherRecord};
use mercs_terrain::classes::{self, GroundClass};

pub const WEATHER_LEVER: &str = "MERCS_INSTANT_ACTION_WEATHER";
pub const DRESSING_LEVER: &str = "MERCS_INSTANT_ACTION_DRESSING";

pub fn enabled(lever: &str) -> bool {
    !std::env::var(lever).is_ok_and(|value| {
        ["off", "original", "flown"]
            .iter()
            .any(|word| value.trim().eq_ignore_ascii_case(word))
    })
}

pub struct Planet {
    pub scene: String,
    pub class: Option<GroundClass>,
    seed: u32,
}

impl Planet {
    pub fn of(launch: Option<&Launch>, scene: &str, closure: &[(String, Vec<u8>)]) -> Option<Self> {
        let launch = launch?;
        let generated = launch.generated.as_ref()?;
        // The page's Mech has no roster identity. A career deploys only an
        // owned Mech assigned by that identity. Both fields survive replay.
        if launch.player.mech.identity.is_some()
            || !scene.eq_ignore_ascii_case(mercs_campaign::instant_action::SCENE)
        {
            return None;
        }
        let mut planets = closure.iter().filter_map(|(name, bytes)| {
            let name = name.to_ascii_lowercase();
            let stem = name.strip_suffix("plt1")?;
            bwd::parse_planet(bytes)?;
            Some(format!("{stem}scn1"))
        });
        let planet_scene = planets.next()?;
        if planets.any(|name| name != planet_scene) {
            return None;
        }
        let class = classes::world_floor(scene, closure.iter().map(|(name, _)| name.as_str()))
            .map(|(_, class)| class);
        Some(Self {
            scene: planet_scene,
            class,
            seed: generated.seed,
        })
    }

    pub fn biome(&self) -> Option<Biome> {
        match self.class? {
            GroundClass::Grass => Some(Biome::Grassland),
            GroundClass::Snow => Some(Biome::Ice),
            GroundClass::Sand => Some(Biome::Desert),
            GroundClass::Lava => Some(Biome::Rock),
            GroundClass::Dirt | GroundClass::Rock => biome::for_scene(&self.scene),
            GroundClass::Flat | GroundClass::Water => None,
        }
    }

    pub fn dressing_seed(&self) -> u64 {
        mercs_dressing::rng::mix(
            mercs_dressing::scatter::scene_seed(&self.scene) ^ u64::from(self.seed),
        )
    }

    pub fn falls(&self, resources: &BTreeMap<String, Vec<u8>>) -> Option<WeatherRecord> {
        let stem = self.scene.strip_suffix("scn1")?;
        let bytes = resources.get(&format!("{stem}wthr"))?;
        bwd::parse_weather(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
    use mercs_campaign::progression::ResourceSource;
    use mercs_campaign::ruleset::Ruleset;

    #[test]
    #[ignore = "needs the installed archive and its shell catalog (MERCS_PRJ)"]
    fn instant_action_planets_follow_the_launched_environment() {
        let Some(path) = std::env::var_os("MERCS_PRJ").map(std::path::PathBuf::from) else {
            println!("planet check skipped: set MERCS_PRJ");
            return;
        };
        let archive = mercs_shell::Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let catalog = archive.random_catalog().unwrap();
        let resources = mercs_assets::mission_runtime::bwd_resources(archive.bytes());
        let mut setup = Setup {
            player: vec!["tbr00std".into()],
            enemy: vec![EnemyPick::Random],
            mission: 0,
            difficulty: 0,
            planet: None,
            seed: 717_212,
        };
        for (name, scene, biome, fall) in [
            ("Woodstock", "bet1scn1", Biome::Grassland, None),
            ("Whittington", "iva1scn1", Biome::Ice, Some(2)),
            ("Glen Garry", "mcc1scn1", Biome::Desert, None),
        ] {
            setup.planet = Some(catalog.planets.iter().position(|p| p == name).unwrap());
            let mut previous_seed = None;
            for rules in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
                let mission =
                    instant_action::build(&setup, EnemySkill::Page, &archive, rules).unwrap();
                let mut launch = mercs_campaign::save::decode_launch(
                    &mercs_campaign::save::encode_launch(&mission.launch),
                )
                .unwrap();
                let mut overlay = resources.clone();
                overlay.extend(launch.generated.as_ref().unwrap().resources.clone());
                let closure = mercs_assets::mission_runtime::closure_of(&overlay, &launch.scene);
                let planet = Planet::of(Some(&launch), &launch.scene, &closure).unwrap();
                assert_eq!(planet.scene, scene);
                assert_eq!(planet.biome(), Some(biome));
                assert_eq!(planet.falls(&resources).map(|record| record.kind), fall);
                assert!(mercs_texgen::weather::for_scene(scene).is_some());
                if let Some(seed) = previous_seed {
                    assert_eq!(planet.dressing_seed(), seed);
                }
                previous_seed = Some(planet.dressing_seed());
                launch.player.mech.identity = Some(1);
                assert!(Planet::of(Some(&launch), &launch.scene, &closure).is_none());
            }
        }
    }

    #[test]
    #[ignore = "needs the installed archive and its shell catalogue (MERCS_PRJ)"]
    fn instant_action_buildings_have_visible_facades() {
        let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = mercs_shell::Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let resources = mercs_assets::mission_runtime::bwd_resources(archive.bytes());
        for seed in [5, 10] {
            let setup = Setup {
                player: vec!["tbr00std".into()],
                enemy: vec![EnemyPick::Random],
                mission: 0,
                difficulty: 0,
                planet: None,
                seed,
            };
            let mission =
                instant_action::build(&setup, EnemySkill::Page, &archive, Ruleset::ENHANCED)
                    .unwrap();
            let mut overlay = resources.clone();
            overlay.extend(mission.launch.generated.unwrap().resources);
            let closure =
                mercs_assets::mission_runtime::closure_of(&overlay, &mission.launch.scene);
            let w = mercs_app::world::assemble(archive.bytes(), &closure);
            let mut walls = 0;
            for ((name, key), range) in &w.placement_faces {
                if !matches!(name.as_str(), "CITY1" | "CITY2" | "TRANCITY") {
                    continue;
                }
                for face in &w.faces[range.clone()] {
                    let p = face.live_positions();
                    if p.iter().all(|v| (v.y - p[0].y).abs() < 1.) {
                        continue;
                    }
                    walls += 1;
                    let id = face
                        .image
                        .unwrap_or_else(|| panic!("{name}#{key} missing image"));
                    let material = w.image_names[id].as_deref().unwrap();
                    assert!(
                        !material.starts_with("ROOF"),
                        "{name}#{key} uses {material}"
                    );
                    let slot = w.bindings.resolve_registry_id(face.channel).unwrap();
                    assert_eq!(w.image_index[slot], Some(id));
                    for axis in [0, 1] {
                        assert!(
                            face.texels[..face.corners]
                                .iter()
                                .any(|uv| uv[axis] != face.texels[0][axis])
                        );
                    }
                }
            }
            assert!(walls >= 40, "seed {seed} has {walls} walls");
        }
    }

    #[test]
    #[ignore = "local Instant Action sheet review with MERCS_PRJ and shell catalog"]
    fn instant_action_sheet_review() {
        use crate::{sheet_collision, world_assets};
        use mercs_session::{flight_record, net_game, net_sheets, sheet_package};
        let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = mercs_shell::Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let bytes = archive.bytes();
        let preview = std::env::var_os(crate::bundled::IA_SHEETS.lever).is_some();
        let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
        let mut expected = std::collections::BTreeSet::from([
            "T_1ABTRA", "T_1ABTRB", "TL1LINEB", "TL1LINEC", "TL1STRPQ", "TL1STRPR", "TL1STRPS",
        ]);
        let mut city = false;
        for seed in [15152, 3248].into_iter().chain(1..=256) {
            if seed <= 256 && city && (!preview || expected.is_empty()) {
                break;
            }
            let setup = Setup {
                player: vec!["tbr00std".into()],
                enemy: vec![EnemyPick::Random],
                mission: 0,
                difficulty: 0,
                planet: None,
                seed,
            };
            let mission =
                instant_action::build(&setup, EnemySkill::Page, &archive, Ruleset::ENHANCED)
                    .unwrap();
            let settings = net_game::MatchSettings::new(mission.launch);
            let launch = &settings.launch;
            let mut overlay = resources.clone();
            overlay.extend(launch.generated.as_ref().unwrap().resources.clone());
            let closure = mercs_assets::mission_runtime::closure_of(&overlay, &launch.scene);
            let planet = Planet::of(Some(launch), &launch.scene, &closure).unwrap();
            let class = planet.class.unwrap();
            let on_map = net_sheets::sheets_placed(bytes, &closure);
            let has_city = closure.iter().any(|(n, _)| {
                matches!(
                    n.to_ascii_lowercase().as_str(),
                    "city1" | "city2" | "trancity"
                )
            });
            if seed <= 256
                && (city || !has_city)
                && (!preview || !expected.iter().any(|p| on_map.contains_key(*p)))
            {
                continue;
            }
            if seed > 256 {
                assert_eq!(class.name(), if seed == 15152 { "snow" } else { "dirt" });
            }
            let mut server = net_game::assemble(bytes, &settings).unwrap();
            if has_city {
                let request =
                    crate::dressing::urban::generated(&launch.scene, &server.world).unwrap();
                let props = request.placements(&[]);
                let (roofs, _) = request.roof_placements(None);
                println!(
                    "city seed {seed}: {} props and {} roof pieces",
                    props.len(),
                    roofs.len()
                );
                assert!(!props.is_empty());
                city |= !roofs.is_empty();
            }
            if seed <= 256 && !preview {
                continue;
            }
            world_assets::for_flight(&launch.scene, false, Some(class));
            let dirs = world_assets::package_dirs(&[]);
            assert_eq!(dirs.len(), if preview { 11 } else { 4 });
            let (sheets, _) = sheet_package::read_sheets(&dirs);
            assert_eq!(sheets.len(), dirs.len());
            assert!(
                net_sheets::install_sheets(bytes, &settings, &mut server, &[])
                    .records
                    .is_empty()
            );
            let installed = net_sheets::install_sheets(bytes, &settings, &mut server, &sheets);
            println!("seed {seed} {} {:?}", class.name(), installed.report);
            if seed > 256 {
                assert_eq!(
                    installed
                        .records
                        .iter()
                        .filter(|r| r.poly.contains("MESA"))
                        .count(),
                    4
                );
            }
            for r in &installed.records {
                expected.remove(r.poly.as_str());
            }
            let pins: Vec<_> = installed
                .records
                .iter()
                .map(|r| flight_record::RecordedSheet::of(r, installed.chunk_triangles))
                .collect();
            let decoded = net_game::MatchSettings::decode(&settings.encode()).unwrap();
            let mut prediction = net_game::assemble(bytes, &decoded).unwrap();
            sheet_collision::pin(Some(pins));
            let replay = sheet_collision::for_flight(
                bytes,
                &prediction.closure,
                &prediction.world,
                &mut prediction.session.runtime,
                true,
                true,
            )
            .unwrap();
            sheet_collision::pin(None);
            let draw = world_assets::SheetDraw::of_flight(true, false, replay.colliding());
            let rendered =
                world_assets::pair(bytes, &prediction.closure, &prediction.world, &draw, &dirs);
            assert_eq!(
                rendered.substitutes.len(),
                installed
                    .records
                    .iter()
                    .map(|r| r.placements)
                    .sum::<usize>(),
                "{:?}",
                rendered.report
            );
            for _ in 0..120 {
                let _ = server.session.step(&Default::default());
                let _ = prediction.session.step(&Default::default());
            }
            let hash = flight_record::state_hash(&server.session.runtime);
            assert_eq!(hash, flight_record::state_hash(&prediction.session.runtime));
            println!(
                "seed {seed} matched {hash:#x} at 120 ticks, {} drawn",
                rendered.substitutes.len()
            );
            world_assets::for_flight(&launch.scene, true, Some(class));
            assert!(world_assets::package_dirs(&[]).is_empty());
        }
        assert!(city);
        if preview {
            assert!(expected.is_empty(), "{expected:?}");
        }
    }
}
