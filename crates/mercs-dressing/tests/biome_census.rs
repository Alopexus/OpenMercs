//! **Which world is which biome, read from the archive.**
//!
//! Ignored by default: it needs an original archive and the `SKYGND.PAR`
//! beside it.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" [MERCS_RENDER_OUT=<folder>] \
//!   cargo test -p mercs-dressing --release --test biome_census -- --ignored --nocapture
//! ```
//!
//! For every scene that carries a planet record (`PLNT`, the 68 maps) it
//! prints the floor's image (registry identifier `0x14A`, the one the
//! ground quad draws), that image's mean colour, the floor's gate and the
//! authored sky colour, beside the biome [`mercs_dressing::biome::SCENES`]
//! gives it. With `MERCS_RENDER_OUT` set it writes one contact sheet per
//! biome of the distinct floor images, which is how the table was judged.
//!
//! It asserts that the committed table names exactly the scenes that carry
//! a planet record, and that **every campaign map sharing a floor image
//! shares a biome**: the rule the table was built by (`biome.rs`). The 13
//! MercNet maps (`Missions\<id>.MWM` beside the archive, each laid beneath
//! it as a net game lays it) are walked and printed too, and held to
//! [`biome::MERCNET`]: the owner chose their biomes map by map, and six of
//! them floor in the `sig` maps' desert dirt.

use std::collections::BTreeMap;

use mercs_assets::face_images::{self, GROUND_REGISTRY_ID};
use mercs_assets::mission_runtime as assembly;
use mercs_dressing::biome::{self, Biome};
use mercs_formats::{bwd, prj_directory, skygnd};

fn archive_path() -> String {
    std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive")
}

struct Floor {
    symbol: String,
    image_id: u16,
    mean: [u8; 3],
    size: (u16, u16),
    pixels: Vec<u8>,
}

fn dressing_name(b: Option<Biome>) -> &'static str {
    b.map_or("none", Biome::name)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_map_has_a_biome_and_its_floor_agrees() {
    let path = archive_path();
    let bytes = std::fs::read(&path).expect("MERCS_PRJ should be readable");
    let parameters = std::path::Path::new(&path)
        .parent()
        .and_then(|dir| std::fs::read(dir.join("SKYGND.PAR")).ok())
        .map(|b| skygnd::parse(&b))
        .unwrap_or_default();
    let cels = prj_directory::parse_group(&bytes, "CEL").expect("the archive has a CEL group");
    let symbol_of: BTreeMap<u16, String> = cels
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.clone()))
        .collect();

    let resources = assembly::bwd_resources(&bytes);
    // The archive's mission scenes, then each MercNet map's scene over its
    // own resources laid beneath the archive's.
    let mut walked: Vec<(String, BTreeMap<String, Vec<u8>>)> = assembly::mission_scenes(&resources)
        .into_iter()
        .map(|scene| (scene, resources.clone()))
        .collect();
    let mercnet_paths = mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path));
    assert_eq!(
        mercnet_paths.len(),
        biome::MERCNET.len(),
        "the Missions directory beside MERCS_PRJ should hold the 13 MercNet maps"
    );
    for map_path in &mercnet_paths {
        let map = mercs_assets::mwm::MercNetMap::read(map_path)
            .unwrap_or_else(|e| panic!("{}: {e}", map_path.display()));
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        walked.push((map.scene(), layered));
    }
    let mut maps = 0usize;
    let mut mercnet = 0usize;
    let mut by_biome: BTreeMap<&str, BTreeMap<u16, Floor>> = BTreeMap::new();
    let mut by_floor: BTreeMap<String, (String, Option<Biome>)> = BTreeMap::new();
    let mut missing = Vec::new();
    println!("scene     biome      gate        floor image (size)          mean colour   sky");
    for (scene, resources) in &walked {
        let closure = assembly::closure_of(resources, scene);
        let Some(planet) = closure
            .iter()
            .find_map(|(_, resource)| bwd::parse_planet(resource))
        else {
            assert!(
                !biome::is_map(scene),
                "{scene} has no map and is in the table"
            );
            continue;
        };
        maps += 1;
        let registry = face_images::registry_from_closure(&closure);
        let bindings = face_images::bind(&bytes, &registry);
        let floor = bindings
            .resolve_registry_id(GROUND_REGISTRY_ID)
            .ok()
            .and_then(|slot| bindings.images().get(slot))
            .map(|image| {
                // Unweighted by alpha: the floor is drawn opaque, and two of
                // the floors (`GRASS00`, `ASPHALT0`) decode with every texel's
                // alpha at zero.
                let rgba = &image.decoded.image;
                let mut sum = [0u64; 3];
                for p in rgba.pixels.chunks_exact(4) {
                    for c in 0..3 {
                        sum[c] += u64::from(p[c]);
                    }
                }
                let count = (rgba.pixels.len() / 4).max(1) as u64;
                Floor {
                    symbol: symbol_of
                        .get(&image.image_id)
                        .cloned()
                        .unwrap_or_else(|| format!("#{}", image.image_id)),
                    image_id: image.image_id,
                    mean: sum.map(|s| (s / count) as u8),
                    size: (rgba.width, rgba.height),
                    pixels: rgba.pixels.clone(),
                }
            });
        let sky = parameters
            .for_scene(scene)
            .and_then(|p| p.sky)
            .map_or("-".to_owned(), |s| {
                let [r, g, b] = s.rgb();
                format!("#{r:02X}{g:02X}{b:02X}")
            });
        if !biome::is_map(scene) {
            missing.push(scene.clone());
        }
        let assigned = biome::for_scene(scene);
        println!(
            "{scene}  {:<10} {:<11} {:<27} {:<13} {sky}",
            dressing_name(assigned),
            if planet.draws_ground_quad() {
                "drawn"
            } else {
                "suppressed"
            },
            floor.as_ref().map_or("unbound".to_owned(), |f| format!(
                "{} ({}x{})",
                f.symbol, f.size.0, f.size.1
            )),
            floor.as_ref().map_or("-".to_owned(), |f| format!(
                "{:>3},{:>3},{:>3}",
                f.mean[0], f.mean[1], f.mean[2]
            )),
        );
        let is_mercnet = biome::MERCNET.contains(&scene.as_str());
        mercnet += usize::from(is_mercnet);
        let Some(f) = floor else {
            continue;
        };
        if is_mercnet {
            // The owner's, map by map: not bound by the floor rule, nor
            // part of it for the campaign's maps.
            by_biome
                .entry(dressing_name(assigned))
                .or_default()
                .entry(f.image_id)
                .or_insert(f);
            continue;
        }
        match by_floor.get(&f.symbol) {
            Some((first, b)) => assert_eq!(
                *b, assigned,
                "{scene} floors in {} as {first} does, and is not its biome",
                f.symbol
            ),
            None => {
                by_floor.insert(f.symbol.clone(), (scene.clone(), assigned));
            }
        }
        by_biome
            .entry(dressing_name(assigned))
            .or_default()
            .entry(f.image_id)
            .or_insert(f);
    }
    println!("{maps} scenes carry a planet record");
    for (b, floors) in &by_biome {
        let names: Vec<&str> = floors.values().map(|f| f.symbol.as_str()).collect();
        println!("  {b}: {} floor images: {}", floors.len(), names.join(" "));
    }

    if let Ok(dir) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&dir).expect("the output folder should be creatable");
        for (b, floors) in &by_biome {
            write_sheet(
                &std::path::Path::new(&dir).join(format!("floors-{b}.png")),
                floors,
            );
        }
        println!("  wrote the floor sheets to {dir}");
    }

    assert!(
        missing.is_empty(),
        "maps the table does not name: {missing:?}"
    );
    assert_eq!(
        mercnet,
        biome::MERCNET.len(),
        "every MercNet map should carry a planet record"
    );
    assert_eq!(
        maps,
        68 + 13,
        "the archive should carry 68 planet records, and the MercNet maps 13"
    );
    assert_eq!(
        biome::SCENES.len(),
        maps,
        "the table should name every map once"
    );
}

/// The floors of one biome side by side, each drawn twice across so its
/// tiling shows, at 128 texels a tile.
fn write_sheet(path: &std::path::Path, floors: &BTreeMap<u16, Floor>) {
    const TILE: usize = 128;
    const CELL: usize = TILE * 2;
    const PAD: usize = 8;
    let columns = floors.len().clamp(1, 6);
    let rows = floors.len().div_ceil(columns);
    let width = columns * (CELL + PAD) + PAD;
    let height = rows * (CELL + PAD) + PAD;
    let mut out = vec![24u8; width * height * 4];
    for (k, floor) in floors.values().enumerate() {
        let ox = PAD + (k % columns) * (CELL + PAD);
        let oy = PAD + (k / columns) * (CELL + PAD);
        let (w, h) = (usize::from(floor.size.0), usize::from(floor.size.1));
        for y in 0..CELL {
            for x in 0..CELL {
                let sx = (x % TILE) * w / TILE;
                let sy = (y % TILE) * h / TILE;
                let s = (sy * w + sx) * 4;
                let d = ((oy + y) * width + ox + x) * 4;
                out[d..d + 3].copy_from_slice(&floor.pixels[s..s + 3]);
                out[d + 3] = 255;
            }
        }
    }
    let file = std::fs::File::create(path).expect("the sheet should be writable");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a PNG header");
    writer.write_image_data(&out).expect("the PNG body");
}
