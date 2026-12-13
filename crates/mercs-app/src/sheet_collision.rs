//! **The remade terrain sheets' collision, under the ground relief rule**
//! (task W5 of the Enhanced world plan; [ADR 0049](../../../docs/decisions/0049-world-assets-remade.md),
//! section 7).
//!
//! A carved sheet (W3s) lies on or behind its original's surface, up to
//! 21.7 m behind it on `sig2scn1`'s canyon walls. Drawn over the original's
//! collision it shows a gully a shot cannot reach and a slope a Mech stands
//! a few metres above. Under the ground relief rule (G3's
//! `Rules::ground_relief`, which already changes the ground), the sheet's
//! own triangles take the original's place in the two things a kind-5 sheet
//! is to the simulation:
//!
//! - **the support**: the original placement's triangles out of the
//!   support polygons, the remade ones in;
//! - **the scenery**: the original placement's one kind-5 target becomes
//!   the remade sheet's triangles in chunks, each a kind-5 target with its
//!   own box and sphere and contributing support, so a shot, a ray and an
//!   AI probe test only the chunks they come near. The first chunk takes the
//!   original target's place, so every index the world installed keeps its
//!   meaning; the rest follow the world's targets.
//!
//! **Nothing changes inside `mercs-sim`**: the triangles arrive as ordinary
//! polygons, as G3's relief tiles do. **Nothing here reads a package**: the
//! caller hands over each sheet's triangles in its blocks' own archive
//! units ([`SheetTriangles`]), the client from the packages it found or a
//! replay pinned. This module pairs them with the archive by `POLY` name and
//! [`mercs_assets::geometry_key`], proves each placement against the
//! world's own triangles, places the remade ones by the same arithmetic,
//! and installs them.
//!
//! **What stays the original's**: the relief's masks, built from the
//! archive's sheets (`crate::relief_masks`) before this runs, so a remade
//! border meets the relief at zero exactly as W3s proved; the structures'
//! boxes; and everything with the rule off, where this is never called.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mercs_assets::mesh::{self, Mesh, MeshVertex};
use mercs_assets::scene::{self, DEFAULT_BIAS, SCENE_BASIS};
use mercs_formats::bwd_scene::Matrix4;
use mercs_formats::{poly, prj_directory};
use mercs_sim::mission_runtime::{
    MissionRuntime, SCENERY_TARGET_BASE, SceneryStatic, StaticSubtree,
};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{PolygonRange, Target};
use mercs_sim::support::SupportSurface;

use crate::world::MissionWorld;

/// One triangle's corners, in a block's own archive units.
pub type Triangle = [[f32; 3]; 3];

/// The node kind a terrain sheet is placed as: the kind the support query
/// descends and a shot meets by its own faces.
pub const SHEET_KIND: i16 = 5;

/// **At most this many triangles in one scenery target.** A shot, a ray or
/// an AI probe tests every target's sphere, then the box of each it comes
/// near, then that target's every triangle; so a chunk this size keeps a
/// near miss cheap without adding a sphere test per handful of triangles.
/// Measured on `sig2scn1` (`docs/world-assets/collision.md`, *The cost*).
pub const CHUNK_TRIANGLES: usize = 4_096;

/// **A remade sheet's collision, as the caller found it**: its `POLY`, the
/// geometry key of the original it was made from, and per remade block its
/// triangles in the block's own archive units, in the package's order and
/// winding.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetTriangles {
    pub poly: String,
    pub key: String,
    pub blocks: BTreeMap<usize, Vec<Triangle>>,
    /// **Its seat**: the height in its own frame, archive units, at which
    /// its outline lies, which is the floor of the scene it was made in
    /// ([`seated`]). `None` for a sheet that names none, which is placed as
    /// the original is.
    pub seat: Option<i32>,
}

impl SheetTriangles {
    /// Its collision digest ([`mercs_assets::geometry_key::collision_digest`]).
    #[must_use]
    pub fn digest(&self) -> String {
        mercs_assets::geometry_key::collision_digest(
            self.blocks.iter().map(|(index, t)| (*index, t.as_slice())),
        )
    }

    /// How many triangles it has.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.blocks.values().map(Vec::len).sum()
    }
}

/// **What a flight collides with, one remade sheet**: the record a
/// recording keeps, so a replay finds the same sheet or refuses.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SheetRecord {
    pub poly: String,
    pub key: String,
    pub digest: String,
    pub triangles: usize,
    /// Its placements in the mission, every one swapped.
    pub placements: usize,
    /// Its seat ([`SheetTriangles::seat`]) where a placement in this mission
    /// was moved to it, `None` where none was: what a recording keeps, so a
    /// flight whose sheets all stand where the original's do is recorded as
    /// one made before the seat was.
    pub seat: Option<i32>,
}

/// One placement of a remade sheet, proved and placed.
#[derive(Debug, Clone)]
pub struct PlacedSheet {
    pub poly: String,
    pub key: String,
    /// The placement, as `MissionWorld::scenery_keys` names it.
    pub placement: (String, i16),
    /// The original's target in the world's scenery.
    pub scenery: usize,
    /// The remade triangles in the world, in the package's order.
    pub triangles: Vec<[Vector3; 3]>,
    /// How far this placement was moved in height to seat the sheet on the
    /// floor ([`seated`]), archive units; zero where it was not.
    pub seat_offset: f32,
}

/// What [`place`] found.
#[derive(Debug, Default)]
pub struct Placement {
    /// Every placement of every sheet that paired, in the closure's order.
    pub placed: Vec<PlacedSheet>,
    /// One record per sheet placed, in the order the sheets were given.
    pub records: Vec<SheetRecord>,
    /// What was refused, and why, for the flight's log.
    pub report: Vec<String>,
}

/// The drawn blocks of `mesh`, by index: every part and the nearest
/// alternative, as the world assembles them.
#[must_use]
pub fn drawn_blocks(mesh: &Mesh) -> Vec<usize> {
    let chosen = mesh.chain_entry_for(0.0);
    mesh.blocks
        .iter()
        .enumerate()
        .filter(|(index, block)| block.chain_threshold.is_none() || Some(*index) == chosen)
        .map(|(index, _)| index)
        .collect()
}

/// A block-local point placed as `mercs_assets::scene::assemble` places a
/// vertex: the build scale, then the world matrix in `f64`, rounded.
#[must_use]
pub fn place_point(world: &Matrix4, scale: [f32; 3], at: [f32; 3]) -> Vector3 {
    let scaled = scene::scaled_vertex(MeshVertex::at(at[0], at[1], at[2]), scale, DEFAULT_BIAS);
    let [x, y, z] = world.transform_point([
        f64::from(scaled.x),
        f64::from(scaled.y),
        f64::from(scaled.z),
    ]);
    #[allow(clippy::cast_possible_truncation)]
    Vector3 {
        x: x as f32,
        y: y as f32,
        z: z as f32,
    }
}

/// How far from the floor a seat may stand and still be set on it, archive
/// units (1 m). The scenes that share a mountain place it within 0.6 m of
/// one another; a sheet a scene holds far off its floor (a station's slab
/// 1,876 m up) is held there on purpose.
pub const SEAT_REACH: f32 = 100.0;

/// **A remade sheet's placement, seated on the floor.** A sheet made anew
/// has its outline at one height in its own frame, the floor of the scene
/// it was made in (`seat`, its `remake.json`'s `stats.floor_reference_m`).
/// The archive places the same sheet at different heights in different
/// scenes (the out maps' mountains stand 0.28 m higher against the floor on
/// rog1scn1, med1scn1 and myb1scn1), so placed as the original is the
/// outline stood over those floors on a skirt: the dark line round a
/// mountain's foot the owner saw in checklist 27. Seated, the placement is
/// moved in height alone until the seat lies on the floor plane.
///
/// Returns the matrix to place the remade triangles by and how far it
/// moved, zero (and `world` itself) where there is no seat, where the seat
/// is already on the floor, where the placement tilts it, and where it
/// stands more than [`SEAT_REACH`] from the floor. The drawing and the
/// collision both place by this, so they agree to the bit.
#[must_use]
pub fn seated(world: &Matrix4, scale: [f32; 3], seat: Option<i32>) -> (Matrix4, f32) {
    let Some(seat) = seat else {
        return (*world, 0.0);
    };
    #[allow(clippy::cast_precision_loss)]
    let height = seat as f32;
    let at = |x: f32, z: f32| place_point(world, scale, [x, height, z]).y;
    let here = at(0.0, 0.0);
    let level = (at(10_000.0, 0.0) - here).abs() <= 0.5 && (at(0.0, 10_000.0) - here).abs() <= 0.5;
    let offset = mercs_sim::support::GROUND_PLANE - here;
    if !level || offset == 0.0 || offset.abs() > SEAT_REACH {
        return (*world, 0.0);
    }
    let mut moved = *world;
    moved.rows[1][3] += f64::from(offset);
    (moved, offset)
}

/// **The original's triangles at one placement, as the world pushed them**
/// into the scenery: the drawn blocks' vertices placed and laid end to end,
/// each block's triangles indexing from its own first vertex, a triangle
/// naming a vertex past the end left out (`crate::world::assemble`).
#[must_use]
pub fn original_triangles(mesh: &Mesh, world: &Matrix4, scale: [f32; 3]) -> Vec<[Vector3; 3]> {
    let drawn = drawn_blocks(mesh);
    let mut vertices = Vec::new();
    let mut out = Vec::new();
    for &index in &drawn {
        let block = &mesh.blocks[index];
        let base = vertices.len() as u32;
        for v in &block.vertices {
            vertices.push(place_point(world, scale, [v.x, v.y, v.z]));
        }
        for t in &block.triangles {
            // Pushed per block, but resolved against every drawn block's
            // vertices, as the instance's flat vertex list resolves them.
            out.push(t.indices.map(|i| i + base));
        }
    }
    out.into_iter()
        .filter_map(|[a, b, c]| {
            Some([
                *vertices.get(a as usize)?,
                *vertices.get(b as usize)?,
                *vertices.get(c as usize)?,
            ])
        })
        .collect()
}

fn bits(t: &[Vector3; 3]) -> [u32; 9] {
    let mut out = [0u32; 9];
    for (corner, v) in t.iter().enumerate() {
        out[corner * 3] = v.x.to_bits();
        out[corner * 3 + 1] = v.y.to_bits();
        out[corner * 3 + 2] = v.z.to_bits();
    }
    out
}

/// **Pair each remade sheet with the archive and place it at every
/// placement the mission makes of it.** A sheet pairs with the archive's
/// `POLY` of its name whose geometry key is its key; each placement of that
/// `POLY` must be placed as a sheet (kind 5), not moved by a path task, have
/// exactly one kind-5 target in the world, and that target's triangles must
/// be the original's placed by the placement's own matrix and build scale,
/// **to the bit**; and every block the world draws must have a remade one.
/// A sheet with any placement refused keeps the original's collision
/// everywhere, so a sheet never collides half remade.
#[must_use]
pub fn place(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    sheets: &[SheetTriangles],
) -> Placement {
    let mut out = Placement::default();
    if sheets.is_empty() {
        return out;
    }
    let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
        out.report.push("the archive has no POLY group".to_owned());
        return out;
    };
    let entries: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    // The archive's geometry each sheet pairs with, by its id.
    let mut by_id: HashMap<i16, (usize, Mesh)> = HashMap::new();
    for (at, sheet) in sheets.iter().enumerate() {
        let mut found = false;
        for symbol in group
            .symbols
            .iter()
            .filter(|s| s.name.eq_ignore_ascii_case(&sheet.poly))
        {
            let Some(mesh) = entries
                .get(&symbol.resource_id)
                .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
                .and_then(|content| poly::parse(content).ok())
                .map(|resource| mesh::build(&resource, SCENE_BASIS))
            else {
                continue;
            };
            if mercs_assets::geometry_key::geometry_key(&mesh) == sheet.key
                && let Ok(id) = i16::try_from(symbol.resource_id)
            {
                by_id.insert(id, (at, mesh));
                found = true;
            }
        }
        if !found {
            out.report.push(format!(
                "{}: no POLY of that name and key {}… in this archive; the original's collision",
                sheet.poly,
                sheet.key.get(..16).unwrap_or(&sheet.key)
            ));
        }
    }
    if by_id.is_empty() {
        return out;
    }
    let moving: HashSet<usize> = world
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|collider| collider.scenery))
        .collect();
    let mut placed: Vec<Vec<PlacedSheet>> = vec![Vec::new(); sheets.len()];
    let mut refused: Vec<Vec<String>> = vec![Vec::new(); sheets.len()];
    for resource in scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        // **Where the world set a floating sheet down** (`RULE` 108,
        // `sheet_floats`): lowered as the world lowered it, so the
        // original is proved there and the remake placed there.
        let set_down = crate::sheet_floats::replayed(resolved, &resource.name, &world.set_down);
        let resolved = set_down.as_ref().unwrap_or(resolved);
        let worlds = scene::world_matrices(resolved, SCENE_BASIS);
        for placement in &resolved.placements {
            let Some((at, mesh)) = by_id.get(&placement.record.geometry_id) else {
                continue;
            };
            let sheet = &sheets[*at];
            let pair = (
                resource.name.to_ascii_uppercase(),
                placement.record.authored_instance_key,
            );
            let mut refuse =
                |why: String| refused[*at].push(format!("{}#{}: {why}", pair.0, pair.1));
            if placement.node_kind != SHEET_KIND {
                refuse(format!(
                    "placed as kind {}, not a sheet",
                    placement.node_kind
                ));
                continue;
            }
            let Some(Some(matrix)) = worlds.get(placement.index) else {
                refuse("its place does not resolve".to_owned());
                continue;
            };
            let raw = placement.record.build_scale;
            #[allow(clippy::cast_possible_truncation)]
            let scale = raw.map(|s| s as f32);
            let targets: Vec<usize> = world
                .scenery_keys
                .iter()
                .enumerate()
                .filter(|(index, key)| {
                    **key == pair
                        && world.scenery.get(*index).is_some_and(|target| {
                            target.polygons.is_some() && target.contributes_support
                        })
                })
                .map(|(index, _)| index)
                .collect();
            let [index] = targets[..] else {
                refuse(format!(
                    "{} kind-5 targets in the world, not one",
                    targets.len()
                ));
                continue;
            };
            if moving.contains(&index) {
                refuse("a path task moves it".to_owned());
                continue;
            }
            let Some(range) = world.scenery[index].polygons else {
                continue;
            };
            let start = range.start as usize;
            let held = world
                .scenery_polygons
                .get(start..start + range.count as usize)
                .unwrap_or_default();
            // **`buz1scn1`'s mesa** (`buz1_mesa::lowered_frame`): a sheet made
            // in the frame the world reshaped it to stands without the
            // archive's proof, and only there.
            let highest = sheet
                .blocks
                .values()
                .flatten()
                .flatten()
                .map(|corner| corner[1])
                .fold(f32::NEG_INFINITY, f32::max);
            match crate::buz1_mesa::lowered_frame(
                &world.buz1_mesa,
                &resource.name,
                pair.1,
                &sheet.poly,
                highest,
            ) {
                Some(true) => {}
                Some(false) => {
                    refuse(
                        "made in buz1scn1's lowered frame, and the world drew the mesa otherwise"
                            .to_owned(),
                    );
                    continue;
                }
                None => {
                    let original = original_triangles(mesh, matrix, scale);
                    if original.len() != held.len()
                        || original.iter().zip(held).any(|(a, b)| bits(a) != bits(b))
                    {
                        refuse(
                            "the world's triangles are not the original's placed here".to_owned(),
                        );
                        continue;
                    }
                }
            }
            // The original is proved against the archive's matrix above;
            // the remade triangles are placed by the seated one.
            let (seat_matrix, seat_offset) = seated(matrix, scale, sheet.seat);
            let mut triangles = Vec::with_capacity(sheet.triangles());
            let mut missing = None;
            for block in drawn_blocks(mesh) {
                let Some(remade) = sheet.blocks.get(&block) else {
                    missing = Some(block);
                    break;
                };
                triangles.extend(
                    remade
                        .iter()
                        .map(|t| t.map(|corner| place_point(&seat_matrix, scale, corner))),
                );
            }
            if let Some(block) = missing {
                refuse(format!("block {block} has no remake"));
                continue;
            }
            placed[*at].push(PlacedSheet {
                poly: sheet.poly.clone(),
                key: sheet.key.clone(),
                placement: pair,
                scenery: index,
                triangles,
                seat_offset,
            });
        }
    }
    for (at, sheet) in sheets.iter().enumerate() {
        if !refused[at].is_empty() {
            out.report.push(format!(
                "{}: the original's collision at every placement, since {}",
                sheet.poly,
                refused[at].join("; ")
            ));
            continue;
        }
        if placed[at].is_empty() {
            continue;
        }
        out.records.push(SheetRecord {
            poly: sheet.poly.clone(),
            key: sheet.key.clone(),
            digest: sheet.digest(),
            triangles: sheet.triangles(),
            placements: placed[at].len(),
            seat: sheet
                .seat
                .filter(|_| placed[at].iter().any(|p| p.seat_offset != 0.0)),
        });
        out.placed.append(&mut placed[at]);
    }
    out.placed
        .sort_by(|a, b| (a.scenery, &a.placement).cmp(&(b.scenery, &b.placement)));
    out
}

/// What [`install`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Installed {
    pub placements: usize,
    /// The original's triangles taken out of the support and the scenery.
    pub removed: usize,
    /// The remade triangles put in.
    pub triangles: usize,
    /// The scenery targets they are in.
    pub chunks: usize,
    /// The most triangles in one.
    pub largest_chunk: usize,
}

impl std::fmt::Display for Installed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} placements: {} original triangles out of the support and the scenery, \
             {} remade in, in {} targets of at most {} triangles",
            self.placements, self.removed, self.triangles, self.chunks, self.largest_chunk
        )
    }
}

/// **What a mission collides with**, the parts of a runtime a sheet's
/// collision lives in, borrowed together.
pub struct Collision<'a> {
    pub support: &'a mut SupportSurface,
    pub scenery: &'a mut Vec<Target>,
    pub polygons: &'a mut Vec<[Vector3; 3]>,
    /// Parallel to `scenery` where the world's install made them so.
    pub statics: &'a mut Vec<Option<SceneryStatic>>,
    pub subtrees: &'a mut Vec<StaticSubtree>,
    pub removed: &'a BTreeSet<usize>,
    /// The runtime's polygon grids: each chunk installed here of at least
    /// [`mercs_sim::polygon_grid::INDEX_FROM`] triangles gets one, so a
    /// segment tests only its triangles near it (the same answer; fixes-35).
    pub grids: &'a mut mercs_sim::polygon_grid::PolygonGrids,
}

impl<'a> Collision<'a> {
    /// `runtime`'s.
    pub fn of(runtime: &'a mut MissionRuntime) -> Self {
        Self {
            support: &mut runtime.support,
            scenery: &mut runtime.scenery,
            polygons: &mut runtime.scenery_polygons,
            statics: &mut runtime.scenery_statics,
            subtrees: &mut runtime.static_subtrees,
            removed: &runtime.scenery_removed,
            grids: &mut runtime.scenery_grids,
        }
    }
}

/// **Put the remade sheets in the original's place** in `runtime`'s support
/// and scenery, in chunks of at most [`CHUNK_TRIANGLES`]. `runtime` must
/// hold the world [`MissionWorld::install`] put there (the relief may be
/// under it already; it is kept), and no tick may have run. Nothing changes
/// when an original target is not where [`place`] found it or its
/// triangles are not all in the support.
///
/// # Errors
///
/// Why nothing was changed.
pub fn install(runtime: &mut MissionRuntime, placed: &[PlacedSheet]) -> Result<Installed, String> {
    install_into(Collision::of(runtime), placed, CHUNK_TRIANGLES)
}

/// [`install`] into `into`, in chunks of at most `limit` triangles.
///
/// # Errors
///
/// Why nothing was changed.
pub fn install_into(
    into: Collision<'_>,
    placed: &[PlacedSheet],
    limit: usize,
) -> Result<Installed, String> {
    let mut report = Installed::default();
    if placed.is_empty() {
        return Ok(report);
    }
    // Every original triangle, counted, to come out of the support.
    let mut out: HashMap<[u32; 9], usize> = HashMap::new();
    for sheet in placed {
        let target = into
            .scenery
            .get(sheet.scenery)
            .filter(|t| t.contributes_support && !into.removed.contains(&sheet.scenery))
            .ok_or_else(|| format!("{}: its target is not in the runtime", sheet.poly))?;
        let range = target
            .polygons
            .ok_or_else(|| format!("{}: its target has no polygons", sheet.poly))?;
        let start = range.start as usize;
        let held = into
            .polygons
            .get(start..start + range.count as usize)
            .ok_or_else(|| format!("{}: its polygons are not in the runtime", sheet.poly))?;
        for t in held {
            *out.entry(bits(t)).or_default() += 1;
            report.removed += 1;
        }
    }
    let mut polygons: Vec<[Vector3; 3]> = Vec::with_capacity(
        into.support.polygons().len() + placed.iter().map(|s| s.triangles.len()).sum::<usize>(),
    );
    for t in into.support.polygons() {
        match out.get_mut(&bits(t)) {
            Some(count) if *count > 0 => *count -= 1,
            _ => polygons.push(*t),
        }
    }
    let left: usize = out.values().sum();
    if left > 0 {
        return Err(format!(
            "{left} of the original sheets' triangles are not in the support"
        ));
    }
    for sheet in placed {
        polygons.extend_from_slice(&sheet.triangles);
    }
    let relief = into.support.relief().cloned();
    let mut support = SupportSurface::new(into.support.boxes().to_vec(), polygons);
    support.set_relief(relief);
    *into.support = support;

    // The scenery: the original's target becomes the first chunk, the rest
    // follow everything there is.
    let parallel = into.statics.len() == into.scenery.len();
    for sheet in placed {
        let chunks = chunks(&sheet.triangles, limit);
        let mut indices = Vec::with_capacity(chunks.len());
        for (n, chunk) in chunks.iter().enumerate() {
            let start = into.polygons.len();
            into.polygons.extend_from_slice(chunk);
            if chunk.len() >= mercs_sim::polygon_grid::INDEX_FROM {
                #[allow(clippy::cast_possible_truncation)]
                into.grids.insert(
                    start as u32,
                    mercs_sim::polygon_grid::PolygonGrid::new(chunk),
                );
            }
            let index = if n == 0 {
                sheet.scenery
            } else {
                into.scenery.len()
            };
            #[allow(clippy::cast_possible_truncation)]
            let target = chunk_target(
                SCENERY_TARGET_BASE + index as u32,
                chunk,
                PolygonRange {
                    start: start as u32,
                    count: chunk.len() as u32,
                },
            );
            if n == 0 {
                into.scenery[index] = target;
            } else {
                into.scenery.push(target);
                if parallel {
                    let link = into.statics[sheet.scenery];
                    into.statics.push(link);
                }
            }
            indices.push(index);
            report.chunks += 1;
            report.largest_chunk = report.largest_chunk.max(chunk.len());
        }
        // A subtree that held the original's target holds every chunk.
        for subtree in into.subtrees.iter_mut() {
            if subtree.colliders.contains(&sheet.scenery) {
                subtree
                    .colliders
                    .extend(indices.iter().copied().filter(|i| *i != sheet.scenery));
            }
        }
        report.placements += 1;
        report.triangles += sheet.triangles.len();
    }
    Ok(report)
}

/// **A chunk's target**: a kind-5 candidate contributing support, its box
/// the chunk's corners with a unit of slack on every side (a box with no
/// extent on an axis lets a segment through its slab test edge-on), its
/// sphere the box's.
fn chunk_target(actor: u32, chunk: &[[Vector3; 3]], range: PolygonRange) -> Target {
    let mut min = chunk[0][0];
    let mut max = min;
    for v in chunk.iter().flatten() {
        min.x = min.x.min(v.x);
        min.y = min.y.min(v.y);
        min.z = min.z.min(v.z);
        max.x = max.x.max(v.x);
        max.y = max.y.max(v.y);
        max.z = max.z.max(v.z);
    }
    let half = Vector3 {
        x: (max.x - min.x) * 0.5 + 1.0,
        y: (max.y - min.y) * 0.5 + 1.0,
        z: (max.z - min.z) * 0.5 + 1.0,
    };
    let centre = Vector3 {
        x: min.x + (max.x - min.x) * 0.5,
        y: min.y + (max.y - min.y) * 0.5,
        z: min.z + (max.z - min.z) * 0.5,
    };
    Target {
        polygons: Some(range),
        contributes_support: true,
        ..Target::boxed(actor, centre, half)
    }
}

/// **The triangles in chunks of at most `limit`**, each a compact piece of
/// the surface: split in halves at the median of their centres, along the
/// axis whose two halves' boxes have the least surface between them, until
/// every piece is small enough. Deterministic (a total order on `f32`, ties
/// kept in their given order), and every triangle in exactly one chunk.
///
/// **The chunks are part of the collision**, not only its cost: an AI's
/// avoidance probe meets a chunk as one obstacle and steers by its box's
/// middle (`mercs_sim`'s `ActorObstacles::probe`), as it does a relief tile,
/// so another split or limit can fly another fight. A recording carries
/// its limit, and this module's pinned chunking test fails when the split
/// changes.
#[must_use]
pub fn chunks(triangles: &[[Vector3; 3]], limit: usize) -> Vec<Vec<[Vector3; 3]>> {
    let limit = limit.max(1);
    let centre = |t: &[Vector3; 3]| {
        [
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].y + t[1].y + t[2].y) / 3.0,
            (t[0].z + t[1].z + t[2].z) / 3.0,
        ]
    };
    let mut out = Vec::new();
    let mut stack: Vec<Vec<([f32; 3], [Vector3; 3])>> =
        vec![triangles.iter().map(|t| (centre(t), *t)).collect()];
    while let Some(mut piece) = stack.pop() {
        if piece.len() <= limit {
            if !piece.is_empty() {
                out.push(piece.into_iter().map(|(_, t)| t).collect());
            }
            continue;
        }
        // The axis whose halves' boxes have the least surface between them:
        // a segment meets a box about in proportion to its surface, and
        // every box a segment enters has every one of its triangles tested.
        let area = |part: &[([f32; 3], [Vector3; 3])]| {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for (_, t) in part {
                for v in t {
                    for (axis, value) in [v.x, v.y, v.z].into_iter().enumerate() {
                        lo[axis] = lo[axis].min(value);
                        hi[axis] = hi[axis].max(value);
                    }
                }
            }
            let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
            f64::from(d[0] * d[1] + d[1] * d[2] + d[2] * d[0])
        };
        let mut best: Option<(f64, usize)> = None;
        for axis in 0..3 {
            piece.sort_by(|a, b| a.0[axis].total_cmp(&b.0[axis]));
            let (lower, upper) = piece.split_at(piece.len() / 2);
            let cost = area(lower) + area(upper);
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, axis));
            }
        }
        let axis = best.map_or(0, |(_, axis)| axis);
        piece.sort_by(|a, b| a.0[axis].total_cmp(&b.0[axis]));
        let upper = piece.split_off(piece.len() / 2);
        // The upper half pushed first, so the lower is chunked first and
        // the chunks come out in order along each split.
        stack.push(upper);
        stack.push(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::projectiles::segment_hit;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **A sheet made anew is set on the floor wherever the scene places
    /// it** (the owner's checklist 27: the mountains stood a little over the
    /// ground on myb1scn1). The seat is the sheet's own height for the floor
    /// it was made on; a scene that places the sheet 0.28 m higher holds the
    /// outline 0.28 m over its floor, and seated it comes down by exactly
    /// that. **The controls**: no seat, a seat already on the floor, a
    /// tilted placement and one far off the floor all place as the original
    /// is, with the matrix untouched.
    #[test]
    fn a_seat_is_set_on_the_floor_and_nothing_else_moves() {
        let unit = [1.0, 1.0, 1.0];
        let placed = |y: f64| Matrix4::translation([5_000.0, y, -7_000.0]);
        // myb1's placement of a mountain made on dom1's floor: 28 units up.
        let (moved, offset) = seated(&placed(28.0), unit, Some(0));
        assert_eq!(offset, -28.0);
        assert_eq!(place_point(&moved, unit, [300.0, 0.0, 400.0]).y, 0.0);
        assert_eq!(
            place_point(&moved, unit, [300.0, 1_250.0, 400.0]).y,
            1_250.0
        );
        // In plan nothing moves.
        let before = place_point(&placed(28.0), unit, [300.0, 0.0, 400.0]);
        let after = place_point(&moved, unit, [300.0, 0.0, 400.0]);
        assert_eq!((before.x, before.z), (after.x, after.z));
        // A seat that is not the frame's zero (the out maps' `TLAMTNBA`:
        // 0.19 m), placed 0.28 m lower than where it was made: up 0.09 m.
        let (moved, offset) = seated(&placed(-28.0), unit, Some(19));
        assert_eq!(offset, 9.0);
        assert_eq!(place_point(&moved, unit, [0.0, 19.0, 0.0]).y, 0.0);
        // The controls.
        assert_eq!(seated(&placed(28.0), unit, None), (placed(28.0), 0.0));
        assert_eq!(seated(&placed(0.0), unit, Some(0)), (placed(0.0), 0.0));
        assert_eq!(seated(&placed(-19.0), unit, Some(19)).1, 0.0);
        let slab = placed(187_600.0);
        assert_eq!(seated(&slab, unit, Some(0)), (slab, 0.0));
        let edge = placed(f64::from(SEAT_REACH) + 1.0);
        assert_eq!(seated(&edge, unit, Some(0)).1, 0.0);
        let mut tilted = placed(28.0);
        tilted.rows[1][0] = 0.01;
        assert_eq!(seated(&tilted, unit, Some(0)), (tilted, 0.0));
    }

    /// A strip of `n` triangles along `x`, a metre wide, at height `y`,
    /// wound to face up.
    fn strip(n: usize, y: f32) -> Vec<[Vector3; 3]> {
        (0..n)
            .map(|i| {
                let x = i as f32 * 100.0;
                if i % 2 == 0 {
                    [v(x, y, 0.0), v(x, y, 100.0), v(x + 100.0, y, 0.0)]
                } else {
                    [v(x, y, 100.0), v(x + 100.0, y, 100.0), v(x, y, 0.0)]
                }
            })
            .collect()
    }

    /// **Every triangle in exactly one chunk, none over the limit, and the
    /// same chunks every time.**
    #[test]
    fn chunks_hold_every_triangle_once_and_are_deterministic() {
        let triangles = strip(5_001, 0.0);
        let a = chunks(&triangles, 512);
        let b = chunks(&triangles, 512);
        assert_eq!(a, b);
        assert!(a.iter().all(|c| !c.is_empty() && c.len() <= 512));
        let mut seen: Vec<[u32; 9]> = a.iter().flatten().map(bits).collect();
        let mut all: Vec<[u32; 9]> = triangles.iter().map(bits).collect();
        seen.sort_unstable();
        all.sort_unstable();
        assert_eq!(seen, all);
        // Compact: a chunk of the strip spans no more than its share.
        for chunk in &a {
            let (lo, hi) = chunk
                .iter()
                .flatten()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.x), h.max(p.x)));
            assert!(hi - lo <= 512.0 * 100.0 + 100.0, "{lo}..{hi}");
        }
        assert_eq!(chunks(&[], 4), Vec::<Vec<[Vector3; 3]>>::new());
    }

    /// **The chunking, pinned**: a recording carries its chunk limit and
    /// not the split, so a change to the split must fail here first (and
    /// take a new limit, or a field of its own, in the recordings). A
    /// rolling sheet of 3,000 triangles in chunks of at most 256: the
    /// chunks' sizes and every triangle's place, folded into one number.
    #[test]
    fn the_chunking_is_pinned() {
        let mut triangles = Vec::new();
        for j in 0..30 {
            for i in 0..50 {
                let corner = |di: i32, dj: i32| {
                    let (a, b) = (i + di, j + dj);
                    // Rolling, with no maths library in it: the same bits
                    // on every machine.
                    let y = ((a * 7 + b * 13) % 11) as f32 * 83.0 + (a * b % 5) as f32 * 41.5;
                    v(a as f32 * 371.0, y, b as f32 * 293.0)
                };
                triangles.push([corner(0, 0), corner(0, 1), corner(1, 0)]);
                triangles.push([corner(1, 0), corner(0, 1), corner(1, 1)]);
            }
        }
        let chunked = chunks(&triangles, 256);
        let mut fold: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |value: u32| {
            for byte in value.to_le_bytes() {
                fold ^= u64::from(byte);
                fold = fold.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for chunk in &chunked {
            eat(chunk.len() as u32);
            for t in chunk {
                for value in bits(t) {
                    eat(value);
                }
            }
        }
        println!("{} chunks, folded {fold:#018x}", chunked.len());
        assert_eq!((chunked.len(), fold), (16, 0xa1ca_235a_8cae_3e4c));
    }

    /// **A chunk's target meets a shot where its triangles are**, from above
    /// and edge-on along a flat chunk, and not from underneath.
    #[test]
    fn a_chunk_target_meets_a_shot_on_its_surface() {
        let triangles = strip(8, 250.0);
        let target = chunk_target(
            SCENERY_TARGET_BASE,
            &triangles,
            PolygonRange { start: 0, count: 8 },
        );
        assert!(target.contributes_support);
        let down = segment_hit(
            v(150.0, 900.0, 50.0),
            v(150.0, -100.0, 50.0),
            &target,
            &triangles,
        )
        .expect("a shot from above meets it");
        assert!((down.distance - 650.0).abs() < 0.01, "{}", down.distance);
        // Level, just over it: the box has height, so the slab test lets
        // the polygons answer, and they are not met.
        assert!(
            segment_hit(
                v(-50.0, 250.5, 50.0),
                v(900.0, 250.5, 50.0),
                &target,
                &triangles
            )
            .is_none()
        );
        // From underneath, the surface is not there.
        assert!(
            segment_hit(
                v(150.0, -100.0, 50.0),
                v(150.0, 900.0, 50.0),
                &target,
                &triangles
            )
            .is_none()
        );
    }

    /// **The swap**: the original's triangles leave the support and the
    /// scenery, the remade ones stand in them, the original target's index
    /// is the first chunk's, the others follow the world's targets with
    /// their static link, and a subtree that held the original holds them
    /// all. The relief under the support is kept.
    #[test]
    fn the_remade_triangles_take_the_original_s_place() {
        let original = strip(4, 1_000.0);
        let other = strip(2, 3_000.0);
        let mut support =
            SupportSurface::new(Vec::new(), original.iter().chain(&other).copied().collect());
        let mut polygons: Vec<[Vector3; 3]> = original.iter().chain(&other).copied().collect();
        let mut scenery = vec![
            chunk_target(
                SCENERY_TARGET_BASE,
                &other,
                PolygonRange { start: 4, count: 2 },
            ),
            chunk_target(
                SCENERY_TARGET_BASE + 1,
                &original,
                PolygonRange { start: 0, count: 4 },
            ),
        ];
        let mut statics = vec![None, None];
        let mut subtrees = vec![StaticSubtree {
            handle: mercs_sim::ai::TargetHandle(7),
            children: Vec::new(),
            colliders: vec![1],
        }];
        let removed = BTreeSet::new();
        // Remade: 2.5 m lower, and five times as many triangles.
        let remade: Vec<[Vector3; 3]> = (0..5).flat_map(|_| strip(4, 750.0)).collect();
        let placed = [PlacedSheet {
            poly: "TL1TEST".to_owned(),
            key: "0".repeat(64),
            placement: ("AREA".to_owned(), 3),
            scenery: 1,
            triangles: remade,
            seat_offset: 0.0,
        }];
        let installed = install_into(
            Collision {
                support: &mut support,
                scenery: &mut scenery,
                polygons: &mut polygons,
                statics: &mut statics,
                subtrees: &mut subtrees,
                removed: &removed,
                grids: &mut Default::default(),
            },
            &placed,
            8,
        )
        .expect("installed");
        assert_eq!(
            (installed.removed, installed.triangles, installed.chunks),
            (4, 20, 4)
        );
        assert_eq!(support.polygons().len(), 2 + 20);
        assert_eq!(support.height_at(150.0, 50.0, 800.0), 750.0);
        assert_eq!(scenery.len(), 5);
        assert_eq!(scenery[1].actor, SCENERY_TARGET_BASE + 1);
        assert_eq!(scenery[4].actor, SCENERY_TARGET_BASE + 4);
        assert_eq!(statics.len(), 5);
        assert_eq!(subtrees[0].colliders, vec![1, 2, 3, 4]);
        // A shot down through it stops on the remade surface, not the
        // original's 2.5 m above it.
        let from = v(150.0, 2_000.0, 50.0);
        let to = v(150.0, 0.0, 50.0);
        let nearest = scenery
            .iter()
            .filter_map(|t| segment_hit(from, to, t, &polygons))
            .map(|hit| hit.distance)
            .fold(f32::MAX, f32::min);
        assert!((nearest - 1_250.0).abs() < 0.01, "{nearest}");
        // An original triangle missing from the support refuses, changing
        // nothing.
        let mut support = SupportSurface::new(Vec::new(), other.clone());
        let mut polygons: Vec<[Vector3; 3]> = original.iter().chain(&other).copied().collect();
        let mut scenery = vec![
            scenery[0],
            chunk_target(
                SCENERY_TARGET_BASE + 1,
                &original,
                PolygonRange { start: 0, count: 4 },
            ),
        ];
        let mut statics = vec![None, None];
        let refused = install_into(
            Collision {
                support: &mut support,
                scenery: &mut scenery,
                polygons: &mut polygons,
                statics: &mut statics,
                subtrees: &mut Vec::new(),
                removed: &removed,
                grids: &mut Default::default(),
            },
            &placed,
            8,
        );
        assert!(refused.is_err());
        assert_eq!(support.polygons().len(), 2);
        assert_eq!((scenery.len(), polygons.len()), (2, 6));
    }
}
