//! Renders a whole **assembled** chassis offscreen, from the side and from the
//! front, and writes PNGs.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_chassis:: -- --ignored --nocapture
//! ```
//!
//! Distinct from `render_model`, which draws one `POLY` resource. What this adds
//! is the **assembly** — the placement chain, the basis conversion and the
//! model-to-world frame — which is where every fault in this area has been.
//!
//! ADR 0004's rule holds: a render that looks right confirms nothing. This one
//! exists because of what it refuted. Before the placement transform took the
//! same basis change as the vertices, all three subjects came out with their
//! feet detached and floating behind the legs, while every numeric check on the
//! assembly passed — part counts, bounding box, symmetry, feet at `y ≈ 0`. The
//! **side** view is the one that showed it, because the fault was entirely in
//! `Z`.

use crate::common::archive_if_set;
use mercs_assets::chassis_model;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};

/// One straight-jointed Mech, one reverse-jointed one, and one the chirality
/// document lists as an exception. Three legs of different shapes, so a fault in
/// the front-to-back arrangement cannot hide behind one chassis's anatomy.
const SUBJECTS: [&str; 3] = ["TIMBRWLF", "CRAB", "SENTINEL"];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn assembled_chassis_render_offscreen() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };

    for chassis in SUBJECTS {
        let model = chassis_model::geometry(&bytes, chassis, 1);
        assert!(
            model.parts >= 13,
            "{chassis} assembled only {} parts",
            model.parts
        );

        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut triangles = Vec::with_capacity(model.triangles.len());
        for t in &model.triangles {
            for v in t {
                for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(c);
                    hi[i] = hi[i].max(c);
                }
            }
            triangles.push(Triangle {
                positions: [
                    Vec3::new(t[0].x, t[0].y, t[0].z),
                    Vec3::new(t[1].x, t[1].y, t[1].z),
                    Vec3::new(t[2].x, t[2].y, t[2].z),
                ],
                albedo: [190, 190, 200],
            });
        }
        let centre = Vec3::new(
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        );
        let radius = ((hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) * 0.5).max(1.0);
        println!(
            "{chassis}: {} parts, {} triangles, {:.0} units tall",
            model.parts,
            triangles.len(),
            model.height()
        );

        // World forward is +Z, so a camera at +Z frames the subject's front and
        // one on +X sees its right side. The side view is the diagnostic one.
        for (tag, eye) in [
            (
                "side",
                Vec3::new(centre.x + radius * 3.2, centre.y, centre.z),
            ),
            (
                "front",
                Vec3::new(
                    centre.x + radius * 1.8,
                    centre.y + radius * 0.6,
                    centre.z + radius * 2.6,
                ),
            ),
        ] {
            let (width, height) = (640u32, 720u32);
            let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 1.0, 0.0));
            let projection = Mat4::perspective(
                50f32.to_radians(),
                width as f32 / height as f32,
                radius * 0.01,
                radius * 20.0,
            );
            let mut frame = Framebuffer::new(width, height);
            frame.clear([20, 22, 28, 255]);
            let stats = raster::draw(
                &mut frame,
                projection.multiply(view),
                &triangles,
                Lighting::default(),
            );
            assert_eq!(
                stats.rejected_near_plane, 0,
                "{chassis} {tag}: camera should be outside the subject"
            );
            assert!(
                frame.covered_fraction() > 0.02,
                "{chassis} {tag}: coverage {} suggests nothing was drawn",
                frame.covered_fraction()
            );

            if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
                std::fs::create_dir_all(&directory).expect("output directory should be creatable");
                let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
                let path =
                    std::path::Path::new(&directory).join(format!("chassis-{chassis}-{tag}.png"));
                std::fs::write(&path, png).expect("PNG should be writable");
                println!("  wrote {}", path.display());
            }
        }
    }
}
