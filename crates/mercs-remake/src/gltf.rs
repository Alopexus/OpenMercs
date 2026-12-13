//! A binary glTF 2.0 (`.glb`) writer and reader, as small as the world
//! export needs and no smaller.
//!
//! **Why a new one.** Nothing in `mercs-remake` wrote glTF before stream W:
//! the remade Mechs leave it as OBJ (`turnaround`'s `original.obj`) and come
//! back as GLB written by Blender (`tools/remake/export.py`), which the client
//! reads with `mercs_client::remake::glb_meshes`. That reader is the client's,
//! keyed to the packaged Mech's layout, and this crate does not depend on the
//! client. This module follows the same container rules: a `glTF` header of
//! version 2 whose length is the file's, a JSON chunk, then one binary chunk.
//!
//! What it writes: one buffer (the binary chunk), buffer views aligned to
//! four bytes, `FLOAT` and `UNSIGNED_INT` accessors, embedded PNG images and
//! one sampler. What it reads: any accessor of the six component types the
//! specification allows (not sparse), interleaved or not, node transforms as
//! a matrix or as translation, rotation and scale, and the images' bytes.
//! Enough to read back what this writes and what Blender's exporter writes.

use serde_json::{Map, Value, json};

/// `ARRAY_BUFFER` and `ELEMENT_ARRAY_BUFFER`.
const TARGET_VERTICES: u32 = 34962;
const TARGET_INDICES: u32 = 34963;
/// Component types.
const FLOAT: u64 = 5126;
const UNSIGNED_INT: u64 = 5125;
/// Sampler filters and wrap: point sampling, repeating.
pub const NEAREST: u32 = 9728;
pub const REPEAT: u32 = 10497;
/// Primitive modes.
pub const POINTS: u32 = 0;
pub const TRIANGLES: u32 = 4;

/// Builds one `.glb`.
#[derive(Debug, Default)]
pub struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    pub meshes: Vec<Value>,
    pub nodes: Vec<Value>,
    pub materials: Vec<Value>,
    textures: Vec<Value>,
    images: Vec<Value>,
    sampler: bool,
}

impl Builder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append `bytes` as a buffer view, aligned to four bytes.
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let mut view = json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
        });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    /// A `FLOAT` accessor of `kind` (`SCALAR`, `VEC2`, `VEC3`) over `values`,
    /// with its bounds when asked (`POSITION` must carry them).
    pub fn floats(&mut self, values: &[f32], kind: &str, bounds: bool) -> usize {
        let width = components(kind);
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(TARGET_VERTICES));
        let mut accessor = json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": values.len() / width,
            "type": kind,
        });
        if bounds && !values.is_empty() {
            let mut low = vec![f32::MAX; width];
            let mut high = vec![f32::MIN; width];
            for chunk in values.chunks_exact(width) {
                for (axis, value) in chunk.iter().enumerate() {
                    low[axis] = low[axis].min(*value);
                    high[axis] = high[axis].max(*value);
                }
            }
            accessor["min"] = json!(low);
            accessor["max"] = json!(high);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// An `UNSIGNED_INT` index accessor.
    pub fn indices(&mut self, values: &[u32]) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(TARGET_INDICES));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": UNSIGNED_INT,
            "count": values.len(),
            "type": "SCALAR",
        }));
        self.accessors.len() - 1
    }

    /// An embedded PNG image, and a texture sampling it through the one
    /// sampler (nearest, repeating). Returns the texture's index.
    pub fn png_texture(&mut self, name: &str, png: &[u8]) -> usize {
        let view = self.view(png, None);
        self.images.push(json!({
            "name": name,
            "mimeType": "image/png",
            "bufferView": view,
        }));
        self.sampler = true;
        self.textures.push(json!({
            "sampler": 0,
            "source": self.images.len() - 1,
        }));
        self.textures.len() - 1
    }

    /// The finished file, with `roots` as the one scene's nodes.
    #[must_use]
    pub fn glb(self, roots: &[usize], generator: &str) -> Vec<u8> {
        let mut document = Map::new();
        document.insert(
            "asset".to_owned(),
            json!({"version": "2.0", "generator": generator}),
        );
        document.insert("scene".to_owned(), json!(0));
        document.insert("scenes".to_owned(), json!([{ "nodes": roots }]));
        document.insert("nodes".to_owned(), Value::Array(self.nodes));
        let mut put = |name: &str, list: Vec<Value>| {
            if !list.is_empty() {
                document.insert(name.to_owned(), Value::Array(list));
            }
        };
        put("meshes", self.meshes);
        put("materials", self.materials);
        put("textures", self.textures);
        put("images", self.images);
        put("accessors", self.accessors);
        put("bufferViews", self.views);
        if self.sampler {
            document.insert(
                "samplers".to_owned(),
                json!([{
                    "magFilter": NEAREST,
                    "minFilter": NEAREST,
                    "wrapS": REPEAT,
                    "wrapT": REPEAT,
                }]),
            );
        }
        let mut bin = self.bin;
        if !bin.is_empty() {
            document.insert("buffers".to_owned(), json!([{ "byteLength": bin.len() }]));
        }
        let mut text = serde_json::to_vec(&Value::Object(document)).expect("JSON serialises");
        while text.len() % 4 != 0 {
            text.push(b' ');
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let total = 12 + 8 + text.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        if !bin.is_empty() {
            out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
            out.extend_from_slice(b"BIN\0");
            out.extend_from_slice(&bin);
        }
        out
    }
}

fn components(kind: &str) -> usize {
    match kind {
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" | "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => 1,
    }
}

/// A column-major 4×4 matrix, as glTF stores one.
pub type Matrix = [f64; 16];

pub const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// `a × b`, both column-major.
#[must_use]
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    out
}

/// A point through a column-major matrix.
#[must_use]
pub fn transform(m: &Matrix, p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row])
}

/// A read `.glb`: its JSON and its binary chunk.
#[derive(Debug, Clone)]
pub struct Document {
    pub json: Value,
    pub bin: Vec<u8>,
}

/// Parse a `.glb`.
pub fn parse(bytes: &[u8]) -> Result<Document, String> {
    let word = |at: usize| -> Result<u32, String> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "the glb is truncated".to_owned())
    };
    if bytes.get(..4) != Some(b"glTF") || word(4)? != 2 {
        return Err("not a binary glTF 2".to_owned());
    }
    if word(8)? as usize != bytes.len() {
        return Err("the glb's length is not its header's".to_owned());
    }
    let mut json = None;
    let mut bin = Vec::new();
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let length = word(at)? as usize;
        let kind = bytes.get(at + 4..at + 8).ok_or("the glb is truncated")?;
        let body = bytes
            .get(at + 8..at + 8 + length)
            .ok_or("a glb chunk runs past the end")?;
        match kind {
            b"JSON" => {
                json = Some(serde_json::from_slice(body).map_err(|e| format!("glb JSON: {e}"))?);
            }
            b"BIN\0" if bin.is_empty() => bin = body.to_vec(),
            _ => {}
        }
        at += 8 + length;
    }
    Ok(Document {
        json: json.ok_or("the glb has no JSON chunk")?,
        bin,
    })
}

impl Document {
    fn list(&self, name: &str) -> &[Value] {
        self.json[name].as_array().map_or(&[], Vec::as_slice)
    }

    fn view_bytes(&self, index: usize) -> Result<(&[u8], Option<usize>), String> {
        let view = self
            .list("bufferViews")
            .get(index)
            .ok_or_else(|| format!("bufferView {index} is missing"))?;
        if view["buffer"].as_u64().unwrap_or(0) != 0 {
            return Err("only the glb's own buffer is read".to_owned());
        }
        let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let length = view["byteLength"].as_u64().unwrap_or(0) as usize;
        let bytes = self
            .bin
            .get(offset..offset + length)
            .ok_or_else(|| format!("bufferView {index} runs past the buffer"))?;
        Ok((bytes, view["byteStride"].as_u64().map(|s| s as usize)))
    }

    /// An accessor's values, widened to `f64`, `count × components` of them,
    /// and the component count. Normalised integers are returned as stored.
    pub fn accessor(&self, index: usize) -> Result<(Vec<f64>, usize), String> {
        let accessor = self
            .list("accessors")
            .get(index)
            .ok_or_else(|| format!("accessor {index} is missing"))?;
        let width = components(accessor["type"].as_str().unwrap_or("SCALAR"));
        let count = accessor["count"].as_u64().unwrap_or(0) as usize;
        let kind = accessor["componentType"].as_u64().unwrap_or(0);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err(format!("accessor {index}: component type {kind}")),
        };
        if accessor.get("sparse").is_some() {
            return Err(format!("accessor {index} is sparse"));
        }
        let Some(view) = accessor["bufferView"].as_u64() else {
            return Ok((vec![0.0; count * width], width));
        };
        let (bytes, stride) = self.view_bytes(view as usize)?;
        let offset = accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = stride.unwrap_or(size * width);
        let mut out = Vec::with_capacity(count * width);
        for element in 0..count {
            for component in 0..width {
                let at = offset + element * stride + component * size;
                let b = bytes
                    .get(at..at + size)
                    .ok_or_else(|| format!("accessor {index} runs past its view"))?;
                out.push(match kind {
                    5120 => f64::from(b[0] as i8),
                    5121 => f64::from(b[0]),
                    5122 => f64::from(i16::from_le_bytes([b[0], b[1]])),
                    5123 => f64::from(u16::from_le_bytes([b[0], b[1]])),
                    5125 => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                    _ => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                });
            }
        }
        Ok((out, width))
    }

    /// An image's bytes, embedded through a buffer view.
    pub fn image_bytes(&self, index: usize) -> Result<&[u8], String> {
        let image = self
            .list("images")
            .get(index)
            .ok_or_else(|| format!("image {index} is missing"))?;
        let view = image["bufferView"]
            .as_u64()
            .ok_or_else(|| format!("image {index} is not embedded"))?;
        Ok(self.view_bytes(view as usize)?.0)
    }

    /// A node's own transform.
    #[must_use]
    pub fn local(&self, node: &Value) -> Matrix {
        if let Some(m) = node["matrix"].as_array().filter(|m| m.len() == 16) {
            return std::array::from_fn(|i| m[i].as_f64().unwrap_or(0.0));
        }
        let read = |name: &str, default: &[f64]| -> Vec<f64> {
            node[name].as_array().map_or_else(
                || default.to_vec(),
                |values| values.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect(),
            )
        };
        let t = read("translation", &[0.0, 0.0, 0.0]);
        let r = read("rotation", &[0.0, 0.0, 0.0, 1.0]);
        let s = read("scale", &[1.0, 1.0, 1.0]);
        let (x, y, z, w) = (r[0], r[1], r[2], r[3]);
        // Rotation columns, from the unit quaternion.
        let rotation = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let mut m = IDENTITY;
        for column in 0..3 {
            for row in 0..3 {
                m[column * 4 + row] = rotation[column][row] * s[column];
            }
        }
        m[12] = t[0];
        m[13] = t[1];
        m[14] = t[2];
        m
    }

    /// Every node reachable from the default scene, with its parent and its
    /// world matrix, parents first.
    pub fn walk(&self) -> Result<Vec<(usize, Option<usize>, Matrix)>, String> {
        let nodes = self.list("nodes");
        let scene = self.json["scene"].as_u64().unwrap_or(0) as usize;
        let roots: Vec<usize> = self
            .list("scenes")
            .get(scene)
            .and_then(|s| s["nodes"].as_array())
            .map(|r| {
                r.iter()
                    .filter_map(|n| n.as_u64())
                    .map(|n| n as usize)
                    .collect()
            })
            .unwrap_or_else(|| (0..nodes.len()).collect());
        let mut out = Vec::new();
        let mut stack: Vec<(usize, Option<usize>, Matrix)> = roots
            .into_iter()
            .rev()
            .map(|root| (root, None, IDENTITY))
            .collect();
        while let Some((index, parent, above)) = stack.pop() {
            if out.len() > nodes.len() {
                return Err("the node tree has a cycle".to_owned());
            }
            let node = nodes
                .get(index)
                .ok_or_else(|| format!("node {index} is missing"))?;
            let world = multiply(&above, &self.local(node));
            out.push((index, parent, world));
            if let Some(children) = node["children"].as_array() {
                for child in children.iter().rev().filter_map(Value::as_u64) {
                    stack.push((child as usize, Some(index), world));
                }
            }
        }
        Ok(out)
    }

    #[must_use]
    pub fn node(&self, index: usize) -> &Value {
        self.list("nodes").get(index).unwrap_or(&Value::Null)
    }

    #[must_use]
    pub fn mesh(&self, index: usize) -> &Value {
        self.list("meshes").get(index).unwrap_or(&Value::Null)
    }

    #[must_use]
    pub fn material(&self, index: usize) -> &Value {
        self.list("materials").get(index).unwrap_or(&Value::Null)
    }

    /// The image a texture samples.
    #[must_use]
    pub fn texture_image(&self, texture: usize) -> Option<usize> {
        self.list("textures")
            .get(texture)
            .and_then(|t| t["source"].as_u64())
            .map(|s| s as usize)
    }

    /// A primitive's triangles as index triples into its own vertices.
    pub fn triangles(&self, primitive: &Value) -> Result<Vec<[usize; 3]>, String> {
        let mode = primitive["mode"].as_u64().unwrap_or(u64::from(TRIANGLES));
        if mode != u64::from(TRIANGLES) {
            return Ok(Vec::new());
        }
        let indices: Vec<usize> = match primitive["indices"].as_u64() {
            Some(accessor) => self
                .accessor(accessor as usize)?
                .0
                .into_iter()
                .map(|i| i as usize)
                .collect(),
            None => {
                let position = primitive["attributes"]["POSITION"]
                    .as_u64()
                    .ok_or("a primitive has no POSITION")?;
                let count = self.accessor(position as usize)?.0.len() / 3;
                (0..count).collect()
            }
        };
        Ok(indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_glb_reads_back() {
        let mut builder = Builder::new();
        let positions = builder.floats(
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.5, -3.0],
            "VEC3",
            true,
        );
        let indices = builder.indices(&[0, 1, 2]);
        let texture = builder.png_texture("x", &[1, 2, 3, 4, 5]);
        builder.meshes.push(json!({"primitives": [{
            "attributes": {"POSITION": positions}, "indices": indices}]}));
        builder
            .nodes
            .push(json!({"name": "child", "mesh": 0, "translation": [1.0, 2.0, 3.0]}));
        builder
            .nodes
            .push(json!({"name": "root", "children": [0], "scale": [0.5, 0.5, 0.5]}));
        let bytes = builder.glb(&[1], "test");
        assert_eq!(bytes.len() % 4, 0);
        let document = parse(&bytes).expect("parses");
        let (values, width) = document.accessor(positions).unwrap();
        assert_eq!(width, 3);
        assert_eq!(values, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.5, -3.0]);
        assert_eq!(
            document.json["accessors"][positions]["min"],
            json!([0.0, 0.0, -3.0])
        );
        assert_eq!(document.image_bytes(0).unwrap(), &[1, 2, 3, 4, 5]);
        assert_eq!(document.texture_image(texture), Some(0));
        let walked = document.walk().unwrap();
        assert_eq!(walked.len(), 2);
        let (child, parent, world) = walked[1];
        assert_eq!((child, parent), (0, Some(1)));
        // The child's origin lands at half its translation.
        assert_eq!(transform(&world, [0.0, 0.0, 0.0]), [0.5, 1.0, 1.5]);
        let triangles = document
            .triangles(&document.json["meshes"][0]["primitives"][0])
            .unwrap();
        assert_eq!(triangles, vec![[0, 1, 2]]);
    }

    #[test]
    fn a_rotation_turns_as_the_specification_says() {
        // A quarter turn about +y takes +x to -z.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let node = json!({"rotation": [0.0, half, 0.0, half]});
        let document = Document {
            json: json!({}),
            bin: Vec::new(),
        };
        let p = transform(&document.local(&node), [1.0, 0.0, 0.0]);
        assert!((p[0]).abs() < 1e-12 && (p[2] + 1.0).abs() < 1e-12, "{p:?}");
    }

    #[test]
    fn a_matrix_node_is_taken_as_stored() {
        let mut m = IDENTITY;
        m[12] = 7.0;
        let document = Document {
            json: json!({}),
            bin: Vec::new(),
        };
        let node = json!({"matrix": m.to_vec()});
        assert_eq!(document.local(&node), m);
        assert_eq!(multiply(&IDENTITY, &m), m);
    }

    #[test]
    fn a_wrong_header_is_refused() {
        assert!(parse(b"glTF\x01\0\0\0\x0c\0\0\0").is_err());
        assert!(parse(b"nope").is_err());
    }
}
