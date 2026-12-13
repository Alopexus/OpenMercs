//! **A remade package's geometry, read for the simulation** (ADR 0251; ADR
//! 0049 section 7): the half of a package that collides. The client's
//! `world_assets::read_package` reads its packages through
//! [`geometry_of`] and adds what it draws by (materials, texels, normals,
//! levels of detail); a server, which draws nothing, reads only this
//! ([`read_sheet`], [`read_sheets`]). So the two sides cannot disagree
//! about a package's triangles: there is one reader of them.
//!
//! A package is a folder holding `model.glb` (a binary glTF 2: a root node
//! of format [`FORMAT`] naming the `POLY` and its geometry key, scaled to
//! metres over archive-unit mesh data, under it a node per remade block
//! with `extras.block_index` and a mesh of triangle primitives) and
//! `remake.json` (its role, and for a sheet made anew its seat). **No image
//! is read here, and nothing of a package is ever committed.**

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mercs_app::sheet_collision::{SheetTriangles, Triangle};
use serde_json::Value;

/// The root node's `extras.format`.
pub const FORMAT: &str = "openmercs-world-remake";

/// `remake.json`'s field under `stats` for a sheet's seat, in metres.
pub const SEAT_FIELD: &str = "floor_reference_m";

/// What [`SEAT_FIELD`] of a `remake.json` says, in archive units: `None`
/// where it is absent, is not a number, or is further from the frame's
/// zero than a mountain is high (a field that is not a seat).
#[must_use]
pub fn seat_of(remake: &Value) -> Option<i32> {
    let metres = remake["stats"][SEAT_FIELD].as_f64()?;
    let units = (metres * 100.0).round();
    #[allow(clippy::cast_possible_truncation)]
    (units.is_finite() && units.abs() <= 100_000.0).then_some(units as i32)
}

/// A package's `remake.json`, where it has one that parses.
#[must_use]
pub fn remake_of(dir: &Path) -> Option<Value> {
    std::fs::read(dir.join("remake.json"))
        .ok()
        .and_then(|text| serde_json::from_slice::<Value>(&text).ok())
}

/// Whether a `remake.json` says its package is a terrain sheet.
#[must_use]
pub fn sheet_of(remake: Option<&Value>) -> bool {
    remake.is_some_and(|remake| remake["role"].as_str() == Some("terrain-sheet"))
}

/// One triangle primitive of a remade block: where it is in the glTF (for
/// a reader that wants its other attributes), its positions in the block's
/// own archive units, and its triangles with no area-less one.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryPrimitive {
    /// `meshes[mesh].primitives[primitive]`.
    pub mesh: usize,
    pub primitive: usize,
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// One remade block: its node's name and its triangle primitives.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryBlock {
    pub name: String,
    pub primitives: Vec<GeometryPrimitive>,
}

/// **A package's geometry**: its `POLY`, its geometry key and its remade
/// blocks by their index in the resource (a block node with no mesh is
/// not one).
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub poly: String,
    pub key: String,
    pub blocks: BTreeMap<usize, GeometryBlock>,
}

/// **Read a package's geometry from its `model.glb`'s chunks**: the one
/// root of format [`FORMAT`] (not moved), its `poly` and 64-digit
/// `geometry_key`, and under it each block's triangle primitives (mode 4),
/// positions finite, indices in range, the triangles with no area left out.
///
/// # Errors
///
/// Why the package is not one.
pub fn geometry_of(json: &Value, bin: &[u8]) -> Result<Geometry, String> {
    let roots: Vec<&Value> = json["nodes"]
        .as_array()
        .ok_or("model.glb has no nodes")?
        .iter()
        .filter(|node| node["extras"]["format"].as_str() == Some(FORMAT))
        .collect();
    let [root] = roots[..] else {
        return Err(format!(
            "model.glb has {} roots of format {FORMAT}",
            roots.len()
        ));
    };
    let poly = root["extras"]["poly"]
        .as_str()
        .ok_or("the root names no poly")?
        .to_ascii_uppercase();
    let key = root["extras"]["geometry_key"]
        .as_str()
        .ok_or("the root carries no geometry_key")?
        .to_owned();
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{poly}: the geometry key is not 64 hex digits"));
    }
    // The root's scale makes metres; a child moved or turned would place
    // its block somewhere the original's is not.
    if ["translation", "rotation", "matrix"]
        .iter()
        .any(|k| root.get(k).is_some())
    {
        return Err(format!("{poly}: the root is moved"));
    }
    let mut blocks = BTreeMap::new();
    for child in root["children"]
        .as_array()
        .ok_or("the root has no blocks")?
    {
        let node = &json["nodes"][child.as_u64().ok_or("a child is not an index")? as usize];
        let name = node["name"].as_str().unwrap_or("?");
        if ["translation", "rotation", "scale", "matrix", "children"]
            .iter()
            .any(|k| node.get(k).is_some())
        {
            return Err(format!("{poly}: block {name} is moved or parented"));
        }
        let index = node["extras"]["block_index"]
            .as_u64()
            .ok_or_else(|| format!("{poly}: block {name} has no block_index"))?
            as usize;
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let mut primitives = Vec::new();
        for (at, primitive) in json["meshes"][mesh as usize]["primitives"]
            .as_array()
            .ok_or_else(|| format!("{poly}: block {name} has no primitives"))?
            .iter()
            .enumerate()
        {
            if primitive["mode"].as_u64().is_some_and(|m| m != 4) {
                continue;
            }
            let positions = floats(json, bin, &primitive["attributes"]["POSITION"], 3)?;
            let count = positions.len() / 3;
            let indices = integers(json, bin, &primitive["indices"])?;
            if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= count) {
                return Err(format!("{poly}: {name}'s indices are malformed"));
            }
            let positions: Vec<[f32; 3]> = positions
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2]])
                .collect();
            if positions.iter().flatten().any(|v| !v.is_finite()) {
                return Err(format!("{poly}: {name} has a position that is not finite"));
            }
            let triangles: Vec<[u32; 3]> = indices
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2]])
                .filter(|t| has_area(t.map(|i| positions[i as usize])))
                .collect();
            primitives.push(GeometryPrimitive {
                mesh: mesh as usize,
                primitive: at,
                positions,
                triangles,
            });
        }
        blocks.insert(
            index,
            GeometryBlock {
                name: name.to_owned(),
                primitives,
            },
        );
    }
    Ok(Geometry { poly, key, blocks })
}

/// A primitive's triangles by their corners, in its order and winding:
/// what the simulation collides with, the client's and a server's alike.
pub fn corners<'a>(
    positions: &'a [[f32; 3]],
    triangles: &'a [[u32; 3]],
) -> impl Iterator<Item = Triangle> + 'a {
    triangles
        .iter()
        .map(|t| t.map(|corner| positions[corner as usize]))
}

/// **A package's collision**: every block's triangles, in the package's
/// order and winding, seated by `seat`.
#[must_use]
pub fn triangles_of(geometry: &Geometry, seat: Option<i32>) -> SheetTriangles {
    SheetTriangles {
        poly: geometry.poly.clone(),
        key: geometry.key.clone(),
        seat,
        blocks: geometry
            .blocks
            .iter()
            .map(|(index, block)| {
                let triangles = block
                    .primitives
                    .iter()
                    .flat_map(|p| corners(&p.positions, &p.triangles))
                    .collect();
                (*index, triangles)
            })
            .collect(),
    }
}

/// **Read a terrain sheet package's collision** (a server's reader): its
/// triangles seated by its own seat ([`seat_of`]), or `None` for a package
/// that is not a terrain sheet. No image, texel or normal is read.
///
/// # Errors
///
/// Why the package cannot be read.
pub fn read_sheet(dir: &Path) -> Result<Option<SheetTriangles>, String> {
    let remake = remake_of(dir);
    if !sheet_of(remake.as_ref()) {
        return Ok(None);
    }
    let path = dir.join("model.glb");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (json, bin) = glb_chunks(&bytes)?;
    let geometry = geometry_of(&json, bin)?;
    Ok(Some(triangles_of(
        &geometry,
        remake.as_ref().and_then(seat_of),
    )))
}

/// **Every terrain sheet package under `roots`** ([`found_dirs`]), one per
/// `POLY` and key (the first found), as collision; with what was refused or
/// passed over, a line each.
#[must_use]
pub fn read_sheets(roots: &[PathBuf]) -> (Vec<SheetTriangles>, Vec<String>) {
    let mut sheets: Vec<SheetTriangles> = Vec::new();
    let mut report = Vec::new();
    for dir in found_dirs(roots) {
        match read_sheet(&dir) {
            Ok(Some(sheet)) => {
                if sheets
                    .iter()
                    .any(|s| s.poly == sheet.poly && s.key == sheet.key)
                {
                    report.push(format!(
                        "{}: a second package of the same key in {}, not read",
                        sheet.poly,
                        dir.display()
                    ));
                    continue;
                }
                sheets.push(sheet);
            }
            Ok(None) => report.push(format!("{}: not a terrain sheet, not read", dir.display())),
            Err(why) => report.push(format!("{}: refused ({why})", dir.display())),
        }
    }
    (sheets, report)
}

/// Every package under the roots, as found: a folder holding `model.glb`,
/// or one level down from it, each root's in their names' order.
#[must_use]
pub fn found_dirs(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        if root.join("model.glb").is_file() {
            out.push(root.clone());
            continue;
        }
        let entries = match std::fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) => {
                eprintln!(
                    "world assets: WARNING: cannot read package root {}: {error}",
                    root.display()
                );
                continue;
            }
        };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("model.glb").is_file())
            .collect();
        dirs.sort();
        out.extend(dirs);
    }
    out
}

/// Whether a triangle has area: one with none draws nothing, and its
/// normal would not be a direction.
#[must_use]
pub fn has_area(corners: [[f32; 3]; 3]) -> bool {
    let [a, b, c] = corners.map(|p| p.map(f64::from));
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    n.iter().any(|v| *v != 0.0)
}

/// A binary glTF's JSON and its binary chunk.
///
/// # Errors
///
/// Why the bytes are not a binary glTF 2.
pub fn glb_chunks(bytes: &[u8]) -> Result<(Value, &[u8]), String> {
    let word = |at: usize| -> Result<u32, String> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "model.glb is truncated".to_owned())
    };
    if bytes.get(..4) != Some(b"glTF") || word(4)? != 2 || word(8)? as usize != bytes.len() {
        return Err("model.glb is not a binary glTF 2".into());
    }
    let json_len = word(12)? as usize;
    if word(16)? != 0x4E4F_534A {
        return Err("model.glb's first chunk is not JSON".into());
    }
    let json: Value = serde_json::from_slice(
        bytes
            .get(20..20 + json_len)
            .ok_or("model.glb is truncated")?,
    )
    .map_err(|e| format!("model.glb: {e}"))?;
    let at = 20 + json_len;
    let bin_len = word(at)? as usize;
    if word(at + 4)? != 0x004E_4942 {
        return Err("model.glb's second chunk is not binary".into());
    }
    let bin = bytes
        .get(at + 8..at + 8 + bin_len)
        .ok_or("model.glb is truncated")?;
    Ok((json, bin))
}

/// An accessor's bytes: where they start, their stride, the element count
/// and the component type, checked against the buffer.
fn view<'a>(
    json: &Value,
    bin: &'a [u8],
    index: &Value,
    components: usize,
) -> Result<(&'a [u8], usize, usize, u64), String> {
    let a = &json["accessors"][index.as_u64().ok_or("an accessor is missing")? as usize];
    let view =
        &json["bufferViews"][a["bufferView"].as_u64().ok_or("an accessor has no view")? as usize];
    let count = a["count"].as_u64().ok_or("an accessor has no count")? as usize;
    let kind = a["componentType"].as_u64().unwrap_or(0);
    let width = match kind {
        5126 | 5125 => 4,
        5123 => 2,
        5121 => 1,
        _ => return Err("an accessor's component type is not supported".into()),
    };
    let element = width * components;
    let stride = view["byteStride"].as_u64().map_or(element, |s| s as usize);
    let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    if count == 0 {
        return Ok((&[], stride, 0, kind));
    }
    if stride < element || start + stride * (count - 1) + element > bin.len() {
        return Err("an accessor runs past the buffer".into());
    }
    Ok((&bin[start..], stride, count, kind))
}

/// A float accessor's values, `components` to an element.
///
/// # Errors
///
/// Why the accessor cannot be read as floats.
pub fn floats(
    json: &Value,
    bin: &[u8],
    index: &Value,
    components: usize,
) -> Result<Vec<f32>, String> {
    let (data, stride, count, kind) = view(json, bin, index, components)?;
    if kind != 5126 {
        return Err("a float accessor is not float".into());
    }
    let mut out = Vec::with_capacity(count * components);
    for i in 0..count {
        for c in 0..components {
            let at = i * stride + c * 4;
            out.push(f32::from_le_bytes([
                data[at],
                data[at + 1],
                data[at + 2],
                data[at + 3],
            ]));
        }
    }
    Ok(out)
}

/// An index accessor's values, exactly.
///
/// # Errors
///
/// Why the accessor cannot be read as integers.
pub fn integers(json: &Value, bin: &[u8], index: &Value) -> Result<Vec<u32>, String> {
    let (data, stride, count, kind) = view(json, bin, index, 1)?;
    (0..count)
        .map(|i| {
            let at = i * stride;
            Ok(match kind {
                5125 => u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]),
                5123 => u32::from(u16::from_le_bytes([data[at], data[at + 1]])),
                5121 => u32::from(data[at]),
                _ => return Err("an index accessor is not an integer".to_owned()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package of one block: four corners, a triangle with area and one
    /// with none, in `dir`, with `remake` as its `remake.json`.
    fn write_package(dir: &Path, remake: &Value) {
        let positions: [[f32; 3]; 4] = [
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 50.0, 100.0],
            [200.0, 0.0, 0.0],
        ];
        let indices: [u16; 6] = [0, 1, 2, 0, 1, 3];
        let mut bin: Vec<u8> = positions
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        bin.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
        let json = serde_json::json!({
            "asset": {"version": "2.0"},
            "nodes": [
                {"name": "TL1TEST", "scale": [0.01, 0.01, 0.01], "children": [1],
                 "extras": {"format": FORMAT, "poly": "tl1test", "geometry_key": "0a".repeat(32)}},
                {"name": "block 0", "mesh": 0, "extras": {"block_index": 0}}
            ],
            "meshes": [{"primitives": [
                {"attributes": {"POSITION": 0}, "indices": 1, "material": 0, "mode": 4}
            ]}],
            "materials": [{"name": "flat.0001"}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"}
            ],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12}
            ],
            "buffers": [{"byteLength": 60}]
        });
        let mut text = serde_json::to_vec(&json).unwrap();
        while text.len() % 4 != 0 {
            text.push(b' ');
        }
        let mut glb = Vec::new();
        let total = 12 + 8 + text.len() + 8 + bin.len();
        for word in [
            0x4654_6C67u32,
            2,
            total as u32,
            text.len() as u32,
            0x4E4F_534A,
        ] {
            glb.extend(word.to_le_bytes());
        }
        glb.extend(&text);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(0x004E_4942u32.to_le_bytes());
        glb.extend(&bin);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("model.glb"), glb).unwrap();
        std::fs::write(dir.join("remake.json"), serde_json::to_vec(remake).unwrap()).unwrap();
    }

    /// **The collision-only reader** (ADR 0251): a terrain sheet's
    /// triangles with area, in the package's order, seated by its own
    /// seat, their digest the one a recording and the handshake carry; a
    /// package that is not a sheet is passed over; a second package of the
    /// same key is not read; a moved root refuses the package.
    #[test]
    fn a_sheet_package_is_read_for_its_collision_alone() {
        let root = std::env::temp_dir().join(format!("mercs-sheet-package-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sheet = serde_json::json!({"role": "terrain-sheet", "stats": {SEAT_FIELD: -1.2}});
        write_package(&root.join("a"), &sheet);
        write_package(&root.join("b"), &sheet);
        write_package(&root.join("c"), &serde_json::json!({"role": "structure"}));
        let read = read_sheet(&root.join("a")).unwrap().expect("a sheet");
        assert_eq!(read.poly, "TL1TEST");
        assert_eq!(read.seat, Some(-120));
        assert_eq!(
            read.blocks[&0],
            vec![[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 50.0, 100.0]]]
        );
        assert_eq!(
            read.digest(),
            mercs_assets::geometry_key::collision_digest(
                read.blocks.iter().map(|(i, t)| (*i, t.as_slice()))
            )
        );
        assert_eq!(read_sheet(&root.join("c")).unwrap(), None);
        let (sheets, report) = read_sheets(std::slice::from_ref(&root));
        assert_eq!(sheets, vec![read]);
        assert_eq!(report.len(), 2, "{report:?}");
        let bytes = std::fs::read(root.join("a").join("model.glb")).unwrap();
        let (mut json, bin) = glb_chunks(&bytes).unwrap();
        json["nodes"][0]["translation"] = serde_json::json!([0.0, 1.0, 0.0]);
        assert!(geometry_of(&json, bin).unwrap_err().contains("moved"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
