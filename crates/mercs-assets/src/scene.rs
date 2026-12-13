//! Assembling one world: placements bound to geometry, in world space.
//!
//! The scene reader resolves the placement languages, the block stack and the
//! transform algebra, and stops deliberately short of two things it calls a
//! model-build concern. Both live here:
//!
//! - **The build scale is applied to vertices, never to a matrix.** It is a
//!   per-axis multiplier in *vertex* space — `world = f32(vertex) * scale +
//!   bias` — and it is applied in exactly one place, here, because **555 of the
//!   1,092 non-unit placements are anisotropic**. Treating it as a scalar, or
//!   folding it into the placement matrix, is wrong on over half the cases that
//!   use it at all.
//! - **Geometry identifiers are resolved** to `POLY` resources.
//!
//! The ground is **one flat quad at world `Y = 0`**. The engine has no
//! heightfield and no terrain lattice; all elevation comes from placed objects.
//! Do not add a heightfield by analogy with other engines of the period. See
//! `docs/formats/bwd-world-construction.md`.

use std::collections::HashMap;

use mercs_formats::bwd_scene::{
    self, Matrix4, PendingTransform, PlacementSpace, SceneIssue, SceneResolution,
};
use mercs_formats::{anim, bwd, bwd_graph, path_task};
use mercs_sim::path_motion;

use crate::mesh::{Basis, Mesh, MeshVertex};

/// The basis a scene's geometry and its placement transforms are converted into.
///
/// **One value because two conversions of one quantity drift.** The renderer
/// assembles a world's triangles, and the mission assembler places the static
/// contacts standing in that same world; a building drawn in one frame and
/// collided with in another is a fault that is invisible from either side. The
/// same basis is what [`crate::chassis_model`] asks for, so a world and the Mechs
/// standing in it are converted once and identically.
///
/// What differs *after* this is a chassis part's further half-turn, which a world
/// does not take. That measurement belongs to `mercs_app::world`.
pub const SCENE_BASIS: Basis = Basis::RightHandedNegatedZ;

/// The compiled default the ordinary model-build path re-asserts: unit scale,
/// zero bias. A `POLY` coordinate is a world unit only while this is in force.
pub const DEFAULT_SCALE: [f32; 3] = [1.0, 1.0, 1.0];
pub const DEFAULT_BIAS: [f32; 3] = [0.0, 0.0, 0.0];

/// One resource of a closure, resolved in the place the walk put it.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedResource {
    /// The authored name, as the closure entry carries it.
    pub name: String,
    /// `None` when the bytes did not parse or carried no readable chunk stream.
    /// The entry is kept so indices stay parallel to the closure.
    pub resolution: Option<SceneResolution>,
    /// The type 5 tasks this resource authors whose path and object both
    /// resolve, in chunk order. See [`ScenePathTask`].
    pub path_tasks: Vec<ScenePathTask>,
}

/// **A path task, bound to the placement it moves.**
///
/// The placement's record has already been set to [`load_pose`], so what an
/// assembler bakes is where the task's first tick aims it. A runtime that runs the task moves it from there.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenePathTask {
    pub task: path_task::PathTask,
    pub path: path_task::PathTable,
    /// Index into the resource's `resolution.placements`.
    pub placement: usize,
}

/// Resolves a whole closure in ingest order, threading the `BLKX` accumulator
/// from each resource to the next.
///
/// **This is the only correct way to resolve a mission's world**, and resolving
/// each resource on its own is the defect it exists to prevent. The accumulator
/// is a global in the module and an `INCL` does not disturb it, so an included
/// resource inherits both the pending `BLKX` and the currently open block's
/// world matrix; see [`PendingTransform`]. Resolved one at a time from the compiled
/// default, `rec1scn1`'s four Mech hangars stack at the world origin 130,000
/// units outside the compound the mission is about.
///
/// It follows the same rule the image registry already follows here: the
/// original has one runtime array that every resource in a load writes into, and
/// a reader that starts each resource fresh is modelling a different machine.
///
/// A resource whose bytes do not parse contributes no chunks and therefore
/// leaves the accumulator exactly as it found it, which is what the module does
/// when its opener fails.
///
/// **The walk interleaves rather than running the list straight through**, and
/// that is the part it is easy to get wrong. A closure is a depth-first pre-order
/// list, so a parent stands immediately before its children — but the parent's
/// `BLKX` chunks are spread *between* its `INCL` chunks, and consuming the parent
/// whole before descending hands every include the last `BLKX` in the file. So
/// this reconstructs the reference tree from the closure's own bytes and descends
/// at each `INCL`, which is what `0x100731B0` does. `rec1wld1` alternates six
/// `BLKX` with seven `INCL` and is the resource that shows the difference.
///
/// An accumulator still standing after the last resource is genuinely discarded,
/// and that is reported against the resource that was still holding it. No
/// shipped closure ends that way.
#[must_use]
pub fn resolve_closure(closure: &[(String, Vec<u8>)]) -> Vec<ResolvedResource> {
    let mut resolved: Vec<ResolvedResource> = closure
        .iter()
        .map(|(name, _)| ResolvedResource {
            name: name.clone(),
            resolution: None,
            path_tasks: Vec::new(),
        })
        .collect();
    let Some((root, _)) = closure.first() else {
        return resolved;
    };

    // The closure is the visit list of exactly this graph: `closure_of` filters
    // the walk's visits to those whose bytes it could supply, and a visit only
    // exists when its bytes were supplied, so the two are one-to-one and in the
    // same order. Rebuilding it here is what recovers the reference edges — which
    // chunk in which resource opened which entry — without widening the `Closure`
    // tuple that four crates take.
    let by_folded: HashMap<String, &[u8]> = closure
        .iter()
        .map(|(name, bytes)| (bwd_graph::fold_name(name), bytes.as_slice()))
        .collect();
    let graph = bwd_graph::build(root, |wanted| {
        by_folded.get(wanted).map(|bytes| bytes.to_vec())
    });
    // **Names, not just a length.** Equal lengths alone would let a walk that
    // visits the same number of resources in a different order pass, and every
    // transform would then land on the wrong resource — which draws a world that
    // looks assembled and is not, the hardest kind of fault to see.
    let reproduces_the_closure = graph.visits.len() == closure.len()
        && graph
            .visits
            .iter()
            .zip(closure)
            .all(|(visit, (name, _))| visit.folded_name == bwd_graph::fold_name(name));
    if !reproduces_the_closure {
        // A caller handing over something other than a whole closure — a single
        // resource, a hand-built subset — gets each resource resolved on its own,
        // which leaves every include where it was authored. That is the behaviour
        // that preceded this function, and it is the only honest answer when the
        // reference edges cannot be recovered.
        for (entry, (_, content)) in resolved.iter_mut().zip(closure) {
            entry.resolution = resolve_one(content, PendingTransform::NONE);
        }
        place_path_tasks(closure, &mut resolved);
        return resolved;
    }

    // Children of each visit, in the chunk order their references appear in.
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); graph.visits.len()];
    for visit in &graph.visits {
        if let Some(parent) = visit.parent {
            children[parent].push(visit.index);
        }
    }
    for row in &mut children {
        row.sort_by_key(|index| graph.visits[*index].reference_chunk_offset);
    }

    let pending = descend(
        0,
        &children,
        &graph,
        closure,
        &mut resolved,
        PendingTransform::NONE,
        None,
    );
    if let Some(chunk_offset) = pending.chunk_offset
        && let Some(last) = resolved
            .iter_mut()
            .rev()
            .find_map(|entry| entry.resolution.as_mut())
    {
        last.issues.push(SceneIssue::BlockTransformDiscarded {
            chunk_offset,
            carried: false,
        });
    }
    place_path_tasks(closure, &mut resolved);
    resolved
}

/// **Every path task, bound to its placement and stood where its first tick
/// aims it.**
///
/// A type 5 `TSK\0` moves one placement along a `PTBL` path by setting its
/// **local** position and rotation every tick (`0x1005A79B`, `0x1005AACC`),
/// and the node's world matrix then follows from its parent as any other's
/// does. This sets the named placement's own translation and rotation to
/// [`load_pose`], so everything downstream — the drawn
/// geometry, the collider, the static contact — starts from the path and not
/// from the block, and records the binding in [`ResolvedResource::path_tasks`]
/// for a runtime that moves it on. `tra2scn1`'s three parked fighters are why
/// this began: unmoved they stood 180,000 units from their airfield.
///
/// The path table is the loader's: one list, filled in load order, at most
/// [`path_task::MAX_PATHS`] paths, searched first to last with a
/// case-insensitive compare. Load order is taken as closure order and chunk
/// order within each resource; every shipped `PTBL` and type 5 task sits in a
/// leaf resource ahead of nothing it includes, and every shipped task names a
/// path its own resource authors (`corpus_path_tasks`), so the interleaving
/// that [`resolve_closure`] threads for `BLKX` does not arise here.
fn place_path_tasks(closure: &[(String, Vec<u8>)], resolved: &mut [ResolvedResource]) {
    let mut paths: Vec<path_task::PathTable> = Vec::new();
    for ((_, content), entry) in closure.iter().zip(resolved.iter_mut()) {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            let Some(payload) = usize::try_from(chunk.offset).ok().and_then(|offset| {
                let start = offset.checked_add(8)?;
                let end = start.checked_add(usize::try_from(chunk.size).ok()?.checked_sub(8)?)?;
                content.get(start..end)
            }) else {
                continue;
            };
            match chunk.tag.as_str() {
                "PTBL" => {
                    if paths.len() < path_task::MAX_PATHS
                        && let Some(path) = path_task::parse_path_table(payload)
                    {
                        paths.push(path);
                    }
                }
                "TSK\u{0}" => {
                    let Ok(task) = anim::parse_task(payload) else {
                        continue;
                    };
                    if task.task_type != path_task::PATH_TASK_TYPE {
                        continue;
                    }
                    let Some(path_task) = path_task::parse_path_task(&task.text) else {
                        continue;
                    };
                    let Some(path) = paths
                        .iter()
                        .find(|path| path.name.eq_ignore_ascii_case(&path_task.path))
                    else {
                        continue;
                    };
                    let Some(resolution) = entry.resolution.as_mut() else {
                        continue;
                    };
                    // The node the loader finds is the first with the key.
                    let Some(index) = resolution.placements.iter().position(|placement| {
                        i32::from(placement.record.authored_instance_key) == path_task.object_key
                    }) else {
                        continue;
                    };
                    if let Some((position, angles)) = load_pose(&path_task, path) {
                        let record = &mut resolution.placements[index].record;
                        record.translation = position.map(|v| v.round() as i32);
                        record.rotation =
                            angles.map(|degrees| (f64::from(degrees) * 65536.0).round() as i32);
                    }
                    entry.path_tasks.push(ScenePathTask {
                        task: path_task,
                        path: path.clone(),
                        placement: index,
                    });
                }
                _ => {}
            }
        }
    }
}

/// A path's points in the shape the task runtime takes them.
#[must_use]
pub fn motion_points(path: &path_task::PathTable) -> Vec<path_motion::PathPoint> {
    path.points
        .iter()
        .map(|point| path_motion::PathPoint {
            position: point.position,
            angles: point.angles,
            duration: point.duration,
        })
        .collect()
}

/// **Where a path task's object is baked at load**: the first point, at the
/// angles the first tick aims it at ([`path_motion::aimed_pose`]).
///
/// On a path that does not move this is exactly where the object settles —
/// `tra2scn1`'s fighters stand at their points turned 45 degrees past what the
/// path authors, which is the `rotate` term's heading of a segment of no
/// length. On a moving path it is where the object starts. An aim that is not
/// a number, which a first segment climbing more than 65,536 units a
/// point would produce, keeps the point's own angles; no shipped path does.
#[must_use]
pub fn load_pose(
    task: &path_task::PathTask,
    path: &path_task::PathTable,
) -> Option<([f32; 3], [f32; 3])> {
    let points = motion_points(path);
    let pose = path_motion::aimed_pose(&points, task.rotate)?;
    let angles = if pose.angles.iter().all(|a| a.is_finite()) {
        pose.angles
    } else {
        points[0].angles
    };
    Some((pose.position, angles))
}

/// Resolves one resource's chunk stream, or `None` when it has no readable one.
fn resolve_one(content: &[u8], incoming: PendingTransform) -> Option<SceneResolution> {
    let file = bwd::parse(content).ok()?;
    let chunks = bwd_scene::scene_chunks(content, &file).ok()?;
    Some(bwd_scene::resolve_continuing(
        &chunks,
        bwd_scene::PLACEMENT_ROTATION_ORDER,
        incoming,
    ))
}

/// Resolves one visit and every resource it includes, in chunk order, returning
/// the accumulator standing when the visit's chunks ran out.
///
/// The recursion is as deep as the include graph and no deeper: the builder
/// terminates cycles and stops at [`bwd_graph::DEFAULT_MAX_DEPTH`], which is 64,
/// so non-de-duplicated ingest of authored data cannot drive this off the stack.
/// Shipped closures reach depth 2.
fn descend(
    visit: usize,
    children: &[Vec<usize>],
    graph: &bwd_graph::ResourceGraph,
    closure: &[(String, Vec<u8>)],
    resolved: &mut Vec<ResolvedResource>,
    incoming: PendingTransform,
    inherited_block: Option<Matrix4>,
) -> PendingTransform {
    let content = closure[visit].1.as_slice();
    let Ok(file) = bwd::parse(content) else {
        // No chunks read, so the accumulator stands exactly as it arrived. This
        // is the module's behaviour when its opener fails.
        return incoming;
    };
    let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
        return incoming;
    };

    // Each `INCL` in this resource takes the next child in chunk order. An
    // `INCL` the graph did not follow — a dynamic `^` name, a cycle, a name the
    // closure does not carry — has no child, and the accumulator passes it by
    // untouched, as it does in the module when the opener returns nothing.
    let mut remaining = children[visit].iter().copied().peekable();
    let resolution = bwd_scene::resolve_including_scoped(
        &chunks,
        bwd_scene::PLACEMENT_ROTATION_ORDER,
        incoming,
        inherited_block,
        |chunk_offset, standing, enclosing| {
            let takes_it = remaining.peek().is_some_and(|child| {
                graph.visits[*child].reference_chunk_offset == Some(chunk_offset)
            });
            if !takes_it {
                return standing;
            }
            // `peek` said there is one.
            let child = remaining.next().expect("peeked child");
            descend(
                child, children, graph, closure, resolved, standing, enclosing,
            )
        },
    );
    let pending = resolution.pending_transform;
    resolved[visit].resolution = Some(resolution);
    pending
}

/// Apply the original NAVP loader's active-block transform (0x1005EF9F).
/// Keep authored axes here; instantiation makes the single Z-basis conversion.
/// Heading is copied independently by the original and is not block-rotated.
pub fn transform_markers(
    records: &mut [bwd::NavigationMarkerRecord],
    resolution: &SceneResolution,
) {
    for record in records {
        if let Some(matrix) = resolution.marker_transforms.get(&record.chunk_offset) {
            let p = matrix.transform_point([
                f64::from(record.position_x),
                f64::from(record.position_y),
                f64::from(record.position_z),
            ]);
            record.position_x = p[0] as i32;
            record.position_y = p[1] as i32;
            record.position_z = p[2] as i32;
        }
    }
}

/// One placement bound to geometry and reduced to world-space triangles.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneInstance {
    /// Index into [`SceneResolution::placements`].
    pub placement: usize,
    pub geometry_id: i16,
    /// Vertices already carrying the build scale and the placement matrix.
    pub vertices: Vec<MeshVertex>,
    /// Triangle indices into `vertices`, with their surface data.
    pub triangles: Vec<crate::mesh::MeshTriangle>,
    /// The same geometry un-fanned. A textured draw needs the whole face,
    /// because the per-polygon V rebasing is a property of the submitted run;
    /// see [`crate::mesh::MeshFace`].
    pub faces: Vec<crate::mesh::MeshFace>,
    /// The per-axis build scale that was applied, for reporting.
    pub build_scale: [f32; 3],
    pub anisotropic: bool,
    /// **The model's parts**, in block order, when it has any: a wreck. Each
    /// is its own node in the original (`0x1007449D`–`0x100745D2`), which is
    /// what lets the removal throw a wreck apart piece by piece. Empty for
    /// every model that is not a wreck.
    pub parts: Vec<ScenePart>,
}

/// One part of a placed model: its run of [`SceneInstance::faces`] and the
/// point it hangs from, placed like the vertices. See
/// [`crate::mesh::MeshBlock::linkage`].
#[derive(Debug, Clone, PartialEq)]
pub struct ScenePart {
    pub faces: std::ops::Range<usize>,
    pub pivot: MeshVertex,
}

/// Why a placement produced no instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// The placement names no geometry.
    NoGeometry,
    /// The geometry identifier resolved to nothing the caller supplied.
    UnresolvedGeometry { geometry_id: i16 },
    /// A build scale of zero on some axis would collapse the model to a plane
    /// or a line. Reported rather than applied.
    ZeroScaleAxis { build_scale: [i32; 3] },
    /// The placement's space referred to a parent that was not resolved.
    UnresolvedSpace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssembledScene {
    pub instances: Vec<SceneInstance>,
    pub skipped: Vec<(usize, SkipReason)>,
    pub basis: Basis,
}

impl AssembledScene {
    pub fn triangle_count(&self) -> usize {
        self.instances.iter().map(|i| i.triangles.len()).sum()
    }

    pub fn vertex_count(&self) -> usize {
        self.instances.iter().map(|i| i.vertices.len()).sum()
    }

    /// Placements skipped because their geometry identifier resolved to
    /// nothing. **The acceptance criterion for an assembled world is that this
    /// is zero**, so it is a named accessor rather than a filter a caller has
    /// to remember to write.
    pub fn unresolved_geometry(&self) -> usize {
        self.skipped
            .iter()
            .filter(|(_, r)| matches!(r, SkipReason::UnresolvedGeometry { .. }))
            .count()
    }
}

/// Apply the build scale to a model vertex.
///
/// Separate and public because it is the one place the anisotropy is honoured,
/// and a test that pins it is worth more than a comment saying it matters.
/// The build scale is **vertex-space and position-only**. The texel pair rides
/// through untouched, which is not an omission: the loader pushes the three
/// position components through a scale and a bias and pushes the texel pair
/// raw, and that asymmetry is what identified the pair. Scaling a texel
/// coordinate by a build scale would retile every anisotropically placed
/// object's image.
pub fn scaled_vertex(vertex: MeshVertex, scale: [f32; 3], bias: [f32; 3]) -> MeshVertex {
    MeshVertex {
        x: vertex.x * scale[0] + bias[0],
        y: vertex.y * scale[1] + bias[1],
        z: vertex.z * scale[2] + bias[2],
        ..vertex
    }
}

fn transform(matrix: &Matrix4, vertex: MeshVertex) -> MeshVertex {
    let [x, y, z] = matrix.transform_point([
        f64::from(vertex.x),
        f64::from(vertex.y),
        f64::from(vertex.z),
    ]);
    MeshVertex {
        x: x as f32,
        y: y as f32,
        z: z as f32,
        ..vertex
    }
}

/// The basis change as a matrix, so a placement transform can be taken into the
/// same frame the vertices are converted into.
///
/// [`Basis::RightHandedNegatedZ`] negates `Z`; the authored basis changes
/// nothing. It is its own inverse either way, which is what lets
/// [`world_matrices`] conjugate with a single value.
fn basis_matrix(basis: Basis) -> Matrix4 {
    let mut matrix = Matrix4::IDENTITY;
    if basis == Basis::RightHandedNegatedZ {
        matrix.rows[2][2] = -1.0;
    }
    matrix
}

/// Every placement's world matrix, or `None` where its space did not resolve.
///
/// **A parented placement composes with its parent's world matrix, not with
/// identity.** That is the whole content of this function, and getting it wrong is
/// not subtle in aggregate and very subtle per part: a chassis whose parts each sit
/// at their own local offset still has a Mech-shaped bounding box, a head on top and
/// feet symmetric about the centre line — while the toes float halfway up the shins
/// and the arms hang at knee height, because a foot's offset is authored relative to
/// the lower leg and never composed through it.
///
/// One forward pass suffices. A parent is always registered before the child that
/// names it — the reader's registry lookup runs against what it has already seen —
/// so `resolution.placements` is in dependency order and a parent's matrix is
/// available by the time any child asks for it. A parent that resolved to nothing
/// propagates `None` rather than quietly degrading to identity, because a limb placed
/// at its local offset is a worse answer than a limb left out.
///
/// # The placement transform takes the same basis change as the vertices
///
/// This is the second half of that rule and it was missing. A placement's
/// translation is authored in the same frame as the vertices it places, so a
/// converter that negates `Z` in the geometry and not in the transform has
/// **mirrored every part inside its own local frame and then offset it in the
/// unmirrored one**. The two disagree by `2 * translation.z` per part.
///
/// The matrix is therefore conjugated: with `B` the basis change,
///
/// ```text
/// v_out = B * (M * v_authored) = (B * M * B) * (B * v_authored)
/// ```
///
/// and the mesh builder has already supplied `B * v_authored`. `B` is its own
/// inverse, so one value serves for both sides. Conjugation also turns the
/// rotation the right way round, which matters for scenes even though no chassis
/// placement carries one.
///
/// **What it looked like before it was found.** Vertical stacking was right,
/// left and right were right, the bounding box was Mech-shaped and the model
/// stood on its own origin — because `Y` and `X` were never in question. Only the
/// front-to-back arrangement was wrong, and only by twice each part's authored
/// `z`, so it was worst on whatever is authored furthest from the centre line.
/// On a Mech that is the feet, which came out detached from the shins entirely.
///
/// Two things measure it. Across the archive's 322 limb joints — thigh to shin,
/// shin to each toe — the mean separation between the two parts' bounding boxes
/// falls from **10.9 units to 4.0**, and the count separated at all from 54 to
/// 34. And a rendered Timber Wolf, Crab and Sentinel go from feet floating in
/// mid-air behind the legs to feet under them; that is the stronger evidence and
/// it is the project owner's original report.
///
/// A bounding-box gap understates it, because two boxes can overlap while the
/// parts they bound do not touch. It is used here because it is cheap and
/// one-sided: it can only under-report, so an improvement in it is real.
/// Public because a pose needs it. This is the repository's counterpart of the
/// original's `0x1005AE3C`, which recomputes `parent_world x local` down a
/// subtree and is the only steady-state writer of a node's world position — so
/// anything that wants to move one node and carry its children needs the same
/// matrices this produces. See
/// `docs/reverse-engineering/node-transform-readers.md`.
pub fn world_matrices(resolution: &SceneResolution, basis: Basis) -> Vec<Option<Matrix4>> {
    spaces_and_worlds(resolution, basis).1
}

/// **The space each placement sits in**: the matrix its own local matrix is
/// composed with to make [`world_matrices`], or `None` where it did not
/// resolve. A runtime that sets a placement's local transform — a path task
/// does, through `0x1005A79B` and `0x1005AACC` — composes the new local with
/// this.
pub fn placement_spaces(resolution: &SceneResolution, basis: Basis) -> Vec<Option<Matrix4>> {
    spaces_and_worlds(resolution, basis).0
}

/// A placement's local matrix in the given basis, `B · T · R · B`.
pub fn local_matrix(
    placement: &mercs_formats::bwd_scene::ResolvedPlacement,
    order: mercs_formats::bwd_scene::RotationOrder,
    basis: Basis,
) -> Matrix4 {
    let change = basis_matrix(basis);
    let authored_local =
        Matrix4::translation(placement.record.translation.map(f64::from)).multiply(
            &Matrix4::rotation(placement.record.rotation_degrees(), order),
        );
    change.multiply(&authored_local).multiply(&change)
}

type SpacesAndWorlds = (Vec<Option<Matrix4>>, Vec<Option<Matrix4>>);

fn spaces_and_worlds(resolution: &SceneResolution, basis: Basis) -> SpacesAndWorlds {
    let change = basis_matrix(basis);
    let mut spaces: Vec<Option<Matrix4>> = Vec::with_capacity(resolution.placements.len());
    let mut matrices: Vec<Option<Matrix4>> = Vec::with_capacity(resolution.placements.len());
    for placement in &resolution.placements {
        // The reader already decided which space this placement sits in;
        // re-deciding here would be a second opinion on a settled question.
        let space_matrix = match placement.space {
            // Authored, so it takes the basis change here. A parent's does not:
            // it was conjugated when it was built, and conjugation distributes
            // over the product, so composing two already-conjugated matrices is
            // the conjugate of their product.
            PlacementSpace::Block { block } => resolution
                .blocks
                .get(block)
                .map(|b| change.multiply(&b.world_matrix).multiply(&change)),
            // The parent already carries the block matrix, so this composes with the
            // parent and nothing else. Applying the block matrix here as well would
            // apply it twice.
            PlacementSpace::ParentInstance { placement: parent } => {
                matrices.get(parent).copied().flatten()
            }
            PlacementSpace::Unattached => Some(
                resolution
                    .inherited_block
                    .map_or(Matrix4::IDENTITY, |m| change.multiply(&m).multiply(&change)),
            ),
        };
        let local = local_matrix(placement, resolution.rotation_order, basis);
        matrices.push(space_matrix.map(|space| space.multiply(&local)));
        spaces.push(space_matrix);
    }
    (spaces, matrices)
}

/// Every placement's world-space origin, or `None` where its space did not
/// resolve.
///
/// **For a placement that carries no geometry**, which is the only kind that has
/// no entry in an [`AssembledScene`]. A chassis authors bare articulation and
/// marker nodes — a Timber Wolf resolves 126 placements and draws 15 — and a
/// marker's whole content is *where it is*. Reading that off the assembled
/// instances is impossible by construction: they are exactly the placements that
/// are not markers.
///
/// The origin is the world matrix applied to the local origin, so it carries the
/// same basis change [`assemble`] gives the vertices and is in the same frame as
/// them. The build scale is not applied: it scales the geometry *inside* a
/// placement and a node's own origin is not inside itself.
#[must_use]
pub fn placement_origins(resolution: &SceneResolution, basis: Basis) -> Vec<Option<[f32; 3]>> {
    world_matrices(resolution, basis)
        .into_iter()
        .map(|matrix| {
            matrix.map(|matrix| {
                let [x, y, z] = matrix.transform_point([0.0, 0.0, 0.0]);
                [x as f32, y as f32, z as f32]
            })
        })
        .collect()
}

/// Bind every placement in a resolved scene to geometry and place it in world
/// space.
///
/// `geometry` supplies a mesh for a geometry identifier. A caller that cannot
/// supply one returns `None`, and the placement is skipped and reported rather
/// than silently dropped.
pub fn assemble<F>(resolution: &SceneResolution, basis: Basis, mut geometry: F) -> AssembledScene
where
    F: FnMut(i16) -> Option<Mesh>,
{
    let mut instances = Vec::new();
    let mut skipped = Vec::new();
    let mut cache: HashMap<i16, Option<Mesh>> = HashMap::new();

    // **Every** placement's world matrix, computed before any of them is bound to
    // geometry.
    //
    // Two reasons it cannot be folded into the loop below. A placement's parent may
    // carry no geometry of its own — a bare articulation node — and would be skipped
    // before its matrix was ever computed, stranding every child under it. And a
    // chain is only as good as its deepest link: composing against a parent that was
    // itself never composed silently places a whole limb at its local offset, which
    // is a plausible-looking Mech with its feet halfway up its shins.
    let world_matrices = world_matrices(resolution, basis);

    for placement in &resolution.placements {
        let id = placement.record.geometry_id;
        if id <= 0 {
            skipped.push((placement.index, SkipReason::NoGeometry));
            continue;
        }

        let raw_scale = placement.record.build_scale;
        if raw_scale.contains(&0) {
            skipped.push((
                placement.index,
                SkipReason::ZeroScaleAxis {
                    build_scale: raw_scale,
                },
            ));
            continue;
        }

        let Some(world) = world_matrices[placement.index] else {
            skipped.push((placement.index, SkipReason::UnresolvedSpace));
            continue;
        };

        let mesh = cache.entry(id).or_insert_with(|| geometry(id)).clone();
        let Some(mesh) = mesh else {
            skipped.push((
                placement.index,
                SkipReason::UnresolvedGeometry { geometry_id: id },
            ));
            continue;
        };

        let scale = [
            raw_scale[0] as f32,
            raw_scale[1] as f32,
            raw_scale[2] as f32,
        ];
        let anisotropic = scale[0] != scale[1] || scale[1] != scale[2];

        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        let mut faces = Vec::new();
        let mut parts = Vec::new();
        // **One alternative, every part.** A `POLY`'s blocks are not all pieces
        // of one model: those the loader chains are *alternatives* and the draw
        // takes exactly one of them. Concatenating them drew a wall together with
        // the coarser wall it is replaced by, which is 23,078 of the archive's
        // 198,078 faces and looked like rubble heaped against the compound's
        // fence. See [`Mesh::chain_entry_for`].
        //
        // **The depth passed is zero**, which asks for the nearest alternative.
        // A world is assembled once and drawn from everywhere, so there is no one
        // depth to select at; every shipped chain keys its nearest entry at `1`
        // and the next at 13,000 or more, which the frame's own scale puts at
        // 39,000 units or further — past the fog on the maps measured. Selecting
        // per frame is the remaining half and belongs to the renderer, which
        // already carries a depth per body.
        for block in mesh.drawn_blocks(0.0) {
            let base = vertices.len() as u32;
            for v in &block.vertices {
                vertices.push(transform(&world, scaled_vertex(*v, scale, DEFAULT_BIAS)));
            }
            for t in &block.triangles {
                let mut moved = *t;
                moved.indices = [
                    t.indices[0] + base,
                    t.indices[1] + base,
                    t.indices[2] + base,
                ];
                triangles.push(moved);
            }
            let first_face = faces.len();
            for f in &block.faces {
                let mut moved = *f;
                for index in &mut moved.indices[..moved.corners] {
                    *index += base;
                }
                faces.push(moved);
            }
            if let Some([x, y, z]) = block.linkage {
                parts.push(ScenePart {
                    faces: first_face..faces.len(),
                    pivot: transform(
                        &world,
                        scaled_vertex(MeshVertex::at(x, y, z), scale, DEFAULT_BIAS),
                    ),
                });
            }
        }

        instances.push(SceneInstance {
            placement: placement.index,
            geometry_id: id,
            vertices,
            triangles,
            faces,
            build_scale: scale,
            anisotropic,
            parts,
        });
    }

    AssembledScene {
        instances,
        skipped,
        basis,
    }
}

/// The ground: one flat quad at world `Y = 0`, recentred on the viewer.
///
/// The engine has **no heightfield and no terrain lattice**. This is the whole
/// of its ground.
pub fn ground_quad(centre_x: f32, centre_z: f32, half_extent: f32) -> [MeshVertex; 4] {
    [
        MeshVertex::at(centre_x - half_extent, 0.0, centre_z - half_extent),
        MeshVertex::at(centre_x + half_extent, 0.0, centre_z - half_extent),
        MeshVertex::at(centre_x + half_extent, 0.0, centre_z + half_extent),
        MeshVertex::at(centre_x - half_extent, 0.0, centre_z + half_extent),
    ]
}

#[cfg(test)]
#[path = "scene_scope_tests.rs"]
mod scope_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    fn vertex(x: f32, y: f32, z: f32) -> MeshVertex {
        MeshVertex::at(x, y, z)
    }

    fn the_default_scale_leaves_a_vertex_alone() {
        let v = vertex(3.0, -4.0, 5.0);
        assert_eq!(scaled_vertex(v, DEFAULT_SCALE, DEFAULT_BIAS), v);
    }

    /// The hazard this module exists for. Over half the non-unit placements are
    /// anisotropic, so a scalar scale is wrong more often than it is right.
    fn an_anisotropic_scale_is_applied_per_axis() {
        let v = vertex(1.0, 1.0, 1.0);
        let scaled = scaled_vertex(v, [3.0, 2.0, 12.0], DEFAULT_BIAS);
        assert_eq!((scaled.x, scaled.y, scaled.z), (3.0, 2.0, 12.0));
    }

    fn the_bias_is_additive_and_applied_after_the_scale() {
        let scaled = scaled_vertex(vertex(2.0, 2.0, 2.0), [10.0, 1.0, 1.0], [1.0, 5.0, -3.0]);
        assert_eq!((scaled.x, scaled.y, scaled.z), (21.0, 7.0, -1.0));
    }

    fn the_ground_is_one_flat_quad_at_y_zero() {
        let quad = ground_quad(100.0, -50.0, 10.0);
        assert!(quad.iter().all(|v| v.y == 0.0), "the ground is not flat");
        // Recentred on the viewer rather than fixed at the origin.
        let mean_x: f32 = quad.iter().map(|v| v.x).sum::<f32>() / 4.0;
        let mean_z: f32 = quad.iter().map(|v| v.z).sum::<f32>() / 4.0;
        assert_eq!((mean_x, mean_z), (100.0, -50.0));
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `scaled_vertex` and `ground_quad`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_vertex_scale_and_the_ground_quad_as_these_rows_say() {
        run_rows(&[
            (
                "the_default_scale_leaves_a_vertex_alone",
                the_default_scale_leaves_a_vertex_alone,
            ),
            (
                "an_anisotropic_scale_is_applied_per_axis",
                an_anisotropic_scale_is_applied_per_axis,
            ),
            (
                "the_bias_is_additive_and_applied_after_the_scale",
                the_bias_is_additive_and_applied_after_the_scale,
            ),
            (
                "the_ground_is_one_flat_quad_at_y_zero",
                the_ground_is_one_flat_quad_at_y_zero,
            ),
        ]);
    }

    /// A mesh of one vertex and one degenerate triangle, so a placement produces
    /// exactly one point whose position can be asserted.
    fn one_vertex_mesh() -> Mesh {
        Mesh {
            basis: Basis::RightHandedNegatedZ,
            blocks: vec![crate::mesh::MeshBlock {
                name: "PART".into(),
                vertices: vec![vertex(0.0, 0.0, 0.0)],
                triangles: vec![crate::mesh::MeshTriangle {
                    indices: [0, 0, 0],
                    surface_word: 0,
                    class: mercs_formats::poly::SurfaceClass::from_nibble(0),
                    biased_channel: 0x100,
                }],
                faces: vec![crate::mesh::MeshFace {
                    indices: [0; crate::mesh::MAX_FACE_INDICES],
                    corners: 3,
                    surface_word: 0,
                    class: mercs_formats::poly::SurfaceClass::from_nibble(0),
                    biased_channel: 0x100,
                    normal_corners: [0, 1, 2],
                }],
                degenerate_faces: 0,
                truncated_faces: 0,
                chain_threshold: None,
                linkage: None,
            }],
        }
    }

    fn empty_resolution() -> SceneResolution {
        SceneResolution {
            inherited_block: None,
            marker_transforms: Default::default(),
            rotation_order: mercs_formats::bwd_scene::PLACEMENT_ROTATION_ORDER,
            blocks: Vec::new(),
            placements: Vec::new(),
            model_state_slots: Vec::new(),
            actor_markers: Vec::new(),
            namespaces: Vec::new(),
            languages: Default::default(),
            max_block_depth: 0,
            block_slots_used: 0,
            else_block_chunks: 0,
            pending_transform: PendingTransform::NONE,
            issues: Vec::new(),
        }
    }

    /// One placement translated by `translation`, attached however `space` says.
    fn placement(
        index: usize,
        translation: [i32; 3],
        space: PlacementSpace,
    ) -> mercs_formats::bwd_scene::ResolvedPlacement {
        use mercs_formats::bwd_scene::{PlacementRecord, ResolvedAttachment, ResolvedPlacement};
        ResolvedPlacement {
            index,
            record: PlacementRecord {
                chunk_offset: index as u64,
                authored_instance_key: index as i16,
                authored_attachment: -1,
                authored_node_kind: -1,
                build_scale: [1, 1, 1],
                rotation: [0, 0, 0],
                translation,
                authored_build_parameter: 0,
                build_parameter: 0,
                flags: 0,
                geometry_id: 1,
            },
            block: None,
            model_state_slot: None,
            namespace_base: 0,
            instance_key: index as i32,
            attachment: ResolvedAttachment::Unparented,
            space,
            node_kind: 4,
            node_kind_clamped: true,
        }
    }

    /// **A parented placement composes with its parent's world matrix.** This is
    /// the test the assembler did not have: it looked its parent up, confirmed it
    /// existed, and then used identity — so every part of a chassis sat at its own
    /// local offset and a Timber Wolf's feet floated halfway up its shins.
    ///
    /// Three deep on purpose. A two-deep chain passes even if only the immediate
    /// parent's *local* transform is applied; the grandchild is what distinguishes
    /// composing the chain from composing one link of it.
    #[test]
    fn a_parented_placement_composes_through_its_whole_ancestor_chain() {
        let mut resolution = empty_resolution();
        resolution.placements = vec![
            placement(0, [100, 0, 0], PlacementSpace::Unattached),
            placement(
                1,
                [0, 20, 0],
                PlacementSpace::ParentInstance { placement: 0 },
            ),
            placement(
                2,
                [0, 0, 3],
                PlacementSpace::ParentInstance { placement: 1 },
            ),
        ];
        let one_vertex = one_vertex_mesh();
        let scene = assemble(&resolution, Basis::RightHandedNegatedZ, |_| {
            Some(one_vertex.clone())
        });
        assert_eq!(scene.instances.len(), 3, "{:?}", scene.skipped);
        let at = |index: usize| {
            let v = scene.instances[index].vertices[0];
            (v.x, v.y, v.z)
        };
        assert_eq!(at(0), (100.0, 0.0, 0.0), "the root sits at its own offset");
        assert_eq!(at(1), (100.0, 20.0, 0.0), "the child adds the root's");
        // The grandchild's own offset is the only one on `z`, so it is also what
        // says the basis change reached the transform: authored `+3` converts to
        // `-3` under a basis that negates `z`. See the companion assertion below.
        assert_eq!(
            at(2),
            (100.0, 20.0, -3.0),
            "and the grandchild adds both ancestors', not just its parent's"
        );

        // The same chain in the authored basis, where nothing is converted. The
        // pair is the point: the `z` difference is the conversion and not an
        // arithmetic slip in the chain, because `x` and `y` are identical.
        let authored = assemble(&resolution, Basis::LeftHandedAsAuthored, |_| {
            Some(one_vertex.clone())
        });
        let authored_at = |index: usize| {
            let v = authored.instances[index].vertices[0];
            (v.x, v.y, v.z)
        };
        assert_eq!(authored_at(0), (100.0, 0.0, 0.0));
        assert_eq!(authored_at(1), (100.0, 20.0, 0.0));
        assert_eq!(authored_at(2), (100.0, 20.0, 3.0));
    }

    /// **A placement transform takes the same basis change as the vertices it
    /// places**, and this is the test that was missing while they disagreed.
    ///
    /// The failure it pins is not visible in a bounding box, in a part count, in a
    /// symmetry check or in the vertical stacking — the converter negates `z` and
    /// only `z`, so everything about a model except its front-to-back arrangement
    /// survives the fault intact. What it does do is offset every part by twice its
    /// authored `z`, which is worst on the parts authored furthest from the centre
    /// line: legs and feet.
    #[test]
    fn a_placement_offset_is_converted_the_same_way_its_vertices_are() {
        let mut resolution = empty_resolution();
        resolution.placements = vec![placement(0, [7, 11, 13], PlacementSpace::Unattached)];

        // A vertex at the mesh's own origin measures the transform alone.
        let converted = assemble(&resolution, Basis::RightHandedNegatedZ, |_| {
            Some(one_vertex_mesh())
        });
        let v = converted.instances[0].vertices[0];
        assert_eq!((v.x, v.y, v.z), (7.0, 11.0, -13.0));

        let authored = assemble(&resolution, Basis::LeftHandedAsAuthored, |_| {
            Some(one_vertex_mesh())
        });
        let a = authored.instances[0].vertices[0];
        assert_eq!((a.x, a.y, a.z), (7.0, 11.0, 13.0));

        // And the conversion is an involution, so applying it to the transform
        // and to the vertices puts the two in the same frame rather than in two.
        assert_eq!(basis_matrix(Basis::RightHandedNegatedZ).rows[2][2], -1.0);
        assert_eq!(basis_matrix(Basis::LeftHandedAsAuthored).rows[2][2], 1.0);
    }

    /// A parent whose own space did not resolve leaves its children out rather than
    /// placing them at their local offsets. A limb at the wrong place reads as a
    /// simulation bug; a missing limb reads as a missing asset, which is what it is.
    #[test]
    fn a_child_of_an_unresolved_parent_is_skipped_rather_than_misplaced() {
        let mut resolution = empty_resolution();
        resolution.placements = vec![
            // Names a block that does not exist, so its own space is unresolved.
            placement(0, [100, 0, 0], PlacementSpace::Block { block: 7 }),
            placement(
                1,
                [0, 20, 0],
                PlacementSpace::ParentInstance { placement: 0 },
            ),
        ];
        let scene = assemble(&resolution, Basis::RightHandedNegatedZ, |_| {
            Some(one_vertex_mesh())
        });
        assert!(scene.instances.is_empty());
        assert_eq!(scene.skipped.len(), 2, "both, and for the same reason");
        assert!(
            scene
                .skipped
                .iter()
                .all(|(_, reason)| matches!(reason, SkipReason::UnresolvedSpace))
        );
    }

    #[test]
    fn an_empty_scene_assembles_to_nothing_without_failing() {
        let resolution = SceneResolution {
            inherited_block: None,
            marker_transforms: Default::default(),
            rotation_order: mercs_formats::bwd_scene::PLACEMENT_ROTATION_ORDER,
            blocks: Vec::new(),
            placements: Vec::new(),
            model_state_slots: Vec::new(),
            actor_markers: Vec::new(),
            namespaces: Vec::new(),
            languages: Default::default(),
            max_block_depth: 0,
            block_slots_used: 0,
            else_block_chunks: 0,
            pending_transform: PendingTransform::NONE,
            issues: Vec::new(),
        };
        let scene = assemble(&resolution, Basis::RightHandedNegatedZ, |_| None);
        assert!(scene.instances.is_empty());
        assert_eq!(scene.unresolved_geometry(), 0);
        assert_eq!(scene.triangle_count(), 0);
    }
}
