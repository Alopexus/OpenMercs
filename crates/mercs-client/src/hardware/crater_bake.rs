//! **The craters' field baked into a window about the eye** (ADR 0125's
//! "Cost", `crater_bake.wgsl`): the relief ground's fragments read the
//! bowl's height, its bent slope, the cavity, the scorch and the dirt from
//! three textures instead of walking the craters in their cell four times
//! (the parallax's three steps and the look), which cost the GTX 960 9.3 ms
//! with 144 Arrow IV craters in view. Craters never change once pressed, so
//! a texel is drawn when a crater reaching it comes or goes, or when the
//! window moves onto it.
//!
//! **The window** is [`WINDOW`] world units square (80 m, five of the
//! craters' grid's coarse cells), [`SIDE`] texels a side (3.9 cm each), its
//! base the eye's coarse cell less [`BACK`], so the eye is 32 to 48 m from
//! every edge; past it the ground walks the craters as before. It is held
//! as a torus: the texel for a place is at the place modulo the window, so
//! a window moved by a cell redraws only the strip it gained.
//! `MERCS_CRATERS_BAKE=off` walks the craters everywhere (the control).

use super::craters::{CELL, GRID, MOST, REACH, RECORD_WORDS, WIDEST};
use crate::hardware::pipeline_cache::CachedPipelines as _;

/// **`MERCS_CRATERS_BAKE=off`**: no bake, the craters walked by every
/// fragment (the control).
pub const LEVER: &str = "MERCS_CRATERS_BAKE";
/// The window's side, world units (80 m).
pub const WINDOW: f64 = 5.0 * CELL;
/// Its texels a side.
pub const SIDE: u32 = 2048;
/// A texel's side, world units.
pub const TEXEL: f64 = WINDOW / SIDE as f64;
/// The window's base, in coarse cells back from the eye's.
pub const BACK: f64 = 2.0;
/// The window's base less the craters' words' origin
/// ([`super::craters::origin_about`], half the grid back from the same
/// cell).
pub const FROM_ORIGIN: f64 = ((GRID / 2) as f64 - BACK) * CELL;
/// The most places redrawn one by one; past it, the whole window.
pub const MOST_PLACES: usize = 32;

/// **What the bake drew this process** (ADR 0200's cost run, an
/// instrument): the passes that drew, the places, the texels, the passes
/// that drew the whole window; and the most records, prints among them and
/// prints outside the window a pass held; the CPU's microseconds packing
/// the words ([`super::craters::pack`]) and the packs, and in the bake's
/// keys and what it redraws.
static CENSUS: [std::sync::atomic::AtomicU64; 10] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 10];

/// **The bake's census** ([`CENSUS`]): `[passes that drew, places, texels,
/// whole windows, most records, most prints, most prints outside, pack µs,
/// packs, bake's CPU µs]`.
#[must_use]
pub fn census() -> [u64; 10] {
    CENSUS
        .each_ref()
        .map(|c| c.load(std::sync::atomic::Ordering::Relaxed))
}

/// `by` more into the census's `at`.
pub fn count(at: usize, by: u64) {
    CENSUS[at].fetch_add(by, std::sync::atomic::Ordering::Relaxed);
}

/// The CPU's time since `since` into the census's `at`, in microseconds.
pub fn count_cpu(at: usize, since: std::time::Instant) {
    #[allow(clippy::cast_possible_truncation)]
    count(at, since.elapsed().as_micros() as u64);
}

fn most(at: usize, of: u64) {
    CENSUS[at].fetch_max(of, std::sync::atomic::Ordering::Relaxed);
}

/// **`MERCS_CRATERS_BAKE=every`**: the whole window drawn every pass, an
/// instrument timing a full bake (the window's strip a moved cell redraws
/// is a fifth of it).
#[must_use]
pub fn every() -> bool {
    std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("every"))
}

/// Whether the bake is chosen: not under `MERCS_CRATERS_BAKE=off`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **The window's turn**: its base modulo the window, the texel the base's
/// place is at (world units).
#[must_use]
pub fn turn(base: [f64; 2]) -> [f32; 2] {
    base.map(|b| b.rem_euclid(WINDOW) as f32)
}

/// A crater as the bake keys it: its place (world) and the rest of its
/// record's words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    at: [f64; 2],
    rest: [u32; RECORD_WORDS - 2],
}

impl Key {
    /// Its words as bits, to find it in a set.
    fn bits(&self) -> ([u64; 2], [u32; RECORD_WORDS - 2]) {
        (self.at.map(f64::to_bits), self.rest)
    }
}

/// **The craters in `words`** (`super::craters::pack`) about `origin`:
/// the records until the first empty one (a radius is never 0).
#[must_use]
pub fn keys(words: &[u32], origin: [f64; 2]) -> Vec<Key> {
    if words.len() < MOST * RECORD_WORDS {
        return Vec::new();
    }
    (0..MOST)
        .map(|k| &words[k * RECORD_WORDS..(k + 1) * RECORD_WORDS])
        .take_while(|record| record[2] != 0)
        .map(|record| Key {
            at: [
                origin[0] + f64::from(f32::from_bits(record[0])),
                origin[1] + f64::from(f32::from_bits(record[1])),
            ],
            rest: record[2..].try_into().unwrap_or([0; RECORD_WORDS - 2]),
        })
        .collect()
}

/// What the bake last drew: the window's base and the craters.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Held {
    pub base: Option<[f64; 2]>,
    pub keys: Vec<Key>,
}

/// **What to redraw**: nothing, the whole window, or these places (world
/// `[x0, z0, x1, z1]`, within the window).
#[derive(Debug, Clone, PartialEq)]
pub enum Redraw {
    Nothing,
    All,
    Places(Vec<[f64; 4]>),
}

/// **What the window about `base` with `keys` needs redrawn**, `held`
/// what it holds: all of it the first time or when it moved a window or
/// more; else the strips it gained and each crater's reach that came or
/// went.
#[must_use]
pub fn redraw(held: &Held, base: [f64; 2], keys: &[Key]) -> Redraw {
    let Some(was) = held.base else {
        return Redraw::All;
    };
    // Nothing changed (most passes): one comparison, not a search a key.
    if was == base && held.keys == keys {
        return Redraw::Nothing;
    }
    let mut places = Vec::new();
    let window = [base[0], base[1], base[0] + WINDOW, base[1] + WINDOW];
    if was != base {
        if (0..2).any(|i| (base[i] - was[i]).abs() >= WINDOW) {
            return Redraw::All;
        }
        // The strip along each axis it moved.
        if base[0] > was[0] {
            places.push([was[0] + WINDOW, window[1], window[2], window[3]]);
        } else if base[0] < was[0] {
            places.push([window[0], window[1], was[0], window[3]]);
        }
        if base[1] > was[1] {
            places.push([window[0], was[1] + WINDOW, window[2], window[3]]);
        } else if base[1] < was[1] {
            places.push([window[0], window[1], window[2], was[1]]);
        }
    }
    let reach = |key: &Key| {
        // As `pack` holds it, and a texel more for the filtering.
        let r = f64::from(f32::from_bits(key.rest[0]).clamp(1.0, WIDEST) * REACH) + 2.0 * TEXEL;
        [key.at[0] - r, key.at[1] - r, key.at[0] + r, key.at[1] + r]
    };
    // Found in sets (ADR 0200's cost: a search a key in the lists was
    // the square of the records, 768 of them with the prints).
    let now: std::collections::HashSet<_> = keys.iter().map(Key::bits).collect();
    let then: std::collections::HashSet<_> = held.keys.iter().map(Key::bits).collect();
    let gone = held.keys.iter().filter(|k| !now.contains(&k.bits()));
    let come = keys.iter().filter(|k| !then.contains(&k.bits()));
    for key in gone.chain(come) {
        let [x0, z0, x1, z1] = reach(key);
        let cut = [
            x0.max(window[0]),
            z0.max(window[1]),
            x1.min(window[2]),
            z1.min(window[3]),
        ];
        // A place inside another is not drawn twice (ADR 0200's *Scrapes*:
        // a scrape's piece lengthened each frame goes from a reach to a
        // larger one holding it).
        let inside = |a: &[f64; 4], b: &[f64; 4]| {
            a[0] >= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] <= b[3]
        };
        if cut[0] < cut[2] && cut[1] < cut[3] && !places.iter().any(|p| inside(&cut, p)) {
            places.retain(|p| !inside(p, &cut));
            places.push(cut);
        }
        if places.len() > MOST_PLACES {
            return Redraw::All;
        }
    }
    if places.is_empty() {
        Redraw::Nothing
    } else {
        Redraw::Places(places)
    }
}

/// **The texels a place covers** (world `[x0, z0, x1, z1]` within the
/// window), as scissor rectangles `[x, y, width, height]`: up to four, the
/// place wrapped about the torus.
#[must_use]
pub fn texels(place: [f64; 4]) -> Vec<[u32; 4]> {
    let side = f64::from(SIDE);
    let span = |a: f64, b: f64| -> Vec<(u32, u32)> {
        let from = (a.rem_euclid(WINDOW) / TEXEL).floor();
        let count = ((b - a) / TEXEL).ceil().min(side) + 1.0;
        let count = count.min(side);
        let end = from + count;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        if end <= side {
            vec![(from as u32, count as u32)]
        } else {
            vec![
                (from as u32, (side - from) as u32),
                (0, (end - side) as u32),
            ]
        }
    };
    let xs = span(place[0], place[2]);
    let zs = span(place[1], place[3]);
    xs.iter()
        .flat_map(|&(x, w)| zs.iter().map(move |&(z, h)| [x, z, w, h]))
        .filter(|r| r[2] > 0 && r[3] > 0)
        .collect()
}

/// **The bake's shader** (`crater_bake.wgsl`), the craters' block in it.
#[must_use]
pub fn shader_source() -> String {
    include_str!("crater_bake.wgsl")
        .replace("{{CRATERS}}", &super::craters::shader_block())
        .replace("{{CRATER_BAKE_WINDOW}}", &format!("{:?}", WINDOW as f32))
        .replace("{{CRATER_BAKE_TEXEL}}", &format!("{:?}", TEXEL as f32))
}

/// The bake's targets: `a` (height, bent slope, cavity), `b` (scorch,
/// dirt) and `c` (the dirt's crater's seed and place).
pub const FORMATS: [wgpu::TextureFormat; 3] = [
    wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rg8Unorm,
    wgpu::TextureFormat::Rg32Uint,
];

/// **What the device holds for the bake**: its three textures (one texel
/// until the first bake), the pipeline, its uniform and its group over the
/// craters' words, and what it last drew.
pub(super) struct Bake {
    pub textures: [wgpu::Texture; 3],
    pub views: [wgpu::TextureView; 3],
    pub sampler: wgpu::Sampler,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    pub held: Held,
    /// [`every`]: the whole window every pass.
    every: bool,
    /// The words it last read its keys from (shared, the same when the
    /// pass's craters and prints did not change) and the window's base.
    last: Option<(std::sync::Arc<Vec<u32>>, [f64; 2])>,
}

fn targets(device: &wgpu::Device, side: u32) -> ([wgpu::Texture; 3], [wgpu::TextureView; 3]) {
    let textures = FORMATS.map(|format| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crater bake"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    });
    let views = [0, 1, 2].map(|k| textures[k].create_view(&wgpu::TextureViewDescriptor::default()));
    (textures, views)
}

impl Bake {
    /// The pipeline, and one-texel targets until the first bake.
    pub fn new(device: &wgpu::Device, words: &wgpu::Buffer) -> Self {
        let (textures, views) = targets(device, 1);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("crater bake"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crater bake"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(16),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(4),
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crater bake"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crater bake"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: words.as_entire_binding(),
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("crater_bake.wgsl"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("crater bake"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("crater bake"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_bake"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_bake"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &FORMATS.map(|format| Some(format.into())),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        Self {
            textures,
            views,
            sampler,
            pipeline,
            uniform,
            group,
            held: Held::default(),
            every: every(),
            last: None,
        }
    }

    /// Whether the targets are still the first one-texel placeholders.
    pub fn placeholder(&self) -> bool {
        self.textures[0].width() == 1
    }

    /// **The full targets**, made at the first bake (the caller rebinds
    /// the ground's group, which samples them).
    pub fn grow(&mut self, device: &wgpu::Device) {
        (self.textures, self.views) = targets(device, SIDE);
        self.held = Held::default();
        self.last = None;
    }

    /// **Whether it holds `words` about `base` already** (ADR 0200's
    /// "Cost"): the very words it last read (shared, not compared) and the
    /// same window, so nothing changed; never under [`every`].
    #[must_use]
    pub fn holds(&self, words: &std::sync::Arc<Vec<u32>>, base: [f64; 2]) -> bool {
        !self.every
            && self
                .last
                .as_ref()
                .is_some_and(|(w, b)| std::sync::Arc::ptr_eq(w, words) && *b == base)
    }

    /// The words it read and the window's base, after an
    /// [`Self::encode`].
    pub fn keep(&mut self, words: &std::sync::Arc<Vec<u32>>, base: [f64; 2]) {
        self.last = Some((std::sync::Arc::clone(words), base));
    }

    /// **Draw what changed** into the targets: the window about `base`
    /// (world) with the craters `keys` in `words` about `origin`, which
    /// the queue has already been handed.
    pub fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        base: [f64; 2],
        origin: [f64; 2],
        keys: Vec<Key>,
    ) {
        let held = if self.every {
            &Held::default()
        } else {
            &self.held
        };
        let prints: Vec<&Key> = keys
            .iter()
            .filter(|k| k.rest[1] & super::craters::PRINT_FLAG != 0)
            .collect();
        let outside = prints
            .iter()
            .filter(|k| (0..2).any(|i| k.at[i] < base[i] || k.at[i] >= base[i] + WINDOW))
            .count();
        most(4, keys.len() as u64);
        most(5, prints.len() as u64);
        most(6, outside as u64);
        let places = match redraw(held, base, &keys) {
            Redraw::Nothing => return,
            Redraw::All => {
                count(3, 1);
                vec![[base[0], base[1], base[0] + WINDOW, base[1] + WINDOW]]
            }
            Redraw::Places(places) => places,
        };
        count(0, 1);
        count(1, places.len() as u64);
        let turn = turn(base);
        let window = [
            (base[0] - origin[0]) as f32,
            (base[1] - origin[1]) as f32,
            turn[0],
            turn[1],
        ];
        let bytes: Vec<u8> = window.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &bytes);
        let attachments = self.views.each_ref().map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("crater bake"),
            color_attachments: &attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = crate::hardware::pass_census::Pass::new(pass, "crater_bake encode pass");
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        for place in places {
            for [x, y, w, h] in texels(place) {
                count(2, u64::from(w) * u64::from(h));
                pass.set_scissor_rect(x, y, w, h);
                pass.draw(0..3, 0..1);
            }
        }
        drop(pass);
        self.held = Held {
            base: Some(base),
            keys,
        };
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn key(x: f64, z: f64, seed: u32) -> Key {
        Key {
            at: [x, z],
            rest: [340.0f32.to_bits(), 50.0f32.to_bits(), seed, 0, 0, 0, 0, 0],
        }
    }

    /// **The window wraps**: a place's texels at the place modulo the
    /// window, split where it crosses the torus's seam; the whole window
    /// all its texels.
    #[test]
    fn a_place_wraps_about_the_window() {
        let whole = texels([0.0, 0.0, WINDOW, WINDOW]);
        assert_eq!(whole, vec![[0, 0, SIDE, SIDE]]);
        // A strip across the seam on x: two rectangles.
        let strip = texels([WINDOW - 100.0, 0.0, WINDOW + 100.0, 400.0]);
        assert_eq!(strip.len(), 2, "{strip:?}");
        let covered: u32 = strip.iter().map(|r| r[2]).sum();
        assert!(covered >= (200.0 / TEXEL) as u32, "{strip:?}");
        assert!(
            strip
                .iter()
                .all(|r| r[0] + r[2] <= SIDE && r[1] + r[3] <= SIDE)
        );
        // The same place a window on: the same texels.
        assert_eq!(
            texels([-300.0, 2_000.0, 500.0, 2_600.0]),
            texels([
                WINDOW - 300.0,
                2_000.0 + WINDOW,
                WINDOW + 500.0,
                2_600.0 + WINDOW
            ])
        );
    }

    /// **What is redrawn**: all at first and on a jump; the strip gained
    /// when the window moves a cell; a crater's reach when it comes or
    /// goes; nothing when nothing changed.
    #[test]
    fn only_what_changed_is_redrawn() {
        let base = [16_000.0, -8_000.0];
        let keys = vec![key(19_000.0, -5_000.0, 1), key(20_000.0, -4_000.0, 2)];
        assert_eq!(redraw(&Held::default(), base, &keys), Redraw::All);
        let held = Held {
            base: Some(base),
            keys: keys.clone(),
        };
        assert_eq!(redraw(&held, base, &keys), Redraw::Nothing);
        // Moved a cell along x: the strip it gained.
        let moved = [base[0] + CELL, base[1]];
        assert_eq!(
            redraw(&held, moved, &keys),
            Redraw::Places(vec![[
                base[0] + WINDOW,
                base[1],
                moved[0] + WINDOW,
                base[1] + WINDOW
            ]])
        );
        assert_eq!(
            redraw(&held, [base[0] + WINDOW, base[1]], &keys),
            Redraw::All
        );
        // One crater more: its reach alone.
        let mut more = keys.clone();
        more.push(key(18_000.0, -6_000.0, 3));
        let Redraw::Places(places) = redraw(&held, base, &more) else {
            panic!("places");
        };
        assert_eq!(places.len(), 1);
        let r = 340.0 * f64::from(REACH) + 2.0 * TEXEL;
        assert!((places[0][0] - (18_000.0 - r)).abs() < 0.01, "{places:?}");
        // The oldest gone: its reach.
        assert!(matches!(redraw(&held, base, &keys[1..]), Redraw::Places(p) if p.len() == 1));
        // A record grown about a reach that holds its last (a scrape's
        // piece lengthened, ADR 0200's *Scrapes*): the larger reach alone.
        let mut grown = keys.clone();
        grown[0] = key(19_050.0, -5_000.0, 1);
        grown[0].rest[0] = 400.0f32.to_bits();
        let Redraw::Places(places) = redraw(&held, base, &grown) else {
            panic!("places");
        };
        let r = 400.0 * f64::from(REACH) + 2.0 * TEXEL;
        assert_eq!(places.len(), 1, "{places:?}");
        assert!((places[0][0] - (19_050.0 - r)).abs() < 0.01, "{places:?}");
    }

    /// **The keys read back what `pack` wrote**, in world places.
    #[test]
    fn the_keys_are_the_packed_craters() {
        use mercs_render::device::TerrainCrater;
        let origin = super::super::craters::origin_about([10_000.0, 5_000.0]);
        let crater = TerrainCrater {
            at: [10_500.0, 4_800.0],
            height: -120.0,
            radius: 340.0,
            depth: 50.0,
            seed: 9,
            scorch: 0.5,
            bend: 2.5,
            cavity: 0.3,
            dirt: 1.0,
            print: None,
        };
        let words = super::super::craters::pack(&[crater, crater], origin);
        let keys = keys(&words, origin);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].at, [10_500.0, 4_800.0]);
        assert_eq!(keys[0].rest[2], 9);
        assert!(super::keys(&[], origin).is_empty());
        assert_eq!(FROM_ORIGIN, 30.0 * CELL);
    }

    /// **The bake's shader validates with no device** (naga).
    pub(crate) fn the_bake_validates() {
        let source = shader_source();
        assert!(!source.contains("{{"));
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("parses: {}", e.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("validates: {e:?}"));
    }
}
