//! Archive-backed support checks and bounded visual review instruments.
use super::*;
use mercs_app::runner::Simulation;

fn mission() -> crate::Client {
    let scene = std::env::var("MERCS_DRESSING_SCENE").unwrap_or_else(|_| "lut4scn1".into());
    mission_on(&scene)
}

fn mission_on(scene: &str) -> crate::Client {
    let path = std::env::var("MERCS_PRJ").expect("explicit archive");
    let bytes = std::fs::read(&path).expect("archive reads");
    // These instruments review the meadow placed over the map (ADR 0201):
    // a grassland's foliage round the eye (ADR 0209), which holds the
    // meadow's grass and shrub layers off, only when the run asks for it
    // (`MERCS_FOLIAGE=on`); held off here whatever the client's default.
    let mut env = crate::test_switches::Environment::hold();
    if std::env::var_os(mercs_dressing::foliage::LEVER).is_none() {
        env.set(mercs_dressing::foliage::LEVER, "off");
    }
    crate::build_mission(
        &bytes,
        &path,
        &[scene.to_owned()],
        Some("catapult".into()),
        None,
        crate::audio::SoundHost::null(&bytes),
    )
    .expect("mission builds")
    .client
}

#[test]
#[ignore = "archive CPU check: explicit MERCS_PRJ, dressing wait/on and relief state"]
fn actual_raised_ground_support_matches_drawn_geometry() {
    let client = mission();
    let dressing = client.dressing.as_ref().expect("dressing enabled");
    let built = dressing.built().expect("MERCS_DRESSING_WAIT=1");
    assert!(!built.copies.is_empty(), "positive placement control");
    if let Some(assets) = &client.world_assets {
        if assets.substitutes.iter().any(|s| s.package.sheet) {
            let fallback =
                crate::resident_world::ResidentWorld::of(&client.world, &client.reach, None);
            assert!(
                !dressing.supported_by(&fallback),
                "archive upload fallback must disable mismatched prop support"
            );
            let remade = fallback.with_assets(&client.world, assets.clone());
            assert!(
                dressing.supported_by(&remade),
                "full remade upload must retain props"
            );
        }
    }
    let mut masks = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let ground =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut masks);
    let floor = |x: f64, z: f64| {
        client
            .runtime
            .support
            .relief()
            .and_then(|f| f.height_at(x as f32, z as f32))
            .map_or(0.0, f64::from)
    };
    let mut raised = 0;
    let mut max_error = 0.0_f64;
    // The roof tiers (RULE 82, ADR 0108) stand on their roofs, not on this
    // ground: `roof_tiers::` checks them standing at their tops. The roof
    // props (shipped and on since ADR 0173) stand on their roofs too: each
    // is checked over the least roof dressed instead.
    let tiers = super::urban::tier_kinds();
    let street = |c: &Standing| built.street.props.get(&c.prop);
    let mut on_roofs = 0;
    // A city tree stands on its planter's soil, `SOIL` over the planter's
    // place on the ground; so does the shrub of a planter the planting gives
    // no tree, or its succulents, off its middle on the same soil (the
    // desert city's half, ADR 0180 as amended).
    let centres: Vec<[f64; 2]> = built
        .copies
        .iter()
        .filter(|c| street(c).is_some_and(|s| s.style == super::urban::Style::Planter))
        .map(|c| [c.at[0], c.at[2]])
        .collect();
    let planters: std::collections::HashSet<(u64, u64)> = centres
        .iter()
        .map(|c| (c[0].to_bits(), c[1].to_bits()))
        .collect();
    let mut sown = std::collections::HashSet::new();
    let mut succulents = 0;
    for copy in built
        .copies
        .iter()
        .filter(|c| !tiers.contains(&built.props[c.prop as usize].name.as_str()))
    {
        if street(copy).is_some_and(|s| s.roof) {
            on_roofs += 1;
            assert!(
                copy.at[1] >= mercs_dressing::roofs::LEAST_DRESSED_HEIGHT - 1.0,
                "a roof prop of {} at {:?} under the least roof dressed",
                built.props[copy.prop as usize].name,
                copy.at
            );
            continue;
        }
        // A succulent's planter: the one whose soil (1.42 m square) it is on.
        let succulent = built.props[copy.prop as usize]
            .name
            .starts_with("succulent_");
        let planter = if street(copy).is_some() {
            None
        } else if planters.contains(&(copy.at[0].to_bits(), copy.at[2].to_bits())) {
            Some([copy.at[0], copy.at[2]])
        } else if succulent {
            let near = centres
                .iter()
                .find(|c| (c[0] - copy.at[0]).abs() <= 71.0 && (c[1] - copy.at[2]).abs() <= 71.0)
                .copied();
            assert!(near.is_some(), "a succulent at {:?} in no planter", copy.at);
            succulents += 1;
            near
        } else {
            None
        };
        let (soil, at) = if let Some(at) = planter {
            sown.insert((at[0].to_bits(), at[1].to_bits()));
            (super::urban::SOIL, at)
        } else {
            (0.0, [copy.at[0], copy.at[2]])
        };
        let contact = ground.at(&floor, at[0], at[1]);
        max_error = max_error.max((contact.height + soil - copy.at[1]).abs());
        if contact.sheet && contact.height > 100.0 {
            raised += 1;
        }
        assert!(contact.normal[1] >= 0.8660254037844386);
    }
    let planted = sown.len();
    println!(
        "D3B_SUPPORT scene={} copies={} original_triangles={} full_remade_triangles={} raised={} max_error_units={max_error} on_roofs={on_roofs} planters={} planted={planted} succulents={succulents}",
        dressing.scene,
        built.copies.len(),
        ground.original,
        ground.remade,
        raised,
        planters.len()
    );
    assert_eq!(
        planted,
        planters.len(),
        "a city tree, a shrub or succulents in every planter"
    );
    assert!(
        max_error < 0.25,
        "support must match actual drawn plane, including rounded relief tiles"
    );
    if dressing.scene == "lut4scn1" {
        assert!(
            raised > 100,
            "the previously bare raised valley must receive props"
        );
    }
    if dressing.scene == "sig2scn1"
        && client.runtime.support.relief().is_some()
        && client.world_assets.is_some()
    {
        assert!(ground.remade > 0, "full remade sheet support must activate");
    }
}

#[test]
#[ignore = "bounded GPU archive review: explicit levers and fresh MERCS_RENDER_OUT"]
fn actual_prop_views() {
    let _watchdog = super::tests::watchdog("actual_prop_views");
    let mut client = mission();
    // Finish the intro gate, as ordinary selftests do, before evaluating light.
    for _ in 0..1800 {
        client.step(&mercs_app::input::ActionState::default());
    }
    let dressing = client.dressing.as_ref().expect("dressing on");
    let built = dressing.built().expect("ready");
    let player = client.runtime.pilots[0].mech.position;
    let closest = |layer: usize, raised: bool| {
        built
            .copies
            .iter()
            .filter(|p| built.props[p.prop as usize].layer == layer && (!raised || p.at[1] > 100.0))
            .min_by(|a, b| {
                let distance = |p: &Standing| {
                    (p.at[0] - f64::from(player.x)).hypot(p.at[2] - f64::from(player.z))
                };
                distance(a).total_cmp(&distance(b))
            })
            .copied()
    };
    let tree = closest(0, dressing.scene == "lut4scn1")
        .or_else(|| closest(0, false))
        .expect("tree positive control");
    let grass = closest(2, dressing.scene == "lut4scn1")
        .or_else(|| closest(2, false))
        .expect("grass positive control");
    let folder = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").expect("fresh output"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut device = Hardware::headless(1920, 1080).expect("device");
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade {
        remade.upload(&mut device).unwrap();
    }
    client.resident_world = crate::resident_world::upload(
        &client.world,
        &client.reach,
        client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO).as_ref(),
        client.world_assets.as_ref(),
        &crate::resident_world::actor_images::ActorImages::of(&client),
        &mut device,
    );
    client.hud_off = true;
    let mut masks = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let support =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut masks);
    let mut layer = mercs_render::raster::Framebuffer::new(1920, 1080);
    for (name, copy, distance, height) in [
        ("raised-tree", tree, 6000.0, 1400.0),
        ("grass-close", grass, 1600.0, 500.0),
    ] {
        let floor = |x: f64, z: f64| {
            client
                .runtime
                .support
                .relief()
                .and_then(|f| f.height_at(x as f32, z as f32))
                .map_or(0.0, f64::from)
        };
        let camera_ground = support.at(&floor, copy.at[0], copy.at[2] - distance).height;
        let eye = mercs_render::math::Vec3::new(
            copy.at[0] as f32,
            (copy.at[1].max(camera_ground) + height) as f32,
            (copy.at[2] - distance) as f32,
        );
        let target = mercs_render::math::Vec3::new(
            copy.at[0] as f32,
            (copy.at[1] + 200.0) as f32,
            copy.at[2] as f32,
        );
        client.review_camera = Some(mercs_render::camera::Placement::at(eye, target));
        crate::compose_hardware(
            &mut device,
            &client,
            crate::ViewMode::Chase,
            None,
            &mut layer,
        )
        .unwrap()
        .expect("drawn");
        let shot = device.read_back().unwrap();
        let counts = client.dressing.as_ref().unwrap().last.get();
        assert!(counts.0 > 0 && counts.1 > 0, "actual props drawn");
        assert!(counts.0 <= TRIANGLE_BUDGET);
        std::fs::write(
            folder.join(format!("{name}.png")),
            mercs_render::png::encode_rgba(shot.width, shot.height, &shot.colour),
        )
        .unwrap();
        println!(
            "D3B_VIEW {name} eye={eye:?} target={target:?} triangles={} copies={}",
            counts.0, counts.1
        );
    }
}
#[test]
#[ignore = "bounded GPU distance sweep: positive real prop library and two centre-coherent eyes"]
fn stereo_lod_distance_sweep() {
    use mercs_render::{math::Vec3, raster::Lighting, texture::SkyAnimation};
    let _watchdog = super::tests::watchdog("stereo_lod_distance_sweep");
    let scene = std::env::var("MERCS_DRESSING_SCENE").unwrap_or_else(|_| "bet1scn1".into());
    let biome = mercs_dressing::biome::for_scene(&scene).unwrap();
    let dressing = super::tests::review_dressing(biome, false);
    let mut built = {
        let mut state = dressing.state.lock().unwrap();
        let State::Ready(built) = std::mem::replace(&mut *state, State::Making) else {
            panic!("built")
        };
        Arc::try_unwrap(built).ok().unwrap()
    };
    let mut copy = *built
        .copies
        .iter()
        .find(|p| built.props[p.prop as usize].layer == 0)
        .unwrap();
    copy.at = [0.0; 3];
    copy.turn = [1.0, 0.0, 1.0];
    copy.phase = std::f32::consts::PI;
    let height = built.props[copy.prop as usize].height;
    let prop_name = built.props[copy.prop as usize].name.clone();
    built.copies = vec![copy];
    built.cells = vec![Cell {
        layer: 0,
        centre: [0.0; 2],
        low: -100.0,
        high: height + 100.0,
        copies: 0..1,
        padding: height,
        whole: false,
    }];
    *dressing.state.lock().unwrap() = State::Ready(Arc::new(built));
    let built = dressing.built().unwrap();
    let mut device = Hardware::headless(960, 960).expect("device");
    dressing.adopt(&mut device, true);
    let folder = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").expect("output"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut records = Vec::new();
    for (boundary, distance) in [50.0, 120.0, 300.0].into_iter().enumerate() {
        for (step, factor) in [0.84, 0.92, 1.0, 1.08, 1.16].into_iter().enumerate() {
            let distance = distance * factor * 100.0;
            let centre = [0.0, height * 0.5, -distance];
            // Labelled telephoto diagnostic: fixed apparent height lets the
            // owner inspect the transition instead of a handful of far pixels.
            let fov = (height * 1.35 / distance).atan() as f32;
            let mut coverage = None;
            for (name, side) in [("left", -3.2), ("right", 3.2)] {
                let eye = [side, centre[1], centre[2]];
                let frame = ResidentWorldFrame {
                    view_projection: Mat4::perspective(fov, 1.0, 30.0, 4_000_000.0).multiply(
                        Mat4::look_along(
                            Vec3::new(0.0, 0.0, 0.0),
                            Vec3::new(0.0, 0.0, 1.0),
                            Vec3::new(0.0, 1.0, 0.0),
                        ),
                    ),
                    eye: Vec3::new(eye[0] as f32, eye[1] as f32, eye[2] as f32),
                    lighting: Lighting {
                        ambient: 0.65,
                        ..Lighting::default()
                    },
                    fog: None,
                    far: f32::INFINITY,
                    backface: false,
                    sky: SkyAnimation::STILL,
                    floor_texels: None,
                };
                let chosen = select(&built, &[[0.0; 4]; 4], eye, centre, f64::INFINITY, 1.0);
                let signature: Vec<_> = chosen
                    .layers
                    .iter()
                    .flat_map(|layer| layer.iter())
                    .flat_map(|(mesh, instances)| {
                        instances.iter().map(move |i| {
                            (*mesh, i.colour[3].to_bits(), i.lod_right.map(f32::to_bits))
                        })
                    })
                    .collect();
                if let Some(previous) = &coverage {
                    assert_eq!(previous, &signature, "two-eye level/coverage basis");
                } else {
                    coverage = Some(signature);
                }
                assert_eq!(device.begin_frame([100, 130, 160, 255]), Ok(true));
                dressing.draw(&mut device, &frame, eye, centre, 600);
                device.frame_boundary();
                let shot = device.read_back().unwrap();
                let painted = shot
                    .colour
                    .iter()
                    .filter(|p| p[..3] != [100, 130, 160])
                    .count();
                assert!(painted > 100, "positive prop pixels");
                let filename = format!("lod{boundary}-{step}-{name}.png");
                std::fs::write(
                    folder.join(&filename),
                    mercs_render::png::encode_rgba(shot.width, shot.height, &shot.colour),
                )
                .unwrap();
                records.push(serde_json::json!({"file":filename,"prop":prop_name,"metres":distance/100.0,"fov_radians":fov,"eye":eye,"centre":centre,"triangles":chosen.triangles,"painted_pixels":painted}));
            }
        }
    }
    std::fs::write(
        folder.join("sweep.json"),
        serde_json::to_vec_pretty(&records).unwrap(),
    )
    .unwrap();
}

/// A deterministic reference patch chosen from the x1 candidate stream,
/// independent of the runtime multiplier. Its sampled footprint and camera
/// corridor are outside the entire exclusion falloff, 150-1000 m from spawn.
fn eligible_grass_patch(client: &crate::Client) -> ([f64; 3], [f64; 3], usize) {
    let mut inputs = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let ground =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut inputs);
    let area = scatter::mission_area(&inputs.markers, &inputs.spawns);
    let reference = Scatter::for_scene(
        "bet1scn1",
        &inputs,
        Settings {
            budget: scatter::Budget::UNLIMITED,
            ..Settings::default()
        },
    )
    .unwrap()
    .with_grass_multiplier(1.0)
    .place(&area, |_, _| 0.0);
    let mask = scatter::Mask::new(&inputs, &scatter::widened(&scatter::MaskRules::V1, 48.0));
    let mut cells: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    for p in reference.iter().filter(|p| p.layer == Layer::Grass) {
        *cells
            .entry((
                (p.position[0] / 5000.0).floor() as i64,
                (p.position[2] / 5000.0).floor() as i64,
            ))
            .or_default() += 1;
    }
    let player = client.runtime.pilots[0].mech.position;
    let mut eligible = Vec::new();
    for ((cx, cz), count) in cells {
        let x = (cx as f64 + 0.5) * 5000.0;
        let z = (cz as f64 + 0.5) * 5000.0;
        let distance = (x - f64::from(player.x)).hypot(z - f64::from(player.z));
        let clear = [-2500.0, 0.0, 2500.0].into_iter().all(|dx| {
            [-4500.0, -2500.0, 0.0, 2500.0]
                .into_iter()
                .all(|dz| mask.value(x + dx, z + dz) == 1.0)
        });
        if clear && (15000.0..=100000.0).contains(&distance) && count >= 12 {
            eligible.push((count, distance, x, z));
        }
    }
    assert!(!eligible.is_empty(), "positive fully eligible grass patch");
    eligible.sort_by_key(|p| p.0);
    let median = eligible[eligible.len() / 2].0;
    let &(count, _, x, z) = eligible
        .iter()
        .filter(|p| p.0 == median)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let floor = |x: f64, z: f64| {
        client
            .runtime
            .support
            .relief()
            .and_then(|f| f.height_at(x as f32, z as f32))
            .map_or(0.0, f64::from)
    };
    let centre = ground.at(&floor, x, z);
    assert!(!centre.sheet, "grass plain, not an authored raised sheet");
    let eye = [
        x,
        ground.at(&floor, x, z - 3000.0).height + 300.0,
        z - 3000.0,
    ];
    let target = [x, centre.height + 20.0, z];
    println!(
        "D3B_ELIGIBLE_PATCH eye={eye:?} target={target:?} baseline_cell_grass={count} candidates={} selection=median-cell-density mask_samples=12 mask_min=1",
        eligible.len()
    );
    (eye, target, count)
}

#[test]
#[ignore = "CPU archive density diagnosis: bet1, candidate and capped local/map counts"]
fn grass_density_budget_census() {
    let client = mission();
    assert_eq!(client.dressing.as_ref().unwrap().scene, "bet1scn1");
    let (eye, target, baseline) = eligible_grass_patch(&client);
    let mut inputs = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let _ground =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut inputs);
    let area = scatter::mission_area(&inputs.markers, &inputs.spawns);
    let local = |p: &Placement| {
        (p.position[0] - target[0]).abs() < 2500.0 && (p.position[2] - target[2]).abs() < 2500.0
    };
    let quadrant = |p: &Placement| {
        usize::from(p.position[0] > (area.min[0] + area.max[0]) * 0.5)
            + 2 * usize::from(p.position[2] > (area.min[1] + area.max[1]) * 0.5)
    };
    let mut rows = Vec::new();
    for multiplier in [1.0, 2.0, 4.0, 8.0] {
        let candidates = Scatter::for_scene(
            "bet1scn1",
            &inputs,
            Settings {
                budget: scatter::Budget::UNLIMITED,
                ..Settings::default()
            },
        )
        .unwrap()
        .with_grass_multiplier(multiplier)
        .place(&area, |_, _| 0.0);
        let mut grass: Vec<_> = candidates
            .iter()
            .filter(|p| p.layer == Layer::Grass)
            .collect();
        let map_candidates = grass.len();
        let local_candidates = grass.iter().filter(|p| local(p)).count();
        let mut candidate_quadrants = [0usize; 4];
        for p in &grass {
            candidate_quadrants[quadrant(p)] += 1;
        }
        grass.sort_by(|a, b| a.rank.total_cmp(&b.rank));
        grass.truncate(scatter::Budget::DEFAULT.of(Layer::Grass));
        let mut kept_quadrants = [0usize; 4];
        for p in &grass {
            kept_quadrants[quadrant(p)] += 1;
        }
        let local_kept = grass.iter().filter(|p| local(p)).count();
        println!(
            "D3B_DENSITY multiplier={multiplier} map_candidates={map_candidates} map_kept={} local_candidates={local_candidates} local_kept={local_kept} candidate_quadrants={candidate_quadrants:?} kept_quadrants={kept_quadrants:?}",
            grass.len()
        );
        rows.push(serde_json::json!({"multiplier":multiplier,"map_candidates":map_candidates,"map_kept":grass.len(),"local_candidates":local_candidates,"local_kept":local_kept,"candidate_quadrants":candidate_quadrants,"kept_quadrants":kept_quadrants}));
    }
    let folder = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("density-census.json"),serde_json::to_vec_pretty(&serde_json::json!({"eye":eye,"target":target,"baseline_cell_grass":baseline,"area_hectares":area.hectares(),"rows":rows})).unwrap()).unwrap();
}

#[test]
#[ignore = "bounded GPU same-camera eligible grass plain density review"]
fn actual_eligible_grass_density_view() {
    let _watchdog = super::tests::watchdog("actual_eligible_grass_density_view");
    let mut client = mission();
    assert_eq!(client.dressing.as_ref().unwrap().scene, "bet1scn1");
    let (eye, target, baseline) = eligible_grass_patch(&client);
    for _ in 0..1800 {
        client.step(&mercs_app::input::ActionState::default());
    }
    let built = client.dressing.as_ref().unwrap().built().unwrap();
    let local_grass = built
        .copies
        .iter()
        .filter(|p| {
            built.props[p.prop as usize].layer == 2
                && (p.at[0] - target[0]).abs() < 2500.0
                && (p.at[2] - target[2]).abs() < 2500.0
        })
        .count();
    assert!(local_grass > 0);
    let folder = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    let mut device = Hardware::headless(1920, 1080).unwrap();
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade {
        remade.upload(&mut device).unwrap();
    }
    client.resident_world = crate::resident_world::upload(
        &client.world,
        &client.reach,
        client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO).as_ref(),
        client.world_assets.as_ref(),
        &crate::resident_world::actor_images::ActorImages::of(&client),
        &mut device,
    );
    let v = |p: [f64; 3]| mercs_render::math::Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
    client.review_camera = Some(mercs_render::camera::Placement::at(v(eye), v(target)));
    client.hud_off = true;
    let mut layer = mercs_render::raster::Framebuffer::new(1920, 1080);
    crate::compose_hardware(
        &mut device,
        &client,
        crate::ViewMode::Chase,
        None,
        &mut layer,
    )
    .unwrap()
    .expect("drawn");
    let shot = device.read_back().unwrap();
    let (triangles, copies) = client.dressing.as_ref().unwrap().last.get();
    assert!(copies > 0 && triangles > 0 && triangles <= TRIANGLE_BUDGET);
    std::fs::write(
        folder.join("eligible-grass.png"),
        mercs_render::png::encode_rgba(shot.width, shot.height, &shot.colour),
    )
    .unwrap();
    std::fs::write(folder.join("density-view.json"),serde_json::to_vec_pretty(&serde_json::json!({"eye":eye,"target":target,"baseline_cell_grass":baseline,"local_grass":local_grass,"triangles":triangles,"copies":copies,"multiplier":grass_multiplier(Biome::Grassland)})).unwrap()).unwrap();
}

/// **N10: the larger tufts and shrubs on their ground.** Their places and
/// footprints are the scatter's; only their drawn size grows
/// ([`SCALE_LEVER`]), and a copy whose larger footprint fails the scatter's
/// support check keeps its library size. This samples eight points on
/// each copy's drawn rim and measures how far the ground there falls below
/// the plane the copy stands on (a rim floating) or rises over it (a rim
/// sunk, out of sight): the share of copies floating over 10 and 25 cm,
/// and the worst, on the mission's actual support (raised sheets, remade
/// sheets, relief), at the size the lever asks for. An instrument; the
/// reviewed size, `MERCS_DRESSING_SCALE=1`, is the control.
#[test]
#[ignore = "archive CPU census: explicit MERCS_PRJ, dressing wait/on and relief state"]
fn n10_larger_low_props_keep_their_rims_on_the_ground() {
    let client = mission();
    let dressing = client.dressing.as_ref().expect("dressing enabled");
    let built = dressing.built().expect("MERCS_DRESSING_WAIT=1");
    let mut masks = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let ground =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut masks);
    let floor = |x: f64, z: f64| {
        client
            .runtime
            .support
            .relief()
            .and_then(|f| f.height_at(x as f32, z as f32))
            .map_or(0.0, f64::from)
    };
    let drawn = low_scale();
    let relief = std::env::var("MERCS_RELIEF").unwrap_or_default();
    let mut rows = Vec::new();
    for (layer, name, factor) in [
        (layer_index(Layer::Grass), "grass", drawn[0]),
        (layer_index(Layer::Shrub), "shrub", drawn[1]),
    ] {
        let copies: Vec<_> = built
            .copies
            .iter()
            .filter(|c| built.props[c.prop as usize].layer == layer)
            .collect();
        assert!(!copies.is_empty(), "positive {name} control");
        let (mut over10, mut over25, mut worst) = (0usize, 0usize, 0.0f64);
        for c in &copies {
            // The copy's drawn rim: its footprint at the size it is drawn.
            let rim = c.reach;
            let n = c.up;
            let mut floating = 0.0f64;
            for k in 0..8 {
                let a = f64::from(k) * std::f64::consts::TAU / 8.0;
                let (dx, dz) = (rim * a.cos(), rim * a.sin());
                let plane = c.at[1] - (n[0] * dx + n[2] * dz) / n[1];
                let height = ground.at(&floor, c.at[0] + dx, c.at[2] + dz).height;
                floating = floating.max(plane - height);
            }
            over10 += usize::from(floating > 10.0);
            over25 += usize::from(floating > 25.0);
            worst = worst.max(floating);
        }
        println!(
            "N10_RIM scene={} relief={relief} layer={name} factor={factor} copies={} floating_over_10cm={over10} floating_over_25cm={over25} worst_units={worst:.1}",
            dressing.scene,
            copies.len(),
        );
        rows.push(serde_json::json!({"scene": dressing.scene, "relief": relief, "layer": name, "factor": factor, "copies": copies.len(), "floating_over_10cm": over10, "floating_over_25cm": over25, "worst_units": worst}));
    }
    if let Ok(out) = std::env::var("MERCS_RENDER_OUT") {
        let folder = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(format!(
                "rims-{}-{relief}-{}.json",
                dressing.scene, drawn[1]
            )),
            serde_json::to_vec_pretty(&rows).unwrap(),
        )
        .unwrap();
    }
}

/// **N21's cost census of the snags' two remedies**: on the mission's own
/// placement, the dead snags each eye has round it at each level (level 0,
/// 1, 2 and the card, as the morph picks them: 50, 120 and 300 m, each
/// copy's own size and jitter on them, out to the trees' 2.5 km) and what
/// they cost under N10's library, N21's kept branches and level 0 at every
/// level; with every prop's triangles a view at the eye that has the most
/// snags in reach, against the frame's budget. Eyes stand 9 m over every
/// snag-bearing 200 m square's nearest snag, and over each spawn. All
/// directions round the eye: no frustum, so an upper bound on one view.
#[test]
#[ignore = "archive CPU census: explicit MERCS_PRJ, dressing wait/on, scene and relief state"]
fn n21_snag_instances_and_triangles() {
    use mercs_dressing::props::{Form, Kind};
    // Snags are the burnt forest's (lut3, lut4 and lut6 carry them; the
    // grassland's bet1scn1, the suite's scene, has none), so the census
    // stands on a map that has them: `MERCS_SNAG_SCENE`, else lut4scn1,
    // whatever `MERCS_DRESSING_SCENE` says. The positive control below holds.
    let client =
        mission_on(&std::env::var("MERCS_SNAG_SCENE").unwrap_or_else(|_| "lut4scn1".into()));
    let dressing = client.dressing.as_ref().expect("dressing enabled");
    let built = dressing.built().expect("MERCS_DRESSING_WAIT=1");
    let biome = dressing.biome.expect("a scattered map's biome");
    let forms = [Form::Nested, Form::NestedKept, Form::NestedFull];
    // Each snag prop's triangles a level (the card as level 3) per form.
    let tris: Vec<HashMap<String, [u64; 4]>> = forms
        .iter()
        .map(|&form| {
            mercs_dressing::props::biome_props_form(LIBRARY_SEED, biome, form)
                .into_iter()
                .filter(|p| p.kind == Kind::Snag)
                .map(|p| {
                    let t = |l: usize| u64::from(p.triangles(l));
                    (p.name.clone(), [t(0), t(1), t(2), 2])
                })
                .collect()
        })
        .collect();
    let snags: Vec<&Standing> = built
        .copies
        .iter()
        .filter(|c| tris[0].contains_key(&built.props[c.prop as usize].name))
        .collect();
    let trees = layer_index(Layer::Tree);
    let reaches = REACHES[trees];
    // One eye's snags at each level, and their triangles in each form.
    let at_eye = |eye: [f64; 3]| -> ([u64; 4], [u64; 3]) {
        let (mut levels, mut cost) = ([0u64; 4], [0u64; 3]);
        for c in &snags {
            let v = [c.at[0] - eye[0], c.at[1] - eye[1], c.at[2] - eye[2]];
            let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if d > reaches.reach * 100.0 {
                continue;
            }
            let at = d / (100.0 * f64::from(c.turn[2]).max(0.25));
            let name = &built.props[c.prop as usize].name;
            // A card band draws both its levels, in complementary blocks.
            for (level, _, _) in morph_levels(at, reaches.levels, c.phase)
                .into_iter()
                .flatten()
            {
                levels[level] += 1;
                for (f, t) in tris.iter().enumerate() {
                    cost[f] += t[name][level];
                }
            }
        }
        (levels, cost)
    };
    let mut eyes: Vec<([f64; 3], &str)> = Vec::new();
    let mut squares: BTreeMap<(i64, i64), &Standing> = BTreeMap::new();
    for c in &snags {
        squares
            .entry((
                (c.at[0] / 20_000.0).floor() as i64,
                (c.at[2] / 20_000.0).floor() as i64,
            ))
            .or_insert(c);
    }
    for c in squares.values() {
        eyes.push(([c.at[0], c.at[1] + 900.0, c.at[2] - 300.0], "square"));
    }
    let inputs = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    for s in &inputs.spawns {
        let floor = client
            .runtime
            .support
            .relief()
            .and_then(|f| f.height_at(s[0] as f32, s[1] as f32))
            .map_or(0.0, f64::from);
        eyes.push(([s[0], floor + 900.0, s[1]], "spawn"));
    }
    let mut rows = Vec::new();
    let (mut most, mut most_eye) = (0u64, None);
    let mut sums = [[0u64; 3]; 2];
    let mut worst = [[0u64; 3]; 2];
    let mut counted = [0u64; 2];
    for (eye, what) in &eyes {
        let (levels, cost) = at_eye(*eye);
        let k = usize::from(*what == "spawn");
        counted[k] += 1;
        for f in 0..3 {
            sums[k][f] += cost[f];
            worst[k][f] = worst[k][f].max(cost[f]);
        }
        let mesh_levels = levels[0] + levels[1] + levels[2];
        if mesh_levels > most {
            most = mesh_levels;
            most_eye = Some(*eye);
        }
        rows.push(serde_json::json!({"eye": eye, "what": what, "levels": levels, "triangles": {"n10": cost[0], "kept": cost[1], "full": cost[2]}}));
    }
    // Every prop's triangles a view at the eye with the most snags in mesh
    // reach, in the library the flight drew.
    let all = most_eye.map(|eye| select(&built, &[[0.0; 4]; 4], eye, eye, f64::INFINITY, 1.0));
    let mean = |k: usize, f: usize| sums[k][f] as f64 / counted[k].max(1) as f64;
    let relief = std::env::var("MERCS_RELIEF").unwrap_or_default();
    println!(
        "N21_SNAGS scene={} biome={} relief={relief} snags={} of {} copies; squares {} eyes: snag triangles mean n10 {:.0} kept {:.0} full {:.0}, worst n10 {} kept {} full {}; spawns {}: mean n10 {:.0} kept {:.0} full {:.0}, worst n10 {} kept {} full {}",
        dressing.scene,
        biome.name(),
        snags.len(),
        built.copies.len(),
        counted[0],
        mean(0, 0),
        mean(0, 1),
        mean(0, 2),
        worst[0][0],
        worst[0][1],
        worst[0][2],
        counted[1],
        mean(1, 0),
        mean(1, 1),
        mean(1, 2),
        worst[1][0],
        worst[1][1],
        worst[1][2],
    );
    if let (Some(eye), Some(all)) = (most_eye, &all) {
        let (levels, cost) = at_eye(eye);
        println!(
            "N21_SNAGS_DENSEST eye={eye:?} snags at level 0/1/2/card {levels:?} triangles n10 {} kept {} full {}; every prop of the flight's library {} triangles over {} copies, budget {TRIANGLE_BUDGET} a view",
            cost[0], cost[1], cost[2], all.triangles, all.copies
        );
    }
    let folder =
        std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").expect("an output folder"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(format!("snags-{}-{relief}.json", dressing.scene)),
        serde_json::to_vec_pretty(&serde_json::json!({
            "scene": dressing.scene,
            "biome": biome.name(),
            "relief": relief,
            "snags": snags.len(),
            "copies": built.copies.len(),
            "triangles_per_level": {"n10": &tris[0], "kept": &tris[1], "full": &tris[2]},
            "squares": {"eyes": counted[0], "mean": [mean(0, 0), mean(0, 1), mean(0, 2)], "worst": worst[0]},
            "spawns": {"eyes": counted[1], "mean": [mean(1, 0), mean(1, 1), mean(1, 2)], "worst": worst[1]},
            "densest": most_eye.map(|eye| {
                let (levels, cost) = at_eye(eye);
                serde_json::json!({"eye": eye, "levels": levels, "triangles": cost, "all_props_triangles": all.as_ref().map(|a| a.triangles), "all_props_copies": all.as_ref().map(|a| a.copies)})
            }),
            "budget": TRIANGLE_BUDGET,
            "rows": rows,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        !snags.is_empty(),
        "positive control: the scene places snags"
    );
}

/// **The set pieces and the tumbleweeds as the client draws them** (item
/// 11, ADR 0201): on `MERCS_DRESSING_SCENE`, the copy of each set piece
/// nearest the player seen from a little off and up, and the tumbleweed
/// nearest it, each written as `<recipe>.png` under `MERCS_RENDER_OUT` (a
/// map with none of a piece writes none of it).
#[test]
#[ignore = "bounded GPU archive review: explicit levers and fresh MERCS_RENDER_OUT"]
fn set_piece_views() {
    let _watchdog = super::tests::watchdog("set_piece_views");
    let mut client = mission();
    for _ in 0..1800 {
        client.step(&mercs_app::input::ActionState::default());
    }
    let dressing = client.dressing.as_ref().expect("dressing on");
    let built = dressing.built().expect("ready");
    let player = client.runtime.pilots[0].mech.position;
    let from_player =
        |at: [f64; 3]| (at[0] - f64::from(player.x)).hypot(at[2] - f64::from(player.z));
    let mut views: Vec<(String, [f64; 3], f64, f64)> = Vec::new();
    // `MERCS_REVIEW_PIECES=<recipe>:<distance>:<height>,...` (world units)
    // views other recipes, the grassland's cover among them, each written
    // as `<recipe>-<distance>-<height>.png`.
    let asked: Option<Vec<(String, f64, f64)>> =
        std::env::var("MERCS_REVIEW_PIECES").ok().map(|v| {
            v.split(',')
                .filter_map(|e| {
                    let mut p = e.split(':');
                    Some((
                        p.next()?.trim().to_owned(),
                        p.next()?.trim().parse().ok()?,
                        p.next()?.trim().parse().ok()?,
                    ))
                })
                .collect()
        });
    let wanted: Vec<(String, f64, f64)> = asked.clone().unwrap_or_else(|| {
        [
            ("rock_outcrop", 3_000.0, 800.0),
            ("log_fallen", 2_000.0, 500.0),
            ("stump_burnt", 1_600.0, 450.0),
            ("ice_shard", 1_800.0, 500.0),
            // The ice's shard clusters (generator version 5).
            ("ice_cluster", 1_800.0, 500.0),
            ("bones_ribcage", 1_800.0, 500.0),
            ("brush_desert", 1_200.0, 350.0),
        ]
        .into_iter()
        .map(|(r, d, h)| (r.to_owned(), d, h))
        .collect()
    });
    for (recipe, distance, height) in wanted {
        let recipe = recipe.as_str();
        let nearest = built
            .copies
            .iter()
            .filter(|c| built.props[c.prop as usize].name.starts_with(recipe))
            .min_by(|a, b| from_player(a.at).total_cmp(&from_player(b.at)));
        let count = built
            .copies
            .iter()
            .filter(|c| built.props[c.prop as usize].name.starts_with(recipe))
            .count();
        println!(
            "SET_PIECE {recipe}: {count} on the map, the nearest {:.0} m from the player",
            nearest.map_or(f64::NAN, |c| from_player(c.at) / 100.0)
        );
        if let Some(c) = nearest {
            println!(
                "SET_PIECE_NEAREST {recipe} at=({:.0}, {:.0}, {:.0}) paint={:?}",
                c.at[0], c.at[1], c.at[2], c.paint
            );
            let name = if asked.is_some() {
                format!("{recipe}-{distance:.0}-{height:.0}")
            } else {
                recipe.to_owned()
            };
            views.push((name, c.at, distance, height));
        }
    }
    let mut census = std::collections::BTreeMap::<&str, usize>::new();
    for c in &built.copies {
        let name = built.props[c.prop as usize].name.as_str();
        let base = name
            .trim_end_matches(|ch: char| ch.is_ascii_digit())
            .trim_end_matches('_');
        *census.entry(base).or_default() += 1;
    }
    println!("SET_PIECE_CENSUS {census:?}");
    if let Some(weeds) = &built.tumbleweeds {
        let nearest = weeds.places().into_iter().min_by(|a, b| {
            from_player([a[0], 0.0, a[1]]).total_cmp(&from_player([b[0], 0.0, b[1]]))
        });
        println!("SET_PIECE tumbleweed: {} rolling", weeds.len());
        if let Some([x, z]) = nearest {
            views.push(("tumbleweed".to_owned(), [x, f64::NAN, z], 900.0, 250.0));
        }
    }
    // A map with none (the grassland's, as the archive suite's bet1scn1)
    // writes none, as the doc says; the census above still printed.
    if views.is_empty() {
        println!(
            "SET_PIECE none on this map: nothing to view (a rock, ice, desert or burnt forest map has them)"
        );
        return;
    }
    let folder = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").expect("fresh output"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut device = Hardware::headless(1920, 1080).expect("device");
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade {
        remade.upload(&mut device).unwrap();
    }
    client.resident_world = crate::resident_world::upload(
        &client.world,
        &client.reach,
        client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO).as_ref(),
        client.world_assets.as_ref(),
        &crate::resident_world::actor_images::ActorImages::of(&client),
        &mut device,
    );
    client.hud_off = true;
    let mut masks = mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
    let support =
        support::Ground::from_world(&client.world, client.world_assets.as_deref(), &mut masks);
    let mut layer = mercs_render::raster::Framebuffer::new(1920, 1080);
    let floor = |x: f64, z: f64| {
        client
            .runtime
            .support
            .relief()
            .and_then(|f| f.height_at(x as f32, z as f32))
            .map_or(0.0, f64::from)
    };
    let cameras: Vec<_> = views
        .into_iter()
        .map(|(name, at, distance, height)| {
            let foot = if at[1].is_nan() {
                support.at(&floor, at[0], at[2]).height
            } else {
                at[1]
            };
            let camera_ground = support.at(&floor, at[0], at[2] - distance).height;
            let eye = mercs_render::math::Vec3::new(
                at[0] as f32,
                (foot.max(camera_ground) + height) as f32,
                (at[2] - distance) as f32,
            );
            let target =
                mercs_render::math::Vec3::new(at[0] as f32, (foot + 120.0) as f32, at[2] as f32);
            (name, eye, target)
        })
        .collect();
    for (name, eye, target) in cameras {
        client.review_camera = Some(mercs_render::camera::Placement::at(eye, target));
        crate::compose_hardware(
            &mut device,
            &client,
            crate::ViewMode::Chase,
            None,
            &mut layer,
        )
        .unwrap()
        .expect("drawn");
        let shot = device.read_back().unwrap();
        let counts = client.dressing.as_ref().unwrap().last.get();
        assert!(counts.0 > 0 && counts.1 > 0, "actual props drawn");
        std::fs::write(
            folder.join(format!("{name}.png")),
            mercs_render::png::encode_rgba(shot.width, shot.height, &shot.colour),
        )
        .unwrap();
        println!(
            "SET_PIECE_VIEW {name} eye={eye:?} target={target:?} triangles={} copies={}",
            counts.0, counts.1
        );
        // `MERCS_REVIEW_FRAMES=<n>`: the same view through n tenths of a
        // second of the presentation's time (the wind and the gusts moving,
        // the simulation still), as `<name>-f<k>.png`, for a GIF.
        let frames = std::env::var("MERCS_REVIEW_FRAMES")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(0);
        for k in 0..frames {
            client.dressing.as_ref().unwrap().present_at(Some(
                1_800.0 + f64::from(k) * super::STEPS_PER_SECOND / 10.0,
            ));
            crate::compose_hardware(
                &mut device,
                &client,
                crate::ViewMode::Chase,
                None,
                &mut layer,
            )
            .unwrap()
            .expect("drawn");
            let shot = device.read_back().unwrap();
            std::fs::write(
                folder.join(format!("{name}-f{k:02}.png")),
                mercs_render::png::encode_rgba(shot.width, shot.height, &shot.colour),
            )
            .unwrap();
        }
        client.dressing.as_ref().unwrap().present_at(None);
    }
}
