//! Does the archive wind its faces consistently, and which way?
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_winding:: -- --ignored --nocapture
//! ```
//!
//! **Why this had to be settled.** The original stores a model-space normal
//! in each face record at `+0x08` and the re-skin (`0x10004934`) rotates it
//! into `+0x14`; the shipped archive carries no such normal, so it is
//! computed at load and the only thing it can be computed from is the
//! winding. Two recovered behaviours then turn on the *sign* of it — the
//! model path's back-face cull at `0x10056EB6`, and the shadow's
//! upward-facing cull at `0x1005D2F5`, which is what
//! `mercs_render::raster::casts_shadow` reproduces.
//!
//! Until this suite existed the project had never checked. `raster::draw`
//! takes the absolute value of its Lambert term precisely so that it does
//! not have to care, and a shadow cannot do that: culling on the wrong sign
//! would keep an arbitrary half of a body and print a shadow full of holes.
//!
//! **The measure is the signed volume**, not "does the normal point away
//! from the centre". A Mech is limbed rather than convex, so a face on the
//! inside of a thigh points towards the model's centroid and is still wound
//! outward; the divergence theorem does not care. For a closed surface,
//! `∑ v0 · (v1 × v2) / 6` is the enclosed volume with the sign of the
//! winding, and it is near zero when the winding is inconsistent.

use mercs_assets::chassis_model;

/// The chassis this measures. Six shipped designs of different silhouettes —
/// bird-legged, humanoid, light and assault.
const CHASSIS: [&str; 6] = [
    "jenner", "maddog", "timbrwlf", "atlas", "firemoth", "warhawk",
];

/// A part whose volume-to-area ratio is beyond this, either way, is
/// decisively wound rather than mixed. A sphere's is `1 / (6√π)` ≈ `0.094`;
/// a part is neither closed nor spherical, and the shipped ones measure
/// between a tenth and a fifth of that.
const DECISIVE: f64 = 0.01;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// Signed volume and surface area of a triangle list about its own centroid.
fn volume_and_area(triangles: &[[mercs_assets::mesh::MeshVertex; 3]]) -> (f64, f64) {
    let mut centre = [0.0f64; 3];
    let mut counted = 0.0f64;
    for triangle in triangles {
        for vertex in triangle {
            centre[0] += f64::from(vertex.x);
            centre[1] += f64::from(vertex.y);
            centre[2] += f64::from(vertex.z);
            counted += 1.0;
        }
    }
    if counted == 0.0 {
        return (0.0, 0.0);
    }
    for axis in &mut centre {
        *axis /= counted;
    }
    let mut volume = 0.0f64;
    let mut area = 0.0f64;
    for triangle in triangles {
        let p: Vec<[f64; 3]> = triangle
            .iter()
            .map(|v| {
                [
                    f64::from(v.x) - centre[0],
                    f64::from(v.y) - centre[1],
                    f64::from(v.z) - centre[2],
                ]
            })
            .collect();
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        area += (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() * 0.5;
        volume += (p[0][0] * cross[0] + p[0][1] * cross[1] + p[0][2] * cross[2]) / 6.0;
    }
    (volume, area)
}

/// **Every part of every sampled chassis is wound outward**, so
/// `(v1 − v0) × (v2 − v0)` is the outward normal and the shadow's cull keeps
/// the upward-facing half of a body.
///
/// Per part rather than per chassis, because a chassis is several closed
/// bodies rather than one and a whole-model figure could hide one part wound
/// the other way among the rest.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_part_of_a_chassis_is_wound_outward() {
    let bytes = archive();
    let mut outward = 0usize;
    let mut inward: Vec<String> = Vec::new();
    let mut undecided = 0usize;
    let mut chassis = 0usize;

    for name in CHASSIS {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.triangles.is_empty() {
            continue;
        }
        chassis += 1;
        for (part, label) in model.part_nodes.iter().zip(&model.part_names) {
            let triangles = &model.triangles[part.triangles.clone()];
            // A decal or a flat plate encloses nothing and says nothing about
            // the winding either way.
            if triangles.len() < 4 {
                continue;
            }
            let (volume, area) = volume_and_area(triangles);
            if area == 0.0 {
                continue;
            }
            let ratio = volume / area.powf(1.5);
            if ratio > DECISIVE {
                outward += 1;
            } else if ratio < -DECISIVE {
                inward.push(format!("{name}/{label} {ratio:.4}"));
            } else {
                undecided += 1;
            }
        }
    }

    println!(
        "{chassis} chassis: {outward} parts wound outward, {} inward, {undecided} enclosing too little to say",
        inward.len()
    );
    assert_eq!(chassis, CHASSIS.len(), "every sampled chassis should load");
    assert!(
        outward >= 80,
        "the sample should be large enough to mean something: {outward} parts"
    );
    assert!(
        inward.is_empty(),
        "a part wound inward would break the shadow's cull: {inward:?}"
    );
}

/// The whole model too, as a second reading that does not depend on the part
/// ranges being right.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_whole_chassis_encloses_a_positive_volume() {
    let bytes = archive();
    for name in CHASSIS {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        assert!(!model.triangles.is_empty(), "{name} should load");
        let (volume, area) = volume_and_area(&model.triangles);
        let ratio = volume / area.powf(1.5);
        println!(
            "{name}: {} triangles, volume/area^1.5 {ratio:.4}",
            model.triangles.len()
        );
        assert!(
            ratio > DECISIVE,
            "{name} should enclose a clearly positive volume, not {ratio:.4}"
        );
    }
}
