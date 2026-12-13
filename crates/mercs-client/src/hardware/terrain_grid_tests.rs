//! The ground's tiles drawn from the grid they share (ADR 0224) against the
//! ground's own path: the list, the stitching's rule, the module, and the
//! same tiles drawn both ways.

use super::super::TextureFilter;
use super::super::image_look::{self, Look};
use super::*;
use mercs_render::device::{Device as _, ResidentWorldFrame, TerrainGround};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::Lighting;
use mercs_render::texture::{SkyAnimation, Texture};

const SIZE: (u32, u32) = (640, 360);
const BACKGROUND: [u8; 4] = [255, 0, 255, 255];

struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(test: &'static str) -> Watchdog {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(300);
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

/// **The grid is a tile's own list** where the tile has no stitched edge,
/// no flat cell and no turned one: the same triangles in the same order.
#[test]
fn the_grid_is_an_unstitched_tiles_own_list() {
    let heights: Vec<f32> = (0..VERTICES).map(|k| 10.0 + (k % 7) as f32).collect();
    let (own, raised) = cell_indices_cut(&heights, 0, [0; 4], Cut::Simulation, 400.0);
    assert_eq!(raised, MOST_INDICES);
    let grid: Vec<u32> = grid_indices().into_iter().map(u32::from).collect();
    assert_eq!(grid, own);
    assert_eq!(grid.len(), MOST_INDICES);
    assert!(grid.iter().all(|&i| (i as usize) < VERTICES));
}

/// The shader's `grid_index` less the tile's base, in Rust: where the grid's
/// vertex is drawn under `edges`.
fn grid_place(vertex: usize, edges: [u8; 4]) -> usize {
    let (mut i, mut j) = (vertex % TERRAIN_SIDE, vertex / TERRAIN_SIDE);
    let last = TERRAIN_SIDE - 1;
    if i == 0 && edges[0] > 0 {
        j = snapped(j, edges[0]);
    } else if i == last && edges[1] > 0 {
        j = snapped(j, edges[1]);
    }
    if j == 0 && edges[2] > 0 {
        i = snapped(i, edges[2]);
    } else if j == last && edges[3] > 0 {
        i = snapped(i, edges[3]);
    }
    j * TERRAIN_SIDE + i
}

/// **A stitched edge is the vertex's**: the grid's list with each vertex at
/// the place the stitching draws it, and the triangles that close up left
/// out, is the tile's own stitched list, for every mix of edges tried. And
/// a record's edges go through its float whole.
#[test]
fn the_grids_vertices_stitch_as_a_tiles_own_list_does() {
    let heights: Vec<f32> = (0..VERTICES).map(|k| 10.0 + (k % 5) as f32).collect();
    let grid = grid_indices();
    for edges in [
        [0, 0, 0, 0],
        [1, 0, 0, 0],
        [0, 2, 0, 0],
        [0, 0, 3, 0],
        [0, 0, 0, 4],
        [1, 2, 3, 4],
        [4, 4, 4, 4],
        [2, 0, 1, 3],
        [9, 0, 0, 1],
    ] {
        let (own, _) = cell_indices_cut(&heights, 0, edges, Cut::Simulation, 400.0);
        let stitched: Vec<u32> = grid
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]].map(|v| grid_place(usize::from(v), edges) as u32))
            .filter(|[p, q, r]| p != q && q != r && r != p)
            .flatten()
            .collect();
        assert_eq!(stitched, own, "{edges:?}");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let word = grid_edges(edges) as u32;
        let most = CELLS.trailing_zeros() as u8;
        for (k, e) in edges.iter().enumerate() {
            assert_eq!(
                (word >> (4 * k)) & 15,
                u32::from((*e).min(most)),
                "{edges:?}"
            );
        }
    }
}

/// **The grid's module validates** for every variant of the ground's
/// shader, with the fragment's depth written, tested early, and left to the
/// pipeline's bias; the ground's own text holds nothing of the section, and
/// a text with no such entry gives no module.
pub(crate) fn the_grids_module_validates() {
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
    for (variant, materials, mips, linear_light) in [
        ("nearest", false, false, false),
        ("linear", false, false, false),
        ("enhanced", false, true, false),
        ("enhanced", false, false, true),
        ("enhanced", true, false, false),
        ("enhanced", true, true, true),
    ] {
        let ground = ground_source(variant, materials, mips, linear_light);
        for name in ["vs_grid", "GridVaryings", "ground_fragment", "grid_index"] {
            assert!(
                !ground.contains(name),
                "{variant}: {name} in the ground's own text"
            );
        }
        let early = ground.replacen(
            "fn fs_main(",
            "@early_depth_test(greater_equal) fn fs_main(",
            1,
        );
        let biased = depth_by_bias(ground.clone());
        for (what, text) in [("written", &ground), ("early", &early), ("biased", &biased)] {
            let what = format!(
                "{variant} materials {materials} mips {mips} linear {linear_light}, depth {what}"
            );
            let source = grid_source(text).unwrap_or_else(|| panic!("{what}: the entry"));
            let module = validate(&source, &what);
            for entry in ["vs_grid", "vs_grid_offset", "vs_grid_shadow", "fs_grid"] {
                assert!(
                    module.entry_points.iter().any(|e| e.name == entry),
                    "{what}: {entry}"
                );
            }
            assert!(
                !module.entry_points.iter().any(|e| e.name == "fs_main"),
                "{what}"
            );
            assert!(!source.contains("{{"), "{what}: a hole left");
            assert_eq!(
                source.contains("@early_depth_test(greater_equal) fn fs_grid("),
                text.contains("@early_depth_test(greater_equal) fn fs_main("),
                "{what}"
            );
        }
        // **The tiles inside the floor's square** (ADR 0264): the biased
        // text less its discard alone, and the grid's module from it valid.
        let what = format!(
            "{variant} materials {materials} mips {mips} linear {linear_light}, inside the square"
        );
        let inside = without_square_discard(&biased).unwrap_or_else(|| panic!("{what}"));
        assert!(
            !inside.contains("discard;") && biased.contains("discard;"),
            "{what}"
        );
        assert_eq!(biased.lines().count(), inside.lines().count() + 3, "{what}");
        let module = validate(
            &grid_source(&inside).unwrap_or_else(|| panic!("{what}: the entry")),
            &what,
        );
        for entry in ["vs_grid_offset", "fs_grid"] {
            assert!(
                module.entry_points.iter().any(|e| e.name == entry),
                "{what}: {entry}"
            );
        }
    }
    assert_eq!(without_square_discard("fn other() {}\n"), None);
    // A tile wholly inside by more than the margin, ones at the edges, and
    // the square about a centre off the eye.
    let spacing = 2.0;
    let reach = CELLS as f32 * spacing;
    let eye = [100.0, 5.0, -40.0];
    let at = |dx: f32, dz: f32, centre: [f32; 2]| {
        inside_square(
            [eye[0] + dx, 0.0, eye[2] + dz],
            spacing,
            eye,
            centre,
            6400.0,
        )
    };
    assert!(at(-10.0, -10.0, [0.0, 0.0]) && at(6000.0, 0.0, [0.0, 0.0]));
    assert!(!at(6400.0 - reach, 0.0, [0.0, 0.0]) && !at(0.0, -6400.0, [0.0, 0.0]));
    assert!(!at(6000.0, 0.0, [-1000.0, 0.0]) && at(-6000.0, 0.0, [-1000.0, 0.0]));
    // On by default (ADR 0264), `off` alone the lever back.
    assert!(!early_reject_from(Some("off")) && !early_reject_from(Some(" OFF ")));
    assert!(
        early_reject_from(None) && early_reject_from(Some("on")) && early_reject_from(Some(""))
    );
    assert_eq!(grid_source("fn other() {}\n"), None);
    assert!(mesh_from(None), "the grid by default (ADR 0224)");
    assert!(mesh_from(Some("indexed")) && mesh_from(Some(" On ")) && mesh_from(Some("")));
    assert!(!mesh_from(Some(" Own ")) && !mesh_from(Some("off")) && !mesh_from(Some("0")));
}

/// A checker of two greys, sixteen texels a side.
fn checker() -> Texture {
    Texture {
        width: 16,
        height: 16,
        mode_word: 0,
        texels: (0..256)
            .map(|i| {
                if (i % 16 + i / 16) % 2 == 0 {
                    [210, 200, 170, 255]
                } else {
                    [110, 120, 90, 255]
                }
            })
            .collect(),
    }
}

/// A tile as the test makes it: its heights, its slopes, its origin and
/// its edges.
type Made = (Vec<f32>, Vec<[f32; 4]>, [f32; 3], [u8; 4]);

/// Nine tiles round the eye, 4 m a vertex: rolling ground, a patch in the
/// floor's plane, mixed stitched edges, and (with `cliff`) a tile with a
/// riser across its diagonal, whose cells the cut turns.
fn tiles_heights(cliff: bool) -> Vec<Made> {
    let spacing = 400.0f32;
    let span = spacing * CELLS as f32;
    let mut out = Vec::new();
    for (n, (tx, tz)) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, -2),
        (0, -2),
        (1, -2),
        (-1, -3),
        (0, -3),
        (1, -3),
    ]
    .into_iter()
    .enumerate()
    {
        let origin = [tx as f32 * span - span / 2.0, -600.0, tz as f32 * span];
        let mut heights = Vec::with_capacity(VERTICES);
        let mut slopes = Vec::with_capacity(VERTICES);
        for j in 0..TERRAIN_SIDE {
            for i in 0..TERRAIN_SIDE {
                let (x, z) = (
                    origin[0] + i as f32 * spacing,
                    origin[2] + j as f32 * spacing,
                );
                let mut h = 260.0 * (x / 2100.0).sin() * (z / 1700.0).cos() + 300.0;
                let mut slope = [
                    260.0 / 2100.0 * (x / 2100.0).cos() * (z / 1700.0).cos(),
                    -260.0 / 1700.0 * (x / 2100.0).sin() * (z / 1700.0).sin(),
                ];
                // A patch in the floor's plane, in the middle tile.
                if n == 4 && (4..10).contains(&i) && (5..12).contains(&j) {
                    h = 0.0;
                    slope = [0.0, 0.0];
                }
                // A riser across the diagonal of the last tile.
                if cliff && n == 8 && i > j {
                    h += 1500.0;
                }
                heights.push(h);
                slopes.push([slope[0], slope[1], 0.0, 0.0]);
            }
        }
        let edges = [
            [0, 0, 0, 0],
            [1, 0, 2, 0],
            [0, 3, 0, 1],
            [4, 4, 4, 4],
            [0, 0, 0, 0],
            [2, 1, 0, 0],
            [0, 0, 1, 1],
            [3, 0, 0, 2],
            [0, 0, 0, 0],
        ][n];
        out.push((heights, slopes, origin, edges));
    }
    out
}

/// The tiles drawn by the ground's pipeline, by its own path (`indexed`
/// false) or the grid's, under `look`; and how many went by the grid.
fn drawn(look: Look, indexed: bool, cliff: bool, lit: bool) -> (Vec<[u8; 4]>, u32) {
    let made = tiles_heights(cliff);
    let images = [checker()];
    let lights = [mercs_render::raster::PointLight {
        position: Vec3::new(300.0, 200.0, -9000.0),
        colour: [0.9, 0.5, 0.2],
        radius: 6000.0,
        falloff: true,
    }];
    let lighting = Lighting {
        dynamic: if lit { &lights } else { &[] },
        ..Lighting::default()
    };
    let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 10.0, 400_000.0);
    let forward = Vec3::new(0.0, -0.32, -1.0).normalised();
    MESH_FORCED.with(|forced| forced.set(Some(indexed)));
    let out = image_look::with_look(look, || {
        let mut device =
            Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
        device.upload_images(&images);
        assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
        let tiles: Vec<TerrainTile<'_>> = made
            .iter()
            .enumerate()
            .map(|(n, (heights, slopes, origin, edges))| TerrainTile {
                key: 7_000 + n as u64 + if cliff { 100 } else { 0 },
                heights,
                spacing: 400.0,
                origin: *origin,
                edges: *edges,
                raised: [200, 120, 40],
                flat: Some([90, 90, 90]),
                slopes,
            })
            .collect();
        assert!(device.draw_terrain(
            &TerrainFrame {
                craters: None,
                frame: ResidentWorldFrame {
                    view_projection: projection.multiply(Mat4::look_along(
                        Vec3::new(0.0, 0.0, 0.0),
                        forward,
                        Vec3::new(0.0, 1.0, 0.0),
                    )),
                    eye: Vec3::new(0.0, 0.0, 0.0),
                    lighting,
                    fog: None,
                    far: f32::INFINITY,
                    backface: false,
                    sky: SkyAnimation::STILL,
                    floor_texels: None,
                },
                eye: [0.0, 0.0, 0.0],
                depth_offset_steps: 1.0,
                contour: 0.0,
                ground: Some(TerrainGround {
                    image: Some(0),
                    albedo: [96, 92, 82],
                    texel_origin: [0.25, 0.75],
                    span: 1600.0,
                    floor_light: [0.7, 0.7, 0.7],
                    dynamic: [0.0, 0.0, 0.0],
                    centre: [0.0, 0.0],
                    half_extent: 200_000.0,
                    steep: None,
                    steep_slopes: [0.01, 0.02],
                }),
            },
            &tiles,
        ));
        let by_grid = device
            .pass
            .commands
            .iter()
            .map(|command| match command {
                Command::Terrain(recorded) => recorded.grid.end - recorded.grid.start,
                _ => 0,
            })
            .sum();
        device.frame_boundary();
        (device.read_back().expect("a read-back").colour, by_grid)
    });
    MESH_FORCED.with(|forced| forced.set(None));
    out
}

/// The pixels one frame covers and the other does not, those both cover
/// that differ by more than `over` levels, the greatest difference, and
/// the pixels both cover.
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

/// **The ground drawn from the grid is the ground its own path draws**:
/// nine tiles with rolling ground, a patch in the floor's plane and mixed
/// stitched edges, under the nearest fetch, the linear filter and the
/// Enhanced variant, a point light over them. The same pixels covered, a
/// triangle's plane from the fragment's derivatives a rounding from the
/// corners' own. Every tile goes by the grid; with a cliff across one, that
/// tile keeps its own list and the other eight go by the grid.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn the_ground_drawn_from_the_grid_is_the_ground_its_own_path_draws() {
    let _watchdog = watchdog("the_ground_drawn_from_the_grid_is_the_ground_its_own_path_draws");
    for (name, look, cliff, lit) in [
        ("nearest", Look::plain(TextureFilter::Nearest), false, false),
        ("linear", Look::plain(TextureFilter::Linear), false, false),
        (
            "enhanced",
            Look::choose(TextureFilter::Linear, Some("on"), Some("linear")),
            false,
            false,
        ),
        (
            "enhanced, a light",
            Look::choose(TextureFilter::Linear, Some("on"), Some("linear")),
            false,
            true,
        ),
        (
            "enhanced, a cliff",
            Look::choose(TextureFilter::Linear, Some("on"), Some("linear")),
            true,
            false,
        ),
    ] {
        let (own, none) = drawn(look, false, cliff, lit);
        let (grid, by_grid) = drawn(look, true, cliff, lit);
        assert_eq!(none, 0, "{name}: none by the grid with the lever off");
        assert_eq!(
            by_grid,
            if cliff { 8 } else { 9 },
            "{name}: the tiles by the grid"
        );
        let [edge, off, most, both] = compared(&own, &grid, 3);
        println!("{name}: {both} pixels, {edge} at an edge, {off} over 3 levels, the most {most}");
        assert!(both > 40_000, "{name}: the ground fills the view ({both})");
        assert_eq!(edge, 0, "{name}: the same pixels covered");
        assert!(
            off * 1000 < both,
            "{name}: {off} of {both} pixels over 3 levels apart (the most {most})"
        );
    }
}
