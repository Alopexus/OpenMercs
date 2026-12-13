//! `world-census`: every `POLY` block a world placement draws, across every
//! mission scene, grouped by what it is.
//!
//! ```text
//! mercs-remake world-census <MW2.PRJ> <output-directory> [--no-renders] [--panel <pixels>]
//! ```
//!
//! This is stream W's worklist (`docs/PLAN_ENHANCED_WORLD_AND_VR.md`, *W1*):
//! the list the agents remaking the world's own terrain sheets and structures
//! work through, block by block. It adds no reading of the original; every
//! rule it groups by is one this project already carries, and each is named
//! where it is used.
//!
//! # What a "block" is here
//!
//! **One `POLY` resource, by its geometry identifier**, which is what an
//! `OBJ\0` placement names at `+0x38`. A resource holds one or more blocks in
//! the format's own sense (`docs/formats/poly.md`): a wreck's parts, or a
//! chain of alternatives of which the draw takes one. The census counts the
//! nearest alternative, as [`mercs_assets::scene::assemble`] draws it, and
//! reports the chain beside it.
//!
//! # The groups
//!
//! Each placement gets one role, in this order, and a block takes the role
//! most of its placements have (the full histogram is reported beside it):
//!
//! | role | rule | where it is recovered |
//! | --- | --- | --- |
//! | `backdrop` | the resource places a `tl1skyd*`/`tl1star*` block | `mercs_app::world`, `BACKDROP_NAMES` |
//! | `stub` | the placement is a `GT\0\0` record's second placement | `docs/formats/bwd-contact-records.md` |
//! | `destroyed` | an ancestor is such a stub, so it is hidden until the object dies | `corpus_destroyed_forms.rs` |
//! | `hidden` | collision category `0x70`, taken out of the world at load | `mercs_app::world::HIDDEN_AT_LOAD` |
//! | `terrain-sheet` | node kind 5 | `docs/reverse-engineering/scene-graph.md` |
//! | `structure` | node kind 0 or 1 | the same |
//! | `face-set` | node kind 2 or 7 | the same |
//! | `decoration` | node kind 4 (authored `-1`, clamped) | the same |
//!
//! A block whose nearest alternative has no triangle at all (`dummy`,
//! `star`: points the scene hangs things from) is `empty` whatever its
//! placements are.
//!
//! The node kind is also the collider type (`mercs_app::world`,
//! `COLLIDABLE_BOX_KINDS`): 0 and 1 stop a shot on their box, 5 on the
//! sheet's own triangles, 2 and 7 on their faces, and 4 on nothing.
//!
//! # Two counts, because the plan's figure is the authored one
//!
//! The plan's 2,297 kind-5 placements is the count over every `OBJ\0` chunk in
//! the archive's `BWD` group (`docs/formats/bwd-scene-placement.md`, *Corpus
//! results*), whether or not a mission reaches it. A scene's closure includes
//! shared resources, so the same authored placement is drawn in several
//! scenes. The census reports **authored** placements (each `OBJ\0` once),
//! the **reached** subset (placed by at least one mission scene) and
//! **instances** (summed over scenes), and reconciles the first against the
//! plan.
//!
//! # Images
//!
//! A face's image is resolved through the scene's own registry, so one block
//! can bind different images in different scenes; the census keeps the union
//! and says when the sets differ. Each image is named by its `CEL` symbol and
//! identifier, and carries [`pixel_key`] of its decoded pixels, stream T's
//! texture key. The census keeps every key a `CEL` decoded to across scenes;
//! over the shipped archive each decodes to one, as it must if the binder
//! takes only records carrying their own colour table (`mercs_texgen::key`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::mesh::{self, Mesh};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::bwd_scene::{self, PlacementSpace};
use mercs_formats::{bwd, poly, prj_directory};
use sha2::{Digest, Sha256};

/// Archive units to a metre (`mercs_sim::audio::UNITS_PER_METRE`).
pub const UNITS_PER_METRE: f64 = 100.0;

/// The collision category the loader takes out of the world at load
/// (`mercs_app::world::HIDDEN_AT_LOAD`).
pub const HIDDEN_CATEGORY: u8 = mercs_app::world::HIDDEN_AT_LOAD;

/// The name prefixes the original binds as the backdrop. The same two
/// `mercs_app::world` matches; restated because that list is private there.
const BACKDROP_NAMES: [&str; 2] = ["tl1skyd", "tl1star"];

/// What a placement is, for the worklist. See the module's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    TerrainSheet,
    Structure,
    FaceSet,
    Decoration,
    Destroyed,
    Stub,
    Hidden,
    Backdrop,
    /// A block that draws no triangle at all: a marker such as `dummy` or
    /// `star`. Decided per block, never per placement.
    Empty,
    /// A node kind the archive does not author (3 or 6). Kept apart so that a
    /// later archive which does is reported rather than filed silently.
    Other,
}

impl Role {
    pub const ALL: [Role; 10] = [
        Role::TerrainSheet,
        Role::Structure,
        Role::FaceSet,
        Role::Decoration,
        Role::Destroyed,
        Role::Stub,
        Role::Hidden,
        Role::Backdrop,
        Role::Empty,
        Role::Other,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Role::TerrainSheet => "terrain-sheet",
            Role::Structure => "structure",
            Role::FaceSet => "face-set",
            Role::Decoration => "decoration",
            Role::Destroyed => "destroyed",
            Role::Stub => "stub",
            Role::Hidden => "hidden",
            Role::Backdrop => "backdrop",
            Role::Empty => "empty",
            Role::Other => "other",
        }
    }

    /// A flat colour per role for the overview sheets. Chosen to separate,
    /// nothing more.
    #[must_use]
    pub fn colour(self) -> [u8; 3] {
        match self {
            Role::TerrainSheet => [96, 150, 72],
            Role::Structure => [200, 70, 60],
            Role::FaceSet => [70, 110, 200],
            Role::Decoration => [215, 180, 60],
            Role::Destroyed => [140, 80, 160],
            Role::Stub => [255, 0, 255],
            Role::Hidden => [0, 200, 200],
            Role::Backdrop => [120, 120, 120],
            Role::Empty => [0, 0, 0],
            Role::Other => [255, 255, 255],
        }
    }
}

/// The facts about one placement that decide its [`Role`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlacementFacts {
    /// After the loader's clamp.
    pub node_kind: i16,
    /// `OBJ +0x34 & 0xF0`.
    pub category: u8,
    pub backdrop: bool,
    /// A `GT\0\0` record names it as its second placement.
    pub stub: bool,
    /// An ancestor is a stub.
    pub destroyed: bool,
    /// A `GT\0\0` record names it as its first placement: it has hit points.
    pub destructible: bool,
    /// A path task moves it or an ancestor.
    pub moved: bool,
}

/// A placement's role. The order of the tests is the module table's.
#[must_use]
pub fn role_of(facts: &PlacementFacts) -> Role {
    if facts.backdrop {
        Role::Backdrop
    } else if facts.stub {
        Role::Stub
    } else if facts.destroyed {
        Role::Destroyed
    } else if facts.category == HIDDEN_CATEGORY {
        Role::Hidden
    } else {
        match facts.node_kind {
            5 => Role::TerrainSheet,
            0 | 1 => Role::Structure,
            2 | 7 => Role::FaceSet,
            4 => Role::Decoration,
            _ => Role::Other,
        }
    }
}

/// What stops a shot on a placement of this node kind. See the module note.
#[must_use]
pub fn collider_of(node_kind: i16) -> &'static str {
    match node_kind {
        0 | 1 => "box",
        5 => "sheet-triangles",
        2 | 7 => "face-triangles",
        _ => "none",
    }
}

/// Which placements hang, at any depth, beneath a stub.
///
/// `parents[i]` is placement `i`'s parent instance, by index, and `keys[i]`
/// its authored instance key. **The whole chain, not the parent alone**:
/// hiding propagates down the tree (`0x1005F52B`), so a wreck two nodes below
/// a stub goes with it. A placement is not beneath itself.
#[must_use]
pub fn beneath_stubs(parents: &[Option<usize>], keys: &[i16], stubs: &BTreeSet<i16>) -> Vec<bool> {
    (0..parents.len())
        .map(|start| {
            let mut cursor = parents[start];
            // Bounded, so a malformed cycle cannot hang the walk.
            for _ in 0..parents.len() {
                let Some(index) = cursor else {
                    return false;
                };
                if keys.get(index).is_some_and(|key| stubs.contains(key)) {
                    return true;
                }
                cursor = parents.get(index).copied().flatten();
            }
            false
        })
        .collect()
}

/// Which placements a path task moves, directly or through an ancestor
/// (`0x1005AF3D`: a node's children follow it).
#[must_use]
pub fn moved_by_tasks(parents: &[Option<usize>], tasked: &BTreeSet<usize>) -> Vec<bool> {
    (0..parents.len())
        .map(|start| {
            let mut cursor = Some(start);
            for _ in 0..=parents.len() {
                let Some(index) = cursor else {
                    return false;
                };
                if tasked.contains(&index) {
                    return true;
                }
                cursor = parents.get(index).copied().flatten();
            }
            false
        })
        .collect()
}

/// The bytes stream T's texture key begins with (`mercs_texgen::KEY_DOMAIN`).
pub const KEY_DOMAIN: &[u8; 25] = b"OpenMercs texture key v1\0";

/// **The key a decoded image is named by**: stream T's texture key,
/// `SHA-256(KEY_DOMAIN || width u16 LE || height u16 LE || rgba)` as 64
/// lowercase hex digits, over `FaceImage::decoded.image` as the binder
/// decoded it.
///
/// **Restated, not shared, and pinned to T's own value.** The definition
/// lives in `mercs_texgen::key` (T1's branch, `world/t1-*`), which this
/// branch does not have yet; the test below holds this copy to the value
/// that crate pins, computed outside it. Once both have landed this should
/// call `mercs_texgen::pixel_key` instead.
#[must_use]
pub fn pixel_key(width: u16, height: u16, rgba: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(KEY_DOMAIN);
    hasher.update(width.to_le_bytes());
    hasher.update(height.to_le_bytes());
    hasher.update(rgba);
    hex(&hasher.finalize())
}

#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// An axis-aligned box, in archive units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Extent {
    #[must_use]
    pub fn of(points: impl IntoIterator<Item = [f64; 3]>) -> Option<Self> {
        let mut out: Option<Self> = None;
        for point in points {
            let extent = out.get_or_insert(Self {
                min: point,
                max: point,
            });
            for (axis, value) in point.into_iter().enumerate() {
                extent.min[axis] = extent.min[axis].min(value);
                extent.max[axis] = extent.max[axis].max(value);
            }
        }
        out
    }

    /// Its size along each axis, in metres.
    #[must_use]
    pub fn metres(&self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.max[axis] - self.min[axis]) / UNITS_PER_METRE)
    }

    /// The larger of its two horizontal sides, in metres: what "across" means
    /// for a sheet.
    #[must_use]
    pub fn across_metres(&self) -> f64 {
        let [x, _, z] = self.metres();
        x.max(z)
    }
}

/// One image a block binds, over every scene that places it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoundImage {
    /// The `CEL` symbol, where the archive names the identifier.
    pub name: Option<String>,
    /// Faces of the block's nearest alternative that bind it, in the first
    /// scene that bound it.
    pub faces: usize,
    /// Every [`pixel_key`] it decoded to.
    pub keys: BTreeSet<String>,
    pub width: u16,
    pub height: u16,
}

/// Everything the census knows about one block.
#[derive(Debug, Clone, Default)]
pub struct BlockEntry {
    pub geometry_id: i16,
    /// The `POLY` symbol, or `poly-<id>` where the archive names none.
    pub name: String,
    /// The format-level blocks inside the resource, in order.
    pub block_names: Vec<String>,
    /// Triangles and faces in the nearest alternative, which is what a mission
    /// assembles.
    pub triangles: usize,
    pub faces: usize,
    /// Triangles over every block, alternatives included.
    pub all_triangles: usize,
    pub chain_entries: usize,
    /// Wreck parts (blocks with a linkage vertex).
    pub parts: usize,
    /// The nearest alternative's own box, unscaled.
    pub model_extent: Option<Extent>,
    pub roles: BTreeMap<Role, usize>,
    pub kinds: BTreeMap<i16, usize>,
    pub categories: BTreeMap<u8, usize>,
    pub scenes: BTreeSet<String>,
    /// Random-contract areas whose closure places it.
    pub random_areas: BTreeSet<String>,
    /// Resources that place it, folded.
    pub resources: BTreeSet<String>,
    /// `(resource, placement index)`: each authored placement once.
    pub authored: BTreeSet<(String, usize)>,
    /// Instances summed over scenes.
    pub instances: usize,
    pub destructible: usize,
    pub moved: usize,
    pub build_scales: BTreeSet<[i32; 3]>,
    /// The largest placed box, by horizontal side, and the smallest.
    pub largest: Option<Extent>,
    pub smallest_across_metres: Option<f64>,
    pub images: BTreeMap<u16, BoundImage>,
    /// Distinct image-identifier sets across scenes; more than one means the
    /// block binds differently by scene.
    pub image_sets: BTreeSet<Vec<u16>>,
    pub untextured_faces: usize,
    pub unbound_faces: usize,
    /// World resources no mission scene includes that place it, and how many
    /// times: the random contracts' areas, and areas no scene reaches.
    pub unreached_placements: BTreeMap<String, usize>,
    /// Where the contact render is drawn from: the first scene, in name
    /// order, that places it, and that placement's build scale.
    pub representative: Option<(String, [i32; 3])>,
    /// What a player is shown for it (`GT +0x20`), by how many instances
    /// carry each: `Building`, `Armored Car`. Empty for a block no contact
    /// record names.
    pub display_names: BTreeMap<String, usize>,
}

impl BlockEntry {
    /// The role most of its instances have; ties go to the earlier role in
    /// [`Role::ALL`]. A block with no triangle is [`Role::Empty`].
    #[must_use]
    pub fn role(&self) -> Role {
        if self.triangles == 0 {
            return Role::Empty;
        }
        let mut best = (Role::Other, 0usize);
        for role in Role::ALL {
            let count = self.roles.get(&role).copied().unwrap_or(0);
            if count > best.1 {
                best = (role, count);
            }
        }
        best.0
    }

    /// What stops a shot on it, over every kind it is placed as, joined
    /// with `+`.
    #[must_use]
    pub fn collision(&self) -> String {
        let colliders: BTreeSet<&str> = self.kinds.keys().map(|&kind| collider_of(kind)).collect();
        colliders.into_iter().collect::<Vec<_>>().join("+")
    }

    /// Record one placed instance of it.
    #[allow(clippy::too_many_arguments)]
    pub fn observe(
        &mut self,
        scene: &str,
        random: bool,
        resource: &str,
        placement: usize,
        facts: &PlacementFacts,
        build_scale: [i32; 3],
        placed: Option<Extent>,
    ) {
        *self.roles.entry(role_of(facts)).or_default() += 1;
        *self.kinds.entry(facts.node_kind).or_default() += 1;
        *self.categories.entry(facts.category).or_default() += 1;
        if random {
            self.random_areas.insert(scene.to_owned());
        } else {
            self.scenes.insert(scene.to_owned());
        }
        self.resources.insert(resource.to_owned());
        self.authored.insert((resource.to_owned(), placement));
        self.instances += 1;
        self.destructible += usize::from(facts.destructible);
        self.moved += usize::from(facts.moved);
        self.build_scales.insert(build_scale);
        if let Some(placed) = placed {
            let across = placed.across_metres();
            if self
                .largest
                .is_none_or(|largest| across > largest.across_metres())
            {
                self.largest = Some(placed);
            }
            if self
                .smallest_across_metres
                .is_none_or(|small| across < small)
            {
                self.smallest_across_metres = Some(across);
            }
        }
        // Scenes are visited in name order and before the random areas, so
        // the first mission scene wins.
        if self.representative.is_none() {
            self.representative = Some((scene.to_owned(), build_scale));
        }
    }
}

/// The geometry facts of one decoded `POLY` resource.
#[must_use]
pub fn geometry_facts(mesh: &Mesh) -> (usize, usize, usize, usize, Option<Extent>) {
    let drawn: Vec<_> = mesh.drawn_blocks(0.0).collect();
    let triangles = drawn.iter().map(|block| block.triangles.len()).sum();
    let faces = drawn.iter().map(|block| block.faces.len()).sum();
    let parts = mesh.blocks.iter().filter(|b| b.linkage.is_some()).count();
    let extent = Extent::of(drawn.iter().flat_map(|block| {
        block
            .vertices
            .iter()
            .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)])
    }));
    (triangles, faces, mesh.triangle_count(), parts, extent)
}

/// Placements by node kind, over every `OBJ\0` in the archive's `BWD` group:
/// the plan's figures, recounted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthoredCounts {
    pub resources: usize,
    pub resources_with_placements: usize,
    pub placements: usize,
    /// By the kind as authored at `+0x0C`.
    pub by_authored_kind: BTreeMap<i16, usize>,
    /// By the kind after the clamp, counting only placements naming geometry.
    pub drawing_by_kind: BTreeMap<i16, usize>,
    /// The same, per resource (folded name), and whether the resource opens
    /// a block: a world speaks the block language, a chassis does not.
    pub drawing_by_resource: BTreeMap<String, (bool, BTreeMap<i16, usize>)>,
    /// Per world resource, `(placement index, geometry id, effective kind)`
    /// for each placement naming geometry, so the blocks of resources no
    /// scene reaches can be named.
    pub geometry_by_resource: BTreeMap<String, Vec<(usize, i16, i16)>>,
}

/// One mission scene's totals.
#[derive(Debug, Clone, Default)]
pub struct SceneSummary {
    pub scene: String,
    pub instances: BTreeMap<Role, usize>,
    pub triangles: BTreeMap<Role, usize>,
    pub blocks: BTreeSet<i16>,
    pub unresolved_geometry: usize,
}

/// The whole census.
#[derive(Debug, Clone, Default)]
pub struct Census {
    pub archive_sha256: String,
    pub authored: AuthoredCounts,
    pub scenes: Vec<SceneSummary>,
    pub blocks: BTreeMap<i16, BlockEntry>,
    /// Authored placements reached by at least one scene, by effective kind.
    pub reached_by_kind: BTreeMap<i16, usize>,
    /// The random areas, censused as a random contract draws them.
    pub random_areas: Vec<SceneSummary>,
    /// Authored placements only a random area reaches, by effective kind.
    pub random_by_kind: BTreeMap<i16, usize>,
    /// Authored placements naming geometry that no scene reaches, by
    /// resource and kind, with whether the resource is a world: the
    /// difference between the plan's figures and the reached ones.
    pub unreached: BTreeMap<String, (bool, BTreeMap<i16, usize>)>,
    /// Blocks placed only by resources no mission scene includes, by
    /// geometry id, with the placing resources and counts. Not in
    /// [`Census::blocks`]: no scene binds their images.
    pub unplaced_blocks: BTreeMap<i16, BTreeMap<String, usize>>,
    /// Their `POLY` symbols.
    pub unplaced_names: BTreeMap<i16, String>,
}

impl Census {
    /// The worklist: every block but the backdrop, the stubs and the empty
    /// ones, most-placed first — by mission scenes, then by random areas, then
    /// by instances, then by name.
    #[must_use]
    pub fn worklist(&self) -> Vec<&BlockEntry> {
        let mut list: Vec<&BlockEntry> = self
            .blocks
            .values()
            .filter(|block| !matches!(block.role(), Role::Backdrop | Role::Stub | Role::Empty))
            .collect();
        sort_worklist(&mut list);
        list
    }

    /// Blocks per role, and their instances and authored placements.
    #[must_use]
    pub fn by_role(&self) -> BTreeMap<Role, (usize, usize, usize)> {
        let mut out: BTreeMap<Role, (usize, usize, usize)> = BTreeMap::new();
        for block in self.blocks.values() {
            let entry = out.entry(block.role()).or_default();
            entry.0 += 1;
            entry.1 += block.instances;
            entry.2 += block.authored.len();
        }
        out
    }
}

/// The worklist order. See [`Census::worklist`].
pub fn sort_worklist(list: &mut [&BlockEntry]) {
    list.sort_by(|a, b| {
        b.scenes
            .len()
            .cmp(&a.scenes.len())
            .then(b.random_areas.len().cmp(&a.random_areas.len()))
            .then(b.instances.cmp(&a.instances))
            .then_with(|| a.name.cmp(&b.name))
            .then(a.geometry_id.cmp(&b.geometry_id))
    });
}

fn is_backdrop_name(block: &str) -> bool {
    BACKDROP_NAMES.iter().any(|prefix| {
        block
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    })
}

/// A decoded `POLY` resource and whether it names the backdrop.
#[derive(Debug, Clone)]
pub struct Geometry {
    pub mesh: Mesh,
    pub backdrop: bool,
    pub block_names: Vec<String>,
}

/// Every `POLY` resource the census touches, decoded once.
pub struct GeometryCache<'a> {
    archive: &'a [u8],
    by_id: HashMap<u16, prj_directory::PrjResourceEntry>,
    decoded: HashMap<u16, Option<Geometry>>,
    pub names: BTreeMap<i16, String>,
}

impl<'a> GeometryCache<'a> {
    #[must_use]
    pub fn new(archive: &'a [u8]) -> Self {
        let mut by_id = HashMap::new();
        let mut names = BTreeMap::new();
        if let Ok(group) = prj_directory::parse_group(archive, "POLY") {
            for symbol in &group.symbols {
                names
                    .entry(symbol.resource_id as i16)
                    .or_insert_with(|| symbol.name.clone());
            }
            by_id = group.resources.into_iter().map(|e| (e.id, e)).collect();
        }
        Self {
            archive,
            by_id,
            decoded: HashMap::new(),
            names,
        }
    }

    pub fn get(&mut self, id: i16) -> Option<&Geometry> {
        let key = u16::try_from(id).ok()?;
        let archive = self.archive;
        let by_id = &self.by_id;
        self.decoded
            .entry(key)
            .or_insert_with(|| {
                let entry = by_id.get(&key)?;
                let content = prj_directory::resource_content(archive, entry).ok()?;
                let resource = poly::parse(content).ok()?;
                Some(Geometry {
                    backdrop: resource.blocks.iter().any(|b| is_backdrop_name(&b.name)),
                    block_names: resource.blocks.iter().map(|b| b.name.clone()).collect(),
                    mesh: mesh::build(&resource, SCENE_BASIS),
                })
            })
            .as_ref()
    }

    /// The symbol a geometry identifier is named by.
    #[must_use]
    pub fn name(&self, id: i16) -> String {
        self.names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("poly-{id}"))
    }
}

/// `CEL` symbols by resource identifier.
#[must_use]
pub fn image_names(archive: &[u8]) -> BTreeMap<u16, String> {
    let mut names = BTreeMap::new();
    if let Ok(group) = prj_directory::parse_group(archive, face_images::IMAGE_GROUP) {
        for symbol in &group.symbols {
            names
                .entry(symbol.resource_id)
                .or_insert_with(|| symbol.name.clone());
        }
    }
    names
}

/// Recount the plan's per-kind figures over every `BWD` resource.
#[must_use]
pub fn authored_counts(resources: &BTreeMap<String, Vec<u8>>) -> AuthoredCounts {
    let mut counts = AuthoredCounts {
        resources: resources.len(),
        ..AuthoredCounts::default()
    };
    for (name, content) in resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolution = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        if resolution.placements.is_empty() {
            continue;
        }
        counts.resources_with_placements += 1;
        for placement in &resolution.placements {
            counts.placements += 1;
            *counts
                .by_authored_kind
                .entry(placement.record.authored_node_kind)
                .or_default() += 1;
            if placement.record.geometry_id > 0 {
                *counts
                    .drawing_by_kind
                    .entry(placement.node_kind)
                    .or_default() += 1;
                let resource = counts
                    .drawing_by_resource
                    .entry(name.clone())
                    .or_insert_with(|| (!resolution.blocks.is_empty(), BTreeMap::new()));
                *resource.1.entry(placement.node_kind).or_default() += 1;
                if !resolution.blocks.is_empty() {
                    counts
                        .geometry_by_resource
                        .entry(name.clone())
                        .or_default()
                        .push((
                            placement.index,
                            placement.record.geometry_id,
                            placement.node_kind,
                        ));
                }
            }
        }
    }
    counts
}

/// What one scene hands the renderer: its bindings and the placed instances,
/// with their roles. Built by [`census_scene`], consumed by the renders.
pub struct SceneWorld {
    pub scene: String,
    pub bindings: ImageBindings,
    /// `(geometry id, role, instance)` for every placed instance.
    pub instances: Vec<(i16, Role, scene::SceneInstance)>,
}

/// The planet a random area's images are bound through.
///
/// A random contract's world includes one `<environment>plt1` resource, chosen
/// per contract from the shell's catalog, and then its areas
/// (`mercs_campaign::random_contract::generate`). The planet authors the image
/// registry the areas' faces resolve through, so an area has no images of its
/// own. `bet1plt1` is the one the install's loose `RMG/randwld1.bwd` names;
/// another contract's planet can bind other images to the same faces.
pub const RANDOM_PLANET: &str = "bet1plt1";

/// The label a random area is censused under, beside the mission scenes.
#[must_use]
pub fn random_label(area: &str) -> String {
    format!("random:{area}")
}

/// Census one mission scene into `census`, returning what it placed for the
/// renders.
pub fn census_scene(
    archive: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    scene_name: &str,
    geometry: &mut GeometryCache,
    images: &BTreeMap<u16, String>,
    census: &mut Census,
    reached: &mut BTreeSet<(String, usize, i16)>,
) -> SceneWorld {
    let closure = assembly::closure_of(resources, scene_name);
    census_closure(
        archive, scene_name, &closure, &closure, false, geometry, images, census, reached,
    )
}

/// Census one random-contract area (`mercs_campaign::random_contract::AREAS`)
/// as a random contract draws it: its own closure placed, its images bound
/// through [`RANDOM_PLANET`].
pub fn census_random_area(
    archive: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    area: &str,
    geometry: &mut GeometryCache,
    images: &BTreeMap<u16, String>,
    census: &mut Census,
    reached: &mut BTreeSet<(String, usize, i16)>,
) -> SceneWorld {
    let placed = assembly::closure_of(resources, area);
    let mut registry = assembly::closure_of(resources, RANDOM_PLANET);
    registry.extend(placed.iter().cloned());
    census_closure(
        archive,
        &random_label(area),
        &placed,
        &registry,
        true,
        geometry,
        images,
        census,
        reached,
    )
}

/// Census one closure's placements, its faces bound through
/// `registry_closure`'s registry. `random` files it with the random areas
/// rather than the mission scenes.
#[allow(clippy::too_many_arguments)]
fn census_closure(
    archive: &[u8],
    scene_name: &str,
    closure: &[(String, Vec<u8>)],
    registry_closure: &[(String, Vec<u8>)],
    random: bool,
    geometry: &mut GeometryCache,
    images: &BTreeMap<u16, String>,
    census: &mut Census,
    reached: &mut BTreeSet<(String, usize, i16)>,
) -> SceneWorld {
    let registry = face_images::registry_from_closure(registry_closure);
    let bindings = face_images::bind(archive, &registry);
    let mut keys_by_slot: HashMap<usize, String> = HashMap::new();
    let mut summary = SceneSummary {
        scene: scene_name.to_owned(),
        ..SceneSummary::default()
    };
    let mut world = SceneWorld {
        scene: scene_name.to_owned(),
        bindings: bindings.clone(),
        instances: Vec::new(),
    };
    let mut imaged: BTreeSet<i16> = BTreeSet::new();

    for (resolved, (_, bytes)) in scene::resolve_closure(closure).iter().zip(closure) {
        let Some(resolution) = resolved.resolution.as_ref() else {
            continue;
        };
        // The language test `mercs_app::world::assemble` makes: a resource
        // with no block scope is not a world.
        if resolution.blocks.is_empty() {
            continue;
        }
        let folded = resolved.name.to_ascii_lowercase();
        let records = bwd::parse(bytes)
            .ok()
            .and_then(|file| bwd::static_object_records(bytes, &file).ok())
            .unwrap_or_default();
        let stubs: BTreeSet<i16> = records
            .iter()
            .filter(|r| r.secondary_placement_key >= 0)
            .map(|r| r.secondary_placement_key)
            .collect();
        let primaries: BTreeSet<i16> = records.iter().map(|r| r.placement_key).collect();
        let record_names: HashMap<i16, String> = records
            .iter()
            .filter(|r| !r.name.trim().is_empty())
            .map(|r| (r.placement_key, r.name.trim().to_owned()))
            .collect();
        let parents: Vec<Option<usize>> = resolution
            .placements
            .iter()
            .map(|p| match p.space {
                PlacementSpace::ParentInstance { placement } => Some(placement),
                _ => None,
            })
            .collect();
        let keys: Vec<i16> = resolution
            .placements
            .iter()
            .map(|p| p.record.authored_instance_key)
            .collect();
        let destroyed = beneath_stubs(&parents, &keys, &stubs);
        let tasked: BTreeSet<usize> = resolved.path_tasks.iter().map(|t| t.placement).collect();
        let moved = moved_by_tasks(&parents, &tasked);

        let assembled = scene::assemble(resolution, SCENE_BASIS, |id| {
            geometry.get(id).map(|g| g.mesh.clone())
        });
        summary.unresolved_geometry += assembled.unresolved_geometry();
        // **The backdrop is a resource-level decision**, as the world
        // assembler makes it: any backdrop block marks the whole resource.
        let backdrop = assembled
            .instances
            .iter()
            .any(|i| geometry.get(i.geometry_id).is_some_and(|g| g.backdrop));

        for instance in assembled.instances {
            let Some(placement) = resolution.placements.get(instance.placement) else {
                continue;
            };
            let id = instance.geometry_id;
            let facts = PlacementFacts {
                node_kind: placement.node_kind,
                category: u8::try_from(placement.record.flags & 0xF0).unwrap_or(0),
                backdrop,
                stub: stubs.contains(&placement.record.authored_instance_key),
                destroyed: destroyed[instance.placement],
                destructible: primaries.contains(&placement.record.authored_instance_key),
                moved: moved[instance.placement],
            };
            let role = role_of(&facts);
            let placed = Extent::of(
                instance
                    .vertices
                    .iter()
                    .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)]),
            );
            reached.insert((folded.clone(), instance.placement, placement.node_kind));
            *summary.instances.entry(role).or_default() += 1;
            *summary.triangles.entry(role).or_default() += instance.triangles.len();
            summary.blocks.insert(id);

            let entry = census.blocks.entry(id).or_insert_with(|| {
                let mut entry = BlockEntry {
                    geometry_id: id,
                    name: geometry.name(id),
                    ..BlockEntry::default()
                };
                if let Some(decoded) = geometry.get(id) {
                    let (triangles, faces, all, parts, extent) = geometry_facts(&decoded.mesh);
                    entry.triangles = triangles;
                    entry.faces = faces;
                    entry.all_triangles = all;
                    entry.parts = parts;
                    entry.model_extent = extent;
                    entry.chain_entries = decoded.mesh.chain_entries();
                    entry.block_names.clone_from(&decoded.block_names);
                }
                entry
            });
            entry.observe(
                scene_name,
                random,
                &folded,
                instance.placement,
                &facts,
                placement.record.build_scale,
                placed,
            );
            if let Some(name) = record_names.get(&placement.record.authored_instance_key) {
                *entry.display_names.entry(name.clone()).or_default() += 1;
            }

            // The block's images in this scene, once per scene.
            if imaged.insert(id)
                && let Some(decoded) = geometry.get(id)
            {
                let first_scene = entry.image_sets.is_empty();
                let mut set = BTreeSet::new();
                let mut untextured = 0;
                let mut unbound = 0;
                for block in decoded.mesh.drawn_blocks(0.0) {
                    for face in &block.faces {
                        match bindings.resolve(face.surface_word) {
                            Ok(slot) => {
                                let bound = &bindings.images()[slot];
                                set.insert(bound.image_id);
                                let image = entry.images.entry(bound.image_id).or_default();
                                if image.name.is_none() {
                                    image.name = images.get(&bound.image_id).cloned();
                                    image.width = bound.decoded.image.width;
                                    image.height = bound.decoded.image.height;
                                }
                                if first_scene {
                                    image.faces += 1;
                                }
                                let key = keys_by_slot.entry(slot).or_insert_with(|| {
                                    let pixels = &bound.decoded.image;
                                    pixel_key(pixels.width, pixels.height, &pixels.pixels)
                                });
                                image.keys.insert(key.clone());
                            }
                            Err(face_images::Unbound::UntexturedClass) => untextured += 1,
                            Err(_) => unbound += 1,
                        }
                    }
                }
                if first_scene {
                    entry.untextured_faces = untextured;
                    entry.unbound_faces = unbound;
                }
                entry.image_sets.insert(set.into_iter().collect());
            }
            world.instances.push((id, role, instance));
        }
    }
    if random {
        census.random_areas.push(summary);
    } else {
        census.scenes.push(summary);
    }
    world
}

/// Close the census once every scene and random area has been visited.
/// `reached` holds what the mission scenes placed and `random` what the
/// random areas did; a placement both reach counts as the scenes'.
pub fn finish(
    census: &mut Census,
    reached: &BTreeSet<(String, usize, i16)>,
    random: &BTreeSet<(String, usize, i16)>,
) {
    census.reached_by_kind.clear();
    census.random_by_kind.clear();
    let mut by_resource: BTreeMap<&str, BTreeMap<i16, usize>> = BTreeMap::new();
    for (resource, _, kind) in reached {
        *census.reached_by_kind.entry(*kind).or_default() += 1;
        *by_resource
            .entry(resource.as_str())
            .or_default()
            .entry(*kind)
            .or_default() += 1;
    }
    for entry @ (resource, _, kind) in random {
        if reached.contains(entry) {
            continue;
        }
        *census.random_by_kind.entry(*kind).or_default() += 1;
        *by_resource
            .entry(resource.as_str())
            .or_default()
            .entry(*kind)
            .or_default() += 1;
    }
    census.unreached = unreached(&census.authored.drawing_by_resource, &by_resource);
    // Name the blocks of the resources nothing reaches. Only world
    // resources: a chassis's placements are its own business.
    let reached_pairs: BTreeSet<(&str, usize)> = reached
        .iter()
        .chain(random)
        .map(|(r, index, _)| (r.as_str(), *index))
        .collect();
    for (resource, placements) in &census.authored.geometry_by_resource {
        for (index, id, _) in placements {
            if reached_pairs.contains(&(resource.as_str(), *index)) {
                continue;
            }
            if let Some(entry) = census.blocks.get_mut(id) {
                *entry
                    .unreached_placements
                    .entry(resource.clone())
                    .or_default() += 1;
            } else {
                *census
                    .unplaced_blocks
                    .entry(*id)
                    .or_default()
                    .entry(resource.clone())
                    .or_default() += 1;
            }
        }
    }
}

/// Per resource, the authored placements no scene reached.
#[must_use]
pub fn unreached(
    authored: &BTreeMap<String, (bool, BTreeMap<i16, usize>)>,
    reached: &BTreeMap<&str, BTreeMap<i16, usize>>,
) -> BTreeMap<String, (bool, BTreeMap<i16, usize>)> {
    let mut out = BTreeMap::new();
    for (resource, (world, kinds)) in authored {
        let mut missing = BTreeMap::new();
        for (kind, count) in kinds {
            let seen = reached
                .get(resource.as_str())
                .and_then(|k| k.get(kind))
                .copied()
                .unwrap_or(0);
            if *count > seen {
                missing.insert(*kind, count - seen);
            }
        }
        if !missing.is_empty() {
            out.insert(resource.clone(), (*world, missing));
        }
    }
    out
}

/// Quote a CSV field when it needs it.
#[must_use]
pub fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn metres_text(extent: Option<Extent>) -> String {
    extent.map_or_else(String::new, |extent| {
        let [x, y, z] = extent.metres();
        format!("{x:.1}x{y:.1}x{z:.1}")
    })
}

fn histogram<K: std::fmt::Display>(counts: &BTreeMap<K, usize>) -> String {
    counts
        .iter()
        .map(|(key, count)| format!("{key}:{count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// One row per block, every column the census has.
#[must_use]
pub fn blocks_csv(census: &Census) -> String {
    let mut out = String::from(
        "rank,geometry_id,name,group,scenes,random_areas,instances,authored_placements,resources,\
         triangles,faces,all_triangles,chain_entries,parts,model_extent_m,largest_placed_m,\
         largest_across_m,smallest_across_m,collision,kinds,roles,categories,destructible,moved,\
         build_scales,images,image_count,images_vary_by_scene,untextured_faces,unbound_faces,\
         unreached_placements,block_names,render\n",
    );
    let order = census.worklist();
    let rest: Vec<&BlockEntry> = census
        .blocks
        .values()
        .filter(|b| matches!(b.role(), Role::Backdrop | Role::Stub | Role::Empty))
        .collect();
    for (rank, block) in order.iter().chain(rest.iter()).enumerate() {
        let roles: BTreeMap<&str, usize> = block
            .roles
            .iter()
            .map(|(role, count)| (role.as_str(), *count))
            .collect();
        let categories: BTreeMap<String, usize> = block
            .categories
            .iter()
            .map(|(c, n)| (format!("{c:#04x}"), *n))
            .collect();
        let scales = block
            .build_scales
            .iter()
            .map(|s| format!("{}/{}/{}", s[0], s[1], s[2]))
            .collect::<Vec<_>>()
            .join(" ");
        let images = block
            .images
            .iter()
            .map(|(id, image)| {
                format!(
                    "{}#{id}",
                    image.name.as_deref().unwrap_or("?").to_ascii_lowercase()
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let fields = [
            if rank < order.len() {
                (rank + 1).to_string()
            } else {
                String::new()
            },
            block.geometry_id.to_string(),
            block.name.clone(),
            block.role().as_str().to_owned(),
            block.scenes.len().to_string(),
            block.random_areas.len().to_string(),
            block.instances.to_string(),
            block.authored.len().to_string(),
            block.resources.len().to_string(),
            block.triangles.to_string(),
            block.faces.to_string(),
            block.all_triangles.to_string(),
            block.chain_entries.to_string(),
            block.parts.to_string(),
            metres_text(block.model_extent),
            metres_text(block.largest),
            block
                .largest
                .map_or_else(String::new, |e| format!("{:.1}", e.across_metres())),
            block
                .smallest_across_metres
                .map_or_else(String::new, |m| format!("{m:.1}")),
            block.collision(),
            histogram(&block.kinds),
            histogram(&roles),
            histogram(&categories),
            block.destructible.to_string(),
            block.moved.to_string(),
            scales,
            images,
            block.images.len().to_string(),
            (block.image_sets.len() > 1).to_string(),
            block.untextured_faces.to_string(),
            block.unbound_faces.to_string(),
            histogram(&block.unreached_placements),
            block.block_names.join(" "),
            render_path(block),
        ];
        let line: Vec<String> = fields.iter().map(|f| csv_field(f)).collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

/// The committed worklist: names and counts only.
#[must_use]
pub fn worklist_csv(census: &Census) -> String {
    let mut out = String::from("rank,name,group,scenes,random_areas,instances,triangles\n");
    for (rank, block) in census.worklist().iter().enumerate() {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{}",
            rank + 1,
            csv_field(&block.name.to_ascii_lowercase()),
            block.role().as_str(),
            block.scenes.len(),
            block.random_areas.len(),
            block.instances,
            block.triangles
        );
    }
    out
}

/// Every image a group's blocks bind, once: the `CEL`, its size and keys,
/// how many of the group's blocks and faces bind it, and the scenes and
/// random areas those blocks are placed in. Ground classes (stream G's G1)
/// start from the terrain sheets' list.
#[must_use]
pub fn images_csv(census: &Census, role: Role) -> String {
    struct Use<'a> {
        image: &'a BoundImage,
        blocks: BTreeSet<&'a str>,
        faces: usize,
        scenes: BTreeSet<&'a str>,
        areas: BTreeSet<&'a str>,
    }
    let mut uses: BTreeMap<u16, Use> = BTreeMap::new();
    for block in census.blocks.values().filter(|b| b.role() == role) {
        for (id, image) in &block.images {
            let entry = uses.entry(*id).or_insert_with(|| Use {
                image,
                blocks: BTreeSet::new(),
                faces: 0,
                scenes: BTreeSet::new(),
                areas: BTreeSet::new(),
            });
            entry.blocks.insert(block.name.as_str());
            entry.faces += image.faces;
            entry.scenes.extend(block.scenes.iter().map(String::as_str));
            entry
                .areas
                .extend(block.random_areas.iter().map(String::as_str));
        }
    }
    let mut rows: Vec<(&u16, &Use)> = uses.iter().collect();
    rows.sort_by(|a, b| {
        b.1.scenes
            .len()
            .cmp(&a.1.scenes.len())
            .then(b.1.blocks.len().cmp(&a.1.blocks.len()))
            .then(a.0.cmp(b.0))
    });
    let mut out = String::from(
        "cel_id,cel_name,width,height,pixel_keys,blocks,faces,scenes,random_areas,block_names,scene_names\n",
    );
    for (id, entry) in rows {
        let fields = [
            id.to_string(),
            entry
                .image
                .name
                .clone()
                .unwrap_or_default()
                .to_ascii_lowercase(),
            entry.image.width.to_string(),
            entry.image.height.to_string(),
            entry
                .image
                .keys
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
            entry.blocks.len().to_string(),
            entry.faces.to_string(),
            entry.scenes.len().to_string(),
            entry.areas.len().to_string(),
            entry
                .blocks
                .iter()
                .map(|n| n.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(" "),
            entry
                .scenes
                .iter()
                .chain(&entry.areas)
                .copied()
                .collect::<Vec<_>>()
                .join(" "),
        ];
        let line: Vec<String> = fields.iter().map(|f| csv_field(f)).collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

/// One row per scene.
#[must_use]
pub fn scenes_csv(census: &Census) -> String {
    let mut out = String::from("scene,blocks,unresolved_geometry");
    for role in Role::ALL {
        let _ = write!(
            out,
            ",{}_instances,{}_triangles",
            role.as_str(),
            role.as_str()
        );
    }
    out.push('\n');
    for scene in census.scenes.iter().chain(&census.random_areas) {
        let _ = write!(
            out,
            "{},{},{}",
            scene.scene,
            scene.blocks.len(),
            scene.unresolved_geometry
        );
        for role in Role::ALL {
            let _ = write!(
                out,
                ",{},{}",
                scene.instances.get(&role).copied().unwrap_or(0),
                scene.triangles.get(&role).copied().unwrap_or(0)
            );
        }
        out.push('\n');
    }
    out
}

/// Where a block's contact render is written, relative to the run folder.
#[must_use]
pub fn render_path(block: &BlockEntry) -> String {
    format!(
        "blocks/{}/{:04}-{}.png",
        block.role().as_str(),
        block.geometry_id,
        file_safe(&block.name)
    )
}

/// A name made safe for a file name on every platform the share serves.
#[must_use]
pub fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The census as JSON, for the agents that read it rather than a person.
#[must_use]
pub fn census_json(census: &Census) -> serde_json::Value {
    use serde_json::json;
    let kinds = |map: &BTreeMap<i16, usize>| -> serde_json::Map<String, serde_json::Value> {
        map.iter()
            .map(|(kind, count)| (kind.to_string(), json!(count)))
            .collect()
    };
    let blocks: Vec<serde_json::Value> = census
        .blocks
        .values()
        .map(|block| {
            json!({
                "geometry_id": block.geometry_id,
                "name": block.name,
                "group": block.role().as_str(),
                "block_names": block.block_names,
                "triangles": block.triangles,
                "faces": block.faces,
                "all_triangles": block.all_triangles,
                "chain_entries": block.chain_entries,
                "parts": block.parts,
                "model_extent_units": block.model_extent.map(|e| json!({"min": e.min, "max": e.max})),
                "largest_placed_units": block.largest.map(|e| json!({"min": e.min, "max": e.max})),
                "largest_across_m": block.largest.map(|e| e.across_metres()),
                "smallest_across_m": block.smallest_across_metres,
                "collision": block.collision(),
                "kinds": kinds(&block.kinds),
                "roles": block.roles.iter().map(|(r, n)| (r.as_str().to_owned(), json!(n))).collect::<serde_json::Map<_, _>>(),
                "categories": block.categories.iter().map(|(c, n)| (format!("{c:#04x}"), json!(n))).collect::<serde_json::Map<_, _>>(),
                "scenes": block.scenes,
                "random_areas": block.random_areas,
                "resources": block.resources,
                "authored_placements": block.authored.len(),
                "instances": block.instances,
                "destructible": block.destructible,
                "moved": block.moved,
                "build_scales": block.build_scales,
                "images": block.images.iter().map(|(id, image)| json!({
                    "cel_id": id,
                    "cel_name": image.name,
                    "width": image.width,
                    "height": image.height,
                    "faces": image.faces,
                    "pixel_keys": image.keys,
                })).collect::<Vec<_>>(),
                "images_vary_by_scene": block.image_sets.len() > 1,
                "untextured_faces": block.untextured_faces,
                "unbound_faces": block.unbound_faces,
                "unreached_placements": block.unreached_placements,
                "render": render_path(block),
                "render_scene": block.representative.as_ref().map(|r| &r.0),
                "render_build_scale": block.representative.as_ref().map(|r| r.1),
            })
        })
        .collect();
    let groups: serde_json::Map<String, serde_json::Value> = census
        .by_role()
        .into_iter()
        .map(|(role, (blocks, instances, authored))| {
            (
                role.as_str().to_owned(),
                json!({"blocks": blocks, "instances": instances, "authored_placements": authored}),
            )
        })
        .collect();
    json!({
        "schema": "mercs-remake-world-census/1",
        "archive_sha256": census.archive_sha256,
        "units_per_metre": UNITS_PER_METRE,
        "pixel_key": "stream T's texture key: sha256(\"OpenMercs texture key v1\\0\", width u16 LE, height u16 LE, RGBA rows from the top), hex",
        "authored": {
            "bwd_resources": census.authored.resources,
            "resources_with_placements": census.authored.resources_with_placements,
            "placements": census.authored.placements,
            "by_authored_kind": kinds(&census.authored.by_authored_kind),
            "drawing_by_effective_kind": kinds(&census.authored.drawing_by_kind),
        },
        "reached_by_effective_kind": kinds(&census.reached_by_kind),
        "random_only_by_effective_kind": kinds(&census.random_by_kind),
        "random_planet": RANDOM_PLANET,
        "random_areas": census.random_areas.len(),
        "unreached_by_resource": census.unreached.iter().map(|(resource, (world, missing))| {
            (resource.clone(), json!({"world": world, "kinds": kinds(missing)}))
        }).collect::<serde_json::Map<_, _>>(),
        "unplaced_blocks": census.unplaced_blocks.iter().map(|(id, resources)| json!({
            "geometry_id": id,
            "name": census.unplaced_names.get(id),
            "resources": resources,
        })).collect::<Vec<_>>(),
        "scenes": census.scenes.len(),
        "groups": groups,
        "blocks": blocks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(kind: i16) -> PlacementFacts {
        PlacementFacts {
            node_kind: kind,
            ..PlacementFacts::default()
        }
    }

    /// Every node kind the archive authors lands in the group the plan names
    /// for it, and the two the collider dispatch has no test for land apart.
    #[test]
    fn node_kinds_group_as_the_plan_names_them() {
        assert_eq!(role_of(&facts(5)), Role::TerrainSheet);
        assert_eq!(role_of(&facts(0)), Role::Structure);
        assert_eq!(role_of(&facts(1)), Role::Structure);
        assert_eq!(role_of(&facts(2)), Role::FaceSet);
        assert_eq!(role_of(&facts(7)), Role::FaceSet);
        assert_eq!(role_of(&facts(4)), Role::Decoration);
        assert_eq!(role_of(&facts(3)), Role::Other);
        assert_eq!(role_of(&facts(6)), Role::Other);
    }

    /// The structural roles outrank the kind, in the module table's order: a
    /// wreck is a destroyed form whatever kind it is placed as, and the sky
    /// is the backdrop even where it is also a stub.
    #[test]
    fn structural_roles_outrank_the_kind() {
        let wreck = PlacementFacts {
            destroyed: true,
            ..facts(0)
        };
        assert_eq!(role_of(&wreck), Role::Destroyed);
        let stub = PlacementFacts {
            stub: true,
            destroyed: true,
            ..facts(4)
        };
        assert_eq!(role_of(&stub), Role::Stub);
        let sky = PlacementFacts {
            backdrop: true,
            stub: true,
            ..facts(5)
        };
        assert_eq!(role_of(&sky), Role::Backdrop);
        let hidden = PlacementFacts {
            category: HIDDEN_CATEGORY,
            ..facts(5)
        };
        assert_eq!(role_of(&hidden), Role::Hidden);
        // Another category is only a category.
        let far = PlacementFacts {
            category: 0x90,
            ..facts(5)
        };
        assert_eq!(role_of(&far), Role::TerrainSheet);
    }

    /// The collider follows the kind, and a block placed as two kinds
    /// reports both.
    #[test]
    fn collision_names_every_collider_a_block_is_placed_with() {
        assert_eq!(collider_of(0), "box");
        assert_eq!(collider_of(1), "box");
        assert_eq!(collider_of(5), "sheet-triangles");
        assert_eq!(collider_of(7), "face-triangles");
        assert_eq!(collider_of(4), "none");
        let mut block = BlockEntry::default();
        block.kinds.insert(0, 3);
        block.kinds.insert(4, 1);
        assert_eq!(block.collision(), "box+none");
    }

    /// A wreck two nodes below its stub is beneath it; the stub itself, its
    /// siblings and an unparented placement are not; and a cycle in a
    /// malformed parent table ends.
    #[test]
    fn destroyed_forms_are_found_through_the_whole_ancestor_chain() {
        // 0: building, 1: stub, 2: wreck root under the stub, 3: wreck part
        // under 2, 4: unrelated, 5 and 6: a cycle.
        let parents = [None, Some(0), Some(1), Some(2), None, Some(6), Some(5)];
        let keys = [10, 11, 12, 13, 14, 15, 16];
        let stubs: BTreeSet<i16> = [11].into_iter().collect();
        assert_eq!(
            beneath_stubs(&parents, &keys, &stubs),
            vec![false, false, true, true, false, false, false]
        );
    }

    /// A task moves its placement and everything hanging from it.
    #[test]
    fn a_task_moves_its_subtree() {
        let parents = [None, Some(0), Some(1), None];
        let tasked: BTreeSet<usize> = [1].into_iter().collect();
        assert_eq!(
            moved_by_tasks(&parents, &tasked),
            vec![false, true, true, false]
        );
    }

    /// The key is over the dimensions as well as the bytes: the same bytes at
    /// another shape are another image.
    #[test]
    fn the_pixel_key_covers_the_shape() {
        let bytes = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let wide = pixel_key(2, 1, &bytes);
        let tall = pixel_key(1, 2, &bytes);
        assert_ne!(wide, tall);
        assert_eq!(wide, pixel_key(2, 1, &bytes));
        assert_eq!(wide.len(), 64);
    }

    /// The value `mercs_texgen::key` pins, from Python's
    /// `hashlib.sha256(b"OpenMercs texture key v1\0" + bytes([2, 0, 1, 0,
    /// 255, 0, 0, 255, 0, 0, 255, 0])).hexdigest()`: a join between this
    /// census and T's holds only while the two agree.
    #[test]
    fn the_pixel_key_is_stream_ts_key() {
        let two_texels = [255u8, 0, 0, 255, 0, 0, 255, 0];
        assert_eq!(
            pixel_key(2, 1, &two_texels),
            "d90a9a4a209a6af5dbb6a55763fd80faca461dc168503d355ccf757fd7f637f8"
        );
    }

    fn observed(name: &str, scenes: &[&str], instances_each: usize) -> BlockEntry {
        let mut block = BlockEntry {
            name: name.to_owned(),
            ..BlockEntry::default()
        };
        for scene in scenes {
            for index in 0..instances_each {
                block.observe(scene, false, "res", index, &facts(0), [1, 1, 1], None);
            }
        }
        block
    }

    /// Most scenes first, then most random areas, then most instances, then
    /// the name.
    #[test]
    fn the_worklist_orders_by_scenes_then_areas_then_instances_then_name() {
        let a = observed("wide", &["s1", "s2", "s3"], 1);
        let b = observed("busy", &["s1"], 9);
        let c = observed("alpha", &["s1"], 2);
        let d = observed("beta", &["s1"], 2);
        let mut e = observed("random", &["s1"], 1);
        e.observe("random:mesa1", true, "mesa1", 0, &facts(5), [1, 1, 1], None);
        let mut list = vec![&d, &b, &c, &a, &e];
        sort_worklist(&mut list);
        let names: Vec<&str> = list.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["wide", "random", "busy", "alpha", "beta"]);
    }

    /// A random area is not a mission scene, and a random area's placement
    /// never takes the render from a mission scene.
    #[test]
    fn random_areas_are_kept_apart_from_scenes() {
        let mut block = BlockEntry::default();
        block.observe("s1", false, "r", 0, &facts(5), [1, 1, 1], None);
        block.observe("random:mesa1", true, "mesa1", 0, &facts(5), [2, 2, 2], None);
        assert_eq!(block.scenes.len(), 1);
        assert_eq!(block.random_areas.len(), 1);
        assert_eq!(block.representative, Some(("s1".to_owned(), [1, 1, 1])));
    }

    /// Instances count every scene; authored placements count each
    /// `(resource, placement)` once, which is what reconciles with the plan.
    #[test]
    fn instances_and_authored_placements_are_counted_apart() {
        let block = observed("shared", &["s1", "s2", "s3"], 2);
        assert_eq!(block.instances, 6);
        assert_eq!(block.authored.len(), 2);
        assert_eq!(block.scenes.len(), 3);
        assert_eq!(
            block.representative.as_ref().map(|r| r.0.as_str()),
            Some("s1")
        );
    }

    /// A block takes the role most of its instances have.
    #[test]
    fn a_block_takes_its_majority_role() {
        let mut block = BlockEntry {
            triangles: 2,
            ..BlockEntry::default()
        };
        block.observe("s", false, "r", 0, &facts(5), [1, 1, 1], None);
        block.observe("s", false, "r", 1, &facts(4), [1, 1, 1], None);
        block.observe("s", false, "r", 2, &facts(4), [1, 1, 1], None);
        assert_eq!(block.role(), Role::Decoration);
    }

    /// The largest placement is kept by its horizontal side, in metres.
    #[test]
    fn the_largest_placement_is_kept_by_its_horizontal_side() {
        let mut block = BlockEntry::default();
        let small = Extent::of([[0.0, 0.0, 0.0], [100.0, 5_000.0, 100.0]]);
        let large = Extent::of([[0.0, 0.0, 0.0], [10_000_000.0, 10.0, 200.0]]);
        block.observe("s", false, "r", 0, &facts(5), [1, 1, 1], small);
        block.observe("s", false, "r", 1, &facts(5), [1, 1, 1], large);
        assert_eq!(block.largest, large);
        assert!((block.largest.unwrap().across_metres() - 100_000.0).abs() < 1e-6);
        assert_eq!(block.smallest_across_metres, Some(1.0));
    }

    /// A block with no triangle is empty whatever its placements are, and
    /// stays off the worklist.
    #[test]
    fn a_block_with_no_triangle_is_empty_and_off_the_worklist() {
        let mut census = Census::default();
        let mut marker = observed("dummy", &["s1", "s2"], 3);
        marker.geometry_id = 1;
        let mut wall = observed("wall", &["s1"], 1);
        wall.geometry_id = 2;
        wall.triangles = 12;
        census.blocks.insert(1, marker);
        census.blocks.insert(2, wall);
        assert_eq!(census.blocks[&1].role(), Role::Empty);
        let names: Vec<&str> = census.worklist().iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["wall"]);
    }

    /// What no scene reaches is the authored count less the reached one, per
    /// resource and kind; a resource reached in full is not listed.
    #[test]
    fn unreached_placements_are_the_authored_less_the_reached() {
        let authored: BTreeMap<String, (bool, BTreeMap<i16, usize>)> = [
            ("full".to_owned(), (true, [(5, 2)].into_iter().collect())),
            (
                "part".to_owned(),
                (true, [(5, 3), (0, 1)].into_iter().collect()),
            ),
            ("none".to_owned(), (false, [(4, 7)].into_iter().collect())),
        ]
        .into_iter()
        .collect();
        let reached: BTreeMap<&str, BTreeMap<i16, usize>> = [
            ("full", [(5, 2)].into_iter().collect()),
            ("part", [(5, 1), (0, 1)].into_iter().collect()),
        ]
        .into_iter()
        .collect();
        let missing = unreached(&authored, &reached);
        assert_eq!(missing.len(), 2);
        assert_eq!(missing["part"].1, [(5, 2)].into_iter().collect());
        assert_eq!(missing["none"], (false, [(4, 7)].into_iter().collect()));
    }

    /// An image two terrain sheets bind is one row naming both, and a
    /// structure's image is not on the terrain list.
    #[test]
    fn the_image_list_joins_blocks_by_image() {
        let mut census = Census::default();
        for (id, name, kind, cel) in [
            (1, "sheet-a", 5, 40u16),
            (2, "sheet-b", 5, 40),
            (3, "wall", 0, 41),
        ] {
            let mut block = BlockEntry {
                geometry_id: id,
                name: name.to_owned(),
                triangles: 2,
                ..BlockEntry::default()
            };
            block.observe("s1", false, "r", 0, &facts(kind), [1, 1, 1], None);
            block.images.insert(
                cel,
                BoundImage {
                    name: Some(format!("CEL{cel}")),
                    faces: 2,
                    ..BoundImage::default()
                },
            );
            census.blocks.insert(id, block);
        }
        let csv = images_csv(&census, Role::TerrainSheet);
        let rows: Vec<&str> = csv.lines().skip(1).collect();
        assert_eq!(rows.len(), 1, "{csv}");
        assert!(rows[0].starts_with("40,cel40,"), "{}", rows[0]);
        assert!(
            rows[0].contains(",2,4,1,0,sheet-a sheet-b,s1"),
            "{}",
            rows[0]
        );
    }

    #[test]
    fn csv_fields_are_quoted_only_when_they_must_be() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_safe("S_AFENCJ"), "s_afencj");
        assert_eq!(file_safe("a/b:c"), "a_b_c");
    }

    /// The backdrop prefixes match without regard to case, and only as
    /// prefixes.
    #[test]
    fn backdrop_names_match_as_prefixes() {
        assert!(is_backdrop_name("TL1SKYDM"));
        assert!(is_backdrop_name("tl1stard"));
        assert!(!is_backdrop_name("tl1sigca"));
        assert!(!is_backdrop_name("xtl1skyd"));
    }
}
