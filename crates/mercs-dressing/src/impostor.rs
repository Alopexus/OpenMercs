//! **Impostors**: a tree seen far off drawn as one card that turns to face
//! the eye (D3, [ADR 0050](../../../docs/decisions/0050-world-dressing.md)
//! section 4).
//!
//! Each tree's level 1 is drawn once, here, on the CPU, from the side
//! (looking along `-z`, orthographic), into one cell of an atlas:
//!
//! - **albedo**: the parts' own albedo maps sampled at each covered texel,
//!   sRGB, alpha the coverage (a cut-out at one half, as the foliage's), so
//!   the card is lit by the same law the meshes are;
//! - **normal**: the surface's normal at that texel in the card's own frame
//!   (`x` right, `y` up, `z` toward the eye), encoded as a tangent-space map
//!   is, so the card shades as the tree it stands for as it turns.
//!
//! Drawn at [`SUPERSAMPLE`] times the cell's size and averaged down, so the
//! coverage's edge is smooth; the colour of each uncovered texel is its
//! nearest covered neighbour's, so a filtered or reduced level never pulls
//! a dark fringe in from the empty background.
//!
//! **Deterministic**: integer pixel walks and `f32` arithmetic over the
//! library's own bytes, nothing hashed from addresses or the clock.

use crate::maps::Maps;
use crate::mesh::{Mesh, V3, cross, dot, normalize, sub};
use crate::props::{Kind, LEVELS, Material, Prop};

/// A cell's side, texels.
pub const CELL: u32 = 256;
/// The atlas's cells across; its rows grow as the trees need.
pub const COLUMNS: u32 = 4;
/// Each texel drawn as this many on a side, then averaged.
pub const SUPERSAMPLE: u32 = 3;
/// Which level of a tree its card is drawn from.
pub const SOURCE_LEVEL: usize = 1;
/// The sway weight at the card's top; it rises with the square of height.
pub const TOP_SWAY: f32 = 0.5;

/// Whether a kind of prop is drawn as a card when far off: the trees. A
/// shrub, a tuft or a rock is simply not drawn past its last level.
#[must_use]
pub fn has_impostor(kind: Kind) -> bool {
    matches!(kind, Kind::Broadleaf | Kind::Conifer | Kind::Snag)
}

/// Where one prop's card lies in the atlas and what it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The prop's name.
    pub prop: String,
    /// `[u0, v0, u1, v1]`: the drawn rectangle in the atlas, `v` down.
    pub uv: [f32; 4],
    /// The card's half width and height, metres: `x` in `[-half_width,
    /// half_width]`, `y` in `[0, height]`.
    pub half_width: f32,
    pub height: f32,
}

/// The atlas of every tree's card in one biome.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub albedo: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
    pub cards: Vec<Card>,
}

impl Atlas {
    /// The card's mesh in metres: one quad facing `+z`, its foot at the
    /// origin, its sway rising to [`TOP_SWAY`] at its top.
    #[must_use]
    pub fn mesh(card: &Card) -> Mesh {
        let mut mesh = Mesh::default();
        let [u0, v0, u1, v1] = card.uv;
        let (w, h) = (card.half_width, card.height);
        let n = [0.0, 0.0, 1.0];
        let a = mesh.vertex([-w, 0.0, 0.0], n, [u0, v1], 0.0);
        let b = mesh.vertex([w, 0.0, 0.0], n, [u1, v1], 0.0);
        let c = mesh.vertex([w, h, 0.0], n, [u1, v0], TOP_SWAY);
        let d = mesh.vertex([-w, h, 0.0], n, [u0, v0], TOP_SWAY);
        mesh.quad(a, b, c, d);
        mesh
    }

    /// Every byte, for a fingerprint.
    pub fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.albedo
            .iter()
            .chain(&self.normal)
            .flat_map(|p| p.iter().copied())
    }
}

/// The maps a part samples, by its material.
fn maps_of(maps: &[(Material, Maps)], material: Material) -> Option<&Maps> {
    maps.iter().find(|(m, _)| *m == material).map(|(_, m)| m)
}

/// A texel of `maps.albedo` at `uv`, wrapped (bark and rock tile; the
/// foliage's cells keep their coordinates inside).
fn texel(maps: &Maps, uv: [f32; 2]) -> [u8; 4] {
    let size = maps.size as i64;
    let wrap = |t: f32| -> i64 {
        let i = (t * maps.size as f32).floor() as i64;
        i.rem_euclid(size)
    };
    let (x, y) = (wrap(uv[0]), wrap(uv[1]));
    maps.albedo[(y * size + x) as usize]
}

/// The horizontal reach and height of a prop's source level, metres.
fn extent(prop: &Prop) -> (f32, f32) {
    let mut reach = 0.0f32;
    let mut top = 0.0f32;
    for part in &prop.levels[SOURCE_LEVEL.min(LEVELS - 1)] {
        for p in &part.mesh.positions {
            reach = reach.max(p[0].hypot(p[2]));
            top = top.max(p[1]);
        }
    }
    (reach.max(0.01), top.max(0.01))
}

/// One cell, drawn: `CELL²` albedo and normal texels and the card.
struct Drawn {
    albedo: Vec<[u8; 4]>,
    normal: Vec<[u8; 4]>,
    half_width: f32,
    height: f32,
    /// The drawn rectangle in the cell, texels: `[x0, y0, x1, y1]`.
    rect: [u32; 4],
}

/// Draw one prop's card.
fn draw(prop: &Prop, maps: &[(Material, Maps)]) -> Drawn {
    let (reach, top) = extent(prop);
    // The square the cell shows: the larger of the width and the height,
    // the prop centred across and standing on the cell's foot.
    let span = (2.0 * reach).max(top);
    let side = CELL * SUPERSAMPLE;
    let scale = side as f32 / span;
    let to_pixel =
        |p: V3| -> [f32; 3] { [(p[0] + span * 0.5) * scale, (span - p[1]) * scale, p[2]] };
    let n = (side * side) as usize;
    let mut depth = vec![f32::NEG_INFINITY; n];
    let mut colour = vec![[0u8; 4]; n];
    let mut normal = vec![[0.0f32; 3]; n];
    for part in &prop.levels[SOURCE_LEVEL.min(LEVELS - 1)] {
        let Some(source) = maps_of(maps, part.material) else {
            continue;
        };
        let cutout = part.material.cutout();
        let mesh = &part.mesh;
        for tri in mesh.indices.chunks_exact(3) {
            let [i0, i1, i2] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let p = [
                to_pixel(mesh.positions[i0]),
                to_pixel(mesh.positions[i1]),
                to_pixel(mesh.positions[i2]),
            ];
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area.abs() < 1e-9 {
                continue;
            }
            // The face's own normal, for a vertex normal facing away.
            let face = normalize(cross(
                sub(mesh.positions[i1], mesh.positions[i0]),
                sub(mesh.positions[i2], mesh.positions[i0]),
            ));
            let lo_x = p
                .iter()
                .map(|v| v[0])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let hi_x = p
                .iter()
                .map(|v| v[0])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(side as f32) as u32;
            let lo_y = p
                .iter()
                .map(|v| v[1])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let hi_y = p
                .iter()
                .map(|v| v[1])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(side as f32) as u32;
            for y in lo_y..hi_y {
                for x in lo_x..hi_x {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 =
                        ((p[1][0] - px) * (p[2][1] - py) - (p[2][0] - px) * (p[1][1] - py)) / area;
                    let w1 =
                        ((p[2][0] - px) * (p[0][1] - py) - (p[0][0] - px) * (p[2][1] - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                    let at = (y * side + x) as usize;
                    if z <= depth[at] {
                        continue;
                    }
                    let uv = [
                        w0 * mesh.uvs[i0][0] + w1 * mesh.uvs[i1][0] + w2 * mesh.uvs[i2][0],
                        w0 * mesh.uvs[i0][1] + w1 * mesh.uvs[i1][1] + w2 * mesh.uvs[i2][1],
                    ];
                    let t = texel(source, uv);
                    if cutout && t[3] < 128 {
                        continue;
                    }
                    let mut nv = normalize([
                        w0 * mesh.normals[i0][0]
                            + w1 * mesh.normals[i1][0]
                            + w2 * mesh.normals[i2][0],
                        w0 * mesh.normals[i0][1]
                            + w1 * mesh.normals[i1][1]
                            + w2 * mesh.normals[i2][1],
                        w0 * mesh.normals[i0][2]
                            + w1 * mesh.normals[i1][2]
                            + w2 * mesh.normals[i2][2],
                    ]);
                    if dot(nv, nv) < 0.5 {
                        nv = face;
                    }
                    // A card is seen from both sides: its normal toward
                    // the eye.
                    if nv[2] < 0.0 && cutout {
                        nv = [-nv[0], -nv[1], -nv[2]];
                    }
                    depth[at] = z;
                    colour[at] = [t[0], t[1], t[2], 255];
                    normal[at] = nv;
                }
            }
        }
    }
    // Averaged down: colour over the covered samples, coverage over all.
    let cell = CELL as usize;
    let s = SUPERSAMPLE as usize;
    let mut albedo = vec![[0u8; 4]; cell * cell];
    let mut normals = vec![[128u8, 128, 255, 255]; cell * cell];
    for y in 0..cell {
        for x in 0..cell {
            let (mut rgb, mut nsum, mut covered) = ([0u32; 3], [0.0f32; 3], 0u32);
            for sy in 0..s {
                for sx in 0..s {
                    let at = (y * s + sy) * (side as usize) + x * s + sx;
                    if colour[at][3] > 0 {
                        for k in 0..3 {
                            rgb[k] += u32::from(colour[at][k]);
                            nsum[k] += normal[at][k];
                        }
                        covered += 1;
                    }
                }
            }
            if covered > 0 {
                let alpha = (covered * 255 + (s * s) as u32 / 2) / (s * s) as u32;
                albedo[y * cell + x] = [
                    ((rgb[0] + covered / 2) / covered) as u8,
                    ((rgb[1] + covered / 2) / covered) as u8,
                    ((rgb[2] + covered / 2) / covered) as u8,
                    alpha as u8,
                ];
                let nv = normalize(nsum);
                normals[y * cell + x] = [
                    encode(nv[0]),
                    // `+y` up the image, as the tangent-space maps are.
                    encode(nv[1]),
                    encode(nv[2]),
                    255,
                ];
            }
        }
    }
    bleed(&mut albedo, cell);
    // The drawn rectangle: the prop's reach across, its height up.
    let width = 2.0 * reach * scale / SUPERSAMPLE as f32;
    let height = top * scale / SUPERSAMPLE as f32;
    let x0 = ((CELL as f32 - width) * 0.5).floor().max(0.0) as u32;
    let x1 = (CELL - x0).max(x0 + 1);
    let y0 = (CELL as f32 - height).floor().max(0.0) as u32;
    // The rectangle in metres the texels cover, rounded out to whole
    // texels.
    let texel_m = span / CELL as f32;
    Drawn {
        albedo,
        normal: normals,
        half_width: (x1 - x0) as f32 * texel_m * 0.5,
        height: (CELL - y0) as f32 * texel_m,
        rect: [x0, y0, x1, CELL],
    }
}

fn encode(v: f32) -> u8 {
    ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0 + 0.5) as u8
}

/// Give each uncovered texel the colour of a covered neighbour, ring by
/// ring, so filtering at the coverage's edge never reads the background's
/// black. Alpha is left alone.
fn bleed(texels: &mut [[u8; 4]], side: usize) {
    let mut known: Vec<bool> = texels.iter().map(|t| t[3] > 0).collect();
    for _ in 0..8 {
        let mut next = known.clone();
        let mut changed = false;
        for y in 0..side {
            for x in 0..side {
                let at = y * side + x;
                if known[at] {
                    continue;
                }
                let (mut sum, mut count) = ([0u32; 3], 0u32);
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= side as i64 || ny >= side as i64 {
                        continue;
                    }
                    let n = ny as usize * side + nx as usize;
                    if known[n] {
                        for k in 0..3 {
                            sum[k] += u32::from(texels[n][k]);
                        }
                        count += 1;
                    }
                }
                if let Some(r) = sum[0].checked_div(count) {
                    let a = texels[at][3];
                    texels[at] = [r as u8, (sum[1] / count) as u8, (sum[2] / count) as u8, a];
                    next[at] = true;
                    changed = true;
                }
            }
        }
        known = next;
        if !changed {
            break;
        }
    }
}

/// **Every tree's card in one atlas**, in the props' order.
#[must_use]
pub fn atlas(props: &[Prop], maps: &[(Material, Maps)]) -> Atlas {
    let trees: Vec<&Prop> = props.iter().filter(|p| has_impostor(p.kind)).collect();
    let rows = (trees.len() as u32).div_ceil(COLUMNS).max(1);
    let (width, height) = (COLUMNS * CELL, rows * CELL);
    let mut albedo = vec![[0u8; 4]; (width * height) as usize];
    let mut normal = vec![[128u8, 128, 255, 255]; (width * height) as usize];
    let mut cards = Vec::with_capacity(trees.len());
    for (k, prop) in trees.iter().enumerate() {
        let drawn = draw(prop, maps);
        let (cx, cy) = ((k as u32 % COLUMNS) * CELL, (k as u32 / COLUMNS) * CELL);
        for y in 0..CELL {
            for x in 0..CELL {
                let from = (y * CELL + x) as usize;
                let to = ((cy + y) * width + cx + x) as usize;
                albedo[to] = drawn.albedo[from];
                normal[to] = drawn.normal[from];
            }
        }
        let [x0, y0, x1, y1] = drawn.rect;
        cards.push(Card {
            prop: prop.name.clone(),
            uv: [
                (cx + x0) as f32 / width as f32,
                (cy + y0) as f32 / height as f32,
                (cx + x1) as f32 / width as f32,
                (cy + y1) as f32 / height as f32,
            ],
            half_width: drawn.half_width,
            height: drawn.height,
        });
    }
    Atlas {
        width,
        height,
        albedo,
        normal,
        cards,
    }
}
