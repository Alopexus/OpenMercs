//! Assembles one original world and renders it offscreen.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_scene:: -- --ignored --nocapture
//! ```
//!
//! Stage 4's acceptance is that a world assembles with **zero unresolved
//! geometry identifiers**, which is asserted here rather than eyeballed. The
//! image is for refutation only: a scene that looks right confirms nothing.

use std::collections::HashMap;

use crate::common::archive_if_set;
use mercs_assets::mesh::{self, Basis};
use mercs_assets::scene;
use mercs_formats::bwd_scene;
use mercs_formats::{bwd, poly, prj_directory};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};

fn albedo_for(class_nibble: u8) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 8] = [
        [188, 190, 196],
        [196, 132, 78],
        [104, 158, 196],
        [150, 186, 116],
        [200, 182, 104],
        [172, 112, 164],
        [116, 188, 180],
        [204, 106, 106],
    ];
    PALETTE[usize::from(class_nibble) % PALETTE.len()]
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn one_original_world_assembles_and_renders() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };

    // Geometry identifiers address the POLY group's index directly, so the
    // lookup is by resource id rather than by name.
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");
    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();

    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let bwd_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        bwd_group.resources.iter().map(|r| (r.id, r)).collect();

    // The world resource with the most placements, so the render exercises a
    // substantial scene rather than whichever parses first.
    let mut best: Option<(String, bwd_scene::SceneResolution)> = None;
    for symbol in &bwd_group.symbols {
        let Some(entry) = bwd_by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        // A world is a resource using the *block* placement language. The two
        // languages are provably disjoint, and a resource with placements but
        // no blocks is the model-state selector, not a scene.
        if resolved.blocks.is_empty() {
            continue;
        }
        let placed = resolved
            .placements
            .iter()
            .filter(|p| p.record.geometry_id > 0)
            .count();
        if placed
            > best.as_ref().map_or(0, |(_, r)| {
                r.placements
                    .iter()
                    .filter(|p| p.record.geometry_id > 0)
                    .count()
            })
        {
            best = Some((symbol.name.clone(), resolved));
        }
    }
    let (symbol, resolution) = best.expect("the archive should hold a placed world");
    println!(
        "world has {} blocks, {} placements, {} issues",
        resolution.blocks.len(),
        resolution.placements.len(),
        resolution.issues.len()
    );
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for issue in &resolution.issues {
        *kinds
            .entry(
                format!("{issue:?}")
                    .split(['{', '('])
                    .next()
                    .unwrap()
                    .trim()
                    .to_string(),
            )
            .or_default() += 1;
    }
    for (kind, count) in &kinds {
        println!("  issue {kind}: {count}");
    }

    let assembled = scene::assemble(&resolution, Basis::RightHandedNegatedZ, |id| {
        let entry = poly_by_id.get(&u16::try_from(id).ok()?)?;
        let content = prj_directory::resource_content(&bytes, entry).ok()?;
        let resource = poly::parse(content).ok()?;
        Some(mesh::build(&resource, Basis::RightHandedNegatedZ))
    });

    let anisotropic = assembled.instances.iter().filter(|i| i.anisotropic).count();
    println!(
        "assembled {} instances, {} vertices, {} triangles",
        assembled.instances.len(),
        assembled.vertex_count(),
        assembled.triangle_count()
    );
    println!("anisotropically scaled instances: {anisotropic}");
    println!("skipped: {}", assembled.skipped.len());
    println!("unresolved geometry: {}", assembled.unresolved_geometry());

    // Stage 4's acceptance criterion.
    assert_eq!(
        assembled.unresolved_geometry(),
        0,
        "every placed geometry identifier must resolve"
    );
    assert!(
        assembled.instances.len() > 10,
        "only {} instances assembled",
        assembled.instances.len()
    );

    // Frame the whole world.
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut triangles = Vec::with_capacity(assembled.triangle_count());
    for instance in &assembled.instances {
        for v in &instance.vertices {
            for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        }
        for t in &instance.triangles {
            let fetch = |i: u32| {
                instance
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
    println!("world bounds {lo:?} .. {hi:?}");

    // The ground: one flat quad at world Y = 0, recentred on the viewer. The
    // engine has no heightfield and no terrain lattice, so this is the whole of
    // it. Drawn last so a world that floats above or sinks below it is obvious.
    let ground_centre = ((lo[0] + hi[0]) * 0.5, (lo[2] + hi[2]) * 0.5);
    // The full span, which wraps behind the camera at this oblique angle. That
    // was previously fatal — the rasteriser rejected rather than clipped, so
    // the ground vanished entirely and had to be shrunk to a half-extent to
    // survive. It clips now, so the extent can be what the world implies.
    let ground_extent = (hi[0] - lo[0]).max(hi[2] - lo[2]);
    let ground = scene::ground_quad(ground_centre.0, ground_centre.1, ground_extent);
    let corner = |v: &mercs_assets::mesh::MeshVertex| Vec3::new(v.x, v.y, v.z);
    for indices in [[0usize, 1, 2], [0, 2, 3]] {
        triangles.push(Triangle {
            positions: [
                corner(&ground[indices[0]]),
                corner(&ground[indices[1]]),
                corner(&ground[indices[2]]),
            ],
            albedo: [58, 62, 70],
        });
    }

    let centre = Vec3::new((lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5);
    let radius = ((hi[0] - lo[0]).max(hi[2] - lo[2]) * 0.5).max(1.0);

    // An oblique view from above, which is how a scene's layout reads best and
    // how a world assembled into a heap rather than a layout would give itself
    // away immediately.
    let distance = radius * 1.6;
    let eye = Vec3::new(
        centre.x + distance * 0.8,
        centre.y + distance * 0.55,
        centre.z + distance * 0.8,
    );
    let (width, height) = (1280u32, 720u32);
    let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 1.0, 0.0));
    let projection = Mat4::perspective(
        55f32.to_radians(),
        width as f32 / height as f32,
        radius * 0.005,
        radius * 40.0,
    );

    let mut frame = Framebuffer::new(width, height);
    frame.clear([18, 20, 26, 255]);
    let stats = raster::draw(
        &mut frame,
        projection.multiply(view),
        &triangles,
        Lighting::default(),
    );
    println!("{stats:?}");
    println!("coverage {:.4}", frame.covered_fraction());
    assert!(
        frame.covered_fraction() > 0.01,
        "coverage {} suggests the world did not draw",
        frame.covered_fraction()
    );
    // The ground wraps behind the camera, so it must be split rather than lost.
    // Both halves matter: no split means the extent stopped short of the
    // camera and this is no longer testing clipping at all, while anything
    // rejected outright is geometry the frame is missing.
    assert!(
        stats.clipped_near_plane > 0,
        "nothing crossed the near plane, so clipping went untested"
    );
    assert_eq!(
        stats.rejected_near_plane, 0,
        "geometry was dropped whole rather than clipped"
    );

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&directory).expect("output directory should be creatable");
        let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
        let path = std::path::Path::new(&directory).join(format!("world-{symbol}.png"));
        std::fs::write(&path, png).expect("PNG should be writable");
        println!("wrote {}", path.display());
    }
}
