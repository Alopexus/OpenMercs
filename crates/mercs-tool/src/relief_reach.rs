//! `relief-reach`: **can every spawn and nav point still be walked to?**
//! (wave 5, R8; the owner's T4: "No spawn, nav point or objective may be
//! walled in").
//!
//! For each mission scene (all of them by default, the Solaris arenas and
//! the space stations left out by T5's rule), the mission is assembled as
//! the client assembles it, and the ground is walked on foot over a 4 m grid
//! round its play area (the box round every marker in use and every spawn,
//! with [`MARGIN`] about it), twice: on the original's flat floor and on the
//! relief a flight builds (recipe and strength as given, the current recipe
//! at Enhanced's 20 by default).
//!
//! **The walk** is a flood fill from a source cell. A step to a neighbour
//! reads the support under it as a walker at the current height does
//! (`SupportSurface::height_at`, the ±10 m band: the authored sheets, the
//! relief, the floor), and is refused where the rise or fall between the
//! two cells is steeper than the AI's walkable 40° (`cos 40°`, the recovered
//! dismissal), or where a structure's collider stands across a Mech's body
//! there (a box from 1 m to 10 m over the ground). The sources are the
//! player's spawn and each AI group's first spawn; the targets every spawn
//! and every marker in use, each reached when any cell within [`TARGET_REACH`]
//! of it is.
//!
//! **What it reports** per scene: the pairs (source, target) reached on the
//! flat floor and on the relief, and **the pairs the relief walls in**:
//! reached on the flat floor and not on the relief. Those must be none. A
//! pair the flat floor does not reach either (a marker on a roof, a group
//! inside a compound) is the archive's own geometry, listed apart. The
//! summary is `reach.json` in a **new** directory, with a line per scene on
//! standard output.
//!
//! ```text
//! mercs-tool relief-reach <file.prj> <new-output-directory>
//!     [--scenes a,b,...] [--recipe 1..6] [--scale S] [--features SIZE,SHARPNESS,DENSITY]
//!     [--cliffs HEIGHT,FREQUENCY,STEEPNESS] [--step-degrees D]
//! ```
//!
//! **Recipe 6's cliffs** (R9) are walls to the walk: a riser rises past 40°
//! between two cells, so a step across it is refused either way (a Mech may
//! walk off a cliff's top and drop, but the census does not count a drop as
//! a way through). `--cliffs` sets their levers as `MERCS_RELIEF_CLIFFS`
//! does.
//!
//! `--step-degrees` is the census's control: a walker refused every step
//! steeper than `D` (40 by default) finds the relief walling pairs in where
//! the flat floor does not, so a census that reads none at 40 has measured
//! something.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use mercs_assets::{groups, mission_runtime};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_terrain::{Cliffs, Features, Recipe, parse_scale};
use serde_json::json;

type DynError = Box<dyn std::error::Error>;

/// The walk's grid: 4 m, the relief's own step.
const CELL: f32 = 400.0;
/// Round the play area: 300 m.
const MARGIN: f32 = 30_000.0;
/// A target is reached when any cell within 20 m of it is.
const TARGET_REACH: f32 = 2_000.0;
/// The steepest step a walker takes: the AI's walkable 40°, `tan 40°` over
/// one cell.
const STEP_TAN: f32 = 0.839_099_6;
/// A structure blocks a Mech's body between these heights over the ground.
const BODY_LOW: f32 = 100.0;
const BODY_HIGH: f32 = 1_000.0;
/// The largest grid a scene is walked over, cells a side.
const MOST_CELLS: usize = 4_000;

struct Options {
    prj: PathBuf,
    out: PathBuf,
    scenes: Option<Vec<String>>,
    recipe: Recipe,
    scale: f32,
    features: Features,
    /// The steepest step the walker takes, as a tangent.
    step_tan: f32,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, DynError> {
    let mut positional = Vec::new();
    let mut scenes = None;
    let mut recipe = Recipe::CURRENT;
    let mut scale = mercs_campaign::ruleset::ENHANCED_GROUND_RELIEF_STRENGTH;
    let mut features = Features::DEFAULT;
    let mut step_tan = STEP_TAN;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--scenes" => {
                scenes = Some(
                    value("--scenes")?
                        .split(',')
                        .map(|s| s.trim().to_ascii_lowercase())
                        .collect(),
                );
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
            "--scale" => {
                let text = value("--scale")?;
                scale = parse_scale(&text).ok_or(format!("--scale {text}: a number >= 0"))? as f32;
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
            "--step-degrees" => {
                let text = value("--step-degrees")?;
                let degrees = text
                    .parse::<f32>()
                    .ok()
                    .filter(|d| (0.5..=89.0).contains(d))
                    .ok_or(format!("--step-degrees {text}: 0.5 to 89"))?;
                step_tan = degrees.to_radians().tan();
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}").into());
            }
            _ => positional.push(arg),
        }
    }
    let [prj, out]: [String; 2] = positional
        .try_into()
        .map_err(|_| "relief-reach needs <file.prj> <new-output-directory>")?;
    Ok(Options {
        prj: PathBuf::from(prj),
        out: PathBuf::from(out),
        scenes,
        recipe,
        scale,
        features,
        step_tan,
    })
}

/// A source or a target of the walk.
#[derive(Debug, Clone)]
struct Place {
    label: String,
    x: f32,
    z: f32,
}

/// What a mission names a position for: the sources (the player's spawn and
/// each AI group's first) and the targets (every spawn and every marker in
/// use).
fn places(runtime: &MissionRuntime) -> (Vec<Place>, Vec<Place>) {
    let mut sources = Vec::new();
    if let Some(player) = runtime.pilots[0]
        .actor_index
        .and_then(|index| runtime.actors.get(index))
    {
        sources.push(Place {
            label: "player".to_owned(),
            x: player.x,
            z: player.z,
        });
    }
    let mut groups_seen = Vec::new();
    for actor in &runtime.ai {
        if groups_seen.contains(&actor.group) {
            continue;
        }
        groups_seen.push(actor.group);
        if let Some(spawn) = runtime.actors.get(actor.actor_index) {
            sources.push(Place {
                label: format!("group {}", actor.group),
                x: spawn.x,
                z: spawn.z,
            });
        }
    }
    let mut targets: Vec<Place> = runtime
        .actors
        .iter()
        .enumerate()
        .map(|(index, spawn)| Place {
            label: format!("spawn {index}"),
            x: spawn.x,
            z: spawn.z,
        })
        .collect();
    for (slot, marker) in runtime.world.markers.iter().enumerate() {
        if marker.in_use {
            targets.push(Place {
                label: format!("marker {slot}"),
                x: marker.position.x,
                z: marker.position.z,
            });
        }
    }
    (sources, targets)
}

/// The walk over one ground: which cells each source reaches.
struct Walk {
    origin: [f32; 2],
    nx: usize,
    nz: usize,
    /// The steepest step, as a tangent.
    step_tan: f32,
    /// The structures standing on each cell, as their colliders' vertical
    /// spans: every collider with no surface to stand on (a box, or a face
    /// set), the relief's tiles left out.
    structures: std::collections::HashMap<usize, Vec<(f32, f32)>>,
}

impl Walk {
    fn cell(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let i = ((x - self.origin[0]) / CELL).floor();
        let j = ((z - self.origin[1]) / CELL).floor();
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.nx && (j as usize) < self.nz)
            .then_some((i as usize, j as usize))
    }

    fn centre(&self, i: usize, j: usize) -> (f32, f32) {
        (
            self.origin[0] + (i as f32 + 0.5) * CELL,
            self.origin[1] + (j as f32 + 0.5) * CELL,
        )
    }

    /// The cells reached from `(x, z)`, as a bitmap, row by row.
    fn from(&self, runtime: &MissionRuntime, x: f32, z: f32) -> Vec<bool> {
        let mut reached = vec![false; self.nx * self.nz];
        let mut height = vec![0.0f32; self.nx * self.nz];
        let Some((i0, j0)) = self.cell(x, z) else {
            return reached;
        };
        let (cx, cz) = self.centre(i0, j0);
        let start = runtime.support.height_at(cx, cz, 0.0);
        let mut queue = VecDeque::new();
        reached[j0 * self.nx + i0] = true;
        height[j0 * self.nx + i0] = start;
        queue.push_back((i0, j0));
        while let Some((i, j)) = queue.pop_front() {
            let here = height[j * self.nx + i];
            let neighbours = [
                (i.wrapping_sub(1), j),
                (i + 1, j),
                (i, j.wrapping_sub(1)),
                (i, j + 1),
            ];
            for (ni, nj) in neighbours {
                if ni >= self.nx || nj >= self.nz || reached[nj * self.nx + ni] {
                    continue;
                }
                let (x, z) = self.centre(ni, nj);
                let there = runtime.support.height_at(x, z, here);
                if (there - here).abs() > self.step_tan * CELL {
                    continue;
                }
                if self.blocked(nj * self.nx + ni, there) {
                    continue;
                }
                reached[nj * self.nx + ni] = true;
                height[nj * self.nx + ni] = there;
                queue.push_back((ni, nj));
            }
        }
        reached
    }

    /// Whether any cell within [`TARGET_REACH`] of `(x, z)` is reached.
    fn reaches(&self, reached: &[bool], x: f32, z: f32) -> bool {
        let span = (TARGET_REACH / CELL).ceil() as i64;
        let Some((ci, cj)) = self.cell(x, z) else {
            return false;
        };
        for dj in -span..=span {
            for di in -span..=span {
                let (i, j) = (ci as i64 + di, cj as i64 + dj);
                if i < 0 || j < 0 || i as usize >= self.nx || j as usize >= self.nz {
                    continue;
                }
                let (cx, cz) = self.centre(i as usize, j as usize);
                let (dx, dz) = (cx - x, cz - z);
                if (dx * dx + dz * dz).sqrt() <= TARGET_REACH
                    && reached[j as usize * self.nx + i as usize]
                {
                    return true;
                }
            }
        }
        false
    }
}

impl Walk {
    /// Lay every structure's footprint on the grid.
    fn lay_structures(&mut self, runtime: &MissionRuntime) {
        for (index, target) in runtime.scenery.iter().enumerate() {
            if (target.polygons.is_some() && target.contributes_support)
                || runtime
                    .relief
                    .as_ref()
                    .is_some_and(|relief| relief.is_relief(index))
            {
                continue;
            }
            let i0 = ((target.min.x - self.origin[0]) / CELL).floor().max(0.0) as usize;
            let j0 = ((target.min.z - self.origin[1]) / CELL).floor().max(0.0) as usize;
            let i1 = ((target.max.x - self.origin[0]) / CELL).floor();
            let j1 = ((target.max.z - self.origin[1]) / CELL).floor();
            if i1 < 0.0 || j1 < 0.0 {
                continue;
            }
            let (i1, j1) = (
                (i1 as usize).min(self.nx.saturating_sub(1)),
                (j1 as usize).min(self.nz.saturating_sub(1)),
            );
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let (x, z) = self.centre(i, j);
                    if x >= target.min.x
                        && x <= target.max.x
                        && z >= target.min.z
                        && z <= target.max.z
                    {
                        self.structures
                            .entry(j * self.nx + i)
                            .or_default()
                            .push((target.min.y, target.max.y));
                    }
                }
            }
        }
    }

    /// Whether a structure stands across a Mech's body on cell `at` over
    /// ground `y`.
    fn blocked(&self, at: usize, y: f32) -> bool {
        self.structures.get(&at).is_some_and(|spans| {
            spans
                .iter()
                .any(|(low, high)| *low < y + BODY_HIGH && *high > y + BODY_LOW)
        })
    }
}

/// One scene's walk on one ground: for each source, the targets it reaches.
fn reached_pairs(
    runtime: &MissionRuntime,
    sources: &[Place],
    targets: &[Place],
    step_tan: f32,
) -> Vec<Vec<bool>> {
    let walk = walk_over(runtime, sources, targets, step_tan);
    sources
        .iter()
        .map(|source| {
            let reached = walk.from(runtime, source.x, source.z);
            targets
                .iter()
                .map(|target| walk.reaches(&reached, target.x, target.z))
                .collect()
        })
        .collect()
}

/// **The walk from `source` drawn** (R9), a pixel a cell, north up: the cells
/// it reached light, the rest dark, structures blue, every target a red
/// square and the source a green one. What a scene whose relief walls a pair
/// in writes beside its summary, `walk-<scene>.png`.
fn walk_picture(
    runtime: &MissionRuntime,
    sources: &[Place],
    targets: &[Place],
    step_tan: f32,
    source: &Place,
) -> (u32, u32, Vec<[u8; 4]>) {
    let walk = walk_over(runtime, sources, targets, step_tan);
    let reached = walk.from(runtime, source.x, source.z);
    let mut pixels = vec![[40, 40, 40, 255]; walk.nx * walk.nz];
    for j in 0..walk.nz {
        for i in 0..walk.nx {
            let at = j * walk.nx + i;
            let row = walk.nz - 1 - j;
            let pixel = &mut pixels[row * walk.nx + i];
            if walk.structures.contains_key(&at) {
                *pixel = [60, 90, 200, 255];
            } else if reached[at] {
                *pixel = [210, 210, 200, 255];
            }
        }
    }
    let mut mark = |x: f32, z: f32, colour: [u8; 4]| {
        if let Some((ci, cj)) = walk.cell(x, z) {
            for dj in -3_i64..=3 {
                for di in -3_i64..=3 {
                    let (i, j) = (ci as i64 + di, cj as i64 + dj);
                    if i >= 0 && j >= 0 && (i as usize) < walk.nx && (j as usize) < walk.nz {
                        let row = walk.nz - 1 - j as usize;
                        pixels[row * walk.nx + i as usize] = colour;
                    }
                }
            }
        }
    };
    for target in targets {
        mark(target.x, target.z, [230, 40, 30, 255]);
    }
    mark(source.x, source.z, [40, 200, 60, 255]);
    (walk.nx as u32, walk.nz as u32, pixels)
}

/// The walk's grid round a scene's sources and targets, its structures laid.
fn walk_over(
    runtime: &MissionRuntime,
    sources: &[Place],
    targets: &[Place],
    step_tan: f32,
) -> Walk {
    let mut low = [f32::INFINITY; 2];
    let mut high = [f32::NEG_INFINITY; 2];
    for place in sources.iter().chain(targets) {
        low[0] = low[0].min(place.x);
        low[1] = low[1].min(place.z);
        high[0] = high[0].max(place.x);
        high[1] = high[1].max(place.z);
    }
    let origin = [low[0] - MARGIN, low[1] - MARGIN];
    let nx = (((high[0] - low[0] + 2.0 * MARGIN) / CELL).ceil() as usize).min(MOST_CELLS);
    let nz = (((high[1] - low[1] + 2.0 * MARGIN) / CELL).ceil() as usize).min(MOST_CELLS);
    let mut walk = Walk {
        origin,
        nx,
        nz,
        step_tan,
        structures: std::collections::HashMap::new(),
    };
    walk.lay_structures(runtime);
    walk
}

/// The client's stand-ins with the relief's rule on, as a flight with ground
/// detail takes them.
fn stand_ins(relief: bool) -> mercs_sim::mission_runtime::StandIns {
    mercs_sim::mission_runtime::StandIns {
        ground_relief: relief,
        ..crate::relief_preview::stand_ins()
    }
}

/// Run `relief-reach` with the arguments after the command's name.
pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), DynError> {
    let options = parse(args)?;
    let bytes =
        fs::read(&options.prj).map_err(|error| format!("{}: {error}", options.prj.display()))?;
    let resources = mission_runtime::bwd_resources(&bytes);
    let scenes = options
        .scenes
        .clone()
        .unwrap_or_else(|| mission_runtime::mission_scenes(&resources));
    if options.out.exists() {
        return Err(format!("{} exists; give a new directory", options.out.display()).into());
    }
    fs::create_dir_all(&options.out)?;
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let mut rows = Vec::new();
    let mut walled_in = 0usize;
    for scene in &scenes {
        let lower = scene.to_ascii_lowercase();
        if let Some(reason) = mercs_terrain::relief::held_flat(Recipe::NEWEST, &lower) {
            println!("{lower}: left out: {reason}");
            rows.push(json!({ "scene": lower, "left_out": reason }));
            continue;
        }
        let closure = mission_runtime::closure_of(&resources, &lower);
        let assembly = groups::assemble(&closure, |_| None);
        let build = |relief: bool| {
            let (mut runtime, report) = mission_runtime::assemble(
                &bytes,
                &closure,
                &assembly,
                &catalog,
                stand_ins(relief),
            )?;
            let world = mercs_app::world::assemble(&bytes, &closure);
            world.install(&mut runtime, &report.statics);
            let installed = if relief {
                let names = closure.iter().map(|(name, _)| name.as_str());
                mercs_app::relief_install::install_sharing_shaped(
                    &world,
                    &mut runtime,
                    &lower,
                    names,
                    options.scale,
                    options.recipe,
                    options.features,
                )
                .ok()
                .map(|(report, _)| report.to_string())
            } else {
                None
            };
            Some((runtime, installed))
        };
        let Some((flat, _)) = build(false) else {
            println!("{lower}: left out: the mission assembles no world");
            rows.push(json!({ "scene": lower, "left_out": "assembles no world" }));
            continue;
        };
        let (sources, targets) = places(&flat);
        if sources.is_empty() || targets.is_empty() {
            println!("{lower}: left out: nothing placed");
            rows.push(json!({ "scene": lower, "left_out": "nothing placed" }));
            continue;
        }
        let Some((relief, installed)) = build(true) else {
            continue;
        };
        let Some(installed) = installed else {
            println!("{lower}: left out: no relief (no floor)");
            rows.push(json!({ "scene": lower, "left_out": "no relief: no floor" }));
            continue;
        };
        let on_flat = reached_pairs(&flat, &sources, &targets, options.step_tan);
        let on_relief = reached_pairs(&relief, &sources, &targets, options.step_tan);
        let mut pairs = 0usize;
        let mut flat_reached = 0usize;
        let mut relief_reached = 0usize;
        let mut lost = Vec::new();
        let mut never = Vec::new();
        for (s, source) in sources.iter().enumerate() {
            for (t, target) in targets.iter().enumerate() {
                pairs += 1;
                flat_reached += usize::from(on_flat[s][t]);
                relief_reached += usize::from(on_relief[s][t]);
                if on_flat[s][t] && !on_relief[s][t] {
                    lost.push(format!(
                        "{} ({:.0}, {:.0}) -> {} ({:.0}, {:.0})",
                        source.label, source.x, source.z, target.label, target.x, target.z
                    ));
                } else if !on_flat[s][t] {
                    never.push(format!("{} -> {}", source.label, target.label));
                }
            }
        }
        walled_in += lost.len();
        if let Some(first) = (0..sources.len())
            .find(|s| (0..targets.len()).any(|t| on_flat[*s][t] && !on_relief[*s][t]))
        {
            let (w, h, pixels) = walk_picture(
                &relief,
                &sources,
                &targets,
                options.step_tan,
                &sources[first],
            );
            fs::write(
                options.out.join(format!("walk-{lower}.png")),
                mercs_render::png::encode_rgba(w, h, &pixels),
            )?;
        }
        println!(
            "{lower}: {pairs} pairs, {flat_reached} reached on the flat floor, {relief_reached} on the relief, {} walled in by the relief, {} not reached on the flat floor either",
            lost.len(),
            never.len()
        );
        rows.push(json!({
            "scene": lower,
            "sources": sources.len(),
            "targets": targets.len(),
            "pairs": pairs,
            "reached_on_flat": flat_reached,
            "reached_on_relief": relief_reached,
            "walled_in_by_relief": lost,
            "not_reached_on_flat_either": never,
            "relief": installed,
        }));
    }
    let summary = json!({
        "schema": "mercs-relief-reach/1",
        "recipe": options.recipe.version(),
        "scale": options.scale,
        "features": options.features.to_string(),
        "cliffs": options.recipe.cuts_cliffs().then(|| options.features.cliffs.to_string()),
        "cell_units": CELL,
        "step_tan": options.step_tan,
        "target_reach_units": TARGET_REACH,
        "walled_in_total": walled_in,
        "scenes": rows,
    });
    fs::write(
        options.out.join("reach.json"),
        format!("{}\n", serde_json::to_string_pretty(&summary)?),
    )?;
    println!(
        "relief-reach: {walled_in} pairs walled in by the relief over {} scenes",
        scenes.len()
    );
    Ok(())
}
