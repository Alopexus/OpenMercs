//! **The key a remade world package is filed under** (ADR 0049, section 2;
//! `docs/world-assets/detail.md`, *The key*): the hash of a `POLY`
//! resource's decoded geometry, never an archive number (ADR 0043's
//! convention).
//!
//! It lives here, beside [`crate::mesh`] whose output it hashes, because two
//! crates that may not depend on each other need the same bytes: the world
//! export in `mercs-remake`, which files a package under the key, and the
//! client, which pairs a package with the archive's `POLY` by it before
//! drawing it (W4). Moved from `mercs-remake`'s `world_export` with its
//! pinned test; the bytes are unchanged, which the test proves.

use crate::mesh::Mesh;

/// The domain prefix of [`geometry_key`].
pub const GEOMETRY_KEY_DOMAIN: &[u8] = b"OpenMercs world geometry key v1\0";

/// **The key a remade world package is filed under**, with the `POLY` name:
/// the hash of the resource's decoded geometry, never an archive number
/// (`docs/PLAN_ENHANCED_WORLD_AND_VR.md`, *W4*; ADR 0043's convention).
///
/// ```text
/// SHA-256( "OpenMercs world geometry key v1\0"
///          || blocks u32
///          || per block, in the resource's order:
///               chain (u8 0 | 1, then threshold f32 bits)
///               linkage (u8 0 | 1, then x, y, z f32 bits)
///               vertices u32, then per vertex x, y, z f32 bits, texel u, v i16
///               faces u32, then per face surface word u16, corners u8, each index u32 )
/// ```
///
/// Every integer and float little-endian, written as 64 lowercase hex digits.
/// It covers what [`crate::mesh::build`] decodes and the world draws from —
/// positions in the scene basis, texels, faces and their order, the surface
/// words that bind the images, the chain and the wreck linkage — and leaves
/// out the block names, which say nothing a drawing depends on. Two archives
/// that decode to the same mesh give the same key; any change to a vertex, a
/// face or a binding gives another, so a remake made against one geometry is
/// never drawn over a different one.
#[must_use]
pub fn geometry_key(mesh: &Mesh) -> String {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(GEOMETRY_KEY_DOMAIN);
    hasher.update((mesh.blocks.len() as u32).to_le_bytes());
    for block in &mesh.blocks {
        match block.chain_threshold {
            Some(t) => {
                hasher.update([1]);
                hasher.update(t.to_bits().to_le_bytes());
            }
            None => hasher.update([0]),
        }
        match block.linkage {
            Some(l) => {
                hasher.update([1]);
                for c in l {
                    hasher.update(c.to_bits().to_le_bytes());
                }
            }
            None => hasher.update([0]),
        }
        hasher.update((block.vertices.len() as u32).to_le_bytes());
        for v in &block.vertices {
            for c in [v.x, v.y, v.z] {
                hasher.update(c.to_bits().to_le_bytes());
            }
            hasher.update(v.texel_u.to_le_bytes());
            hasher.update(v.texel_v.to_le_bytes());
        }
        hasher.update((block.faces.len() as u32).to_le_bytes());
        for face in &block.faces {
            hasher.update(face.surface_word.to_le_bytes());
            hasher.update([face.corners as u8]);
            for &i in face.live_indices() {
                hasher.update(i.to_le_bytes());
            }
        }
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The domain prefix of [`collision_digest`].
pub const COLLISION_DIGEST_DOMAIN: &[u8] = b"OpenMercs sheet collision v1\0";

/// **What a remade terrain sheet collides with, as one number** (W5, ADR
/// 0049): the hash of its collision triangles, per block in the block's own
/// archive units, as the simulation takes them under the ground relief
/// rule. A recorded flight carries it beside the sheet's `POLY` name and
/// [`geometry_key`], so a replay can tell whether the package it finds is
/// the one the flight collided with.
///
/// ```text
/// SHA-256( "OpenMercs sheet collision v1\0"
///          || blocks u32
///          || per block, in the order given:
///               block index u32, triangles u32,
///               per triangle, per corner, x, y, z f32 bits )
/// ```
///
/// Little-endian, written as 64 lowercase hex digits. The triangles' order
/// and winding are part of it: both reach the simulation (the order is the
/// order a shot tests them in, and the winding which side a shot meets).
#[must_use]
pub fn collision_digest<'a>(
    blocks: impl ExactSizeIterator<Item = (usize, &'a [[[f32; 3]; 3]])>,
) -> String {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(COLLISION_DIGEST_DOMAIN);
    hasher.update((blocks.len() as u32).to_le_bytes());
    for (index, triangles) in blocks {
        hasher.update((index as u32).to_le_bytes());
        hasher.update((triangles.len() as u32).to_le_bytes());
        for corner in triangles.iter().flatten() {
            for c in corner {
                hasher.update(c.to_bits().to_le_bytes());
            }
        }
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{MAX_FACE_INDICES, MeshBlock, MeshFace, MeshVertex};
    use crate::scene::SCENE_BASIS;
    use mercs_formats::poly::SurfaceWord;
    use std::collections::BTreeSet;

    fn vertex(x: f32, y: f32, z: f32, u: i16, v: i16) -> MeshVertex {
        MeshVertex {
            x,
            y,
            z,
            texel_u: u,
            texel_v: v,
        }
    }

    /// A face as the key reads it: the word, the corners and their indices.
    /// What it does not read (the class, the channel, the normal's corners,
    /// the triangles) is filled as the decoder would or left empty.
    fn face(indices: &[u32], word: u16) -> MeshFace {
        let mut slots = [0u32; MAX_FACE_INDICES];
        slots[..indices.len()].copy_from_slice(indices);
        let surface = SurfaceWord::new(word);
        MeshFace {
            indices: slots,
            corners: indices.len(),
            surface_word: word,
            class: surface.class(),
            biased_channel: surface.biased_channel(),
            normal_corners: [0, 1, 2],
        }
    }

    fn block(
        name: &str,
        vertices: Vec<MeshVertex>,
        faces: &[(&[u32], u16)],
        chain_threshold: Option<f32>,
        linkage: Option<[f32; 3]>,
    ) -> MeshBlock {
        MeshBlock {
            name: name.to_owned(),
            vertices,
            triangles: Vec::new(),
            faces: faces.iter().map(|(i, w)| face(i, *w)).collect(),
            degenerate_faces: 1,
            truncated_faces: 0,
            chain_threshold,
            linkage,
        }
    }

    const PLAIN: u16 = 0x5010;
    const KEYED: u16 = 0x5011;
    const FLAT: u16 = 0x0003;

    /// `mercs-remake`'s synthetic resource (`world_export`'s tests), the
    /// one the key was pinned on: a near alternative with a quad, a
    /// triangle, a pentagon, a face naming one vertex twice, a vertex no
    /// face uses and three words; a far alternative; a wreck part with its
    /// linkage; and an empty block.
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

    /// **The key's bytes, pinned** (the value `mercs-remake` pinned before
    /// the move, so the move changed none of them), and what it sees: one
    /// ulp on one vertex, one texel, one binding, the face order, the chain
    /// key and the linkage each give another key, and renaming a block
    /// does not.
    #[test]
    fn the_geometry_key_sees_the_geometry_and_not_the_names() {
        let mesh = synthetic();
        let key = geometry_key(&mesh);
        assert_eq!(
            key,
            "dbe72f54ba77693bf094d15111a8c20fd41356c6edaa468e5c46d6ec1e7971ba"
        );
        let mut renamed = mesh.clone();
        renamed.blocks[0].name = "another".to_owned();
        assert_eq!(geometry_key(&renamed), key);
        let mut changes: Vec<Mesh> = Vec::new();
        let mut m = mesh.clone();
        m.blocks[0].vertices[4].y = f32::from_bits(m.blocks[0].vertices[4].y.to_bits() + 1);
        changes.push(m);
        let mut m = mesh.clone();
        m.blocks[0].vertices[0].texel_u += 1;
        changes.push(m);
        let mut m = mesh.clone();
        m.blocks[0].faces[1].surface_word = PLAIN;
        changes.push(m);
        let mut m = mesh.clone();
        m.blocks[0].faces.swap(0, 3);
        changes.push(m);
        let mut m = mesh.clone();
        m.blocks[1].chain_threshold = Some(13_001.0);
        changes.push(m);
        let mut m = mesh.clone();
        m.blocks[2].linkage = None;
        changes.push(m);
        let mut keys: BTreeSet<String> = changes.iter().map(geometry_key).collect();
        keys.insert(key);
        assert_eq!(keys.len(), changes.len() + 1);
    }

    /// **The collision digest, pinned**, and what it sees: one ulp on one
    /// corner, the winding, the triangles' order and the block index each
    /// give another digest.
    #[test]
    fn the_collision_digest_sees_every_corner_the_order_and_the_winding() {
        let a = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 50.0, -25.5]];
        let b = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.5]];
        let digest = |blocks: &[(usize, Vec<[[f32; 3]; 3]>)]| -> String {
            collision_digest(blocks.iter().map(|(i, t)| (*i, t.as_slice())))
        };
        let base = digest(&[(0, vec![a, b])]);
        assert_eq!(
            base,
            "21415ff4277fa3b15477a831bb5b3ca3c1e69ed3da58ca093a8d9d641c7dcd4a"
        );
        let mut nudged = a;
        nudged[2][1] = f32::from_bits(nudged[2][1].to_bits() + 1);
        let others = [
            digest(&[(0, vec![nudged, b])]),
            digest(&[(0, vec![[a[0], a[2], a[1]], b])]),
            digest(&[(0, vec![b, a])]),
            digest(&[(1, vec![a, b])]),
            digest(&[(0, vec![a]), (1, vec![b])]),
        ];
        let mut all: BTreeSet<&String> = others.iter().collect();
        all.insert(&base);
        assert_eq!(all.len(), others.len() + 1);
    }
}
