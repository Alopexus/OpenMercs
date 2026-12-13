//! `relief-preview`: the relief of one scene, as images (ADR 0048).
//!
//! Assembles the mission the way the client does, builds the relief's real
//! masks from it (`mercs_app::relief_masks`), and writes the height, the mask
//! and a shaded picture of the play area, with a JSON summary of what went
//! in and what was measured, into a **new** directory. It refuses one that
//! exists, so a render the owner has open is never overwritten.
//!
//! ```text
//! mercs-tool relief-preview <file.prj> <scene> <new-output-directory>
//!     [--scale S] [--class NAME] [--size PX] [--half UNITS] [--recipe 1..6]
//!     [--rise UNITS] [--features SIZE,SHARPNESS,DENSITY] [--cliffs HEIGHT,FREQUENCY,STEEPNESS]
//! ```
//!
//! **Recipe 6** (R9, the current one) adds cliffs to recipe 5's ground
//! (`mercs_terrain::cliffs`); `--cliffs` sets their levers as
//! `MERCS_RELIEF_CLIFFS` does. The summary's `cliffs` names them, their
//! height and riser width, and counts the pixels past the AI's walkable 40°
//! and the ground contact's 45°, with the steepest slope off the risers; it
//! also writes `cliffs.png`, the shaded picture with every pixel past 40° in
//! red.
//!
//! **The window stands on the relief's lattice** (R9): where a pixel is a
//! whole number of the simulation's 4 m steps, the square is moved by less
//! than a pixel so every pixel's centre is a vertex of the simulation's
//! triangles ([`Region::on_lattice`]), and the steepest slope takes both
//! halves of each cell, so it measures the ground a Mech walks on.
//!
//! **Recipe 5** (R8) adds ridges, troughs and hills
//! everywhere, the play area included, on recipe 4's ground
//! (`mercs_terrain::features`); `--features` sets its levers as
//! `MERCS_RELIEF_FEATURES` does, and the summary's `features` names them,
//! the features' height, breadth and envelope reach.
//!
//! **Recipe 4** (T5) holds the masks' rise at one width at every strength
//! and gives the Solaris arenas and the space stations no relief; the
//! summary's `held_flat` says why for those. `--rise` is an instrument: recipe
//! 4's ground with the rise at another width (`Relief::with_rise`), what a
//! candidate width was measured by. The summary's `rise_census` gives the
//! slopes inside the masks' rise, where a Mech walks out of a play area.
//! Its `texturing_census` (T6) gives the slopes the client chooses the
//! relief ground's material by: past strength 5, the slope times
//! `5 / strength`.
//!
//! Under recipe 3 (N16) it also writes `regions.png`, the shaded picture
//! coloured by the landforms' weights (plains sand, rolling green, hills
//! brown), and the summary's `landform_census` repeats the census per
//! dominant landform, with each one's share of the area.
//!
//! The class is the scene's own floor class from G1's table
//! (`mercs_terrain::floor_class`), as a flight takes it, unless `--class`
//! names another; a scene with no floor row takes grass. The recipe is the
//! current one (3) unless `--recipe` names another (N09, N16).
//!
//! **The plan** (`plan.png`, the city maps' uplift, 2026-10-28): the mask's
//! inputs drawn flat, unblurred, on the same square: the road triangles in
//! the floor's plane grey, the structures' boxes pale with a dark edge,
//! the bodies' spheres brown, the kind-5 sheets blue, the routes cyan, the
//! markers red and the spawns yellow, on dark green. Where the mask merges
//! a city into one block, this shows its streets and footprints.
//!
//! **The census** (N09): the realised heights and the slopes between
//! neighbouring pixels, over the whole picture and over the play area
//! (the box round the markers and spawns): percentiles, and the shares
//! steeper than 5°, 12°, 20° and 30°. A slope between pixels is measured
//! at the picture's spacing; `--size` sets it.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use mercs_assets::{groups, mission_runtime};
use mercs_dressing::urban::{EdgePlacement, Lot, LotKind, UrbanKind, UrbanPlacement};
use mercs_sim::mission_runtime::StandIns;
use mercs_terrain::preview::{self, Region};
use mercs_terrain::streets::{StreetFace, StreetKind};
use mercs_terrain::{
    Cliffs, Features, GroundClass, RULE_VERSION, Recipe, Relief, ReliefParams, parse_scale,
};
use serde_json::json;

type DynError = Box<dyn std::error::Error>;

/// The play area's margin round its markers and spawns, and the least half
/// side a preview takes: 600 m and 1.5 km.
const MARGIN: f64 = 60_000.0;
const LEAST_HALF: f64 = 150_000.0;
/// The floor quad's own half side; a preview never reaches past it.
const FLOOR_HALF: f64 = 640_000.0;

struct Options {
    prj: PathBuf,
    scene: String,
    out: PathBuf,
    scale: f64,
    class: Option<GroundClass>,
    size: u32,
    half: Option<f64>,
    recipe: Recipe,
    /// Recipe 4's rise in world units, for an instrument
    /// ([`Relief::with_rise`]); recipe 4's own otherwise.
    rise: Option<f64>,
    /// Recipe 5's levers, and recipe 6's cliffs in them.
    features: Features,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, DynError> {
    let mut positional = Vec::new();
    let mut scale = 1.0;
    let mut class = None;
    let mut size = 1024;
    let mut half = None;
    let mut recipe = Recipe::CURRENT;
    let mut rise = None;
    let mut features = Features::DEFAULT;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--scale" => {
                let text = value("--scale")?;
                scale = parse_scale(&text).ok_or(format!("--scale {text}: not a number >= 0"))?;
            }
            "--class" => {
                let text = value("--class")?;
                class = Some(
                    GroundClass::from_name(&text)
                        .ok_or(format!("--class {text}: not a ground class"))?,
                );
            }
            "--size" => {
                let text = value("--size")?;
                size = text
                    .parse::<u32>()
                    .ok()
                    .filter(|s| (16..=8192).contains(s))
                    .ok_or(format!("--size {text}: 16 to 8192 pixels"))?;
            }
            "--half" => {
                let text = value("--half")?;
                half = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|h| h.is_finite() && *h > 0.0)
                        .ok_or(format!("--half {text}: a positive number of units"))?,
                );
            }
            "--rise" => {
                let text = value("--rise")?;
                rise = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|r| r.is_finite() && *r > 0.0)
                        .ok_or(format!("--rise {text}: a positive number of units"))?,
                );
            }
            "--features" => {
                let text = value("--features")?;
                let cliffs = features.cliffs;
                features = Features {
                    cliffs,
                    ..Features::parse(&text)
                        .ok_or(format!("--features {text}: size,sharpness,density"))?
                };
            }
            "--cliffs" => {
                let text = value("--cliffs")?;
                features.cliffs = Cliffs::parse(&text)
                    .ok_or(format!("--cliffs {text}: height,frequency,steepness"))?;
            }
            "--recipe" => {
                let text = value("--recipe")?;
                recipe = text
                    .parse::<u32>()
                    .ok()
                    .and_then(Recipe::from_version)
                    .ok_or(format!(
                        "--recipe {text}: 1 to {}",
                        Recipe::NEWEST.version()
                    ))?;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}").into());
            }
            _ => positional.push(arg),
        }
    }
    let [prj, scene, out]: [String; 3] = positional
        .try_into()
        .map_err(|_| "relief-preview needs <file.prj> <scene> <new-output-directory>")?;
    Ok(Options {
        prj: PathBuf::from(prj),
        scene,
        out: PathBuf::from(out),
        scale,
        class,
        size,
        half,
        recipe,
        rise,
        features,
    })
}

/// The client's stand-ins, as the archive suites take them. Only the
/// placement matters here: the player stands where his group put him.
pub(crate) fn stand_ins() -> StandIns {
    StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: 1_000.0,
        stand_in_actor: None,
        ai_circle_strafe: false,
        leg_loss: mercs_sim::mission_runtime::LegLoss::TwoStage,
        facing_heading: mercs_sim::mission_runtime::FacingHeading::Torso,
        durability_scale: 1.0,
        difficulty: None,
        place_player_at_spawn: true,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
        heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: false,
        ai_clears_wrecks: false,
        flyers_give_way: false,
        ground_relief: false,
        reticle_takes_first_press: false,
        lock_with_any_launcher: false,
        lock_needs_sight: false,
        narc_plants_beacon: true,
        group_volleys: true,
    }
}

fn degrees(tan: f64) -> f64 {
    tan.atan().to_degrees()
}

/// Run `relief-preview` with the arguments after the command's name.
pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), DynError> {
    let options = parse(args)?;
    let bytes =
        fs::read(&options.prj).map_err(|error| format!("{}: {error}", options.prj.display()))?;
    let resources = mission_runtime::bwd_resources(&bytes);
    let closure = mission_runtime::closure_of(&resources, &options.scene);
    if closure.is_empty() {
        return Err(format!("{}: no such scene in the archive", options.scene).into());
    }
    let assembly = groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (runtime, report) =
        mission_runtime::assemble(&bytes, &closure, &assembly, &catalog, stand_ins())
            .ok_or_else(|| format!("{}: the mission does not assemble", options.scene))?;
    let world = mercs_app::world::assemble(&bytes, &closure);
    let census = mercs_app::relief_masks::mask_inputs_under(&world, &runtime, options.recipe);
    let streets = street_faces_of(&world);
    let urban = mercs_dressing::urban::place(&options.scene, &streets, &census.inputs.boxes);
    let lots = mercs_dressing::urban::lots(&options.scene, &streets, &census.inputs.boxes);
    let edge = mercs_dressing::urban::edge(&options.scene, &streets, &census.inputs.boxes);
    let inputs = &census.inputs;

    let class = options
        .class
        .or_else(|| mercs_terrain::floor_class(&options.scene))
        .unwrap_or(GroundClass::Grass);
    let params = ReliefParams {
        class,
        scale: options.scale,
        recipe: options.recipe,
        features: options.features,
        ..ReliefParams::default()
    };
    let scene = options.scene.to_ascii_lowercase();
    let relief = match options.rise {
        Some(rise) => Relief::with_rise(&scene, &params, inputs, rise),
        None => Relief::new(&scene, &params, inputs),
    };
    if let Some(reason) = relief.held_flat() {
        println!(
            "relief-preview: recipe {} gives {} no relief: {reason}",
            options.recipe.version(),
            options.scene
        );
    }

    // The play area: everything a mission names a position for.
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in inputs.markers.iter().chain(&inputs.spawns) {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    let (centre, extent) = if low[0].is_finite() {
        (
            [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5],
            ((high[0] - low[0]).max(high[1] - low[1])) * 0.5,
        )
    } else {
        ([0.0, 0.0], 0.0)
    };
    let half = options
        .half
        .unwrap_or_else(|| (extent + MARGIN).max(LEAST_HALF))
        .min(FLOOR_HALF);
    let region = Region {
        centre,
        half,
        size: options.size,
    }
    .on_lattice();

    let picture = preview::render(&relief, &region);
    create_new_dir(&options.out)?;
    write_png(
        &options.out.join("height.png"),
        picture.size,
        &picture.height,
    )?;
    write_png(&options.out.join("mask.png"), picture.size, &picture.mask)?;
    write_png(&options.out.join("shade.png"), picture.size, &picture.shade)?;
    write_png(
        &options.out.join("plan.png"),
        region.size,
        &plan(inputs, &streets, &lots, &urban, &edge, &region),
    )?;
    // The roofs (layer 3), over the slab's box and 30 m round it.
    let roof_summary = if streets.is_empty() {
        serde_json::Value::Null
    } else {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for p in streets.iter().flat_map(|face| &face.corners) {
            low = [low[0].min(p[0]), low[1].min(p[1])];
            high = [high[0].max(p[0]), high[1].max(p[1])];
        }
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
        // As a flight leaves them: no tier nor clutter on a roof the
        // support does not hold where it is drawn.
        let bare = mercs_app::roof_tiers::bare_roofs(&world, &map);
        let tiers = mercs_dressing::roofs::place_tiers(
            &options.scene,
            &mut map,
            &bare,
            mercs_dressing::roofs::TIER_VERSION,
        );
        let props = mercs_dressing::roofs::clutter(&options.scene, &map, &tiers, &[], &bare);
        for (name, view) in [
            ("roofs.png", crate::roof_plan::whole(&map)),
            (
                "roofs-detail.png",
                crate::roof_plan::detail(&map, &props, 20_000.0, 10.0),
            ),
        ] {
            let pixels = crate::roof_plan::draw(&view, &map, &props, &streets);
            write_png_sized(&options.out.join(name), view.width, view.height, &pixels)?;
        }
        let mut census = roof_census(&map, &tiers, &props, &world, &report.statics);
        // Each structure with no roof over it: its box and the highest
        // surface drawn over it, so a missed roof is named, not lost.
        let roofless: Vec<serde_json::Value> = inputs
            .boxes
            .iter()
            .filter_map(|b| {
                let cells: Vec<usize> = (0..map.top.len())
                    .filter(|&i| {
                        let c = map.centre(i);
                        c[0] >= b.min[0] && c[0] <= b.max[0] && c[1] >= b.min[1] && c[1] <= b.max[1]
                    })
                    .collect();
                if cells.iter().any(|&i| map.roof[i] != mercs_dressing::roofs::NO_ROOF) {
                    return None;
                }
                let top = cells.iter().map(|&i| map.top[i]).fold(f64::NEG_INFINITY, f64::max);
                Some(json!({
                    "min": b.min,
                    "max": b.max,
                    "size_m": [((b.max[0] - b.min[0]) / 100.0).round(), ((b.max[1] - b.min[1]) / 100.0).round()],
                    "highest_drawn_m": top.is_finite().then_some((top / 10.0).round() / 10.0),
                    "cells": cells.len(),
                }))
            })
            .collect();
        census["structures_without_a_roof"] = json!(roofless);
        census
    };
    if relief.hills().is_some() {
        write_png(
            &options.out.join("regions.png"),
            picture.size,
            &picture.regions,
        )?;
    }
    let play_area = low[0].is_finite().then_some((low, high));
    let cliffs = relief.cliffs().map(|_| {
        let census = cliff_census(&relief, &picture, &region, play_area);
        let walkable = mercs_terrain::relief::AI_WALKABLE_DEGREES
            .to_radians()
            .tan();
        let marked: Vec<[u8; 4]> = picture
            .shade
            .iter()
            .zip(&picture.slopes)
            .map(|(pixel, slope)| {
                if *slope > walkable {
                    [230, 40, 30, 255]
                } else {
                    *pixel
                }
            })
            .collect();
        (census, marked)
    });
    if let Some((_, marked)) = &cliffs {
        write_png(&options.out.join("cliffs.png"), picture.size, marked)?;
    }

    let counts: serde_json::Map<String, serde_json::Value> = inputs
        .counts()
        .iter()
        .map(|(name, count)| ((*name).to_string(), json!(count)))
        .collect();
    let summary = json!({
        "schema": "mercs-relief-preview/1",
        "scene": options.scene,
        "rule_version": RULE_VERSION,
        "seed": format!("{:#018x}", relief.seed()),
        "class": class.name(),
        "scale": options.scale,
        "recipe": options.recipe.version(),
        "held_flat": relief.held_flat(),
        "rise_override_units": options.rise,
        "amplitude_requested_units": relief.requested_amplitude(),
        "amplitude_units": relief.amplitude(),
        "cap_amplitude_units": relief.cap_amplitude(),
        "breadth": relief.breadth(),
        "falloff_units": relief.falloff(),
        "longest_wave_units": mercs_terrain::noise::OCTAVES[0].wavelength * relief.breadth(),
        "capped": relief.capped(),
        "slope_bound_degrees": degrees(relief.slope_bound()),
        "peak_amplitude_units": relief.peak_amplitude(),
        "measured_cap_degrees": relief.measured_cap_degrees(),
        "hills": relief.hills().map(|hills| json!({
            "detail_units": hills.detail,
            "share": hills.share,
            "breadth": hills.breadth,
            "longest_wave_units": mercs_terrain::noise::OCTAVES[0].wavelength * hills.breadth,
        })),
        "plains_share": relief.hills().map(|_| mercs_terrain::relief::PLAINS_SHARE),
        "features": relief.features().map(|features| json!({
            "levers": features.levers().to_string(),
            "height_units": features.height(),
            "breadth": features.breadth(),
            "envelope_reach_units": features.reach(),
            "slope_bound_degrees": degrees(features.slope_bound()),
        })),
        "cliffs": relief.cliffs().map(|field| json!({
            "levers": field.levers().to_string(),
            "height_units": field.height(),
            "riser_width_units": field.width(),
            "riser_degrees": degrees(field.riser_tan()),
            "census": cliffs.as_ref().map(|(census, _)| census.clone()),
        })),
        "steepest_between_pixels_degrees": degrees(picture.steepest),
        "height_range_units": picture.height_range,
        "mask_shares": {
            "flat": picture.mask_shares[0],
            "falloff": picture.mask_shares[1],
            "free": picture.mask_shares[2],
        },
        "region": {
            "centre": region.centre,
            "half_units": region.half,
            "pixels": region.size,
            "units_per_pixel": region.pixel(),
            "north": "+z is up",
        },
        "shade_exaggeration": preview::SHADE_EXAGGERATION,
        "census": {
            "whole": realised(&picture, &region, None, None),
            "play_area": realised(&picture, &region, play_area, None),
        },
        "rise_census": {
            "width_units": relief.falloff(),
            "whole": rise_census(&picture, &region, None),
            "play_area": rise_census(&picture, &region, play_area),
        },
        "texturing_census": {
            "reference_strength": TEXTURING_REFERENCE,
            "slope_scale": texturing_scale(options.scale),
            "whole": texturing_census(&picture, &region, None, texturing_scale(options.scale)),
            "play_area": texturing_census(&picture, &region, play_area, texturing_scale(options.scale)),
        },
        "landform_census": relief.hills().map(|_| {
            let by = |within| -> serde_json::Map<String, serde_json::Value> {
                mercs_terrain::Landform::ALL
                    .iter()
                    .enumerate()
                    .map(|(index, landform)| {
                        (
                            landform.name().to_owned(),
                            realised(&picture, &region, within, Some(index as u8)),
                        )
                    })
                    .collect()
            };
            json!({ "whole": by(None), "play_area": by(play_area) })
        }),
        "inputs": counts,
        "streets": street_census(&streets),
        "block_openness": mercs_dressing::urban::openness(&streets, &census.inputs.boxes)
            .iter()
            .map(|s| (s * 100.0).round() / 100.0)
            .collect::<Vec<_>>(),
        "urban": UrbanKind::ALL
            .iter()
            .map(|&k| (k.name().to_string(), json!(urban.iter().filter(|p| p.kind == k).count())))
            .collect::<serde_json::Map<_, _>>(),
        "roofs": roof_summary,
        "spheres_off_the_floor": census.spheres_off_the_floor,
        "moving_left_out": census.moving,
    });
    let text = serde_json::to_string_pretty(&summary)?;
    fs::write(options.out.join("summary.json"), format!("{text}\n"))?;
    println!("{text}");
    Ok(())
}

/// The heights and slopes of the picture's pixels, all of them or those in
/// the box `within` (`[x, z]` corners), and of those only the pixels whose
/// dominant landform is `landform` if one is named (N16), as percentiles and
/// shares; `area_share` is the pixels' share of the box's.
fn realised(
    picture: &preview::Preview,
    region: &Region,
    within: Option<([f64; 2], [f64; 2])>,
    landform: Option<u8>,
) -> serde_json::Value {
    let mut heights = Vec::new();
    let mut slopes = Vec::new();
    let mut inside = 0_usize;
    for row in 0..picture.size {
        for column in 0..picture.size {
            let [x, z] = region.world(column, row);
            if within
                .is_some_and(|(low, high)| x < low[0] || x > high[0] || z < low[1] || z > high[1])
            {
                continue;
            }
            let at = (row * picture.size + column) as usize;
            inside += 1;
            if landform.is_some_and(|wanted| picture.landform[at] != wanted) {
                continue;
            }
            heights.push(picture.heights[at]);
            slopes.push(degrees(picture.slopes[at]));
        }
    }
    if heights.is_empty() {
        return json!(null);
    }
    let area_share = heights.len() as f64 / inside as f64;
    heights.sort_by(f64::total_cmp);
    slopes.sort_by(f64::total_cmp);
    let at = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    let share =
        |above: f64| slopes.iter().filter(|s| **s > above).count() as f64 / slopes.len() as f64;
    json!({
        "pixels": heights.len(),
        "area_share": area_share,
        "height_units": {
            "min": heights[0], "p01": at(&heights, 0.01), "p50": at(&heights, 0.5),
            "p99": at(&heights, 0.99), "max": heights[heights.len() - 1],
        },
        "slope_degrees": {
            "p50": at(&slopes, 0.5), "p95": at(&slopes, 0.95), "p99": at(&slopes, 0.99),
            "max": slopes[slopes.len() - 1],
        },
        "steeper_than": {
            "5": share(5.0), "12": share(12.0), "20": share(20.0), "30": share(30.0),
        },
    })
}

/// **The cliffs' census** (R9): over the whole picture and the box `within`,
/// the share of pixels steeper than the AI's walkable 40° and than the
/// ground contact's 45°, and the steepest slope between pixels where no
/// corner of the pixel's triangle lies on a riser (the terrace's step
/// saturated, and the same, at the three samples: a riser may pass between
/// two), which is what recipe 6 keeps walkable.
fn cliff_census(
    relief: &Relief,
    picture: &preview::Preview,
    region: &Region,
    play_area: Option<([f64; 2], [f64; 2])>,
) -> serde_json::Value {
    let Some(field) = relief.cliffs() else {
        return json!(null);
    };
    let n = picture.size as usize;
    let mut steps = vec![0.0_f64; n * n];
    for row in 0..picture.size {
        for column in 0..picture.size {
            let [x, z] = region.world(column, row);
            steps[row as usize * n + column as usize] = field.step(x, z);
        }
    }
    let by = |within: Option<([f64; 2], [f64; 2])>| {
        let (mut pixels, mut past_40, mut past_45) = (0_usize, 0_usize, 0_usize);
        let mut off_risers: f64 = 0.0;
        let mut off_at = [0.0_f64; 2];
        for row in 0..picture.size {
            for column in 0..picture.size {
                let [x, z] = region.world(column, row);
                if within.is_some_and(|(low, high)| {
                    x < low[0] || x > high[0] || z < low[1] || z > high[1]
                }) {
                    continue;
                }
                let at = row as usize * n + column as usize;
                let slope = picture.slopes[at];
                pixels += 1;
                past_40 += usize::from(degrees(slope) > 40.0);
                past_45 += usize::from(slope > 1.0);
                // The picture's last column and first row measure their
                // slope backwards, over a triangle not their own: left out.
                if (column as usize) + 1 == n || row == 0 {
                    continue;
                }
                let (east, north) = (at + 1, at - n);
                let own = steps[at];
                if (own == 0.0 || own == 1.0)
                    && steps[east] == own
                    && steps[north] == own
                    && slope > off_risers
                {
                    off_risers = slope;
                    off_at = [x, z];
                }
            }
        }
        if pixels == 0 {
            return json!(null);
        }
        json!({
            "pixels": pixels,
            "steeper_than_40": past_40 as f64 / pixels as f64,
            "steeper_than_45": past_45 as f64 / pixels as f64,
            "steepest_off_risers_degrees": degrees(off_risers),
            "steepest_off_risers_at": off_at,
        })
    };
    json!({ "whole": by(None), "play_area": by(play_area) })
}

/// **The strength whose slope chooses the relief ground's material** past
/// it (T6, the client's `resident_world::terrain_texturing::REFERENCE`).
const TEXTURING_REFERENCE: f64 = 5.0;

/// What the client multiplies the ground's slope by for its material at
/// `scale`: `5 / scale` past 5, else 1 (T6).
fn texturing_scale(scale: f64) -> f64 {
    if scale > TEXTURING_REFERENCE {
        TEXTURING_REFERENCE / scale
    } else {
        1.0
    }
}

/// **The texturing census** (T6): the slopes the client chooses the relief
/// ground's material by, the pixels' slopes times `k` ([`texturing_scale`]),
/// over the whole picture or the box `within`: the steepest, and the shares
/// past the two band families' starts and ends (5-12°, Luthien's 15-30°),
/// so a strength's texturing can be set against strength 5's.
fn texturing_census(
    picture: &preview::Preview,
    region: &Region,
    within: Option<([f64; 2], [f64; 2])>,
    k: f64,
) -> serde_json::Value {
    let mut slopes = Vec::new();
    for row in 0..picture.size {
        for column in 0..picture.size {
            let [x, z] = region.world(column, row);
            if within
                .is_some_and(|(low, high)| x < low[0] || x > high[0] || z < low[1] || z > high[1])
            {
                continue;
            }
            slopes.push(degrees(
                picture.slopes[(row * picture.size + column) as usize] * k,
            ));
        }
    }
    if slopes.is_empty() {
        return json!(null);
    }
    let share =
        |above: f64| slopes.iter().filter(|s| **s > above).count() as f64 / slopes.len() as f64;
    json!({
        "pixels": slopes.len(),
        "max_degrees": slopes.iter().copied().fold(0.0, f64::max),
        "steeper_than": {
            "5": share(5.0), "12": share(12.0), "15": share(15.0), "30": share(30.0),
        },
    })
}

/// **The rise's census** (T5): the slopes of the pixels in a mask's rise,
/// strictly between held flat and free, over the whole picture or the box
/// `within`, as percentiles and the shares steeper than the measured cap
/// (35°) and the AI's walkable limit (40°); `area_share` is their share of
/// the box. What a Mech meets walking out of a play area.
fn rise_census(
    picture: &preview::Preview,
    region: &Region,
    within: Option<([f64; 2], [f64; 2])>,
) -> serde_json::Value {
    let mut slopes = Vec::new();
    let mut inside = 0_usize;
    for row in 0..picture.size {
        for column in 0..picture.size {
            let [x, z] = region.world(column, row);
            if within
                .is_some_and(|(low, high)| x < low[0] || x > high[0] || z < low[1] || z > high[1])
            {
                continue;
            }
            inside += 1;
            let at = (row * picture.size + column) as usize;
            let m = picture.masks[at];
            if m > 0.0 && m < 1.0 {
                slopes.push(degrees(picture.slopes[at]));
            }
        }
    }
    if slopes.is_empty() {
        return json!(null);
    }
    slopes.sort_by(f64::total_cmp);
    let at = |q: f64| slopes[((slopes.len() - 1) as f64 * q).round() as usize];
    let share =
        |above: f64| slopes.iter().filter(|s| **s > above).count() as f64 / slopes.len() as f64;
    json!({
        "pixels": slopes.len(),
        "area_share": slopes.len() as f64 / inside as f64,
        "slope_degrees": {
            "p50": at(0.5), "p95": at(0.95), "p99": at(0.99), "p999": at(0.999),
            "max": slopes[slopes.len() - 1],
        },
        "steeper_than": {
            "20": share(20.0), "30": share(30.0), "35": share(35.0), "40": share(40.0),
        },
    })
}

/// **The city slab's faces by image** (`STREET00`, `STREET01`, `SIDEWAL0`),
/// each image found by its pixels' key among the committed recipes, as the
/// client finds a remade texture.
fn street_faces_of(world: &mercs_app::world::MissionWorld) -> Vec<StreetFace> {
    let recipes = mercs_texgen::cache::recipes_by_key().unwrap_or_default();
    let kinds: Vec<Option<StreetKind>> = world
        .images
        .iter()
        .map(|image| {
            let rgba: Vec<u8> = image.texels.iter().flatten().copied().collect();
            let key = mercs_texgen::pixel_key(image.width, image.height, &rgba).ok()?;
            StreetKind::of_name(recipes.get(&key)?.name())
        })
        .collect();
    mercs_app::relief_masks::street_faces(world, |image| kinds.get(image).copied().flatten())
}

/// **The streets' census**: per image, the faces, their corners' image
/// coordinates' range, and how the image lies on the ground: the median
/// world units a whole repeat of `u` and of `v` spans (the gradient's
/// inverse).
fn street_census(streets: &[StreetFace]) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for kind in [StreetKind::Edge, StreetKind::Road, StreetKind::Sidewalk] {
        let faces: Vec<&StreetFace> = streets.iter().filter(|f| f.kind == kind).collect();
        let mut u = [f64::INFINITY, f64::NEG_INFINITY];
        let mut v = u;
        let mut spans: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        for face in &faces {
            for t in &face.uv {
                u = [u[0].min(t[0]), u[1].max(t[0])];
                v = [v[0].min(t[1]), v[1].max(t[1])];
            }
            if let Some(gradient) = uv_gradient(face) {
                for axis in 0..2 {
                    let g = gradient[axis][0].hypot(gradient[axis][1]);
                    if g > 0.0 {
                        spans[axis].push(1.0 / g);
                    }
                }
            }
        }
        let median = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values.get(values.len() / 2).copied()
        };
        let [span_u, span_v] = spans;
        out.insert(
            format!("{kind:?}").to_ascii_lowercase(),
            json!({
                "faces": faces.len(),
                "corners": faces.iter().map(|f| f.corners.len()).sum::<usize>(),
                "u": u,
                "v": v,
                "units_per_repeat_u": median(span_u),
                "units_per_repeat_v": median(span_v),
            }),
        );
    }
    serde_json::Value::Object(out)
}

/// The world gradients of a face's `u` and `v`, from its first three
/// corners: `[[du/dx, du/dz], [dv/dx, dv/dz]]`.
fn uv_gradient(face: &StreetFace) -> Option<[[f64; 2]; 2]> {
    let (p, t) = (&face.corners, &face.uv);
    let (e1, e2) = (
        [p[1][0] - p[0][0], p[1][1] - p[0][1]],
        [p[2][0] - p[0][0], p[2][1] - p[0][1]],
    );
    let det = e1[0] * e2[1] - e1[1] * e2[0];
    if det.abs() < 1e-9 {
        return None;
    }
    let grad = |axis: usize| {
        let (d1, d2) = (t[1][axis] - t[0][axis], t[2][axis] - t[0][axis]);
        [
            (d1 * e2[1] - d2 * e1[1]) / det,
            (d2 * e1[0] - d1 * e2[0]) / det,
        ]
    };
    Some([grad(0), grad(1)])
}

/// **The plan**: the mask's inputs flat on `region`, each shape painted
/// over the pixels of its own box only.
fn plan(
    inputs: &mercs_terrain::mask::MaskInputs,
    streets: &[StreetFace],
    lots: &[Lot],
    urban: &[UrbanPlacement],
    edge: &[EdgePlacement],
    region: &Region,
) -> Vec<[u8; 4]> {
    const GROUND: [u8; 4] = [38, 52, 36, 255];
    const ROAD: [u8; 4] = [128, 128, 124, 255];
    const STREET_ROAD: [u8; 4] = [70, 70, 76, 255];
    const STREET_EDGE: [u8; 4] = [120, 112, 100, 255];
    const SIDEWALK: [u8; 4] = [175, 170, 160, 255];
    const SHEET: [u8; 4] = [60, 90, 130, 255];
    const SPHERE: [u8; 4] = [150, 110, 80, 255];
    const BOX: [u8; 4] = [215, 205, 185, 255];
    const EDGE: [u8; 4] = [40, 36, 30, 255];
    const ROUTE: [u8; 4] = [60, 200, 220, 255];
    const MARKER: [u8; 4] = [230, 40, 40, 255];
    const SPAWN: [u8; 4] = [250, 220, 40, 255];
    let size = region.size;
    let pixel = region.pixel();
    let mut out = vec![GROUND; (size * size) as usize];
    // The pixels whose centres fall in the world box `[low, high]`.
    let span = |low: [f64; 2], high: [f64; 2]| {
        let left = region.centre[0] - region.half;
        let top = region.centre[1] + region.half;
        let clamp = |v: f64| v.clamp(0.0, f64::from(size - 1)) as u32;
        let columns =
            clamp(((low[0] - left) / pixel).floor())..=clamp(((high[0] - left) / pixel).ceil());
        let rows =
            clamp(((top - high[1]) / pixel).floor())..=clamp(((top - low[1]) / pixel).ceil());
        (columns, rows)
    };
    let mut fill =
        |low: [f64; 2], high: [f64; 2], colour: [u8; 4], inside: &dyn Fn([f64; 2]) -> bool| {
            let (columns, rows) = span(low, high);
            for row in rows {
                for column in columns.clone() {
                    if inside(region.world(column, row)) {
                        out[(row * size + column) as usize] = colour;
                    }
                }
            }
        };
    let triangle = |t: &[[f64; 2]; 3]| {
        let low = [
            t.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            t.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
        ];
        let high = [
            t.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
            t.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
        ];
        let t = *t;
        let inside = move |p: [f64; 2]| {
            let side = |a: [f64; 2], b: [f64; 2]| {
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
            s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0)
        };
        (low, high, inside)
    };
    for t in &inputs.sheets {
        let (low, high, inside) = triangle(t);
        fill(low, high, SHEET, &inside);
    }
    for t in &inputs.roads {
        let (low, high, inside) = triangle(t);
        fill(low, high, ROAD, &inside);
    }
    // The slab's faces by image, over the roads they are.
    for face in streets {
        let colour = match face.kind {
            StreetKind::Road => STREET_ROAD,
            StreetKind::Edge => STREET_EDGE,
            StreetKind::Sidewalk => SIDEWALK,
        };
        for k in 1..face.corners.len() - 1 {
            let (low, high, inside) =
                triangle(&[face.corners[0], face.corners[k], face.corners[k + 1]]);
            fill(low, high, colour, &inside);
        }
    }
    for c in &inputs.spheres {
        let r = c.radius;
        let centre = c.centre;
        fill(
            [centre[0] - r, centre[1] - r],
            [centre[0] + r, centre[1] + r],
            SPHERE,
            &|p| (p[0] - centre[0]).hypot(p[1] - centre[1]) <= r,
        );
    }
    for b in &inputs.boxes {
        let (min, max) = (b.min, b.max);
        let edge = 1.5 * pixel;
        fill(min, max, EDGE, &|p| {
            p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1]
        });
        fill(min, max, BOX, &|p| {
            p[0] >= min[0] + edge
                && p[0] <= max[0] - edge
                && p[1] >= min[1] + edge
                && p[1] <= max[1] - edge
        });
    }
    for route in &inputs.routes {
        for pair in route.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / pixel).ceil().max(1.0) as u32;
            for k in 0..=steps {
                let f = f64::from(k) / f64::from(steps);
                let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                fill(p, p, ROUTE, &|_| true);
            }
        }
    }
    // The blocks' lots, tinted by use.
    for lot in lots {
        let colour = match lot.kind {
            LotKind::Parking => [150, 160, 175, 255],
            LotKind::Plaza => [160, 190, 150, 255],
            LotKind::Compound => [200, 170, 120, 255],
            LotKind::Checkpoint => [140, 150, 90, 255],
            LotKind::Garden => [180, 200, 160, 255],
        };
        fill(lot.min, lot.max, colour, &|_| true);
    }
    // The street props (`mercs_dressing::urban`): a dot by kind, and a tick
    // the way each faces.
    for prop in urban {
        let colour = match prop.kind {
            UrbanKind::Lamp => [255, 230, 120, 255],
            UrbanKind::Sign => [40, 120, 255, 255],
            UrbanKind::Car => [220, 60, 200, 255],
            UrbanKind::Van => [150, 40, 160, 255],
            UrbanKind::Bin => [30, 30, 30, 255],
            UrbanKind::Hydrant => [255, 40, 40, 255],
            UrbanKind::Bench => [140, 90, 40, 255],
            UrbanKind::Planter => [40, 160, 60, 255],
            UrbanKind::Bollard => [255, 255, 255, 255],
            UrbanKind::Tree => [20, 110, 30, 255],
            UrbanKind::WheelStop => [235, 235, 235, 255],
            UrbanKind::Fence => [90, 90, 90, 255],
            UrbanKind::Container => [200, 80, 30, 255],
            UrbanKind::Tank => [230, 230, 240, 255],
            UrbanKind::PipeRack => [240, 200, 30, 255],
            UrbanKind::Crate => [130, 90, 50, 255],
            UrbanKind::Cabin => [60, 90, 160, 255],
            UrbanKind::Barrier => [210, 210, 200, 255],
            UrbanKind::Sandbags => [170, 150, 100, 255],
            UrbanKind::Truck => [70, 90, 50, 255],
            UrbanKind::Tent => [100, 120, 70, 255],
            UrbanKind::Fountain => [60, 160, 230, 255],
        };
        let r: f64 = match prop.kind {
            UrbanKind::Car
            | UrbanKind::Van
            | UrbanKind::Truck
            | UrbanKind::Container
            | UrbanKind::Cabin
            | UrbanKind::Tank
            | UrbanKind::Fountain => 200.0,
            _ => 90.0,
        };
        let r = r.max(pixel);
        let at = prop.at;
        fill(
            [at[0] - r, at[1] - r],
            [at[0] + r, at[1] + r],
            colour,
            &|p| (p[0] - at[0]).hypot(p[1] - at[1]) <= r,
        );
        let tick = 3.0 * r;
        let steps = (tick / pixel).ceil().max(1.0) as u32;
        for k in 0..=steps {
            let f = f64::from(k) / f64::from(steps) * tick;
            let p = [at[0] + prop.facing[0] * f, at[1] + prop.facing[1] * f];
            fill(p, p, colour, &|_| true);
        }
    }
    // The city's edge: the hedge's shrubs light, the trees dark.
    for prop in edge {
        let (colour, r) = if prop.tree {
            ([20, 90, 25, 255], 300.0_f64)
        } else {
            ([110, 190, 90, 255], 70.0)
        };
        let r = r.max(pixel);
        let at = prop.at;
        fill(
            [at[0] - r, at[1] - r],
            [at[0] + r, at[1] + r],
            colour,
            &|p| (p[0] - at[0]).hypot(p[1] - at[1]) <= r,
        );
    }
    let dot = 3.0 * pixel;
    for (points, colour) in [(&inputs.markers, MARKER), (&inputs.spawns, SPAWN)] {
        for &p in points {
            fill(
                [p[0] - dot, p[1] - dot],
                [p[0] + dot, p[1] + dot],
                colour,
                &|_| true,
            );
        }
    }
    out
}

/// **The roofs' census** (layer 3): how many, their flat areas in m², and
/// the clutter by kind.
fn roof_census(
    map: &mercs_dressing::roofs::RoofMap,
    tiers: &[mercs_dressing::roofs::Tier],
    props: &[mercs_dressing::roofs::RoofPlacement],
    world: &mercs_app::world::MissionWorld,
    statics: &[mercs_assets::mission_runtime::PlacedStatic],
) -> serde_json::Value {
    use mercs_dressing::roofs::{LEAST_AREA, RoofKind};
    // The found roofs, each whole (its tiers put back).
    let mut areas: Vec<f64> = mercs_dressing::roofs::whole_areas(map, tiers)
        .into_iter()
        .flatten()
        .map(|a| a / 1.0e4)
        .collect();
    areas.sort_by(f64::total_cmp);
    let dressed: Vec<f64> = areas
        .iter()
        .copied()
        .filter(|&a| a >= LEAST_AREA / 1.0e4)
        .collect();
    let quantile = |q: f64| {
        dressed
            .get(((dressed.len().max(1) - 1) as f64 * q).round() as usize)
            .copied()
    };
    let roofs_with = |landmark: bool| {
        let mut ids: Vec<usize> = props
            .iter()
            .filter(|p| !landmark || p.kind.landmark())
            .map(|p| p.roof)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.len()
    };
    json!({
        "found": areas.len(),
        "dressed": dressed.len(),
        "big": dressed.iter().filter(|&&a| a >= mercs_dressing::roofs::big_area(map, tiers) / 1.0e4).count(),
        "big_area_m2": (mercs_dressing::roofs::big_area(map, tiers) / 1.0e4).round(),
        "areas_m2": dressed.iter().map(|a| a.round()).collect::<Vec<_>>(),
        "dressed_area_m2": dressed.iter().sum::<f64>().round(),
        "area_m2_quantiles": {
            "p10": quantile(0.1), "p50": quantile(0.5), "p90": quantile(0.9), "max": quantile(1.0),
        },
        "heights_m": {
            "min": map.roofs.iter().map(|r| r.height).fold(f64::INFINITY, f64::min) / 100.0,
            "max": map.roofs.iter().map(|r| r.height).fold(f64::NEG_INFINITY, f64::max) / 100.0,
        },
        "roofs_with_clutter": roofs_with(false),
        // The small roofs dressed (under 300 m²), found ones only: where a
        // husk or a kiosk would be.
        "small_dressed": map.roofs.iter().enumerate().filter_map(|(i, r)| {
            let on: Vec<&str> = props.iter().filter(|p| p.roof == i).map(|p| p.kind.name()).collect();
            let found = !tiers.iter().any(|t| t.top == i);
            (found && !on.is_empty() && (r.area() < 300.0e4 || r.height < 1_500.0)).then(|| json!({
                "roof": i,
                "area_m2": (r.area() / 1.0e4).round(),
                "height_m": (r.height / 10.0).round() / 10.0,
                "box_m": [(r.min[0] / 100.0).round(), (r.min[1] / 100.0).round(), (r.max[0] / 100.0).round(), (r.max[1] / 100.0).round()],
                "props": on,
                "under": world.scenery.iter().enumerate().filter(|(_, t)| {
                    let c = [(r.min[0] + r.max[0]) * 0.5, (r.min[1] + r.max[1]) * 0.5];
                    f64::from(t.min.x) <= c[0] && f64::from(t.max.x) >= c[0] && f64::from(t.min.z) <= c[1] && f64::from(t.max.z) >= c[1]
                }).filter_map(|(k, t)| world.scenery_keys.get(k).map(|(name, key)| {
                    let held = statics.iter().find(|s| s.resource.eq_ignore_ascii_case(name) && s.placement_key == *key);
                    format!("{name}#{key} top {:.1} m{}", f64::from(t.max.y) / 100.0, held.map_or(String::new(), |s| format!(", static {:?} hp {} destroyed form #{}", s.name, s.hit_points, s.destroyed_placement_key)))
                })).collect::<Vec<_>>(),
            }))
        }).collect::<Vec<_>>(),
        "roofs_with_a_landmark": roofs_with(true),
        "props": props.len(),
        "by_kind": RoofKind::ALL
            .iter()
            .map(|&k| (k.name().to_string(), json!(props.iter().filter(|p| p.kind == k).count())))
            .collect::<serde_json::Map<_, _>>(),
    })
}

fn create_new_dir(path: &Path) -> Result<(), DynError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::create_dir(path).map_err(|error| {
        format!(
            "{}: {error} (relief-preview writes only into a new directory)",
            path.display()
        )
    })?;
    Ok(())
}

fn write_png(path: &Path, size: u32, pixels: &[[u8; 4]]) -> Result<(), DynError> {
    fs::write(path, mercs_render::png::encode_rgba(size, size, pixels))
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

fn write_png_sized(
    path: &Path,
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
) -> Result<(), DynError> {
    fs::write(path, mercs_render::png::encode_rgba(width, height, pixels))
        .map_err(|error| format!("{}: {error}", path.display()).into())
}
