//! One world block as glTF, and back: stream W's way out of the archive and
//! into Blender (`docs/PLAN_ENHANCED_WORLD_AND_VR.md`, *W2*).
//!
//! A **block** is one `POLY` resource by its geometry identifier, as the
//! census counts it ([`crate::world_census`]). It is written as one `.glb`
//! whose scene has one root node:
//!
//! ```text
//! <poly name>            root, scale 0.01: archive units to metres
//! ├── b00.<block name>   one node per format block, in the resource's order
//! ├── b01.<block name>   (every chain alternative and every wreck part)
//! ├── collision.box      the box a shot or a foot meets, when it has one
//! └── collision.triangles  the triangles it is tested on, for a sheet or a face set
//! ```
//!
//! # Axes and units
//!
//! **The archive's own placement axes**: the vertices are exactly what
//! [`mercs_assets::mesh::build`] produces in [`SCENE_BASIS`], the basis every
//! placement matrix of a world is composed in (`mercs_assets::scene`). That is
//! `x` right, `y` up and `z` the authored `z` negated — right-handed and
//! `y`-up, which is what glTF is, so nothing is mirrored and nothing turns.
//! The authored front (`+z` as the archive stores it) is glTF's `-z`, and
//! Blender's `+y` after its importer's `y`-up to `z`-up conversion.
//!
//! The mesh data stays in **archive units** (100 to the metre), so every
//! coordinate is the archive's own number, and the root node carries the
//! scale [`UNIT_SCALE`] so that a viewer, or Blender, sees metres. The reader
//! takes glTF world space as metres and divides by that same `f32` value,
//! which returns the archive's coordinates exactly. The geometry is the
//! resource's own, at build scale one: a placement multiplies it per axis by
//! its build scale (`mercs_assets::scene::scaled_vertex`), and the root's
//! extras list the scales the census saw.
//!
//! # Faces, corners and what keeps them exact
//!
//! glTF has triangles; the archive has faces, convex fans of up to seven
//! corners, and one recovered rule depends on the face (the per-polygon `v`
//! rebasing, `mercs_render::texture::normalise_face`). So each face is
//! written as its own fan, with **every corner its own vertex**, and three
//! custom attributes carry what glTF has no slot for:
//!
//! - `_VERTEX`: the corner's vertex index in the block, so the block's vertex
//!   array (and the loader's normal-corner choice, which compares vertices by
//!   index) comes back as it was;
//! - `_FACE`: the face's index in the block, so the face order (which decides
//!   depth ties between coplanar faces) comes back as it was;
//! - `_TEXEL`: the corner's archive texel pair, unnormalised.
//!
//! A vertex no face uses is kept in a `POINTS` primitive, because the
//! collision box is measured over every vertex, used or not
//! (`mercs_app::world::placed_volume`).
//!
//! `TEXCOORD_0` is for display only: each corner's texel pair through the
//! game's own normalisation for the face's image, unclipped. A face whose
//! image is keyed (mode word non-zero) rebases `v` on its own minimum, which
//! is why the corners cannot be shared.
//!
//! # Materials and images
//!
//! One material per **surface word**, named `sw<word, 4 hex digits>.<CEL
//! name>` (or `.flat` for a face that binds no image), the word being the
//! face's whole binding: its class, its channel and through the scene's
//! registry its image. The name is what the reader keys on, because Blender
//! keeps names. The image is the one the chosen scene's registry binds
//! (images follow the scene: `docs/world-assets/census.md`), embedded as PNG
//! with nearest sampling and repeat wrap, as the original samples. An image
//! whose alpha means nothing (mode word zero, `Texture::carries_alpha`) is
//! written opaque.
//!
//! # Collision
//!
//! The node kind is the collider (`mercs_app::world`): kinds 0 and 1 are
//! stopped by the box, 5 by the sheet's own triangles under its box, 2 and 7
//! by the face set's triangles, 4 by nothing. A block placed under several
//! kinds gets every collider they name. `collision.box` is the axis-aligned
//! box over every vertex of the blocks the world draws (the nearest
//! alternative and every part), as `placed_volume` measures it from a placed
//! instance, here at build scale one and unrotated. `collision.triangles` is
//! those blocks' triangles, as `mercs_app::world` pushes them, each with its
//! own three vertices (a two-sided face is authored as one triangle in both
//! windings, and Blender keeps one face per vertex set).

use std::collections::{BTreeMap, BTreeSet};

use image::ImageEncoder as _;
use mercs_assets::mesh::{
    self, MAX_FACE_INDICES, Mesh, MeshBlock, MeshFace, MeshTriangle, MeshVertex,
};
use mercs_assets::scene::SCENE_BASIS;
use mercs_formats::poly::SurfaceWord;
use mercs_render::texture::{SkyAnimation, Texture, normalise_face};
use serde_json::{Value, json};

use crate::gltf::{self, Builder, Document};

/// The root's `extras.format`.
pub const FORMAT: &str = "openmercs-world-block";
pub const VERSION: u64 = 1;
pub const GENERATOR: &str = "OpenMercs mercs-remake world-export";
/// Metres per archive unit, as the root node's scale.
pub const UNIT_SCALE: f32 = 0.01;
pub const BOX_NODE: &str = "collision.box";
pub const TRIANGLES_NODE: &str = "collision.triangles";
pub const VERTEX_ATTRIBUTE: &str = "_VERTEX";
pub const FACE_ATTRIBUTE: &str = "_FACE";
pub const TEXEL_ATTRIBUTE: &str = "_TEXEL";

/// What stops a shot on a placement, by its node kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Collider {
    Box,
    SheetTriangles,
    FaceTriangles,
}

impl Collider {
    /// The collider a node kind selects (`crate::world_census::collider_of`).
    #[must_use]
    pub fn of_kind(kind: i16) -> Option<Self> {
        match kind {
            0 | 1 => Some(Collider::Box),
            5 => Some(Collider::SheetTriangles),
            2 | 7 => Some(Collider::FaceTriangles),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Collider::Box => "box",
            Collider::SheetTriangles => "sheet-triangles",
            Collider::FaceTriangles => "face-triangles",
        }
    }
}

/// One image a block's faces bind, as the scene's registry decoded it.
#[derive(Debug, Clone)]
pub struct ExportImage {
    /// The `CEL` symbol, or `cel-<id>`.
    pub name: String,
    pub image_id: u16,
    /// Stream T's texture key (`crate::world_census::pixel_key`).
    pub pixel_key: String,
    pub texture: Texture,
}

/// What [`export`] writes.
pub struct Source<'a> {
    /// The `POLY` symbol: the root node's name.
    pub name: &'a str,
    pub geometry_id: i16,
    pub mesh: &'a Mesh,
    pub images: &'a [ExportImage],
    /// The image a surface word binds, by index into `images`.
    pub image_of: &'a dyn Fn(u16) -> Option<usize>,
    pub colliders: BTreeSet<Collider>,
    /// Merged into the root's extras: what the census knows.
    pub extras: Value,
}

/// A colour for a face that binds no image, from its surface word.
///
/// **Not the game's colour.** It labels the word, so that two words never
/// look alike in an export or a round-trip render; the client's world pass
/// colours flat faces by class (`mercs_app::world::albedo_for`).
#[must_use]
pub fn flat_colour(word: u16) -> [u8; 3] {
    let mixed = u32::from(word).wrapping_mul(2_654_435_761).rotate_left(7);
    let [a, b, c, _] = mixed.to_le_bytes();
    [a, b, c].map(|v| 70 + v % 150)
}

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The material name for a surface word.
#[must_use]
pub fn material_name(word: u16, image: Option<&str>) -> String {
    format!("sw{word:04x}.{}", image.unwrap_or("flat"))
}

/// The surface word a material name carries: `sw` and four hex digits, then
/// anything (Blender may append `.001`).
#[must_use]
pub fn word_of_material(name: &str) -> Option<u16> {
    let digits = name.strip_prefix("sw")?.get(..4)?;
    u16::from_str_radix(digits, 16).ok()
}

/// **The key a remade world package is filed under**: the hash of the
/// resource's decoded geometry (ADR 0049, section 2). It lives in
/// `mercs_assets::geometry_key`, which the client reaches too, since W4's
/// loader pairs a package with the archive's `POLY` by the same bytes; its
/// pinned test went with it.
pub use mercs_assets::geometry_key::geometry_key;

/// The block index a node name carries: `b`, digits, then `.`.
#[must_use]
pub fn block_index_of(name: &str) -> Option<usize> {
    let rest = name.strip_prefix('b')?;
    let (digits, _) = rest.split_once('.')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A texture's pixels as PNG, opaque where its alpha means nothing.
pub fn png(texture: &Texture) -> Result<Vec<u8>, String> {
    let keep_alpha = texture.carries_alpha();
    let flat: Vec<u8> = texture
        .texels
        .iter()
        .flat_map(|t| [t[0], t[1], t[2], if keep_alpha { t[3] } else { 255 }])
        .collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            &flat,
            u32::from(texture.width),
            u32::from(texture.height),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Which blocks the world draws: every part and the nearest alternative
/// (`Mesh::drawn_blocks(0.0)`), by index.
#[must_use]
pub fn drawn_indices(mesh: &Mesh) -> BTreeSet<usize> {
    let chosen = mesh.chain_entry_for(0.0);
    mesh.blocks
        .iter()
        .enumerate()
        .filter(|(index, block)| block.chain_threshold.is_none() || Some(*index) == chosen)
        .map(|(index, _)| index)
        .collect()
}

/// The box over every vertex of the drawn blocks.
#[must_use]
pub fn drawn_box(mesh: &Mesh) -> Option<([f32; 3], [f32; 3])> {
    let mut out: Option<([f32; 3], [f32; 3])> = None;
    for block in mesh.drawn_blocks(0.0) {
        for v in &block.vertices {
            let p = [v.x, v.y, v.z];
            let (low, high) = out.get_or_insert((p, p));
            for axis in 0..3 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
    }
    out
}

/// The drawn blocks' triangles, skipping any with a corner out of range, as
/// `mercs_app::world` collects a sheet's.
#[must_use]
pub fn drawn_triangles(mesh: &Mesh) -> Vec<[[f32; 3]; 3]> {
    let mut out = Vec::new();
    for block in mesh.drawn_blocks(0.0) {
        for triangle in &block.triangles {
            let corner = |i: u32| block.vertices.get(i as usize).map(|v| [v.x, v.y, v.z]);
            if let (Some(a), Some(b), Some(c)) = (
                corner(triangle.indices[0]),
                corner(triangle.indices[1]),
                corner(triangle.indices[2]),
            ) {
                out.push([a, b, c]);
            }
        }
    }
    out
}

/// Faces naming a vertex the block does not have. The world drops them at
/// drawing; the export drops them too and counts them.
#[must_use]
pub fn out_of_range(block: &MeshBlock) -> usize {
    let n = block.vertices.len();
    block
        .faces
        .iter()
        .filter(|f| f.live_indices().iter().any(|&i| i as usize >= n))
        .count()
}

struct Writer<'s, 'a> {
    source: &'s Source<'a>,
    builder: Builder,
    materials: BTreeMap<u16, usize>,
    textures: BTreeMap<usize, usize>,
}

impl Writer<'_, '_> {
    fn image(&self, word: u16) -> Option<&ExportImage> {
        (self.source.image_of)(word).and_then(|i| self.source.images.get(i))
    }

    fn material(&mut self, word: u16) -> Result<usize, String> {
        if let Some(&m) = self.materials.get(&word) {
            return Ok(m);
        }
        let surface = SurfaceWord::new(word);
        let index = (self.source.image_of)(word).filter(|&i| i < self.source.images.len());
        let mut extras = json!({
            "surface_word": word,
            "class": surface.class_nibble(),
            "biased_channel": surface.biased_channel(),
        });
        let mut material = json!({
            "name": material_name(word, index.map(|i| self.source.images[i].name.as_str())),
            "doubleSided": false,
        });
        match index {
            Some(i) => {
                let image = &self.source.images[i];
                let texture = match self.textures.get(&i) {
                    Some(&t) => t,
                    None => {
                        let t = self.builder.png_texture(&image.name, &png(&image.texture)?);
                        self.textures.insert(i, t);
                        t
                    }
                };
                material["pbrMetallicRoughness"] = json!({
                    "baseColorTexture": {"index": texture},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0,
                });
                let tex = &image.texture;
                let alphas = || tex.texels.iter().map(|t| t[3]);
                material["alphaMode"] = json!(if !tex.carries_alpha() {
                    "OPAQUE"
                } else if alphas().any(|a| a != 0 && a != 255) {
                    "BLEND"
                } else if alphas().any(|a| a == 0) {
                    "MASK"
                } else {
                    "OPAQUE"
                });
                extras["image_id"] = json!(image.image_id);
                extras["cel"] = json!(image.name);
                extras["pixel_key"] = json!(image.pixel_key);
                extras["mode_word"] = json!(tex.mode_word);
                extras["width"] = json!(tex.width);
                extras["height"] = json!(tex.height);
            }
            None => {
                let [r, g, b] = flat_colour(word);
                material["pbrMetallicRoughness"] = json!({
                    "baseColorFactor": [linear(r), linear(g), linear(b), 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0,
                });
            }
        }
        material["extras"] = extras;
        self.builder.materials.push(material);
        let m = self.builder.materials.len() - 1;
        self.materials.insert(word, m);
        Ok(m)
    }

    fn block(&mut self, index: usize, block: &MeshBlock, drawn: bool) -> Result<usize, String> {
        let n = block.vertices.len();
        let mut used = vec![false; n];
        let mut by_word: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
        let dropped = out_of_range(block);
        for (face_index, face) in block.faces.iter().enumerate() {
            if face.live_indices().iter().all(|&i| (i as usize) < n) {
                by_word
                    .entry(face.surface_word)
                    .or_default()
                    .push(face_index);
            }
        }
        let mut primitives = Vec::new();
        for (word, faces) in by_word {
            let material = self.material(word)?;
            let texture = self.image(word).map(|image| image.texture.clone());
            let (mut positions, mut texels, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
            let (mut vertex_ids, mut face_ids, mut indices) = (Vec::new(), Vec::new(), Vec::new());
            for face_index in faces {
                let face = &block.faces[face_index];
                let corners = face.live_indices();
                let base = (positions.len() / 3) as u32;
                let mut uv: Vec<[f32; 2]> = corners
                    .iter()
                    .map(|&i| {
                        let v = block.vertices[i as usize];
                        [f32::from(v.texel_u), f32::from(v.texel_v)]
                    })
                    .collect();
                if let Some(texture) = &texture {
                    normalise_face(texture, face.biased_channel, SkyAnimation::STILL, &mut uv);
                }
                for (corner, &i) in corners.iter().enumerate() {
                    let v = block.vertices[i as usize];
                    used[i as usize] = true;
                    positions.extend([v.x, v.y, v.z]);
                    texels.extend([f32::from(v.texel_u), f32::from(v.texel_v)]);
                    uvs.extend(uv[corner]);
                    vertex_ids.push(i as f32);
                    face_ids.push(face_index as f32);
                }
                for k in 1..corners.len() as u32 - 1 {
                    indices.extend([base, base + k, base + k + 1]);
                }
            }
            let mut attributes = json!({
                "POSITION": self.builder.floats(&positions, "VEC3", true),
                TEXEL_ATTRIBUTE: self.builder.floats(&texels, "VEC2", false),
                VERTEX_ATTRIBUTE: self.builder.floats(&vertex_ids, "SCALAR", false),
                FACE_ATTRIBUTE: self.builder.floats(&face_ids, "SCALAR", false),
            });
            if texture.is_some() {
                attributes["TEXCOORD_0"] = json!(self.builder.floats(&uvs, "VEC2", false));
            }
            primitives.push(json!({
                "attributes": attributes,
                "indices": self.builder.indices(&indices),
                "material": material,
                "mode": gltf::TRIANGLES,
            }));
        }
        let loose: Vec<usize> = (0..n).filter(|&i| !used[i]).collect();
        if !loose.is_empty() {
            let positions: Vec<f32> = loose
                .iter()
                .flat_map(|&i| {
                    let v = block.vertices[i];
                    [v.x, v.y, v.z]
                })
                .collect();
            let texels: Vec<f32> = loose
                .iter()
                .flat_map(|&i| {
                    let v = block.vertices[i];
                    [f32::from(v.texel_u), f32::from(v.texel_v)]
                })
                .collect();
            let ids: Vec<f32> = loose.iter().map(|&i| i as f32).collect();
            primitives.push(json!({
                "attributes": {
                    "POSITION": self.builder.floats(&positions, "VEC3", true),
                    TEXEL_ATTRIBUTE: self.builder.floats(&texels, "VEC2", false),
                    VERTEX_ATTRIBUTE: self.builder.floats(&ids, "SCALAR", false),
                },
                "mode": gltf::POINTS,
            }));
        }
        let name = format!("b{index:02}.{}", block.name);
        let mut node = json!({
            "name": name,
            "extras": {
                "block_index": index,
                "name": block.name,
                "vertex_count": n,
                "face_count": block.faces.len(),
                "chain_threshold": block.chain_threshold,
                "linkage": block.linkage,
                "drawn": drawn,
                "degenerate_faces": block.degenerate_faces,
                "truncated_faces": block.truncated_faces,
                "dropped_faces": dropped,
                "loose_vertices": loose.len(),
            },
        });
        if !primitives.is_empty() {
            self.builder
                .meshes
                .push(json!({"name": name, "primitives": primitives}));
            node["mesh"] = json!(self.builder.meshes.len() - 1);
        }
        self.builder.nodes.push(node);
        Ok(self.builder.nodes.len() - 1)
    }

    fn collision_box(&mut self, low: [f32; 3], high: [f32; 3]) -> usize {
        let corner = |i: usize| {
            [
                if i & 1 == 0 { low[0] } else { high[0] },
                if i & 2 == 0 { low[1] } else { high[1] },
                if i & 4 == 0 { low[2] } else { high[2] },
            ]
        };
        let positions: Vec<f32> = (0..8).flat_map(corner).collect();
        // Outward-wound, counter-clockwise seen from outside.
        let indices: [u32; 36] = [
            0, 2, 3, 0, 3, 1, // -z
            4, 5, 7, 4, 7, 6, // +z
            0, 1, 5, 0, 5, 4, // -y
            2, 6, 7, 2, 7, 3, // +y
            0, 4, 6, 0, 6, 2, // -x
            1, 3, 7, 1, 7, 5, // +x
        ];
        let mesh = json!({"name": BOX_NODE, "primitives": [{
            "attributes": {"POSITION": self.builder.floats(&positions, "VEC3", true)},
            "indices": self.builder.indices(&indices),
            "mode": gltf::TRIANGLES,
        }]});
        self.builder.meshes.push(mesh);
        let colliders: Vec<&str> = self.source.colliders.iter().map(|c| c.as_str()).collect();
        self.builder.nodes.push(json!({
            "name": BOX_NODE,
            "mesh": self.builder.meshes.len() - 1,
            "extras": {
                "collider": "box",
                "min": low,
                "max": high,
                "role": if self.source.colliders.contains(&Collider::Box) {
                    "the volume a shot stops on (kinds 0 and 1)"
                } else {
                    "the broad phase before the triangles"
                },
                "colliders": colliders,
            },
        }));
        self.builder.nodes.len() - 1
    }

    /// **Every triangle with its own three vertices**, as the block's faces
    /// are written. The archive makes some faces two-sided by authoring the
    /// same three vertices in both windings (`tl1wreka`, `tl1solaa`), and
    /// Blender's importer keeps one face per vertex set: with shared vertices
    /// one of the pair was lost on the way through Blender.
    fn collision_triangles(&mut self, mesh: &Mesh) -> Option<usize> {
        let positions: Vec<f32> = drawn_triangles(mesh)
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        let indices: Vec<u32> = (0..(positions.len() / 3) as u32).collect();
        if indices.is_empty() {
            return None;
        }
        let sheet = self.source.colliders.contains(&Collider::SheetTriangles);
        let mesh = json!({"name": TRIANGLES_NODE, "primitives": [{
            "attributes": {"POSITION": self.builder.floats(&positions, "VEC3", true)},
            "indices": self.builder.indices(&indices),
            "mode": gltf::TRIANGLES,
        }]});
        self.builder.meshes.push(mesh);
        self.builder.nodes.push(json!({
            "name": TRIANGLES_NODE,
            "mesh": self.builder.meshes.len() - 1,
            "extras": {
                "collider": if sheet { "sheet-triangles" } else { "face-triangles" },
                "supports": sheet,
                "triangles": indices.len() / 3,
            },
        }));
        Some(self.builder.nodes.len() - 1)
    }
}

/// Write one block as a `.glb`. See the module note for its layout.
pub fn export(source: &Source) -> Result<Vec<u8>, String> {
    let mut writer = Writer {
        source,
        builder: Builder::new(),
        materials: BTreeMap::new(),
        textures: BTreeMap::new(),
    };
    let drawn = drawn_indices(source.mesh);
    let mut children = Vec::new();
    for (index, block) in source.mesh.blocks.iter().enumerate() {
        children.push(writer.block(index, block, drawn.contains(&index))?);
    }
    let extent = drawn_box(source.mesh);
    if !source.colliders.is_empty()
        && let Some((low, high)) = extent
    {
        children.push(writer.collision_box(low, high));
    }
    if (source.colliders.contains(&Collider::SheetTriangles)
        || source.colliders.contains(&Collider::FaceTriangles))
        && let Some(node) = writer.collision_triangles(source.mesh)
    {
        children.push(node);
    }
    let mut extras = json!({
        "format": FORMAT,
        "version": VERSION,
        "poly": source.name,
        "geometry_id": source.geometry_id,
        "geometry_key": geometry_key(source.mesh),
        "units_per_metre": 100,
        "basis": "the archive's placement basis (SCENE_BASIS): x right, y up, z the authored z negated; \
                  right-handed, y up, as glTF. Mesh data in archive units; this node's scale makes metres",
        "blocks": source.mesh.blocks.len(),
        "drawn_blocks": drawn,
        "drawn_extent": extent.map(|(low, high)| json!({"min": low, "max": high})),
        "colliders": source.colliders.iter().map(|c| c.as_str()).collect::<Vec<_>>(),
    });
    if let (Some(map), Value::Object(more)) = (extras.as_object_mut(), &source.extras) {
        for (key, value) in more {
            map.insert(key.clone(), value.clone());
        }
    }
    writer.builder.nodes.push(json!({
        "name": source.name,
        "scale": [UNIT_SCALE, UNIT_SCALE, UNIT_SCALE],
        "children": children,
        "extras": extras,
    }));
    let root = writer.builder.nodes.len() - 1;
    Ok(writer.builder.glb(&[root], GENERATOR))
}

/// A block read back from a `.glb` this module wrote.
#[derive(Debug, Clone)]
pub struct Imported {
    pub name: String,
    pub geometry_id: i16,
    pub mesh: Mesh,
    /// The images the glb carries, decoded.
    pub images: Vec<Texture>,
    /// The image each surface word binds, by index into `images`.
    pub image_of_word: BTreeMap<u16, usize>,
    pub dropped_faces: usize,
    pub collision_box: Option<([f32; 3], [f32; 3])>,
    pub collision_triangles: Vec<[[f32; 3]; 3]>,
    pub extras: Value,
}

/// Archive units from a glTF world-space point, which is metres.
fn to_archive(world: &gltf::Matrix, p: [f64; 3]) -> [f32; 3] {
    let unit = f64::from(UNIT_SCALE);
    gltf::transform(world, p).map(|c| (c / unit) as f32)
}

/// The root node: the first scene root whose extras name [`FORMAT`].
fn root_of(document: &Document, walked: &[(usize, Option<usize>, gltf::Matrix)]) -> Option<usize> {
    walked
        .iter()
        .find(|(index, parent, _)| {
            parent.is_none() && document.node(*index)["extras"]["format"].as_str() == Some(FORMAT)
        })
        .map(|(index, _, _)| *index)
}

/// A primitive's attribute, if present.
fn attribute(
    document: &Document,
    primitive: &Value,
    name: &str,
) -> Result<Option<Vec<f64>>, String> {
    match primitive["attributes"][name].as_u64() {
        Some(accessor) => Ok(Some(document.accessor(accessor as usize)?.0)),
        None => Ok(None),
    }
}

/// Read a block back. Every face, vertex and binding comes back as it was
/// written; see the module note for what carries each.
pub fn import(bytes: &[u8]) -> Result<Imported, String> {
    let document = gltf::parse(bytes)?;
    let walked = document.walk()?;
    let root = root_of(&document, &walked).ok_or("no root node names the world-block format")?;
    let root_node = document.node(root);
    let mut blocks: BTreeMap<usize, MeshBlock> = BTreeMap::new();
    let mut images = Vec::new();
    let mut by_image: BTreeMap<usize, usize> = BTreeMap::new();
    let mut image_of_word = BTreeMap::new();
    let mut dropped_faces = 0;
    let mut collision_box = None;
    let mut collision_triangles = Vec::new();

    for (index, parent, world) in &walked {
        if *parent != Some(root) {
            continue;
        }
        let node = document.node(*index);
        let name = node["name"].as_str().unwrap_or("");
        if name.starts_with(BOX_NODE) || name.starts_with(TRIANGLES_NODE) {
            let mut points = Vec::new();
            let mut triangles = Vec::new();
            if let Some(mesh) = node["mesh"].as_u64() {
                for primitive in document.mesh(mesh as usize)["primitives"]
                    .as_array()
                    .map_or(&[][..], Vec::as_slice)
                {
                    let positions = attribute(&document, primitive, "POSITION")?
                        .ok_or("a collision primitive has no POSITION")?;
                    let at: Vec<[f32; 3]> = positions
                        .chunks_exact(3)
                        .map(|p| to_archive(world, [p[0], p[1], p[2]]))
                        .collect();
                    for t in document.triangles(primitive)? {
                        triangles.push(t.map(|i| at[i]));
                    }
                    points.extend(at);
                }
            }
            if name.starts_with(BOX_NODE) {
                let mut extent: Option<([f32; 3], [f32; 3])> = None;
                for p in points {
                    let (low, high) = extent.get_or_insert((p, p));
                    for axis in 0..3 {
                        low[axis] = low[axis].min(p[axis]);
                        high[axis] = high[axis].max(p[axis]);
                    }
                }
                collision_box = extent;
            } else {
                collision_triangles = triangles;
            }
            continue;
        }
        let Some(block_index) = block_index_of(name) else {
            continue;
        };
        let extras = &node["extras"];
        let count = extras["vertex_count"]
            .as_u64()
            .ok_or_else(|| format!("{name}: no vertex_count"))? as usize;
        let mut vertices: Vec<Option<MeshVertex>> = vec![None; count];
        let mut faces: BTreeMap<usize, (u16, Vec<u32>)> = BTreeMap::new();
        if let Some(mesh) = node["mesh"].as_u64() {
            for primitive in document.mesh(mesh as usize)["primitives"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
            {
                let need = |attribute_name: &str| -> Result<Vec<f64>, String> {
                    attribute(&document, primitive, attribute_name)?
                        .ok_or_else(|| format!("{name}: a primitive has no {attribute_name}"))
                };
                let positions = need("POSITION")?;
                let texels = need(TEXEL_ATTRIBUTE)?;
                let ids = need(VERTEX_ATTRIBUTE)?;
                for (corner, id) in ids.iter().enumerate() {
                    let [x, y, z] = to_archive(
                        world,
                        [
                            positions[corner * 3],
                            positions[corner * 3 + 1],
                            positions[corner * 3 + 2],
                        ],
                    );
                    let vertex = MeshVertex {
                        x,
                        y,
                        z,
                        texel_u: texels[corner * 2] as i16,
                        texel_v: texels[corner * 2 + 1] as i16,
                    };
                    let slot = vertices
                        .get_mut(*id as usize)
                        .ok_or_else(|| format!("{name}: vertex {id} is past vertex_count"))?;
                    match slot {
                        Some(existing) if *existing != vertex => {
                            return Err(format!(
                                "{name}: vertex {id} is written twice, differently"
                            ));
                        }
                        _ => *slot = Some(vertex),
                    }
                }
                if primitive["mode"]
                    .as_u64()
                    .unwrap_or(u64::from(gltf::TRIANGLES))
                    != u64::from(gltf::TRIANGLES)
                {
                    continue;
                }
                let face_ids = need(FACE_ATTRIBUTE)?;
                let material = primitive["material"]
                    .as_u64()
                    .ok_or_else(|| format!("{name}: a triangle primitive has no material"))?
                    as usize;
                let material = document.material(material);
                let word = word_of_material(material["name"].as_str().unwrap_or(""))
                    .ok_or_else(|| format!("{name}: a material names no surface word"))?;
                if let Some(texture) =
                    material["pbrMetallicRoughness"]["baseColorTexture"]["index"].as_u64()
                {
                    let image = document
                        .texture_image(texture as usize)
                        .ok_or_else(|| format!("{name}: texture {texture} has no image"))?;
                    let slot = match by_image.get(&image) {
                        Some(&slot) => slot,
                        None => {
                            let decoded = image::load_from_memory_with_format(
                                document.image_bytes(image)?,
                                image::ImageFormat::Png,
                            )
                            .map_err(|e| format!("image {image}: {e}"))?
                            .to_rgba8();
                            let mode_word =
                                material["extras"]["mode_word"].as_u64().ok_or_else(|| {
                                    format!("{name}: a textured material has no mode_word")
                                })? as u16;
                            images.push(Texture {
                                width: decoded.width() as u16,
                                height: decoded.height() as u16,
                                mode_word,
                                texels: decoded.pixels().map(|p| p.0).collect(),
                            });
                            by_image.insert(image, images.len() - 1);
                            images.len() - 1
                        }
                    };
                    image_of_word.insert(word, slot);
                }
                // The fans: every corner is its own vertex, so a face is the
                // run of triangles sharing its first corner.
                let mut current: Option<(usize, Vec<usize>)> = None;
                let mut runs: Vec<Vec<usize>> = Vec::new();
                for [a, b, c] in document.triangles(primitive)? {
                    match &mut current {
                        Some((anchor, corners)) if *anchor == a && corners.last() == Some(&b) => {
                            corners.push(c);
                        }
                        _ => {
                            if let Some((_, corners)) = current.take() {
                                runs.push(corners);
                            }
                            current = Some((a, vec![a, b, c]));
                        }
                    }
                }
                if let Some((_, corners)) = current {
                    runs.push(corners);
                }
                for corners in runs {
                    let face = face_ids[corners[0]] as usize;
                    if corners.iter().any(|&c| face_ids[c] as usize != face) {
                        return Err(format!("{name}: a fan spans two faces"));
                    }
                    let indices = corners.iter().map(|&c| ids[c] as u32).collect();
                    if faces.insert(face, (word, indices)).is_some() {
                        return Err(format!("{name}: face {face} is written twice"));
                    }
                }
            }
        }
        let vertices: Vec<MeshVertex> = vertices
            .into_iter()
            .enumerate()
            .map(|(i, v)| v.ok_or_else(|| format!("{name}: vertex {i} is missing")))
            .collect::<Result<_, _>>()?;
        let mut mesh_faces = Vec::new();
        let mut triangles = Vec::new();
        for (word, corners) in faces.into_values() {
            if corners.len() < 3 || corners.len() > MAX_FACE_INDICES {
                return Err(format!("{name}: a face has {} corners", corners.len()));
            }
            let surface = SurfaceWord::new(word);
            let mut indices = [0u32; MAX_FACE_INDICES];
            indices[..corners.len()].copy_from_slice(&corners);
            let located: Vec<(u32, [f32; 3])> = corners
                .iter()
                .map(|&i| {
                    let v = vertices[i as usize];
                    (i, [v.x, v.y, v.z])
                })
                .collect();
            mesh_faces.push(MeshFace {
                indices,
                corners: corners.len(),
                surface_word: word,
                class: surface.class(),
                biased_channel: surface.biased_channel(),
                normal_corners: mesh::normal_corners(&located),
            });
            for k in 1..corners.len() - 1 {
                triangles.push(MeshTriangle {
                    indices: [corners[0], corners[k], corners[k + 1]],
                    surface_word: word,
                    class: surface.class(),
                    biased_channel: surface.biased_channel(),
                });
            }
        }
        dropped_faces += extras["dropped_faces"].as_u64().unwrap_or(0) as usize;
        let linkage = extras["linkage"].as_array().map(|l| {
            let c = |i: usize| l.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            [c(0), c(1), c(2)]
        });
        let block = MeshBlock {
            name: extras["name"].as_str().unwrap_or("").to_owned(),
            vertices,
            triangles,
            faces: mesh_faces,
            degenerate_faces: extras["degenerate_faces"].as_u64().unwrap_or(0) as usize,
            truncated_faces: extras["truncated_faces"].as_u64().unwrap_or(0) as usize,
            chain_threshold: extras["chain_threshold"].as_f64().map(|t| t as f32),
            linkage,
        };
        if blocks.insert(block_index, block).is_some() {
            return Err(format!("block {block_index} is written twice"));
        }
    }
    if blocks.keys().copied().ne(0..blocks.len()) {
        return Err("the block indices are not 0..n".to_owned());
    }
    let extras = root_node["extras"].clone();
    Ok(Imported {
        name: root_node["name"].as_str().unwrap_or("").to_owned(),
        geometry_id: extras["geometry_id"].as_i64().unwrap_or(0) as i16,
        mesh: Mesh {
            blocks: blocks.into_values().collect(),
            basis: SCENE_BASIS,
        },
        images,
        image_of_word,
        dropped_faces,
        collision_box,
        collision_triangles,
        extras,
    })
}

/// The original's mesh as the export keeps it: faces naming a vertex the
/// block lacks removed, with their triangles.
#[must_use]
pub fn kept(mesh: &Mesh) -> Mesh {
    let mut out = mesh.clone();
    for block in &mut out.blocks {
        if out_of_range(block) == 0 {
            continue;
        }
        let n = block.vertices.len();
        block
            .faces
            .retain(|f| f.live_indices().iter().all(|&i| (i as usize) < n));
        block.triangles = block
            .faces
            .iter()
            .flat_map(|f| {
                let c = f.live_indices();
                (1..c.len() - 1).map(move |k| MeshTriangle {
                    indices: [c[0], c[k], c[k + 1]],
                    surface_word: f.surface_word,
                    class: f.class,
                    biased_channel: f.biased_channel,
                })
            })
            .collect();
    }
    out
}

/// Where two meshes first differ, or `None` when they are equal.
#[must_use]
pub fn mesh_difference(original: &Mesh, imported: &Mesh) -> Option<String> {
    if original.blocks.len() != imported.blocks.len() {
        return Some(format!(
            "{} blocks against {}",
            original.blocks.len(),
            imported.blocks.len()
        ));
    }
    for (index, (a, b)) in original.blocks.iter().zip(&imported.blocks).enumerate() {
        if a == b {
            continue;
        }
        let what = if a.name != b.name {
            "name".to_owned()
        } else if a.vertices != b.vertices {
            let at = a.vertices.iter().zip(&b.vertices).position(|(x, y)| x != y);
            format!("vertices (first at {at:?})")
        } else if a.faces != b.faces {
            let at = a.faces.iter().zip(&b.faces).position(|(x, y)| x != y);
            format!("faces (first at {at:?})")
        } else if a.triangles != b.triangles {
            "triangles".to_owned()
        } else {
            "the block's counts, chain key or linkage".to_owned()
        };
        return Some(format!("block {index} differs in {what}"));
    }
    (original.basis != imported.basis).then(|| "the basis".to_owned())
}

/// Where two textures differ in what the device draws: size, mode word,
/// colour, and alpha where it means anything.
#[must_use]
pub fn texture_difference(a: &Texture, b: &Texture) -> Option<String> {
    if (a.width, a.height, a.mode_word) != (b.width, b.height, b.mode_word) {
        return Some("size or mode word".to_owned());
    }
    let alpha = a.carries_alpha();
    let differing = a
        .texels
        .iter()
        .zip(&b.texels)
        .filter(|(x, y)| x[..3] != y[..3] || (alpha && x[3] != y[3]))
        .count();
    (differing > 0 || a.texels.len() != b.texels.len()).then(|| format!("{differing} texels"))
}

/// One triangle's corners, in archive units.
pub type Triangle = [[f32; 3]; 3];

/// Per node name, each triangle with its material's name.
pub type NodeTriangles = BTreeMap<String, Vec<(String, Triangle)>>;

/// One triangle as a comparable key: its corners' bit patterns, rotated so
/// the smallest corner leads and the winding is kept.
fn triangle_key(t: [[f32; 3]; 3]) -> [[u32; 3]; 3] {
    let bits = t.map(|p| p.map(f32::to_bits));
    let first = (0..3).min_by_key(|&i| bits[i]).unwrap_or(0);
    [bits[first], bits[(first + 1) % 3], bits[(first + 2) % 3]]
}

/// What a glTF's triangles are, per node, for comparing two files whatever
/// wrote them: each triangle in archive units under the root's frame, keyed
/// by its node's name and its material's name, with `.NNN` suffixes Blender
/// appends stripped.
pub fn node_triangles(bytes: &[u8]) -> Result<NodeTriangles, String> {
    let document = gltf::parse(bytes)?;
    let walked = document.walk()?;
    let mut out = NodeTriangles::new();
    for (index, _, world) in &walked {
        let node = document.node(*index);
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let name = strip_suffix(node["name"].as_str().unwrap_or(""));
        let entry = out.entry(name).or_default();
        for primitive in document.mesh(mesh as usize)["primitives"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
        {
            let material = primitive["material"]
                .as_u64()
                .map(|m| strip_suffix(document.material(m as usize)["name"].as_str().unwrap_or("")))
                .unwrap_or_default();
            let Some(positions) = attribute(&document, primitive, "POSITION")? else {
                continue;
            };
            let at: Vec<[f32; 3]> = positions
                .chunks_exact(3)
                .map(|p| to_archive(world, [p[0], p[1], p[2]]))
                .collect();
            for t in document.triangles(primitive)? {
                entry.push((material.clone(), t.map(|i| at[i])));
            }
        }
    }
    Ok(out)
}

/// A name without the `.NNN` Blender appends to a duplicate.
#[must_use]
pub fn strip_suffix(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((head, tail)) if tail.len() == 3 && tail.bytes().all(|b| b.is_ascii_digit()) => {
            head.to_owned()
        }
        _ => name.to_owned(),
    }
}

/// How two files' triangles compare, per node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    pub nodes: usize,
    pub triangles: usize,
    /// Triangles present in one and not the other, by exact position.
    pub missing: usize,
    pub extra: usize,
    /// Of those, how many have zero area (an importer may drop them).
    pub missing_degenerate: usize,
    /// Triangles whose positions match but whose material does not.
    pub material_changed: usize,
    pub missing_nodes: Vec<String>,
    pub extra_nodes: Vec<String>,
}

impl Comparison {
    #[must_use]
    pub fn identical(&self) -> bool {
        self.missing == 0
            && self.extra == 0
            && self.material_changed == 0
            && self.missing_nodes.is_empty()
            && self.extra_nodes.is_empty()
    }
}

fn zero_area(t: &[[f32; 3]; 3]) -> bool {
    let d = |i: usize, j: usize| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(t[i][k]) - f64::from(t[j][k]))
    };
    let (u, v) = (d(1, 0), d(2, 0));
    let c = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    c.iter().all(|x| *x == 0.0)
}

/// Compare two files' geometry **per face**, not by vertex count: every
/// triangle of every node, by position and winding, and its material.
pub fn compare(a: &[u8], b: &[u8]) -> Result<Comparison, String> {
    let (a, b) = (node_triangles(a)?, node_triangles(b)?);
    let mut out = Comparison::default();
    for name in a.keys() {
        if !b.contains_key(name) {
            out.missing_nodes.push(name.clone());
        }
    }
    for (name, triangles) in &b {
        if !a.contains_key(name) {
            out.extra_nodes.push(name.clone());
            out.extra += triangles.len();
        }
    }
    for (name, left) in &a {
        out.nodes += 1;
        out.triangles += left.len();
        let right = b.get(name).map_or(&[][..], Vec::as_slice);
        let mut pool: BTreeMap<[[u32; 3]; 3], Vec<&str>> = BTreeMap::new();
        for (material, t) in right {
            pool.entry(triangle_key(*t)).or_default().push(material);
        }
        for (material, t) in left {
            match pool.get_mut(&triangle_key(*t)) {
                Some(materials) if !materials.is_empty() => {
                    if let Some(at) = materials.iter().position(|m| *m == material) {
                        materials.swap_remove(at);
                    } else {
                        materials.pop();
                        out.material_changed += 1;
                    }
                }
                _ => {
                    out.missing += 1;
                    out.missing_degenerate += usize::from(zero_area(t));
                }
            }
        }
        out.extra += pool.values().map(Vec::len).sum::<usize>();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::poly::SurfaceClass;

    fn vertex(x: f32, y: f32, z: f32, u: i16, v: i16) -> MeshVertex {
        MeshVertex {
            x,
            y,
            z,
            texel_u: u,
            texel_v: v,
        }
    }

    fn face(indices: &[u32], word: u16, vertices: &[MeshVertex]) -> MeshFace {
        let mut slots = [0u32; MAX_FACE_INDICES];
        slots[..indices.len()].copy_from_slice(indices);
        let located: Vec<(u32, [f32; 3])> = indices
            .iter()
            .map(|&i| {
                let v = vertices
                    .get(i as usize)
                    .copied()
                    .unwrap_or(vertex(0.0, 0.0, 0.0, 0, 0));
                (i, [v.x, v.y, v.z])
            })
            .collect();
        let surface = SurfaceWord::new(word);
        MeshFace {
            indices: slots,
            corners: indices.len(),
            surface_word: word,
            class: surface.class(),
            biased_channel: surface.biased_channel(),
            normal_corners: mesh::normal_corners(&located),
        }
    }

    fn block(
        name: &str,
        vertices: Vec<MeshVertex>,
        faces: &[(&[u32], u16)],
        chain_threshold: Option<f32>,
        linkage: Option<[f32; 3]>,
    ) -> MeshBlock {
        let faces: Vec<MeshFace> = faces.iter().map(|(i, w)| face(i, *w, &vertices)).collect();
        let triangles = faces
            .iter()
            .flat_map(|f| {
                let c = f.live_indices().to_vec();
                (1..c.len() - 1)
                    .map(|k| MeshTriangle {
                        indices: [c[0], c[k], c[k + 1]],
                        surface_word: f.surface_word,
                        class: f.class,
                        biased_channel: f.biased_channel,
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        MeshBlock {
            name: name.to_owned(),
            vertices,
            triangles,
            faces,
            degenerate_faces: 1,
            truncated_faces: 0,
            chain_threshold,
            linkage,
        }
    }

    /// Textured class-5 words on two images, and a class-0 word that binds
    /// none.
    const PLAIN: u16 = 0x5010;
    const KEYED: u16 = 0x5011;
    const FLAT: u16 = 0x0003;

    fn texture(mode_word: u16, size: u16) -> Texture {
        let texels = (0..u32::from(size) * u32::from(size))
            .map(|i| {
                [
                    (i * 7) as u8,
                    (i * 13) as u8,
                    (i * 29) as u8,
                    if i % 3 == 0 { 0 } else { 0xF0 },
                ]
            })
            .collect();
        Texture {
            width: size,
            height: size,
            mode_word,
            texels,
        }
    }

    fn images() -> Vec<ExportImage> {
        vec![
            ExportImage {
                name: "plain".to_owned(),
                image_id: 11,
                pixel_key: "k1".to_owned(),
                texture: texture(0, 8),
            },
            ExportImage {
                name: "keyed".to_owned(),
                image_id: 12,
                pixel_key: "k2".to_owned(),
                texture: texture(1, 4),
            },
        ]
    }

    fn image_of(word: u16) -> Option<usize> {
        match word {
            PLAIN => Some(0),
            KEYED => Some(1),
            _ => None,
        }
    }

    /// A resource with what the archive holds: a near alternative with a
    /// quad, a triangle, a pentagon, a face naming one vertex twice, a
    /// vertex no face uses and three words; a far alternative; a wreck part
    /// with its linkage; and an empty block.
    fn synthetic() -> Mesh {
        let near = vec![
            vertex(-100.0, 0.0, -100.0, 0, 0),
            vertex(100.0, 0.0, -100.0, 64, 0),
            vertex(100.0, 0.0, 100.0, 64, 64),
            vertex(-100.0, 0.0, 100.0, 0, 64),
            vertex(0.0, 250.5, 0.0, 32, -300),
            vertex(-40.0, 120.0, 60.0, 18_900, 7),
            vertex(40.0, 120.0, 60.0, -5, 9),
            vertex(9_999.0, -3.0, 0.25, 1, 1),
        ];
        let far = vec![
            vertex(0.0, 0.0, 0.0, 0, 0),
            vertex(10.0, 0.0, 0.0, 0, 0),
            vertex(0.0, 10.0, 0.0, 0, 0),
        ];
        let part = vec![
            vertex(500.0, 10.0, 20.0, 3, 4),
            vertex(510.0, 10.0, 20.0, 5, 6),
            vertex(500.0, 20.0, 20.0, 7, 8),
            vertex(510.0, 20.0, 25.0, 9, 10),
        ];
        Mesh {
            blocks: vec![
                block(
                    "s_near",
                    near,
                    &[
                        (&[0, 1, 2, 3], PLAIN),
                        (&[0, 4, 1], KEYED),
                        (&[1, 4, 2], FLAT),
                        (&[2, 4, 5, 6, 3], PLAIN),
                        (&[3, 4, 4, 0], KEYED),
                    ],
                    Some(1.0),
                    None,
                ),
                block("s_far", far, &[(&[0, 1, 2], FLAT)], Some(13_000.0), None),
                block(
                    "part1",
                    part,
                    &[(&[0, 1, 3, 2], KEYED)],
                    None,
                    Some([505.0, 15.0, 20.0]),
                ),
                block("hollow", Vec::new(), &[], None, None),
            ],
            basis: SCENE_BASIS,
        }
    }

    fn source<'a>(mesh: &'a Mesh, images: &'a [ExportImage], colliders: &[Collider]) -> Source<'a> {
        Source {
            name: "synthetic",
            geometry_id: 42,
            mesh,
            images,
            image_of: &image_of,
            colliders: colliders.iter().copied().collect(),
            extras: json!({"scene": "test"}),
        }
    }

    #[test]
    fn a_block_comes_back_exactly() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[Collider::Box])).expect("exports");
        let imported = import(&bytes).expect("imports");
        assert_eq!(mesh_difference(&mesh, &imported.mesh), None);
        assert_eq!(imported.mesh, mesh);
        assert_eq!(imported.name, "synthetic");
        assert_eq!(imported.geometry_id, 42);
        assert_eq!(imported.extras["scene"], "test");
        assert_eq!(imported.dropped_faces, 0);
        // Each word binds the image it was written with.
        for (word, index) in [(PLAIN, 0), (KEYED, 1)] {
            let slot = imported.image_of_word[&word];
            assert_eq!(
                texture_difference(&images[index].texture, &imported.images[slot]),
                None
            );
        }
        assert!(!imported.image_of_word.contains_key(&FLAT));
    }

    /// **The export carries the geometry key and it survives the round
    /// trip.** The key itself, its pinned value and what it sees are
    /// `mercs_assets::geometry_key`'s test, on the same synthetic resource.
    #[test]
    fn the_export_carries_the_geometry_key_through_the_round_trip() {
        let mesh = synthetic();
        let key = geometry_key(&mesh);
        assert_eq!(
            key,
            "dbe72f54ba77693bf094d15111a8c20fd41356c6edaa468e5c46d6ec1e7971ba"
        );
        let images = images();
        let bytes = export(&source(&mesh, &images, &[Collider::Box])).unwrap();
        let imported = import(&bytes).unwrap();
        assert_eq!(imported.extras["geometry_key"], key.as_str());
        assert_eq!(geometry_key(&imported.mesh), key);
    }

    #[test]
    fn the_box_spans_every_drawn_vertex_and_the_far_alternative_is_left_out() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[Collider::Box])).unwrap();
        let imported = import(&bytes).unwrap();
        // The unused vertex at x 9,999 counts; the part counts; the far
        // alternative does not.
        assert_eq!(
            imported.collision_box,
            Some(([-100.0, -3.0, -100.0], [9_999.0, 250.5, 100.0]))
        );
        assert_eq!(imported.collision_box, drawn_box(&mesh));
        assert!(
            imported.collision_triangles.is_empty(),
            "a box kind writes no triangles"
        );
    }

    #[test]
    fn a_sheet_carries_its_own_triangles() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[Collider::SheetTriangles])).unwrap();
        let imported = import(&bytes).unwrap();
        assert_eq!(imported.collision_triangles, drawn_triangles(&mesh));
        // The quad, the triangle, the triangle, the pentagon, the face naming a
        // vertex twice, and the part's quad.
        assert_eq!(imported.collision_triangles.len(), 2 + 1 + 1 + 3 + 2 + 2);
        assert!(
            imported.collision_box.is_some(),
            "the box is the broad phase"
        );
        // No two collision triangles share a vertex, so an importer that keeps
        // one face per vertex set keeps both sides of a two-sided pair.
        let document = gltf::parse(&bytes).unwrap();
        let node = document
            .walk()
            .unwrap()
            .into_iter()
            .map(|(i, _, _)| document.node(i).clone())
            .find(|n| n["name"] == TRIANGLES_NODE)
            .unwrap();
        let primitive = &document.mesh(node["mesh"].as_u64().unwrap() as usize)["primitives"][0];
        let corners: Vec<usize> = document.triangles(primitive).unwrap().concat();
        let distinct: BTreeSet<usize> = corners.iter().copied().collect();
        assert_eq!(distinct.len(), corners.len());
        let none = export(&source(&mesh, &images, &[])).unwrap();
        let bare = import(&none).unwrap();
        assert_eq!(
            (bare.collision_box, bare.collision_triangles.len()),
            (None, 0)
        );
    }

    #[test]
    fn a_face_past_the_vertices_is_dropped_and_counted() {
        let mut mesh = synthetic();
        let n = mesh.blocks[0].vertices.len() as u32;
        let vertices = mesh.blocks[0].vertices.clone();
        mesh.blocks[0]
            .faces
            .push(face(&[0, 1, n + 3], PLAIN, &vertices));
        let images = images();
        let imported = import(&export(&source(&mesh, &images, &[])).unwrap()).unwrap();
        assert_eq!(imported.dropped_faces, 1);
        assert_ne!(imported.mesh, mesh);
        assert_eq!(mesh_difference(&kept(&mesh), &imported.mesh), None);
        assert_eq!(kept(&synthetic()), synthetic());
    }

    #[test]
    fn the_root_scales_archive_units_to_metres_and_nothing_turns() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[])).unwrap();
        let document = gltf::parse(&bytes).unwrap();
        let walked = document.walk().unwrap();
        let (_, _, world) = walked
            .iter()
            .find(|(i, _, _)| document.node(*i)["name"] == "b00.s_near")
            .copied()
            .unwrap();
        // 100 archive units along each axis is a metre along the same axis.
        assert_eq!(
            gltf::transform(&world, [100.0, 0.0, 0.0])[0],
            f64::from(UNIT_SCALE) * 100.0
        );
        assert_eq!(
            gltf::transform(&world, [0.0, 0.0, -100.0])[2],
            -f64::from(UNIT_SCALE) * 100.0
        );
        assert_eq!(
            gltf::transform(&world, [0.0, 100.0, 0.0])[1],
            f64::from(UNIT_SCALE) * 100.0
        );
    }

    #[test]
    fn display_uvs_follow_the_games_normalisation() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[])).unwrap();
        let document = gltf::parse(&bytes).unwrap();
        // The first block's first primitive is the lowest word: the flat one,
        // which has no UVs. The plain word's primitive comes next.
        let primitives = &document.json["meshes"][0]["primitives"];
        assert!(primitives[0]["attributes"]["TEXCOORD_0"].is_null());
        let uv = document
            .accessor(primitives[1]["attributes"]["TEXCOORD_0"].as_u64().unwrap() as usize)
            .unwrap()
            .0;
        // Mode zero divides by the size less one: texel 64 on an 8-texel image.
        assert_eq!(uv[2] as f32, 64.0f32 / 7.0);
        // The keyed word rebases v on the face's own minimum: the face [0, 4, 1]
        // has texel v 0, -300 and 0, so its corners read 300/4, 0 and 300/4.
        let keyed = document
            .accessor(primitives[2]["attributes"]["TEXCOORD_0"].as_u64().unwrap() as usize)
            .unwrap()
            .0;
        assert_eq!([keyed[1], keyed[3], keyed[5]], [75.0, 0.0, 75.0]);
    }

    #[test]
    fn materials_are_named_by_word_and_survive_a_suffix() {
        assert_eq!(material_name(0x5010, Some("road")), "sw5010.road");
        assert_eq!(word_of_material("sw5010.road.001"), Some(0x5010));
        assert_eq!(word_of_material("sw00a3.flat"), Some(0x00a3));
        assert_eq!(word_of_material("Material"), None);
        assert_eq!(block_index_of("b07.tl1sigcf"), Some(7));
        assert_eq!(block_index_of("b07"), None);
        assert_eq!(block_index_of("box.x"), None);
        assert_eq!(strip_suffix("b00.tl1sigcf.001"), "b00.tl1sigcf");
        assert_eq!(strip_suffix("b00.tl1sigcf"), "b00.tl1sigcf");
        assert_ne!(flat_colour(0x0003), flat_colour(0x0004));
        assert_eq!(SurfaceWord::new(FLAT).class(), SurfaceClass::Class0);
    }

    #[test]
    fn an_opaque_image_is_written_opaque_and_a_keyed_one_keeps_its_alpha() {
        let plain = texture(0, 4);
        let keyed = texture(1, 4);
        let read = |t: &Texture| {
            image::load_from_memory(&png(t).unwrap())
                .unwrap()
                .to_rgba8()
        };
        assert!(read(&plain).pixels().all(|p| p.0[3] == 255));
        assert_eq!(read(&keyed).pixels().next().unwrap().0[3], 0);
    }

    #[test]
    fn the_comparison_matches_a_file_against_itself_and_sees_a_move() {
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[Collider::FaceTriangles])).unwrap();
        let same = compare(&bytes, &bytes).unwrap();
        assert!(same.identical(), "{same:?}");
        // The near block's 9 triangles, the far one's, the part's 2, the
        // collision triangles and the box's 12 (the broad phase).
        assert_eq!(same.triangles, 9 + 1 + 2 + 11 + 12);
        let mut moved = mesh.clone();
        moved.blocks[2].vertices[0].x += 1.0;
        let other = export(&source(&moved, &images, &[Collider::FaceTriangles])).unwrap();
        let differs = compare(&bytes, &other).unwrap();
        assert!(!differs.identical());
        // The part's two triangles touch the moved vertex, once in the part
        // and once in the collision triangles.
        assert_eq!((differs.missing, differs.extra), (4, 4));
        // A node only one side has counts all its triangles.
        let mut renamed = gltf::parse(&other).unwrap();
        renamed.json["nodes"][2]["name"] = json!("b02.elsewhere");
        let apart = compare(&bytes, &rewrap(&renamed)).unwrap();
        assert_eq!(apart.missing_nodes, vec!["b02.part1".to_owned()]);
        assert_eq!(apart.extra_nodes, vec!["b02.elsewhere".to_owned()]);
        assert_eq!((apart.missing, apart.extra), (2 + 2, 2 + 2));
    }

    #[test]
    fn the_comparison_is_blind_to_how_the_root_frame_is_written() {
        // Blender may hand the root's scale back in a matrix, or the
        // vertices in metres under a unit root: the triangles are the same.
        let mesh = synthetic();
        let images = images();
        let bytes = export(&source(&mesh, &images, &[])).unwrap();
        let mut document = gltf::parse(&bytes).unwrap();
        let root = document.json["scenes"][0]["nodes"][0].as_u64().unwrap() as usize;
        let mut m = gltf::IDENTITY;
        for d in [0, 5, 10] {
            m[d] = f64::from(UNIT_SCALE);
        }
        let node = &mut document.json["nodes"][root];
        node.as_object_mut().unwrap().remove("scale");
        node["matrix"] = json!(m.to_vec());
        let rewritten = rewrap(&document);
        let comparison = compare(&bytes, &rewritten).unwrap();
        assert!(comparison.identical(), "{comparison:?}");
        assert_eq!(import(&rewritten).unwrap().mesh, mesh);
    }

    /// A document as a glb again.
    fn rewrap(document: &Document) -> Vec<u8> {
        let mut text = serde_json::to_vec(&document.json).unwrap();
        while text.len() % 4 != 0 {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len() + 8 + document.bin.len();
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(document.bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&document.bin);
        out
    }
}
