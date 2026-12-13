//! `scatter-preview`: one map's dressing scatter, seen from above (D2,
//! ADR 0050).
//!
//! Assembles the mission as `relief-preview` does, builds the relief's masks
//! from it (`mercs_app::relief_masks`), scatters the map's props with
//! `mercs_dressing::scatter`, and writes into a **new** directory:
//!
//! - `scatter.png`: the whole dressing area, north (`+z`) up, over G2's mask
//!   (dark where the ground is held flat, the floor's tint where it is
//!   free), with every prop as a dot or a disc of its footprint: grass
//!   yellow-green, shrubs green, rocks grey, trees dark green; markers yellow
//!   and spawns red;
//! - `groves.png` and `detail.png`: 3 km and 800 m squares, the same key,
//!   round the open ground nearest the first spawn, where
//!   single tufts and the clusters' shapes can be seen;
//! - `summary.json`: the seed, biome, class, area, counts per layer and
//!   prop, the height range, and the **footprint check**: every placement's
//!   distance to every structure, road, route, marker, spawn and sheet,
//!   measured here independently of the mask, against G2's clearance plus
//!   the prop's reach. The command fails if any prop is too close.
//!
//! ```text
//! mercs-tool scatter-preview <file.prj> <scene> <new-output-directory>
//!     [--density D] [--relief S] [--size PX]
//! ```
//!
//! `--relief S` stands the props on the relief at strength `S` (ground
//! detail on); without it they stand at `y = 0` (off).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use mercs_assets::{groups, mission_runtime};
use mercs_dressing::scatter::{Area, Layer, Placement, Scatter, Settings};
use mercs_terrain::mask::{Mask, MaskInputs, MaskRules, Point};
use mercs_terrain::{GroundClass, Relief, ReliefParams, parse_scale};
use serde_json::json;

type DynError = Box<dyn std::error::Error>;

/// The close views' half sides: 1.5 km for the groves, 400 m for single
/// props.
const GROVES_HALF: f64 = 75_000.0;
const DETAIL_HALF: f64 = 20_000.0;

/// The point nearest `from` where G2's mask is fully free, searched ring by
/// ring on a 25 m grid out to 5 km; `from` itself when there is none.
fn nearest_free(flat: &Mask, from: Point) -> Point {
    const STEP: f64 = 2_500.0;
    if flat.value(from[0], from[1]) >= 1.0 {
        return from;
    }
    for ring in 1..=200_i64 {
        let mut best: Option<(f64, Point)> = None;
        for i in -ring..=ring {
            for (dx, dz) in [(i, -ring), (i, ring), (-ring, i), (ring, i)] {
                let p = [from[0] + dx as f64 * STEP, from[1] + dz as f64 * STEP];
                if flat.value(p[0], p[1]) >= 1.0 {
                    let d = (dx * dx + dz * dz) as f64;
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, p));
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return p;
        }
    }
    from
}

struct Options {
    prj: PathBuf,
    scene: String,
    out: PathBuf,
    density: f64,
    relief: Option<f64>,
    size: u32,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, DynError> {
    let mut positional = Vec::new();
    let mut density = 1.0;
    let mut relief = None;
    let mut size = 2048;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--density" => {
                let text = value("--density")?;
                density = text
                    .parse::<f64>()
                    .ok()
                    .filter(|d| (0.0..=1.0).contains(d))
                    .ok_or(format!("--density {text}: 0 to 1"))?;
            }
            "--relief" => {
                let text = value("--relief")?;
                relief = Some(parse_scale(&text).ok_or(format!("--relief {text}: a number >= 0"))?);
            }
            "--size" => {
                let text = value("--size")?;
                size = text
                    .parse::<u32>()
                    .ok()
                    .filter(|s| (64..=8192).contains(s))
                    .ok_or(format!("--size {text}: 64 to 8192 pixels"))?;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}").into());
            }
            _ => positional.push(arg),
        }
    }
    let [prj, scene, out]: [String; 3] = positional
        .try_into()
        .map_err(|_| "scatter-preview needs <file.prj> <scene> <new-output-directory>")?;
    Ok(Options {
        prj: PathBuf::from(prj),
        scene,
        out: PathBuf::from(out),
        density,
        relief,
        size,
    })
}

/// Run `scatter-preview` with the arguments after the command's name.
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
    let (runtime, _report) = mission_runtime::assemble(
        &bytes,
        &closure,
        &assembly,
        &catalog,
        crate::relief_preview::stand_ins(),
    )
    .ok_or_else(|| format!("{}: the mission does not assemble", options.scene))?;
    let world = mercs_app::world::assemble(&bytes, &closure);
    let census = mercs_app::relief_masks::mask_inputs(&world, &runtime);
    let inputs = &census.inputs;

    let settings = Settings {
        density: options.density,
        ..Settings::default()
    };
    let scatter = Scatter::for_scene(&options.scene, inputs, settings)
        .map_err(|skip| format!("{}: no scatter ({skip:?})", options.scene))?;

    // The dressing area: the play area's markers and spawns, a kilometre
    // round them, at least 1.5 km from the centre to each side, cut to the
    // floor quad; the client draws the same (D3).
    let area = mercs_dressing::scatter::mission_area(&inputs.markers, &inputs.spawns);

    // Ground detail on: the relief at the floor's class. A class the
    // relief does not know yet (G3's dirt, before it lands) stands at zero.
    let relief = options.relief.and_then(|scale| {
        GroundClass::from_name(scatter.class()).map(|class| {
            Relief::new(
                &options.scene,
                &ReliefParams {
                    class,
                    scale,
                    ..ReliefParams::default()
                },
                inputs,
            )
        })
    });
    let started = std::time::Instant::now();
    let placed = scatter.place(&area, |x, z| {
        relief.as_ref().map_or(0.0, |r| r.height(x, z))
    });
    let seconds = started.elapsed().as_secs_f64();

    let close = footprint_check(inputs, &placed);
    let flat = Mask::new(inputs, &MaskRules::V1);

    create_new_dir(&options.out)?;
    let size = options.size;
    let overview = picture(&area, size, &flat, inputs, &placed);
    write_png(&options.out.join("scatter.png"), size, &overview)?;
    let spawn = inputs.spawns.first().copied().unwrap_or([
        (area.min[0] + area.max[0]) * 0.5,
        (area.min[1] + area.max[1]) * 0.5,
    ]);
    // The close views look at open ground: the free point nearest the
    // first spawn, so the spawn's flat and the full density both show.
    let first = nearest_free(&flat, spawn);
    for (name, half) in [("groves.png", GROVES_HALF), ("detail.png", DETAIL_HALF)] {
        let view = Area {
            min: [first[0] - half, first[1] - half],
            max: [first[0] + half, first[1] + half],
        };
        let image = picture(&view, 1024, &flat, inputs, &placed);
        write_png(&options.out.join(name), 1024, &image)?;
    }

    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for p in &placed {
        low = low.min(p.position[1]);
        high = high.max(p.position[1]);
    }
    let hectares = area.hectares();
    let counts = Scatter::census(&placed);
    let per_hectare: serde_json::Map<String, serde_json::Value> = Layer::ALL
        .iter()
        .map(|layer| {
            let n = counts.get(layer.name()).copied().unwrap_or(0);
            (layer.name().to_owned(), json!(n as f64 / hectares))
        })
        .collect();
    let budget: serde_json::Map<String, serde_json::Value> = Layer::ALL
        .iter()
        .map(|layer| {
            let n = counts.get(layer.name()).copied().unwrap_or(0);
            let cap = settings.budget.of(*layer);
            (
                layer.name().to_owned(),
                json!({"budget": cap, "kept": n, "at_budget": n >= cap}),
            )
        })
        .collect();
    let summary = json!({
        "schema": "mercs-scatter-preview/1",
        "scene": options.scene,
        "scatter_version": mercs_dressing::scatter::SCATTER_VERSION,
        "relief_rule_version": mercs_terrain::RULE_VERSION,
        "seed": format!("{:#018x}", scatter.seed()),
        "biome": scatter.biome().name(),
        "floor_class": scatter.class(),
        "density": options.density,
        "ground_detail": match (options.relief, relief.is_some()) {
            (None, _) => json!("off: props at y = 0"),
            (Some(s), true) => json!(format!("on: relief at strength {s}")),
            (Some(_), false) => json!("asked for, but the floor's class has no relief yet: y = 0"),
        },
        "height_range_units": if placed.is_empty() { json!(null) } else { json!([low, high]) },
        "area": {
            "min": area.min,
            "max": area.max,
            "hectares": hectares,
            "north": "+z is up",
            "pixels": size,
            "units_per_pixel": (area.max[0] - area.min[0]) / f64::from(size),
        },
        "close_views": {
            "centre": first,
            "first_spawn": spawn,
            "groves_half_units": GROVES_HALF,
            "detail_half_units": DETAIL_HALF,
            "pixels": 1024,
        },
        "placements": placed.len(),
        "counts": counts,
        "per_hectare": per_hectare,
        "budget": budget,
        "reach_units": Layer::ALL.iter().map(|l| (l.name(), scatter.reach(*l))).collect::<HashMap<_, _>>(),
        "mask_inputs": inputs.counts().iter().map(|(n, c)| ((*n).to_owned(), *c)).collect::<HashMap<_, _>>(),
        "footprint_check": {
            "rule": "every prop's distance to every shape exceeds G2's V1 clearance for that shape plus the prop's reach",
            "too_close": close.len(),
            "first": close.iter().take(10).collect::<Vec<_>>(),
        },
        "seconds": seconds,
    });
    let text = serde_json::to_string_pretty(&summary)?;
    fs::write(options.out.join("summary.json"), format!("{text}\n"))?;
    println!("{text}");
    if !close.is_empty() {
        return Err(format!(
            "{}: {} props stand too close to a masked shape",
            options.scene,
            close.len()
        )
        .into());
    }
    Ok(())
}

/// A shape on the ground and the clearance G2 keeps round it.
enum Shape {
    Box(Point, Point),
    Circle(Point, f64),
    Triangle([Point; 3]),
    Segment(Point, Point),
    Point(Point),
}

fn bounds(shape: &Shape) -> (Point, Point) {
    match shape {
        Shape::Box(a, b) => (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ),
        Shape::Circle(c, r) => ([c[0] - r, c[1] - r], [c[0] + r, c[1] + r]),
        Shape::Triangle(t) => (
            [
                t[0][0].min(t[1][0]).min(t[2][0]),
                t[0][1].min(t[1][1]).min(t[2][1]),
            ],
            [
                t[0][0].max(t[1][0]).max(t[2][0]),
                t[0][1].max(t[1][1]).max(t[2][1]),
            ],
        ),
        Shape::Segment(a, b) => (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ),
        Shape::Point(p) => (*p, *p),
    }
}

fn segment(a: Point, b: Point, p: Point) -> f64 {
    let v = [b[0] - a[0], b[1] - a[1]];
    let w = [p[0] - a[0], p[1] - a[1]];
    let length = v[0] * v[0] + v[1] * v[1];
    let t = if length > 0.0 {
        ((w[0] * v[0] + w[1] * v[1]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (w[0] - v[0] * t).hypot(w[1] - v[1] * t)
}

fn distance(shape: &Shape, p: Point) -> f64 {
    match shape {
        Shape::Box(..) => {
            let (lo, hi) = bounds(shape);
            let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
            let dz = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
            dx.hypot(dz)
        }
        Shape::Circle(c, r) => ((p[0] - c[0]).hypot(p[1] - c[1]) - r.max(0.0)).max(0.0),
        Shape::Triangle(t) => {
            let side =
                |a: Point, b: Point| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let (s0, s1, s2) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
            if (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0) {
                return 0.0;
            }
            segment(t[0], t[1], p)
                .min(segment(t[1], t[2], p))
                .min(segment(t[2], t[0], p))
        }
        Shape::Segment(a, b) => segment(*a, *b, p),
        Shape::Point(q) => (p[0] - q[0]).hypot(p[1] - q[1]),
    }
}

/// Every placement standing within G2's clearance plus its own reach of a
/// shape, measured exactly and independently of `mercs_terrain`'s mask.
fn footprint_check(inputs: &MaskInputs, placed: &[Placement]) -> Vec<String> {
    let rules = MaskRules::V1;
    let mut shapes: Vec<(&str, Shape, f64)> = Vec::new();
    for b in &inputs.boxes {
        shapes.push((
            "structure",
            Shape::Box(b.min, b.max),
            rules.structure_clearance,
        ));
    }
    for c in &inputs.spheres {
        shapes.push((
            "structure",
            Shape::Circle(c.centre, c.radius),
            rules.structure_clearance,
        ));
    }
    for t in &inputs.roads {
        shapes.push(("road", Shape::Triangle(*t), rules.road_clearance));
    }
    for route in &inputs.routes {
        if let [only] = route.as_slice() {
            shapes.push(("route", Shape::Point(*only), rules.route_clearance));
        }
        for pair in route.windows(2) {
            shapes.push((
                "route",
                Shape::Segment(pair[0], pair[1]),
                rules.route_clearance,
            ));
        }
    }
    for p in &inputs.markers {
        shapes.push(("marker", Shape::Point(*p), rules.marker_clearance));
    }
    for p in &inputs.spawns {
        shapes.push(("spawn", Shape::Point(*p), rules.spawn_clearance));
    }
    for t in &inputs.sheets {
        shapes.push(("sheet", Shape::Triangle(*t), rules.sheet_clearance));
    }

    // Bucket the shapes by 128 m cells of their reach, as the mask does.
    const CELL: f64 = 12_800.0;
    let widest = placed.iter().map(|p| p.reach).fold(0.0_f64, f64::max);
    let cell = |v: f64| (v / CELL).floor() as i64;
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut large = Vec::new();
    for (i, (_, shape, clearance)) in shapes.iter().enumerate() {
        let (lo, hi) = bounds(shape);
        let reach = clearance + widest;
        let (x0, x1, z0, z1) = (
            cell(lo[0] - reach),
            cell(hi[0] + reach),
            cell(lo[1] - reach),
            cell(hi[1] + reach),
        );
        if (x1 - x0 + 1) * (z1 - z0 + 1) > 1_024 {
            large.push(i);
            continue;
        }
        for cx in x0..=x1 {
            for cz in z0..=z1 {
                grid.entry((cx, cz)).or_default().push(i);
            }
        }
    }
    let mut close = Vec::new();
    for p in placed {
        let at = [p.position[0], p.position[2]];
        let near = grid
            .get(&(cell(at[0]), cell(at[1])))
            .map_or(&[][..], Vec::as_slice);
        for &i in near.iter().chain(&large) {
            let (what, shape, clearance) = &shapes[i];
            let d = distance(shape, at);
            if d <= clearance + p.reach {
                close.push(format!(
                    "{} at ({:.0}, {:.0}) is {d:.0} units from a {what} (clearance {clearance:.0} + reach {:.0})",
                    p.prop(),
                    at[0],
                    at[1],
                    p.reach
                ));
                break;
            }
        }
    }
    close
}

/// The top-down picture of `area`: G2's mask under the props.
fn picture(
    area: &Area,
    size: u32,
    flat: &Mask,
    inputs: &MaskInputs,
    placed: &[Placement],
) -> Vec<[u8; 4]> {
    let n = size as usize;
    let pixel = (area.max[0] - area.min[0]) / f64::from(size);
    let held = [34.0, 38.0, 46.0];
    let free = [118.0, 108.0, 92.0];
    let mut image = Vec::with_capacity(n * n);
    for row in 0..n {
        for column in 0..n {
            let x = area.min[0] + (column as f64 + 0.5) * pixel;
            let z = area.max[1] - (row as f64 + 0.5) * pixel;
            let m = flat.value(x, z).clamp(0.0, 1.0);
            let c = |k: usize| (held[k] + (free[k] - held[k]) * m).round() as u8;
            image.push([c(0), c(1), c(2), 255]);
        }
    }
    let to_pixel = |x: f64, z: f64| ((x - area.min[0]) / pixel, (area.max[1] - z) / pixel);
    let disc =
        |image: &mut Vec<[u8; 4]>, x: f64, z: f64, radius: f64, colour: [u8; 3], alpha: f64| {
            let (cx, cz) = to_pixel(x, z);
            let r = radius.max(0.5);
            let (x0, x1) = ((cx - r).floor() as i64, (cx + r).ceil() as i64);
            let (z0, z1) = ((cz - r).floor() as i64, (cz + r).ceil() as i64);
            for py in z0.max(0)..=z1.min(n as i64 - 1) {
                for px in x0.max(0)..=x1.min(n as i64 - 1) {
                    let (dx, dz) = (px as f64 + 0.5 - cx, py as f64 + 0.5 - cz);
                    if dx * dx + dz * dz <= r * r || (r < 1.0 && px == cx as i64 && py == cz as i64)
                    {
                        let at = &mut image[py as usize * n + px as usize];
                        for k in 0..3 {
                            at[k] = (f64::from(at[k]) * (1.0 - alpha)
                                + f64::from(colour[k]) * alpha)
                                .round() as u8;
                        }
                    }
                }
            }
        };
    for layer in [Layer::Grass, Layer::Shrub, Layer::Rock, Layer::Tree] {
        let (colour, alpha) = match layer {
            Layer::Grass => ([170, 200, 90], 0.55),
            Layer::Shrub => ([80, 160, 60], 0.85),
            Layer::Rock => ([205, 205, 210], 0.9),
            Layer::Tree => ([24, 92, 36], 0.9),
        };
        for p in placed.iter().filter(|p| p.layer == layer) {
            disc(
                &mut image,
                p.position[0],
                p.position[2],
                p.reach / pixel,
                colour,
                alpha,
            );
        }
    }
    for p in &inputs.markers {
        disc(
            &mut image,
            p[0],
            p[1],
            3.0_f64.max(1_000.0 / pixel),
            [250, 220, 40],
            1.0,
        );
    }
    for p in &inputs.spawns {
        disc(
            &mut image,
            p[0],
            p[1],
            2.0_f64.max(500.0 / pixel),
            [230, 40, 40],
            1.0,
        );
    }
    image
}

fn create_new_dir(path: &Path) -> Result<(), DynError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::create_dir(path).map_err(|error| {
        format!(
            "{}: {error} (scatter-preview writes only into a new directory)",
            path.display()
        )
    })?;
    Ok(())
}

fn write_png(path: &Path, size: u32, pixels: &[[u8; 4]]) -> Result<(), DynError> {
    let bytes = mercs_dressing::package::png(size, pixels)?;
    fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_terrain::mask::Footprint;

    #[test]
    fn the_footprint_check_finds_a_prop_on_a_road_and_passes_one_clear_of_it() {
        let inputs = MaskInputs {
            roads: vec![[[0.0, 0.0], [1_000.0, 0.0], [0.0, 1_000.0]]],
            boxes: vec![Footprint {
                min: [50_000.0, 50_000.0],
                max: [51_000.0, 51_000.0],
            }],
            ..MaskInputs::default()
        };
        let prop = |x: f64, z: f64| Placement {
            position: [x, 0.0, z],
            yaw: 0.0,
            scale: 1.0,
            layer: Layer::Grass,
            kind: mercs_dressing::props::Kind::Grass,
            recipe: "grass_lush",
            variant: 0,
            rank: 0.0,
            reach: 40.0,
        };
        // On the road, beside it within the verge, and clear of both.
        let close = footprint_check(
            &inputs,
            &[
                prop(100.0, 100.0),
                prop(1_000.0, 500.0),
                prop(20_000.0, 20_000.0),
            ],
        );
        assert_eq!(close.len(), 2, "{close:#?}");
        // Inside the box's clearance.
        let close = footprint_check(&inputs, &[prop(51_500.0, 50_500.0)]);
        assert_eq!(close.len(), 1);
    }
}
