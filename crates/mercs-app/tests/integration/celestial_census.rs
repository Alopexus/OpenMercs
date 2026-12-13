//! **Census of the space missions' celestial images** (wave 5, S11): which
//! planets, moons, nebulae and suns the space missions draw, by image name,
//! by what draws them, and where they stand in the sky.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ` (and `SKYGND.PAR`
//! beside it, for the sky's colour):
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" [MERCS_CELESTIAL_OUT=<fresh folder>] cargo test -p mercs-app \
//!   --release --test integration celestial_census:: -- --ignored --nocapture
//! ```
//!
//! A mission is in space as the client reads it (`sky_remade::space::is_space`):
//! a `PLNT` gravity under half a g under a black or unauthored sky. For each
//! scene, every backdrop face is listed with its channel, its image, the
//! direction of its centre (azimuth `atan2(x, z)` and elevation, degrees),
//! its angular size and its distance; and every world face and every placed
//! actor's chassis face whose image is one of the celestial images is
//! counted, so a planet drawn by anything else than the dome is found too.
//! `MERCS_CELESTIAL_OUT` writes each celestial image as a PNG (1:1) and a
//! TSV of the space scenes' backdrop faces (corners and normalised texels).
//!
//! Run against the 8-bit archive it finds no dome on any space mission.
//!
//! What the census found is asserted: the space missions are `spa1`, `spa2`
//! and `spa3`; `spa1` draws seven dome panels (`SPA1OBJ1`-`6` and
//! `MCC1SUN`), `spa2` six (its `0x15D` unbound, so no `SPA1OBJ2`), `spa3`
//! none; no world face draws a `SPA1OBJ` image, a moon or a planet on any
//! scene; and the one off a dome is `SPA1OBJ5`, the asteroid field, which
//! the stations' registries bind to a channel some placed actors' faces
//! carry (`chippewb`, `shilonea`, `stingrab`, `timbrwlf` on spa1; `clint`,
//! `crab`, `flashman`, `shilonea`, `stingrab`, `timbrwlf` on spa2): a texture
//! on their hulls, not a body in the sky, left as it is.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use mercs_app::world;
use mercs_assets::chassis_model;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::bwd;
use mercs_render::math::Vec3;
use mercs_render::texture::{SkyAnimation, normalise_face};

/// Whether an image's name is a celestial one: the space dome's objects, a
/// sun, a moon or a planet.
fn celestial(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.starts_with("SPA1OBJ")
        || n.ends_with("SUN")
        || n.contains("MOON")
        || n.contains("PLANET")
        || n.contains("STRIKE")
}

/// `CEL` names by resource identifier, upper-cased.
fn cel_names(archive: &[u8]) -> HashMap<u16, String> {
    mercs_formats::prj_directory::parse_group(archive, mercs_assets::face_images::IMAGE_GROUP)
        .map(|group| {
            group
                .symbols
                .iter()
                .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
                .collect()
        })
        .unwrap_or_default()
}

/// Each world image's name, by its index in `world.images`.
fn image_names(names: &HashMap<u16, String>, built: &world::MissionWorld) -> Vec<Option<String>> {
    let mut out = vec![None; built.images.len()];
    for (slot, bound) in built.bindings.images().iter().enumerate() {
        if let Some(Some(index)) = built.image_index.get(slot)
            && let Some(name) = names.get(&bound.image_id)
            && let Some(cell) = out.get_mut(*index)
        {
            *cell = Some(name.clone());
        }
    }
    out
}

fn degrees(r: f32) -> f32 {
    r.to_degrees()
}

/// The angle between two directions, in degrees.
fn between(a: Vec3, b: Vec3) -> f32 {
    degrees(a.normalised().dot(b.normalised()).clamp(-1.0, 1.0).acos())
}

/// A direction's azimuth (`atan2(x, z)`) and elevation, in degrees.
fn bearing(d: Vec3) -> (f32, f32) {
    let d = d.normalised();
    (
        degrees(d.x.atan2(d.z)),
        degrees(d.y.clamp(-1.0, 1.0).asin()),
    )
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_space_missions_celestial_images() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let bytes = std::fs::read(&path).expect("read the archive");
    let out = std::env::var("MERCS_CELESTIAL_OUT").ok();
    let parameters = mercs_app::environment::read_beside(&path);
    let names = cel_names(&bytes);
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");

    let mut space_scenes = Vec::new();
    // scene -> image names its dome draws, in face order.
    let mut dome_images: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // image name -> (scene, what draws it) uses off the dome.
    let mut other_uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // every celestial image name seen anywhere -> its (width, height) and rgba.
    let mut seen: BTreeMap<String, (u16, u16, Vec<[u8; 4]>)> = BTreeMap::new();
    let mut tsv = String::from(
        "scene\tface\tchannel\timage\twidth\theight\tc0x\tc0y\tc0z\tc1x\tc1y\tc1z\tc2x\tc2y\tc2z\tc3x\tc3y\tc3z\tu0\tv0\tu1\tv1\tu2\tv2\tu3\tv3\n",
    );
    let mut chassis_seen: BTreeMap<String, Vec<u16>> = BTreeMap::new();

    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        let planet = closure
            .iter()
            .find_map(|(_, resource)| bwd::parse_planet(resource));
        let record = parameters.for_scene(scene);
        let sky = record.and_then(|r| r.sky).map(|s| s.rgb());
        let low = planet
            .as_ref()
            .is_some_and(|p| p.gravity_multiplier < 0x8000);
        let space = low && sky.is_none_or(|rgb| rgb == [0, 0, 0]);
        let image_name = image_names(&names, &built);
        let light = mercs_app::environment::lighting_for(&parameters, scene);
        if space {
            space_scenes.push(scene.clone());
            println!(
                "celestial: {scene}: space (gravity {:?}, sky {sky:?}), dome origin {:?}, \
                 {} dome faces, {} unbound {:x?}; lights {:?}",
                planet.as_ref().map(|p| p.gravity_multiplier),
                built.backdrop_origin,
                built.backdrop_faces.len(),
                built.backdrop_unbound.len(),
                built.backdrop_unbound,
                light
                    .lights
                    .iter()
                    .map(|l| (l.vector, l.colour, l.point))
                    .collect::<Vec<_>>()
            );
        }
        // The dome's faces.
        let origin = built.backdrop_origin;
        for (index, face) in built.backdrop_faces.iter().enumerate() {
            let Some(image) = face.image else {
                continue;
            };
            let name = image_name
                .get(image)
                .cloned()
                .flatten()
                .unwrap_or_else(|| format!("image-{image}"));
            let texture = &built.images[image];
            if celestial(&name) || space {
                seen.entry(name.clone())
                    .or_insert_with(|| (texture.width, texture.height, texture.texels.clone()));
            }
            if !space {
                if celestial(&name) {
                    other_uses
                        .entry(name.clone())
                        .or_default()
                        .insert(format!("{scene} dome {:#05x}", face.channel));
                }
                continue;
            }
            dome_images
                .entry(scene.clone())
                .or_default()
                .push(name.clone());
            let corners: Vec<Vec3> = face.positions[..face.corners]
                .iter()
                .map(|p| Vec3::new(p.x - origin[0], p.y - origin[1], p.z - origin[2]))
                .collect();
            let centre = corners.iter().fold(Vec3::new(0.0, 0.0, 0.0), |s, c| {
                Vec3::new(
                    s.x + c.x / corners.len() as f32,
                    s.y + c.y / corners.len() as f32,
                    s.z + c.z / corners.len() as f32,
                )
            });
            let (azimuth, elevation) = bearing(centre);
            let mid = |a: Vec3, b: Vec3| {
                Vec3::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0)
            };
            let (wide, high) = if corners.len() >= 4 {
                (
                    between(mid(corners[0], corners[3]), mid(corners[1], corners[2])),
                    between(mid(corners[0], corners[1]), mid(corners[2], corners[3])),
                )
            } else {
                (0.0, 0.0)
            };
            let distance = centre.dot(centre).sqrt();
            let mut texels = face.texels[..face.corners].to_vec();
            normalise_face(texture, face.channel, SkyAnimation::STILL, &mut texels);
            println!(
                "celestial: {scene}: dome face {index} channel {:#05x} {name} {}x{} mode {:#06x}: \
                 centre azimuth {azimuth:.1} elevation {elevation:.1}, {wide:.1} by {high:.1} \
                 degrees, {distance:.0} out; texels {texels:.3?}",
                face.channel, texture.width, texture.height, texture.mode_word
            );
            let _ = write!(
                tsv,
                "{scene}\t{index}\t{:#05x}\t{name}\t{}\t{}",
                face.channel, texture.width, texture.height
            );
            for c in corners.iter().take(4) {
                let _ = write!(tsv, "\t{}\t{}\t{}", c.x, c.y, c.z);
            }
            for t in texels.iter().take(4) {
                let _ = write!(tsv, "\t{}\t{}", t[0], t[1]);
            }
            tsv.push('\n');
        }
        // The world's faces.
        let mut world_counts: BTreeMap<String, usize> = BTreeMap::new();
        for face in &built.faces {
            if let Some(image) = face.image
                && let Some(Some(name)) = image_name.get(image)
                && (celestial(name) || dome_images.values().flatten().any(|n| n == name))
            {
                *world_counts.entry(name.clone()).or_default() += 1;
            }
        }
        for (name, count) in world_counts {
            other_uses
                .entry(name)
                .or_default()
                .insert(format!("{scene} world x{count}"));
        }
        // The placed actors' chassis.
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let Some((_, report)) = assembly::assemble(
            &bytes,
            &closure,
            &groups,
            &catalog,
            crate::common::stand_ins(),
        ) else {
            continue;
        };
        let chassis: BTreeSet<&String> = report.actor_chassis.iter().collect();
        for name in chassis {
            let words = chassis_seen
                .entry(name.to_ascii_lowercase())
                .or_insert_with(|| {
                    chassis_model::geometry(&bytes, name, 1)
                        .faces
                        .iter()
                        .map(|face| face.surface_word)
                        .collect()
                })
                .clone();
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for word in words {
                let Ok(slot) = built.bindings.resolve(word) else {
                    continue;
                };
                let Some(bound) = built.bindings.images().get(slot) else {
                    continue;
                };
                if let Some(image) = names.get(&bound.image_id)
                    && celestial(image)
                {
                    *counts.entry(image.clone()).or_default() += 1;
                }
            }
            for (image, count) in counts {
                other_uses
                    .entry(image)
                    .or_default()
                    .insert(format!("{scene} actor {name} x{count}"));
            }
        }
    }

    for (name, uses) in &other_uses {
        println!(
            "celestial: {name} off the space domes: {} uses: {uses:?}",
            uses.len()
        );
    }
    for (name, (w, h, texels)) in &seen {
        let clear = texels.iter().filter(|t| t[3] == 0).count();
        let opaque = texels.iter().filter(|t| t[3] == 255).count();
        let levels: BTreeSet<u8> = texels.iter().map(|t| t[3]).collect();
        let lit: Vec<&[u8; 4]> = texels.iter().filter(|t| t[3] > 0).collect();
        let mean = if lit.is_empty() {
            [0u64; 3]
        } else {
            let mut sum = [0u64; 3];
            for t in &lit {
                for c in 0..3 {
                    sum[c] += u64::from(t[c]);
                }
            }
            sum.map(|s| s / lit.len() as u64)
        };
        println!(
            "celestial: image {name} {w}x{h}: {clear} clear, {opaque} opaque, {} alpha levels, \
             mean colour of the covered {mean:?}",
            levels.len()
        );
    }
    if let Some(folder) = &out {
        std::fs::create_dir_all(folder).expect("the output folder");
        for (name, (w, h, texels)) in &seen {
            let png = mercs_render::png::encode_rgba(u32::from(*w), u32::from(*h), texels);
            std::fs::write(
                std::path::Path::new(folder).join(format!("{name}.png")),
                png,
            )
            .expect("write an image");
        }
        std::fs::write(std::path::Path::new(folder).join("dome-faces.tsv"), &tsv)
            .expect("write the faces");
    }

    assert_eq!(space_scenes, ["spa1scn1", "spa2scn1", "spa3scn1"]);
    // The 8-bit archive (`MERCS_PRJ` at the install media's 8-bit
    // `MW2.PRJ`) places no dome on any of the three, as its build draws
    // none: no celestial image at all.
    if dome_images.is_empty() {
        println!("celestial: no space mission places a dome (the 8-bit archive)");
        assert!(other_uses.keys().all(|name| !name.starts_with("SPA1OBJ")));
        return;
    }
    let mut expected_spa1: Vec<&str> = vec![
        "MCC1SUN", "SPA1OBJ1", "SPA1OBJ2", "SPA1OBJ3", "SPA1OBJ4", "SPA1OBJ5", "SPA1OBJ6",
    ];
    let mut got: Vec<String> = dome_images.get("spa1scn1").cloned().unwrap_or_default();
    got.sort();
    expected_spa1.sort_unstable();
    assert_eq!(got, expected_spa1, "spa1's dome panels");
    let mut got: Vec<String> = dome_images.get("spa2scn1").cloned().unwrap_or_default();
    got.sort();
    let expected_spa2: Vec<&str> = expected_spa1
        .iter()
        .copied()
        .filter(|n| *n != "SPA1OBJ2")
        .collect();
    assert_eq!(got, expected_spa2, "spa2's dome panels");
    assert!(!dome_images.contains_key("spa3scn1"), "spa3 has no dome");
    for (name, uses) in &other_uses {
        assert!(
            !uses.iter().any(|u| u.contains(" world ")),
            "{name} is drawn by a world face: {uses:?}"
        );
        let off_dome: Vec<&String> = uses.iter().filter(|u| !u.contains(" dome ")).collect();
        if name == "SPA1OBJ5" {
            assert!(
                off_dome
                    .iter()
                    .all(|u| u.contains(" actor ") && u.starts_with("spa")),
                "{name}: {off_dome:?}"
            );
            assert_eq!(off_dome.len(), 10, "{name}: {off_dome:?}");
        } else {
            assert!(
                off_dome.is_empty(),
                "{name} is drawn off a dome: {off_dome:?}"
            );
        }
    }
}
