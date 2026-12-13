//! **The ground's noise baked** (item 17, the owner's option 1,
//! 2026-10-30): the value noise the materials break their layers up with
//! (`slope_materials.wgsl`'s `blend_noise`: N12's variation and spots, M8's
//! breakup, patches, cell warp and macro variation), evaluated once on the
//! CPU into world-space textures over the blend domain and read by the
//! shaders in place of about ten noises a fragment. On the R2 the live
//! noise cost about 1.15 ms of out1scn1's 6.75 ms of ground.
//!
//! Every noise is `blend_noise(metres / scale, salt)` with `metres` the
//! fragment's ground position from the domain's corner, so the field in the
//! domain's `uv` is the same for every flight: it is made once a process,
//! on worker threads, and uploaded when ready. Until then, outside the
//! domain, under `live`, or for a cell size other than the one baked, the
//! shaders evaluate the noise as before. The baked noise is the live one
//! filtered between texels (4 to 15 texels a lattice cell), held in eight
//! bits: the ground's patterning moves very slightly against the live.

use std::sync::{Arc, OnceLock};

/// **`MERCS_GROUND_NOISE=baked|live`**: the materials' noise read from the
/// bake, or evaluated a fragment at a time as before. **Baked by default**
/// (the owner, 2026-10-30, after the stills side by side and a flight of
/// out1scn1 on the R2: "It looks right to me"); `live` the noise as before,
/// every pixel as it was.
pub const LEVER: &str = "MERCS_GROUND_NOISE";

/// The finest noise's texture (the 13 m breakup), texels a side.
pub const FINE_SIDE: u32 = 4096;
/// The other noises' layers, texels a side, and how many: three for the
/// ground's materials and a fourth for the mountains' look
/// ([`LOOK_LAYER`]).
pub const SIDE: u32 = 2048;
pub const LAYERS: u32 = 4;
/// **The mountains' look's slow noises** (fixes-33, the owner's "Build the
/// bake", 2026-11-26; `mountain_look.rs`'s `MERCS_MOUNTAIN_NOISE`): red the
/// steep band's 29 m wander (salt 41), green the beds' 90 m wander (21),
/// blue the field's drift (0.6 of the 173 m noise, salt 31, and 0.4 of the
/// 610 m, 32), alpha its warmth (380 m, 33). On the GTX 960 the look's
/// strata and field cost 1.3 ms by iva2scn1's ice and 2.0 ms by wou1scn1's
/// range, these noises about twenty hashes of it a fragment.
pub const LOOK_LAYER: u32 = 3;
/// The domain's side in metres (`world_materials::BLEND_DOMAIN`, in
/// centimetres there).
const DOMAIN_METRES: f64 = super::world_materials::BLEND_DOMAIN * 0.01;

/// **`MERCS_GROUND_NOISE_PACKED=on|off`: the layers' channels packed for
/// the variety** (ADR 0146's amendment, round six's ground-var2 lane, for
/// the GTX 960). On by default: the eight channels M8's variety reads (its
/// cells' warp, its patches, its macro variation and the bake's mark) in two
/// layers, and N12's three (its variation and spots, read only by
/// `blend_layers`) with the mark again in the third, so a varied fragment
/// takes two layers' texels where it took four. The same noises on the same
/// texel grid in the same bytes: every pixel as before. `off` lays them out
/// as item 17 did (the control), said once on the console.
pub const PACKED_LEVER: &str = "MERCS_GROUND_NOISE_PACKED";

/// Whether the lever asks for the bake.
#[must_use]
pub fn baked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("live")))
}

/// Whether [`PACKED_LEVER`] leaves the layers packed (anything but `off`,
/// `0`, `false` or `no`).
#[must_use]
pub fn packed() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| packed_of(std::env::var(PACKED_LEVER).ok().as_deref()))
}

fn packed_of(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        )
    })
}

/// **The variety's cell the warp is baked for** (`terrain_variety`'s
/// setting, the process's), 0 with the variants off.
#[must_use]
pub fn cell() -> f32 {
    crate::resident_world::terrain_variety::Settings::from_env().map_or(0.0, |s| s.cell)
}

/// **The shaders' constants** for `{{GROUND_NOISE}}`: whether to read the
/// bake, the cell it was made for, the textures' sides, and whether its
/// layers are packed for the variety ([`PACKED_LEVER`]).
#[must_use]
pub fn shader_constants() -> String {
    format!(
        "const GROUND_NOISE_BAKED: bool = {};\nconst GROUND_NOISE_CELL: f32 = {:?};\nconst GROUND_NOISE_SIDE: f32 = {:?};\nconst GROUND_NOISE_PACKED: bool = {};",
        baked(),
        cell(),
        SIDE as f32,
        packed(),
    )
}

/// A lattice point's value in [0, 1), the shader's `blend_hash` to the bit.
fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ salt.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// The shader's `blend_noise`: value noise on a unit lattice, smoothly
/// interpolated.
pub(crate) fn noise(q: [f32; 2], salt: u32) -> f32 {
    let f = [q[0].floor(), q[1].floor()];
    let t = [q[0] - f[0], q[1] - f[1]];
    let s = t.map(|t| t * t * (3.0 - 2.0 * t));
    let (i, j) = (f[0] as i32, f[1] as i32);
    let mix = |a: f32, b: f32, w: f32| a + (b - a) * w;
    let top = mix(hash(i, j, salt), hash(i + 1, j, salt), s[0]);
    let bottom = mix(hash(i, j + 1, salt), hash(i + 1, j + 1, salt), s[0]);
    mix(top, bottom, s[1])
}

/// One channel of a texel: a noise's scale in metres and its salt, or a
/// constant byte.
#[derive(Clone, Copy)]
enum Channel {
    Noise(f32, u32),
    /// Two noises' weighted sum: `w × noise(a) + (1 − w) × noise(b)`, each
    /// a scale and a salt.
    Pair(f32, u32, f32, u32, f32),
    Byte(u8),
}

/// **The layers' channels**, as the shaders read them. **Packed** (the
/// default, [`PACKED_LEVER`]): layer 0 M8's cells' warp (2.3 cells, two
/// salts) and its patches (90 m and 230 m); layer 1 M8's macro variation
/// (110 m, 420 m and 260 m) and the bake's mark, 255; layer 2 N12's
/// variation (47 m and 173 m), its spots (90 m) and the mark again. So the
/// variety reads layers 0 and 1 and N12 layer 2 alone. **Item 17's**, under
/// `off`: layer 0 N12's variation and M8's patches; layer 1 M8's macro
/// variation; layer 2 the cells' warp, N12's spots and the mark. Either
/// way the mark is layer 2's alpha, and the patches layer 0's blue and
/// alpha. Layer 3 is the mountains' look's in both ([`LOOK_LAYER`]).
fn layer_channels(cell: f32, packed: bool) -> [[Channel; 4]; LAYERS as usize] {
    use Channel::{Byte, Noise};
    let warp = 2.3 * cell;
    let warp_x = if cell > 0.0 { Noise(warp, 21) } else { Byte(0) };
    let warp_y = if cell > 0.0 { Noise(warp, 22) } else { Byte(0) };
    let look = [
        Noise(29.0, 41),
        Noise(90.0, 21),
        Channel::Pair(173.0, 31, 610.0, 32, 0.6),
        Noise(380.0, 33),
    ];
    if packed {
        return [
            [warp_x, warp_y, Noise(90.0, 25), Noise(230.0, 24)],
            [
                Noise(110.0, 29),
                Noise(420.0, 30),
                Noise(260.0, 31),
                Byte(255),
            ],
            [Noise(47.0, 1), Noise(173.0, 2), Noise(90.0, 3), Byte(255)],
            look,
        ];
    }
    [
        [
            Noise(47.0, 1),
            Noise(173.0, 2),
            Noise(90.0, 25),
            Noise(230.0, 24),
        ],
        [
            Noise(110.0, 29),
            Noise(420.0, 30),
            Noise(260.0, 31),
            Byte(0),
        ],
        [warp_x, warp_y, Noise(90.0, 3), Byte(255)],
        look,
    ]
}

/// A channel's byte at `m`, metres from the domain's corner.
fn texel_of(channel: Channel, m: [f32; 2]) -> u8 {
    match channel {
        Channel::Noise(scale, salt) => byte(noise([m[0] / scale, m[1] / scale], salt)),
        Channel::Pair(a, salt_a, b, salt_b, w) => byte(
            w * noise([m[0] / a, m[1] / a], salt_a)
                + (1.0 - w) * noise([m[0] / b, m[1] / b], salt_b),
        ),
        Channel::Byte(b) => b,
    }
}

/// A noise held in eight bits.
fn byte(v: f32) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// **The bake**: the fine texture's bytes (one a texel) and the layers'
/// (four a texel, layer after layer).
pub struct Bake {
    pub fine: Vec<u8>,
    pub layers: Vec<u8>,
    pub cell: f32,
    pub packed: bool,
    pub seconds: f64,
}

/// Rows `0..side` of a texture, `width` bytes a texel, filled by `texel`
/// (the texel's centre in metres from the corner) across the machine's
/// threads.
fn rows(side: u32, width: usize, texel: impl Fn([f32; 2], &mut [u8]) + Sync) -> Vec<u8> {
    let row = side as usize * width;
    let mut out = vec![0u8; row * side as usize];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let band = (side as usize).div_ceil(threads);
    std::thread::scope(|scope| {
        for (b, chunk) in out.chunks_mut(band * row).enumerate() {
            let texel = &texel;
            scope.spawn(move || {
                for (r, line) in chunk.chunks_mut(row).enumerate() {
                    let j = b * band + r;
                    let z = ((j as f64 + 0.5) / f64::from(side) * DOMAIN_METRES) as f32;
                    for (i, at) in line.chunks_mut(width).enumerate() {
                        let x = ((i as f64 + 0.5) / f64::from(side) * DOMAIN_METRES) as f32;
                        texel([x, z], at);
                    }
                }
            });
        }
    });
    out
}

/// **Make the bake** for the variety's `cell`, its layers `packed` or as
/// item 17 laid them out ([`layer_channels`]).
#[must_use]
pub fn make(cell: f32, packed: bool) -> Bake {
    let started = std::time::Instant::now();
    let fine = rows(FINE_SIDE, 1, |m, at| {
        at[0] = byte(noise([m[0] / 13.0, m[1] / 13.0], 23));
    });
    let channels = layer_channels(cell, packed);
    let mut layers = Vec::with_capacity((SIDE * SIDE * 4 * LAYERS) as usize);
    for layer in channels {
        layers.extend(rows(SIDE, 4, |m, at| {
            for (c, channel) in layer.iter().enumerate() {
                at[c] = texel_of(*channel, m);
            }
        }));
    }
    Bake {
        fine,
        layers,
        cell,
        packed,
        seconds: started.elapsed().as_secs_f64(),
    }
}

/// The process's bake, once made (by [`start`]'s thread).
static BAKE: OnceLock<Arc<Bake>> = OnceLock::new();

/// **Start the bake** on a thread of its own, once a process; nothing
/// under `live`.
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if !baked() || STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let bake = make(cell(), packed());
        println!(
            "ground noise: baked ({LEVER}): {FINE_SIDE}x{FINE_SIDE} and {LAYERS} layers of {SIDE}x{SIDE} over {:.1} km, the cell {} m, in {:.2} s; {}",
            DOMAIN_METRES / 1000.0,
            bake.cell,
            bake.seconds,
            if bake.packed {
                "the layers packed for the variety"
            } else {
                "the layers as item 17 laid them out (MERCS_GROUND_NOISE_PACKED=off)"
            }
        );
        let _ = BAKE.set(Arc::new(bake));
    });
}

/// **The textures a device binds** in every material's group (bindings 12
/// and 13): the bake's sizes under `baked`, made empty (so the shaders read
/// the mark as none and evaluate the noise) and filled when the bake is
/// ready; one texel each under `live`.
pub struct Maps {
    fine: wgpu::Texture,
    layers: wgpu::Texture,
    pub fine_view: wgpu::TextureView,
    pub layers_view: wgpu::TextureView,
    uploaded: bool,
}

impl Maps {
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        let on = baked();
        let texture = |label, side: u32, layers: u32, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let fine = texture(
            "ground noise: fine",
            if on { FINE_SIDE } else { 1 },
            1,
            wgpu::TextureFormat::R8Unorm,
        );
        let layers = texture(
            "ground noise: layers",
            if on { SIDE } else { 1 },
            LAYERS,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let fine_view = fine.create_view(&wgpu::TextureViewDescriptor::default());
        let layers_view = layers.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        start();
        Self {
            fine,
            layers,
            fine_view,
            layers_view,
            uploaded: !on,
        }
    }

    /// **Put the bake up** once it is ready, once; the groups already hold
    /// these textures, so the next frame reads it.
    pub fn upload_when_ready(&mut self, queue: &wgpu::Queue) {
        if self.uploaded {
            return;
        }
        let Some(bake) = BAKE.get() else {
            return;
        };
        let write = |texture: &wgpu::Texture, side: u32, layers: u32, width: u32, bytes: &[u8]| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * width),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: layers,
                },
            );
        };
        write(&self.fine, FINE_SIDE, 1, 1, &bake.fine);
        write(&self.layers, SIDE, LAYERS, 4, &bake.layers);
        self.uploaded = true;
        println!(
            "ground noise: up ({} MiB)",
            (bake.fine.len() + bake.layers.len()) >> 20
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The hash is the shader's**: `blend_hash`'s constants and steps, as
    /// written in `slope_materials.wgsl`, and values in [0, 1).
    #[test]
    fn the_hash_is_the_shaders() {
        let shader = include_str!("slope_materials.wgsl");
        for line in [
            "var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);",
            "h = (h ^ (h >> 16u)) * 0x7feb352du;",
            "h = (h ^ (h >> 15u)) * 0x846ca68bu;",
            "h = h ^ (h >> 16u);",
            "return f32(h >> 8u) / 16777216.0;",
            "let s = t * t * (vec2<f32>(3.0) - 2.0 * t);",
        ] {
            assert!(shader.contains(line), "{line}");
        }
        for (x, y, salt) in [(0, 0, 1), (-7, 12, 23), (985, -3, 31)] {
            let v = hash(x, y, salt);
            assert!((0.0..1.0).contains(&v), "{v}");
        }
        // The noise meets its lattice values at the lattice.
        assert_eq!(noise([3.0, -2.0], 23), hash(3, -2, 23));
    }

    /// **The baked texel is the noise at its centre**: a few texels of a
    /// small bake against the noise evaluated there, within the byte's
    /// rounding; and the layers' mark is set.
    #[test]
    fn the_bake_holds_the_noise_at_texel_centres() {
        let channels = layer_channels(32.0, false);
        let side = 64u32;
        let layer = rows(side, 4, |m, at| {
            for (c, channel) in channels[2].iter().enumerate() {
                at[c] = texel_of(*channel, m);
            }
        });
        for (i, j) in [(0usize, 0usize), (17, 40), (63, 63)] {
            let m = [
                ((i as f64 + 0.5) / f64::from(side) * DOMAIN_METRES) as f32,
                ((j as f64 + 0.5) / f64::from(side) * DOMAIN_METRES) as f32,
            ];
            let at = (j * side as usize + i) * 4;
            let scale = 2.3 * 32.0f32;
            let warp = noise([m[0] / scale, m[1] / scale], 21);
            assert!((f32::from(layer[at]) / 255.0 - warp).abs() <= 0.5 / 255.0 + 1e-6);
            assert_eq!(layer[at + 3], 255);
        }
        assert!(shader_constants().contains("const GROUND_NOISE_SIDE: f32 = 2048.0;"));
    }

    /// **The packed layers hold item 17's noises and no other** (ADR 0146's
    /// amendment): every noise of the old layout is in the packed one once,
    /// with its scale and salt, so its texels' bytes are the same (a texel
    /// is a function of its channel alone); the mark is the alpha of the
    /// layers each reader takes (1 the variety's, 2 N12's), and layer 0's
    /// blue and alpha are the patches in both. With the variants off the
    /// warp is a constant in both.
    #[test]
    fn the_packed_layers_hold_the_same_noises() {
        let key = |c: &Channel| match *c {
            Channel::Noise(scale, salt) => Some((scale.to_bits(), salt)),
            Channel::Pair(..) | Channel::Byte(_) => None,
        };
        for cell in [32.0f32, 0.0] {
            let old = layer_channels(cell, false);
            let new = layer_channels(cell, true);
            let noises = |layers: &[[Channel; 4]; LAYERS as usize]| {
                let mut all: Vec<_> = layers.iter().flatten().filter_map(key).collect();
                all.sort_unstable();
                all
            };
            let (a, b) = (noises(&old), noises(&new));
            assert_eq!(a, b, "the cell {cell}");
            let mut once = b.clone();
            once.dedup();
            assert_eq!(once, b, "each noise once");
            for (layer, c) in [(1usize, 3usize), (2, 3)] {
                assert!(
                    matches!(new[layer][c], Channel::Byte(255)),
                    "mark in {layer}"
                );
            }
            assert!(matches!(old[2][3], Channel::Byte(255)));
            for c in [2, 3] {
                assert_eq!(key(&old[0][c]), key(&new[0][c]), "patches {c}");
            }
            // N12's spots stay layer 2's blue.
            assert_eq!(key(&old[2][2]), key(&new[2][2]));
        }
        assert!(packed_of(None) && packed_of(Some("on")) && packed_of(Some("sideways")));
        assert!(!packed_of(Some(" OFF ")) && !packed_of(Some("0")) && !packed_of(Some("false")));
        assert!(shader_constants().contains("const GROUND_NOISE_PACKED: bool = "));
    }
}
