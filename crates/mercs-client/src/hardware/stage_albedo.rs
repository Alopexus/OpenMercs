//! **The stage's actor images dressed with their remade albedo** (task T4a of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`, wave 3; the owner's answer 5 to
//! wave 2; [ADR 0047] section 11).
//!
//! [ADR 0047]: ../../../../docs/decisions/0047-remade-textures.md
//!
//! The archive Mechs and vehicles are drawn by the CPU stage under both world
//! renderers: it lights each face once and hands the device an 8.8 intensity
//! per vertex, so of T's maps it can take the albedo alone (a normal or a
//! roughness has nothing to act on there; `world_materials`). Here an image
//! an actor binds is given its remade albedo, with its levels, **as the
//! stage's image and nothing else's**: the stage's own draws
//! (`Command::Draw`) look the image up here first; the GPU world, the
//! instanced draws and the terrain keep binding the original
//! ([`Hardware::textures`]), so a world face the GPU world draws is dressed by
//! its material or not at all, never by this.
//!
//! **Sampled by its levels.** The stage's `linear` shader fetches level 0;
//! a 2048 albedo over a Mech a few hundred pixels tall would shimmer. So
//! with the option chosen at bring-up ([`chosen`]) the device takes its
//! `enhanced` shader with the gradient fetch (`image_look::Look::stage_levels`),
//! and each remade albedo is bound beside its own trilinear, anisotropic
//! sampler, as the world's materials are. An original keeps its one level and
//! the device's own sampler, under which the gradient fetch reads what the
//! level-0 fetch read.
//!
//! **Arrivals**, as the world's materials arrive (`world_materials`): a thread
//! makes each albedo's levels and puts them on the device
//! ([`Uploader`]), then [`arrive`]s with the images it dresses; the device
//! binds one a frame, at the frame's first pass ([`Hardware::dress_stage`]).
//! A flight starts on the originals and swaps them in.
use super::image_look::{self, Look};
use super::world_materials::Map;
use super::{Hardware, TextureFilter};
use mercs_texgen::TextureKey;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Archive actors retain their original images (owner D10, wave 3).
/// `MERCS_TEXTURES_ACTORS=remade` restores T4a only for explicit diagnosis.
pub const ACTORS_LEVER: &str = "MERCS_TEXTURES_ACTORS";

/// `MERCS_TEXTURES`, the remade textures' lever
/// (`resident_world::textures::LEVER`), read here as well because this
/// module is built into the examples too, which have no `resident_world`.
pub const TEXTURES_LEVER: &str = "MERCS_TEXTURES";

/// **Whether the actors take their remade albedo**: the remade textures
/// chosen (`MERCS_TEXTURES=remade`) and [`ACTORS_LEVER`] explicitly `remade` or `on`. Read at
/// the device's bring-up (the shader) and when a mission's images go up.
#[must_use]
pub fn chosen() -> bool {
    textures_word(std::env::var(TEXTURES_LEVER).ok().as_deref())
        && actors_word(std::env::var(ACTORS_LEVER).ok().as_deref())
}

/// The remade textures lever's word: `remade` (or `enhanced`, `on`) asks
/// for them; anything else, or nothing, draws the originals.
#[must_use]
pub fn textures_word(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("remade" | "enhanced" | "on")
    )
}

/// Missing or unknown values preserve originals, including shared world keys.
#[must_use]
pub fn actors_word(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("remade" | "on")
    )
}

/// One albedo that arrived for the images `images` of the mission `epoch`,
/// its bind group made and its bytes on the device counted.
struct Arrival {
    epoch: u64,
    key: TextureKey,
    images: Vec<usize>,
    group: wgpu::BindGroup,
    bytes: u64,
}

static ARRIVALS: Mutex<Vec<Arrival>> = Mutex::new(Vec::new());
/// The epoch the device expects arrivals for; zero for none.
static EXPECTED: AtomicU64 = AtomicU64::new(0);
static LAST_EPOCH: AtomicU64 = AtomicU64::new(0);

/// Whether albedos for `epoch` are still wanted: false once the device that
/// expected them dropped them or took another mission's images.
#[must_use]
pub fn wanted(epoch: u64) -> bool {
    epoch != 0 && EXPECTED.load(Ordering::SeqCst) == epoch
}

/// **Hand the device expecting `epoch` an albedo** for the images it
/// dresses, its group made by [`Uploader`]. False, and nothing queued, when
/// no device expects that epoch any more.
pub fn arrive(epoch: u64, key: TextureKey, images: Vec<usize>, made: Made) -> bool {
    if !wanted(epoch) {
        return false;
    }
    ARRIVALS
        .lock()
        .map(|mut held| {
            held.push(Arrival {
                epoch,
                key,
                images,
                group: made.group,
                bytes: made.bytes,
            });
        })
        .is_ok()
}

fn next_arrival(epoch: u64) -> Option<Arrival> {
    let mut held = ARRIVALS.lock().ok()?;
    let current = EXPECTED.load(Ordering::SeqCst);
    held.retain(|a| a.epoch == epoch || a.epoch == current);
    let at = held.iter().position(|a| a.epoch == epoch)?;
    Some(held.remove(at))
}

/// **An albedo on the device and the stage's group for it**: its levels'
/// texture beside the remade sampler, and the bytes they hold (zero where
/// the albedo is the world material's, already counted there).
pub struct Made {
    group: wgpu::BindGroup,
    bytes: u64,
}

/// **What puts an albedo on the device from another thread**: the device,
/// its queue, the stage's image layout, the remade sampler and the look the
/// images go up in.
#[derive(Clone)]
pub struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    look: Look,
}

impl Uploader {
    /// `albedo` on the device with its levels (made here when it has none,
    /// a `keyed` one's colour weighted by its alpha), in the look's colour
    /// format, and its group.
    #[must_use]
    pub fn upload(&self, albedo: &Map, keyed: bool) -> Made {
        let (levels, bytes) = if albedo.levels > 1 {
            (albedo.levels, std::borrow::Cow::Borrowed(&albedo.rgba))
        } else {
            let (levels, chain) =
                image_look::mip_chain(albedo.width, albedo.height, &albedo.rgba, true, keyed);
            (levels, std::borrow::Cow::Owned(chain))
        };
        let texture = image_look::upload(
            &self.device,
            &self.queue,
            albedo.width,
            albedo.height,
            levels,
            self.look.format(),
            &bytes,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // **Its staging copy let go now**: the bytes wait in a staging
        // buffer until a submission carries them and the device is polled,
        // and a mission's albedos staged at once held about 1.3 GB more of
        // the machine's commit at their peak (measured on `sig2scn1`).
        self.queue.submit([]);
        if let Err(error) =
            super::gpu_wait::poll_wait(&self.device, "putting an actor's remade albedo up")
        {
            println!("renderer: actors: the device did not finish an upload: {error}");
        }
        Made {
            group: self.group(&view),
            bytes: bytes.len() as u64,
        }
    }

    /// The group for an albedo already on the device: the world material's
    /// own (`world_materials::Uploaded::albedo`), shared, so it costs no
    /// memory twice.
    #[must_use]
    pub fn share(&self, view: &wgpu::TextureView) -> Made {
        Made {
            group: self.group(view),
            bytes: 0,
        }
    }

    fn group(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        super::Gpu::bind_image(&self.device, &self.layout, Some(&self.sampler), view)
    }
}

/// The sampler a remade albedo is bound beside: trilinear with up to
/// sixteen anisotropic taps, wrapping, as the world's materials take theirs.
fn remade_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("stage albedo"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: image_look::ANISOTROPY,
        ..wgpu::SamplerDescriptor::default()
    })
}

/// **What the stage holds of the remade albedos**: a group by image index
/// where one is bound, the epoch it takes arrivals for, and what it bound.
#[derive(Default)]
pub struct Held {
    by_image: Vec<Option<wgpu::BindGroup>>,
    epoch: u64,
    dressed: usize,
    bytes: u64,
    /// The originals drawn for now, the albedos kept: a review's other half.
    hidden: bool,
    /// **Frames drawn from their strokes** (P12, [`super::stage_strokes`]):
    /// sol1's billboard, its own pipelines and a group a frame.
    pub(super) strokes: Option<super::stage_strokes::Bound>,
}

impl Held {
    /// The remade group the stage binds for `image`, where it has one.
    #[must_use]
    pub fn group(&self, image: u32) -> Option<&wgpu::BindGroup> {
        if self.hidden {
            return None;
        }
        self.by_image.get(image as usize).and_then(Option::as_ref)
    }

    /// The pipeline and group the stage draws `image` with under `key`
    /// where it is a frame drawn from its strokes (P12).
    pub(super) fn drawn(
        &self,
        image: u32,
        key: &super::PipelineKey,
    ) -> Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)> {
        if self.hidden {
            return None;
        }
        self.strokes.as_ref()?.drawn(image, key)
    }

    fn bind(&mut self, images: &[usize], group: &wgpu::BindGroup, bytes: u64) -> usize {
        let mut bound = 0;
        for &image in images {
            if self.by_image.len() <= image {
                self.by_image.resize(image + 1, None);
            }
            self.by_image[image] = Some(group.clone());
            bound += 1;
        }
        self.dressed += 1;
        self.bytes += bytes;
        bound
    }
}

/// **A device gone ends its arrivals**: the thread making them stops and
/// the queued ones, which hold the device, are let go.
impl Drop for Held {
    fn drop(&mut self) {
        if self.epoch != 0
            && EXPECTED
                .compare_exchange(self.epoch, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            && let Ok(mut held) = ARRIVALS.lock()
        {
            held.retain(|a| a.epoch != self.epoch);
        }
    }
}

impl Hardware {
    /// Whether the stage can take a remade albedo: under the linear filter,
    /// with the gradient fetch the device was brought up with.
    #[must_use]
    pub fn stage_takes_albedo(&self) -> bool {
        self.gpu.look.filter != TextureFilter::Nearest && self.gpu.look.stage_levels
    }

    /// **Whether the stage can take a world face's remade frame** (P11,
    /// `resident_world::stage_world`): under the linear filter, with the
    /// gradient fetch, which the device has either for the actors' albedo
    /// or because its images carry their levels (the mips, on by default):
    /// both fill the device's shader with the same fetch
    /// (`image_look::Look::device_shader`), so a remade frame bound beside
    /// its own sampler is sampled by its levels with no other change.
    #[must_use]
    pub fn stage_takes_world_albedo(&self) -> bool {
        self.gpu.look.filter != TextureFilter::Nearest
            && (self.gpu.look.stage_levels || self.gpu.look.mipmapped())
    }

    /// **The stage takes albedos as they arrive**, the ones bound so far let
    /// go: the epoch they carry. Any earlier device's are dropped.
    pub fn expect_stage_albedo(&mut self) -> u64 {
        // The billboard's strokes (P12) are this mission's, bound before.
        let strokes = self.stage_albedo.strokes.take();
        self.stage_albedo = Held::default();
        self.stage_albedo.strokes = strokes;
        let epoch = LAST_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
        EXPECTED.store(epoch, Ordering::SeqCst);
        if let Ok(mut held) = ARRIVALS.lock() {
            held.clear();
        }
        self.stage_albedo.epoch = epoch;
        epoch
    }

    /// What puts albedos on this device from another thread.
    #[must_use]
    pub fn stage_albedo_uploader(&self) -> Uploader {
        Uploader {
            device: self.gpu.device.clone(),
            queue: self.gpu.queue.clone(),
            layout: self.gpu.image_layout.clone(),
            sampler: remade_sampler(&self.gpu.device),
            look: self.gpu.look,
        }
    }

    /// **Bind `made` for the stage's `images` now**, not as an arrival: what
    /// the self-tests' wait (`MERCS_TEXTURES_WAIT`) does.
    pub fn dress_stage_now(&mut self, images: &[usize], made: Made) {
        self.stage_albedo.bind(images, &made.group, made.bytes);
    }

    /// **Draw the stage's originals** (`false`) or its remade albedos again,
    /// keeping them: the actors review's two halves from one device.
    pub fn show_stage_albedo(&mut self, shown: bool) {
        self.stage_albedo.hidden = !shown;
    }

    /// The stage's remade albedos: how many bound, and their MiB.
    #[must_use]
    pub fn stage_albedo_held(&self) -> (usize, u64) {
        (self.stage_albedo.dressed, self.stage_albedo.bytes >> 20)
    }

    /// **Bind one albedo that arrived**, once a frame at its first pass.
    /// Prints what it bound.
    pub(super) fn dress_stage(&mut self) {
        if self.passes != 0 || self.stage_albedo.epoch == 0 {
            return;
        }
        let Some(arrival) = next_arrival(self.stage_albedo.epoch) else {
            return;
        };
        let bound = self
            .stage_albedo
            .bind(&arrival.images, &arrival.group, arrival.bytes);
        println!(
            "renderer: actors: key {} dressed {bound} of the stage's image{} as it arrived; {} albedos, {} MiB",
            arrival.key.short(),
            if bound == 1 { "" } else { "s" },
            self.stage_albedo.dressed,
            self.stage_albedo.bytes >> 20
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::world::{Chunk, Upload, WorldFan};
    use super::*;
    use mercs_render::device::{Device, ResidentWorldDraw, ResidentWorldFrame};
    use mercs_render::math::{Mat4, Vec3};
    use mercs_render::raster::{DrawStats, Face, Lighting, Reach};
    use mercs_render::submit::Stage;
    use mercs_render::texture::{SkyAnimation, Texture};

    #[test]
    fn the_actors_remake_requires_explicit_diagnostic_opt_in() {
        assert!(!actors_word(None));
        assert!(actors_word(Some("on")));
        assert!(!actors_word(Some("")));
        assert!(actors_word(Some(" Remade ")));
        assert!(!actors_word(Some("typo")));
        assert!(!actors_word(Some("off")));
        assert!(!actors_word(Some(" Off ")));
        assert!(!actors_word(Some("original")));
        assert!(!actors_word(Some("0")));
        assert!(textures_word(Some("remade")));
        assert!(!textures_word(None));
        assert!(!textures_word(Some("original")));
    }

    /// The nearest fetch takes no levels: Classic's look is never the
    /// gradient variant, whatever the lever says.
    #[test]
    fn only_the_linear_filter_samples_the_stage_by_its_levels() {
        let linear = Look::plain(TextureFilter::Linear).with_stage_levels(true);
        assert!(linear.stage_levels && linear.device_enhanced());
        assert!(!linear.enhanced(), "the GPU world's shader does not move");
        assert!(linear.device_shader().contains("const MIPS: bool = true;"));
        assert_eq!(
            linear.world_shader(false),
            Look::plain(TextureFilter::Linear).world_shader(false)
        );
        let nearest = Look::plain(TextureFilter::Nearest).with_stage_levels(true);
        assert!(!nearest.stage_levels);
        assert_eq!(
            nearest.device_shader(),
            Look::plain(TextureFilter::Nearest).device_shader()
        );
    }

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

    const SIZE: (u32, u32) = (320, 180);
    const BACKGROUND: [u8; 4] = [255, 0, 255, 255];

    /// A checker of two colours, `side` texels a side in `cell`-texel
    /// squares, as RGBA bytes.
    fn checker_bytes(side: u32, cell: u32, a: [u8; 3], b: [u8; 3]) -> Vec<u8> {
        (0..side * side)
            .flat_map(|i| {
                let (x, y) = (i % side / cell, i / side / cell);
                let c = if (x + y) % 2 == 0 { a } else { b };
                [c[0], c[1], c[2], 255]
            })
            .collect()
    }

    fn checker(side: u16, cell: u16, a: [u8; 3], b: [u8; 3]) -> Texture {
        let bytes = checker_bytes(u32::from(side), u32::from(cell), a, b);
        Texture {
            width: side,
            height: side,
            mode_word: 0,
            texels: bytes.chunks(4).map(|t| [t[0], t[1], t[2], t[3]]).collect(),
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

    /// A long strip of ground below the eye running away from it, its 64
    /// texel image tiled two hundred times along it.
    fn ground() -> Face {
        quad(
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
        )
    }

    const DOWN_THE_STRIP: Vec3 = Vec3 {
        x: 0.0,
        y: -0.05,
        z: -1.0,
    };

    /// The frame `face` draws through the stage, or through the GPU world
    /// (`gpu_world`), under `look`, image 0 the first of `images`; with
    /// `albedo` bound for image 0 on the stage and shown or not.
    fn draw(
        look: Look,
        face: Face,
        images: &[Texture],
        albedo: Option<&Map>,
        shown: bool,
        gpu_world: bool,
    ) -> Vec<[u8; 4]> {
        let forward = DOWN_THE_STRIP.normalised();
        let projection = Mat4::perspective(1.0, SIZE.0 as f32 / SIZE.1 as f32, 1.0, 100_000.0);
        let view = projection.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            forward,
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let lighting = Lighting::default();
        image_look::with_look(look, || {
            let mut device =
                Hardware::headless_filtered(SIZE.0, SIZE.1, look.filter).expect("an adapter");
            device.upload_images(images);
            if let Some(albedo) = albedo {
                let made = device.stage_albedo_uploader().upload(albedo, false);
                device.dress_stage_now(&[0], made);
                device.show_stage_albedo(shown);
            }
            if gpu_world {
                let keys = vec![None; images.len()];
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
                        view_projection: view,
                        eye: Vec3::new(0.0, 0.0, 0.0),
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
            } else {
                assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
                Stage::new(&mut device, SIZE).faces(
                    &mut DrawStats::default(),
                    view,
                    &[face],
                    lighting,
                    images,
                    SkyAnimation::STILL,
                    Reach {
                        far: f32::INFINITY,
                        fog: None,
                        eye: Some(Vec3::new(0.0, 0.0, 0.0)),
                    },
                );
            }
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        })
    }

    fn covered(frame: &[[u8; 4]]) -> Vec<usize> {
        (0..frame.len())
            .filter(|&i| frame[i][..3] != BACKGROUND[..3])
            .collect()
    }

    /// The far pixels (the upper part of the strip) and how many of them
    /// stand more than 40 levels from a black and white checker's mean in
    /// linear light, 188.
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

    /// **A remade albedo is the stage's alone, sampled by its levels**: the
    /// stage draws image 0 from it (a one-texel checker at 256, its far
    /// texels the checker's mean, not black or white), draws the original
    /// again when it is hidden, and the GPU world, which binds the original
    /// or its material and never this, draws the original whatever is
    /// bound for the stage.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_remade_albedo_is_the_stages_alone_and_sampled_by_its_levels() {
        // the_gradient_fetch_draws_a_one_level_original_as_today
        // **The gradient fetch draws an original as the level fetch does**:
        // with the stage sampling by its levels (the option on) and an image
        // that has one level, the frame is the plain linear filter's to the
        // pixel, on a strip whose far texels are minified many times over.
        {
            let _watchdog = watchdog("the_gradient_fetch_draws_a_one_level_original_as_today");
            let image = checker(64, 1, [0, 0, 0], [255, 255, 255]);
            let images = std::slice::from_ref(&image);
            let plain = Look::plain(TextureFilter::Linear);
            let today = draw(plain, ground(), images, None, true, false);
            let levels = draw(
                plain.with_stage_levels(true),
                ground(),
                images,
                None,
                true,
                false,
            );
            assert!(
                covered(&today).len() > 10_000,
                "the_gradient_fetch_draws_a_one_level_original_as_today"
            );
            let differ = |other: &[[u8; 4]]| {
                today
                    .iter()
                    .zip(other)
                    .filter(|(a, b)| a[..3] != b[..3])
                    .count()
            };
            assert_eq!(
                differ(&levels),
                0,
                "the_gradient_fetch_draws_a_one_level_original_as_today: pixels moved"
            );
            // The control: the mips lever gives the original levels, and the
            // same frame must then differ.
            let mipped = draw(
                Look::choose(TextureFilter::Linear, Some("on"), None),
                ground(),
                images,
                None,
                true,
                false,
            );
            assert!(
                differ(&mipped) > 1_000,
                "the_gradient_fetch_draws_a_one_level_original_as_today: the control did not move"
            );
        }
        let _watchdog = watchdog("a_remade_albedo_is_the_stages_alone_and_sampled_by_its_levels");
        let image = checker(64, 64, [200, 40, 40], [200, 40, 40]);
        let images = std::slice::from_ref(&image);
        let albedo = Map::square(256, checker_bytes(256, 1, [0, 0, 0], [255, 255, 255]));
        let look = Look::plain(TextureFilter::Linear).with_stage_levels(true);
        let original = draw(look, ground(), images, None, true, false);
        let remade = draw(look, ground(), images, Some(&albedo), true, false);
        let hidden = draw(look, ground(), images, Some(&albedo), false, false);
        let world = draw(look, ground(), images, None, true, true);
        let world_dressed = draw(look, ground(), images, Some(&albedo), true, true);
        let cover = covered(&original);
        assert!(cover.len() > 10_000);
        // The original is red; the remade checker is grey to white to black.
        let reddish = |frame: &[[u8; 4]]| {
            cover
                .iter()
                .filter(|&&i| frame[i][0] > frame[i][1].saturating_add(60))
                .count()
        };
        assert!(reddish(&original) * 10 > cover.len() * 9);
        assert_eq!(reddish(&remade), 0, "the stage draws the remade albedo");
        assert_eq!(hidden, original, "hidden, the stage draws the original");
        assert_eq!(world_dressed, world, "the GPU world never takes it");
        let (off, far) = far_aliased(&remade);
        println!("{off} of {far} far pixels off the checker's mean");
        assert!(far > 2_000, "{far}");
        assert!(off * 50 < far, "the levels: {off} of {far} off the mean");
    }
}
