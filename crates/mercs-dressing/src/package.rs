//! A biome's props as a **resident package**, laid out like the remade
//! Mechs' (ADR 0043) so the client reads it with the same means.
//!
//! ```text
//! <out>/<biome>/
//!   props.glb          one node per prop, level and material
//!   bark_albedo.png    bark_normal.png    bark_orm.png
//!   rock_albedo.png    rock_normal.png    rock_orm.png
//!   foliage_albedo.png foliage_normal.png foliage_orm.png
//!   impostor_albedo.png impostor_normal.png impostor_orm.png
//!   dressing.json      the manifest
//! ```
//!
//! **`props.glb` is what `remake::glb_meshes` reads**: a binary glTF 2 whose
//! nodes are named, unmoved and unparented, one triangle primitive each with
//! float positions, normals and texture coordinates, a float `_SWAY`, and
//! 32-bit indices. No materials and no images in it: the manifest names each
//! node's material and the maps beside it. A node is named
//! `<prop>.lod<level>.<material>`, for example `rock_boulder_2.lod1.rock`.
//!
//! **A tree's card** (D3, [`crate::impostor`]) is one more node,
//! `<prop>.lod3.impostor`: a quad facing `+z` that the client turns to face
//! the eye past the tree's level 2, its texture coordinates in the
//! `impostor` atlas beside the other maps. The manifest lists it apart from
//! the three levels (`"impostor"` on each tree).
//!
//! **Positions are in the archive's units**, one unit a centimetre, `y` up,
//! the prop's foot at the origin, as the remade Mechs' are.
//!
//! The package is generated output: it goes to the share or a local cache,
//! never into the repository.

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};

use crate::biome::Biome;
use crate::impostor::{self, Atlas};
use crate::maps::{self, Maps};
use crate::mesh::Mesh;
use crate::props::{self, Form, GENERATOR_VERSION, LEVELS, Material, Prop};
use crate::rng::{fnv1a, seed};

/// The manifest's format tag: `/2` since the trees' cards (D3).
pub const FORMAT: &str = "mercs-dressing-package/2";

/// The level a card's node is named under: one past the meshes' last.
pub const IMPOSTOR_LEVEL: usize = LEVELS;

/// The card's material name, in node names and the manifest.
pub const IMPOSTOR: &str = "impostor";

/// The cards' occlusion, roughness and metal: unoccluded (their albedo
/// carries the tree's own shading), rough, no metal.
pub const IMPOSTOR_ORM: [u8; 4] = [255, 217, 0, 255];

/// Centimetres per metre: the archive's unit.
pub const UNITS_PER_METRE: f32 = 100.0;

/// The maps' sizes, texels on a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    pub bark: u32,
    pub rock: u32,
    pub foliage: u32,
}

impl Sizes {
    /// What a package is built at unless asked otherwise: 1024² rock, 512²
    /// bark (a trunk is narrow on screen) and 2048² foliage, its sixteen
    /// cells each D1's 512² (item 11, ADR 0201: 1024² held four).
    pub const DEFAULT: Sizes = Sizes {
        bark: 512,
        rock: 1024,
        foliage: 2048,
    };

    fn of(self, m: Material) -> u32 {
        match m {
            Material::Bark => self.bark,
            Material::Rock => self.rock,
            Material::Foliage => self.foliage,
        }
    }
}

/// A biome's library, built and held in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    pub biome: Biome,
    pub library_seed: u64,
    pub props: Vec<Prop>,
    /// Bark, rock and foliage, in [`Material::ALL`]'s order.
    pub maps: Vec<(Material, Maps)>,
    /// The trees' cards, drawn from the props and maps above (D3).
    pub impostors: Atlas,
    /// How its levels relate (N10).
    pub form: Form,
}

/// Build a biome's props and maps, in the legacy form.
#[must_use]
pub fn build(library_seed: u64, biome: Biome, sizes: Sizes) -> Library {
    build_form(library_seed, biome, sizes, Form::Legacy)
}

/// Build a biome's props and maps in `form` ([`Form`]): the maps are the
/// same in both.
#[must_use]
pub fn build_form(library_seed: u64, biome: Biome, sizes: Sizes, form: Form) -> Library {
    let maps = biome_maps(library_seed, biome, sizes);
    let props = props::biome_props_form(library_seed, biome, form);
    let impostors = impostor::atlas(&props, &maps);
    Library {
        biome,
        library_seed,
        props,
        maps,
        impostors,
        form,
    }
}

/// **The city's street trees as a package** ([`props::CITY_TREES`], the city
/// uplift): the grassland's bark, rock and foliage maps, as its own trees
/// wear them, the street trees in `form`, and their cards.
#[must_use]
pub fn build_city(library_seed: u64, sizes: Sizes, form: Form) -> Library {
    let biome = Biome::Grassland;
    let maps = biome_maps(library_seed, biome, sizes);
    let props = props::city_trees_form(library_seed, form);
    let impostors = impostor::atlas(&props, &maps);
    Library {
        biome,
        library_seed,
        props,
        maps,
        impostors,
        form,
    }
}

/// **The succulents' map's size** ([`build_succulents`]), texels on a
/// side: a planter's plant is under 1.4 m across.
pub const SUCCULENT_MAP: u32 = 512;

/// **The desert city's succulents as a package** ([`props::CITY_SUCCULENTS`],
/// ADR 0180 as amended): the succulents in `form` on their own map
/// ([`maps::succulent`]) in the rock slot, the slots no mesh reads (bark and
/// foliage) flat and tiny, and no cards (none is a tree).
#[must_use]
pub fn build_succulents(library_seed: u64, form: Form) -> Library {
    let biome = Biome::Desert;
    let rock = maps::succulent(
        SUCCULENT_MAP,
        seed(
            &["succulent", Material::Rock.name()],
            &[library_seed, props::SEED_VERSION],
        ),
    );
    let maps = vec![
        (Material::Bark, maps::flat(8)),
        (Material::Rock, rock),
        (Material::Foliage, maps::flat(8)),
    ];
    let props = props::city_succulents_form(library_seed, form);
    let impostors = impostor::atlas(&props, &maps);
    Library {
        biome,
        library_seed,
        props,
        maps,
        impostors,
        form,
    }
}

/// **The training maps' take R as a package** ([`props::training_set`],
/// [`crate::training`]): the rock biome's bark and stone maps to the byte,
/// its foliage map with the grass cell in the biome's dry grass's colours,
/// the set's props and the snags' cards.
#[must_use]
pub fn build_training(library_seed: u64, sizes: Sizes, form: Form) -> Library {
    let set = props::training_set();
    let maps = set_maps(library_seed, &set, sizes);
    let props = props::set_props_form(library_seed, &set, form);
    let impostors = impostor::atlas(&props, &maps);
    Library {
        biome: set.biome,
        library_seed,
        props,
        maps,
        impostors,
        form,
    }
}

/// A biome's three maps at `sizes`.
fn biome_maps(library_seed: u64, biome: Biome, sizes: Sizes) -> Vec<(Material, Maps)> {
    set_maps(library_seed, &props::set(biome), sizes)
}

/// A set's three maps at `sizes`, seeded by its biome's name.
fn set_maps(library_seed: u64, set: &props::Set, sizes: Sizes) -> Vec<(Material, Maps)> {
    let biome = set.biome;
    let map_seed = |m: Material| {
        seed(
            &[biome.name(), m.name()],
            &[library_seed, props::SEED_VERSION],
        )
    };
    Material::ALL
        .iter()
        .map(|&m| {
            let size = sizes.of(m);
            let s = map_seed(m);
            let built = match m {
                Material::Bark => maps::bark(size, s, &set.bark),
                Material::Rock => maps::rock(size, s, &set.rock),
                Material::Foliage => maps::foliage(size, s, &set.foliage),
            };
            (m, built)
        })
        .collect()
}

impl Library {
    /// FNV-1a over every mesh's bytes and every map's texels, in order: two
    /// builds agree on this exactly when they agree everywhere.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut bytes = Vec::new();
        for prop in &self.props {
            bytes.extend_from_slice(prop.name.as_bytes());
            for level in &prop.levels {
                for part in level {
                    bytes.push(part.material as u8);
                    mesh_bytes(&part.mesh, &mut bytes);
                }
            }
        }
        let mut hash = fnv1a(&bytes);
        for (m, maps) in &self.maps {
            let texels: Vec<u8> = maps.bytes().collect();
            hash = fnv1a(&[hash.to_le_bytes().as_slice(), &[*m as u8], &texels].concat());
        }
        hash
    }

    /// FNV-1a over the cards' atlas and their rectangles: the derived part
    /// of the package, which [`Library::fingerprint`] leaves out.
    #[must_use]
    pub fn impostor_fingerprint(&self) -> u64 {
        let mut bytes: Vec<u8> = self.impostors.bytes().collect();
        for card in &self.impostors.cards {
            bytes.extend_from_slice(card.prop.as_bytes());
            for v in card.uv.iter().chain([&card.half_width, &card.height]) {
                bytes.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        fnv1a(&bytes)
    }

    /// The node name of one part.
    #[must_use]
    pub fn node_name(prop: &Prop, level: usize, material: Material) -> String {
        format!("{}.lod{level}.{}", prop.name, material.name())
    }

    /// The node name of a tree's card.
    #[must_use]
    pub fn impostor_node(prop: &str) -> String {
        format!("{prop}.lod{IMPOSTOR_LEVEL}.{IMPOSTOR}")
    }

    /// The binary glTF of every prop's parts, and each tree's card after
    /// its levels.
    #[must_use]
    pub fn glb(&self) -> Vec<u8> {
        let cards: Vec<(String, Mesh)> = self
            .impostors
            .cards
            .iter()
            .map(|card| (Self::impostor_node(&card.prop), Atlas::mesh(card)))
            .collect();
        let mut named = Vec::new();
        for prop in &self.props {
            let node = Self::impostor_node(&prop.name);
            for (level, parts) in prop.levels.iter().enumerate() {
                for part in parts {
                    named.push((Self::node_name(prop, level, part.material), &part.mesh));
                }
            }
            if let Some((name, mesh)) = cards.iter().find(|(name, _)| *name == node) {
                named.push((name.clone(), mesh));
            }
        }
        glb(&named)
    }

    /// The manifest.
    #[must_use]
    pub fn manifest(&self) -> Value {
        let mut materials: serde_json::Map<String, Value> = self
            .maps
            .iter()
            .map(|(m, maps)| {
                (
                    m.name().to_owned(),
                    json!({
                        "albedo": format!("{}_albedo.png", m.name()),
                        "normal": format!("{}_normal.png", m.name()),
                        "orm": format!("{}_orm.png", m.name()),
                        "size": maps.size,
                        "alpha": if m.cutout() { "cutout 0.5" } else { "opaque" },
                        "two_sided": m.cutout(),
                        "tiles": !m.cutout(),
                    }),
                )
            })
            .collect();
        materials.insert(
            IMPOSTOR.to_owned(),
            json!({
                "albedo": format!("{IMPOSTOR}_albedo.png"),
                "normal": format!("{IMPOSTOR}_normal.png"),
                "orm": format!("{IMPOSTOR}_orm.png"),
                "size": [self.impostors.width, self.impostors.height],
                "alpha": "cutout 0.5",
                "two_sided": true,
                "tiles": false,
                "note": "each tree's card, drawn from its level 1; the normal is in the card's frame (x right, y up, z toward the eye)",
            }),
        );
        let props: Vec<Value> = self
            .props
            .iter()
            .map(|p| {
                let card = self
                    .impostors
                    .cards
                    .iter()
                    .find(|c| c.prop == p.name)
                    .map(|c| {
                        json!({
                            "node": Self::impostor_node(&p.name),
                            "uv": c.uv.map(|v| (f64::from(v) * 1e6).round() / 1e6),
                            "half_width_m": round3(c.half_width),
                            "height_m": round3(c.height),
                        })
                    });
                let (lo, hi) = p.bounds();
                let radius = (0..3)
                    .map(|k| lo[k].abs().max(hi[k].abs()))
                    .fold(0.0f32, f32::max);
                let levels: Vec<Value> = (0..LEVELS)
                    .map(|l| {
                        json!({
                            "triangles": p.triangles(l),
                            "budget": p.kind.budget()[l],
                            "nodes": p.levels[l].iter().map(|part| json!({
                                "node": Self::node_name(p, l, part.material),
                                "material": part.material.name(),
                                "triangles": part.mesh.triangles(),
                            })).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                json!({
                    "name": p.name,
                    "recipe": p.recipe,
                    "kind": p.kind.name(),
                    "variant": p.variant,
                    "seed": format!("{:016x}", p.seed),
                    "height_m": round3(hi[1]),
                    "radius_m": round3(radius),
                    "bounds_units": [
                        lo.map(|v| round3(v * UNITS_PER_METRE)),
                        hi.map(|v| round3(v * UNITS_PER_METRE)),
                    ],
                    "levels": levels,
                    "impostor": card,
                })
            })
            .collect();
        let mut manifest = json!({
            "format": FORMAT,
            "generator": "mercs-dressing",
            "generator_version": GENERATOR_VERSION,
            "biome": self.biome.name(),
            "library_seed": self.library_seed,
            "fingerprint": format!("{:016x}", self.fingerprint()),
            "impostor_fingerprint": format!("{:016x}", self.impostor_fingerprint()),
            "axes": "archive units (one unit a centimetre), y up; each prop's foot at the origin",
            "model": "props.glb",
            "drawn_only": "no colliders: nothing in the simulation reads a prop (ADR 0050)",
            "attributes": {
                "_SWAY": "0 where rigid, rising to 1 at the tips; the wind's weight",
            },
            "materials": materials,
            "props": props,
        });
        if let Some(tag) = self.form.tag() {
            manifest["lod_form"] = json!(tag);
            manifest["attributes"]["_MORPH_POSITION"] =
                json!("a level's vertex on the next coarser level's surface, archive units (N10)");
            manifest["attributes"]["_MORPH_NORMAL"] =
                json!("the coarser surface's normal there, not normalised");
            manifest["attributes"]["_MORPH_UV"] = json!("its texture coordinates there");
            manifest["attributes"]["_MORPH_SWAY"] = json!("its sway weight there");
        }
        manifest
    }

    /// Write the package into `dir` (created; files in it are replaced).
    pub fn write(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let put = |name: &str, bytes: &[u8]| {
            std::fs::write(dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))
        };
        put("props.glb", &self.glb())?;
        for (m, maps) in &self.maps {
            put(
                &format!("{}_albedo.png", m.name()),
                &png(maps.size, &maps.albedo)?,
            )?;
            put(
                &format!("{}_normal.png", m.name()),
                &png(maps.size, &maps.normal)?,
            )?;
            put(
                &format!("{}_orm.png", m.name()),
                &png(maps.size, &maps.orm)?,
            )?;
        }
        let atlas = &self.impostors;
        put(
            &format!("{IMPOSTOR}_albedo.png"),
            &png_sized(atlas.width, atlas.height, &atlas.albedo)?,
        )?;
        put(
            &format!("{IMPOSTOR}_normal.png"),
            &png_sized(atlas.width, atlas.height, &atlas.normal)?,
        )?;
        let flat = vec![IMPOSTOR_ORM; (atlas.width * atlas.height) as usize];
        put(
            &format!("{IMPOSTOR}_orm.png"),
            &png_sized(atlas.width, atlas.height, &flat)?,
        )?;
        let text = serde_json::to_string_pretty(&self.manifest()).map_err(|e| e.to_string())?;
        put("dressing.json", format!("{text}\n").as_bytes())
    }

    /// A line per prop: name, triangles per level, size.
    #[must_use]
    pub fn summary(&self) -> String {
        let mut s = String::new();
        for p in &self.props {
            let (_, hi) = p.bounds();
            let _ = writeln!(
                s,
                "  {:<22} {:>5} {:>5} {:>4} triangles (budget {:?}), {:.1} m tall",
                p.name,
                p.triangles(0),
                p.triangles(1),
                p.triangles(2),
                p.kind.budget(),
                hi[1]
            );
        }
        s
    }
}

fn round3(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}

fn mesh_bytes(mesh: &Mesh, out: &mut Vec<u8>) {
    for p in &mesh.positions {
        for v in p {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
    for n in &mesh.normals {
        for v in n {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
    for t in &mesh.uvs {
        for v in t {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
    for s in &mesh.sway {
        out.extend_from_slice(&s.to_bits().to_le_bytes());
    }
    for i in &mesh.indices {
        out.extend_from_slice(&i.to_le_bytes());
    }
    // A legacy mesh has no targets, and its bytes are the reviewed ones.
    if let Some(m) = &mesh.morph {
        for v in m
            .positions
            .iter()
            .chain(&m.normals)
            .flatten()
            .chain(m.uvs.iter().flatten())
            .chain(&m.sway)
        {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
}

/// Encode square RGBA8 as PNG.
pub fn png(size: u32, pixels: &[[u8; 4]]) -> Result<Vec<u8>, String> {
    png_sized(size, size, pixels)
}

/// Encode RGBA8 of `width` by `height` as PNG.
pub fn png_sized(width: u32, height: u32, pixels: &[[u8; 4]]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let flat: Vec<u8> = pixels.iter().flat_map(|p| p.iter().copied()).collect();
        writer.write_image_data(&flat).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// **Decode a PNG the package wrote**: its width, height and RGBA8 texels,
/// row-major from the top. Grey, grey-alpha and RGB images are widened to
/// RGBA, sixteen-bit ones cut to eight.
pub fn read_png(bytes: &[u8]) -> Result<(u32, u32, Vec<[u8; 4]>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("the image is too large to decode")?;
    let mut buffer = vec![0u8; size];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    let bytes = &buffer[..info.buffer_size()];
    let (width, height) = (info.width, info.height);
    let texels: Vec<[u8; 4]> = match info.color_type {
        png::ColorType::Rgba => bytes
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect(),
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => bytes
            .chunks_exact(2)
            .map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => bytes.iter().map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("an indexed image was not expanded".into()),
    };
    if texels.len() != (width * height) as usize {
        return Err(format!("{} texels for {width} x {height}", texels.len()));
    }
    Ok((width, height, texels))
}

/// A binary glTF of named meshes, positions scaled to the archive's units.
#[must_use]
pub fn glb(named: &[(String, &Mesh)]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut push_view = |bin: &mut Vec<u8>, data: &[u8], target: u32| -> usize {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push(json!({
            "buffer": 0,
            "byteOffset": bin.len(),
            "byteLength": data.len(),
            "target": target,
        }));
        bin.extend_from_slice(data);
        views.len() - 1
    };
    for (name, mesh) in named {
        let count = mesh.positions.len();
        let scaled: Vec<[f32; 3]> = mesh
            .positions
            .iter()
            .map(|p| p.map(|v| v * UNITS_PER_METRE))
            .collect();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &scaled {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let floats = |vs: &mut dyn Iterator<Item = f32>| -> Vec<u8> {
            vs.flat_map(|v| v.to_le_bytes()).collect()
        };
        let pos = push_view(
            &mut bin,
            &floats(&mut scaled.iter().flatten().copied()),
            34962,
        );
        let nor = push_view(
            &mut bin,
            &floats(&mut mesh.normals.iter().flatten().copied()),
            34962,
        );
        let uv = push_view(
            &mut bin,
            &floats(&mut mesh.uvs.iter().flatten().copied()),
            34962,
        );
        let sway = push_view(&mut bin, &floats(&mut mesh.sway.iter().copied()), 34962);
        let idx: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let ind = push_view(&mut bin, &idx, 34963);
        let a = accessors.len();
        accessors.push(json!({"bufferView": pos, "componentType": 5126, "count": count, "type": "VEC3", "min": lo, "max": hi}));
        accessors.push(
            json!({"bufferView": nor, "componentType": 5126, "count": count, "type": "VEC3"}),
        );
        accessors
            .push(json!({"bufferView": uv, "componentType": 5126, "count": count, "type": "VEC2"}));
        accessors.push(
            json!({"bufferView": sway, "componentType": 5126, "count": count, "type": "SCALAR"}),
        );
        accessors.push(json!({"bufferView": ind, "componentType": 5125, "count": mesh.indices.len(), "type": "SCALAR"}));
        let mut attributes =
            json!({"POSITION": a, "NORMAL": a + 1, "TEXCOORD_0": a + 2, "_SWAY": a + 3});
        // A nested level's morph onto the next (N10), positions scaled as
        // the vertices' are.
        if let Some(m) = &mesh.morph {
            let targets = m
                .positions
                .iter()
                .flat_map(|p| p.map(|v| v * UNITS_PER_METRE));
            let views = [
                ("_MORPH_POSITION", "VEC3", floats(&mut targets.into_iter())),
                (
                    "_MORPH_NORMAL",
                    "VEC3",
                    floats(&mut m.normals.iter().flatten().copied()),
                ),
                (
                    "_MORPH_UV",
                    "VEC2",
                    floats(&mut m.uvs.iter().flatten().copied()),
                ),
                ("_MORPH_SWAY", "SCALAR", floats(&mut m.sway.iter().copied())),
            ];
            for (key, kind, data) in views {
                let view = push_view(&mut bin, &data, 34962);
                attributes[key] = json!(accessors.len());
                accessors.push(
                    json!({"bufferView": view, "componentType": 5126, "count": count, "type": kind}),
                );
            }
        }
        meshes.push(json!({
            "name": name,
            "primitives": [{
                "attributes": attributes,
                "indices": a + 4,
                "mode": 4,
            }],
        }));
        nodes.push(json!({"name": name, "mesh": meshes.len() - 1}));
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let node_list: Vec<usize> = (0..nodes.len()).collect();
    let doc = json!({
        "asset": {"version": "2.0", "generator": format!("mercs-dressing {GENERATOR_VERSION}")},
        "scene": 0,
        "scenes": [{"nodes": node_list}],
        "nodes": nodes,
        "meshes": meshes,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": bin.len()}],
    });
    let mut text = serde_json::to_vec(&doc).expect("the glTF document serialises");
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}
