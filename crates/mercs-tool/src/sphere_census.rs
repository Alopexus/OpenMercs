//! `sphere-census`: every map's bodies whose sphere masks a wide circle of
//! its dressing (lane wr3-dress, 2026-12-06).
//!
//! The relief's masks (`mercs_app::relief_masks::from_world`) hold the
//! ground flat, and keep the dressing off, inside every placed body's
//! bounding sphere that reaches the floor's band and has no collider of its
//! own. A body whose vertices spread far (a wreck's parts, a hill's ring)
//! makes a circle kilometres wide. This lists, for each of the 81 maps, every
//! such circle wider than `--least` metres (150 by default): which
//! placement it is (resource, authored key, node kind, flags, geometry
//! identifier), its centre, radius and height, and the share of the map's
//! dressing area (`mercs_dressing::scatter::mission_area`) it covers, the
//! circle alone and with the structures' clearance and falloff, and whether
//! it lies level on the floor (`MissionWorld::level_bodies`). With
//! `--counts` it also scatters each map at `y = 0` (no relief, no support:
//! the scatter alone) with every sphere and, where the map has any, with the
//! level bodies masked by their triangles as roads in place of their spheres
//! (the training maps' rule, `MaskCensus::level_bodies_as_roads`), and
//! prints both counts by layer.
//!
//! ```text
//! mercs-tool sphere-census <file.prj> [--least METRES] [--counts] [--scenes a,b,...]
//! ```
//!
//! One JSON object a scene on standard output.

use std::ffi::OsString;
use std::fs;

use mercs_assets::{groups, mission_runtime};
use mercs_dressing::scatter::{Layer, Scatter, Settings};
use mercs_terrain::mask::{MaskInputs, MaskRules};
use serde_json::json;

type DynError = Box<dyn std::error::Error>;

/// The grid the area shares are sampled on, world units (25 m).
const STEP: f64 = 2_500.0;

/// Run `sphere-census` with the arguments after the command's name.
pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), DynError> {
    let mut positional = Vec::new();
    let mut least = 150.0_f64;
    let mut counts = false;
    let mut only: Option<Vec<String>> = None;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--least" => {
                least = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .ok_or("--least needs metres")?;
            }
            "--counts" => counts = true,
            "--scenes" => {
                only = Some(
                    args.next()
                        .ok_or("--scenes needs a list")?
                        .split(',')
                        .map(str::to_owned)
                        .collect(),
                );
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}").into());
            }
            _ => positional.push(arg),
        }
    }
    let [prj]: [String; 1] = positional
        .try_into()
        .map_err(|_| "sphere-census needs <file.prj>")?;
    let bytes = fs::read(&prj).map_err(|error| format!("{prj}: {error}"))?;
    let resources = mission_runtime::bwd_resources(&bytes);
    let least_units = least * 100.0;
    for &(scene, biome) in mercs_dressing::biome::SCENES {
        if only.as_ref().is_some_and(|o| !o.iter().any(|s| s == scene)) {
            continue;
        }
        let closure = mission_runtime::closure_of(&resources, scene);
        if closure.is_empty() {
            println!("{}", json!({"scene": scene, "error": "not in the archive"}));
            continue;
        }
        let assembly = groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let Some((runtime, _)) = mission_runtime::assemble(
            &bytes,
            &closure,
            &assembly,
            &catalog,
            crate::relief_preview::stand_ins(),
        ) else {
            println!("{}", json!({"scene": scene, "error": "does not assemble"}));
            continue;
        };
        let world = mercs_app::world::assemble(&bytes, &closure);
        let census = mercs_app::relief_masks::mask_inputs(&world, &runtime);
        let inputs = &census.inputs;
        let area = mercs_dressing::scatter::mission_area(&inputs.markers, &inputs.spawns);

        // The bodies the mask keeps, by key, as `from_world` walks them.
        let resolved = mercs_assets::scene::resolve_closure(&closure);
        let with_scenery: std::collections::HashSet<&(String, i16)> =
            world.scenery_keys.iter().collect();
        let backdrop: std::collections::HashSet<String> = world
            .resources
            .iter()
            .filter(|r| r.backdrop)
            .map(|r| r.name.to_ascii_uppercase())
            .collect();
        let mut wide = Vec::new();
        let mut bodies: Vec<_> = world.bodies.iter().collect();
        bodies.sort_by(|a, b| a.0.cmp(b.0));
        for (key, body) in bodies {
            if with_scenery.contains(key) || backdrop.contains(&key.0.to_ascii_uppercase()) {
                continue;
            }
            let low = body.centre.y - body.radius;
            let high = body.centre.y + body.radius;
            if low > mercs_app::relief_masks::FLOOR_BAND
                || high < -mercs_app::relief_masks::FLOOR_BAND
            {
                continue;
            }
            if f64::from(body.radius) <= least_units {
                continue;
            }
            let centre = [f64::from(body.centre.x), f64::from(body.centre.z)];
            let radius = f64::from(body.radius);
            let placements: Vec<_> = resolved
                .iter()
                .filter(|r| r.name.eq_ignore_ascii_case(&key.0))
                .filter_map(|r| r.resolution.as_ref())
                .flat_map(|res| res.placements.iter())
                .filter(|p| p.record.authored_instance_key == key.1)
                .map(|p| {
                    json!({
                        "node_kind": p.node_kind,
                        "authored_node_kind": p.record.authored_node_kind,
                        "flags": format!("{:#x}", p.record.flags),
                        "geometry_id": p.record.geometry_id,
                        "build_scale": p.record.build_scale,
                        "translation": p.record.translation,
                    })
                })
                .collect();
            let resource = world
                .resources
                .iter()
                .find(|r| r.name.eq_ignore_ascii_case(&key.0));
            wide.push((
                centre,
                radius,
                json!({
                    "resource": key.0,
                    "key": key.1,
                    "centre_m": [centre[0] / 100.0, f64::from(body.centre.y) / 100.0, centre[1] / 100.0],
                    "radius_m": radius / 100.0,
                    "low_m": f64::from(low) / 100.0,
                    "high_m": f64::from(high) / 100.0,
                    "placements": placements,
                    "level_on_the_floor": world.level_bodies.contains_key(key),
                    "resource_triangles": resource.map(|r| r.triangles),
                    "resource_instances": resource.map(|r| r.instances),
                }),
            ));
        }

        // The area's shares, sampled on a 25 m grid.
        let rules = MaskRules::V1;
        let held = rules.structure_clearance + rules.falloff;
        let (mut samples, mut inside_any, mut held_any) = (0usize, 0usize, 0usize);
        let mut inside_each = vec![0usize; wide.len()];
        let mut x = area.min[0] + STEP * 0.5;
        while x < area.max[0] {
            let mut z = area.min[1] + STEP * 0.5;
            while z < area.max[1] {
                samples += 1;
                let (mut a, mut h) = (false, false);
                for (k, (c, r, _)) in wide.iter().enumerate() {
                    let d = (x - c[0]).hypot(z - c[1]);
                    if d <= *r {
                        inside_each[k] += 1;
                        a = true;
                    }
                    if d <= r + held {
                        h = true;
                    }
                }
                inside_any += usize::from(a);
                held_any += usize::from(h);
                z += STEP;
            }
            x += STEP;
        }
        let share = |n: usize| {
            if samples == 0 {
                0.0
            } else {
                n as f64 / samples as f64
            }
        };
        let rows: Vec<_> = wide
            .iter()
            .zip(&inside_each)
            .map(|((_, _, row), n)| {
                let mut row = row.clone();
                row["share_of_area"] = json!(share(*n));
                row
            })
            .collect();

        // The kind-5 sheets' plan within the area (the hills on the training
        // maps), hectares: each triangle whose centroid is inside, summed.
        let sheets_ha: f64 = inputs
            .sheets
            .iter()
            .filter(|t| {
                let c = [
                    (t[0][0] + t[1][0] + t[2][0]) / 3.0,
                    (t[0][1] + t[1][1] + t[2][1]) / 3.0,
                ];
                area.contains(c[0], c[1])
            })
            .map(|t| {
                ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1])
                    - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]))
                    .abs()
                    * 0.5
                    / 1.0e8
            })
            .sum();
        let mut out = json!({
            "scene": scene,
            "biome": biome.map(|b| b.name()),
            "area_ha": area.hectares(),
            "sheets_ha": sheets_ha,
            "spheres": inputs.spheres.len(),
            "level_spheres_m": census
                .level_spheres
                .iter()
                .map(|&i| inputs.spheres[i].radius / 100.0)
                .collect::<Vec<_>>(),
            "wide": rows,
            "wide_share_of_area": share(inside_any),
            "wide_held_share_of_area": share(held_any),
        });
        if counts && biome.is_some() {
            let tally = |inputs: &MaskInputs| -> Option<serde_json::Value> {
                let scatter = Scatter::for_scene(scene, inputs, Settings::default()).ok()?;
                let placed = scatter.place(&area, |_, _| 0.0);
                let c = Scatter::census(&placed);
                Some(json!(
                    Layer::ALL
                        .iter()
                        .map(|l| (l.name(), c.get(l.name()).copied().unwrap_or(0)))
                        .collect::<std::collections::BTreeMap<_, _>>()
                ))
            };
            out["counts_every_sphere"] = json!(tally(inputs));
            if !census.level_spheres.is_empty() {
                out["counts_level_bodies_as_roads"] = json!(tally(&census.level_bodies_as_roads()));
            }
        }
        println!("{out}");
    }
    Ok(())
}
