//! **The modern sky's archive-backed tools** (N17): the weather table's
//! census, and the distant spires' packages. Both are ignored tests that
//! need `MERCS_PRJ` (the archive file; `SKYGND.PAR` is read beside it).
//!
//! ```text
//! MERCS_PRJ=<MW2.PRJ> [MERCS_WEATHER_OUT=<file>] cargo test --release --locked \
//!   -p mercs-client sky_weather_census -- --ignored --nocapture
//! MERCS_PRJ=<MW2.PRJ> MERCS_SPIRES_OUT=<fresh folder> cargo test --release --locked \
//!   -p mercs-client spire_packages -- --ignored --nocapture
//! ```
//!
//! The census reads every mission scene's records (`mercs_texgen::weather::
//! Inputs`), runs the rules and either writes the table (`MERCS_WEATHER_OUT`)
//! or checks that the committed `crates/mercs-texgen/data/sky-weather.csv`
//! is what they make. The packages tool builds each ringed scene's spires as
//! the client does and writes them as glTF (metres, `y` up) with a manifest
//! of their budgets.
use super::modern::{self, Plan};
use mercs_assets::mission_runtime as assembly;
use mercs_formats::bwd;
use mercs_texgen::weather::{self, Inputs};

/// The archive and its scenes' resources.
fn archive() -> (std::path::PathBuf, Vec<u8>) {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let bytes = std::fs::read(&path).expect("read the archive");
    (path, bytes)
}

/// The `WTHR` record a closure carries, and its resource's name.
fn weather_of(closure: &[(String, Vec<u8>)]) -> Option<(String, bwd::WeatherRecord)> {
    closure
        .iter()
        .find_map(|(name, bytes)| bwd::parse_weather(bytes).map(|w| (name.clone(), w)))
}

/// The looping sounds named `rain` in these resources' type-4 tasks.
fn rain_sounds<'a>(resources: impl IntoIterator<Item = &'a Vec<u8>>) -> usize {
    let mut seen = std::collections::HashSet::new();
    let mut count = 0;
    for bytes in resources {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        for chunk in file.chunks.iter().filter(|c| c.tag == "TSK\0") {
            // The same resource reached twice (the closure and its name)
            // counts once.
            if !seen.insert((chunk.offset, bytes.len())) {
                continue;
            }
            let at = chunk.offset as usize;
            let Some(body) = bytes.get(at + 8..at + chunk.size as usize) else {
                continue;
            };
            if body.len() < 6 || i16::from_le_bytes([body[0], body[1]]) != 4 {
                continue;
            }
            let text = String::from_utf8_lossy(&body[6..]);
            if text
                .split(',')
                .nth(1)
                .is_some_and(|s| s.trim_end_matches('\0') == "rain")
            {
                count += 1;
            }
        }
    }
    count
}

/// **Every scene's inputs**, from its records and its dome.
fn inputs() -> Vec<(Inputs, Option<String>)> {
    let (path, bytes) = archive();
    let parameters = mercs_app::environment::read_beside(&path);
    let resources = assembly::bwd_resources(&bytes);
    let mut out = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let world = mercs_app::world::assemble(&bytes, &closure);
        let record = parameters.for_scene(&scene);
        let lights = record.and_then(|r| r.scene_lights());
        let dome = Plan::build(&world, &scene)
            .map(|(plan, _)| plan.census(record.and_then(|r| r.scroll_per_tick())));
        let (sheet_cover, sheet_light, drift) = dome.unwrap_or((None, None, None));
        let wthr = weather_of(&closure);
        // The colour of what falls: its table's first palette index, or the
        // handler's default table's (232), in the mission's first palette
        // slot (the neutral slot, 16, is the opening's black).
        let fall_colour = wthr.as_ref().and_then(|(_, w)| {
            let index = w.first_colour.unwrap_or(232).clamp(0, 255) as usize;
            let slots = mercs_app::palette_flash::slots_for(&bytes, &closure)?;
            let palette = slots.palette(0)?;
            let e = palette.entries().get(index)?;
            Some([e.red_6bit, e.green_6bit, e.blue_6bit].map(|c| (u16::from(c) * 255 / 63) as u8))
        });
        // The rain sounds: the closure's tasks, and the scene's own script
        // resource found by its name (`<key>scri`; the `WOL` maps' four
        // rain loops live there, outside the scene's closure walk, and how
        // the original reaches it was not traced).
        let key = &scene[..4.min(scene.len())];
        let script = resources.get(&format!("{key}scri"));
        let rain = rain_sounds(closure.iter().map(|(_, b)| b).chain(script));
        out.push((
            Inputs {
                scene: scene.clone(),
                fill: record.and_then(|r| r.sky).map(|s| s.rgb()),
                fog: record.and_then(|r| r.fog_colour()),
                density: record.and_then(|r| r.density()),
                ambient: lights.map(|(a, _)| a),
                key: lights.map(|(_, l)| l[0].colour),
                second: lights.map(|(_, l)| l[1].colour),
                sheet_cover,
                sheet_light,
                drift,
                weather: wthr.as_ref().map(|(_, w)| (w.kind, w.rate_or_default())),
                rain_sounds: rain,
                fall_colour,
            },
            wthr.map(|(name, w)| format!("{name}: {w:?}")),
        ));
    }
    out
}

/// **The weather table's census** (N17): write the table, or check the
/// committed one is what the records and the rules make.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sky_weather_census() {
    let scenes = inputs();
    assert_eq!(scenes.len(), 108, "every mission scene");
    let rows: Vec<weather::Row> = scenes.iter().map(|(i, _)| weather::infer(i)).collect();
    for ((input, wthr), row) in scenes.iter().zip(&rows) {
        println!(
            "{}: {} {} {} low {:.2} deck {:.2} haze {:.2} wind {:.0} | fill {:?} fog {:?} density {:?} \
             sheet {:?}/{:?} weather {} colour {:?} rain sounds {}",
            row.scene,
            row.light,
            row.air,
            row.fall.word(),
            row.low,
            row.deck,
            row.haze,
            row.wind,
            input.fill,
            input.fog,
            input.density,
            input.sheet_cover,
            input.sheet_light,
            wthr.as_deref().unwrap_or("none"),
            input.fall_colour,
            input.rain_sounds,
        );
    }
    let table = weather::table(&rows);
    let falls = |f: weather::Fall| rows.iter().filter(|r| r.fall == f).count();
    println!(
        "weather census: {} scenes; rain {}, snow {}, ash {}; night {}, dusk {}; air clear {}, \
         haze {}, dust {}, mist {}, smoke {}, whiteout {}",
        rows.len(),
        falls(weather::Fall::Rain),
        falls(weather::Fall::Snow),
        falls(weather::Fall::Ash),
        rows.iter().filter(|r| r.light == "night").count(),
        rows.iter().filter(|r| r.light == "dusk").count(),
        rows.iter().filter(|r| r.air == "clear").count(),
        rows.iter().filter(|r| r.air == "haze").count(),
        rows.iter().filter(|r| r.air == "dust").count(),
        rows.iter().filter(|r| r.air == "mist").count(),
        rows.iter().filter(|r| r.air == "smoke").count(),
        rows.iter().filter(|r| r.air == "whiteout").count(),
    );
    // What the records say falls: rain on three WOL maps, snow on three IVA
    // maps, and on two MCC maps kind 2 in a dark brown, ash.
    assert_eq!(falls(weather::Fall::Rain), 3, "the WOL maps that loop rain");
    assert_eq!(falls(weather::Fall::Snow), 3, "three IVA maps");
    assert_eq!(falls(weather::Fall::Ash), 2, "two MCC maps");
    if let Ok(out) = std::env::var("MERCS_WEATHER_OUT") {
        std::fs::write(&out, &table).expect("write the table");
        println!("weather census: wrote {out}");
        return;
    }
    assert_eq!(
        table,
        weather::TABLE.replace("\r\n", "\n"),
        "the committed table is not what the records make; regenerate it with MERCS_WEATHER_OUT"
    );
}

/// A minimal glTF 2.0 binary of one mesh: positions and normals, the
/// strip's texels, the column's colours, 32-bit indices.
fn glb(mesh: &mercs_render::device::SpireMesh, metres: f32) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for v in &mesh.vertices {
        for (k, c) in v[..3].iter().enumerate() {
            let c = c / metres;
            lo[k] = lo[k].min(c);
            hi[k] = hi[k].max(c);
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let positions = (0, bin.len());
    for v in &mesh.vertices {
        for c in &v[3..] {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let normals = (positions.1, bin.len() - positions.1);
    for t in &mesh.texels {
        bin.extend_from_slice(&t[0].to_le_bytes());
        bin.extend_from_slice(&t[1].to_le_bytes());
    }
    let texels = (normals.0 + normals.1, bin.len() - normals.0 - normals.1);
    for c in &mesh.colours {
        bin.extend_from_slice(c);
    }
    let colours = (texels.0 + texels.1, bin.len() - texels.0 - texels.1);
    for i in &mesh.indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let indices = (colours.0 + colours.1, bin.len() - colours.0 - colours.1);
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let n = mesh.vertices.len();
    let json = serde_json::json!({
        "asset": {"version": "2.0", "generator": "OpenMercs N17 spires (mercs_texgen::spires)"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "spires"}],
        "meshes": [{"name": "spires", "primitives": [{
            "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "COLOR_0": 3},
            "indices": 4, "mode": 4
        }]}],
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": positions.0, "byteLength": positions.1, "target": 34962},
            {"buffer": 0, "byteOffset": normals.0, "byteLength": normals.1, "target": 34962},
            {"buffer": 0, "byteOffset": texels.0, "byteLength": texels.1, "target": 34962},
            {"buffer": 0, "byteOffset": colours.0, "byteLength": colours.1, "target": 34962},
            {"buffer": 0, "byteOffset": indices.0, "byteLength": indices.1, "target": 34963}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3", "min": lo, "max": hi},
            {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": n, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5121, "normalized": true, "count": n, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5125, "count": mesh.indices.len(), "type": "SCALAR"}
        ]
    });
    let mut text = serde_json::to_vec(&json).expect("json");
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

/// **The distant spires' packages** (N17): each ringed scene's mesh, built
/// as the client builds it, written as `<scene>/spires.glb` (metres) with a
/// `manifest.json`, and `budgets.csv` over all of them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ and MERCS_SPIRES_OUT"]
fn spire_packages() {
    let out =
        std::path::PathBuf::from(std::env::var("MERCS_SPIRES_OUT").expect("MERCS_SPIRES_OUT"));
    std::fs::create_dir_all(&out).expect("the folder");
    let (_, bytes) = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut budgets = String::from(
        "scene,triangles,corners,vertex_bytes,index_bytes,centre_x_m,centre_z_m,world_reach_m,inner_m,crest_m,outer_m,tallest_m\n",
    );
    let mut built = 0;
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let world = mercs_app::world::assemble(&bytes, &closure);
        let Some((plan, assets)) = Plan::build(&world, &scene) else {
            continue;
        };
        let (Some(mesh), Some([radius, top])) = (assets.spires.as_ref(), plan.ring()) else {
            continue;
        };
        let (centre, reach) = modern::world_reach(&world).expect("a world");
        let shape = modern::spire_shape(reach, radius, top);
        let folder = out.join(&scene);
        std::fs::create_dir_all(&folder).expect("the scene's folder");
        std::fs::write(folder.join("spires.glb"), glb(mesh, 100.0)).expect("the glb");
        let vertex_bytes = mesh.vertices.len() * mercs_render_corner_bytes();
        let index_bytes = mesh.indices.len() * 4;
        let manifest = serde_json::json!({
            "scene": scene,
            "generator": "mercs_texgen::spires::build from the dome's ring strip (N17)",
            "units": "metres in the glb; the client draws world units (a hundred to the metre)",
            "centre_world_units": centre,
            "world_reach_world_units": reach,
            "shape": {
                "ring_radius": shape.ring_radius, "ring_top": shape.ring_top,
                "crest": shape.crest, "width": shape.width, "least_width": shape.least_width,
                "columns": shape.columns, "seed": shape.seed,
            },
            "triangles": mesh.indices.len() / 3,
            "corners": mesh.vertices.len(),
            "vertex_bytes": vertex_bytes,
            "index_bytes": index_bytes,
            "inner": mesh.inner, "outer": mesh.outer, "tallest": mesh.top,
        });
        std::fs::write(
            folder.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).expect("json"),
        )
        .expect("the manifest");
        budgets.push_str(&format!(
            "{scene},{},{},{vertex_bytes},{index_bytes},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0}\n",
            mesh.indices.len() / 3,
            mesh.vertices.len(),
            centre[0] / 100.0,
            centre[1] / 100.0,
            reach / 100.0,
            mesh.inner / 100.0,
            shape.crest / 100.0,
            mesh.outer / 100.0,
            mesh.top / 100.0,
        ));
        built += 1;
        println!("spires: {scene}: {} triangles", mesh.indices.len() / 3);
    }
    std::fs::write(out.join("budgets.csv"), budgets).expect("the budgets");
    println!("spires: {built} scenes written to {}", out.display());
    assert_eq!(built, 58, "every scene whose dome binds a ring");
}

/// The bytes of one corner on the device.
fn mercs_render_corner_bytes() -> usize {
    crate::hardware::sky::spires::CORNER_BYTES as usize
}

/// **The mist's layer of fog lies on the wol maps alone** (ADR 0207): of
/// the records `SKYGND.PAR` holds, the layer is drawn under Enhanced for
/// those that author a negative first `density` field, and those are the
/// five `wol` missions; Classic draws it for none.
///
/// ```text
/// MERCS_PRJ=<MW2.PRJ> cargo test -p mercs-client --bin mercs-client \
///   fog_layer_census -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn fog_layer_census() {
    let (path, _) = archive();
    let parameters = mercs_app::environment::read_beside(&path);
    let layered: Vec<String> = parameters
        .missions
        .iter()
        .filter(|r| crate::reach::fog_layer_for(r.density(), true, None, None).is_some())
        .map(|r| r.mission.to_ascii_lowercase())
        .collect();
    let classic = parameters
        .missions
        .iter()
        .filter(|r| crate::reach::fog_layer_for(r.density(), false, None, None).is_some())
        .count();
    println!(
        "fog layer census: {} of {} records draw the layer under Enhanced: {layered:?}; {classic} under Classic",
        layered.len(),
        parameters.missions.len()
    );
    assert_eq!(parameters.missions.len(), 94);
    assert_eq!(layered.len(), 5, "{layered:?}");
    assert!(layered.iter().all(|m| m.starts_with("wol")), "{layered:?}");
    assert_eq!(classic, 0);
}
