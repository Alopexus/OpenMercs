//! Does a remade structure stay inside the original's box? Stream W's check
//! for the detail pass (`docs/PLAN_ENHANCED_WORLD_AND_VR.md`, *W3*).
//!
//! ```text
//! mercs-remake world-box-check <exported.glb | directory> <remade.glb | directory>
//!     [--tolerance <metres>] [--csv <file>]
//! ```
//!
//! **Why the box.** A kind-0 or kind-1 placement is stopped by one
//! axis-aligned box and nothing else: the collider dispatch's slab test reads
//! the node's six-float box, which is measured once from the node's own
//! vertices, the least and greatest of each axis (`docs/world-assets/detail.md`,
//! *The box*, read in both builds). A shot hits a building where that box is,
//! and a Mech stops there. Stream W keeps the original's box in every case
//! (W5), so a remade building that reaches outside it shows geometry a shot
//! passes through, and one that falls well inside it shows air a shot stops on.
//!
//! **What it measures.** The exported file (`world-export`) carries the
//! original's box as `collision.box`; a block with no box collider (a wreck,
//! node kind 4) carries only the drawn extent in its root's extras, and is
//! measured against that, labelled as its own extent. The remade file is
//! whatever Blender wrote: every triangle of every node except the
//! `collision.*` ones, in archive units through the node transforms
//! ([`world_export::node_triangles`]). The two are paired by the
//! **geometry key** in their roots' extras ([`world_export::geometry_key`]),
//! never by file name, so a remake checked here is a remake of that geometry.
//!
//! For each pair it reports the largest excursion past each of the box's six
//! sides, and how far the remake falls short of each side (its own extent
//! against the box): a remake should fill its box and not leave it. It fails
//! when any excursion is past `--tolerance` (default 0.01 m, one archive
//! unit), or when a remade file names no exported geometry.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::gltf;
use crate::world_export::{self, BOX_NODE, UNIT_SCALE};

/// The remade package's root `extras.format`.
pub const REMAKE_FORMAT: &str = "openmercs-world-remake";

/// The default tolerance: one archive unit.
pub const DEFAULT_TOLERANCE_M: f64 = 0.01;

/// The box a remake is held to, in archive units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    pub low: [f64; 3],
    pub high: [f64; 3],
    /// True when the box is a collider (kinds 0 and 1, or a sheet's broad
    /// phase); false when it is only the block's drawn extent.
    pub collider: bool,
}

/// How a set of points sits against a box, in archive units. Every figure is
/// zero or positive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fit {
    /// How far past each side the furthest point reaches: `-x`, `-y`, `-z`
    /// in `below`, `+x`, `+y`, `+z` in `above`.
    pub below: [f64; 3],
    pub above: [f64; 3],
    /// How far short of each side the nearest point stops.
    pub short_below: [f64; 3],
    pub short_above: [f64; 3],
    pub points: usize,
}

impl Fit {
    #[must_use]
    pub fn largest_excursion(&self) -> f64 {
        self.below
            .iter()
            .chain(&self.above)
            .fold(0.0f64, |a, &b| a.max(b))
    }

    #[must_use]
    pub fn largest_shortfall(&self) -> f64 {
        self.short_below
            .iter()
            .chain(&self.short_above)
            .fold(0.0f64, |a, &b| a.max(b))
    }
}

/// Measure `points` against `limit`.
#[must_use]
pub fn fit(points: &[[f64; 3]], limit: &Limit) -> Fit {
    let mut out = Fit {
        points: points.len(),
        ..Fit::default()
    };
    if points.is_empty() {
        return out;
    }
    let mut least = points[0];
    let mut most = points[0];
    for p in points {
        for axis in 0..3 {
            out.below[axis] = out.below[axis].max(limit.low[axis] - p[axis]);
            out.above[axis] = out.above[axis].max(p[axis] - limit.high[axis]);
            least[axis] = least[axis].min(p[axis]);
            most[axis] = most[axis].max(p[axis]);
        }
    }
    for axis in 0..3 {
        out.short_below[axis] = (least[axis] - limit.low[axis]).max(0.0);
        out.short_above[axis] = (limit.high[axis] - most[axis]).max(0.0);
    }
    out
}

/// The first scene root's extras.
fn root_extras(document: &gltf::Document) -> Result<Value, String> {
    let walked = document.walk()?;
    walked
        .iter()
        .find(|(_, parent, _)| parent.is_none())
        .map(|(index, _, _)| document.node(*index)["extras"].clone())
        .ok_or_else(|| "the file has no root node".to_owned())
}

fn triple(value: &Value) -> Option<[f64; 3]> {
    let a = value.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

/// What an exported file holds a remake to: its `collision.box`, or failing
/// that its drawn extent. With its geometry key and `POLY` name.
pub fn limit_of_export(bytes: &[u8]) -> Result<(String, String, Limit), String> {
    let document = gltf::parse(bytes)?;
    let extras = root_extras(&document)?;
    if extras["format"].as_str() != Some(world_export::FORMAT) {
        return Err("not a world-export file".to_owned());
    }
    let key = extras["geometry_key"]
        .as_str()
        .ok_or("the export carries no geometry_key (written before W3)")?
        .to_owned();
    let poly = extras["poly"].as_str().unwrap_or("").to_owned();
    for (index, _, _) in document.walk()? {
        let node = document.node(index);
        if node["name"].as_str() == Some(BOX_NODE) {
            let low = triple(&node["extras"]["min"]).ok_or("collision.box has no min")?;
            let high = triple(&node["extras"]["max"]).ok_or("collision.box has no max")?;
            return Ok((
                key,
                poly,
                Limit {
                    low,
                    high,
                    collider: true,
                },
            ));
        }
    }
    let extent = &extras["drawn_extent"];
    let low = triple(&extent["min"]).ok_or("the export has no box and no drawn extent")?;
    let high = triple(&extent["max"]).ok_or("the export has no box and no drawn extent")?;
    Ok((
        key,
        poly,
        Limit {
            low,
            high,
            collider: false,
        },
    ))
}

/// What a remade file holds, for the check.
#[derive(Debug, Clone)]
pub struct Remade {
    pub key: String,
    pub poly: String,
    /// Every drawn triangle's corners, in archive units.
    pub points: Vec<[f64; 3]>,
    pub triangles: usize,
}

/// Read a remade file: its geometry key, `POLY` name and every drawn
/// triangle corner in archive units.
pub fn points_of_remake(bytes: &[u8]) -> Result<Remade, String> {
    let document = gltf::parse(bytes)?;
    let extras = root_extras(&document)?;
    if extras["format"].as_str() != Some(REMAKE_FORMAT) {
        return Err(format!("not a remade world package ({REMAKE_FORMAT})"));
    }
    let key = extras["geometry_key"]
        .as_str()
        .ok_or("the remake carries no geometry_key")?
        .to_owned();
    let poly = extras["poly"].as_str().unwrap_or("").to_owned();
    let mut points = Vec::new();
    let mut triangles = 0;
    for (name, list) in world_export::node_triangles(bytes)? {
        if name.starts_with("collision.") {
            continue;
        }
        triangles += list.len();
        for (_, t) in list {
            points.extend(t.map(|p| p.map(f64::from)));
        }
    }
    Ok(Remade {
        key,
        poly,
        points,
        triangles,
    })
}

/// One remade file checked.
#[derive(Debug, Clone)]
pub struct Checked {
    pub file: PathBuf,
    pub poly: String,
    pub key: String,
    pub limit: Limit,
    pub fit: Fit,
    pub triangles: usize,
}

fn glbs(root: &Path) -> Result<Vec<PathBuf>, String> {
    if root.is_file() {
        return Ok(vec![root.to_owned()]);
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn metres(units: f64) -> f64 {
    units * f64::from(UNIT_SCALE)
}

/// Run the command. `args` follows its name.
pub fn run(args: Vec<String>) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut tolerance = DEFAULT_TOLERANCE_M;
    let mut csv = None;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--tolerance" => {
                tolerance = rest
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|t: &f64| *t >= 0.0)
                    .ok_or("--tolerance takes metres")?;
            }
            "--csv" => csv = Some(PathBuf::from(rest.next().ok_or("--csv takes a file")?)),
            _ => positional.push(arg),
        }
    }
    let [exports, remakes] = positional.as_slice() else {
        return Err(crate::usage());
    };
    let mut limits: BTreeMap<String, (String, Limit)> = BTreeMap::new();
    for path in glbs(Path::new(exports))? {
        if let Ok((key, poly, limit)) = limit_of_export(&read(&path)?) {
            limits.insert(key, (poly, limit));
        }
    }
    let mut checked = Vec::new();
    let mut unmatched = Vec::new();
    for path in glbs(Path::new(remakes))? {
        let Ok(Remade {
            key,
            poly,
            points,
            triangles,
        }) = points_of_remake(&read(&path)?)
        else {
            continue;
        };
        let Some((export_poly, limit)) = limits.get(&key) else {
            unmatched.push(format!("{} ({poly}, {key})", path.display()));
            continue;
        };
        if !export_poly.eq_ignore_ascii_case(&poly) {
            unmatched.push(format!(
                "{}: the key names {export_poly}, the file says {poly}",
                path.display()
            ));
            continue;
        }
        checked.push(Checked {
            file: path,
            poly,
            key,
            fit: fit(&points, limit),
            limit: *limit,
            triangles,
        });
    }
    let tolerance_units = tolerance / f64::from(UNIT_SCALE);
    let mut rows = vec![
        "file,poly,geometry_key,limit,triangles,points,largest_excursion_m,below_x_m,below_y_m,below_z_m,\
         above_x_m,above_y_m,above_z_m,largest_shortfall_m,within"
            .to_owned(),
    ];
    let mut failed = 0;
    for c in &checked {
        let within = c.fit.largest_excursion() <= tolerance_units;
        if !within {
            failed += 1;
        }
        let limit = if c.limit.collider {
            "collision box"
        } else {
            "own extent (no collider)"
        };
        println!(
            "{:<10} {:<26} {:>6} tris  largest excursion {:.4} m  largest shortfall {:.4} m  {}",
            c.poly,
            limit,
            c.triangles,
            metres(c.fit.largest_excursion()),
            metres(c.fit.largest_shortfall()),
            if within { "within" } else { "OUTSIDE" }
        );
        let side = |v: [f64; 3]| v.map(|x| format!("{:.5}", metres(x))).join(",");
        rows.push(format!(
            "{},{},{},{},{},{},{:.5},{},{},{:.5},{}",
            c.file.display(),
            c.poly,
            c.key,
            limit,
            c.triangles,
            c.fit.points,
            metres(c.fit.largest_excursion()),
            side(c.fit.below),
            side(c.fit.above),
            metres(c.fit.largest_shortfall()),
            within
        ));
    }
    if let Some(csv) = csv {
        std::fs::write(&csv, rows.join("\n") + "\n")
            .map_err(|e| format!("{}: {e}", csv.display()))?;
    }
    for u in &unmatched {
        println!("no exported geometry for {u}");
    }
    println!(
        "world-box-check: {} of {} remade files within {tolerance} m of their box; {} unmatched",
        checked.len() - failed,
        checked.len(),
        unmatched.len()
    );
    if checked.is_empty() {
        return Err("no remade file was checked".to_owned());
    }
    if failed > 0 || !unmatched.is_empty() {
        return Err(format!(
            "{failed} outside their box, {} unmatched",
            unmatched.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gltf::Builder;
    use serde_json::json;

    const UNIT: Limit = Limit {
        low: [-100.0, 0.0, -50.0],
        high: [100.0, 300.0, 50.0],
        collider: true,
    };

    #[test]
    fn a_point_inside_reaches_nothing_and_one_outside_is_measured_per_side() {
        let inside = fit(&[[0.0, 0.0, 0.0], [100.0, 300.0, 50.0]], &UNIT);
        assert_eq!(inside.largest_excursion(), 0.0);
        let outside = fit(&[[0.0, 0.0, 0.0], [-103.0, 301.5, 0.0]], &UNIT);
        assert_eq!(outside.below, [3.0, 0.0, 0.0]);
        assert_eq!(outside.above, [0.0, 1.5, 0.0]);
        assert_eq!(outside.largest_excursion(), 3.0);
    }

    #[test]
    fn a_remake_that_shrinks_is_short_of_its_box() {
        let f = fit(&[[-90.0, 0.0, -50.0], [100.0, 280.0, 50.0]], &UNIT);
        assert_eq!(f.largest_excursion(), 0.0);
        assert_eq!(f.short_below, [10.0, 0.0, 0.0]);
        assert_eq!(f.short_above, [0.0, 20.0, 0.0]);
        assert_eq!(f.largest_shortfall(), 20.0);
    }

    /// A remade file as Blender writes one: a root in metres carrying the
    /// format and the key, a child node with a translation.
    fn remake(key: &str, corners: &[[f32; 3]], collision: bool) -> Vec<u8> {
        let mut b = Builder::new();
        let positions: Vec<f32> = corners.iter().flatten().copied().collect();
        let indices: Vec<u32> = (0..corners.len() as u32).collect();
        let pos = b.floats(&positions, "VEC3", true);
        let ind = b.indices(&indices);
        b.meshes.push(json!({"name": "m", "primitives": [{
            "attributes": {"POSITION": pos}, "indices": ind, "mode": gltf::TRIANGLES}]}));
        // Metres, moved 1 m along x by the node.
        b.nodes
            .push(json!({"name": "b00.s_test", "mesh": 0, "translation": [1.0, 0.0, 0.0]}));
        let mut children = vec![0];
        if collision {
            // A collision node far outside, which the check must ignore.
            b.nodes
                .push(json!({"name": "collision.box", "mesh": 0, "translation": [90.0, 0.0, 0.0]}));
            children.push(1);
        }
        b.nodes.push(json!({"name": "S_TEST", "children": children,
            "extras": {"format": REMAKE_FORMAT, "poly": "S_TEST", "geometry_key": key}}));
        let root = b.nodes.len() - 1;
        b.glb(&[root], "test")
    }

    #[test]
    fn a_remade_file_is_read_in_archive_units_through_its_nodes() {
        // Corners in metres; the node adds 1 m along x.
        let bytes = remake(
            "k",
            &[[0.0, 0.0, 0.0], [-0.5, 2.0, 0.0], [-2.0, 3.0, 0.5]],
            true,
        );
        let r = points_of_remake(&bytes).unwrap();
        assert_eq!(
            (r.key.as_str(), r.poly.as_str(), r.triangles),
            ("k", "S_TEST", 1)
        );
        let f = fit(&r.points, &UNIT);
        // -2 m + 1 m = -1 m = -100 units: on the side. 3 m = 300: on the top.
        assert!(f.largest_excursion() < 1e-3, "{f:?}");
        assert!((f.short_above[0] - 0.0).abs() < 1e-3);
        // Moved 1 m further, the same remake leaves by 100 units.
        let bytes = remake(
            "k",
            &[[1.0, 0.0, 0.0], [0.5, 2.0, 0.0], [0.0, 3.0, 0.5]],
            false,
        );
        let f = fit(&points_of_remake(&bytes).unwrap().points, &UNIT);
        assert!((f.above[0] - 100.0).abs() < 1e-3, "{f:?}");
    }

    #[test]
    fn an_export_gives_its_collision_box_or_its_own_extent() {
        let mut b = Builder::new();
        b.nodes.push(json!({"name": BOX_NODE,
            "extras": {"min": [-1.0, 0.0, -2.0], "max": [1.0, 5.0, 2.0]}}));
        b.nodes.push(
            json!({"name": "S_X", "scale": [0.01, 0.01, 0.01], "children": [0],
            "extras": {"format": world_export::FORMAT, "poly": "S_X", "geometry_key": "abc",
                       "drawn_extent": {"min": [-9.0, -9.0, -9.0], "max": [9.0, 9.0, 9.0]}}}),
        );
        let (key, poly, limit) = limit_of_export(&b.glb(&[1], "t")).unwrap();
        assert_eq!((key.as_str(), poly.as_str()), ("abc", "S_X"));
        assert!(limit.collider);
        assert_eq!(
            (limit.low, limit.high),
            ([-1.0, 0.0, -2.0], [1.0, 5.0, 2.0])
        );

        let mut b = Builder::new();
        b.nodes.push(json!({"name": "SC_X",
            "extras": {"format": world_export::FORMAT, "poly": "SC_X", "geometry_key": "def",
                       "drawn_extent": {"min": [-9.0, -9.0, -9.0], "max": [9.0, 9.0, 9.0]}}}));
        let (_, _, limit) = limit_of_export(&b.glb(&[0], "t")).unwrap();
        assert!(!limit.collider);
        assert_eq!(limit.high, [9.0, 9.0, 9.0]);
        // A file from before the key is refused, not matched by name.
        let mut b = Builder::new();
        b.nodes
            .push(json!({"name": "OLD", "extras": {"format": world_export::FORMAT}}));
        assert!(limit_of_export(&b.glb(&[0], "t")).is_err());
    }
}
