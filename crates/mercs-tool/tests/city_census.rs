//! **The city maps' census** (round nine's lane city-census,
//! `docs/world/CITY_DETAILING_CENSUS.md`): every mission scene of `MW2.PRJ`
//! and every MercNet map of `Missions\` beside it, by what is in it, not by
//! its name: the city slab's faces (`STREET00`, `STREET01`, `SIDEWAL0` in
//! the floor's plane, as the street props find them), the towers (placements
//! with a crown band, `mercs_app::tower_crowns`), the faces bound to the
//! city's facade images (`FLOORn`, `WINDOWn`, `ROOFn`, `ROOFTOP0`), the
//! structures' boxes over the slab, and what the detailing's own placers
//! (`mercs_dressing::urban::{place, lots, edge}`, the roofs and their tiers)
//! would stand on it today.
//!
//! **Ignored by default**; it needs the archive and its `Missions` folder:
//!
//! ```text
//! archive-one.sh <out> mercs-tool -- city_census --nocapture
//! ```
//!
//! Each scene prints one `CITY|` line (a scene with no slab, tower or facade
//! face prints a short `NONE|` line), and each facade family's owners one
//! `OWNERS|` line.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use mercs_assets::mission_runtime as assembly;
use mercs_assets::mwm::{self, MercNetMap};
use mercs_terrain::streets::{StreetFace, StreetKind};

fn archive_path() -> PathBuf {
    PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive"))
}

/// Each image's names in the families table, by its pixel key.
fn image_names(world: &mercs_app::world::MissionWorld) -> Vec<Vec<String>> {
    let table: HashMap<mercs_texgen::TextureKey, Vec<String>> = mercs_texgen::families::table()
        .expect("the families table")
        .into_iter()
        .map(|row| (row.key, row.names))
        .collect();
    world
        .images
        .iter()
        .map(|image| {
            let rgba: Vec<u8> = image.texels.iter().flatten().copied().collect();
            mercs_texgen::pixel_key(image.width, image.height, &rgba)
                .ok()
                .and_then(|key| table.get(&key).cloned())
                .unwrap_or_default()
        })
        .collect()
}

/// The city family a name belongs to, as `FLOOR`, `WINDOW`, `ROOFTOP`,
/// `ROOF`, `STREET` or `SIDEWAL`, with the name.
fn family(names: &[String]) -> Option<(&'static str, String)> {
    for name in names {
        let upper = name.to_ascii_uppercase();
        for prefix in ["ROOFTOP", "FLOOR", "WINDOW", "ROOF", "STREET", "SIDEWAL"] {
            if let Some(rest) = upper.strip_prefix(prefix)
                && !rest.is_empty()
                && rest.chars().all(|c| c.is_ascii_digit())
            {
                return Some((prefix, upper));
            }
        }
    }
    None
}

fn street_kind(names: &[String]) -> Option<StreetKind> {
    names
        .iter()
        .find_map(|n| StreetKind::of_name(&n.to_ascii_uppercase()))
}

/// A polygon's area in the floor's plane, square metres (centimetres in).
fn area_m2(corners: &[[f64; 2]]) -> f64 {
    let n = corners.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() * 0.5 / 1.0e4
}

/// The authored light reads as night (the client's `authored_night`).
fn night(parameters: &mercs_formats::skygnd::Parameters, scene: &str) -> bool {
    let light = mercs_app::environment::lighting_for(parameters, scene);
    (0..3).all(|c| light.ambient[c] + light.lights[0].colour[c] + light.lights[1].colour[c] < 0.5)
}

struct Owners(BTreeMap<String, BTreeSet<String>>);

fn census_one(
    bytes: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    scene: &str,
    source: &str,
    parameters: &mercs_formats::skygnd::Parameters,
    owners: &mut Owners,
    failures: &mut Vec<String>,
) {
    let closure = assembly::closure_of(resources, scene);
    let world = mercs_app::world::assemble(bytes, &closure);
    let names = image_names(&world);

    // Faces by city family, and the placements (resources) holding facades.
    let mut faces_by: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut facade_names: BTreeSet<String> = BTreeSet::new();
    let mut facade_faces: Vec<usize> = Vec::new();
    for (index, face) in world.faces.iter().enumerate() {
        let Some(image) = face.image else { continue };
        if let Some((fam, name)) = names.get(image).and_then(|n| family(n)) {
            *faces_by.entry(fam).or_default() += 1;
            if matches!(fam, "FLOOR" | "WINDOW" | "ROOF" | "ROOFTOP") {
                facade_names.insert(name);
                facade_faces.push(index);
            }
        }
    }
    let mut facade_resources: BTreeSet<String> = BTreeSet::new();
    for &index in &facade_faces {
        if let Some(((resource, _), _)) = world
            .placement_faces
            .iter()
            .filter(|(_, range)| range.contains(&index))
            .min_by_key(|(_, range)| range.len())
        {
            facade_resources.insert(resource.clone());
        }
    }

    let streets: Vec<StreetFace> = mercs_app::relief_masks::street_faces(&world, |image| {
        names.get(image).and_then(|n| street_kind(n))
    });
    let towers = world.crowns.towers;
    let floor = mercs_terrain::world_floor(scene, closure.iter().map(|(name, _)| name.as_str()));
    let biome = mercs_dressing::biome::for_scene(scene).map(|b| b.name());
    if streets.is_empty() && towers == 0 && facade_faces.is_empty() {
        let census = mercs_app::relief_masks::from_world(&world);
        println!(
            "NONE|{scene}|{source}|floor={floor:?}|biome={biome:?}|map={}|boxes={}",
            mercs_dressing::biome::is_map(scene),
            census.inputs.boxes.len()
        );
        return;
    }
    for name in &facade_names {
        owners
            .0
            .entry(name.clone())
            .or_default()
            .insert(scene.to_owned());
    }
    let mut area = [0.0f64; 3];
    for face in &streets {
        let slot = match face.kind {
            StreetKind::Road => 0,
            StreetKind::Edge => 1,
            StreetKind::Sidewalk => 2,
        };
        area[slot] += area_m2(&face.corners);
    }
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in streets.iter().flat_map(|face| &face.corners) {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    // With no slab, the city is where its facades stand.
    let mut region = (low, high);
    if streets.is_empty() {
        for &index in &facade_faces {
            let face = &world.faces[index];
            for p in &face.positions[..face.corners] {
                let p = [f64::from(p.x), f64::from(p.z)];
                region.0 = [region.0[0].min(p[0]), region.0[1].min(p[1])];
                region.1 = [region.1[0].max(p[0]), region.1[1].max(p[1])];
            }
        }
    }
    let census = mercs_app::relief_masks::from_world(&world);
    let boxes = &census.inputs.boxes;
    let on_slab = boxes
        .iter()
        .filter(|b| {
            let c = [(b.min[0] + b.max[0]) * 0.5, (b.min[1] + b.max[1]) * 0.5];
            c[0] >= region.0[0] && c[0] <= region.1[0] && c[1] >= region.0[1] && c[1] <= region.1[1]
        })
        .count();
    let box_area: f64 = boxes
        .iter()
        .filter(|b| {
            let c = [(b.min[0] + b.max[0]) * 0.5, (b.min[1] + b.max[1]) * 0.5];
            c[0] >= region.0[0] && c[0] <= region.1[0] && c[1] >= region.0[1] && c[1] <= region.1[1]
        })
        .map(|b| (b.max[0] - b.min[0]) * (b.max[1] - b.min[1]) / 1.0e4)
        .sum();

    let mut plan_roofs: Vec<[f64; 5]> = Vec::new();
    let (urban, lots, edge, roofs, roof_area, bare, tiers, clutter) = if !region.0[0].is_finite() {
        (0, 0, 0, 0, 0.0, 0, 0, 0)
    } else {
        let (low, high) = region;
        let (urban, lots, edge) = if streets.is_empty() {
            (0, 0, 0)
        } else {
            (
                mercs_dressing::urban::place(scene, &streets, boxes).len(),
                mercs_dressing::urban::lots(scene, &streets, boxes).len(),
                mercs_dressing::urban::edge(scene, &streets, boxes).len(),
            )
        };
        let triangles: Vec<[[f64; 3]; 3]> = world
            .triangles
            .iter()
            .map(|t| {
                t.positions
                    .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)])
            })
            .collect();
        let mut map = mercs_dressing::roofs::RoofMap::find(
            &triangles,
            [low[0] - 3_000.0, low[1] - 3_000.0],
            [high[0] + 3_000.0, high[1] + 3_000.0],
        );
        let bare = mercs_app::roof_tiers::bare_roofs(&world, &map);
        let tiers = mercs_dressing::roofs::place_tiers(
            scene,
            &mut map,
            &bare,
            mercs_dressing::roofs::TIER_VERSION,
        );
        let clutter = mercs_dressing::roofs::clutter(scene, &map, &tiers, &[], &bare);
        let roof_area: f64 = map.roofs.iter().map(|r| r.area() / 1.0e4).sum();
        plan_roofs = map
            .roofs
            .iter()
            .map(|r| {
                [
                    r.min[0] / 100.0,
                    r.min[1] / 100.0,
                    r.max[0] / 100.0,
                    r.max[1] / 100.0,
                    r.height / 100.0,
                ]
            })
            .collect();
        (
            urban,
            lots,
            edge,
            map.roofs.len(),
            roof_area,
            bare.len(),
            tiers.len(),
            clutter.len(),
        )
    };
    if let Ok(dir) = std::env::var("CITY_CENSUS_PLANS") {
        let metres = |p: &[f64; 2]| [p[0] / 100.0, p[1] / 100.0];
        let plan = serde_json::json!({
            "scene": scene,
            "source": source,
            "streets": streets.iter().map(|f| serde_json::json!({
                "kind": format!("{:?}", f.kind),
                "corners": f.corners.iter().map(metres).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "boxes": boxes.iter().map(|b| [b.min[0] / 100.0, b.min[1] / 100.0, b.max[0] / 100.0, b.max[1] / 100.0]).collect::<Vec<_>>(),
            "roofs": plan_roofs,
        });
        let path = PathBuf::from(dir).join(format!("{scene}.json"));
        std::fs::write(&path, plan.to_string()).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    }
    // **The tiers the simulation raises** on a listed scene
    // (`mercs_app::roof_tiers::layout`, whose region is the whole map's
    // tall scenery: the census's finding 2): how many stand off the slab's
    // box (30 m round it), and on which placement, so a base or a factory
    // beside the city that takes tiers is seen (ADR 0173).
    // From layout 4 the layout keeps the tiers and the clutter to the city's
    // blocks (ADR 0180): each line counts the tiers and the dressing's roof
    // clutter (`mercs_dressing::roofs::clutter` on the layout, as the
    // client places it) off the slab's faces, which must be none, and a
    // scene that took tiers at layout 3 prints that layout's line too, whose
    // counts layout 4 must keep.
    let now = mercs_dressing::roofs::TIER_VERSION;
    let mut kept: Option<(usize, usize)> = None;
    for version in [now - 1, now] {
        if streets.is_empty() || !mercs_app::roof_tiers::scene_takes_tiers(scene, version) {
            continue;
        }
        let Some(layout) = mercs_app::roof_tiers::layout(scene, &world, version) else {
            continue;
        };
        {
            let off = |p: [f64; 2]| {
                p[0] < low[0] - 3_000.0
                    || p[1] < low[1] - 3_000.0
                    || p[0] > high[0] + 3_000.0
                    || p[1] > high[1] + 3_000.0
            };
            // Off the slab's faces, though inside its box: on a block the
            // slab leaves out, as mcc4's base's (ADR 0180).
            let on_faces = |p: [f64; 2]| {
                streets.iter().any(|face| {
                    let c = &face.corners;
                    let mut inside = false;
                    let mut j = c.len() - 1;
                    for i in 0..c.len() {
                        if (c[i][1] > p[1]) != (c[j][1] > p[1])
                            && p[0]
                                < (c[j][0] - c[i][0]) * (p[1] - c[i][1]) / (c[j][1] - c[i][1])
                                    + c[i][0]
                        {
                            inside = !inside;
                        }
                        j = i;
                    }
                    inside
                })
            };
            let outside: Vec<_> = layout
                .tiers
                .iter()
                .filter(|t| off(t.at) || !on_faces(t.at))
                .collect();
            let clutter: Vec<_> = mercs_dressing::roofs::clutter(
                scene,
                &layout.map,
                &layout.tiers,
                &layout.pads,
                &layout.bare,
            )
            .into_iter()
            .filter(|p| p.kind.tier_kind().is_none())
            .collect();
            let clutter_off: Vec<_> = clutter.iter().filter(|p| !on_faces(p.at)).collect();
            // The sim's slab, by the images' archived names, against the
            // census's, by their pixels.
            let slab = mercs_app::roof_tiers::slab(&world);
            let found = layout.map.roofs.len() - layout.tiers.len();
            let blocks_off = if mercs_terrain::roofs::blocks_only(version) {
                mercs_terrain::roofs::off_the_blocks(&layout.map, &slab)
                    .into_iter()
                    .filter(|&r| r < found)
                    .count()
            } else {
                0
            };
            println!(
                "TIERS|{scene}|layout={version}|tiers={}|off_slab={}|off_faces={}|roofs={found}|bare={}|blocks_off={blocks_off}|pads={}|clutter={}|clutter_off_faces={}|slab_by_name={} by_pixels={}",
                layout.tiers.len(),
                layout.tiers.iter().filter(|t| off(t.at)).count(),
                outside.len(),
                layout.bare.len(),
                layout.pads.len(),
                clutter.len(),
                clutter_off.len(),
                slab.len(),
                streets.len()
            );
            if version == now {
                if slab.len() != streets.len() {
                    failures.push(format!(
                        "{scene}: the sim's slab {} faces, the census's {}",
                        slab.len(),
                        streets.len()
                    ));
                }
                if !outside.is_empty() || !clutter_off.is_empty() {
                    failures.push(format!(
                        "{scene}: {} tiers and {} roof props off the slab's faces at layout {now}",
                        outside.len(),
                        clutter_off.len()
                    ));
                }
                if let Some((tiers, props)) = kept
                    && (tiers, props) != (layout.tiers.len(), clutter.len())
                {
                    failures.push(format!(
                        "{scene}: layout {now} {} tiers and {} roof props, layout {} {tiers} and {props}",
                        layout.tiers.len(),
                        clutter.len(),
                        now - 1
                    ));
                }
            } else {
                kept = Some((layout.tiers.len(), clutter.len()));
            }
            for p in clutter_off.iter().take(12) {
                println!(
                    "CLUTTER_OFF|{scene}|layout={version}|x={:.0} z={:.0} m|roof at {:.1} m|{:?}",
                    p.at[0] / 100.0,
                    p.at[1] / 100.0,
                    p.y / 100.0,
                    p.kind
                );
            }
            let holder = |p: [f64; 2]| {
                world
                    .placement_faces
                    .iter()
                    .filter_map(|((resource, key), range)| {
                        let mut lo = [f64::INFINITY; 2];
                        let mut hi = [f64::NEG_INFINITY; 2];
                        for face in &world.faces[range.clone()] {
                            for q in &face.positions[..face.corners] {
                                lo = [lo[0].min(f64::from(q.x)), lo[1].min(f64::from(q.z))];
                                hi = [hi[0].max(f64::from(q.x)), hi[1].max(f64::from(q.z))];
                            }
                        }
                        (p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1]).then(
                            || {
                                (
                                    (hi[0] - lo[0]) * (hi[1] - lo[1]),
                                    format!("{resource}#{key}"),
                                )
                            },
                        )
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map_or_else(|| "(none)".to_owned(), |(_, name)| name)
            };
            for t in outside {
                println!(
                    "TIER_OFF|{scene}|layout={version}|x={:.0} z={:.0} m|roof at {:.1} m|{:?}|on {}",
                    t.at[0] / 100.0,
                    t.at[1] / 100.0,
                    t.y / 100.0,
                    t.kind,
                    holder(t.at)
                );
            }
        }
    }
    let fam = |f: &str| faces_by.get(f).copied().unwrap_or(0);
    // The images the tall faces (a corner 3 m up or more) wear, most first.
    let mut tall: BTreeMap<String, usize> = BTreeMap::new();
    for face in &world.faces {
        if face.positions[..face.corners].iter().any(|p| p.y >= 300.0) {
            let name = face
                .image
                .and_then(|i| names.get(i))
                .and_then(|n| n.first().cloned())
                .unwrap_or_else(|| "(flat)".to_owned());
            *tall.entry(name).or_default() += 1;
        }
    }
    let mut tall: Vec<(String, usize)> = tall.into_iter().collect();
    tall.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    tall.truncate(10);
    println!("TALL|{scene}|{tall:?}");
    println!(
        "CITY|{scene}|{source}|floor={floor:?}|biome={biome:?}|map={}|night={}|towers={towers}|faces floor={} window={} roof={} rooftop={} street={} sidewal={}|slab faces={} road_m2={:.0} edge_m2={:.0} sidewalk_m2={:.0} box_m={:.0}x{:.0}|boxes={} on_slab={on_slab} footprint_m2={box_area:.0}|urban={urban} lots={lots} edge={edge}|roofs={roofs} roof_m2={roof_area:.0} bare={bare} tiers={tiers} clutter={clutter}|facades={:?}|resources={:?}",
        mercs_dressing::biome::is_map(scene),
        night(parameters, scene),
        fam("FLOOR"),
        fam("WINDOW"),
        fam("ROOF"),
        fam("ROOFTOP"),
        fam("STREET"),
        fam("SIDEWAL"),
        streets.len(),
        area[0],
        area[1],
        area[2],
        if streets.is_empty() {
            0.0
        } else {
            (high[0] - low[0]) / 100.0
        },
        if streets.is_empty() {
            0.0
        } else {
            (high[1] - low[1]) / 100.0
        },
        boxes.len(),
        facade_names,
        facade_resources,
    );
}

#[test]
#[ignore = "needs MERCS_PRJ and the install tree's Missions directory"]
fn city_census() {
    let path = archive_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let base = assembly::bwd_resources(&bytes);
    let parameters = mercs_app::environment::read_beside(&path);
    let mut owners = Owners(BTreeMap::new());
    let mut failures: Vec<String> = Vec::new();
    let scenes = assembly::mission_scenes(&base);
    println!("census: {} mission scenes", scenes.len());
    for scene in &scenes {
        census_one(
            &bytes,
            &base,
            scene,
            "campaign",
            &parameters,
            &mut owners,
            &mut failures,
        );
    }
    let maps = mwm::maps_beside_archive(&path);
    println!("census: {} MercNet maps", maps.len());
    for map_path in &maps {
        let map = MercNetMap::read(map_path).unwrap_or_else(|e| panic!("{map_path:?}: {e}"));
        let mut resources = base.clone();
        map.layer_under(&mut resources);
        let source = format!(
            "mercnet {} ({})",
            map.id,
            map.display_name().unwrap_or_default()
        );
        census_one(
            &bytes,
            &resources,
            &map.scene(),
            &source,
            &parameters,
            &mut owners,
            &mut failures,
        );
    }
    for (name, scenes) in &owners.0 {
        println!("OWNERS|{name}|{}|{scenes:?}", scenes.len());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
