//! Archive/GPU acceptance of the real sheet path, with a per-phase watchdog.
use super::*;
use crate::hardware::Hardware;
use crate::resident_world::ResidentWorld;
use crate::test_switches::Environment;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use std::path::Path;

struct Watch(std::sync::mpsc::Sender<()>);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}
fn watch() -> Watch {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
            receive.recv_timeout(std::time::Duration::from_secs(120))
        {
            eprintln!("sheet LoD review exceeded 120s; aborting to release GPU");
            std::process::abort();
        }
    });
    Watch(send)
}
fn capture(client: &crate::Client, device: &mut Hardware, path: &Path) -> Framebuffer {
    let _watch = watch();
    assert_eq!(device.begin_frame(client.background), Ok(true));
    let size = device.size();
    let placement = client.placement(ViewMode::Chase);
    let eyes =
        crate::views::stereo_preview(size, placement.forward(), client.fov_y(ViewMode::Chase));
    let mut laps = crate::Laps::new(None);
    crate::compose_world_views(device, size, client, ViewMode::Chase, &eyes, &mut laps);
    let image = device.read_back().expect("stereo image reads");
    std::fs::write(
        path,
        mercs_render::png::encode_rgba(image.width, image.height, &image.colour),
    )
    .unwrap();
    image
}
fn delta(a: &Framebuffer, b: &Framebuffer) -> (usize, u8) {
    let mut count = 0;
    let mut maximum = 0;
    for (a, b) in a.colour.iter().zip(&b.colour) {
        if a[..3] != b[..3] {
            count += 1;
        }
        for i in 0..3 {
            maximum = maximum.max(a[i].abs_diff(b[i]));
        }
    }
    (count, maximum)
}

#[test]
#[ignore = "needs original archive, final LoD packages and serialized GPU; W5B_REVIEW_OUT names a fresh folder"]
fn real_sheet_distance_stereo_and_light_review() {
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    let out = std::path::PathBuf::from(std::env::var("W5B_REVIEW_OUT").expect("fresh output"));
    assert!(!out.exists());
    std::fs::create_dir_all(&out).unwrap();
    let path = std::env::var("MERCS_PRJ").expect("archive");
    let bytes = std::fs::read(&path).unwrap();
    let mut env = Environment::hold();
    let relief = std::env::var("MERCS_RELIEF").as_deref() != Ok("off");
    let classic = std::env::var("W5B_PRESET").as_deref() == Ok("Classic");
    let mut rules = if classic {
        Ruleset::CLASSIC
    } else {
        Ruleset::ENHANCED
    };
    rules.rules.ground_relief = if relief {
        GroundRelief::Detailed
    } else {
        GroundRelief::Flat
    };
    rules.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
    env.set("MERCS_WORLD_ASSETS", "remade");
    env.set("MERCS_WORLD_SHEET_LOD", "on");
    env.set("MERCS_WORLD_RENDERER", "gpu");
    env.set("MERCS_WORLD_ASSETS_SHEETS", "relief");
    env.set("MERCS_SCENE_LIGHTS", "authored");
    env.set("MERCS_RESOLUTION", "4032x2240");
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_TEXTURES_ACTORS", "off");
    env.set(
        "MERCS_TEXTURE_FILTER",
        if classic { "nearest" } else { "linear" },
    );
    env.set(
        "MERCS_WORLD_FAN",
        if classic { "original" } else { "faces" },
    );
    env.set("MERCS_LIGHT_SPACE", if classic { "srgb" } else { "linear" });
    env.set("MERCS_TEXTURE_MIPS", if classic { "off" } else { "on" });
    crate::campaign::pin_ruleset(Some(rules));
    let built = {
        let _watch = watch();
        crate::build_mission(
            &bytes,
            &path,
            &["sig2scn1".into(), "--mech".into(), "catapult".into()],
            Some("catapult".into()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .unwrap()
    };
    crate::campaign::pin_ruleset(None);
    let mut client = built.client;
    assert_eq!(client.runtime.relief.is_some(), relief);
    assert_eq!(built.sheets.records.len(), if relief { 9 } else { 0 });
    client.boot_watch.skip = true;
    client.eight_bit = classic;
    let matched = client.world_assets.as_ref().unwrap().clone();
    let lod_sheets = matched
        .substitutes
        .iter()
        .filter(|s| s.package.lods.is_some())
        .count();
    assert_eq!(lod_sheets, if relief { 9 } else { 0 });
    println!(
        "W5b activation: relief={relief}, collision sheets={}, visual LoD blocks={lod_sheets}",
        built.sheets.records.len()
    );
    let mut device = {
        let _watch = watch();
        Hardware::headless(4032, 2240).unwrap()
    };
    device.upload_images(&client.world.images);
    client
        .remade
        .as_ref()
        .expect("Catapult package")
        .upload(&mut device)
        .unwrap();
    let floor = client.ground.face(0., 0., crate::GROUND_ALBEDO);
    let world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref())
        .with_assets(&client.world, matched.clone());
    {
        let _watch = watch();
        assert!(world.upload(
            &client.world,
            floor.as_ref(),
            crate::resident_world::fan(),
            &mut device
        ));
    }
    client.resident_world = Some(world);
    let subject = matched
        .substitutes
        .iter()
        .find(|s| s.package.poly == "TL1SIGCC");
    if !relief {
        assert!(subject.is_none());
        capture(&client, &mut device, &out.join("relief-off-stereo.png"));
        return;
    }
    let sub = subject.unwrap();
    let faces = sub.faces();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for f in &faces {
        for p in f.live_positions() {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                low[i] = low[i].min(v);
                high[i] = high[i].max(v);
            }
        }
    }
    let centre = std::array::from_fn::<_, 3, _>(|i| (low[i] + high[i]) * 0.5);
    let axis = if high[0] - low[0] < high[2] - low[2] {
        0
    } else {
        2
    };
    let player = [
        client.runtime.pilots[0].mech.position.x,
        client.runtime.pilots[0].mech.position.y,
        client.runtime.pilots[0].mech.position.z,
    ];
    let sign = if player[axis] < centre[axis] { -1. } else { 1. };
    let camera = |distance: f32| {
        let mut eye = centre;
        eye[axis] = if sign < 0. {
            low[axis] - distance * 100.
        } else {
            high[axis] + distance * 100.
        };
        format!(
            "@{},{},{},{},{},{}",
            eye[0], eye[1], eye[2], centre[0], centre[1], centre[2]
        )
    };
    // Keep an authored-fog frame, then remove fog only in this labelled
    // geometry diagnostic: otherwise the distant sheet is hidden by haze.
    env.set("MERCS_INSPECT", camera(700.));
    capture(
        &client,
        &mut device,
        &out.join("authored-fog-700m-stereo.png"),
    );
    client.reach.fog = None;
    println!(
        "W5b diagnostic: fog disabled for geometry/endpoint sweep; authored lighting retained"
    );
    let parameters = mercs_app::environment::read_beside(Path::new(&path));
    let day = client.scene_light;
    let night = Some(mercs_app::environment::lighting_for(
        &parameters,
        "bet2scn1",
    ));
    let mut report = Vec::new();
    for (lighting, light) in [
        ("fog-disabled-sig2-authored-day", day),
        ("fog-disabled-bet2-authored-night-fixture", night),
    ] {
        client.scene_light = light;
        for distance in [
            250., 500., 700., 899.99, 900., 1400., 1800., 2199.99, 2200., 3000.,
        ] {
            env.set("MERCS_INSPECT", camera(distance));
            let chosen = selection(distance);
            let gathered = client.world(ViewMode::Chase, true, true);
            let actual: Vec<_> = gathered
                .resident
                .scenery
                .iter()
                .chain(&gathered.resident.world)
                .filter(|d| d.morph >= 1.0)
                .map(|d| (d.faces.end - d.faces.start, d.morph - 1.0))
                .collect();
            assert!(
                !actual.is_empty(),
                "sweep camera must actually draw LoD sheets"
            );
            capture(
                &client,
                &mut device,
                &out.join(format!("{lighting}-{distance:.2}m-stereo.png")),
            );
            report.push(serde_json::json!({"lighting":lighting,"distance_metres":distance,"nominal_selection":chosen,"actual_draws_triangles_fraction":actual}));
        }
        env.set("MERCS_INSPECT", camera(700.));
        for level in 0..2 {
            REVIEW.with(|v| v.set(Some((level, 1.))));
            let before = capture(
                &client,
                &mut device,
                &out.join(format!("{lighting}-level{level}-endpoint.png")),
            );
            REVIEW.with(|v| v.set(Some((level + 1, 0.))));
            let after = capture(
                &client,
                &mut device,
                &out.join(format!("{lighting}-level{}-start.png", level + 1)),
            );
            let difference = delta(&before, &after);
            println!("W5b endpoint {lighting} {level}: {difference:?}");
            report.push(serde_json::json!({"lighting":lighting,"endpoint":level,"rgb_difference":difference}));
            assert_eq!(
                difference,
                (0, 0),
                "no geometry, UV or authored-light discontinuity at switch"
            );
        }
        REVIEW.with(|v| v.set(None));
    }
    std::fs::write(
        out.join("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}
