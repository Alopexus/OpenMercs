//! **The GPU world's material slots** (task F4 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): per image, the four maps stream T
//! fills (ADR 0047): an albedo, sRGB with the image's alpha; a tangent-space
//! normal with +Y up the image; occlusion, roughness and metal in red, green
//! and blue, **the alpha the scene light's hold on the texel** (T3e, ADR
//! 0047 decision 12: what glows, read only where [`Material::orm_emission`]
//! says so); and an emission map, which T3e left empty: the light a recipe
//! gives rides in the ORM's spare alpha, at no memory, and takes the
//! albedo's colour.
//!
//! **Keyed by T1's pixel key** (`mercs_texgen::pixel_key`, ADR 0047
//! decision 1): the client hands the world's keys in with the upload
//! ([`super::world::Upload::keys`]), computed over each image's decoded
//! pixels as the census computes them, before the device's alpha nibble is
//! taken; and a material is registered against a key ([`set_registry`]).
//! **The registry is empty by default, so every image draws as today**: the
//! world takes the slot's group only under the `enhanced` shader variant
//! (`image_look`), which a material or a lever selects.
//!
//! **Only the GPU world renderer draws them.** The CPU stage lights each face
//! once, with an 8.8 intensity it hands the device per vertex; its fragments
//! carry neither the face's normal nor the light's direction, so a normal map
//! or a roughness has nothing to act on there. It could take an albedo and
//! an emission (both are read per fragment), and nothing else. The faces the
//! GPU world declines, the panes and the archive Mechs stay with the stage
//! too.
//!
//! **What a material does** (`world.wgsl`'s `with_material`): the stage's
//! light law at each fragment with the material's normal, its occlusion on
//! the ambient, the albedo modulated by it as a texel is; then the sun's
//! highlight from the roughness and metal and the emission, added in linear
//! light, as the remade Mechs take theirs (ADR 0043). The maps are sampled
//! with their own trilinear, anisotropic sampler and levels made here,
//! whatever the images' mips lever says.
//!
//! **`MERCS_MATERIAL_TEST`** binds one material for a look in flight, never
//! committed: `floor` (the floor's image) or the first digits of an image's
//! key. The maps are T3's generator's from the committed recipe for that key
//! when there is one (`MERCS_MATERIAL_TEST_SIZE`, 1024 by default), and a
//! synthetic field of domes otherwise.
//!
//! **Materials that arrive while the world flies** (T4,
//! `crate::resident_world::textures`): a world uploaded after
//! [`expect_arrivals`] takes the slots (and the `enhanced` variant) with
//! none bound yet, and each material [`arrive`]s from the thread that reads
//! or makes it, its maps already on the device ([`Uploader`], from that
//! thread: wgpu's device and queue are shared); the device binds one a
//! frame, at the frame's first pass ([`Hardware::dress_arrivals`]), which
//! costs the frame a bind group, and an image without one draws as today
//! until it does. A material whose maps carry their levels already
//! ([`Map::chain`]) goes up as it is.
use super::image_look::{self, Look};
use super::world::Upload;
use super::{Hardware, TextureFilter};
use mercs_texgen::TextureKey;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// `MERCS_MATERIAL_TEST=floor|<key digits>`. See the module's account.
pub const TEST_ENV: &str = "MERCS_MATERIAL_TEST";
/// The generated test maps' side, 1024 by default.
pub const TEST_SIZE_ENV: &str = "MERCS_MATERIAL_TEST_SIZE";
const TEST_SIZE: u32 = 1024;
/// The material block's bytes: eight `vec4<f32>`, the fourth and fifth the
/// blend's (N12, [`Blend`]), the sixth the relief ground's steep band (T5,
/// [`Material::relief_band`]) and, in its third float, what the ground's
/// slope is multiplied by for its material (T6, [`Material::relief_scale`]),
/// the seventh and eighth the relief ground's variety (M8,
/// [`Material::variety`]); `terrain_ground.wgsl` and `world.wgsl` declare all
/// eight. The first's fourth float is ice's sheen and the sixth's fourth the
/// sky it reflects (P9, [`Material::sheen`], [`Material::sheen_sky`]).
const BLOCK: u64 = 128;

/// One map, straight 8-bit RGBA, `width * 4` bytes a row from the top;
/// with `levels` above one, `rgba` holds its reduced levels after it, as
/// [`image_look::mip_chain`] makes them. A map a recipe made says so
/// (`recipe`, P8), and then may hold its BC7 blocks in place of texels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub levels: u32,
    pub recipe: Option<RecipeMap>,
}

/// **A map a recipe made** (P8, the owner's Q18 of stage 3): what made it,
/// which keys its BC7 blocks ([`super::compression::Made`]), and those
/// blocks where they were found before its texture was made
/// ([`super::compression::find_made`]); the map's `rgba` is then empty, and
/// it goes on the device from the blocks alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeMap {
    pub made: super::compression::Made,
    pub held: Option<Arc<super::compression::Held>>,
}

impl Map {
    /// One texel of `rgba`: a map that says nothing.
    #[must_use]
    pub fn flat(rgba: [u8; 4]) -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: rgba.to_vec(),
            levels: 1,
            recipe: None,
        }
    }

    /// A square map of `size` from T's generator's bytes.
    #[must_use]
    pub fn square(size: u32, rgba: Vec<u8>) -> Self {
        Self {
            width: size,
            height: size,
            rgba,
            levels: 1,
            recipe: None,
        }
    }

    /// **This map, made by a recipe** (P8): its blocks are keyed by `made`.
    #[must_use]
    pub fn made_by(self, made: super::compression::Made) -> Self {
        Self {
            recipe: Some(RecipeMap { made, held: None }),
            ..self
        }
    }

    /// **A recipe's square map of `size` from its blocks alone** (P8): no
    /// texel; it goes on the device from `held`.
    #[must_use]
    pub fn held(size: u32, made: super::compression::Made, held: super::compression::Held) -> Self {
        Self {
            width: size,
            height: size,
            rgba: Vec::new(),
            levels: held.levels(),
            recipe: Some(RecipeMap {
                made,
                held: Some(Arc::new(held)),
            }),
        }
    }

    /// What made it, where a recipe did.
    #[must_use]
    pub fn made(&self) -> Option<super::compression::Made> {
        self.recipe.as_ref().map(|r| r.made)
    }

    /// Its blocks, where it holds them in place of texels.
    #[must_use]
    pub fn blocks(&self) -> Option<&super::compression::Held> {
        self.recipe.as_ref().and_then(|r| r.held.as_deref())
    }

    /// **This map with its reduced levels made**, off the frame's thread:
    /// a `colour` map averaged in linear light (a `keyed` one weighted by
    /// its alpha), the others as stored ([`image_look::mip_chain`]). A map
    /// that has them already, or holds its blocks, is returned as it is.
    #[must_use]
    pub fn chain(self, colour: bool, keyed: bool) -> Self {
        if self.levels > 1 || !self.whole() || self.blocks().is_some() {
            return self;
        }
        let (levels, rgba) =
            image_look::mip_chain(self.width, self.height, &self.rgba, colour, keyed);
        Self {
            rgba,
            levels,
            ..self
        }
    }

    /// The bytes of `levels` levels of a `width` by `height` map.
    fn chain_bytes(width: u32, height: u32, levels: u32) -> usize {
        let (mut w, mut h, mut total) = (width.max(1), height.max(1), 0usize);
        for _ in 0..levels.max(1) {
            total += (w * h * 4) as usize;
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        total
    }

    fn whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.levels >= 1
            && (self.blocks().is_some()
                || self.rgba.len() == Self::chain_bytes(self.width, self.height, self.levels))
    }

    /// What the map holds on the device with its levels.
    fn device_bytes(&self) -> u64 {
        let levels = if self.levels > 1 {
            self.levels
        } else {
            32 - self.width.max(self.height).max(1).leading_zeros()
        };
        Self::chain_bytes(self.width, self.height, levels) as u64
    }
}

/// **An image's material.** A map left out says nothing: the image's own
/// texels for the albedo, flat for the normal, full occlusion, full
/// roughness and no metal, and no emission.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub albedo: Option<Map>,
    pub normal: Option<Map>,
    pub orm: Option<Map>,
    pub emission: Option<Map>,
    /// The sun's highlight's strength, 1 as the remade Mechs' default.
    pub highlight: f32,
    /// The emission map's strength.
    pub emission_strength: f32,
    /// **The light the ORM's alpha holds** (T3e): its gain, or 0, the
    /// default, when the alpha means nothing. A texel whose alpha is `a` is
    /// drawn at least at `(1 - a) * gain` of its albedo whatever the scene's
    /// light (ADR 0047 decision 12).
    pub orm_emission: f32,
    /// Whether the fog covers that light, as the 16-bit device fogs every
    /// face (true, the default), or it shows through, as the 8-bit build's
    /// fog ramps leave their fixed entries.
    pub emission_fogged: bool,
    /// T3f three-state glass/night-selection mask in normal alpha.
    /// Uses the existing glow.z uniform; zero keeps ordinary materials exact.
    pub window_response: f32,
    /// Low 24 recipe-seed bits, exact in the existing glow.w float slot.
    pub window_seed: u32,
    /// Explicit Enhanced terrain substrate; no implicit material fallback.
    pub slope: Option<Box<Material>>,
    /// The steep band on the faces and sheets drawn in this material, as
    /// `1 - n_y`.
    pub slope_band: [f32; 2],
    /// **The steep band on the relief ground** drawn in this material, as
    /// `1 - n_y` (T5, `crate::slope_materials::Surface::Relief`): the floor's
    /// pair's, apart from [`Material::slope_band`] so each has its lever.
    pub relief_band: [f32; 2],
    /// **What the relief ground's slope is multiplied by** for this
    /// material's steep weight (T6,
    /// `crate::resident_world::terrain_texturing`): `reference / strength`
    /// past the reference strength, 1 otherwise; the light keeps the
    /// ground's own slope.
    pub relief_scale: f32,
    /// **The relief ground's variety** (M8,
    /// `crate::resident_world::terrain_variety`): on, the height's, the
    /// shape's and the patches' strengths; the variants' cell in world
    /// metres (0 off), the macro variation's strength, the joins' edge and
    /// the debug view. All zero, the default, draws the paired layer as
    /// before. Its second material and field ride in [`Material::blend`].
    pub variety: [f32; 8],
    /// **Ice's slight sheen** (P9,
    /// `crate::resident_world::textures::ice_sheen`): its strength, 0, the
    /// default, on every material but ice; in the block's `flags.w`.
    pub sheen: f32,
    /// The sky at the horizon the sheen reflects, `0xRRGGBB` display bytes
    /// (exact in a float); in the block's `relief.w`.
    pub sheen_sky: u32,
    /// **Whether the material is a grass** (its recipe's ground family,
    /// `mercs_texgen::variants::Ground::Grass`): a mountain whose own gentle
    /// ground is turf or moss takes the ground itself there, whatever the
    /// floor is (`mountain_look.rs`, the words `ground` and `turf`; the
    /// owner: sur1scn1's turf, and "myb1's mountains should take the ground
    /// too", a moss over gravel). One of soil or rock keeps its own unless
    /// the look says `any`. In the block's `slope.z`, which nothing else
    /// reads.
    pub grass: bool,
    /// **A second shallow material blended into the paired one** (N12,
    /// `crate::resident_world::material_blend`); drawn only where `slope` is
    /// there too.
    pub blend: Option<Arc<Blend>>,
}

/// **A second shallow material and its weights** (N12): its albedo; its
/// surface, the normal's `x` and `y`, the roughness and the occlusion in one
/// map; the flight's world-space mask, `SIDE x SIDE` RGBA bytes with the
/// weight in red; and the material block's two blend vectors.
#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    pub albedo: Map,
    pub surface: Map,
    pub mask: Arc<Vec<u8>>,
    pub terms: [f32; 8],
}

impl Default for Material {
    fn default() -> Self {
        Self {
            albedo: None,
            normal: None,
            orm: None,
            emission: None,
            highlight: 1.0,
            emission_strength: 1.0,
            orm_emission: 0.0,
            emission_fogged: true,
            window_response: 0.0,
            window_seed: 0,
            slope: None,
            slope_band: [0.0; 2],
            relief_band: [0.0; 2],
            relief_scale: 1.0,
            variety: [0.0; 8],
            sheen: 0.0,
            sheen_sky: 0,
            grass: false,
            blend: None,
        }
    }
}

/// Materials by the key of the image they dress.
pub type Registry = HashMap<TextureKey, Arc<Material>>;

static REGISTRY: Mutex<Option<Arc<Registry>>> = Mutex::new(None);

/// Materials that arrived for a world already up, their maps on the
/// device, each with the epoch of the world it is for.
type Arrival = (u64, TextureKey, Uploaded);
static ARRIVALS: Mutex<Vec<Arrival>> = Mutex::new(Vec::new());
/// The epoch the next world uploaded takes arrivals for; zero for none.
static EXPECTED: AtomicU64 = AtomicU64::new(0);
static LAST_EPOCH: AtomicU64 = AtomicU64::new(0);

/// **The next world uploaded takes materials as they arrive** (T4): it
/// binds the slots and the `enhanced` variant even with none registered,
/// and [`arrive`] hands it each one. Returns the epoch the arrivals carry;
/// any earlier epoch's are dropped from here on.
pub fn expect_arrivals() -> u64 {
    let epoch = LAST_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
    EXPECTED.store(epoch, Ordering::SeqCst);
    if let Ok(mut held) = ARRIVALS.lock() {
        held.clear();
    }
    epoch
}

/// **No arrivals for the next world**: today's, and what a mission with
/// the option off sets.
pub fn expect_none() {
    EXPECTED.store(0, Ordering::SeqCst);
    if let Ok(mut held) = ARRIVALS.lock() {
        held.clear();
    }
}

/// Whether arrivals for `epoch` are still wanted: false once another
/// mission has begun, which tells the thread making them to stop.
#[must_use]
pub fn wanted(epoch: u64) -> bool {
    epoch != 0 && EXPECTED.load(Ordering::SeqCst) == epoch
}

/// **Hand the world of `epoch` a material for the image `key`**, its maps
/// up already ([`Uploader::upload`]), bound at a later frame's first pass.
/// False, and nothing queued, when that world is no longer the one expected.
pub fn arrive(epoch: u64, key: TextureKey, material: Uploaded) -> bool {
    if !wanted(epoch) {
        return false;
    }
    ARRIVALS
        .lock()
        .map(|mut held| held.push((epoch, key, material)))
        .is_ok()
}

/// **A material's maps on the device**: their views, the blend's mask, its
/// block, and the bytes they hold.
pub struct Uploaded {
    views: [wgpu::TextureView; 9],
    /// The blend's mask (N12), or four empty words where there is none.
    mask: wgpu::Buffer,
    block: [f32; 32],
    bytes: u64,
}

impl Uploaded {
    /// The albedo's view, with its levels: what the stage binds for the
    /// same image on an actor (T4a, `stage_albedo`), so the two share it.
    #[must_use]
    pub fn albedo(&self) -> wgpu::TextureView {
        self.views[0].clone()
    }

    /// **What the mountains' look binds at a sheet's foot where this is the
    /// floor's material** (`mountain_look.rs`): its albedo, and the albedo
    /// in its blend slot (binding 9 of its group), which under M8's variety
    /// is its family's variant; then what the relief ground is lit by, its
    /// normal, its ORM and the blend slot's surface (binding 10).
    #[must_use]
    pub fn foot(&self) -> super::mountain_look::FootViews {
        [0, 7, 1, 2, 8].map(|k| self.views[k].clone())
    }
}

/// **What puts a material's maps on the device from another thread** (T4):
/// the device, its queue and the look the world is drawn with.
#[derive(Clone)]
pub struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    look: Look,
}

impl Uploader {
    /// `material`'s maps on the device, for an image whose alpha means
    /// something when `keyed`.
    #[must_use]
    pub fn upload(&self, material: &Material, keyed: bool) -> Uploaded {
        upload_maps(
            &self.device,
            &self.queue,
            self.look,
            Some(material),
            None,
            keyed,
        )
    }

    /// **Whether a material may go up from BC7 blocks alone** (P8): the
    /// lever asks for BC7 and the device takes it, so a recipe's map found
    /// by its recipe ([`super::compression::find_made`]) needs no texels.
    #[must_use]
    pub fn takes_blocks(&self) -> bool {
        super::compression::device_takes(&self.device)
    }
}

/// **One map a material puts on the device**: whether it is a colour map
/// (in the look's colour format, its levels averaged in linear light) and
/// keyed (its levels weighted by its alpha).
#[derive(Debug, Clone)]
pub struct DeviceMap {
    pub map: Map,
    pub colour: bool,
    pub keyed: bool,
}

/// `MERCS_MATERIAL_ANISOTROPY=<1..16>` (the android lane's phase D): the
/// world materials' sampler's anisotropy. Unset or unreadable,
/// [`DEFAULT_ANISOTROPY`].
pub const ANISOTROPY_LEVER: &str = "MERCS_MATERIAL_ANISOTROPY";

/// **The world materials' anisotropy by default**: [`image_look::ANISOTROPY`]
/// (16) on the desktop, as before; **4 on Android** (the owner's word,
/// 2026-11-29). On Mali the remade city cost about 4 ms over the originals,
/// spread over the shading as a whole; 4x took about 0.5 ms of it (bet1 in
/// the window: GPU 21.48 -> 20.95 ms), the streets seen edge-on a little
/// softer, and the maps stay 2048.
pub const DEFAULT_ANISOTROPY: u16 = if cfg!(target_os = "android") {
    4
} else {
    image_look::ANISOTROPY
};

/// The world materials' sampler's anisotropy: [`ANISOTROPY_LEVER`]'s, a
/// power of two from 1 to 16, else [`DEFAULT_ANISOTROPY`].
fn material_anisotropy() -> u16 {
    std::env::var(ANISOTROPY_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|n| n.is_power_of_two() && *n <= 16)
        .inspect(|n| println!("world materials: anisotropy {n} ({ANISOTROPY_LEVER})"))
        .unwrap_or(DEFAULT_ANISOTROPY)
}

/// **The maps a material puts on the device, in its slots' order**: the
/// albedo, normal, ORM and emission; the slope's albedo, normal and ORM
/// where it has a slope; the blend's albedo and surface where it has both.
/// A map left out is its flat stand-in. What [`upload_maps`] uploads and
/// what `--probe bc7-bake` bakes (P6), one list so the two cannot drift.
#[derive(Debug, Clone)]
pub struct DeviceMaps {
    pub base: [DeviceMap; 4],
    pub slope: Option<[DeviceMap; 3]>,
    pub blend: Option<[DeviceMap; 2]>,
}

impl DeviceMaps {
    /// Every map, in the slots' order.
    pub fn all(&self) -> impl Iterator<Item = &DeviceMap> {
        self.base
            .iter()
            .chain(self.slope.iter().flatten())
            .chain(self.blend.iter().flatten())
    }
}

/// **[`DeviceMaps`] for `material`**, or the empty slot's for `None`;
/// `image` is the image it dresses, whose own texels stand for an albedo
/// the material leaves out, and `keyed` whether its alpha means something.
#[must_use]
pub fn device_maps(
    material: Option<&Material>,
    image: Option<&mercs_render::texture::Texture>,
    keyed: bool,
) -> DeviceMaps {
    let own = image.map(|image| Map {
        width: u32::from(image.width),
        height: u32::from(image.height),
        rgba: image.texels.as_flattened().to_vec(),
        levels: 1,
        recipe: None,
    });
    let pick = |map: Option<&Map>, fallback: Map| -> Map {
        map.filter(|m| m.whole()).cloned().unwrap_or(fallback)
    };
    let colour = |map: Map, keyed: bool| DeviceMap {
        map,
        colour: true,
        keyed,
    };
    let data = |map: Map| DeviceMap {
        map,
        colour: false,
        keyed: false,
    };
    let base = [
        colour(
            pick(
                material.and_then(|m| m.albedo.as_ref()),
                own.unwrap_or_else(|| Map::flat([255; 4])),
            ),
            keyed,
        ),
        data(pick(
            material.and_then(|m| m.normal.as_ref()),
            Map::flat([128, 128, 255, 255]),
        )),
        data(pick(
            material.and_then(|m| m.orm.as_ref()),
            Map::flat([255, 255, 0, 255]),
        )),
        colour(
            pick(
                material.and_then(|m| m.emission.as_ref()),
                Map::flat([0, 0, 0, 255]),
            ),
            false,
        ),
    ];
    let slope = material.and_then(|m| m.slope.as_deref());
    let slope_maps = slope.map(|slope| {
        [
            colour(pick(slope.albedo.as_ref(), Map::flat([255; 4])), false),
            data(pick(slope.normal.as_ref(), Map::flat([128, 128, 255, 255]))),
            data(pick(slope.orm.as_ref(), Map::flat([255, 255, 0, 255]))),
        ]
    });
    // **The second shallow material** (N12): only beside a paired one.
    let blend = material
        .and_then(|m| m.blend.as_deref())
        .filter(|_| slope.is_some())
        .map(|b| [colour(b.albedo.clone(), false), data(b.surface.clone())]);
    DeviceMaps {
        base,
        slope: slope_maps,
        blend,
    }
}

/// **A material's four maps on the device**, each with its levels, the
/// colour maps in the look's format; a map left out, or `None` for the
/// empty slot, says nothing. `image` is the image it dresses, whose own
/// texels stand for an albedo the material leaves out, and `keyed` whether
/// its alpha means something.
fn upload_maps(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    look: Look,
    material: Option<&Material>,
    image: Option<&mercs_render::texture::Texture>,
    keyed: bool,
) -> Uploaded {
    // The colour maps follow the look's light, as the images do; the
    // others are data.
    let colour_format = look.format();
    let mut bytes = 0;
    let mut make = |made: &DeviceMap| {
        let (map, colour, keyed) = (&made.map, made.colour, made.keyed);
        let format = if colour {
            colour_format
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        // **A recipe's map from its blocks alone** (P8): found by its recipe
        // before its texture was made, which only a device that takes BC7
        // is given (`compression::device_takes`). Should it refuse them
        // after all, the map has no texels, and its flat stand-in goes up.
        if let Some(held) = map.blocks() {
            let texture = match super::compression::upload_held(device, queue, held, format) {
                Some((texture, held)) => {
                    bytes += held;
                    texture
                }
                None => {
                    println!(
                        "textures: the device refused BC7 blocks key {}; a flat stand-in goes up in their place",
                        held.key()
                    );
                    let flat = if colour {
                        [255; 4]
                    } else {
                        [128, 128, 255, 255]
                    };
                    bytes += 4;
                    image_look::upload(device, queue, 1, 1, 1, format, &flat)
                }
            };
            return texture.create_view(&wgpu::TextureViewDescriptor::default());
        }
        // **As BC7 where the lever asks and the device and map allow**
        // (`compression`): from the shipped cache or the player's, its
        // levels made only where neither holds it (P6), keyed by its recipe
        // where a recipe made it (P8); otherwise as it always was.
        let texels = if map.levels > 1 {
            super::compression::Texels::Chain {
                levels: map.levels,
                bytes: &map.rgba,
            }
        } else {
            super::compression::Texels::Level(&map.rgba)
        };
        let compressed = super::compression::upload(
            device,
            queue,
            &super::compression::MapIn {
                width: map.width,
                height: map.height,
                colour,
                keyed,
                texels,
                made: map.made(),
            },
            format,
        );
        let texture = match compressed {
            Some((texture, held)) => {
                bytes += held;
                texture
            }
            None => {
                let generated;
                let (levels, chain): (u32, &[u8]) = if map.levels > 1 {
                    (map.levels, &map.rgba)
                } else {
                    generated =
                        image_look::mip_chain(map.width, map.height, &map.rgba, colour, keyed);
                    (generated.0, &generated.1)
                };
                bytes += if map.levels > 1 {
                    map.device_bytes()
                } else {
                    chain.len() as u64
                };
                image_look::upload(device, queue, map.width, map.height, levels, format, chain)
            }
        };
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    };
    let maps = device_maps(material, image, keyed);
    let base_views = maps.base.each_ref().map(&mut make);
    let slope = material.and_then(|m| m.slope.as_deref());
    let slope_views = match &maps.slope {
        Some(slope_maps) => slope_maps.each_ref().map(&mut make),
        // Disabled bindings alias existing maps; ordinary materials retain
        // their original allocation and budget instead of adding dummy maps.
        None => [
            base_views[0].clone(),
            base_views[1].clone(),
            base_views[2].clone(),
        ],
    };
    let blend = material
        .and_then(|m| m.blend.as_deref())
        .filter(|_| slope.is_some());
    let blend_views = match &maps.blend {
        Some(blend_maps) => blend_maps.each_ref().map(&mut make),
        // As the slope's: the bindings alias maps already up.
        None => [base_views[0].clone(), base_views[1].clone()],
    };
    let mask = {
        use wgpu::util::DeviceExt;
        let contents = blend.map_or(&[0u8; 16][..], |b| b.mask.as_slice());
        bytes += contents.len() as u64;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world material blend mask"),
            contents,
            usage: wgpu::BufferUsages::STORAGE,
        })
    };
    let [a, b, c, d] = base_views;
    let [e, f, g] = slope_views;
    let [h, i] = blend_views;
    let views = [a, b, c, d, e, f, g, h, i];
    let terms = blend.map_or([0.0; 8], |b| b.terms);
    let block: [f32; 32] = match material {
        Some(m) => [
            1.0,
            m.highlight,
            m.emission_strength,
            m.sheen,
            m.orm_emission,
            if m.emission_fogged { 1.0 } else { 0.0 },
            m.window_response,
            (m.window_seed & 0x00ff_ffff) as f32,
            m.slope_band[0],
            m.slope_band[1],
            if m.grass { 1.0 } else { 0.0 },
            if slope.is_some() { 1.0 } else { 0.0 },
            terms[0],
            terms[1],
            terms[2],
            terms[3],
            terms[4],
            terms[5],
            terms[6],
            terms[7],
            m.relief_band[0],
            m.relief_band[1],
            m.relief_scale,
            (m.sheen_sky & 0x00ff_ffff) as f32,
            m.variety[0],
            m.variety[1],
            m.variety[2],
            m.variety[3],
            m.variety[4],
            m.variety[5],
            m.variety[6],
            m.variety[7],
        ],
        None => [0.0; 32],
    };
    Uploaded {
        views,
        mask,
        block,
        bytes,
    }
}

/// The group of a material whose maps are up.
fn group_of(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    noise: &super::ground_noise::Maps,
    uploaded: &Uploaded,
) -> wgpu::BindGroup {
    use wgpu::util::DeviceExt;
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("world material"),
        contents: &uploaded
            .block
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect::<Vec<_>>(),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let mut entries = vec![wgpu::BindGroupEntry {
        binding: 0,
        resource: buffer.as_entire_binding(),
    }];
    // Maps 1-4, the slope's 6-8 and the blend's 9-10 (N12).
    for (k, view) in uploaded.views.iter().enumerate() {
        entries.push(wgpu::BindGroupEntry {
            binding: k as u32 + if k < 4 { 1 } else { 2 },
            resource: wgpu::BindingResource::TextureView(view),
        });
    }
    entries.push(wgpu::BindGroupEntry {
        binding: 5,
        resource: wgpu::BindingResource::Sampler(sampler),
    });
    entries.push(wgpu::BindGroupEntry {
        binding: 11,
        resource: uploaded.mask.as_entire_binding(),
    });
    // The ground's noise baked (item 17), every material's the same.
    entries.push(wgpu::BindGroupEntry {
        binding: 12,
        resource: wgpu::BindingResource::TextureView(&noise.fine_view),
    });
    entries.push(wgpu::BindGroupEntry {
        binding: 13,
        resource: wgpu::BindingResource::TextureView(&noise.layers_view),
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("world material"),
        layout,
        entries: &entries,
    })
}

/// The next arrival for `epoch`, dropping any for an epoch no world
/// expects any more.
fn next_arrival(epoch: u64) -> Option<Arrival> {
    let mut held = ARRIVALS.lock().ok()?;
    let current = EXPECTED.load(Ordering::SeqCst);
    held.retain(|(e, _, _)| *e == epoch || *e == current || cfg!(test));
    let at = held.iter().position(|(e, _, _)| *e == epoch)?;
    Some(held.remove(at))
}

thread_local! {
    /// A test's registry, which a world uploaded on its thread takes
    /// instead of the process's.
    static TEST_REGISTRY: std::cell::RefCell<Option<Arc<Registry>>> =
        const { std::cell::RefCell::new(None) };
    /// A test's arrivals epoch, which a world uploaded on its thread takes
    /// instead of the process's, so no other test's world expects any.
    static TEST_EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The epoch the next world uploaded on this thread takes arrivals for.
fn expected() -> u64 {
    match TEST_EPOCH.with(std::cell::Cell::get) {
        0 => EXPECTED.load(Ordering::SeqCst),
        epoch => epoch,
    }
}

/// World-space slope texture phase, reduced in f64 before upload. Kept in
/// hardware because standalone renderer examples include this module too.
pub fn slope_origin(eye: mercs_render::math::Vec3) -> [f32; 4] {
    let repeat = std::env::var("MERCS_SLOPE_REPEAT")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite() && (1.0..=256.0).contains(v))
        .unwrap_or(16.0)
        * 100.0;
    slope_phase(eye, repeat)
}

fn slope_phase(eye: mercs_render::math::Vec3, repeat: f32) -> [f32; 4] {
    [
        f64::from(eye.x).rem_euclid(f64::from(repeat)) as f32,
        f64::from(eye.y).rem_euclid(f64::from(repeat)) as f32,
        f64::from(eye.z).rem_euclid(f64::from(repeat)) as f32,
        1.0 / repeat,
    ]
}

/// **The material blend's mask** (N12, `crate::resident_world::material_blend`):
/// its texels a side, the shaders' `BLEND_SIDE`.
pub const BLEND_SIDE: usize = 512;
/// The mask's side in world units (12.8 km), the shaders' `BLEND_DOMAIN`.
pub const BLEND_DOMAIN: f64 = 1_280_000.0;

/// The flight's blend, as the frames read it: the mask's corner in world
/// units and the second material's repeat; `None` when no flight draws it.
static BLEND_FRAME: Mutex<Option<([f64; 2], f64)>> = Mutex::new(None);

/// **The flight's blend for the frames**: the mask's `corner` (world `x`,
/// `z`) and the second material's `repeat` in world units, or `None`.
pub fn set_blend_frame(frame: Option<([f64; 2], f64)>) {
    if let Ok(mut held) = BLEND_FRAME.lock() {
        *held = frame;
    }
}

/// **The frame's blend term** (N12): where the eye is on the mask (`xy`,
/// its fraction of [`BLEND_DOMAIN`] from the corner) and on the second
/// material's repeat (`zw`), reduced in `f64` as [`slope_origin`] is, so
/// nothing world-sized is subtracted in `f32`. Zero when no flight draws it.
#[must_use]
pub fn blend_origin(eye: mercs_render::math::Vec3) -> [f32; 4] {
    match BLEND_FRAME.lock().ok().and_then(|held| *held) {
        Some((corner, repeat)) => blend_phase(corner, repeat, eye),
        None => [0.0; 4],
    }
}

/// The flight's blend's `corner` (world `x`, `z`), `None` where no flight
/// draws it: what the road's snow's bake lays its places from
/// (`sheet_surface::bake`).
#[must_use]
pub fn blend_corner() -> Option<[f64; 2]> {
    BLEND_FRAME
        .lock()
        .ok()
        .and_then(|held| *held)
        .map(|(corner, _)| corner)
}

/// [`blend_origin`] for a `corner` and a `repeat`.
#[must_use]
pub fn blend_phase(corner: [f64; 2], repeat: f64, eye: mercs_render::math::Vec3) -> [f32; 4] {
    let (x, z) = (f64::from(eye.x), f64::from(eye.z));
    [
        ((x - corner[0]) / BLEND_DOMAIN) as f32,
        ((z - corner[1]) / BLEND_DOMAIN) as f32,
        (x.rem_euclid(repeat) / repeat) as f32,
        (z.rem_euclid(repeat) / repeat) as f32,
    ]
}

/// Run `f` with worlds uploaded on this thread expecting arrivals, under an
/// epoch of their own; `f` is handed a way to make one arrive.
#[cfg(test)]
pub(super) fn with_arrivals<R>(f: impl FnOnce(&dyn Fn(TextureKey, Uploaded)) -> R) -> R {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_EPOCH.with(|test| test.set(0));
        }
    }
    let epoch = LAST_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
    TEST_EPOCH.with(|test| test.set(epoch));
    let _restore = Restore;
    let push = move |key: TextureKey, material: Uploaded| {
        if let Ok(mut held) = ARRIVALS.lock() {
            held.push((epoch, key, material));
        }
    };
    f(&push)
}

/// **Register the materials the next world uploaded takes** (T4's door), or
/// `None` for none. Empty by default.
pub fn set_registry(registry: Option<Registry>) {
    if let Ok(mut held) = REGISTRY.lock() {
        *held = registry.map(Arc::new);
    }
}

/// **The registry the world being uploaded takes**, and the static's hold
/// on it let go: its maps' bytes are on the device once that world is up,
/// and holding them to the next mission kept the whole budget (1,344 MiB on
/// `sig2scn1`) in the machine's commit for the mission. Every world upload
/// prepares its own ([`crate::resident_world::upload`] calls
/// `textures::prepare` first). A test's registry is held for its closure.
fn registered() -> Option<Arc<Registry>> {
    TEST_REGISTRY
        .with(|test| test.borrow().clone())
        .or_else(|| REGISTRY.lock().ok().and_then(|mut held| held.take()))
}

/// Run `f` with `registry` the one any world uploaded on this thread takes.
#[cfg(test)]
pub(super) fn with_registry<R>(registry: Registry, f: impl FnOnce() -> R) -> R {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_REGISTRY.with(|test| *test.borrow_mut() = None);
        }
    }
    TEST_REGISTRY.with(|test| *test.borrow_mut() = Some(Arc::new(registry)));
    let _restore = Restore;
    f()
}

/// **The slots the world's pipelines bind as their third group**: the
/// layout, the group of an image with no material, and one group an image
/// that has one; and what a material arriving later needs to be bound: the
/// sampler, each image's key, the epoch it arrives under, and what is bound
/// so far.
pub(super) struct Slots {
    pub layout: wgpu::BindGroupLayout,
    none: wgpu::BindGroup,
    by_image: Vec<Option<wgpu::BindGroup>>,
    sampler: wgpu::Sampler,
    keys: Vec<Option<TextureKey>>,
    epoch: u64,
    dressed: usize,
    bytes: u64,
    /// The floor's albedo and its variant's ([`Uploaded::foot`]) where they
    /// came with the world, for the mountains' look (`mountain_look.rs`);
    /// `None` unless its lever is on.
    pub foot: Option<super::mountain_look::FootViews>,
}

impl Slots {
    /// Whether `image` has a material now: its group's flag set, which the
    /// shader reads as `material.flags.x`.
    pub(super) fn has_material(&self, image: u32) -> bool {
        self.by_image
            .get(image as usize)
            .is_some_and(Option::is_some)
    }

    /// The group a piece binding `image` takes (`None`: a flat face).
    pub(super) fn group(&self, image: Option<u32>) -> &wgpu::BindGroup {
        image
            .and_then(|index| self.by_image.get(index as usize))
            .and_then(Option::as_ref)
            .unwrap_or(&self.none)
    }
}

/// **A world gone ends its arrivals**: when the mission's world is dropped
/// (another uploaded, or the device closed at the mission's end) while its
/// textures are still arriving, no world expects them any more, so the
/// thread making them stops and the queued ones, which hold the device and
/// their maps, are let go, rather than waiting for the next mission.
impl Drop for Slots {
    fn drop(&mut self) {
        if self.epoch != 0
            && EXPECTED
                .compare_exchange(self.epoch, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            && let Ok(mut held) = ARRIVALS.lock()
        {
            held.retain(|(e, _, _)| *e != self.epoch);
        }
    }
}

/// The test lever's material for the image `key`: T3's maps for it when a
/// committed recipe has its key and can be made without the original, the
/// synthetic domes otherwise.
fn test_material(key: TextureKey) -> (Material, String) {
    let size = std::env::var(TEST_SIZE_ENV)
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(TEST_SIZE)
        .clamp(
            mercs_texgen::generate::LEAST_SIZE,
            mercs_texgen::generate::MOST_SIZE,
        );
    let recipe = mercs_texgen::recipes::committed()
        .ok()
        .and_then(|recipes| recipes.into_iter().find(|r| r.texture_key() == key));
    if let Some(recipe) = recipe {
        match mercs_texgen::generate(&recipe, size, None) {
            Ok(maps) => {
                return (
                    Material {
                        albedo: Some(Map::square(maps.size, maps.albedo)),
                        normal: Some(Map::square(maps.size, maps.normal)),
                        orm: Some(Map::square(maps.size, maps.orm)),
                        orm_emission: if recipe.emission.is_empty() { 0.0 } else { 1.0 },
                        ..Material::default()
                    },
                    format!(
                        "T3's recipe {} ({}), generated at {size}",
                        recipe.names.first().map_or("?", String::as_str),
                        recipe.family
                    ),
                );
            }
            Err(error) => {
                println!(
                    "renderer: materials: recipe {} not made: {error}",
                    key.hex()
                );
            }
        }
    }
    (domes(256), "synthetic domes, 256".to_owned())
}

/// **A synthetic material**: a field of hemispherical domes eight to a side
/// in the normal map, their tops smooth and their feet rough, and nothing
/// else. What the test lever binds where no recipe has the image's key.
#[must_use]
pub fn domes(size: u32) -> Material {
    let cell = (size / 8).max(2) as f32;
    let mut normal = Vec::with_capacity((size * size * 4) as usize);
    let mut orm = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = ((x as f32 + 0.5) % cell) / cell * 2.0 - 1.0;
            let dy = ((y as f32 + 0.5) % cell) / cell * 2.0 - 1.0;
            let r2 = dx * dx + dy * dy;
            // +Y is up the image, so `v` running down is `-y`.
            let n = if r2 < 0.81 {
                [dx, -dy, (1.0 - r2).sqrt()]
            } else {
                [0.0, 0.0, 1.0]
            };
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let byte = |v: f32| ((v / length * 0.5 + 0.5) * 255.0).round() as u8;
            normal.extend_from_slice(&[byte(n[0]), byte(n[1]), byte(n[2]), 255]);
            let rough = if r2 < 0.81 { 90 } else { 230 };
            orm.extend_from_slice(&[255, rough, 0, 255]);
        }
    }
    Material {
        normal: Some(Map::square(size, normal)),
        orm: Some(Map::square(size, orm)),
        ..Material::default()
    }
}

impl Hardware {
    /// **The world's material slots for `upload`**, or `None` when the world
    /// draws without them: under the nearest fetch always, and under the
    /// linear filter when no image has a material and neither of the look's
    /// levers is on and no smooth sheet normals were supplied. Smooth sheets
    /// need the Enhanced shading path even with original albedos and no mips.
    pub(super) fn world_material_slots(&self, upload: &Upload<'_>) -> Option<Slots> {
        let look = self.gpu.look;
        let mut registry: Registry = registered().map(|r| (*r).clone()).unwrap_or_default();
        if let Some(target) = std::env::var(TEST_ENV)
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            let target = target.trim().to_ascii_lowercase();
            let image = if target == "floor" {
                upload.floor.and_then(|face| upload.faces.get(face)?.image)
            } else {
                upload
                    .keys
                    .iter()
                    .position(|key| key.is_some_and(|key| key.hex().starts_with(&target)))
            };
            match image.and_then(|image| upload.keys.get(image).copied().flatten()) {
                Some(key) => {
                    let (material, made) = test_material(key);
                    println!(
                        "renderer: materials: {TEST_ENV}={target} dresses image {} (key {}) with {made}",
                        image.unwrap_or_default(),
                        key.hex()
                    );
                    registry.insert(key, Arc::new(material));
                }
                None => println!(
                    "renderer: materials: {TEST_ENV}={target} names no image of this mission"
                ),
            }
        }
        let epoch = expected();
        if look.filter == TextureFilter::Nearest {
            if !registry.is_empty() || epoch != 0 {
                println!(
                    "renderer: materials: the nearest fetch draws the images as they are; a material needs the linear filter"
                );
            }
            return None;
        }
        let dressed: Vec<Option<Arc<Material>>> = (0..upload.images.len())
            .map(|i| {
                let key = upload.keys.get(i).copied().flatten()?;
                registry.get(&key).cloned()
            })
            .collect();
        // **Each material's maps let go once they are on the device**: the
        // images hold the only references from here, and each is dropped
        // as its image is bound, so the maps are not held twice over, in
        // memory and on the device, until the last is up.
        drop(registry);
        let count = dressed.iter().flatten().count();
        let materials = dressed
            .iter()
            .flatten()
            .map(Arc::as_ptr)
            .collect::<std::collections::HashSet<_>>()
            .len();
        if count == 0 && !look.enhanced() && epoch == 0 && upload.smooth_normals.is_none() {
            return None;
        }
        let device = &self.gpu.device;
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world material"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(BLOCK),
                    },
                    count: None,
                },
                texture(1),
                texture(2),
                texture(3),
                texture(4),
                texture(6),
                texture(7),
                texture(8),
                // The blend's two maps and its mask (N12).
                texture(9),
                texture(10),
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(4),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The ground's noise baked (item 17).
                texture(12),
                wgpu::BindGroupLayoutEntry {
                    binding: 13,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("world material"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: material_anisotropy(),
            ..wgpu::SamplerDescriptor::default()
        });
        let none = group_of(
            device,
            &layout,
            &sampler,
            &self.gpu.ground_noise,
            &upload_maps(device, &self.gpu.queue, look, None, None, false),
        );
        let keyed: Vec<bool> = upload
            .images
            .iter()
            .map(mercs_render::texture::Texture::carries_alpha)
            .collect();
        // One group a material: images that share a key share its maps,
        // unless one falls back on its own texels for an albedo.
        let mut made: HashMap<*const Material, wgpu::BindGroup> = HashMap::new();
        let mut bytes = 0;
        // The mountains' look (its lever alone): the floor's albedo for the
        // sheets' foot, where the floor's material came with the world.
        let floor_image = super::mountain_look::look()
            .and(upload.sheet_cover)
            .and_then(|cover| cover.floor_image);
        let mut foot = None;
        let mut albedos = std::collections::HashMap::new();
        let by_image = dressed
            .into_iter()
            .zip(upload.images)
            .zip(&keyed)
            .enumerate()
            .map(|(at, ((material, image), &keyed))| {
                let material = material.as_ref()?;
                if !image.is_consistent() {
                    return None;
                }
                let shared = material.albedo.is_some();
                if shared && let Some(group) = made.get(&Arc::as_ptr(material)) {
                    if Some(at) == floor_image {
                        foot = albedos.get(&Arc::as_ptr(material)).cloned();
                    }
                    return Some(group.clone());
                }
                let uploaded = upload_maps(
                    &self.gpu.device,
                    &self.gpu.queue,
                    look,
                    Some(material),
                    Some(image),
                    keyed,
                );
                // **Its staging copy let go before the next is made**: a
                // mission's maps staged at once are its whole budget again
                // in commit, held to the first frame otherwise.
                if let Err(error) = super::gpu_wait::settle(
                    &self.gpu.device,
                    &self.gpu.queue,
                    "putting a world material up",
                ) {
                    println!("renderer: materials: the device did not finish an upload: {error}");
                }
                bytes += uploaded.bytes;
                let group = group_of(
                    &self.gpu.device,
                    &layout,
                    &sampler,
                    &self.gpu.ground_noise,
                    &uploaded,
                );
                if Some(at) == floor_image {
                    foot = Some(uploaded.foot());
                }
                if shared {
                    made.insert(Arc::as_ptr(material), group.clone());
                    albedos.insert(Arc::as_ptr(material), uploaded.foot());
                }
                Some(group)
            })
            .collect();
        if count > 0 {
            println!(
                "renderer: materials: {count} of the world's {} images dressed by {materials} materials, {} MiB of maps (the GPU world renderer alone draws them)",
                upload.images.len(),
                bytes >> 20
            );
        }
        // **Once a flight** (P6): here when the materials came with the
        // world; when they arrive, the thread that makes them says it at
        // its end (`resident_world::textures`).
        if epoch == 0
            && let Some(compressed) = super::compression::report()
        {
            println!("renderer: materials: {compressed}");
        }
        if epoch != 0 {
            println!("renderer: materials: the world takes its materials as they arrive");
        }
        Some(Slots {
            layout,
            none,
            by_image,
            sampler,
            keys: upload.keys.to_vec(),
            epoch,
            dressed: materials,
            bytes,
            foot,
        })
    }

    /// Whether the device draws materials at all: under the linear filter.
    #[must_use]
    pub fn draws_materials(&self) -> bool {
        self.gpu.look.filter != TextureFilter::Nearest
    }

    /// What puts materials' maps on this device from another thread.
    #[must_use]
    pub fn material_uploader(&self) -> Uploader {
        Uploader {
            device: self.gpu.device.clone(),
            queue: self.gpu.queue.clone(),
            look: self.gpu.look,
        }
    }

    /// **Bind one material that arrived** (T4), its maps up already, to
    /// every image of the world it dresses: once a frame, at its first pass.
    /// Prints what it bound.
    pub(super) fn dress_arrivals(&mut self) {
        if self.passes != 0 {
            return;
        }
        // The ground's noise, up once its bake is ready (item 17).
        let gpu = &mut self.gpu;
        gpu.ground_noise.upload_when_ready(&gpu.queue);
        let Some(slots) = self.world.as_ref().and_then(|w| w.materials.as_ref()) else {
            return;
        };
        if slots.epoch == 0 {
            return;
        }
        let Some((_, key, material)) = next_arrival(slots.epoch) else {
            return;
        };
        let started = std::time::Instant::now();
        let images: Vec<usize> = slots
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| **k == Some(key))
            .map(|(i, _)| i)
            .collect();
        if images.is_empty() {
            return;
        }
        let group = group_of(
            &self.gpu.device,
            &slots.layout,
            &slots.sampler,
            &self.gpu.ground_noise,
            &material,
        );
        let Some(slots) = self.world.as_mut().and_then(|w| w.materials.as_mut()) else {
            return;
        };
        for &image in &images {
            if let Some(slot) = slots.by_image.get_mut(image) {
                *slot = Some(group.clone());
            }
        }
        slots.dressed += 1;
        slots.bytes += material.bytes;
        println!(
            "renderer: materials: key {} dressed {} image{} as it arrived ({:.1} ms); {} materials, {} MiB of maps",
            key.short(),
            images.len(),
            if images.len() == 1 { "" } else { "s" },
            started.elapsed().as_secs_f64() * 1000.0,
            slots.dressed,
            slots.bytes >> 20
        );
        // The mountains' look (its lever alone): the floor's albedo for the
        // sheets' foot, where this material is the floor's.
        if let Some(world) = self.world.as_mut() {
            world.take_foot(&self.gpu.device, &images, material.foot());
        }
    }
}

/// **F4's GPU tests**: the mips, the linear light and the material slot,
/// each drawn through the device it reaches. Ignored without a GPU, as the
/// world's are, and each under the world tests' two-minute watchdog.
#[cfg(test)]
mod tests {
    use super::super::world::{Chunk, Upload, WorldFan};
    use super::*;
    use mercs_render::device::{Device, ResidentWorldDraw, ResidentWorldFrame};
    use mercs_render::math::{Mat4, Vec3};
    use mercs_render::raster::{DrawStats, Face, Lighting, Reach};
    use mercs_render::submit::Stage;
    use mercs_render::texture::{SkyAnimation, Texture};

    /// A GPU test that outlives two minutes ends the process, releasing the
    /// GPU for every other process on the machine (`hardware::world`'s
    /// tests, F2b).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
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

    #[test]
    fn slope_phase_is_stationary_across_camera_and_repeat_boundaries() {
        let point = [640_023.75f64, 1207.25, -640_033.5];
        let eyes = [
            Vec3::new(640_000.25, 1200.0, -640_000.5),
            Vec3::new(639_999.75, 1205.0, -639_998.0),
        ];
        let uv = |eye: Vec3, repeat| {
            let phase = slope_phase(eye, repeat);
            let eye = [eye.x, eye.y, eye.z];
            std::array::from_fn::<_, 3, _>(|i| {
                ((point[i] - f64::from(eye[i])) as f32 + phase[i]) * phase[3]
            })
        };
        let a = uv(eyes[0], 1600.0);
        let b = uv(eyes[1], 1600.0);
        for i in 0..3 {
            let d = a[i] - b[i];
            assert!((d - d.round()).abs() < 1e-6, "axis {i}: {a:?} {b:?}");
        }
        assert_ne!(a, uv(eyes[0], 3200.0), "repeat control must differ");
    }

    const SIZE: (u32, u32) = (320, 180);
    const BACKGROUND: [u8; 4] = [255, 0, 0, 255];

    /// A checker of two colours, `side` texels a side in `cell`-texel
    /// squares.
    fn checker(side: u16, cell: u16, a: [u8; 3], b: [u8; 3]) -> Texture {
        let texels = (0..side * side)
            .map(|i| {
                let (x, y) = (i % side / cell, i / side / cell);
                let c = if (x + y) % 2 == 0 { a } else { b };
                [c[0], c[1], c[2], 255]
            })
            .collect();
        Texture {
            width: side,
            height: side,
            mode_word: 0,
            texels,
        }
    }

    /// A quad of four corners with their texels, image 0, turned to face the
    /// eye at the origin.
    fn quad(corners: [[f32; 3]; 4], texels: [[f32; 2]; 4]) -> Face {
        let p = |c: [f32; 3]| Vec3::new(c[0], c[1], c[2]);
        let mut face = Face::triangle([p(corners[0]), p(corners[1]), p(corners[2])], [90, 90, 90]);
        face.positions[3] = p(corners[3]);
        face.texels[..4].copy_from_slice(&texels);
        face.corners = 4;
        face.image = Some(0);
        face.channel = 0x16C;
        if face
            .normal()
            .expect("a face")
            .dot(face.positions[0])
            .is_sign_positive()
        {
            face.positions[..4].reverse();
            face.texels[..4].reverse();
        }
        face
    }

    /// The frame through the stage (`gpu_world` false) or the resident
    /// world, from the origin along `forward`, under `look`, with `registry`
    /// the materials; the device on the linear filter. The face binds the
    /// first of `images`.
    fn draw(
        look: Look,
        registry: Registry,
        face: Face,
        images: &[Texture],
        forward: Vec3,
        gpu_world: bool,
    ) -> Vec<[u8; 4]> {
        draw_lit(
            look,
            registry,
            face,
            images,
            forward,
            gpu_world,
            Lighting::default(),
        )
    }

    fn draw_lit(
        look: Look,
        registry: Registry,
        face: Face,
        images: &[Texture],
        forward: Vec3,
        gpu_world: bool,
        lighting: Lighting<'_>,
    ) -> Vec<[u8; 4]> {
        let keys: Vec<_> = images
            .iter()
            .map(|image| {
                mercs_texgen::pixel_key(image.width, image.height, image.texels.as_flattened()).ok()
            })
            .collect();
        let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 100_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let eye = Vec3::new(0.0, 0.0, 0.0);
        image_look::with_look(look, || {
            with_registry(registry, || {
                let mut device =
                    Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
                device.upload_images(images);
                if !gpu_world {
                    assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                    Stage::new(&mut device, SIZE).faces(
                        &mut DrawStats::default(),
                        projection.multiply(Mat4::look_along(eye, forward, up)),
                        &[face],
                        lighting,
                        images,
                        SkyAnimation::STILL,
                        Reach {
                            far: f32::INFINITY,
                            fog: None,
                            eye: Some(eye),
                        },
                    );
                    device.frame_boundary();
                    return device.read_back().expect("a read-back").colour;
                }
                let chunks = [Chunk {
                    faces: 0..1,
                    origin: [0.0; 3],
                }];
                device
                    .upload_world(&Upload {
                        sheets: &[],
                        sheet_bands: &[],
                        sheet_cover: None,
                        sheet_roads: &[],
                        morph_target: None,
                        smooth_normals: None,
                        faces: &[face],
                        images,
                        keys: &keys,
                        chunks: &chunks,
                        drawn: &[true],
                        floor: None,
                        lighting,
                        fan: WorldFan::Faces,
                        meshes: &[],
                    })
                    .expect("held");
                assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                let identity = std::array::from_fn(|r| {
                    let mut row = [0.0f32; 4];
                    row[r] = 1.0;
                    row
                });
                assert!(device.draw_world(
                    &ResidentWorldFrame {
                        view_projection: projection.multiply(Mat4::look_along(eye, forward, up)),
                        eye,
                        lighting,
                        fog: None,
                        far: f32::INFINITY,
                        backface: true,
                        sky: SkyAnimation::STILL,
                        floor_texels: None,
                    },
                    &[ResidentWorldDraw {
                        morph: 0.0,
                        faces: 0..1,
                        rows: identity,
                    }],
                ));
                device.frame_boundary();
                device.read_back().expect("a read-back").colour
            })
        })
    }

    fn covered(frame: &[[u8; 4]]) -> Vec<usize> {
        (0..frame.len())
            .filter(|&i| frame[i][..3] != BACKGROUND[..3])
            .collect()
    }

    /// A long strip of ground below the eye, running away from it, a fine
    /// black and white checker tiled two hundred times along it.
    fn ground() -> (Face, Texture) {
        let face = quad(
            [
                [-60.0, -10.0, -5.0],
                [60.0, -10.0, -5.0],
                [60.0, -10.0, -4000.0],
                [-60.0, -10.0, -4000.0],
            ],
            [
                [0.0, 0.0],
                [12.0 * 64.0, 0.0],
                [12.0 * 64.0, 400.0 * 64.0],
                [0.0, 400.0 * 64.0],
            ],
        );
        (face, checker(64, 1, [0, 0, 0], [255, 255, 255]))
    }

    /// How many of the frame's far pixels (the upper half of the ground)
    /// stand more than 40 levels from the checker's mean, linear grey 188.
    fn far_aliased(frame: &[[u8; 4]]) -> (usize, usize) {
        let far: Vec<usize> = covered(frame)
            .into_iter()
            .filter(|&i| (i / SIZE.0 as usize) < SIZE.1 as usize * 6 / 10)
            .collect();
        let off = far
            .iter()
            .filter(|&&i| {
                frame[i][..3]
                    .iter()
                    .any(|&c| (i32::from(c) - 188).abs() > 40)
            })
            .count();
        (off, far.len())
    }

    /// **Mips take the shimmer out of distant ground, on both world
    /// renderers.** A one-texel checker seen down a strip four kilometres
    /// long: on a single level, most far pixels land on black or white;
    /// with the levels they are the checker's mean in linear light.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn mips_draw_distant_ground_as_its_mean_on_both_renderers() {
        let _watchdog = watchdog("mips_draw_distant_ground_as_its_mean_on_both_renderers");
        let (face, image) = ground();
        let forward = Vec3::new(0.0, -0.05, -1.0).normalised();
        let plain = Look::plain(TextureFilter::Linear);
        let mips = Look::choose(TextureFilter::Linear, Some("on"), None);
        for gpu_world in [false, true] {
            let images = std::slice::from_ref(&image);
            let (before, far) = far_aliased(&draw(
                plain,
                Registry::new(),
                face,
                images,
                forward,
                gpu_world,
            ));
            let (after, far_after) = far_aliased(&draw(
                mips,
                Registry::new(),
                face,
                images,
                forward,
                gpu_world,
            ));
            println!(
                "gpu world {gpu_world}: {before} of {far} far pixels off the mean on one level, {after} of {far_after} with mips"
            );
            assert!(far > 2_000 && far_after > 2_000, "{far} {far_after}");
            assert!(
                before * 4 > far,
                "one level should alias: {before} of {far}"
            );
            assert!(
                after * 50 < far_after,
                "mips should not: {after} of {far_after}"
            );
        }
    }

    /// **Linear light** decodes, lights and encodes: a mid-grey texel under
    /// the default light is brighter than its gamma-space modulation, on
    /// both renderers, and the two renderers agree.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn linear_light_lifts_a_lit_mid_grey_on_both_renderers() {
        // linear_lights_exposure_matches_gamma_on_both_renderers
        // **Linear light with its exposure matched** (T5,
        // `MERCS_LIGHT_EXPOSURE=match`): the light's term decoded as the
        // gamma-space value it is (a 2.2 power), so the mid-grey texel under
        // the default light draws near where it does in gamma space again
        // (73.5 for 75, not linear light's 100), on both renderers;
        // and a plain gain scales linear light's radiance.
        {
            let _watchdog = watchdog("linear_lights_exposure_matches_gamma_on_both_renderers");
            let face = quad(
                [
                    [-10.0, -10.0, -30.0],
                    [10.0, -10.0, -30.0],
                    [10.0, 10.0, -30.0],
                    [-10.0, 10.0, -30.0],
                ],
                [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]],
            );
            let image = checker(8, 8, [128, 128, 128], [128, 128, 128]);
            let forward = Vec3::new(0.0, 0.0, -1.0);
            let linear = Look::choose(TextureFilter::Linear, None, Some("linear"));
            let mean_of = |exposure: f32, gpu_world: bool| {
                let frame = super::super::image_look::with_exposure(exposure, || {
                    draw(
                        linear,
                        Registry::new(),
                        face,
                        std::slice::from_ref(&image),
                        forward,
                        gpu_world,
                    )
                });
                let cover = covered(&frame);
                assert!(
                    cover.len() > 5_000,
                    "linear_lights_exposure_matches_gamma_on_both_renderers"
                );
                cover.iter().map(|&i| f64::from(frame[i][1])).sum::<f64>() / cover.len() as f64
            };
            for gpu_world in [false, true] {
                let matched = mean_of(-1.0, gpu_world);
                let halved = mean_of(0.5, gpu_world);
                println!("gpu world {gpu_world}: matched {matched:.1}, gain 0.5 {halved:.1}");
                assert!(
                    (matched - 75.0).abs() < 3.0,
                    "linear_lights_exposure_matches_gamma_on_both_renderers: {matched}"
                );
                // 0.216 × 0.59^2.2 encodes to 73.5; 0.216 × 0.59 × 0.5 to 71.4.
                assert!(
                    (halved - 71.4).abs() < 4.0,
                    "linear_lights_exposure_matches_gamma_on_both_renderers: {halved}"
                );
            }
        }
        let _watchdog = watchdog("linear_light_lifts_a_lit_mid_grey_on_both_renderers");
        let face = quad(
            [
                [-10.0, -10.0, -30.0],
                [10.0, -10.0, -30.0],
                [10.0, 10.0, -30.0],
                [-10.0, 10.0, -30.0],
            ],
            [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]],
        );
        let image = checker(8, 8, [128, 128, 128], [128, 128, 128]);
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let linear = Look::choose(TextureFilter::Linear, None, Some("linear"));
        let mut means = Vec::new();
        for gpu_world in [false, true] {
            for look in [Look::plain(TextureFilter::Linear), linear] {
                let frame = draw(
                    look,
                    Registry::new(),
                    face,
                    std::slice::from_ref(&image),
                    forward,
                    gpu_world,
                );
                let cover = covered(&frame);
                assert!(cover.len() > 5_000);
                let mean =
                    cover.iter().map(|&i| f64::from(frame[i][1])).sum::<f64>() / cover.len() as f64;
                means.push(mean);
            }
        }
        println!(
            "stage gamma {:.1} linear {:.1}; world gamma {:.1} linear {:.1}",
            means[0], means[1], means[2], means[3]
        );
        // The light is 0.59: 128 × 0.59 is 75 in gamma space; in linear
        // light 0.216 × 0.59 encodes to 100.
        for (gamma, linear) in [(means[0], means[1]), (means[2], means[3])] {
            assert!((gamma - 75.0).abs() < 3.0, "{gamma}");
            assert!((linear - 100.0).abs() < 4.0, "{linear}");
        }
        assert!((means[1] - means[3]).abs() < 2.0);
    }

    /// The test image and its key.
    fn wall() -> (Face, Texture, TextureKey) {
        let face = quad(
            [
                [-10.0, -10.0, -30.0],
                [10.0, -10.0, -30.0],
                [10.0, 10.0, -30.0],
                [-10.0, 10.0, -30.0],
            ],
            [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]],
        );
        let image = checker(8, 2, [40, 160, 90], [200, 180, 60]);
        let key = mercs_texgen::pixel_key(image.width, image.height, image.texels.as_flattened())
            .expect("a key");
        (face, image, key)
    }

    /// Numeric material sampling test, not mission appearance evidence.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn filtered_window_masks_emit_only_selected_night_panes() {
        let _watchdog = watchdog("filtered_window_masks_emit_only_selected_night_panes");
        for space in ["srgb", "linear"] {
            let look = Look::choose(TextureFilter::Linear, Some("on"), Some(space));
            let render = |states: [u8; 4], night: bool, gain: f32, mip: bool| {
                let (mut face, image, key) = wall();
                face.texels[..4].copy_from_slice(&if mip {
                    [[0., 0.], [4096., 0.], [4096., 4096.], [0., 4096.]]
                } else {
                    [[4., 4.]; 4]
                });
                let normal = Map {
                    width: 2,
                    height: 2,
                    levels: 1,
                    rgba: states
                        .into_iter()
                        .flat_map(|a| [128, 128, 255, a])
                        .collect(),
                    recipe: None,
                }
                .chain(false, false);
                let material = Material {
                    albedo: Some(Map::flat([24, 28, 32, 255])),
                    normal: Some(normal),
                    orm: Some(Map::flat([255, 200, 0, 255])),
                    highlight: 0.,
                    orm_emission: gain,
                    window_response: 1.,
                    ..Material::default()
                };
                let mut scene = mercs_render::scene_light::SceneLight {
                    ambient: [if night { 0.1 } else { 0.7 }; 3],
                    ..Default::default()
                };
                for light in &mut scene.lights {
                    light.colour = [0.; 3];
                }
                let lighting = Lighting {
                    scene: Some(scene),
                    ..Lighting::default()
                };
                image_look::with_exposure(0., || {
                    draw_lit(
                        look,
                        Registry::from([(key, Arc::new(material))]),
                        face,
                        &[image],
                        Vec3::new(0., 0., -1.),
                        true,
                        lighting,
                    )
                })
            };
            let day_off = render([0; 4], false, 0., false);
            let day_on = render([0; 4], false, 1., false);
            assert_eq!(
                day_on, day_off,
                "{space}: selected glass does not emit in daylight"
            );
            for mip in [false, true] {
                // Both bilinear and reduced levels interpolate these states;
                // an unselected pane beside a wall must never invent a lamp.
                let unlit = [128, 255, 255, 128];
                assert_eq!(
                    render(unlit, true, 1., mip),
                    render(unlit, true, 0., mip),
                    "{space} mip={mip}: no selected source"
                );
                let full_frame = render([0; 4], true, 1., mip);
                let dark_frame = render([0; 4], true, 0., mip);
                let at = full_frame
                    .iter()
                    .zip(&dark_frame)
                    .position(|(a, b)| i32::from(a[0]) > i32::from(b[0]) + 40)
                    .expect("selected tile must draw");
                let (full, dark) = (full_frame[at], dark_frame[at]);
                let mixed = render([0, 128, 128, 0], true, 1., mip)[at];
                assert!(
                    mixed[0] > dark[0] + 20 && mixed[0] < full[0],
                    "{space} mip={mip}: filtered selected coverage {mixed:?}"
                );
                println!(
                    "window mask: {space} mip={mip}, dark={dark:?}, filtered={mixed:?}, selected={full:?}; day exact"
                );
            }
        }
    }

    /// Numeric ray/UV check on a near-clipped keyed facade. Moving the eye
    /// changes the recovered texture rebase; occupancy retains authored phase.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn window_occupancy_stays_on_authored_uv_when_a_keyed_face_is_clipped() {
        let _watchdog =
            watchdog("window_occupancy_stays_on_authored_uv_when_a_keyed_face_is_clipped");
        let mut image = checker(8, 8, [24, 28, 32], [24, 28, 32]);
        image.mode_word = 2;
        let key = mercs_texgen::pixel_key(8, 8, image.texels.as_flattened()).unwrap();
        let material = Arc::new(Material {
            albedo: Some(Map::flat([24, 28, 32, 255])),
            normal: Some(Map::flat([128, 128, 255, 0])),
            orm: Some(Map::flat([255, 200, 0, 255])),
            highlight: 0.,
            orm_emission: 1.,
            window_response: 1.,
            ..Material::default()
        });
        let mut scene = mercs_render::scene_light::SceneLight {
            ambient: [0.1; 3],
            ..Default::default()
        };
        for light in &mut scene.lights {
            light.colour = [0.; 3];
        }
        for (eye, forward) in [
            (Vec3::new(0., 0., 0.), Vec3::new(0., 0., -1.)),
            (Vec3::new(1., 2., 3.), Vec3::new(0.3, 0., -1.).normalised()),
            (
                Vec3::new(-2., 1., -2.),
                Vec3::new(0.6, 0.1, -1.).normalised(),
            ),
        ] {
            let corners = [
                [10., -10., 10.],
                [10., -10., -80.],
                [10., 10., -80.],
                [10., 10., 10.],
            ]
            .map(|p| [p[0] - eye.x, p[1] - eye.y, p[2] - eye.z]);
            let face = quad(corners, [[0., 0.], [0., 64.], [32., 64.], [32., 0.]]);
            let frame = image_look::with_exposure(0., || {
                draw_lit(
                    Look::choose(TextureFilter::Linear, Some("on"), Some("srgb")),
                    Registry::from([(key, material.clone())]),
                    face,
                    std::slice::from_ref(&image),
                    forward,
                    true,
                    Lighting {
                        scene: Some(scene),
                        ..Lighting::default()
                    },
                )
            });
            let right = forward.cross(Vec3::new(0., 1., 0.)).normalised();
            let up = right.cross(forward);
            let mut counts = [0usize; 2];
            let mut wrong = 0;
            for y in 0..SIZE.1 {
                for x in 0..SIZE.0 {
                    let dx = ((x as f32 + 0.5) / SIZE.0 as f32 * 2. - 1.)
                        * 0.5_f32.tan()
                        * SIZE.0 as f32
                        / SIZE.1 as f32;
                    let dy = (1. - (y as f32 + 0.5) / SIZE.1 as f32 * 2.) * 0.5_f32.tan();
                    let ray = Vec3::new(
                        forward.x + right.x * dx + up.x * dy,
                        forward.y + right.y * dx + up.y * dy,
                        forward.z + right.z * dx + up.z * dy,
                    );
                    if ray.x <= 0. {
                        continue;
                    }
                    let t = (10. - eye.x) / ray.x;
                    let py = eye.y + ray.y * t;
                    let pz = eye.z + ray.z * t;
                    if !(-9.0..9.0).contains(&py) || !(-75.0..0.0).contains(&pz) {
                        continue;
                    }
                    let uv = [(py + 10.) / 5., (10. - pz) * 8. / 90.];
                    if uv.iter().any(|v| !(0.2..0.8).contains(&v.fract())) {
                        continue;
                    }
                    let tile = uv.map(|v| v.floor() as u32);
                    let mut h = (tile[0] / 4).wrapping_mul(0x9e3779b9)
                        ^ (tile[1] / 4).wrapping_mul(0x85ebca6b);
                    h ^= h >> 16;
                    h = h.wrapping_mul(0x7feb352d);
                    h ^= h >> 15;
                    h = h.wrapping_mul(0x846ca68b);
                    h ^= h >> 16;
                    let local = (tile[0] & 3) + 4 * (tile[1] & 3);
                    let selected = ((local.wrapping_mul((h >> 4) | 1) ^ h) & 15) < 5;
                    counts[usize::from(selected)] += 1;
                    wrong += usize::from((frame[(y * SIZE.0 + x) as usize][0] > 100) != selected);
                }
            }
            println!("clipped window eye={eye:?}: dark/selected={counts:?}, wrong={wrong}");
            assert!(
                counts.iter().all(|&n| n > 100),
                "both occupancy states must draw"
            );
            assert_eq!(
                wrong, 0,
                "occupancy must retain authored UV under camera motion and near clipping"
            );
        }
    }

    /// A black face 15 units deep under a white fog complete at 60, drawn by
    /// the CPU stage (`device.wgsl`) or the GPU world (`world.wgsl`).
    fn draw_fogged(
        look: Look,
        curve: mercs_render::raster::FogCurve,
        gpu_world: bool,
    ) -> Vec<[u8; 4]> {
        let image = checker(8, 8, [0, 0, 0], [0, 0, 0]);
        let images = std::slice::from_ref(&image);
        let face = quad(
            [
                [-10., -10., -15.],
                [10., -10., -15.],
                [10., 10., -15.],
                [-10., 10., -15.],
            ],
            [[0., 0.], [8., 0.], [8., 8.], [0., 8.]],
        );
        let fog = mercs_render::raster::Fog {
            distance: 60.,
            colour: [255, 255, 255],
            scale: 1.,
            curve,
            layer: None,
        };
        let keys = [mercs_texgen::pixel_key(8, 8, image.texels.as_flattened()).ok()];
        let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 100_000.0);
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let view = projection.multiply(Mat4::look_along(
            eye,
            Vec3::new(0., 0., -1.),
            Vec3::new(0., 1., 0.),
        ));
        image_look::with_look(look, || {
            with_registry(Registry::new(), || {
                let mut device =
                    Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
                device.upload_images(images);
                if !gpu_world {
                    assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                    Stage::new(&mut device, SIZE).faces(
                        &mut DrawStats::default(),
                        view,
                        &[face],
                        Lighting::default(),
                        images,
                        SkyAnimation::STILL,
                        Reach {
                            far: f32::INFINITY,
                            fog: Some(fog),
                            eye: Some(eye),
                        },
                    );
                    device.frame_boundary();
                    return device.read_back().expect("a read-back").colour;
                }
                let chunks = [Chunk {
                    faces: 0..1,
                    origin: [0.0; 3],
                }];
                device
                    .upload_world(&Upload {
                        sheets: &[],
                        sheet_bands: &[],
                        sheet_cover: None,
                        sheet_roads: &[],
                        morph_target: None,
                        smooth_normals: None,
                        faces: &[face],
                        images,
                        keys: &keys,
                        chunks: &chunks,
                        drawn: &[true],
                        floor: None,
                        lighting: Lighting::default(),
                        fan: WorldFan::Faces,
                        meshes: &[],
                    })
                    .expect("held");
                assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                let identity = std::array::from_fn(|r| {
                    let mut row = [0.0f32; 4];
                    row[r] = 1.0;
                    row
                });
                assert!(device.draw_world(
                    &ResidentWorldFrame {
                        view_projection: view,
                        eye,
                        lighting: Lighting::default(),
                        fog: Some(fog),
                        far: f32::INFINITY,
                        backface: true,
                        sky: SkyAnimation::STILL,
                        floor_texels: None,
                    },
                    &[ResidentWorldDraw {
                        morph: 0.0,
                        faces: 0..1,
                        rows: identity,
                    }],
                ));
                device.frame_boundary();
                device.read_back().expect("a read-back").colour
            })
        })
    }

    /// **N11's fog curves, drawn**: a black face at a quarter of the fog's
    /// distance takes the curve's share of a white fog — the line's 0.25,
    /// the smoothstep's 0.156 and the ease-out's 0.4375 — on the CPU stage
    /// and the GPU world, in both light spaces. Numeric, not appearance.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_fog_curves_reach_both_world_renderers() {
        use mercs_render::raster::FogCurve;
        let _watchdog = watchdog("the_fog_curves_reach_both_world_renderers");
        let encode = |x: f32| {
            if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            }
        };
        for space in ["srgb", "linear"] {
            let look = Look::choose(TextureFilter::Linear, Some("on"), Some(space));
            for gpu_world in [false, true] {
                for curve in FogCurve::ALL {
                    let frame = draw_fogged(look, curve, gpu_world);
                    let middle = frame[(SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) as usize];
                    let share = curve.share(0.25);
                    let expected = if space == "linear" {
                        encode(share)
                    } else {
                        share
                    } * 255.;
                    println!(
                        "fog {space} gpu world {gpu_world} {curve:?}: {middle:?}, expected {expected:.1}"
                    );
                    for channel in 0..3 {
                        assert!(
                            (f32::from(middle[channel]) - expected).abs() <= 2.5,
                            "{space} gpu world {gpu_world} {curve:?}: {middle:?} against {expected}"
                        );
                    }
                }
            }
        }
    }

    /// **N11's night tints, drawn**: on a facade of 8x8 tiles whose glass is
    /// all selected, every lit tile takes the colour its rank in its 4x4
    /// block gives (two warm yellow, two harsh white, one light cyan a
    /// block), in both light spaces; `glow.z` at 1 keeps every lit tile
    /// T3f's warm; and daylight is the same with either, to the bit, so the
    /// reflection is untouched. Numeric, not mission appearance evidence.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn night_windows_take_their_tiles_tint_and_daylight_is_unchanged() {
        let _watchdog = watchdog("night_windows_take_their_tiles_tint_and_daylight_is_unchanged");
        const SEED: u32 = 2313;
        let image = checker(8, 8, [24, 28, 32], [24, 28, 32]);
        let key = mercs_texgen::pixel_key(8, 8, image.texels.as_flattened()).unwrap();
        let face = quad(
            [
                [-10., -10., -30.],
                [10., -10., -30.],
                [10., 10., -30.],
                [-10., 10., -30.],
            ],
            [[0., 0.], [64., 0.], [64., 64.], [0., 64.]],
        );
        // `window_rank` in `world.wgsl`, the tile's rank in its block.
        let rank = |tile: [i32; 2]| -> u32 {
            let block = tile.map(|v| v.div_euclid(4));
            let mut h = (block[0] as u32).wrapping_mul(0x9e3779b9)
                ^ (block[1] as u32).wrapping_mul(0x85ebca6b)
                ^ SEED;
            h ^= h >> 16;
            h = h.wrapping_mul(0x7feb352d);
            h ^= h >> 15;
            h = h.wrapping_mul(0x846ca68b);
            h ^= h >> 16;
            let local = (tile[0] as u32 & 3) + 4 * (tile[1] as u32 & 3);
            (local.wrapping_mul((h >> 4) | 1) ^ h) & 15
        };
        let render = |mode: f32, night: bool, space: &str| {
            let material = Arc::new(Material {
                albedo: Some(Map::flat([24, 28, 32, 255])),
                normal: Some(Map::flat([128, 128, 255, 0])),
                orm: Some(Map::flat([255, 200, 0, 255])),
                highlight: 0.,
                orm_emission: 1.,
                window_response: mode,
                window_seed: SEED,
                ..Material::default()
            });
            let mut scene = mercs_render::scene_light::SceneLight {
                ambient: [if night { 0.1 } else { 0.7 }; 3],
                ..Default::default()
            };
            for light in &mut scene.lights {
                light.colour = [0.; 3];
            }
            image_look::with_exposure(0., || {
                draw_lit(
                    Look::choose(TextureFilter::Linear, Some("on"), Some(space)),
                    Registry::from([(key, material)]),
                    face,
                    std::slice::from_ref(&image),
                    Vec3::new(0., 0., -1.),
                    true,
                    Lighting {
                        scene: Some(scene),
                        ..Lighting::default()
                    },
                )
            })
        };
        // 0 warm (blue low), 1 white (every channel high), 2 cyan (red low).
        let class = |p: [u8; 4]| -> Option<usize> {
            if p[0] > 200 && p[2] < 120 {
                Some(0)
            } else if p[0] > 215 && p[1] > 215 && p[2] > 215 {
                Some(1)
            } else if p[0] < 200 && p[1] > 200 && p[2] > 215 {
                Some(2)
            } else {
                None
            }
        };
        let half = 0.5_f32.tan();
        for space in ["srgb", "linear"] {
            assert_eq!(
                render(2., false, space),
                render(1., false, space),
                "{space}: daylight is the same with either tint mode"
            );
            for mode in [1., 2.] {
                let frame = render(mode, true, space);
                // `MERCS_TEST_PNG=<folder>`: the frame, for a look.
                if let Ok(folder) = std::env::var("MERCS_TEST_PNG") {
                    let png = mercs_render::png::encode_rgba(SIZE.0, SIZE.1, &frame);
                    let _ = std::fs::write(
                        std::path::Path::new(&folder).join(format!("tints-{space}-{mode}.png")),
                        png,
                    );
                }
                let mut counts = [0usize; 3];
                let mut wrong = 0usize;
                let mut dark = 0usize;
                for y in 0..SIZE.1 {
                    for x in 0..SIZE.0 {
                        let dx =
                            ((x as f32 + 0.5) / SIZE.0 as f32 * 2. - 1.) * half * SIZE.0 as f32
                                / SIZE.1 as f32;
                        let dy = (1. - (y as f32 + 0.5) / SIZE.1 as f32 * 2.) * half;
                        let (px, py) = (dx * 30., dy * 30.);
                        if !(-9.5..9.5).contains(&px) || !(-9.5..9.5).contains(&py) {
                            continue;
                        }
                        // An image with no rebasing normalises its texels by
                        // its size less one (`Normalisation::ByDimensionLessOne`):
                        // 64 texels on this 8-texel image are 64/7 repeats.
                        let uv = [(px + 10.) / 20. * 64. / 7., (py + 10.) / 20. * 64. / 7.];
                        if uv.iter().any(|v| !(0.2..0.8).contains(&v.fract())) {
                            continue;
                        }
                        let r = rank(uv.map(|v| v.floor() as i32));
                        let pixel = frame[(y * SIZE.0 + x) as usize];
                        if r >= 5 {
                            dark += 1;
                            wrong += usize::from(pixel[0] > 100);
                            continue;
                        }
                        let expected = if mode < 1.5 {
                            0
                        } else {
                            match r {
                                0 | 1 => 0,
                                2 | 3 => 1,
                                _ => 2,
                            }
                        };
                        match class(pixel) {
                            Some(c) if c == expected => counts[c] += 1,
                            _ => wrong += 1,
                        }
                    }
                }
                println!(
                    "night tints {space} mode {mode}: warm/white/cyan pixels {counts:?}, dark {dark}, wrong {wrong}"
                );
                assert_eq!(wrong, 0, "{space} mode {mode}: every lit tile its own tint");
                assert!(dark > 1_000, "{space}: unlit tiles draw");
                if mode < 1.5 {
                    assert!(counts[0] > 1_000 && counts[1] == 0 && counts[2] == 0);
                } else {
                    assert!(
                        counts.iter().all(|&n| n > 200),
                        "{space}: all three tints draw: {counts:?}"
                    );
                }
            }
        }
    }

    /// **The material slot**: a material that says nothing (the image's own
    /// albedo, a flat normal, full occlusion, no highlight, no emission)
    /// draws the face as the slot's absence does, to within the 8.8 light's
    /// last step; a synthetic field of domes in the normal map lights each
    /// texel by its own normal; an emission adds to the light; and the
    /// world's other images are untouched.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_material_lights_each_fragment_and_its_absence_draws_as_today() {
        let _watchdog = watchdog("a_material_lights_each_fragment_and_its_absence_draws_as_today");
        let (face, image, key) = wall();
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let plain = Look::plain(TextureFilter::Linear);
        let today = draw(
            plain,
            Registry::new(),
            face,
            std::slice::from_ref(&image),
            forward,
            true,
        );
        let cover = covered(&today);
        assert!(cover.len() > 5_000);
        let with = |material: Material| {
            draw(
                plain,
                Registry::from([(key, Arc::new(material))]),
                face,
                std::slice::from_ref(&image),
                forward,
                true,
            )
        };
        let worst = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            cover
                .iter()
                .flat_map(|&i| (0..3).map(move |c| (i32::from(a[i][c]) - i32::from(b[i][c])).abs()))
                .max()
                .unwrap_or(0)
        };
        let neutral = with(Material {
            highlight: 0.0,
            ..Material::default()
        });
        assert_eq!(covered(&neutral), cover, "the same pixels");
        let neutral_worst = worst(&today, &neutral);
        // A key no image has: the slot stays empty and the frame is today's.
        let elsewhere = draw(
            plain,
            Registry::from([(TextureKey([7; 32]), Arc::new(domes(64)))]),
            face,
            std::slice::from_ref(&image),
            forward,
            true,
        );
        let elsewhere_worst = worst(&today, &elsewhere);
        // A material on another of the world's images: the world takes the
        // slots and the Enhanced variant, and this face, with none, is
        // today's to the pixel.
        let other = checker(8, 4, [10, 20, 30], [220, 210, 200]);
        let other_key =
            mercs_texgen::pixel_key(other.width, other.height, other.texels.as_flattened())
                .expect("a key");
        let neighbour = draw(
            plain,
            Registry::from([(other_key, Arc::new(domes(64)))]),
            face,
            &[image.clone(), other],
            forward,
            true,
        );
        let neighbour_worst = worst(&today, &neighbour);
        let bumped = with(Material {
            highlight: 0.0,
            ..domes(64)
        });
        let bumped_moved = cover
            .iter()
            .filter(|&&i| {
                (0..3).any(|c| (i32::from(bumped[i][c]) - i32::from(today[i][c])).abs() > 6)
            })
            .count();
        let glowing = with(Material {
            highlight: 0.0,
            emission: Some(Map::flat([0, 0, 255, 255])),
            ..Material::default()
        });
        let blue = cover.iter().filter(|&&i| glowing[i][2] == 255).count();
        println!(
            "neutral material: worst {neutral_worst} levels; unmatched key: worst {elsewhere_worst}; another image's material: worst {neighbour_worst}; domes moved {bumped_moved} of {} pixels by more than 6; emission saturated blue on {blue}",
            cover.len()
        );
        assert!(neutral_worst <= 2, "{neutral_worst}");
        assert_eq!(elsewhere_worst, 0);
        assert_eq!(neighbour_worst, 0);
        assert!(bumped_moved * 5 > cover.len(), "{bumped_moved}");
        assert_eq!(blue, cover.len());
    }

    /// **A blend draws its partner where its mask says, and nothing where it
    /// does not** (N12): a paired ground material whose blend's mask is 0
    /// everywhere draws exactly as the pair without a blend; at 255 the
    /// partner's red albedo covers the ground (no edge, variation or turned
    /// layer, so the weight is the mask's).
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_blend_draws_its_partner_where_its_mask_says() {
        let _watchdog = watchdog("a_blend_draws_its_partner_where_its_mask_says");
        let (face, image) = ground();
        let key = mercs_texgen::pixel_key(image.width, image.height, image.texels.as_flattened())
            .expect("a key");
        let plain = Look::plain(TextureFilter::Linear);
        let blend = |weight: u8| {
            Arc::new(Blend {
                albedo: Map::flat([230, 20, 20, 255]),
                surface: Map::flat([128, 128, 255, 255]),
                mask: Arc::new([weight, 0, 0, 255].repeat(BLEND_SIDE * BLEND_SIDE)),
                terms: [1.0, 1.0 / 2_300.0, 0.25, 0.75, 0.0, 0.0, 0.0, 0.0],
            })
        };
        let with = |blend: Option<Arc<Blend>>| {
            let material = Material {
                highlight: 0.0,
                albedo: Some(Map::square(4, [[90, 90, 90, 255]; 16].concat())),
                slope: Some(Box::new(Material {
                    albedo: Some(Map::flat([20, 20, 200, 255])),
                    ..Material::default()
                })),
                // In `1 - n.y`: level ground takes no steep material.
                slope_band: [0.9, 0.95],
                blend,
                ..Material::default()
            };
            draw(
                plain,
                Registry::from([(key, Arc::new(material))]),
                face,
                std::slice::from_ref(&image),
                Vec3::new(0.0, -0.3, -1.0),
                true,
            )
        };
        set_blend_frame(Some(([-640_000.0, -640_000.0], 2_300.0)));
        let none = with(None);
        let zero = with(Some(blend(0)));
        let full = with(Some(blend(255)));
        set_blend_frame(None);
        let cover = covered(&none);
        assert!(cover.len() > 5_000, "{}", cover.len());
        let differ = cover.iter().filter(|&&i| zero[i] != none[i]).count();
        let red = cover
            .iter()
            .filter(|&&i| {
                i32::from(full[i][0]) > i32::from(full[i][2]) + 60
                    && i32::from(full[i][0]) > i32::from(none[i][0]) + 20
            })
            .count();
        println!(
            "mask 0: {differ} of {} pixels differ from no blend; mask 255: {red} red",
            cover.len()
        );
        assert_eq!(differ, 0);
        assert!(red * 10 > cover.len() * 9, "{red}");
    }

    /// **A held light** (T3e): where the ORM's alpha is 0 and the material
    /// says its alpha holds light, the face draws at its albedo whatever the
    /// scene's light; a level below the light the face already has changes
    /// nothing (the light is a floor, not an addition); and with the gain at
    /// 0 the alpha means nothing, so the frame is the material's without it.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_held_light_draws_the_albedo_whatever_the_scene_s_light() {
        let _watchdog = watchdog("a_held_light_draws_the_albedo_whatever_the_scene_s_light");
        let (face, _, _) = wall();
        let image = checker(8, 8, [120, 90, 60], [120, 90, 60]);
        let key = mercs_texgen::pixel_key(image.width, image.height, image.texels.as_flattened())
            .expect("a key");
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let plain = Look::plain(TextureFilter::Linear);
        let with = |hold: u8, gain: f32| {
            draw(
                plain,
                Registry::from([(
                    key,
                    Arc::new(Material {
                        highlight: 0.0,
                        orm: Some(Map::flat([255, 255, 0, hold])),
                        orm_emission: gain,
                        ..Material::default()
                    }),
                )]),
                face,
                std::slice::from_ref(&image),
                forward,
                true,
            )
        };
        let neutral = with(255, 1.0);
        let cover = covered(&neutral);
        assert!(cover.len() > 5_000);
        let differ = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            cover
                .iter()
                .flat_map(|&i| (0..3).map(move |c| (i32::from(a[i][c]) - i32::from(b[i][c])).abs()))
                .max()
                .unwrap_or(0)
        };
        let unheld = with(0, 0.0);
        let held = with(0, 1.0);
        let below = with(128, 1.0);
        let lit = neutral[cover[cover.len() / 2]];
        let full = held[cover[cover.len() / 2]];
        println!(
            "lit by the scene {lit:?}; held at full {full:?}; held below the light: worst {} off the lit; the gain at 0: worst {}",
            differ(&neutral, &below),
            differ(&neutral, &unheld)
        );
        assert_eq!(differ(&neutral, &unheld), 0, "the alpha means nothing");
        assert_eq!(differ(&neutral, &below), 0, "a floor below the light");
        for &i in &cover {
            for (c, albedo) in [120i32, 90, 60].into_iter().enumerate() {
                assert!(
                    (i32::from(held[i][c]) - albedo).abs() <= 2,
                    "pixel {i}: {:?}",
                    held[i]
                );
            }
        }
        assert!(
            lit[0] < 110,
            "the scene's light alone is below full: {lit:?}"
        );
    }

    /// **A material that arrives while the world flies** (T4): the world
    /// that expects arrivals draws as today until one comes; the next
    /// frame's first pass binds it, and it stays bound; a material for a key
    /// no image has changes nothing.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_material_that_arrives_is_bound_at_the_next_frame() {
        let _watchdog = watchdog("a_material_that_arrives_is_bound_at_the_next_frame");
        let (face, image, key) = wall();
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let plain = Look::plain(TextureFilter::Linear);
        let today = draw(
            plain,
            Registry::new(),
            face,
            std::slice::from_ref(&image),
            forward,
            true,
        );
        let cover = covered(&today);
        assert!(cover.len() > 5_000);
        let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 100_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let lighting = Lighting::default();
        let frames = image_look::with_look(plain, || {
            with_arrivals(|arrive| {
                let mut device =
                    Hardware::headless_filtered(SIZE.0, SIZE.1, plain.filter).expect("an adapter");
                device.upload_images(std::slice::from_ref(&image));
                let keys = [Some(key)];
                let chunks = [Chunk {
                    faces: 0..1,
                    origin: [0.0; 3],
                }];
                device
                    .upload_world(&Upload {
                        sheets: &[],
                        sheet_bands: &[],
                        sheet_cover: None,
                        sheet_roads: &[],
                        morph_target: None,
                        smooth_normals: None,
                        faces: &[face],
                        images: std::slice::from_ref(&image),
                        keys: &keys,
                        chunks: &chunks,
                        drawn: &[true],
                        floor: None,
                        lighting,
                        fan: WorldFan::Faces,
                        meshes: &[],
                    })
                    .expect("held");
                let identity = std::array::from_fn(|r| {
                    let mut row = [0.0f32; 4];
                    row[r] = 1.0;
                    row
                });
                let frame = |device: &mut Hardware| {
                    assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                    assert!(device.draw_world(
                        &ResidentWorldFrame {
                            view_projection:
                                projection.multiply(Mat4::look_along(eye, forward, up)),
                            eye,
                            lighting,
                            fog: None,
                            far: f32::INFINITY,
                            backface: true,
                            sky: SkyAnimation::STILL,
                            floor_texels: None,
                        },
                        &[ResidentWorldDraw {
                            morph: 0.0,
                            faces: 0..1,
                            rows: identity,
                        }],
                    ));
                    device.frame_boundary();
                    device.read_back().expect("a read-back").colour
                };
                let waiting = frame(&mut device);
                let uploader = device.material_uploader();
                // Another key first: nothing of this world's changes.
                arrive(TextureKey([9; 32]), uploader.upload(&domes(64), false));
                let elsewhere = frame(&mut device);
                arrive(
                    key,
                    uploader.upload(
                        &Material {
                            highlight: 0.0,
                            ..domes(64)
                        },
                        false,
                    ),
                );
                let arrived = frame(&mut device);
                let after = frame(&mut device);
                [waiting, elsewhere, arrived, after]
            })
        });
        let moved = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            cover
                .iter()
                .filter(|&&i| (0..3).any(|c| (i32::from(a[i][c]) - i32::from(b[i][c])).abs() > 6))
                .count()
        };
        let differ =
            |a: &[[u8; 4]], b: &[[u8; 4]]| (0..a.len()).filter(|&i| a[i][..3] != b[i][..3]).count();
        let [waiting, elsewhere, arrived, after] = frames;
        println!(
            "waiting: {} pixels off today; another key's: {}; arrived: {} of {} moved by more than 6; the frame after: {} off it",
            differ(&today, &waiting),
            differ(&waiting, &elsewhere),
            moved(&waiting, &arrived),
            cover.len(),
            differ(&arrived, &after)
        );
        assert_eq!(differ(&today, &waiting), 0);
        assert_eq!(differ(&waiting, &elsewhere), 0);
        assert!(moved(&waiting, &arrived) * 5 > cover.len());
        assert_eq!(differ(&arrived, &after), 0);
    }
}
