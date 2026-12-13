//! Decoded `POLY` geometry converted into a form a renderer can draw.
//!
//! Two decisions from the specifications are applied here and nowhere else, so
//! that a caller cannot get them wrong by omission:
//!
//! - **Chirality.** Authored model space is left-handed — X right, Y up, Z
//!   forward. A right-handed renderer needs exactly one axis negated, and it
//!   must be **Z**: negating X would swap the subject's left and right and
//!   produce a permanently inside-out world that still looks plausible. See
//!   `docs/reverse-engineering/model-space-chirality.md`.
//! - **Primitive assembly.** A face is a convex triangle fan anchored at its
//!   first vertex, confirmed by two independently written plugin emitters. It
//!   is a contract property, not a device convention. See
//!   `docs/formats/render-vertex.md`.

use mercs_formats::poly::{self, PolyResource, SurfaceClass};

/// Which basis the caller's renderer uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The authored basis, reproduced verbatim: X right, Y up, Z forward.
    LeftHandedAsAuthored,
    /// X right, Y up, Z **backward**, reached by negating Z alone.
    RightHandedNegatedZ,
}

/// A vertex ready for a renderer. Positions stay in archive units: `POLY`
/// carries no scale of its own, so applying one here would invent it.
///
/// The two texel fields are the record's trailing halfwords carried through
/// **unchanged**, and that is the point rather than an implementation detail.
/// The loader pushes six arguments to the model builder; the three position
/// components are each multiplied by a build scale and offset by a build bias
/// on the three instruction pairs immediately above the call, and the texel
/// pair is pushed raw. Being the only two of the six that no build transform
/// touches is what identified them as texel coordinates. See
/// `docs/formats/poly.md`, *The trailing halfwords are texel coordinates*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Texel U in the image the face binds, stored exactly as the archive
    /// holds it. **Absolute, not normalised**: shipped values reach 18,900
    /// against images at most 128 texels across, because a face may tile its
    /// image hundreds of times. Normalising is submission-time work and needs
    /// the bound image's dimensions, which a geometry record does not name.
    pub texel_u: i16,
    /// Texel V, on the same terms as [`MeshVertex::texel_u`].
    pub texel_v: i16,
}

impl MeshVertex {
    /// A vertex at a position, with texel coordinates of zero.
    ///
    /// For geometry this project constructs rather than decodes — the ground
    /// quad, test fixtures — where there is no authored texel pair to carry and
    /// inventing one would be worse than a zero that is visibly a placeholder.
    pub fn at(x: f32, y: f32, z: f32) -> Self {
        Self {
            x,
            y,
            z,
            texel_u: 0,
            texel_v: 0,
        }
    }
}

/// One triangle, with the surface information the material pass needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshTriangle {
    pub indices: [u32; 3],
    /// The raw surface word, retained so nothing downstream has to re-derive it.
    pub surface_word: u16,
    /// The 4-bit surface class.
    pub class: SurfaceClass,
    /// Texture channel biased by `+0x100`, as the runtime table is addressed.
    pub biased_channel: u16,
}

/// The most index slots a face record physically stores: seven, for a wide
/// record. See `docs/formats/poly.md`, *Face record and its variable stride*.
pub const MAX_FACE_INDICES: usize = 7;

/// One face, kept whole alongside the fan it produces.
///
/// The fan is what a rasteriser draws, but it is **not** the unit the original
/// submits, and one recovered rule depends on the difference. For an image
/// whose mode word is non-zero the engine rebases every corner's V on the
/// *polygon's* own minimum V, computed over the run being submitted and stored
/// nowhere. Compute that over one triangle of a quad's fan instead and the two
/// halves of the quad get different offsets, which puts a visible step along the
/// shared diagonal of every such face — and 36 percent of shipped faces carry
/// more than three indices.
///
/// So the face survives conversion. A consumer that only wants triangles can
/// keep ignoring it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshFace {
    /// Vertex indices in authored order, of which the first
    /// [`MeshFace::corners`] are live.
    pub indices: [u32; MAX_FACE_INDICES],
    pub corners: usize,
    /// The raw surface word, retained so nothing downstream has to re-derive it.
    pub surface_word: u16,
    pub class: SurfaceClass,
    /// Texture channel biased by `+0x100`, as the runtime table is addressed.
    pub biased_channel: u16,
    /// **The three corners the face's normal is taken from**, positions within
    /// this face, in the order the normal `(c1 − c0) × (c2 − c0)` wants them.
    /// See [`normal_corners`]. `[0, 1, 2]` for a triangle.
    pub normal_corners: [u8; 3],
}

impl MeshFace {
    pub fn live_indices(&self) -> &[u32] {
        &self.indices[..self.corners]
    }
}

/// One decoded geometry block.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshBlock {
    pub name: String,
    pub vertices: Vec<MeshVertex>,
    pub triangles: Vec<MeshTriangle>,
    /// The same geometry as [`MeshBlock::triangles`], un-fanned. See
    /// [`MeshFace`] for why both are kept.
    pub faces: Vec<MeshFace>,
    /// Faces that produced no triangle because they carried fewer than three
    /// indices. Not an error; the original emits nothing for them either.
    pub degenerate_faces: usize,
    /// Faces whose declared index count exceeded the slots actually stored.
    /// The original reads only what is stored, and so does this.
    pub truncated_faces: usize,
    /// This block's key in the node's chain of **alternative** meshes, or `None`
    /// when the block is not a chain entry.
    ///
    /// **A chain entry is an alternative, not a part.** The loader hangs every
    /// block whose flags have `0x1000` set and `0x2000` clear off one scene node
    /// in ascending key order, and the model draw `0x10055950` walks that chain
    /// and takes **exactly one** of them: the entry with the largest key at or
    /// below `depth / K`. A reader that concatenates them draws a model on top of
    /// its own coarser alternatives. See `docs/formats/poly.md`, *The block-name
    /// suffix is a mesh switch key*, and [`Mesh::chain_entry_for`].
    ///
    /// Blocks with `0x2000` set are **parts** and carry `None` here: a wreck is
    /// several pieces and all of them are drawn.
    pub chain_threshold: Option<f32>,
    /// **Where a part sits in its model**, in this mesh's basis: the block's
    /// withheld linkage vertex, which the loader makes the local translation
    /// of the part's own child node (`0x1007452A`–`0x10074554`), the part's
    /// geometry being authored about that node. [`MeshBlock::vertices`]
    /// already carry it; it is kept as the part's pivot, which is what a
    /// thrown part turns about. `None` for a block that is not a part.
    ///
    /// Only wrecks author parts — the 401 `SC`, `TC` and `VC` resources in
    /// the archive, every one with a non-zero linkage — so this moves nothing
    /// else. Before it was read, every wreck drew its parts stacked at the
    /// model's origin.
    pub linkage: Option<[f32; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub blocks: Vec<MeshBlock>,
    pub basis: Basis,
}

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.blocks.iter().map(|b| b.vertices.len()).sum()
    }

    pub fn triangle_count(&self) -> usize {
        self.blocks.iter().map(|b| b.triangles.len()).sum()
    }

    /// Blocks with no geometry at all.
    ///
    /// Worth asking about rather than ignoring: the most detailed level of
    /// several chassis is an **empty envelope**, and a loader that silently
    /// draws nothing for it looks like a missing model rather than a fallback
    /// that should have been taken.
    pub fn empty_blocks(&self) -> usize {
        self.blocks.iter().filter(|b| b.vertices.is_empty()).count()
    }

    /// How many of this mesh's blocks are alternatives rather than parts.
    #[must_use]
    pub fn chain_entries(&self) -> usize {
        self.blocks
            .iter()
            .filter(|b| b.chain_threshold.is_some())
            .count()
    }

    /// The one chain entry the model draw would take at `scaled_depth`, by index.
    ///
    /// **The chain holds alternatives and the draw takes one.** `0x10055950`
    /// walks the node's chain: a first entry keyed zero is taken outright,
    /// otherwise it advances while the entry's key is at or below the depth it
    /// was given and keeps the last entry it passed. So the answer is the entry
    /// with the largest key not exceeding `scaled_depth`, and the nearest entry
    /// when none qualifies — the chain is never empty-handed.
    ///
    /// `scaled_depth` is the draw's `depth / K`, where
    /// `K = halfwidth_px × fov_factor / (detail × 160)`; the caller owns that
    /// conversion because it is a property of the frame and not of the model.
    /// Passing zero asks for the nearest alternative, which is what every shipped
    /// chain keys at `1`.
    ///
    /// `None` when the mesh has no chain entries at all, which is most of them:
    /// 685 of the archive's 9,153 `POLY` resources carry more than one.
    #[must_use]
    pub fn chain_entry_for(&self, scaled_depth: f32) -> Option<usize> {
        let mut chosen: Option<(usize, f32)> = None;
        for (index, block) in self.blocks.iter().enumerate() {
            let Some(key) = block.chain_threshold else {
                continue;
            };
            match chosen {
                // The first entry stands until something farther qualifies, so a
                // depth below every key still draws the nearest model.
                None => chosen = Some((index, key)),
                Some((_, best)) if key <= scaled_depth && key > best => {
                    chosen = Some((index, key));
                }
                Some(_) => {}
            }
        }
        chosen.map(|(index, _)| index)
    }

    /// The blocks this mesh draws at `scaled_depth`: every part, plus the one
    /// alternative [`Mesh::chain_entry_for`] chooses.
    pub fn drawn_blocks(&self, scaled_depth: f32) -> impl Iterator<Item = &MeshBlock> {
        let chosen = self.chain_entry_for(scaled_depth);
        self.blocks
            .iter()
            .enumerate()
            .filter(move |(index, block)| block.chain_threshold.is_none() || Some(*index) == chosen)
            .map(|(_, block)| block)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshError {
    Geometry(String),
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeshError::Geometry(detail) => write!(f, "geometry could not be decoded: {detail}"),
        }
    }
}

impl std::error::Error for MeshError {}

/// Convert a parsed `POLY` resource into renderable geometry.
pub fn build(resource: &PolyResource, basis: Basis) -> Mesh {
    let z_sign = match basis {
        Basis::LeftHandedAsAuthored => 1.0,
        Basis::RightHandedNegatedZ => -1.0,
    };

    let blocks = resource
        .blocks
        .iter()
        .map(|block| {
            let linkage = block
                .linkage_vertex
                .as_ref()
                .filter(|_| block.flags & poly::FLAG_LINKAGE_VERTEX != 0)
                .map(|v| [v.x as f32, v.y as f32, v.z as f32 * z_sign]);
            let [lx, ly, lz] = linkage.unwrap_or([0.0; 3]);
            let vertices: Vec<MeshVertex> = block
                .vertices
                .iter()
                .map(|v| MeshVertex {
                    x: v.x as f32 + lx,
                    y: v.y as f32 + ly,
                    z: v.z as f32 * z_sign + lz,
                    // Untouched by the basis change as well as by the build
                    // scale: negating Z mirrors the model, and mirroring a
                    // model does not mirror the image mapped onto it.
                    texel_u: v.word_0c,
                    texel_v: v.word_0e,
                })
                .collect();

            let mut triangles = Vec::new();
            let mut faces = Vec::new();
            let mut degenerate_faces = 0usize;
            let mut truncated_faces = 0usize;

            for face in &block.faces {
                if face.declared_count_exceeds_slots() {
                    truncated_faces += 1;
                }
                let slots = face.declared_slots();
                if slots.len() < 3 {
                    degenerate_faces += 1;
                    continue;
                }
                let surface = face.surface();
                let mut indices = [0u32; MAX_FACE_INDICES];
                let corners = slots.len().min(MAX_FACE_INDICES);
                for (slot, index) in slots.iter().take(corners).zip(indices.iter_mut()) {
                    *index = u32::from(*slot);
                }
                let located: Vec<(u32, [f32; 3])> = slots
                    .iter()
                    .take(corners)
                    .map(|slot| {
                        let at = vertices
                            .get(usize::from(*slot))
                            .map_or([0.0; 3], |v| [v.x, v.y, v.z]);
                        (u32::from(*slot), at)
                    })
                    .collect();
                faces.push(MeshFace {
                    indices,
                    corners,
                    surface_word: face.surface_word,
                    class: surface.class(),
                    biased_channel: surface.biased_channel(),
                    normal_corners: normal_corners(&located),
                });
                // Convex fan anchored at the first index.
                for i in 0..slots.len() - 2 {
                    triangles.push(MeshTriangle {
                        indices: [
                            u32::from(slots[0]),
                            u32::from(slots[i + 1]),
                            u32::from(slots[i + 2]),
                        ],
                        surface_word: face.surface_word,
                        class: surface.class(),
                        biased_channel: surface.biased_channel(),
                    });
                }
            }

            MeshBlock {
                name: block.name.clone(),
                vertices,
                triangles,
                faces,
                degenerate_faces,
                truncated_faces,
                // `name_suffix` is already the loader's own gate: it answers
                // `None` unless `0x1000` is set with `0x2000` clear, which is
                // exactly the pair that makes a block a chain entry.
                chain_threshold: block.name_suffix().and_then(|s| s.chain_threshold),
                linkage,
            }
        })
        .collect();

    Mesh { blocks, basis }
}

/// **Which three corners a face's normal is taken from**, as the model loader
/// chooses them: `0x10004127`, called for every face by `0x10003DF0`, which
/// writes the model-space normal the re-skin rotates and the back-face cull and
/// the lighting read.
///
/// **Not the first three.** A triangle takes corners 0, 1 and 2. A larger
/// polygon takes its longest edge and then the corner that makes the largest
/// cross product with it:
///
/// ```text
/// edge length(d) = (max·4 + mid + min) / 4 over |dx|, |dy|, |dz|   /* 0x100461FE */
/// best = 0; prev = corner 0
/// for k = n−1 down to 0:                      /* edges (c0,c[n−1]), …, (c1,c0) */
///     if length(prev − c[k]) > best: best = it; A = c[k]; B = prev
///     prev = c[k]
/// if |best| < 1.0e-7: the normal stays (1, 0, 0)        /* 0x1000433D */
/// best = −1.0
/// for k = n−1 down to 0, skipping the vertex A and the vertex B:
///     m = |(B − A) × (C − B)| for C = c[k]                  /* 0x10046339 */
///     if m > best: normal from A, B, C; best = m
///         if m > 16.0: stop                                 /* 0x10004446 */
/// ```
///
/// The skip compares **vertices**, not corners or positions: a face that names
/// one vertex twice skips both. The normal is `−(B − A) × (C − B)` in the
/// authored frame, which is `(B − A) × (C − A)` in this project's negated-`Z`
/// one, so the corners are returned as `[A, B, C]` for the same product the
/// first three were used in.
///
/// The first three corners of a polygon can be collinear, and then their cross
/// product is zero: the cull's sign-bit test drops the face from every side
/// and its Lambert term is zero. `tra2scn1`'s power plant has a six-corner wall
/// like that, which the owner saw as a building he could see through.
///
/// Evaluated in `f64` over the corners' `f32` positions, where the loader's
/// arithmetic runs on the x87 stack and is stored back as `f32`; the choice
/// can differ only between two candidates equal to within that rounding.
/// A degenerate face — every edge shorter than `1.0e-7` — returns `[0, 1, 2]`,
/// which draws nothing either way.
#[must_use]
pub fn normal_corners(corners: &[(u32, [f32; 3])]) -> [u8; 3] {
    let count = corners.len();
    if count <= 3 {
        return [0, 1, 2];
    }
    let length = |a: [f32; 3], b: [f32; 3]| {
        let mut sides = [
            f64::from((a[0] - b[0]).abs()),
            f64::from((a[2] - b[2]).abs()),
            f64::from((a[1] - b[1]).abs()),
        ];
        if sides[0] < sides[1] {
            sides.swap(0, 1);
        }
        if sides[0] < sides[2] {
            sides.swap(0, 2);
        }
        (sides[0] * 4.0 + sides[1] + sides[2]) / 4.0
    };
    let mut best = 0.0f32;
    let mut edge: Option<(usize, usize)> = None;
    let mut previous = 0usize;
    for current in (0..count).rev() {
        let measured = length(corners[previous].1, corners[current].1);
        if measured > f64::from(best) {
            best = measured as f32;
            edge = Some((current, previous));
        }
        previous = current;
    }
    let Some((a, b)) = edge else {
        return [0, 1, 2];
    };
    if f64::from(best.abs()) < f64::from(1.0e-7f32) {
        return [0, 1, 2];
    }
    let (pa, pb) = (corners[a].1, corners[b].1);
    let mut chosen: Option<usize> = None;
    let mut best = -1.0f32;
    for candidate in (0..count).rev() {
        let vertex = corners[candidate].0;
        if vertex == corners[a].0 || vertex == corners[b].0 {
            continue;
        }
        let pc = corners[candidate].1;
        let d = |i: usize, p: [f32; 3], q: [f32; 3]| f64::from(p[i]) - f64::from(q[i]);
        let nx = (d(1, pb, pa) * d(2, pc, pb) - d(1, pc, pb) * d(2, pb, pa)) as f32;
        let ny = (d(2, pb, pa) * d(0, pc, pb) - d(2, pc, pb) * d(0, pb, pa)) as f32;
        let nz = (d(0, pb, pa) * d(1, pc, pb) - d(0, pc, pb) * d(1, pb, pa)) as f32;
        let magnitude = (f64::from(nx) * f64::from(nx)
            + f64::from(ny) * f64::from(ny)
            + f64::from(nz) * f64::from(nz))
        .sqrt() as f32;
        let magnitude = f64::from(magnitude.abs());
        if magnitude > f64::from(best) {
            chosen = Some(candidate);
            best = magnitude as f32;
            if magnitude > 16.0 {
                break;
            }
        }
    }
    match chosen {
        Some(c) => [a as u8, b as u8, c as u8],
        None => [0, 1, 2],
    }
}

/// Parse and convert in one step.
pub fn build_from_bytes(bytes: &[u8], basis: Basis) -> Result<Mesh, MeshError> {
    let resource = poly::parse(bytes).map_err(|e| MeshError::Geometry(format!("{e:?}")))?;
    Ok(build(&resource, basis))
}

/// Whether a triangle's indices all address a vertex that exists.
///
/// Kept separate from conversion because an out-of-range index is a property of
/// the source worth reporting, not a reason to drop geometry silently.
pub fn out_of_range_triangles(block: &MeshBlock) -> usize {
    let limit = block.vertices.len() as u32;
    block
        .triangles
        .iter()
        .filter(|t| t.indices.iter().any(|&i| i >= limit))
        .count()
}

#[cfg(test)]
mod tests {
    /// **The normal comes from the longest edge and the corner furthest from
    /// it, not from the first three** (`0x10004127`). A six-corner wall whose
    /// first three corners lie on one line, as `tra2scn1`'s power plant has,
    /// is where the two differ: the first three give a zero cross product,
    /// which the cull drops from every side.
    #[test]
    fn a_polygon_takes_its_longest_edge_and_the_corner_furthest_from_it() {
        // A wall in the X = 0 plane, 600 long and 200 high, whose first three
        // corners run along its base.
        let wall: Vec<(u32, [f32; 3])> = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 300.0],
            [0.0, 0.0, 600.0],
            [0.0, 200.0, 600.0],
            [0.0, 200.0, 300.0],
            [0.0, 200.0, 0.0],
        ]
        .into_iter()
        .enumerate()
        .map(|(i, p)| (i as u32, p))
        .collect();
        let [a, b, c] = normal_corners(&wall);
        let corner = |i: u8| wall[usize::from(i)].1;
        let (pa, pb, pc) = (corner(a), corner(b), corner(c));
        let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let w = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let normal_x = u[1] * w[2] - u[2] * w[1];
        assert!(
            normal_x.abs() > 0.0,
            "a collinear triple was chosen: {:?}",
            [a, b, c]
        );
        // The first three alone are collinear, which is the case this exists for.
        assert_ne!([a, b, c], [0, 1, 2]);
        // The same facing the whole wall's winding has (Newell's X is negative).
        assert!(normal_x < 0.0);
    }

    /// A triangle takes its corners in order, and a face too small to measure
    /// keeps the first three.
    #[test]
    fn a_triangle_and_a_degenerate_face_take_the_first_three() {
        let triangle = [
            (0, [0.0, 0.0, 0.0]),
            (1, [1.0, 0.0, 0.0]),
            (2, [0.0, 1.0, 0.0]),
        ];
        assert_eq!(normal_corners(&triangle), [0, 1, 2]);
        let point = [(0, [5.0; 3]), (1, [5.0; 3]), (2, [5.0; 3]), (3, [5.0; 3])];
        assert_eq!(normal_corners(&point), [0, 1, 2]);
    }

    /// **The candidates are skipped by vertex, not by corner**: a face that
    /// names the longest edge's vertex twice does not take the second naming
    /// as its third corner.
    #[test]
    fn a_vertex_named_twice_is_skipped_by_vertex() {
        // Vertex 7 is corner 0 and corner 3; the longest edge runs from it.
        let face = [
            (7, [0.0, 0.0, 0.0]),
            (8, [1000.0, 0.0, 0.0]),
            (9, [1000.0, 10.0, 0.0]),
            (7, [0.0, 0.0, 0.0]),
        ];
        let [a, b, c] = normal_corners(&face);
        let vertex = |i: u8| face[usize::from(i)].0;
        assert_ne!(vertex(c), vertex(a));
        assert_ne!(vertex(c), vertex(b));
    }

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

    /// A block with `vertex_count` vertices and one face carrying `indices`.
    ///
    /// Built by hand rather than taken from the archive, so the test states
    /// what it expects rather than asserting whatever shipped.
    fn synthetic_block(name: &str, vertices: &[(i32, i32, i32)], indices: &[u16]) -> Vec<u8> {
        synthetic_block_with_texels(name, &texelless(vertices), indices)
    }

    fn texelless(vertices: &[(i32, i32, i32)]) -> Vec<(i32, i32, i32, i16, i16)> {
        vertices.iter().map(|&(x, y, z)| (x, y, z, 0, 0)).collect()
    }

    fn synthetic_block_with_texels(
        name: &str,
        vertices: &[(i32, i32, i32, i16, i16)],
        indices: &[u16],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"WTBO");
        out.extend_from_slice(&0u32.to_le_bytes()); // integrity word, unchecked here
        let mut field = [0u8; 16];
        for (i, b) in name.bytes().take(16).enumerate() {
            field[i] = b;
        }
        out.extend_from_slice(&field); // leading byte <= 0x80, so not negated
        out.extend_from_slice(&(vertices.len() as i16).to_le_bytes());
        out.extend_from_slice(&1i16.to_le_bytes()); // one face
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // reserved
        for (x, y, z, u, v) in vertices {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&z.to_le_bytes());
            out.extend_from_slice(&u.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
        }
        // Face: surface word, declared count, then slots to the stride.
        let wide = indices.len() >= 5;
        out.extend_from_slice(&0x0100u16.to_le_bytes());
        out.extend_from_slice(&(indices.len() as u16).to_le_bytes());
        let slots = if wide { 7 } else { 4 };
        for slot in 0..slots {
            let value = indices.get(slot).copied().unwrap_or(0);
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    /// **A part stands at its linkage vertex.** A block flagged `0x2000`
    /// withholds its last vertex as the local translation of the part's own
    /// node (`0x10074554`), and its geometry is authored about that node.
    fn a_part_block_stands_at_its_linkage_vertex() {
        let mut bytes = synthetic_block(
            "sc1part_0",
            &[(0, 0, 0), (10, 0, 0), (0, 10, 0), (500, 20, 300)],
            &[0, 1, 2],
        );
        bytes[0x1C..0x1E].copy_from_slice(&0x2002u16.to_le_bytes());
        let mesh = build_from_bytes(&bytes, Basis::RightHandedNegatedZ).unwrap();
        let block = &mesh.blocks[0];
        assert_eq!(block.linkage, Some([500.0, 20.0, -300.0]));
        assert_eq!(block.vertices.len(), 3, "the linkage is not geometry");
        assert_eq!(
            (
                block.vertices[1].x,
                block.vertices[1].y,
                block.vertices[1].z
            ),
            (510.0, 20.0, -300.0)
        );
        assert!(
            block.chain_threshold.is_none(),
            "a part, not an alternative"
        );
    }

    fn a_quad_fans_into_two_triangles_anchored_at_the_first_index() {
        let bytes = synthetic_block(
            "quad",
            &[(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
            &[0, 1, 2, 3],
        );
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        let block = &mesh.blocks[0];
        assert_eq!(block.triangles.len(), 2);
        assert_eq!(block.triangles[0].indices, [0, 1, 2]);
        assert_eq!(block.triangles[1].indices, [0, 2, 3]);
    }

    fn a_triangle_produces_exactly_one_triangle() {
        let bytes = synthetic_block("tri", &[(0, 0, 0), (1, 0, 0), (0, 1, 0)], &[0, 1, 2]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
        assert_eq!(mesh.blocks[0].degenerate_faces, 0);
    }

    /// Fewer than three indices emits nothing and is not an error, because the
    /// original emits nothing for it either.
    fn a_face_with_too_few_indices_is_counted_rather_than_rejected() {
        let bytes = synthetic_block("edge", &[(0, 0, 0), (1, 0, 0)], &[0, 1]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.triangle_count(), 0);
        assert_eq!(mesh.blocks[0].degenerate_faces, 1);
    }

    /// The stride stores seven slots for any declared count of five or more, so
    /// a seven-index face fans into five triangles.
    fn a_wide_face_uses_the_seven_slots_the_stride_stores() {
        let vertices: Vec<(i32, i32, i32)> = (0..7).map(|i| (i, 0, 0)).collect();
        let bytes = synthetic_block("wide", &vertices, &[0, 1, 2, 3, 4, 5, 6]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.triangle_count(), 5);
        assert_eq!(mesh.blocks[0].triangles[4].indices, [0, 5, 6]);
    }

    /// The decisive chirality test: converting must negate Z and leave X alone.
    /// Negating X instead would swap the subject's left and right, which is the
    /// failure this whole conversion exists to prevent.
    fn converting_to_a_right_handed_basis_negates_z_and_never_x() {
        let bytes = synthetic_block("axis", &[(7, 11, 13)], &[0, 0, 0]);
        let authored = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        let converted = build_from_bytes(&bytes, Basis::RightHandedNegatedZ).unwrap();

        let a = authored.blocks[0].vertices[0];
        let c = converted.blocks[0].vertices[0];
        assert_eq!((a.x, a.y, a.z), (7.0, 11.0, 13.0));
        assert_eq!(
            (c.x, c.y, c.z),
            (7.0, 11.0, -13.0),
            "conversion must negate Z alone"
        );
        assert_eq!(a.x, c.x, "X must be identical in both bases");
        assert_eq!(a.y, c.y, "Y must be identical in both bases");
    }

    fn the_surface_word_survives_onto_every_triangle_of_a_face() {
        let bytes = synthetic_block(
            "quad",
            &[(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
            &[0, 1, 2, 3],
        );
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        let triangles = &mesh.blocks[0].triangles;
        assert_eq!(triangles[0].surface_word, triangles[1].surface_word);
        // The channel is biased by +0x100 exactly as the runtime table is
        // addressed, so a caller never has to remember to add it.
        assert_eq!(
            triangles[0].biased_channel,
            0x100 + u16::from(triangles[0].surface_word as u8)
        );
    }

    fn an_out_of_range_index_is_reported_rather_than_dropped() {
        let bytes = synthetic_block("bad", &[(0, 0, 0), (1, 0, 0), (0, 1, 0)], &[0, 1, 99]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
        assert_eq!(out_of_range_triangles(&mesh.blocks[0]), 1);
    }

    /// The trailing halfwords reach the renderer untouched by the build scale
    /// **and** untouched by the basis change. Negating Z mirrors the model;
    /// mirroring a model does not mirror the image mapped onto it, and a
    /// converter that "helpfully" flipped V here would be inventing a rule the
    /// loader does not have.
    fn the_texel_halfwords_survive_both_the_basis_change_and_the_conversion() {
        let bytes = synthetic_block_with_texels("uv", &[(7, 11, 13, 126, 18_900)], &[0, 0, 0]);
        let authored = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        let converted = build_from_bytes(&bytes, Basis::RightHandedNegatedZ).unwrap();
        let a = authored.blocks[0].vertices[0];
        let c = converted.blocks[0].vertices[0];
        assert_eq!((a.texel_u, a.texel_v), (126, 18_900));
        assert_eq!(
            (c.texel_u, c.texel_v),
            (126, 18_900),
            "the basis change must not touch the texel pair"
        );
        assert_eq!(c.z, -13.0, "while it does negate Z");
    }

    /// 18,900 against a 128-texel maximum is not out of range, it is 147 tiles.
    /// The value is retained rather than rejected or folded, because the
    /// normalisation that makes sense of it needs an image this record does not
    /// name.
    fn a_texel_coordinate_far_beyond_any_image_is_retained_rather_than_reduced() {
        let bytes = synthetic_block_with_texels("tile", &[(0, 0, 0, 18_900, 0)], &[0, 0, 0]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.blocks[0].vertices[0].texel_u, 18_900);
    }

    fn a_block_with_no_geometry_is_counted_as_an_empty_envelope() {
        let bytes = synthetic_block("empty", &[], &[]);
        let mesh = build_from_bytes(&bytes, Basis::LeftHandedAsAuthored).unwrap();
        assert_eq!(mesh.empty_blocks(), 1);
        assert_eq!(mesh.vertex_count(), 0);
    }

    /// **The tests' audit, 2026-12-09: 11 tests folded into one table** of
    /// independent rows (the facts of `build_from_bytes` over a synthetic block). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_synthetic_block_builds_as_these_rows_say() {
        run_rows(&[
            (
                "a_part_block_stands_at_its_linkage_vertex",
                a_part_block_stands_at_its_linkage_vertex,
            ),
            (
                "a_quad_fans_into_two_triangles_anchored_at_the_first_index",
                a_quad_fans_into_two_triangles_anchored_at_the_first_index,
            ),
            (
                "a_triangle_produces_exactly_one_triangle",
                a_triangle_produces_exactly_one_triangle,
            ),
            (
                "a_face_with_too_few_indices_is_counted_rather_than_rejected",
                a_face_with_too_few_indices_is_counted_rather_than_rejected,
            ),
            (
                "a_wide_face_uses_the_seven_slots_the_stride_stores",
                a_wide_face_uses_the_seven_slots_the_stride_stores,
            ),
            (
                "converting_to_a_right_handed_basis_negates_z_and_never_x",
                converting_to_a_right_handed_basis_negates_z_and_never_x,
            ),
            (
                "the_surface_word_survives_onto_every_triangle_of_a_face",
                the_surface_word_survives_onto_every_triangle_of_a_face,
            ),
            (
                "an_out_of_range_index_is_reported_rather_than_dropped",
                an_out_of_range_index_is_reported_rather_than_dropped,
            ),
            (
                "the_texel_halfwords_survive_both_the_basis_change_and_the_conversion",
                the_texel_halfwords_survive_both_the_basis_change_and_the_conversion,
            ),
            (
                "a_texel_coordinate_far_beyond_any_image_is_retained_rather_than_reduced",
                a_texel_coordinate_far_beyond_any_image_is_retained_rather_than_reduced,
            ),
            (
                "a_block_with_no_geometry_is_counted_as_an_empty_envelope",
                a_block_with_no_geometry_is_counted_as_an_empty_envelope,
            ),
        ]);
    }
}
