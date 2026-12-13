//! The indexed meshes against the faces' path (ADR 0223): what is built,
//! that the module validates, and the same sheet drawn both ways.

use super::super::TextureFilter;
use super::super::image_look::{self, Look};
use super::super::world_materials::{self, Map, Material, Registry};
use super::*;
use mercs_render::math::Mat4;
use mercs_render::texture::SkyAnimation;
use std::sync::Arc;

const SIZE: (u32, u32) = (640, 360);
const BACKGROUND: [u8; 4] = [255, 0, 255, 255];
/// The sheet's quads a side.
const GRID: usize = 24;

/// A GPU test that outlives its deadline ends the process, as `world.rs`'s.
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(test: &'static str) -> Watchdog {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(600);
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
            eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
            std::process::abort();
        }
    });
    Watchdog(done)
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// **A sheet as the client hands one**: a rolling grid of triangles below
/// the eye, each a face with normalised texels, with each face's morph
/// endpoint (the same grid at four tenths of its height, its texels a
/// little along) and the smooth normals at both.
struct Sheet {
    faces: Vec<Face>,
    targets: Vec<Face>,
    normals: Vec<SmoothNormalCorners>,
}

fn sheet(image: Option<usize>) -> Sheet {
    let height =
        |x: f32, z: f32, scale: f32| -150.0 + scale * 40.0 * (x / 130.0).sin() * (z / 170.0).cos();
    let normal = |x: f32, z: f32, scale: f32| {
        let dx = scale * 40.0 / 130.0 * (x / 130.0).cos() * (z / 170.0).cos();
        let dz = -scale * 40.0 / 170.0 * (x / 130.0).sin() * (z / 170.0).sin();
        let n = Vec3::new(-dx, 1.0, -dz).normalised();
        [n.x, n.y, n.z]
    };
    let at = |i: usize, j: usize| (-480.0 + 40.0 * i as f32, -100.0 - 40.0 * j as f32);
    let mut out = Sheet {
        faces: Vec::new(),
        targets: Vec::new(),
        normals: Vec::new(),
    };
    for j in 0..GRID {
        for i in 0..GRID {
            let (a, b, c, d) = ((i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1));
            for corners in [[a, b, c], [b, d, c]] {
                let face = |scale: f32, along: f32| {
                    let mut face = Face::triangle(
                        corners.map(|(i, j)| {
                            let (x, z) = at(i, j);
                            Vec3::new(x, height(x, z, scale), z)
                        }),
                        [200, 180, 120],
                    );
                    for (texel, (i, j)) in face.texels.iter_mut().zip(corners) {
                        *texel = [i as f32 / 4.0 + along, j as f32 / 4.0];
                    }
                    face.image = image;
                    face.channel = 0x16C;
                    face.texels_normalised = true;
                    face
                };
                out.faces.push(face(1.0, 0.0));
                out.targets.push(face(0.4, 0.03));
                out.normals.push([1.0, 0.4].map(|scale| {
                    corners.map(|(i, j)| {
                        let (x, z) = at(i, j);
                        normal(x, z, scale)
                    })
                }));
            }
        }
    }
    out
}

/// A checker of two colours, sixteen texels a side.
fn checker() -> Texture {
    Texture {
        width: 16,
        height: 16,
        mode_word: 0,
        texels: (0..256)
            .map(|i| {
                if (i % 16 + i / 16) % 2 == 0 {
                    [230, 220, 200, 255]
                } else {
                    [70, 90, 60, 255]
                }
            })
            .collect(),
    }
}

/// A material with something in each map: a striped albedo, a normal map
/// of slanted bands, and a rough, half-occluded surface.
fn material() -> Material {
    material_with(false)
}

/// [`material`], and with `steep` a steep rock paired over it, its band
/// set so the sheet's slopes run from none of it to the whole.
fn material_with(steep: bool) -> Material {
    let size = 32u32;
    let texel = |f: &dyn Fn(u32, u32) -> [u8; 4]| -> Vec<u8> {
        (0..size * size)
            .flat_map(|i| f(i % size, i / size))
            .collect()
    };
    Material {
        albedo: Some(Map::square(
            size,
            texel(&|x, y| {
                if (x / 4 + y / 8) % 2 == 0 {
                    [200, 150, 90, 255]
                } else {
                    [90, 110, 140, 255]
                }
            }),
        )),
        normal: Some(Map::square(
            size,
            texel(&|x, y| {
                if (x / 8) % 2 == 0 {
                    [168, 128, 230, 255]
                } else {
                    [128, 88 + (y % 8) as u8, 230, 255]
                }
            }),
        )),
        orm: Some(Map::square(size, texel(&|_, _| [180, 150, 0, 255]))),
        slope: steep.then(|| {
            Box::new(Material {
                albedo: Some(Map::square(
                    size,
                    texel(&|x, y| {
                        if (x / 2 + y / 2) % 2 == 0 {
                            [150, 140, 130, 255]
                        } else {
                            [95, 100, 110, 255]
                        }
                    }),
                )),
                normal: Some(Map::square(
                    size,
                    texel(&|x, _| [108 + 5 * (x % 8) as u8, 128, 230, 255]),
                )),
                orm: Some(Map::square(size, texel(&|_, _| [220, 200, 0, 255]))),
                ..Material::default()
            })
        }),
        slope_band: if steep {
            [0.004, 0.03]
        } else {
            Material::default().slope_band
        },
        ..Material::default()
    }
}

/// What a drawing of the sheet is asked for.
#[derive(Clone, Copy)]
struct Case {
    /// The draw's morph: 0 an ordinary draw, 1 and over a sheet's.
    morph: f32,
    /// Whether the faces carry their endpoints and smooth normals.
    sheet: bool,
    /// Whether the image is dressed in [`material`].
    dressed: bool,
    /// Whether a point light stands over the sheet, and whether the lights
    /// fall off with distance (Enhanced's law) or light their box.
    lit: bool,
    falloff: bool,
    /// How far the draw lifts the sheet: over the eye, its underside is
    /// what a view up at it sees.
    lift: f32,
    /// The pass's far distance and its back-face test.
    far: f32,
    backface: bool,
    /// The way the eye looks.
    forward: [f32; 3],
    /// Whether the material carries a steep rock over it, and whether that
    /// rock is read lean (`SLOPE_LEAN_LEVER`) and at what least weight.
    steep: bool,
    lean: Option<f32>,
}

const CASE: Case = Case {
    morph: 0.0,
    sheet: false,
    dressed: false,
    lit: false,
    falloff: true,
    lift: 0.0,
    far: f32::INFINITY,
    backface: true,
    forward: [0.0, -0.35, -1.0],
    steep: false,
    lean: None,
};

/// The sheet drawn by the faces' path (`indexed` false) or as one indexed
/// mesh, and what the device held of it: the faces' vertices, and the
/// mesh's corners and triangles.
fn drawn(case: Case, indexed: bool) -> (Vec<[u8; 4]>, [usize; 3]) {
    let images = [checker()];
    let made = sheet(Some(0));
    let keys: Vec<_> = images
        .iter()
        .map(|image| {
            mercs_texgen::pixel_key(image.width, image.height, image.texels.as_flattened()).ok()
        })
        .collect();
    let registry = match (case.dressed, keys[0]) {
        (true, Some(key)) => Registry::from([(key, Arc::new(material_with(case.steep)))]),
        _ => Registry::new(),
    };
    let look = Look::choose(TextureFilter::Linear, Some("on"), Some("linear"));
    SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(case.lean)));
    let count = made.faces.len();
    let chunks = [Chunk {
        faces: 0..count,
        origin: [0.0; 3],
    }];
    let shown = vec![true; count];
    let target = |index: usize| made.targets.get(index).copied();
    let normals = |index: usize| made.normals.get(index).copied();
    // One mesh: the sheet's whole range.
    #[allow(clippy::single_range_in_vec_init)]
    let meshes = [0..count];
    let lights = [PointLight {
        position: Vec3::new(60.0, -90.0 + case.lift, -420.0),
        colour: [0.9, 0.5, 0.2],
        radius: 260.0,
        falloff: case.falloff,
    }];
    // The law the world's shader is built under, this thread's own.
    set_career_law(if case.falloff {
        LightLaw::Falloff
    } else {
        LightLaw::Box
    });
    let lighting = Lighting {
        dynamic: if case.lit { &lights } else { &[] },
        ..Lighting::default()
    };
    let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 100_000.0);
    let eye = Vec3::new(0.0, 0.0, 0.0);
    let forward = Vec3::new(case.forward[0], case.forward[1], case.forward[2]).normalised();
    image_look::with_look(look, || {
        world_materials::with_registry(registry, || {
            let mut device =
                Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
            device.upload_images(&images);
            let held = device
                .upload_world(&Upload {
                    sheets: &[],
                    sheet_bands: &[],
                    sheet_cover: None,
                    sheet_roads: &[],
                    morph_target: case
                        .sheet
                        .then_some(&target as &dyn Fn(usize) -> Option<Face>),
                    smooth_normals: case.sheet.then_some(&normals as SmoothNormalSource<'_>),
                    faces: &made.faces,
                    images: &images,
                    keys: &keys,
                    chunks: &chunks,
                    drawn: &shown,
                    floor: None,
                    lighting: Lighting::default(),
                    fan: WorldFan::Faces,
                    meshes: if indexed { &meshes } else { &[] },
                })
                .expect("held");
            assert_eq!(held, count);
            let world = device.world.as_ref().expect("a world");
            let sizes = [
                (world.vertices.size() / STRIDE) as usize,
                world.meshes.as_ref().map_or(0, |m| m.corners),
                world.meshes.as_ref().map_or(0, |m| m.triangles),
            ];
            assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
            let mut rows: [[f32; 4]; 3] = std::array::from_fn(|r| {
                let mut row = [0.0f32; 4];
                row[r] = 1.0;
                row
            });
            rows[1][3] = case.lift;
            use mercs_render::device::Device as _;
            assert!(device.draw_world(
                &ResidentWorldFrame {
                    view_projection: projection.multiply(Mat4::look_along(
                        eye,
                        forward,
                        Vec3::new(0.0, 1.0, 0.0)
                    )),
                    eye,
                    lighting,
                    fog: None,
                    far: case.far,
                    backface: case.backface,
                    sky: SkyAnimation::STILL,
                    floor_texels: None,
                },
                &[ResidentWorldDraw {
                    morph: case.morph,
                    faces: 0..count as u32,
                    rows,
                }],
            ));
            device.frame_boundary();
            set_career_law(LightLaw::Box);
            SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
            (device.read_back().expect("a read-back").colour, sizes)
        })
    })
}

/// How two frames of one view differ: the pixels one covers and the other
/// does not, the pixels both cover that differ by more than `over` levels
/// in a channel, the greatest difference, and the pixels both cover.
fn compared(a: &[[u8; 4]], b: &[[u8; 4]], over: u8) -> [usize; 4] {
    let (mut edge, mut off, mut most, mut both) = (0, 0, 0usize, 0);
    for (p, q) in a.iter().zip(b) {
        match (p[..3] != BACKGROUND[..3], q[..3] != BACKGROUND[..3]) {
            (true, true) => {
                both += 1;
                let d = (0..3)
                    .map(|c| usize::from(p[c].abs_diff(q[c])))
                    .max()
                    .unwrap_or(0);
                most = most.max(d);
                off += usize::from(d > usize::from(over));
            }
            (false, false) => {}
            _ => edge += 1,
        }
    }
    [edge, off, most, both]
}

/// **The faces of a mesh's range go to the mesh and nothing of them to the
/// faces' buffers**: three indices a face, the grid's corners shared (a
/// level's own, once), every corner's values the ones the faces' path gave
/// its vertices, and the faces before and after as they were.
#[test]
fn a_ranges_faces_are_built_into_the_mesh_alone() {
    let made = sheet(None);
    let count = made.faces.len();
    // A quad before the sheet and one after, which stay faces.
    let quad = |z: f32| {
        let mut face = Face::triangle(
            [
                Vec3::new(0.0, 0.0, z),
                Vec3::new(10.0, 0.0, z),
                Vec3::new(10.0, 10.0, z),
            ],
            [1, 2, 3],
        );
        face.positions[3] = Vec3::new(0.0, 10.0, z);
        face.corners = 4;
        face
    };
    let mut faces = vec![quad(-5.0)];
    faces.extend(&made.faces);
    faces.push(quad(-6.0));
    let chunks = [
        Chunk {
            faces: 0..1,
            origin: [0.0; 3],
        },
        Chunk {
            faces: 1..count + 1,
            origin: [10.0, 20.0, 30.0],
        },
        Chunk {
            faces: count + 1..count + 2,
            origin: [0.0; 3],
        },
    ];
    let shown = vec![true; faces.len()];
    let target = |index: usize| {
        index
            .checked_sub(1)
            .and_then(|i| made.targets.get(i).copied())
    };
    let normals = |index: usize| {
        index
            .checked_sub(1)
            .and_then(|i| made.normals.get(i).copied())
    };
    #[allow(clippy::single_range_in_vec_init)]
    let meshes = [1..count + 1];
    let upload = |meshes| Upload {
        sheets: &[],
        sheet_bands: &[],
        sheet_cover: None,
        sheet_roads: &[],
        morph_target: Some(&target),
        smooth_normals: Some(&normals),
        faces: &faces,
        images: &[],
        keys: &[],
        chunks: &chunks,
        drawn: &shown,
        floor: None,
        lighting: Lighting::default(),
        fan: WorldFan::Faces,
        meshes,
    };
    let by_faces = build(&upload(&[]));
    let indexed_upload = upload(&meshes);
    let measured = measure(&indexed_upload);
    assert_eq!(
        measured,
        Measured {
            faces: count + 2,
            vertices: 8,
            indices: 12,
            mesh_faces: count,
        }
    );
    let indexed = build(&indexed_upload);
    assert_eq!(indexed.faces, count + 2);
    assert_eq!(indexed.vertices.len(), 8);
    assert_eq!(indexed.indices.len(), 12);
    // The faces' buffers hold nothing of the sheet: its faces begin where
    // the quad after it does.
    assert!(indexed.first_index[1..=count + 1].iter().all(|&i| i == 6));
    assert_eq!(indexed.first_index.last(), Some(&12));
    // The grid's corners once each, three indices a face.
    let mesh = &indexed.mesh;
    assert_eq!(mesh.indices.len(), 3 * count);
    assert_eq!(mesh.corners.len(), (GRID + 1) * (GRID + 1));
    assert_eq!(by_faces.vertices.len(), 8 + 3 * count);
    // Every corner is the faces' path's vertex there: its place, texels and
    // smooth normal, and the endpoints the faces' path kept in the fan's
    // fields.
    for face in 0..count {
        for corner in 0..3 {
            let old = by_faces.vertices[4 + 3 * face + corner];
            let new = mesh.corners[mesh.indices[3 * face + corner] as usize];
            assert_eq!(new.position, old.position);
            assert_eq!(new.uv, old.uv);
            assert_eq!(new.normal, old.normal);
            assert_eq!(new.target_position, old.plane);
            assert_eq!(new.target_uv, [old.map_u[0], old.map_u[1]]);
            assert_eq!(new.target_normal, old.map_v);
        }
    }
    // One run a kind: the quad, the sheet as a mesh, the quad.
    let runs: Vec<_> = indexed
        .runs
        .iter()
        .map(|run| {
            (
                run.faces.clone(),
                run.mesh.map(|m| (m.range, m.first, m.smooth)),
            )
        })
        .collect();
    assert_eq!(
        runs,
        [
            (0..1, None),
            (1..count as u32 + 1, Some((0, 0, true))),
            (count as u32 + 1..count as u32 + 2, None),
        ]
    );
    let word = indexed.runs[1].mesh.expect("a mesh").word;
    assert_eq!(word, 200 | 180 << 8 | 120 << 16);
    // A draw of some of its faces is those triangles of the mesh; the
    // faces' own pieces hold none of it.
    let found = mesh::pieces(&indexed.runs, 11..21, false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].piece.indices, 30..60);
    assert_eq!(found[0].faces, 11..21);
    assert!(
        pieces(
            &indexed.runs,
            &indexed.first_index,
            1..count as u32 + 1,
            0,
            false
        )
        .is_empty()
    );
    assert_eq!(
        pieces(
            &indexed.runs,
            &indexed.first_index,
            0..count as u32 + 2,
            0,
            false
        )
        .iter()
        .map(|p| p.indices.clone())
        .collect::<Vec<_>>(),
        [0..6, 6..12]
    );
}

/// **The meshes' module validates** under either light law, with the
/// position invariant and not, and with the sheets' own band and the
/// ground's layer patched into the world's text first (a shader that fails
/// draws nothing).
pub(crate) fn the_meshes_module_validates() {
    // The world's text under a law, as a flight of that law is handed it
    // (the law is this thread's own under test).
    let enhanced = |falloff: bool| {
        set_career_law(if falloff {
            LightLaw::Falloff
        } else {
            LightLaw::Box
        });
        let source = shader_source("enhanced")
            .replace("{{MIPS}}", "true")
            .replace("{{LINEAR_LIGHT}}", "true")
            .replace("{{EXPOSURE}}", "1.0")
            .replace("{{SHADING_DEBUG}}", "0u");
        set_career_law(LightLaw::Box);
        source
    };
    let validate = |source: &str, what: &str| {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        module
    };
    for falloff in [false, true] {
        for invariant in [false, true] {
            let world = enhanced(falloff);
            let world = if invariant {
                invariant_position(&world)
            } else {
                world
            };
            let source = mesh::shader(&world, falloff, invariant).expect("the Enhanced text");
            let module = validate(&source, &format!("falloff {falloff} invariant {invariant}"));
            for entry in [
                "vs_mesh",
                "vs_mesh_depth",
                "vs_mesh_shadow",
                "fs_mesh",
                "fs_mesh_prepass",
                "fs_mesh_shadow_keyed",
            ] {
                assert!(
                    module.entry_points.iter().any(|e| e.name == entry),
                    "{entry}"
                );
            }
            // The law's lines alone, as the faces' text.
            assert_eq!(source.contains("light_reach(d, light.w)"), falloff);
            assert!(!source.contains("//[["));
        }
    }
    // The sheets' own band patched in first, as an upload with one does.
    let banded = super::super::sheet_surface::patched(&enhanced(true), &[[0.1, 0.3]], None)
        .expect("the band's anchors");
    validate(
        &mesh::shader(&banded, true, true).expect("the Enhanced text"),
        "with a sheet's band",
    );
    // A plain variant's text has no mesh module.
    assert_eq!(mesh::shader(&shader_source("linear"), false, false), None);
}

/// **The faces' modules are the text they were**: nothing of the meshes'
/// section is in the world's own source under any variant.
#[test]
fn the_faces_text_holds_nothing_of_the_meshes() {
    for filter in ["nearest", "linear", "enhanced"] {
        let source = shader_source(filter);
        for name in ["vs_mesh", "MeshVaryings", "FAR_TEST", "mesh_word"] {
            assert!(!source.contains(name), "{filter}: {name}");
        }
    }
}

/// **A sheet drawn indexed is the sheet the faces' path draws.** The same
/// triangles on the same pixels (its corners are placed by the same
/// arithmetic), a fragment's place and texels interpolated where the faces'
/// path met the pixel's ray with the triangle's plane, so a few levels'
/// rounding apart and no more: by its smooth normals at each of the morph's
/// ends and between, by its triangles' own planes, with and without a
/// material, a point light over it. And the mesh holds a corner once where
/// the faces' path held one a triangle.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn a_sheet_drawn_indexed_is_the_sheet_drawn_by_faces() {
    let _watchdog = watchdog("a_sheet_drawn_indexed_is_the_sheet_drawn_by_faces");
    let cases = [
        ("an ordinary draw, its image", CASE),
        (
            "an ordinary draw, a material",
            Case {
                dressed: true,
                ..CASE
            },
        ),
        (
            "an ordinary draw, a material and a light",
            Case {
                dressed: true,
                lit: true,
                ..CASE
            },
        ),
        (
            "an ordinary draw, its image and a light",
            Case { lit: true, ..CASE },
        ),
        (
            "an ordinary draw, its image and a light's box",
            Case {
                lit: true,
                falloff: false,
                ..CASE
            },
        ),
        (
            "a sheet between its levels, a material and a light's box",
            Case {
                morph: 1.5,
                sheet: true,
                dressed: true,
                lit: true,
                falloff: false,
                ..CASE
            },
        ),
        (
            "a sheet at its level",
            Case {
                morph: 1.0,
                sheet: true,
                ..CASE
            },
        ),
        (
            "a sheet between its levels, a material and a light",
            Case {
                morph: 1.4,
                sheet: true,
                dressed: true,
                lit: true,
                ..CASE
            },
        ),
        (
            "a sheet at the next level, a material",
            Case {
                morph: 2.0,
                sheet: true,
                dressed: true,
                ..CASE
            },
        ),
        (
            "a sheet between its levels, its image and a light",
            Case {
                morph: 1.6,
                sheet: true,
                lit: true,
                ..CASE
            },
        ),
    ];
    for (name, case) in cases {
        let (faces, held_faces) = drawn(case, false);
        let (indexed, held_indexed) = drawn(case, true);
        let triangles = 2 * GRID * GRID;
        assert_eq!(held_faces, [3 * triangles, 0, 0], "{name}");
        assert_eq!(
            held_indexed,
            [1, (GRID + 1) * (GRID + 1), triangles],
            "{name}: a corner once"
        );
        let [edge, off, most, both] = compared(&faces, &indexed, 3);
        println!("{name}: {both} pixels, {edge} at an edge, {off} over 3 levels, the most {most}");
        assert!(both > 60_000, "{name}: the sheet fills the view ({both})");
        assert_eq!(edge, 0, "{name}: the same pixels covered");
        assert!(
            off * 2000 < both,
            "{name}: {off} of {both} pixels over 3 levels apart (the most {most})"
        );
    }
}

/// **The faces a view does not see are left out the same way.** The sheet
/// lifted over the eye and seen from below: with the back-face test on both
/// paths draw the same few of its triangles (those far ones whose own plane
/// the eye is still over); with it off both draw its whole underside, its
/// triangles' planes turned as the faces' normals are.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn a_mesh_seen_from_behind_is_culled_as_its_faces_are() {
    let _watchdog = watchdog("a_mesh_seen_from_behind_is_culled_as_its_faces_are");
    let under = Case {
        lift: 300.0,
        forward: [0.0, 0.35, -1.0],
        ..CASE
    };
    for (name, case) in [
        ("its image", under),
        (
            "a material and a light",
            Case {
                dressed: true,
                lit: true,
                ..under
            },
        ),
        (
            "a sheet between its levels, a material and a light",
            Case {
                morph: 1.3,
                sheet: true,
                dressed: true,
                lit: true,
                ..under
            },
        ),
        (
            "a sheet at its level, its image",
            Case {
                morph: 1.0,
                sheet: true,
                ..under
            },
        ),
    ] {
        let (faces, _) = drawn(case, false);
        let (indexed, _) = drawn(case, true);
        let [edge, off, most, kept] = compared(&faces, &indexed, 3);
        println!(
            "{name}, the test on: {kept} pixels, {edge} at an edge, {off} over 3 levels, the most {most}"
        );
        assert_eq!(edge, 0, "{name}: the same triangles left out");
        // Slivers seen along their own planes: a handful of pixels.
        assert!(off <= 4, "{name}: {off} of {kept} (the most {most})");
        let open = Case {
            backface: false,
            ..case
        };
        let (faces, _) = drawn(open, false);
        let (indexed, _) = drawn(open, true);
        let [edge, off, most, both] = compared(&faces, &indexed, 3);
        println!(
            "{name}, from behind: {both} pixels, {edge} at an edge, {off} over 3 levels, the most {most}"
        );
        assert!(
            both > 60_000,
            "{name}: its underside fills the view ({both})"
        );
        assert!(
            kept * 2 < both,
            "{name}: the test left most of it out ({kept} of {both})"
        );
        assert_eq!(edge, 0, "{name}: the same pixels covered");
        assert!(
            off * 2000 < both,
            "{name}: {off} of {both} pixels over 3 levels apart (the most {most})"
        );
    }
}

/// **A pass with a far distance drops a triangle wholly past it**, as the
/// faces' vertex stage drops such a face: the same pixels covered by both.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn a_mesh_past_the_far_distance_is_dropped_as_its_faces_are() {
    let _watchdog = watchdog("a_mesh_past_the_far_distance_is_dropped_as_its_faces_are");
    let whole = drawn(CASE, true).0;
    let case = Case { far: 400.0, ..CASE };
    let (faces, _) = drawn(case, false);
    let (indexed, _) = drawn(case, true);
    let [edge, off, most, both] = compared(&faces, &indexed, 3);
    let [_, _, _, all] = compared(&whole, &whole, 3);
    println!(
        "far 400: {both} of {all} pixels, {edge} at an edge, {off} over 3 levels, the most {most}"
    );
    assert!(
        both > 10_000 && both * 20 < all * 19,
        "part of the sheet is past it"
    );
    assert_eq!(edge, 0, "the same triangles dropped");
    assert!(off * 2000 < both);
}

/// **The steep rock read lean validates** (`SLOPE_LEAN_LEVER`, ADR 0225)
/// under either light law, alone, with a sheet's band patched in after it
/// and as the meshes' module; and with the lever off the text is the one it
/// was.
pub(crate) fn the_lean_steep_rock_validates() {
    let validate = |source: &str, what: &str| {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
    };
    let filled = |source: String| {
        source
            .replace("{{MIPS}}", "true")
            .replace("{{LINEAR_LIGHT}}", "true")
            .replace("{{EXPOSURE}}", "1.0")
            .replace("{{SHADING_DEBUG}}", "0u")
    };
    for falloff in [false, true] {
        set_career_law(if falloff {
            LightLaw::Falloff
        } else {
            LightLaw::Box
        });
        // The rock and the patches as they were before the one projection
        // became the default (`MERCS_ROCK_FORM=whole`, `MERCS_PATCH_FORM=cells`).
        FORMS_FORCED.with(|forced| forced.set(Some((Some("whole"), Some("cells")))));
        SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(None)));
        let whole = shader_source("enhanced");
        SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(Some(0.01))));
        let lean = shader_source("enhanced");
        // A plain variant has no steep rock, and is left alone.
        assert_eq!(shader_source("linear"), shader_source_whole("linear"));
        SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
        FORMS_FORCED.with(|forced| forced.set(None));
        set_career_law(LightLaw::Box);
        assert_eq!(whole, shader_source_whole_for(falloff));
        assert_ne!(lean, whole);
        assert!(!whole.contains("lean_covered") && lean.contains("lean_covered"));
        assert!(lean.contains("if w.x >= 0.01 {"));
        // The rock's nine samples are still nine in the text, each under
        // its axis's weight; the base layer's are under the rock's cover.
        assert_eq!(lean.matches("textureSampleGrad(slope_").count(), 9);
        let lean = filled(lean);
        validate(&lean, &format!("lean, falloff {falloff}"));
        let banded = super::super::sheet_surface::patched(&lean, &[[0.1, 0.3]], None)
            .expect("the band's anchors under the lean text");
        validate(&banded, "lean with a sheet's band");
        validate(
            &mesh::shader(&banded, falloff, true).expect("the Enhanced text"),
            "lean as the meshes' module",
        );
    }
    assert_eq!(slope_lean_from(Some(" 0.05 ")), Some(0.05));
    // On by default (the owner's word, 2026-12-03), and under any word that
    // is neither off nor a least in range.
    for word in [
        None,
        Some("on"),
        Some("1"),
        Some(""),
        Some("0.5"),
        Some("-1"),
    ] {
        assert_eq!(slope_lean_from(word), Some(0.01), "{word:?}");
    }
    for word in [Some(" Off "), Some("0")] {
        assert_eq!(slope_lean_from(word), None, "{word:?}");
    }
}

/// **The rock probe's texts validate** (`MERCS_ROCK_PROBE`, a measurement
/// instrument): the world's text, whole and lean, with its steep rock's
/// block cut and kept-but-never-taken, alone, with a sheet's band and as the
/// meshes' module; the relief ground's, as its own and as the grid's. The
/// lean world's base layer is read again where the rock would cover it.
pub(crate) fn the_rock_probes_validate() {
    let validate = |source: &str, what: &str| {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
    };
    let filled = |source: String| {
        source
            .replace("{{MIPS}}", "true")
            .replace("{{LINEAR_LIGHT}}", "true")
            .replace("{{EXPOSURE}}", "1.0")
            .replace("{{SHADING_DEBUG}}", "0u")
    };
    for least in [None, Some(0.01)] {
        SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(least)));
        let world = shader_source_whole_for(true);
        let world = least
            .and_then(|least| slope_lean_patched(&world, least))
            .unwrap_or(world);
        let ground = crate::hardware::terrain::ground_source_with(
            "enhanced",
            true,
            true,
            true,
            crate::hardware::terrain::FoliageRock::of(None),
        );
        SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
        for cut in [true, false] {
            let what = format!("lean {least:?}, cut {cut}");
            let probed = rock_probe_text(&world, cut).expect("the world's rock block");
            assert_ne!(probed, world);
            assert!(!probed.contains("    if weight > 0.0 {\n        samples += 9.0;"));
            if least.is_some() {
                assert!(probed.contains("let lean_covered = false && "));
            }
            let probed = filled(probed);
            validate(&probed, &format!("the world {what}"));
            let banded = super::super::sheet_surface::patched(&probed, &[[0.1, 0.3]], None)
                .expect("the band's anchors under the probed text");
            validate(&banded, &format!("the world banded {what}"));
            validate(
                &mesh::shader(&banded, true, true).expect("the Enhanced text"),
                &format!("the meshes' module {what}"),
            );
            let probed = rock_probe_text(&ground, cut).expect("the ground's rock block");
            validate(&probed, &format!("the ground {what}"));
            validate(
                &crate::hardware::terrain::grid_source(&probed).expect("the grid's entry"),
                &format!("the grid {what}"),
            );
        }
    }
    assert!(rock_probe_text(&shader_source_whole("linear"), true).is_none());
    // `MERCS_ROCK_FORM`: each form validates on both shaders, with the
    // rock's reads it says.
    for (word, reads, level) in [
        ("one", 3, false),
        ("one2", 2, false),
        ("one1", 1, false),
        ("one-iso", 3, true),
        ("one1-iso", 1, true),
        ("three-iso", 9, true),
    ] {
        let form = rock_form_from(Some(word), false).expect("a form");
        for least in [None, Some(0.01)] {
            SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(least)));
            let world = shader_source_whole_for(true);
            let world = least
                .and_then(|least| slope_lean_patched(&world, least))
                .unwrap_or(world);
            let ground = crate::hardware::terrain::ground_source_with(
                "enhanced",
                true,
                true,
                true,
                crate::hardware::terrain::FoliageRock::of(None),
            );
            SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
            let what = format!("{word}, lean {least:?}");
            let sampled = if level {
                "textureSampleLevel(slope_"
            } else {
                "textureSampleGrad(slope_"
            };
            let formed = slope_surface_form(&world, form).expect("the world's rock");
            assert_eq!(formed.matches(sampled).count(), reads, "{what}");
            let formed = filled(formed);
            validate(&formed, &format!("the world {what}"));
            let banded = super::super::sheet_surface::patched(&formed, &[[0.1, 0.3]], None)
                .expect("the band's anchors under the formed text");
            validate(
                &mesh::shader(&banded, true, true).expect("the Enhanced text"),
                &format!("the meshes' module {what}"),
            );
            let formed = slope_surface_form(&ground, form).expect("the ground's rock");
            assert_eq!(formed.matches(sampled).count(), reads, "{what}");
            validate(&formed, &format!("the ground {what}"));
            validate(
                &crate::hardware::terrain::grid_source(&formed).expect("the grid's entry"),
                &format!("the grid {what}"),
            );
        }
    }
    // `MERCS_PATCH_FORM`: both forms validate on both shaders, `plain` one
    // read of layer B, `tint` none.
    for tint in [false, true] {
        let world = filled(shader_source_whole_for(true));
        let ground = crate::hardware::terrain::ground_source_with(
            "enhanced",
            true,
            true,
            true,
            crate::hardware::terrain::FoliageRock::of(None),
        );
        let what = format!("patch tint {tint}");
        for (text, on) in [(&world, "world"), (&ground, "ground")] {
            let formed = patch_form_text(text, tint).expect("the variety's layer B");
            // The tap's definition and its other callers stay in the text;
            // `plain` adds its one call.
            assert_eq!(
                formed.matches("variety_tap_b(").count(),
                text.matches("variety_tap_b(").count() + usize::from(!tint),
                "{what} {on}"
            );
            assert!(
                !formed
                    .contains("variety_sum(lattice, metres, size, per_metre, gx, gy, true, edge)")
            );
            validate(&formed, &format!("the {on} {what}"));
            if on == "world" {
                let banded = super::super::sheet_surface::patched(&formed, &[[0.1, 0.3]], None)
                    .expect("the band's anchors under the patch text");
                validate(
                    &mesh::shader(&banded, true, true).expect("the Enhanced text"),
                    &format!("the meshes' module {what}"),
                );
            } else {
                validate(
                    &crate::hardware::terrain::grid_source(&formed).expect("the grid's entry"),
                    &format!("the grid {what}"),
                );
            }
        }
    }
    // One projection by default (the owner's word, 2026-12-04), and under
    // any word but `whole`, `off` or `0`; the patches read once with it.
    assert_eq!(rock_form_from(None, true), Some(ROCK_FORM_DEFAULT));
    assert_eq!(
        rock_form_from(Some("three"), false),
        Some(ROCK_FORM_DEFAULT)
    );
    assert_eq!(patch_form_from(None, true), Some(false));
    assert_eq!(patch_form_from(None, false), None);
    assert_eq!(patch_form_from(Some(" Cells "), true), None);
    assert_eq!(patch_form_from(Some("tint"), false), Some(true));
    for (word, ground, some) in [
        ("one/world", false, true),
        ("one/world", true, false),
        ("one1-iso/ground", true, true),
        ("on", false, true),
        (" Whole ", false, false),
        ("off", true, false),
        ("0", true, false),
    ] {
        assert_eq!(
            rock_form_from(Some(word), ground).is_some(),
            some,
            "{word} {ground}"
        );
    }
    // The words.
    for (word, ground, want) in [
        (Some("cut"), true, Some(true)),
        (Some(" Cut "), false, Some(true)),
        (Some("zero"), false, Some(false)),
        (Some("cut-ground"), true, Some(true)),
        (Some("cut-ground"), false, None),
        (Some("zero-world"), false, Some(false)),
        (Some("zero-world"), true, None),
        (Some("on"), true, None),
        (None, true, None),
    ] {
        assert_eq!(rock_probe_from(word, ground), want, "{word:?} {ground}");
    }
}

/// The Enhanced text as it was before the lean lever, under a law.
fn shader_source_whole_for(falloff: bool) -> String {
    set_career_law(if falloff {
        LightLaw::Falloff
    } else {
        LightLaw::Box
    });
    let source = shader_source_whole("enhanced");
    set_career_law(LightLaw::Box);
    source
}

/// **The steep rock read lean is the rock read whole, to a rounding**: the
/// sheet in a material with a steep rock over it, its slopes running from
/// none of the rock to the whole, drawn indexed with the lever off and on.
/// An axis under a hundredth of the weight is not read and the base layer
/// is not read under the whole rock; the picture moves by a level or two
/// where an axis drops out.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn the_steep_rock_read_lean_is_the_rock_read_whole() {
    let _watchdog = watchdog("the_steep_rock_read_lean_is_the_rock_read_whole");
    for (name, case) in [
        (
            "an ordinary draw",
            Case {
                dressed: true,
                steep: true,
                ..CASE
            },
        ),
        (
            "a sheet between its levels, a light",
            Case {
                morph: 1.4,
                sheet: true,
                dressed: true,
                steep: true,
                lit: true,
                ..CASE
            },
        ),
    ] {
        let plain = drawn(
            Case {
                steep: false,
                ..case
            },
            true,
        )
        .0;
        let (whole, _) = drawn(case, true);
        let (lean, _) = drawn(
            Case {
                lean: Some(0.01),
                ..case
            },
            true,
        );
        // The rock is there: the picture is not the base layer's alone.
        let [_, rocked, _, _] = compared(&plain, &whole, 8);
        let [edge, off, most, both] = compared(&whole, &lean, 3);
        println!(
            "{name}: {both} pixels, {rocked} moved by the rock, lean {off} over 3 levels, the most {most}"
        );
        assert!(
            rocked * 4 > both,
            "{name}: the rock covers the sheet ({rocked} of {both})"
        );
        assert_eq!(edge, 0, "{name}");
        assert!(
            off * 200 < both,
            "{name}: {off} of {both} pixels over 3 levels apart (the most {most})"
        );
    }
}
