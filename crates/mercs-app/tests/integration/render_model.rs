//! Renders one original model offscreen, end to end, and writes a PNG.
//!
//! **Ignored by default**; it needs an original archive. Offscreen rather than
//! windowed on purpose: the output can be opened, compared and kept, which is
//! what makes it evidence rather than a demonstration.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_model:: -- --ignored --nocapture
//! ```
//!
//! The rule from ADR 0004 does not transfer to this image: **a render that
//! looks right confirms nothing.** What it can do is refute — a model that
//! comes out inside out, inverted, or empty proves something upstream is wrong.

use crate::common::archive_if_set;
use mercs_assets::mesh::{self, Basis};
use mercs_formats::{poly, prj_directory};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};

/// Distinct colour per surface class, so the class decomposition is visible in
/// the image rather than having to be trusted.
fn albedo_for(class_nibble: u8) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 8] = [
        [205, 205, 210],
        [200, 120, 60],
        [90, 160, 210],
        [160, 200, 110],
        [210, 190, 90],
        [180, 100, 170],
        [110, 200, 190],
        [220, 90, 90],
    ];
    PALETTE[usize::from(class_nibble) % PALETTE.len()]
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn one_original_model_renders_offscreen() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");
    let by_id: std::collections::HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|r| (r.id, r)).collect();

    // A named subject if one is requested, otherwise the resource with the most
    // geometry, so the render exercises something substantial rather than
    // whichever happens to be first.
    let wanted = std::env::var("MERCS_RENDER_SYMBOL").ok();
    let mut best: Option<(String, mesh::Mesh)> = None;
    for symbol in &group.symbols {
        if let Some(wanted) = &wanted {
            if !symbol.name.eq_ignore_ascii_case(wanted) {
                continue;
            }
        }
        let Some(entry) = by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(resource) = poly::parse(content) else {
            continue;
        };
        let built = mesh::build(&resource, Basis::RightHandedNegatedZ);
        if best
            .as_ref()
            .is_none_or(|(_, m)| built.triangle_count() > m.triangle_count())
        {
            best = Some((symbol.name.clone(), built));
        }
    }
    let (symbol, model) = best.expect("no matching model; check MERCS_RENDER_SYMBOL");
    println!(
        "subject has {} blocks, {} vertices, {} triangles",
        model.blocks.len(),
        model.vertex_count(),
        model.triangle_count()
    );
    assert!(
        model.triangle_count() > 100,
        "subject is too small to judge"
    );

    // Bounds, so the camera frames the subject instead of guessing a distance.
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut triangles = Vec::with_capacity(model.triangle_count());
    for block in &model.blocks {
        for v in &block.vertices {
            for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        }
        for t in &block.triangles {
            let fetch = |i: u32| {
                block
                    .vertices
                    .get(i as usize)
                    .map(|v| Vec3::new(v.x, v.y, v.z))
            };
            if let (Some(a), Some(b), Some(c)) = (
                fetch(t.indices[0]),
                fetch(t.indices[1]),
                fetch(t.indices[2]),
            ) {
                triangles.push(Triangle {
                    positions: [a, b, c],
                    albedo: albedo_for(t.class.nibble()),
                });
            }
        }
    }
    let centre = Vec3::new(
        (lo[0] + hi[0]) * 0.5,
        (lo[1] + hi[1]) * 0.5,
        (lo[2] + hi[2]) * 0.5,
    );
    let radius = ((hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) * 0.5).max(1.0);
    println!("bounds {lo:?} .. {hi:?}");

    // Three-quarter view from the subject's front-right, slightly above: the
    // angle that would make a mirrored or upside-down model obvious.
    //
    // The subject's forward is **-Z** here, not +Z. Authored model space is
    // left-handed with forward at +Z, and the converter negates Z to reach a
    // right-handed basis, so a camera placed at +Z would frame the subject's
    // back. See docs/reverse-engineering/model-space-chirality.md.
    let distance = radius * 3.0;
    let eye = Vec3::new(
        centre.x + distance * 0.75,
        centre.y + distance * 0.45,
        centre.z - distance * 0.95,
    );
    let (width, height) = (960u32, 720u32);
    let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 1.0, 0.0));
    let projection = Mat4::perspective(
        60f32.to_radians(),
        width as f32 / height as f32,
        radius * 0.01,
        radius * 20.0,
    );

    let mut frame = Framebuffer::new(width, height);
    frame.clear([24, 26, 32, 255]);
    let stats = raster::draw(
        &mut frame,
        projection.multiply(view),
        &triangles,
        Lighting::default(),
    );
    println!("{stats:?}");
    println!("coverage {:.4}", frame.covered_fraction());

    assert_eq!(
        stats.rejected_near_plane, 0,
        "camera should be outside the subject"
    );
    assert_eq!(
        stats.clipped_near_plane, 0,
        "camera should be outside the subject"
    );
    assert!(
        stats.rasterised > triangles.len() / 4,
        "only {} of {} triangles produced pixels",
        stats.rasterised,
        triangles.len()
    );
    assert!(
        frame.covered_fraction() > 0.02,
        "coverage {} suggests nothing was drawn",
        frame.covered_fraction()
    );

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&directory).expect("output directory should be creatable");
        let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
        let path = std::path::Path::new(&directory).join(format!("{symbol}.png"));
        std::fs::write(&path, png).expect("PNG should be writable");
        println!("wrote {} for subject {symbol}", path.display());
    }
}
