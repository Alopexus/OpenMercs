//! **The towers' crown bands, census** (W9, the owner's flight note of
//! 2026-10-16: "the roofs of buildings being higher than the highest outer
//! wall level of the building textures"). An ignored test that needs
//! `MERCS_PRJ`:
//!
//! ```text
//! MERCS_PRJ=<MW2.PRJ> cargo test --release --locked -p mercs-client crown_census \
//!   -- --ignored --nocapture
//! ```
//!
//! For every mission scene, every face whose image is one of `ROOF1`-`ROOF6`
//! (by the families table's names for its pixel key), grouped by the
//! smallest placement that holds it: the band's heights, the top of the
//! same placement's `WINDOWn` and `FLOORn` walls, the faces that close the
//! top (horizontal, at or above the band's foot) and their images, the
//! band's texel span against its image, and what the image is on the device
//! (its mode word, the share of its texels the device draws clear).

use std::collections::{BTreeMap, HashMap};

use mercs_assets::mission_runtime as assembly;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    std::fs::read(path).expect("read the archive")
}

/// The families table's names for each image of a world.
fn image_names(world: &mercs_app::world::MissionWorld) -> Vec<Vec<String>> {
    let table: HashMap<mercs_texgen::TextureKey, Vec<String>> = mercs_texgen::families::table()
        .expect("the families table")
        .into_iter()
        .map(|row| (row.key, row.names))
        .collect();
    super::image_keys(world)
        .into_iter()
        .map(|key| key.and_then(|k| table.get(&k).cloned()).unwrap_or_default())
        .collect()
}

fn named(names: &[String], prefix: &str) -> Option<String> {
    names
        .iter()
        .find(|n| n.starts_with(prefix) && n[prefix.len()..].chars().all(|c| c.is_ascii_digit()))
        .cloned()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn crown_census() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut totals: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut seen_images: BTreeMap<String, String> = BTreeMap::new();
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let world = mercs_app::world::assemble(&bytes, &closure);
        let names = image_names(&world);
        let roof_of = |face: &mercs_render::raster::Face| {
            face.image
                .and_then(|i| names.get(i))
                .and_then(|n| named(n, "ROOF"))
        };
        // Each crown face's smallest placement.
        let mut groups: BTreeMap<(String, i16), Vec<usize>> = BTreeMap::new();
        for (index, face) in world.faces.iter().enumerate() {
            if roof_of(face).is_none() {
                continue;
            }
            let owner = world
                .placement_faces
                .iter()
                .filter(|(_, range)| range.contains(&index))
                .min_by_key(|(_, range)| range.len())
                .map(|(key, _)| key.clone());
            if let Some(owner) = owner {
                groups.entry(owner).or_default().push(index);
            }
        }
        if groups.is_empty() {
            continue;
        }
        // W9's repair, tiled: every crown face takes its tower's wall.
        let tiled = mercs_app::world::assemble_with(
            &bytes,
            &closure,
            mercs_app::world_repairs::AssembleOptions {
                tower_crowns: mercs_app::tower_crowns::Crowns::Window,
                ..mercs_app::world_repairs::AssembleOptions::default()
            },
        );
        let crown_faces: usize = groups.values().map(Vec::len).sum();
        println!("crowns: {scene}: {:?}", tiled.crowns.describe());
        assert_eq!(
            (tiled.crowns.faces, tiled.crowns.kept),
            (crown_faces, 0),
            "{scene}: every crown face takes its wall"
        );
        assert_eq!(
            world.crowns.towers,
            groups.len(),
            "{scene}: the census's towers"
        );
        let entry = totals.entry(scene.clone()).or_default();
        for ((resource, key), crown) in &groups {
            entry.0 += 1;
            entry.1 += crown.len();
            let range = world.placement_faces[&(resource.clone(), *key)].clone();
            let ys = |faces: &mut dyn Iterator<Item = &mercs_render::raster::Face>| {
                faces
                    .flat_map(|f| f.positions[..f.corners].iter().map(|p| p.y))
                    .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
            };
            let (band_lo, band_hi) = ys(&mut crown.iter().map(|&i| &world.faces[i]));
            let walls = |prefix: &str| {
                ys(&mut world.faces[range.clone()].iter().filter(|f| {
                    f.image
                        .and_then(|i| names.get(i))
                        .and_then(|n| named(n, prefix))
                        .is_some()
                }))
            };
            let (_, window_top) = walls("WINDOW");
            let (_, floor_top) = walls("FLOOR");
            let caps: Vec<String> = world.faces[range.clone()]
                .iter()
                .filter(|f| {
                    f.corners >= 3 && {
                        let (lo, hi) = ys(&mut std::iter::once(*f));
                        hi - lo < 1.0 && lo >= band_lo - 1.0
                    }
                })
                .map(|f| {
                    f.image
                        .and_then(|i| names.get(i))
                        .and_then(|n| n.first().cloned())
                        .unwrap_or_else(|| format!("flat {:?}", f.albedo))
                })
                .collect();
            // The band's texel span (V) against its image's height.
            let first = &world.faces[crown[0]];
            let image = first.image.map(|i| &world.images[i]);
            let vs = crown
                .iter()
                .map(|&i| {
                    let f = &world.faces[i];
                    let (lo, hi) = f.texels[..f.corners]
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(lo, hi), t| {
                            (lo.min(t[1]), hi.max(t[1]))
                        });
                    hi - lo
                })
                .fold(0.0f32, f32::max);
            let roof = roof_of(first).unwrap_or_default();
            if let Some(image) = image {
                let clear = image.texels.iter().filter(|t| t[3] == 0).count();
                seen_images.entry(roof.clone()).or_insert_with(|| {
                    format!(
                        "{}x{}, mode word {}, {} of {} texels clear on the device",
                        image.width,
                        image.height,
                        image.mode_word,
                        clear,
                        image.texels.len()
                    )
                });
            }
            println!(
                "crowns: {scene}: {resource}#{key}: {roof} on {} faces, the band {:.0} to {:.0} \
                 ({:.0} tall, {vs:.0} texels of V), WINDOW walls to {}, FLOOR walls to {}, \
                 caps {:?}",
                crown.len(),
                band_lo,
                band_hi,
                band_hi - band_lo,
                if window_top > f32::MIN {
                    format!("{window_top:.0}")
                } else {
                    "none".into()
                },
                if floor_top > f32::MIN {
                    format!("{floor_top:.0}")
                } else {
                    "none".into()
                },
                caps
            );
        }
    }
    for (roof, said) in &seen_images {
        println!("crowns: image {roof}: {said}");
    }
    for (scene, (towers, faces)) in &totals {
        println!("crowns: total {scene}: {towers} placements, {faces} crown faces");
    }
    assert!(!totals.is_empty(), "some scene draws a crown band");
}

/// **The towers' images in an archive, by name** (`MERCS_PRJ`; set it to
/// the 8-bit build's archive to read that one): each `ROOFn`, `ROOFTOP0`,
/// `WINDOWn` and `FLOORn` record's class, size, mode word and how many of
/// its texels each build's device draws clear: index 255 for a class A
/// record (the 8-bit span loop's key), a table entry at transparency 240 or
/// more for a class B record (the 16-bit devices' sixteen alpha levels).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn crown_images() {
    use mercs_formats::{cel, prj_directory};
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, mercs_assets::face_images::IMAGE_GROUP)
        .expect("the image group");
    let entries: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let mut rows = 0;
    let mut symbols: Vec<_> = group.symbols.iter().collect();
    symbols.sort_by_key(|s| s.name.to_ascii_uppercase());
    for symbol in symbols {
        let name = symbol.name.to_ascii_uppercase();
        let wanted = ["ROOF", "WINDOW", "FLOOR"]
            .iter()
            .any(|p| name.starts_with(p) && name[p.len()..].chars().all(|c| c.is_ascii_digit()))
            || name == "ROOFTOP0";
        if !wanted {
            continue;
        }
        let Some(content) = entries
            .get(&symbol.resource_id)
            .and_then(|e| prj_directory::resource_content(&bytes, e).ok())
        else {
            continue;
        };
        let Ok(image) = cel::scan(content) else {
            println!("crown images: {name}: does not scan");
            continue;
        };
        let start = usize::try_from(image.pixels_offset).unwrap_or(0);
        let count = usize::try_from(image.pixel_count).unwrap_or(0);
        let indices = content.get(start..start + count).unwrap_or(&[]);
        let (mode, clear) = match &image.embedded_table {
            // A mode word of zero takes the opaque upload: its table's
            // fourth byte is not read.
            Some(table) if table.mode == 0 => (Some(0), 0),
            Some(table) => (
                Some(table.mode),
                indices
                    .iter()
                    .filter(|&&i| {
                        table
                            .entries
                            .get(usize::from(i))
                            .is_some_and(|e| e.transparency >= 240)
                    })
                    .count(),
            ),
            None => (None, indices.iter().filter(|&&i| i == 255).count()),
        };
        rows += 1;
        println!(
            "crown images: {name} (#{}): {}, {}x{}, mode {:?}, {clear} of {} texels clear on its device",
            symbol.resource_id,
            image.class,
            image.width,
            image.height,
            mode,
            indices.len()
        );
    }
    if rows == 0 {
        let near: Vec<&str> = group
            .symbols
            .iter()
            .map(|s| s.name.as_str())
            .filter(|n| {
                let n = n.to_ascii_uppercase();
                n.contains("ROOF") || n.contains("WINDOW")
            })
            .collect();
        println!(
            "crown images: none by these names among {} symbols; near: {near:?}",
            group.symbols.len()
        );
    }
    assert!(rows > 0, "the towers' images are in the archive");
}

/// **One tower's faces, by image name** (`MERCS_PRJ`, either build's
/// archive; `MERCS_CROWN_SCENE`, `bet1scn1` by default, and
/// `MERCS_CROWN_PLACEMENT`, `BET1ARE2#1`): each face's heights, its
/// channel and the `CEL` record its channel binds in that archive, so the
/// same tower can be read in the 8-bit build's own data.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn crown_faces() {
    use mercs_formats::prj_directory;
    let bytes = archive();
    let scene = std::env::var("MERCS_CROWN_SCENE").unwrap_or_else(|_| "bet1scn1".into());
    let placement = std::env::var("MERCS_CROWN_PLACEMENT").unwrap_or_else(|_| "BET1ARE2#1".into());
    let (resource, key) = placement.split_once('#').expect("RESOURCE#key");
    let key: i16 = key.parse().expect("a key");
    let names: HashMap<u16, String> =
        prj_directory::parse_group(&bytes, mercs_assets::face_images::IMAGE_GROUP)
            .map(|g| {
                g.symbols
                    .iter()
                    .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
                    .collect()
            })
            .unwrap_or_default();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene);
    let world = mercs_app::world::assemble(&bytes, &closure);
    let range = world
        .placement_faces
        .get(&(resource.to_ascii_uppercase(), key))
        .cloned()
        .expect("the placement draws faces");
    let (lo, hi) = world.faces[range.clone()]
        .iter()
        .flat_map(|f| f.positions[..f.corners].iter())
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            (
                [lo[0].min(p.x), lo[1].min(p.y), lo[2].min(p.z)],
                [hi[0].max(p.x), hi[1].max(p.y), hi[2].max(p.z)],
            )
        });
    println!("crown faces: {scene} {placement}: box {lo:?} to {hi:?}");
    for (index, face) in world.faces[range.clone()].iter().enumerate() {
        let (lo, hi) = face.positions[..face.corners]
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
        let bound = world
            .bindings
            .resolve_registry_id(face.channel)
            .ok()
            .and_then(|slot| world.bindings.images().get(slot));
        let (vlo, vhi) = face.texels[..face.corners]
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), t| {
                (lo.min(t[1]), hi.max(t[1]))
            });
        println!(
            "crown faces: {scene} {placement} face {index}: y {lo:.0} to {hi:.0}, channel {:#x}, \
             V {vlo:.0} to {vhi:.0}, texels {:?}, image {}, drawn image {:?}",
            face.channel,
            &face.texels[..face.corners],
            bound.map_or("none".to_owned(), |b| format!(
                "#{} {} ({}x{}, mode {:?})",
                b.image_id,
                names.get(&b.image_id).map_or("?", String::as_str),
                b.decoded.image.width,
                b.decoded.image.height,
                b.decoded.mode_word
            )),
            face.image
        );
    }
}
