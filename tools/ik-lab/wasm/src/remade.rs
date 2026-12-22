//! **A remade Mech on its own hinges and soles**, as the client builds one
//! (`crates/mercs-client/src/remake.rs`'s `load` and `glb_meshes`, and
//! `remake_mission.rs`'s `Mission::load`): the package's parts placed on the
//! archive's rig, every node at the package's moved place or the archive's,
//! and the soles the lowest share of each foot part. The client's code is
//! not a library the lab can link (it carries the renderer), so this is a
//! port of those few steps, kept to what the gait and the draw need: no
//! maps, no livery, no cockpit variants.

use std::collections::BTreeMap;

use mercs_assets::chassis_model::ChassisModel;
use serde_json::Value;

/// `remake_mission.rs`'s `SOLE_SHARE`: how much of each foot part's height
/// counts as its sole.
pub const SOLE_SHARE: f32 = 0.15;

/// One drawn part, in the preview's frame (the archive's world axes), as
/// `remake::Part` holds it.
pub struct Part {
    /// The archive part it stands for.
    pub index: usize,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// A package read for the lab.
pub struct Remade {
    pub parts: Vec<Part>,
    /// Every node's place: the archive's, and the package's moved ones over
    /// them (`Mission::load`'s `pivots`).
    pub pivots: BTreeMap<i32, [f32; 3]>,
    /// The soles, by archive part index, in the rig's axes.
    pub soles: Vec<(usize, [f32; 3])>,
    /// How many nodes the fit moved.
    pub moved: usize,
    /// **Its own walk** (`remake.json`'s `gait`, the client's
    /// `remake::Package::gait`): `Tuning`'s fields by name, which the page
    /// sets on its sliders as it loads the package.
    pub gait: BTreeMap<String, f32>,
}

struct Mesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// The meshes of a binary glTF by node name: `remake::glb_meshes`, less the
/// cockpit's extra attributes.
fn glb_meshes(bytes: &[u8]) -> Result<BTreeMap<String, Mesh>, String> {
    let word = |at: usize| -> Result<u32, String> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "model.glb is truncated".to_owned())
    };
    if bytes.get(..4) != Some(b"glTF") || word(4)? != 2 {
        return Err("model.glb is not a binary glTF 2".into());
    }
    let json_len = word(12)? as usize;
    let json: Value = serde_json::from_slice(
        bytes
            .get(20..20 + json_len)
            .ok_or("model.glb is truncated")?,
    )
    .map_err(|e| format!("model.glb: {e}"))?;
    let bin_at = 20 + json_len;
    let bin_len = word(bin_at)? as usize;
    let bin = bytes
        .get(bin_at + 8..bin_at + 8 + bin_len)
        .ok_or("model.glb is truncated")?;
    let accessor = |index: &Value, components: usize| -> Result<Vec<f32>, String> {
        let a = &json["accessors"][index.as_u64().ok_or("an accessor is missing")? as usize];
        let view = &json["bufferViews"]
            [a["bufferView"].as_u64().ok_or("an accessor has no view")? as usize];
        let count = a["count"].as_u64().ok_or("an accessor has no count")? as usize;
        let width = match a["componentType"].as_u64() {
            Some(5126 | 5125) => 4,
            Some(5123) => 2,
            Some(5121) => 1,
            _ => return Err("an accessor's component type is not supported".into()),
        };
        let kind = a["componentType"].as_u64().unwrap_or(0);
        let element = width * components;
        let stride = view["byteStride"].as_u64().map_or(element, |s| s as usize);
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        if stride < element || count == 0 || start + stride * (count - 1) + element > bin.len() {
            return Err("an accessor runs past the buffer".into());
        }
        let mut out = Vec::with_capacity(count * components);
        for i in 0..count {
            for c in 0..components {
                let at = start + i * stride + c * width;
                let raw = &bin[at..at + width];
                out.push(match kind {
                    5126 => f32::from_le_bytes(raw.try_into().unwrap()),
                    5125 => u32::from_le_bytes(raw.try_into().unwrap()) as f32,
                    5123 => f32::from(u16::from_le_bytes(raw.try_into().unwrap())),
                    _ => f32::from(raw[0]),
                });
            }
        }
        Ok(out)
    };
    let mut meshes = BTreeMap::new();
    for node in json["nodes"].as_array().ok_or("model.glb has no nodes")? {
        let Some(name) = node["name"].as_str() else {
            continue;
        };
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let mesh = &json["meshes"][mesh as usize];
        let Some(primitive) = mesh["primitives"].as_array().and_then(|p| p.first()) else {
            continue;
        };
        let attributes = &primitive["attributes"];
        let positions = accessor(&attributes["POSITION"], 3)?;
        let normals = accessor(&attributes["NORMAL"], 3)?;
        let count = positions.len() / 3;
        let uvs = if attributes.get("TEXCOORD_0").is_some() {
            accessor(&attributes["TEXCOORD_0"], 2)?
        } else {
            vec![0.0; count * 2]
        };
        let indices = accessor(&primitive["indices"], 1)?
            .into_iter()
            .map(|i| i as u32)
            .collect();
        meshes.insert(
            name.to_owned(),
            Mesh {
                positions: positions
                    .chunks_exact(3)
                    .map(|c| [c[0], c[1], c[2]])
                    .collect(),
                normals: normals
                    .chunks_exact(3)
                    .map(|c| [c[0], c[1], c[2]])
                    .collect(),
                uvs: uvs.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
                indices,
            },
        );
    }
    Ok(meshes)
}

/// **Read a package** (`remake.json` and `model.glb`) against the archive's
/// chassis, as `remake::load` places its parts and `Mission::load` finds
/// its pivots and soles.
pub fn load(model: &ChassisModel, manifest: &[u8], glb: &[u8]) -> Result<Remade, String> {
    let manifest: Value =
        serde_json::from_slice(manifest).map_err(|e| format!("remake.json: {e}"))?;
    let listed = manifest["parts"]
        .as_object()
        .ok_or("remake.json has no parts")?;
    let mut origin: BTreeMap<i32, [f32; 3]> = BTreeMap::new();
    for (key, entry) in manifest["moved_nodes"].as_object().into_iter().flatten() {
        let key: i32 = key
            .parse()
            .map_err(|_| "a moved node's key is not a number")?;
        let here: Vec<f32> = entry["position"]
            .as_array()
            .ok_or("a moved node has no position")?
            .iter()
            .filter_map(|v| v.as_f64().map(|v| v as f32))
            .collect();
        let [x, y, z] = here[..] else {
            return Err("a moved node's position is not three numbers".into());
        };
        origin.insert(key, [x, y, z]);
    }
    let meshes = glb_meshes(glb)?;
    // The parts drawn, and after them the gun barrels cut from their arms as
    // meshes of their own (`barrels`), each at rest on its arm.
    let mut drawn: Vec<(&str, &str)> = listed
        .iter()
        .filter(|(_, entry)| entry["drawn"].as_bool().unwrap_or(true))
        .map(|(name, _)| (name.as_str(), name.as_str()))
        .collect();
    for entry in manifest["barrels"].as_array().into_iter().flatten() {
        let (Some(name), Some(mesh)) = (entry["part"].as_str(), entry["mesh"].as_str()) else {
            return Err("a barrel names no part or no mesh".into());
        };
        drawn.push((name, mesh));
    }
    let mut parts = Vec::new();
    for (name, mesh) in drawn {
        let Some(mesh) = meshes.get(mesh) else {
            continue;
        };
        let Some(index) = model.part_names.iter().position(|n| n == name) else {
            return Err(format!("{name}: not among the archive's parts"));
        };
        let node = model.part_nodes[index].node_key;
        let at = match origin.get(&node) {
            Some(p) => *p,
            None => model
                .node_origin(node)
                .ok_or_else(|| format!("{name}: its node has no place in the archive"))?,
        };
        // The package's axes are the archive's model axes; the preview's are
        // its world axes, which turn the Mech about y (`to_world_axes`).
        let world = |p: [f32; 3]| [-p[0], p[1], -p[2]];
        parts.push(Part {
            index,
            positions: mesh
                .positions
                .iter()
                .map(|p| world([p[0] + at[0], p[1] + at[1], p[2] + at[2]]))
                .collect(),
            normals: mesh.normals.iter().map(|n| world(*n)).collect(),
            uvs: mesh.uvs.clone(),
            indices: mesh.indices.clone(),
        });
    }
    if parts.is_empty() {
        return Err("the package draws no part".into());
    }
    // `Mission::load`: the pivots, and the soles from each foot part's
    // lowest share, turned back to the rig's axes.
    let mut pivots: BTreeMap<i32, [f32; 3]> = model.node_origins.clone();
    pivots.extend(origin.iter().map(|(k, v)| (*k, *v)));
    let feet = model.foot_parts();
    let mut soles = Vec::new();
    for part in &parts {
        if !feet.contains(&part.index) {
            continue;
        }
        let rest: Vec<[f32; 3]> = part
            .positions
            .iter()
            .map(|p| [-p[0], p[1], -p[2]])
            .collect();
        let bottom = rest.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let top = rest.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let cut = bottom + (top - bottom) * SOLE_SHARE;
        soles.extend(
            rest.iter()
                .filter(|p| p[1] <= cut)
                .map(|p| (part.index, *p)),
        );
    }
    let gait = manifest["gait"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), v.as_f64()? as f32)))
        .collect();
    Ok(Remade {
        parts,
        pivots,
        soles,
        moved: origin.len(),
        gait,
    })
}
