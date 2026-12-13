//! **`world-export --buz1-mended`: `buz1scn1`'s mesa as the mission draws
//! it** (`mercs_app::buz1_mesa`, `RULE` 44's `Mesa::Mended`), off unless the
//! flag is given.
//!
//! The archive authors the mesa 1,859 m tall; the mission draws it 100 m tall
//! (the owner's choice): `buz1_mesa::shape` draws the walls in, lowers the
//! top, closes the seams and the notches and cuts the overlaps and the flat
//! faces over the pits. A package made from the archive's sheets is made in a
//! frame the mission never draws. With the flag, the export writes
//! `TL1CRCLA` to `E` as `shape` leaves them, by the game's own code (the
//! assembly and `shape` called here as `mercs_app::world` calls them, and the
//! result proved against `mercs_app::world::assemble`'s faces before a byte
//! is written), taken back into each sheet's own frame by the inverse of its
//! placement, and **under the archive POLY's geometry key**, so the client
//! finds the package by the POLY it stands for.
//!
//! Every other block, and every block without the flag, is exported as before.

use std::collections::BTreeMap;

use mercs_app::buz1_mesa::{self, Applied, Mesa, Overlaps};
use mercs_assets::mesh::{self, Mesh, MeshVertex};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::bwd_scene::Matrix4;
use mercs_formats::{poly, prj_directory};
use serde_json::{Value, json};

use crate::world_export::{drawn_indices, geometry_key};

/// The flag.
pub const FLAG: &str = "--buz1-mended";
/// The scene whose world shapes the mesa.
pub const SCENE: &str = "buz1scn1";
/// The frame a package made from these sheets stands in, for its extras.
pub const FRAME: &str =
    "buz1scn1, RULE 44's Mesa::Mended: the mesa 100 m tall as the mission draws it";

/// **How near two of the mesa's sheets' borders must lie to be joined**,
/// metres (`world-sheet-check --buz1-mended`; the check's own is a
/// centimetre). The five sheets are each turned 301 degrees, so a corner a
/// package writes to the whole centimetre in one sheet's frame lies on a
/// lattice that is off the next sheet's by a fixed fraction of a
/// centimetre on each axis: the two copies of a seam corner, each rounded in
/// its own frame, may lie up to the diagonal of a centimetre apart
/// (`terrain_synth`'s `offsets: 'turned'`; 1.10 cm between `TL1CRCLB` and
/// `TL1CRCLC`, under a centimetre on the other seams).
pub const JOIN: f64 = 0.015;

/// One sheet as the mission draws it, in its own frame.
pub struct MendedSheet {
    /// The archive's mesh with its one drawn block replaced.
    pub mesh: Mesh,
    /// The archive POLY's geometry key, which the package carries.
    pub key: String,
    /// The furthest any vertex placed back lies from the world's, units.
    pub round_trip: f64,
}

/// The inverse of an affine placement: `[A t]` to `A^-1 (p - t)`.
fn inverse(m: &Matrix4) -> Option<impl Fn([f64; 3]) -> [f64; 3]> {
    let r = m.rows;
    let a = [
        [r[0][0], r[0][1], r[0][2]],
        [r[1][0], r[1][1], r[1][2]],
        [r[2][0], r[2][1], r[2][2]],
    ];
    let t = [r[0][3], r[1][3], r[2][3]];
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = [
        [
            (a[1][1] * a[2][2] - a[1][2] * a[2][1]) / det,
            (a[0][2] * a[2][1] - a[0][1] * a[2][2]) / det,
            (a[0][1] * a[1][2] - a[0][2] * a[1][1]) / det,
        ],
        [
            (a[1][2] * a[2][0] - a[1][0] * a[2][2]) / det,
            (a[0][0] * a[2][2] - a[0][2] * a[2][0]) / det,
            (a[0][2] * a[1][0] - a[0][0] * a[1][2]) / det,
        ],
        [
            (a[1][0] * a[2][1] - a[1][1] * a[2][0]) / det,
            (a[0][1] * a[2][0] - a[0][0] * a[2][1]) / det,
            (a[0][0] * a[1][1] - a[0][1] * a[1][0]) / det,
        ],
    ];
    Some(move |p: [f64; 3]| {
        let d = [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
        [
            inv[0][0] * d[0] + inv[0][1] * d[1] + inv[0][2] * d[2],
            inv[1][0] * d[0] + inv[1][1] * d[1] + inv[1][2] * d[2],
            inv[2][0] * d[0] + inv[2][1] * d[1] + inv[2][2] * d[2],
        ]
    })
}

/// **The five sheets as the mission draws them**, by `POLY` name (upper
/// case), each proved against the world's own faces.
///
/// # Errors
///
/// Why not: the scene, the resource or a sheet not found, a sheet with more
/// than one drawn block, or the shaped faces not the world's to the bit.
pub fn sheets(
    archive: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, MendedSheet>, String> {
    let closure = assembly::closure_of(resources, SCENE);
    if closure.is_empty() {
        return Err(format!("{SCENE}: no such scene in the archive"));
    }
    let group = prj_directory::parse_group(archive, "POLY").map_err(|e| format!("POLY: {e:?}"))?;
    let entries: BTreeMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let names: BTreeMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let poly_of = |id: i16| names.get(&u16::try_from(id).ok()?).copied();
    let build = |id: i16| -> Option<Mesh> {
        let entry = entries.get(&u16::try_from(id).ok()?)?;
        let content = prj_directory::resource_content(archive, entry).ok()?;
        Some(mesh::build(&poly::parse(content).ok()?, SCENE_BASIS))
    };
    let resolved_all = scene::resolve_closure(&closure);
    let resource = resolved_all
        .iter()
        .find(|r| r.name.eq_ignore_ascii_case(buz1_mesa::RESOURCE))
        .ok_or_else(|| format!("{SCENE}: no {}", buz1_mesa::RESOURCE))?;
    let resolved = resource
        .resolution
        .as_ref()
        .ok_or_else(|| format!("{}: does not resolve", buz1_mesa::RESOURCE))?;
    let found = buz1_mesa::sheets(resolved, &resource.name, poly_of)
        .ok_or("the mesa's five sheets are not as authored")?;
    let mut assembled = scene::assemble(resolved, SCENE_BASIS, build);
    let mut applied = Applied::default();
    buz1_mesa::shape(
        &mut assembled,
        &found,
        true,
        Mesa::Mended,
        Overlaps::OneSurface,
        &mut applied,
    );
    let world = mercs_app::world::assemble(archive, &closure);
    if !(world.buz1_mesa.lowered && world.buz1_mesa.mended) {
        return Err("the world's default does not draw the mesa mended".to_owned());
    }
    let matrices = scene::world_matrices(resolved, SCENE_BASIS);
    let mut out = BTreeMap::new();
    for &index in &found {
        let placement = &resolved.placements[index];
        let geometry = placement.record.geometry_id;
        let name = poly_of(geometry)
            .ok_or("a sheet's POLY has no name")?
            .to_ascii_uppercase();
        let instance = assembled
            .instances
            .iter()
            .find(|i| i.placement == index)
            .ok_or_else(|| format!("{name}: not assembled"))?;
        // The proof: the faces the world kept, corner by corner, to the bit.
        let pair = (
            buz1_mesa::RESOURCE.to_ascii_uppercase(),
            placement.record.authored_instance_key,
        );
        let run = world
            .placement_faces
            .get(&pair)
            .ok_or_else(|| format!("{name}: the world drew no faces for it"))?
            .clone();
        let mut at = run.start;
        for face in &instance.faces {
            let live = face.live_indices();
            if live.len() < 3 || live.iter().any(|&i| i as usize >= instance.vertices.len()) {
                continue;
            }
            let drawn = world
                .faces
                .get(at)
                .filter(|_| at < run.end)
                .ok_or_else(|| format!("{name}: more faces shaped than the world drew"))?;
            for (corner, &i) in live.iter().enumerate() {
                let v = instance.vertices[i as usize];
                let held = drawn.positions[corner];
                if [v.x, v.y, v.z].map(f32::to_bits) != [held.x, held.y, held.z].map(f32::to_bits) {
                    return Err(format!(
                        "{name}: face {} is not where the world drew it",
                        at - run.start
                    ));
                }
            }
            at += 1;
        }
        if at != run.end {
            return Err(format!(
                "{name}: {} faces shaped, the world drew {}",
                at - run.start,
                run.len()
            ));
        }
        let archive_mesh = build(geometry).ok_or_else(|| format!("{name}: does not decode"))?;
        let drawn = drawn_indices(&archive_mesh);
        let [block] = drawn.iter().copied().collect::<Vec<_>>()[..] else {
            return Err(format!("{name}: {} drawn blocks, not one", drawn.len()));
        };
        let matrix = matrices
            .get(index)
            .copied()
            .flatten()
            .ok_or_else(|| format!("{name}: its place does not resolve"))?;
        let local =
            inverse(&matrix).ok_or_else(|| format!("{name}: its placement does not invert"))?;
        let mut round_trip = 0.0f64;
        let vertices: Vec<MeshVertex> = instance
            .vertices
            .iter()
            .map(|v| {
                let p = local([f64::from(v.x), f64::from(v.y), f64::from(v.z)]);
                let back = MeshVertex {
                    x: p[0] as f32,
                    y: p[1] as f32,
                    z: p[2] as f32,
                    ..*v
                };
                let again = matrix.transform_point([
                    f64::from(back.x),
                    f64::from(back.y),
                    f64::from(back.z),
                ]);
                let miss = (0..3)
                    .map(|k| (again[k] - [f64::from(v.x), f64::from(v.y), f64::from(v.z)][k]).abs())
                    .fold(0.0, f64::max);
                round_trip = round_trip.max(miss);
                back
            })
            .collect();
        let key = geometry_key(&archive_mesh);
        let mut shaped = archive_mesh;
        let target = &mut shaped.blocks[block];
        target.vertices = vertices;
        target.faces.clone_from(&instance.faces);
        // The triangles the faces fan into: what the mission draws (its
        // collision keeps the coincident faces `clip_overlaps` cuts from the
        // drawing, one surface either way).
        target.triangles = instance
            .faces
            .iter()
            .filter(|face| {
                let live = face.live_indices();
                live.len() >= 3 && live.iter().all(|&i| (i as usize) < instance.vertices.len())
            })
            .flat_map(|face| {
                let live = face.live_indices();
                (1..live.len() - 1).map(move |k| mercs_assets::mesh::MeshTriangle {
                    indices: [live[0], live[k], live[k + 1]],
                    surface_word: face.surface_word,
                    class: face.class,
                    biased_channel: face.biased_channel,
                })
            })
            .collect();
        compact(target);
        out.insert(
            name,
            MendedSheet {
                mesh: shaped,
                key,
                round_trip,
            },
        );
    }
    Ok(out)
}

/// **The vertices no face and no triangle names left out**, the rest renumbered
/// in order: `shape`'s cuts leave the corners of a face it replaced behind,
/// and the export would write them as loose points beside the faces. An
/// index past the vertices stays past them.
fn compact(block: &mut mercs_assets::mesh::MeshBlock) {
    let n = block.vertices.len();
    let mut used = vec![false; n];
    for face in &block.faces {
        for &i in face.live_indices() {
            if let Some(u) = used.get_mut(i as usize) {
                *u = true;
            }
        }
    }
    for t in &block.triangles {
        for &i in &t.indices {
            if let Some(u) = used.get_mut(i as usize) {
                *u = true;
            }
        }
    }
    let mut map = vec![u32::MAX; n];
    let mut kept = Vec::with_capacity(n);
    for (i, v) in block.vertices.iter().enumerate() {
        if used[i] {
            map[i] = u32::try_from(kept.len()).unwrap_or(u32::MAX);
            kept.push(*v);
        }
    }
    let renumber = |i: u32| map.get(i as usize).copied().unwrap_or(u32::MAX);
    for face in &mut block.faces {
        let corners = face.corners.min(face.indices.len());
        for i in &mut face.indices[..corners] {
            *i = renumber(*i);
        }
    }
    for t in &mut block.triangles {
        t.indices = t.indices.map(renumber);
    }
    block.vertices = kept;
}

/// What a sheet's export carries besides the census's: the archive POLY's
/// key (in place of the shaped mesh's) and the frame.
#[must_use]
pub fn extras(sheet: &MendedSheet) -> Value {
    json!({
        "geometry_key": sheet.key,
        "frame": FRAME,
        "frame_round_trip_units": sheet.round_trip,
    })
}

/// **The original a package of `poly` is judged against**
/// (`world-sheet-check --buz1-mended`): the mesa's sheet as the mission
/// draws it where `mended` holds it, else the archive's `mesh`.
#[must_use]
pub fn original(
    mended: &BTreeMap<String, MendedSheet>,
    poly: &str,
    mesh: &Mesh,
) -> Vec<[[f32; 3]; 3]> {
    let Some(sheet) = mended.get(&poly.to_ascii_uppercase()) else {
        return crate::world_export::drawn_triangles(mesh);
    };
    // The faces the mission draws, fanned as the export writes them (its
    // collision triangles keep the overlaps `clip_overlaps` cuts from the
    // drawing alone).
    let mut out = Vec::new();
    for index in drawn_indices(&sheet.mesh) {
        let block = &sheet.mesh.blocks[index];
        let at = |i: u32| {
            let v = block.vertices[i as usize];
            [v.x, v.y, v.z]
        };
        for face in &block.faces {
            let live = face.live_indices();
            if live.len() < 3 || live.iter().any(|&i| i as usize >= block.vertices.len()) {
                continue;
            }
            for k in 1..live.len() - 1 {
                out.push([at(live[0]), at(live[k]), at(live[k + 1])]);
            }
        }
    }
    out
}

/// **The resource as the mission places it with the mesa lowered**
/// (`world-sheet-check --buz1-mended`): `buz1_mesa::lowered` with
/// `Mesa::Mended` (the top's placements down by `DROP`, the runway to its
/// 3 cm), where `mended` and the resource is the mesa's; else `None`.
#[must_use]
pub fn lowered(
    mended: bool,
    resolution: &mercs_formats::bwd_scene::SceneResolution,
    resource: &str,
    names: &BTreeMap<i16, String>,
) -> Option<mercs_formats::bwd_scene::SceneResolution> {
    if !mended {
        return None;
    }
    buz1_mesa::lowered(resolution, resolution, resource, Mesa::Mended, |id| {
        names.get(&id).map(String::as_str)
    })
    .map(|(patched, _)| patched)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placement_inverts_to_its_own_frame() {
        // 301 degrees about y, a translation: the mesa's sheets' form.
        let (s, c) = (301f64.to_radians().sin(), 301f64.to_radians().cos());
        let m = Matrix4 {
            rows: [
                [c, 0.0, s, -52_510.0],
                [0.0, 1.0, 0.0, 0.0],
                [-s, 0.0, c, 7_799.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        let local = inverse(&m).expect("inverts");
        for p in [
            [0.0, 0.0, 0.0],
            [1_234.5, 10_000.0, -98_765.25],
            [-4.0, 185_904.0, 7.0],
        ] {
            let placed = m.transform_point(p);
            let back = m.transform_point(local(placed));
            assert!(back.iter().zip(placed).all(|(a, b)| (a - b).abs() < 1e-6));
            let there = local(placed);
            assert!(
                there.iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-6),
                "{there:?} {p:?}"
            );
        }
        let flat = Matrix4 {
            rows: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        assert!(
            inverse(&flat).is_none(),
            "a flattened placement does not invert"
        );
    }

    /// **The five sheets come out as the mission draws them**, under the
    /// archive's keys, each within a hundredth of a unit of the world's faces
    /// when placed back. Needs the archive:
    /// `MERCS_PRJ=.../MW2.PRJ cargo test -p mercs-remake buz1_mended -- --ignored`.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_mesa_comes_out_as_the_mission_draws_it() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set");
        let archive = std::fs::read(&path).expect("the archive reads");
        let resources = assembly::bwd_resources(&archive);
        let sheets = sheets(&archive, &resources).expect("the mesa exports");
        let names: Vec<&str> = sheets.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["TL1CRCLA", "TL1CRCLB", "TL1CRCLC", "TL1CRCLD", "TL1CRCLE"]
        );
        for (name, sheet) in &sheets {
            assert!(sheet.round_trip < 0.01, "{name}: {}", sheet.round_trip);
            assert_ne!(
                geometry_key(&sheet.mesh),
                sheet.key,
                "{name}: the shape differs from the archive's"
            );
            let top = drawn_indices(&sheet.mesh)
                .into_iter()
                .flat_map(|b| &sheet.mesh.blocks[b].vertices)
                .map(|v| v.y)
                .fold(f32::MIN, f32::max);
            assert!(
                (top - buz1_mesa::LOWERED_TOP as f32).abs() <= 0.5,
                "{name}: its top at {top}"
            );
        }
    }
}
