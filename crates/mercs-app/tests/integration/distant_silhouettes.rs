//! **Which distant silhouettes are world geometry and which are sky
//! decoration** (N13, the Enhanced sky prototype): a census over every
//! mission scene of the three places a far shape can come from.
//!
//! - **The dome's ring** (sky decoration): the upright shells on the dome's
//!   base, four 128-texel images of the planet's mountains under a haze
//!   (`docs/reverse-engineering/backdrop.md`, *The shells, measured*). Drawn
//!   re-centred on the camera, so they never come nearer.
//! - **The far scenery** (world geometry): the one placement of collision
//!   category `0x90`, drawn through a tree pass with no far distance
//!   (`docs/reverse-engineering/frame-draw-reach.md`, step 5). It stands
//!   still in the world and is fogged.
//! - **Tall world placements** beyond the play area: ordinary grid-pass
//!   geometry whose top stands high, which reads as a spire against the sky
//!   until the far distance or the fog takes it.
//!
//! Prints one line per scene; `MERCS_CENSUS_OUT=<folder>` also writes each
//! distinct ring image and far-scenery image as a PNG for a look.
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use std::collections::{BTreeMap, BTreeSet};

/// Units to a metre in this archive.
const METRE: f32 = 100.0;
/// The spatial grid's half extent: a placement whose origin lies beyond it
/// is never gathered unless it is the far scenery.
const GRID: f32 = 150_000.0;
/// A placement whose top stands this high reads as a spire.
const TALL: f32 = 6_000.0;

#[derive(Default, Debug)]
struct Shape {
    faces: usize,
    nearest: f32,
    farthest: f32,
    top: f32,
    images: BTreeSet<usize>,
}

fn shape_of(faces: &[mercs_render::raster::Face]) -> Shape {
    let mut out = Shape {
        nearest: f32::MAX,
        ..Shape::default()
    };
    for face in faces {
        out.faces += 1;
        if let Some(image) = face.image {
            out.images.insert(image);
        }
        for p in &face.positions[..face.corners] {
            let r = (p.x * p.x + p.z * p.z).sqrt();
            out.nearest = out.nearest.min(r);
            out.farthest = out.farthest.max(r);
            out.top = out.top.max(p.y);
        }
    }
    out
}

fn write_png(folder: &str, name: &str, image: &mercs_render::texture::Texture) {
    let png = mercs_render::png::encode_rgba(
        u32::from(image.width),
        u32::from(image.height),
        &image.texels,
    );
    let path = std::path::Path::new(folder).join(name);
    std::fs::create_dir_all(folder).expect("census folder");
    std::fs::write(path, png).expect("census png");
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn distant_silhouettes_census() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let out = std::env::var("MERCS_CENSUS_OUT").ok();
    let detail = std::env::var("MERCS_CENSUS_SCENE").ok();
    let bytes = std::fs::read(path).expect("read archive");
    let resources = assembly::bwd_resources(&bytes);
    let mut scenes = 0usize;
    let mut with_ring = 0usize;
    let mut with_far = 0usize;
    let mut with_tall = 0usize;
    let mut far_resources: BTreeMap<String, usize> = BTreeMap::new();
    let mut ring_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut distinct_sets = BTreeSet::new();
    let mut planet_domes = 0usize;
    let mut tallest: Vec<(f32, String, String)> = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        scenes += 1;
        let closure = assembly::closure_of(&resources, &scene);
        let built = world::assemble(&bytes, &closure);
        let origin = built.backdrop_origin;
        // The ring: upright backdrop faces standing on the dome's base.
        let ring: Vec<_> = built
            .backdrop_faces
            .iter()
            .filter(|face| {
                if face.corners < 4 {
                    return false;
                }
                let c = &face.positions[..face.corners];
                let low = c.iter().map(|p| p.y - origin[1]).fold(f32::MAX, f32::min);
                let high = c.iter().map(|p| p.y - origin[1]).fold(f32::MIN, f32::max);
                let e1 = c[1].minus(c[0]);
                let e2 = c[2].minus(c[0]);
                let n = e1.cross(e2);
                let len = n.dot(n).sqrt().max(1e-6);
                (n.y / len).abs() < 0.1 && low.abs() < 1_000.0 && high > 10_000.0
            })
            .copied()
            .collect();
        let ring_images: BTreeSet<usize> = ring.iter().filter_map(|f| f.image).collect();
        if !ring.is_empty() {
            with_ring += 1;
        }
        let ring_key = ring_images
            .iter()
            .map(|i| {
                let t = &built.images[*i];
                format!("{}x{}#{i}", t.width, t.height)
            })
            .collect::<Vec<_>>()
            .join(",");
        if let Some(folder) = &out {
            for &i in &ring_images {
                write_png(folder, &format!("{scene}-ring-{i}.png"), &built.images[i]);
            }
        }
        // The set by its images' content, not their slots.
        let mut content = std::collections::hash_map::DefaultHasher::new();
        for &i in &ring_images {
            std::hash::Hash::hash(&built.images[i].texels, &mut content);
        }
        if !ring_images.is_empty() {
            distinct_sets.insert(std::hash::Hasher::finish(&content));
        }
        // The modern sky's rule for a planet's dome: eight ring faces or
        // more, bound or not.
        const RING_CHANNELS: [u16; 4] = [0x15D, 0x16C, 0x16D, 0x18D];
        let slots = built
            .backdrop_faces
            .iter()
            .filter(|f| RING_CHANNELS.contains(&f.channel))
            .count()
            + built
                .backdrop_unbound
                .iter()
                .filter(|(c, _)| RING_CHANNELS.contains(c))
                .count();
        if slots >= 8 {
            planet_domes += 1;
        }
        ring_sets
            .entry(ring_key.clone())
            .or_default()
            .push(scene.clone());
        // The far scenery and the tall placements.
        let mut far = Vec::new();
        let mut tall = Vec::new();
        let mut off_grid = 0usize;
        let mut keys: Vec<_> = built.placement_faces.keys().cloned().collect();
        keys.sort();
        for key in keys {
            let range = built.placement_faces[&key].clone();
            let category = built.placement_categories.get(&key).copied().unwrap_or(0);
            let origin = built
                .placement_origins
                .get(&key)
                .copied()
                .unwrap_or([0.0; 3]);
            let shape = shape_of(&built.faces[range]);
            if shape.faces == 0 {
                continue;
            }
            // `MERCS_CENSUS_SCENE=<scene>`: every placement of one scene that
            // tops 30 m, for finding which one a frame shows.
            if detail
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(&scene))
                && shape.top > 3_000.0
            {
                println!(
                    "  {scene} {}#{} category {category:#x} origin ({:.0}, {:.0}, {:.0}) \
                     top {:.0} m, {} faces, {:.0}-{:.0} m from the map's centre",
                    key.0,
                    key.1,
                    origin[0],
                    origin[1],
                    origin[2],
                    shape.top / METRE,
                    shape.faces,
                    shape.nearest / METRE,
                    shape.farthest / METRE
                );
            }
            if category == 0x90 {
                *far_resources.entry(key.0.clone()).or_default() += 1;
                if let Some(folder) = &out {
                    for &i in &shape.images {
                        write_png(
                            folder,
                            &format!("{scene}-far-{}-{i}.png", key.0),
                            &built.images[i],
                        );
                    }
                }
                far.push((key.0.clone(), shape));
            } else if origin[0].abs() > GRID || origin[2].abs() > GRID {
                off_grid += 1;
            } else if shape.top > TALL {
                tall.push((key.0.clone(), shape));
            }
        }
        if !far.is_empty() {
            with_far += 1;
        }
        if !tall.is_empty() {
            with_tall += 1;
        }
        let far_text = far
            .iter()
            .map(|(name, s)| {
                format!(
                    "{name}: {} faces {} images, {:.0}-{:.0} m out, top {:.0} m",
                    s.faces,
                    s.images.len(),
                    s.nearest / METRE,
                    s.farthest / METRE,
                    s.top / METRE
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        tall.sort_by(|a, b| b.1.top.total_cmp(&a.1.top));
        if let Some((name, shape)) = tall.first() {
            tallest.push((shape.top, scene.clone(), name.clone()));
        }
        let tall_text = tall
            .iter()
            .take(3)
            .map(|(name, s)| {
                format!(
                    "{name} top {:.0} m at {:.0} m",
                    s.top / METRE,
                    s.nearest / METRE
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        println!(
            "{scene}: ring {} faces [{ring_key}]; far scenery [{far_text}]; \
             {} tall placements (> {:.0} m) [{tall_text}]; {off_grid} off the grid",
            ring.len(),
            tall.len(),
            TALL / METRE,
        );
    }
    println!(
        "scenes={scenes}; with a ring={with_ring}; with far scenery={with_far}; \
         with tall placements={with_tall}"
    );
    println!("far scenery resources: {far_resources:?}");
    for (key, scenes) in &ring_sets {
        println!(
            "ring set [{key}]: {} scenes: {}",
            scenes.len(),
            scenes.join(" ")
        );
    }
    tallest.sort_by(|a, b| b.0.total_cmp(&a.0));
    let over = |m: f32| tallest.iter().filter(|t| t.0 > m * METRE).count();
    println!(
        "distinct ring image sets={}; planet domes (8+ ring faces, bound or not)={planet_domes}; \
         scenes whose tallest world placement tops 150 m={}, 500 m={}, 1 km={}",
        distinct_sets.len(),
        over(150.0),
        over(500.0),
        over(1_000.0),
    );
    for (top, scene, name) in tallest.iter().take(12) {
        println!("tallest: {scene} {name} {:.0} m", top / METRE);
    }
    // The inventory N13 rests on: the ring is the only sky-side source of
    // distant mountains, no scene carries far scenery, and the modern sky's
    // planet-dome rule reaches every dome but the two space ones.
    assert_eq!(scenes, 108);
    assert_eq!(with_ring, 58);
    assert_eq!(with_far, 0);
    assert_eq!(distinct_sets.len(), 27);
    assert_eq!(planet_domes, 65);
}
