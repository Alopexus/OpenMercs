//! **A helicopter's rotor disc, drawn** (wave 5, V11; the owner's note 1 of
//! stage 6, "Helicopter blades not currently showing, just a grey circle",
//! and his answer after the stage 7 research: "The rotor under classic can be
//! the 8-bit original path. For enhanced I think we can replace it with
//! something new and modern.").
//!
//! **What the originals draw.** A rotor is a flat disc of class 2 faces, word
//! `0x2447`: two seven-sided faces of opposite windings, about 2,400 units
//! across, whose texels map one whole 64×64 image (`AA1BLADE`..`AA4BLADE` on
//! `AIRCRFTA` and `AIRCRFTE`-`H`; `AB1BLADE`..`AB4BLADE`, a twelve-face fan,
//! on `AIRCRFTB`, `X`, `Y`, `Z`). Class 2's channel names registry id
//! `0x147`, which 68 of the 71 map libraries bind to the nine-frame blur
//! `A9HELE01`-`09` (period 45 ticks, the default). **The 8-bit build** draws
//! it: its dispatcher's class 2 arm (`0x1003D125`, gated on the textures-on
//! flag like 5, 6 and 7) hands the texture submitter `0x10001090` the channel,
//! which adds the `0x100` bias and shows the id's current frame (the
//! identifier record `0x101DD600`, the frame-set array `0x101BD600`).
//! **The 16-bit build** draws nothing: its dispatcher `0x10053040` has no class
//! 2 arm and the face falls through to the exit `0x100536EE`. This client drew
//! it as an opaque flat disc in the actors' fallback colour, neither build's
//! picture (`mercs_assets::face_images::Unbound::NeverDrawn`, then the flat
//! fallback of `mercs_app::world::bind_face`).
//!
//! **What this draws**, on every class 2 face of a chassis model (an actor's;
//! the world's class 2 faces are left as they were, see the report), by the
//! flight's [`Rotor`]:
//! - [`Rotor::Flipbook`], Classic's: the 8-bit build's path. The face binds the
//!   frame of its biased channel that the mission's registry clock is on
//!   ([`mercs_formats::image_registry::RegistryClock::shown_frame`]). **The
//!   8-bit build keys it with no blend and no depth buffer** (ADR 0150): its
//!   software rasteriser sorts each root list's faces far to near
//!   (`0x1003F6B0`, comparator `0x1003F490`, drawn by `0x1003F974`) and skips
//!   the write of a key texel `0xFF` (`0x1005A7A8`), so what is behind the
//!   disc shows through its clear texels and what is nearer draws over it.
//!   This client draws the frame through the alpha path as any mode-nonzero
//!   image is (blended, filtered) against a depth buffer, which is why the
//!   disc's depth is its own question: see [`DiscDepth`]. Where the mission
//!   binds no frame to the channel the face is left out, as the textured
//!   submitter rejects a failed lookup without drawing.
//! - [`Rotor::Spun`], Enhanced's: the disc spun about its hub at
//!   [`SPIN_DEGREES_PER_TICK`], textured with a generated image of four
//!   motion-blurred blades over a faint disc ([`spun_blades_at`]). **A wreck's
//!   rotor spins down** (V12; the owner's Q6 of stage 7: "on a wreck they
//!   should spin down from speed to standing still over several seconds"):
//!   from the tick its craft died it slows evenly to still over
//!   [`SPIN_DOWN_LEVER`]'s seconds ([`DEFAULT_SPIN_DOWN_SECONDS`]), so its
//!   angle eases out, and its blur shortens through [`SPIN_LEVELS`] images
//!   to the crisp blades it then stands on. `0` stops it at once, unturned,
//!   as V11 drew a wreck.
//!
//! **Classic's flipbook keeps cycling on a wreck**, as the 8-bit build's
//! does: its registry pass (`0x10001280`, called once an update from
//! `0x10033E73`) advances every identifier from the mission's clock
//! (`[0x100836AC]`) whatever draws it, and the class 2 arm reads the frame
//! the identifier is on, so nothing of the craft's own state reaches it.
//! - [`Rotor::Blur`]: the archive's nine frames redrawn at four times their
//!   resolution ([`remade_frame`]), cycling every [`BLUR_PERIOD_TICKS`].
//!
//! **Never the flat grey disc.** Drawing only: the disc has no collider.

use std::borrow::Cow;
use std::collections::HashMap;

use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::face_images::ImageBindings;
use mercs_campaign::ruleset::Rotor;
use mercs_formats::image_registry::RegistryClock;
use mercs_formats::poly::{SurfaceClass, SurfaceWord};
use mercs_render::math::Vec3;
use mercs_render::raster::Face;
use mercs_render::texture::Texture;

/// **The disc's depth lever** (ADR 0150), both presets: what a rotor disc
/// leaves in the depth buffer for what is drawn after it (the water, the
/// plumes, the beams, the sprites, the trails). See [`DiscDepth`].
pub const DEPTH_LEVER: &str = "MERCS_ROTOR_DEPTH";

/// **The texel alpha from which a rotor disc's texel writes the depth**
/// under [`DiscDepth::Blades`] (ADR 0150); defined beside the stage, which
/// the hardware device's prebuilt pipelines read too.
pub use mercs_render::submit::ROTOR_BLADE_FLOOR as BLADE_FLOOR;

/// **What a rotor disc writes to the depth** ([`DEPTH_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiscDepth {
    /// The default: every texel not wholly clear is drawn and tested, and
    /// only those at least [`BLADE_FLOOR`] opaque write the depth, so the
    /// blades hide what is behind them and the clear and faint disc hides
    /// nothing; what is nearer draws over the whole disc. The 8-bit build's
    /// picture: it sorts its faces far to near with no depth buffer, so what
    /// is behind the disc shows through its clear texels and its drawn
    /// texels cover it.
    #[default]
    Blades,
    /// `unwritten` (or `none`): no texel of the disc writes the depth, so
    /// even the blades leave what is drawn after them behind them seen.
    Unwritten,
    /// `written` (or `old`): every drawn texel writes the depth, as before
    /// ADR 0150, so whatever is drawn after the disc behind it is hidden
    /// even where the disc is faint.
    Written,
}

/// [`DEPTH_LEVER`]'s choice.
#[must_use]
pub fn disc_depth() -> DiscDepth {
    disc_depth_of(std::env::var(DEPTH_LEVER).ok().as_deref())
}

/// [`disc_depth`] for the lever's value: `written`/`old`, `unwritten`/`none`,
/// anything else (or unset) [`DiscDepth::Blades`].
#[must_use]
fn disc_depth_of(value: Option<&str>) -> DiscDepth {
    let Some(v) = value.map(str::trim) else {
        return DiscDepth::Blades;
    };
    if v.eq_ignore_ascii_case("written") || v.eq_ignore_ascii_case("old") {
        DiscDepth::Written
    } else if v.eq_ignore_ascii_case("unwritten") || v.eq_ignore_ascii_case("none") {
        DiscDepth::Unwritten
    } else {
        DiscDepth::Blades
    }
}

/// The rotor's lever: `flipbook` (or `classic`, `8bit`), `spun` (or
/// `modern`, `blades`) or `blur` (or `remade`), against the flight's column.
pub const LEVER: &str = "MERCS_ROTOR";

/// The spun rotor's rate: two turns a second, 720 degrees over the 181
/// ticks of a second. Fast enough to read as a rotor, slow enough that a
/// blade advances less than half its spacing a frame at 60 frames a second,
/// so it never appears to turn backwards.
pub const SPIN_DEGREES_PER_TICK: f32 = 720.0 / 181.0;

/// The spin-down's lever: the seconds a wreck's spun rotor takes to stand
/// still (`0` for at once).
pub const SPIN_DOWN_LEVER: &str = "MERCS_ROTOR_SPIN_DOWN";

/// The spin-down's time, the coordinator's pick of the owner's "several
/// seconds".
pub const DEFAULT_SPIN_DOWN_SECONDS: f32 = 5.0;

/// The spun rotor's images, from the full blur to the still blades: the
/// blur a slowing rotor shows is the one nearest its speed.
pub const SPIN_LEVELS: usize = 8;

/// The ticks of a second.
const TICKS_PER_SECOND: f32 = 181.0;

/// The spin-down in ticks: [`SPIN_DOWN_LEVER`]'s seconds, or
/// [`DEFAULT_SPIN_DOWN_SECONDS`].
#[must_use]
pub fn spin_down_ticks() -> i32 {
    spin_down_ticks_of(std::env::var(SPIN_DOWN_LEVER).ok().as_deref())
}

/// [`spin_down_ticks`] for the lever's value.
#[must_use]
fn spin_down_ticks_of(value: Option<&str>) -> i32 {
    let seconds = value
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|s| s.is_finite() && *s >= 0.0)
        .unwrap_or(DEFAULT_SPIN_DOWN_SECONDS);
    (seconds.min(600.0) * TICKS_PER_SECOND).round() as i32
}

/// **A rotor spinning down**, `since` ticks after its craft died, over
/// `ticks`: its angle past the one it died at, in degrees, and its speed as a
/// fraction of the flying rate. The speed falls evenly to 0, so the angle
/// eases out to half the flying rate's turn over the time, where it stays.
#[must_use]
pub fn spin_down(since: i32, ticks: i32) -> (f32, f32) {
    if ticks <= 0 {
        return (0.0, 0.0);
    }
    #[allow(clippy::cast_precision_loss)]
    let total = ticks as f32;
    #[allow(clippy::cast_precision_loss)]
    let tau = (since.max(0) as f32).min(total);
    let degrees = SPIN_DEGREES_PER_TICK * (tau - tau * tau / (2.0 * total));
    (degrees, 1.0 - tau / total)
}

/// The angle a flying rotor shows on `tick`, in degrees: kept under a
/// thousand turns (181,000 ticks is exactly 2,000 of them) so the float
/// keeps its precision.
#[must_use]
pub fn flying_degrees(tick: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let wrapped = (tick.max(0) % 181_000) as f32;
    wrapped * SPIN_DEGREES_PER_TICK
}

/// The image of `levels` (the spin images, full blur first) for a rotor
/// turning at `speed` of the flying rate.
#[must_use]
pub fn level_image(levels: &[usize], speed: f32) -> Option<usize> {
    let last = levels.len().checked_sub(1)?;
    #[allow(clippy::cast_precision_loss)]
    let step = ((1.0 - speed.clamp(0.0, 1.0)) * last as f32).round() as usize;
    levels.get(step.min(last)).copied()
}

/// The remade blur's period: 18 ticks a frame, the period the libraries'
/// record after the binding gives id 0 (probably meant for `0x147`, a
/// hypothesis of the stage 7 research), so the nine frames turn in 0.9 s.
pub const BLUR_PERIOD_TICKS: i32 = 18;

/// The side of a generated or remade rotor image: four times the archive's
/// 64, so the authored texels are scaled by [`TEXEL_SCALE`].
pub const IMAGE_SIDE: u16 = 256;

/// The archive's rotor images are 64 texels across.
const AUTHORED_SIDE: f32 = 64.0;

/// What a generated image's texels are scaled by from the authored 64.
pub const TEXEL_SCALE: f32 = IMAGE_SIDE as f32 / AUTHORED_SIDE;

/// A mode word that keys and blends, as the archive's `A9HELE` (mode 3).
const KEYED_MODE: u16 = 3;

/// What a wreck's drawn chassis key ends with (`wreck_key` in `main.rs`
/// builds every one from it), so the spun look knows a wreck's blades.
pub const WRECK_SUFFIX: &str = "@wreck";

/// `MERCS_ROTOR`'s words.
#[must_use]
pub fn lever_rotor(value: &str) -> Option<Rotor> {
    match value.trim().to_ascii_lowercase().as_str() {
        "flipbook" | "classic" | "8bit" | "8-bit" => Some(Rotor::Flipbook),
        "spun" | "modern" | "blades" => Some(Rotor::Spun),
        "blur" | "remade" => Some(Rotor::Blur),
        _ => None,
    }
}

/// One class 2 face of a chassis model.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RotorFace {
    /// Its index in the model's face list (and every face list bound from it).
    index: usize,
    /// The registry id its channel names, biased.
    channel: u16,
    /// The hub: the mean of every class 2 corner of its part, model space.
    hub: Vec3,
    /// The disc's axis, unit, pointing up.
    axis: Vec3,
    /// `1.0` or `-1.0`: the way the geometry turns so that the image's blades
    /// lead with their sharp edge (the sign of the texel map's orientation
    /// about the axis).
    turn: f32,
}

/// Every rotor this mission draws, bound once at load.
#[derive(Debug, Clone, Default)]
pub struct Rotors {
    look: Option<Rotor>,
    /// Per drawn chassis key (a wreck's included), its class 2 faces.
    faces: HashMap<String, Vec<RotorFace>>,
    /// Per biased channel, its frames' indices into the world's images.
    frames: HashMap<u16, Vec<usize>>,
    /// The spun look's images, [`SPIN_LEVELS`] of them from the full blur to
    /// the still blades a wreck stands on; empty until a rotor needs them.
    spun: Vec<usize>,
    /// The remade blur's frames, per biased channel.
    blur: HashMap<u16, Vec<usize>>,
    /// The tick each actor carrying a rotor was first seen destroyed
    /// ([`Self::note_deaths`]), by actor index.
    deaths: HashMap<usize, i32>,
    /// The spin-down's ticks ([`spin_down_ticks`]).
    spin_down: i32,
    /// What the discs write to the depth ([`disc_depth`]).
    depth: DiscDepth,
}

/// What [`Rotors::bind`] found, for the load log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Census {
    /// Class 2 faces over every chassis model, wrecks included.
    pub faces: usize,
    /// The chassis keys that carry them.
    pub chassis: Vec<String>,
    /// The words they carry, with their counts.
    pub words: Vec<(u16, usize)>,
    /// Faces left out: no frame bound to their channel (flipbook, blur).
    pub left_out: usize,
}

impl Rotors {
    /// **Bind every chassis model's class 2 faces** for `look`, editing the
    /// bound faces in place (`faces`, parallel to each model's) and adding
    /// any image the look makes to `images`. A face this look cannot draw is
    /// given no corners, so nothing draws it; none is left flat.
    pub fn bind(
        look: Rotor,
        models: &HashMap<String, ChassisModel>,
        faces: &mut HashMap<String, Vec<Face>>,
        bindings: &ImageBindings,
        image_index: &[Option<usize>],
        images: &mut Vec<Texture>,
    ) -> (Self, Census) {
        let mut rotors = Self {
            look: Some(look),
            spin_down: spin_down_ticks(),
            depth: disc_depth(),
            ..Self::default()
        };
        let mut census = Census::default();
        let mut words: HashMap<u16, usize> = HashMap::new();
        let mut names: Vec<&String> = models.keys().collect();
        names.sort();
        for name in names {
            let model = &models[name];
            let Some(bound) = faces.get(name) else {
                continue;
            };
            let found = rotor_faces(model, bound);
            if found.is_empty() {
                continue;
            }
            for face in &found {
                *words
                    .entry(model.faces[face.index].surface_word)
                    .or_default() += 1;
            }
            census.faces += found.len();
            census.chassis.push(name.clone());
            rotors.faces.insert(name.clone(), found);
        }
        let mut words: Vec<(u16, usize)> = words.into_iter().collect();
        words.sort_unstable();
        census.words = words;
        let channels: std::collections::BTreeSet<u16> = rotors
            .faces
            .values()
            .flatten()
            .map(|face| face.channel)
            .collect();
        for &channel in &channels {
            let frames: Vec<usize> = (0..bindings.frame_count(channel))
                .map_while(|frame| {
                    bindings
                        .resolve_frame(channel, frame)
                        .ok()
                        .and_then(|slot| image_index.get(slot).copied().flatten())
                })
                .collect();
            if !frames.is_empty() {
                rotors.frames.insert(channel, frames);
            }
        }
        match look {
            Rotor::Flipbook => {}
            Rotor::Spun => {
                if !rotors.faces.is_empty() {
                    rotors.spun_levels(images);
                }
            }
            Rotor::Blur => {
                for (&channel, frames) in &rotors.frames {
                    let mut remade = Vec::with_capacity(frames.len());
                    for &frame in frames {
                        let Some(source) = images.get(frame) else {
                            continue;
                        };
                        let image = remade_frame(source, IMAGE_SIDE);
                        remade.push(images.len());
                        images.push(image);
                    }
                    rotors.blur.insert(channel, remade);
                }
            }
        }
        // **Each disc's hub on the centre of what it draws** (E8, both
        // presets): the blur's own centre for the flipbook and the remade
        // blur, the spun blades' middle for the spun look.
        let centring = centring_wanted();
        let centres: HashMap<u16, [f32; 2]> = rotors
            .frames
            .iter()
            .filter_map(|(&channel, frames)| Some((channel, blur_centre(images, frames)?)))
            .collect();
        let mut centred = 0usize;
        // Each bound face as this look starts it.
        for (name, found) in &rotors.faces {
            let Some(bound) = faces.get_mut(name) else {
                continue;
            };
            for rotor in found {
                let face = &mut bound[rotor.index];
                let first = match look {
                    Rotor::Flipbook => rotors.frames.get(&rotor.channel).map(|f| f[0]),
                    // Still, as a thrown part draws it; [`Self::drawn`]
                    // spins a living craft's.
                    Rotor::Spun => rotors.spun.last().copied(),
                    Rotor::Blur => rotors
                        .blur
                        .get(&rotor.channel)
                        .and_then(|f| f.first().copied()),
                };
                match first {
                    Some(image) => {
                        face.image = Some(image);
                        let target = match look {
                            Rotor::Spun => Some(SPUN_CENTRE),
                            Rotor::Flipbook | Rotor::Blur => centres.get(&rotor.channel).copied(),
                        };
                        if centring
                            && let Some(target) = target
                            && centre_texels(face, rotor.hub, target)
                        {
                            centred += 1;
                        }
                        if look != Rotor::Flipbook {
                            for texel in face.texels.iter_mut().take(face.corners) {
                                texel[0] *= TEXEL_SCALE;
                                texel[1] *= TEXEL_SCALE;
                            }
                        }
                    }
                    None => {
                        face.image = None;
                        face.corners = 0;
                        census.left_out += 1;
                    }
                }
            }
        }
        if !rotors.faces.is_empty() {
            println!("{}", centred_line("rotor", centred, census.faces, &centres));
        }
        (rotors, census)
    }

    /// The look bound, if any.
    #[must_use]
    pub fn look(&self) -> Option<Rotor> {
        self.look
    }

    /// The spin-down's ticks this mission draws with.
    #[must_use]
    pub fn spin_down(&self) -> i32 {
        self.spin_down
    }

    /// **The spun look's images**, made and added to `images` the first time
    /// a rotor needs them: [`SPIN_LEVELS`] of them, the full blur first and
    /// the still blades last.
    pub fn spun_levels(&mut self, images: &mut Vec<Texture>) -> Vec<usize> {
        if self.spun.is_empty() {
            let first = images.len();
            for level in 0..SPIN_LEVELS {
                #[allow(clippy::cast_precision_loss)]
                let speed = 1.0 - level as f32 / (SPIN_LEVELS - 1) as f32;
                images.push(spun_blades_at(IMAGE_SIDE, speed));
            }
            self.spun = (first..images.len()).collect();
        }
        self.spun.clone()
    }

    /// **Latch the tick each rotor craft dies on** (V12): called after every
    /// step, it records an AI actor the first update it is seen destroyed,
    /// or falling alive without its engines (`RULE` 153, ADR 0325), so its
    /// spun rotor slows from that tick ([`Self::drawn`]).
    pub fn note_deaths(&mut self, runtime: &mercs_sim::mission_runtime::MissionRuntime) {
        if self.faces.is_empty() {
            return;
        }
        for (slot, actor) in runtime.ai.iter().enumerate() {
            if actor.mech.destroyed || runtime.rotor_runs_down(slot) {
                self.deaths.entry(actor.actor_index).or_insert(runtime.tick);
            }
        }
    }

    /// The tick actor `index` was first seen destroyed, or falling without
    /// its engines, if it has been.
    #[must_use]
    pub fn death_of(&self, index: usize) -> Option<i32> {
        self.deaths.get(&index).copied()
    }

    /// Whether the chassis drawn as `drawn` carries a rotor.
    #[must_use]
    pub fn carries(&self, drawn: &str) -> bool {
        self.faces.contains_key(drawn)
    }

    /// **The images a chassis's rotor disc is drawn with** (ADR 0150),
    /// sorted: the flipbook's frames, the spun blades and the remade blur,
    /// every one of them made or bound for the discs alone.
    #[must_use]
    pub fn images(&self) -> Vec<usize> {
        let mut set: std::collections::BTreeSet<usize> =
            self.frames.values().flatten().copied().collect();
        set.extend(self.spun.iter().copied());
        set.extend(self.blur.values().flatten().copied());
        set.into_iter().collect()
    }

    /// **The images the stage draws without writing the depth but from
    /// [`Self::floor`]** (ADR 0150, `Stage::unwritten`): the chassis's
    /// discs' ([`Self::images`]) and `world`'s (the world's craft's,
    /// [`crate::class2_world::WorldClass2::rotor_images`]), or none under
    /// [`DEPTH_LEVER`]`=written`.
    #[must_use]
    pub fn unwritten(&self, world: &[usize]) -> Vec<usize> {
        if self.depth == DiscDepth::Written {
            return Vec::new();
        }
        let mut images = self.images();
        images.extend_from_slice(world);
        images.sort_unstable();
        images.dedup();
        images
    }

    /// **The alpha from which the [`Self::unwritten`] images still write
    /// the depth** (`Stage::unwritten_floor`): [`BLADE_FLOOR`], or `0` (none
    /// write) under [`DEPTH_LEVER`]`=unwritten`.
    #[must_use]
    pub fn floor(&self) -> u8 {
        match self.depth {
            DiscDepth::Blades => BLADE_FLOOR,
            DiscDepth::Unwritten | DiscDepth::Written => 0,
        }
    }

    /// What the discs write to the depth ([`disc_depth`]).
    #[must_use]
    pub fn depth(&self) -> DiscDepth {
        self.depth
    }

    /// **`bound` as the rotor of the chassis drawn as `drawn` shows on this
    /// tick**: unchanged (borrowed) where it carries no rotor; otherwise a
    /// copy with each rotor face on the frame `clock` is on (flipbook), on
    /// the blur's frame (blur), or turned about its hub (spun). A spun
    /// wreck's rotor, and a falling helicopter's without its engines, slows
    /// from the tick actor `actor` was latched on
    /// ([`Self::note_deaths`]) and then stands still where it stopped; a
    /// wreck's with none latched, or with no spin-down, stands still and
    /// crisp.
    #[must_use]
    pub fn drawn<'a>(
        &self,
        drawn: &str,
        bound: &'a [Face],
        clock: &RegistryClock,
        tick: i32,
        actor: Option<usize>,
    ) -> Cow<'a, [Face]> {
        let (Some(look), Some(found)) = (self.look, self.faces.get(drawn)) else {
            return Cow::Borrowed(bound);
        };
        let mut faces = bound.to_vec();
        let wreck = drawn.ends_with(WRECK_SUFFIX);
        for rotor in found {
            let Some(face) = faces.get_mut(rotor.index) else {
                continue;
            };
            if face.corners < 3 {
                continue;
            }
            match look {
                Rotor::Flipbook => {
                    if let Some(image) = self
                        .frames
                        .get(&rotor.channel)
                        .and_then(|frames| frame_image(frames, clock.shown_frame(rotor.channel)))
                    {
                        face.image = Some(image);
                    }
                }
                Rotor::Blur => {
                    if let Some(frames) = self.blur.get(&rotor.channel)
                        && !frames.is_empty()
                    {
                        let frame = usize::try_from(tick.max(0) / BLUR_PERIOD_TICKS).unwrap_or(0)
                            % frames.len();
                        face.image = Some(frames[frame]);
                    }
                }
                Rotor::Spun => {
                    let (Some(&blurred), Some(&still)) = (self.spun.first(), self.spun.last())
                    else {
                        continue;
                    };
                    let died = actor.and_then(|index| self.death_of(index));
                    if !wreck && died.is_none() {
                        face.image = Some(blurred);
                        let degrees = flying_degrees(tick);
                        turn_face(face, rotor.hub, rotor.axis, rotor.turn * degrees);
                        continue;
                    }
                    face.image = Some(still);
                    // **The spin-down** (V12), from the tick latched.
                    if let Some(died) = died.filter(|_| self.spin_down > 0) {
                        let (past, speed) = spin_down(tick - died, self.spin_down);
                        face.image = level_image(&self.spun, speed).or(Some(still));
                        let degrees = (flying_degrees(died) + past).rem_euclid(360.0);
                        turn_face(face, rotor.hub, rotor.axis, rotor.turn * degrees);
                    }
                }
            }
        }
        Cow::Owned(faces)
    }
}

/// The image the clock's frame names, or the first frame where the clock
/// names none or one past the set.
#[must_use]
pub(crate) fn frame_image(frames: &[usize], frame: Option<usize>) -> Option<usize> {
    frame
        .and_then(|frame| frames.get(frame).copied())
        .or_else(|| frames.first().copied())
}

/// Every class 2 face of `model`, with its part's hub and its disc's axis
/// taken from the bound faces (`bound`, parallel to the model's).
fn rotor_faces(model: &ChassisModel, bound: &[Face]) -> Vec<RotorFace> {
    let mut out = Vec::new();
    for part in &model.part_nodes {
        let indices: Vec<usize> = part
            .faces
            .clone()
            .filter(|&index| {
                model
                    .faces
                    .get(index)
                    .is_some_and(|face| face.class == SurfaceClass::Class2)
                    && bound.get(index).is_some_and(|face| face.corners >= 3)
            })
            .collect();
        if indices.is_empty() {
            continue;
        }
        let mut sum = Vec3::new(0.0, 0.0, 0.0);
        let mut count = 0.0f32;
        let mut normal = Vec3::new(0.0, 0.0, 0.0);
        for &index in &indices {
            let face = &bound[index];
            for corner in &face.positions[..face.corners] {
                sum = Vec3::new(sum.x + corner.x, sum.y + corner.y, sum.z + corner.z);
                count += 1.0;
            }
            let n = face_normal(face);
            // Both windings point the same way up.
            let n = if n.y < 0.0 {
                Vec3::new(-n.x, -n.y, -n.z)
            } else {
                n
            };
            normal = Vec3::new(normal.x + n.x, normal.y + n.y, normal.z + n.z);
        }
        let hub = Vec3::new(sum.x / count, sum.y / count, sum.z / count);
        let axis = normal.normalised();
        let axis = if axis.length() > 0.5 {
            axis
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        for &index in &indices {
            let face = &bound[index];
            let word = model.faces[index].surface_word;
            out.push(RotorFace {
                index,
                channel: SurfaceWord::new(word).biased_channel(),
                hub,
                axis,
                turn: texel_turn(face, axis),
            });
        }
    }
    out
}

/// A face's normal from its first three corners (unnormalised).
pub(crate) fn face_normal(face: &Face) -> Vec3 {
    let [a, b, c] = [face.positions[0], face.positions[1], face.positions[2]];
    b.minus(a).cross(c.minus(a))
}

/// `1.0` where turning the geometry positively about `axis` moves its image
/// towards increasing texel angle (the way [`spun_blades_at`]' blades lead), and
/// `-1.0` where the face's texel map is mirrored about the axis.
pub(crate) fn texel_turn(face: &Face, axis: Vec3) -> f32 {
    let geometric = face_normal(face).dot(axis);
    let [t0, t1, t2] = [face.texels[0], face.texels[1], face.texels[2]];
    let texel = (t1[0] - t0[0]) * (t2[1] - t0[1]) - (t1[1] - t0[1]) * (t2[0] - t0[0]);
    if geometric * texel >= 0.0 { 1.0 } else { -1.0 }
}

/// Turn a face's corners by `degrees` about the line through `hub` along
/// `axis` (unit), right-handed; its texels stay, so its image turns with it.
pub(crate) fn turn_face(face: &mut Face, hub: Vec3, axis: Vec3, degrees: f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    for corner in face.positions.iter_mut().take(face.corners) {
        let v = corner.minus(hub);
        let cross = axis.cross(v);
        let along = axis.dot(v) * (1.0 - cos);
        *corner = Vec3::new(
            hub.x + v.x * cos + cross.x * sin + axis.x * along,
            hub.y + v.y * cos + cross.y * sin + axis.y * along,
            hub.z + v.z * cos + cross.z * sin + axis.z * along,
        );
    }
}

/// `MERCS_ROTOR_CENTRE=authored`: every rotor disc drawn with its authored
/// texels, the blur and the spun blades off its hub as before E8; anything
/// else, or nothing, centres them (wave 5, E8; the owner's Q16 of stage 10).
pub const CENTRE_LEVER: &str = "MERCS_ROTOR_CENTRE";

/// Whether [`CENTRE_LEVER`] leaves the discs centred (the default).
#[must_use]
pub fn centring_wanted() -> bool {
    centring_of(std::env::var(CENTRE_LEVER).ok().as_deref())
}

/// [`centring_wanted`] for the lever's word.
#[must_use]
fn centring_of(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "authored" | "off" | "original" | "0"
        )
    })
}

/// Where the spun blades' hub is in their image, in the authored 64 texels:
/// its middle ([`spun_blades_at`] draws about `side / 2`).
pub const SPUN_CENTRE: [f32; 2] = [AUTHORED_SIDE / 2.0, AUTHORED_SIDE / 2.0];

/// **Where a blur's own centre is**, in the frames' texels: the mean of the
/// frames' opacity-weighted centroids (a texel's centre at `x + 0.5`, as a
/// coordinate lands on it). `A9HELE01`-`09`: `(31.6, 32.5)`. `None` where no
/// frame covers anything.
#[must_use]
pub fn blur_centre(images: &[Texture], frames: &[usize]) -> Option<[f32; 2]> {
    let mut sum = [0.0f64; 2];
    let mut count = 0.0f64;
    for image in frames.iter().filter_map(|&f| images.get(f)) {
        let width = usize::from(image.width).max(1);
        let (mut total, mut x, mut y) = (0.0f64, 0.0f64, 0.0f64);
        for (at, texel) in image.texels.iter().enumerate() {
            let a = f64::from(texel[3]);
            if a <= 0.0 {
                continue;
            }
            total += a;
            #[allow(clippy::cast_precision_loss)]
            {
                x += a * ((at % width) as f64 + 0.5);
                y += a * ((at / width) as f64 + 0.5);
            }
        }
        if total > 0.0 {
            sum[0] += x / total;
            sum[1] += y / total;
            count += 1.0;
        }
    }
    (count > 0.0).then(|| [(sum[0] / count) as f32, (sum[1] / count) as f32])
}

/// **The texel a face's `hub` falls on**: the face's texels fitted, by least
/// squares, as an affine map of its corners laid in its own plane, and read
/// at the hub. `None` for a face with under three corners or a degenerate
/// fit.
#[must_use]
pub fn hub_texel(face: &Face, hub: Vec3) -> Option<[f32; 2]> {
    let n = face.corners;
    if n < 3 {
        return None;
    }
    let corners = &face.positions[..n];
    let normal = face_normal(face).normalised();
    let first = corners[1].minus(corners[0]).normalised();
    let second = normal.cross(first).normalised();
    if first.length() < 0.5 || second.length() < 0.5 {
        return None;
    }
    // Normal equations of t = a x + b y + c over the corners, in f64.
    let mut m = [[0.0f64; 3]; 3];
    let mut r = [[0.0f64; 3]; 2];
    for (corner, texel) in corners.iter().zip(&face.texels[..n]) {
        let d = corner.minus(hub);
        let row = [f64::from(d.dot(first)), f64::from(d.dot(second)), 1.0];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            r[0][i] += row[i] * f64::from(texel[0]);
            r[1][i] += row[i] * f64::from(texel[1]);
        }
    }
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let whole = det(&m);
    if whole.abs() < 1e-9 {
        return None;
    }
    // Cramer's rule for the constant term alone: the texel at the hub.
    let at_hub = |rhs: &[f64; 3]| {
        let mut c = m;
        for i in 0..3 {
            c[i][2] = rhs[i];
        }
        (det(&c) / whole) as f32
    };
    Some([at_hub(&r[0]), at_hub(&r[1])])
}

/// **Move a rotor face's texels so its hub falls on `target`** (wave 5, E8;
/// the owner's Q16 of stage 10, "not quite centrally aligned in classic and
/// enhanced"): every texel moved by the same amount, and `v` scaled about
/// the hub (by under 3 % on the shipped discs) so the face's least `v` is
/// 0, which the keyed images' normaliser (`v` less the polygon's least `v`)
/// then leaves where it is. Its pattern and handedness are kept. Whether it
/// moved: not for a face that is not a disc about the hub (one blade of a
/// fan, as `AB1BLADE`'s, which no scene places), whose hub cannot be read,
/// or whose scale would pass a quarter (no shipped disc's).
pub fn centre_texels(face: &mut Face, hub: Vec3, target: [f32; 2]) -> bool {
    let n = face.corners;
    if n < 3 {
        return false;
    }
    let corners = &face.positions[..n];
    #[allow(clippy::cast_precision_loss)]
    let share = 1.0 / n as f32;
    let mean = corners.iter().fold(Vec3::new(0.0, 0.0, 0.0), |s, c| {
        Vec3::new(s.x + c.x * share, s.y + c.y * share, s.z + c.z * share)
    });
    let radius = corners
        .iter()
        .map(|c| c.minus(hub).length())
        .fold(0.0f32, f32::max);
    if mean.minus(hub).length() > 0.1 * radius {
        return false;
    }
    let Some(at) = hub_texel(face, hub) else {
        return false;
    };
    let least = face.texels[..n]
        .iter()
        .map(|t| t[1])
        .fold(f32::INFINITY, f32::min);
    let reach = at[1] - least;
    if reach.is_nan() || reach <= 1.0 {
        return false;
    }
    let scale = target[1] / reach;
    if !(0.75..=1.25).contains(&scale) {
        return false;
    }
    for texel in face.texels.iter_mut().take(n) {
        texel[0] = target[0] + (texel[0] - at[0]);
        texel[1] = target[1] + (texel[1] - at[1]) * scale;
    }
    true
}

/// The load log's line for the discs centred (E8).
#[must_use]
pub fn centred_line(
    what: &str,
    centred: usize,
    faces: usize,
    centres: &HashMap<u16, [f32; 2]>,
) -> String {
    let mut blurs: Vec<String> = centres
        .iter()
        .map(|(channel, [x, y])| format!("{channel:#05x} ({x:.2}, {y:.2})"))
        .collect();
    blurs.sort();
    format!(
        "{what}: {centred} of {faces} disc faces' texels moved so the hub falls on the centre of \
         what they draw (E8; the blur's centre {}, the spun blades' ({:.0}, {:.0})); \
         {CENTRE_LEVER}=authored keeps the authored texels",
        if blurs.is_empty() {
            "none bound".to_owned()
        } else {
            blurs.join(", ")
        },
        SPUN_CENTRE[0],
        SPUN_CENTRE[1]
    )
}

/// The blades' colour, a dark grey.
const BLADE: [f32; 3] = [52.0, 54.0, 57.0];
/// The faint disc's colour, the blur of the blades against the sky.
const DISC: [f32; 3] = [112.0, 114.0, 118.0];
/// The disc's coverage, out of 255.
const DISC_ALPHA: f32 = 44.0;
/// The hub's coverage.
const HUB_ALPHA: f32 = 235.0;
/// Where the hub ends and the blades begin, as a fraction of the radius.
const HUB_RADIUS: f32 = 0.09;
/// Where the blades end: inside the circle the authored seven-sided disc
/// covers (its edges' middles at 0.90 of its corners' radius), so no straight
/// edge of the polygon cuts the disc, as the archive's blur is clear past
/// 0.8.
const TIP_RADIUS: f32 = 0.86;
/// A blade's chord as a fraction of the radius.
const CHORD: f32 = 0.075;
/// How far behind its leading edge a blade's blur trails, in degrees.
const TRAIL_DEGREES: f32 = 90.0;

/// **The spun rotor's image**: four blades seen from above, `side` texels
/// square, straight alpha, keyed. `blurred`, each blade's coverage smears
/// back from its leading edge over [`TRAIL_DEGREES`], falling off as the
/// square of the angle, over a faint disc; still, the four blades crisp and
/// nothing between them. The hub is drawn in both; past [`TIP_RADIUS`] is
/// clear. Sampled four times a texel.
///
/// V11's two images, kept as the reference [`spun_blades_at`]'s ends are
/// tested against (V12 draws every level through that).
#[cfg(test)]
#[must_use]
pub fn spun_blades(side: u16, blurred: bool) -> Texture {
    let n = usize::from(side);
    let centre = f32::from(side) / 2.0;
    let mut texels = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let mut alpha = 0.0f32;
            let mut colour = [0.0f32; 3];
            for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                #[allow(clippy::cast_precision_loss)]
                let (px, py) = (x as f32 + sx - centre, y as f32 + sy - centre);
                let (a, c) = blade_sample(px / centre, py / centre, blurred);
                alpha += a / 4.0;
                for k in 0..3 {
                    colour[k] += c[k] * a / 4.0;
                }
            }
            let texel = if alpha > 0.0 {
                [
                    (colour[0] / alpha).round() as u8,
                    (colour[1] / alpha).round() as u8,
                    (colour[2] / alpha).round() as u8,
                    (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            } else {
                [DISC[0] as u8, DISC[1] as u8, DISC[2] as u8, 0]
            };
            texels.push(texel);
        }
    }
    Texture {
        width: side,
        height: side,
        mode_word: KEYED_MODE,
        texels,
    }
}

/// **The spun rotor's image at `speed`** of its flying rate (0 to 1), for a
/// rotor spinning down (V12): V11's `spun_blades`' blades with the blur trailing
/// `speed` of [`TRAIL_DEGREES`], the disc `speed` of its coverage, and the
/// blades' cap rising from the blur's 0.85 to whole. At 1 it is
/// `spun_blades(side, true)` and at 0 `spun_blades(side, false)`, texel for
/// texel.
#[must_use]
pub fn spun_blades_at(side: u16, speed: f32) -> Texture {
    let speed = speed.clamp(0.0, 1.0);
    let n = usize::from(side);
    let centre = f32::from(side) / 2.0;
    let mut texels = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let mut alpha = 0.0f32;
            let mut colour = [0.0f32; 3];
            for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                #[allow(clippy::cast_precision_loss)]
                let (px, py) = (x as f32 + sx - centre, y as f32 + sy - centre);
                let (a, c) = blade_sample_at(px / centre, py / centre, speed);
                alpha += a / 4.0;
                for k in 0..3 {
                    colour[k] += c[k] * a / 4.0;
                }
            }
            let texel = if alpha > 0.0 {
                [
                    (colour[0] / alpha).round() as u8,
                    (colour[1] / alpha).round() as u8,
                    (colour[2] / alpha).round() as u8,
                    (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            } else {
                [DISC[0] as u8, DISC[1] as u8, DISC[2] as u8, 0]
            };
            texels.push(texel);
        }
    }
    Texture {
        width: side,
        height: side,
        mode_word: KEYED_MODE,
        texels,
    }
}

/// V11's `blade_sample` at `speed` of the flying rate: the trail, the disc and
/// the blades' cap graded between its blurred (1) and still (0) arms.
fn blade_sample_at(u: f32, v: f32, speed: f32) -> (f32, [f32; 3]) {
    let r = (u * u + v * v).sqrt();
    if r <= HUB_RADIUS {
        return (HUB_ALPHA / 255.0, BLADE);
    }
    if r >= TIP_RADIUS {
        return (0.0, DISC);
    }
    let angle = v.atan2(u).to_degrees().rem_euclid(360.0);
    let half = (CHORD / 2.0 / r).atan().to_degrees();
    let trail = TRAIL_DEGREES * speed;
    let mut blade = 0.0f32;
    for k in 0..4 {
        #[allow(clippy::cast_precision_loss)]
        let lead = k as f32 * 90.0 + half;
        let behind = (lead - angle).rem_euclid(360.0);
        let cover = if behind <= 2.0 * half {
            1.0
        } else if speed > 0.0 && behind <= 2.0 * half + trail {
            let t = 1.0 - (behind - 2.0 * half) / trail;
            0.7 * t.powf(1.6)
        } else {
            0.0
        };
        blade = blade.max(cover);
    }
    let tip = ((TIP_RADIUS - r) / 0.03).clamp(0.0, 1.0);
    let blade = if speed > 0.0 {
        blade.min(0.85 + 0.15 * (1.0 - speed)) * tip
    } else {
        blade * tip
    };
    let disc = if speed > 0.0 {
        DISC_ALPHA / 255.0 * speed * ((TIP_RADIUS - r) / 0.05).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let alpha = blade + disc * (1.0 - blade);
    if alpha <= 0.0 {
        return (0.0, DISC);
    }
    let mut colour = [0.0f32; 3];
    for k in 0..3 {
        colour[k] = (BLADE[k] * blade + DISC[k] * disc * (1.0 - blade)) / alpha;
    }
    (alpha, colour)
}

/// One sample of [`spun_blades`] at `(u, v)` in units of the radius about
/// the centre: its coverage (0 to 1) and its colour.
#[cfg(test)]
fn blade_sample(u: f32, v: f32, blurred: bool) -> (f32, [f32; 3]) {
    let r = (u * u + v * v).sqrt();
    if r <= HUB_RADIUS {
        return (HUB_ALPHA / 255.0, BLADE);
    }
    if r >= TIP_RADIUS {
        return (0.0, DISC);
    }
    // The angle in the image's own texel axes, increasing the way the blades
    // move (see `texel_turn`).
    let angle = v.atan2(u).to_degrees().rem_euclid(360.0);
    // The chord's angular half-width at this radius, so each blade is a
    // strip of even width rather than a wedge.
    let half = (CHORD / 2.0 / r).atan().to_degrees();
    let mut blade = 0.0f32;
    for k in 0..4 {
        #[allow(clippy::cast_precision_loss)]
        let lead = k as f32 * 90.0 + half;
        // Degrees behind the blade's leading edge.
        let behind = (lead - angle).rem_euclid(360.0);
        let cover = if behind <= 2.0 * half {
            1.0
        } else if blurred && behind <= 2.0 * half + TRAIL_DEGREES {
            let t = 1.0 - (behind - 2.0 * half) / TRAIL_DEGREES;
            0.7 * t.powf(1.6)
        } else {
            0.0
        };
        blade = blade.max(cover);
    }
    // The tip rounds off over the last few hundredths of the radius.
    let tip = ((TIP_RADIUS - r) / 0.03).clamp(0.0, 1.0);
    let blade = if blurred {
        // Spun, the blades are their blur: the solid chord is no more opaque
        // than the blur's head.
        blade.min(0.85) * tip
    } else {
        blade * tip
    };
    let disc = if blurred {
        DISC_ALPHA / 255.0 * ((TIP_RADIUS - r) / 0.05).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // The blade over the disc.
    let alpha = blade + disc * (1.0 - blade);
    if alpha <= 0.0 {
        return (0.0, DISC);
    }
    let mut colour = [0.0f32; 3];
    for k in 0..3 {
        colour[k] = (BLADE[k] * blade + DISC[k] * disc * (1.0 - blade)) / alpha;
    }
    (alpha, colour)
}

/// **The remade blur's frame**: the archive's `source` frame redrawn at
/// `side` texels square, bilinear over its colour premultiplied by its
/// coverage (so the clear texels' stored colour bleeds into nothing), then
/// softened by one pass of a three-tap box in each axis. Keyed, as the
/// archive's.
#[must_use]
pub fn remade_frame(source: &Texture, side: u16) -> Texture {
    let (w, h) = (usize::from(source.width), usize::from(source.height));
    let n = usize::from(side);
    if w == 0 || h == 0 || source.texels.len() != w * h {
        return Texture {
            width: side,
            height: side,
            mode_word: KEYED_MODE,
            texels: vec![[0, 0, 0, 0]; n * n],
        };
    }
    let fetch = |x: isize, y: isize| -> [f32; 4] {
        let xi = x.clamp(0, w as isize - 1) as usize;
        let yi = y.clamp(0, h as isize - 1) as usize;
        let t = source.texels[yi * w + xi];
        let a = f32::from(t[3]) / 255.0;
        [
            f32::from(t[0]) * a,
            f32::from(t[1]) * a,
            f32::from(t[2]) * a,
            a,
        ]
    };
    #[allow(clippy::cast_precision_loss)]
    let scale_x = w as f32 / n as f32;
    #[allow(clippy::cast_precision_loss)]
    let scale_y = h as f32 / n as f32;
    let mut up = vec![[0.0f32; 4]; n * n];
    for y in 0..n {
        for x in 0..n {
            #[allow(clippy::cast_precision_loss)]
            let fx = (x as f32 + 0.5) * scale_x - 0.5;
            #[allow(clippy::cast_precision_loss)]
            let fy = (y as f32 + 0.5) * scale_y - 0.5;
            let (x0, y0) = (fx.floor(), fy.floor());
            let (tx, ty) = (fx - x0, fy - y0);
            let (x0, y0) = (x0 as isize, y0 as isize);
            let corners = [
                fetch(x0, y0),
                fetch(x0 + 1, y0),
                fetch(x0, y0 + 1),
                fetch(x0 + 1, y0 + 1),
            ];
            let mut out = [0.0f32; 4];
            for k in 0..4 {
                let top = corners[0][k] * (1.0 - tx) + corners[1][k] * tx;
                let bottom = corners[2][k] * (1.0 - tx) + corners[3][k] * tx;
                out[k] = top * (1.0 - ty) + bottom * ty;
            }
            up[y * n + x] = out;
        }
    }
    let soften = |grid: &[[f32; 4]], dx: isize, dy: isize| -> Vec<[f32; 4]> {
        let mut out = vec![[0.0f32; 4]; n * n];
        for y in 0..n as isize {
            for x in 0..n as isize {
                let mut sum = [0.0f32; 4];
                for step in -1..=1isize {
                    let sx = (x + step * dx).clamp(0, n as isize - 1) as usize;
                    let sy = (y + step * dy).clamp(0, n as isize - 1) as usize;
                    for k in 0..4 {
                        sum[k] += grid[sy * n + sx][k] / 3.0;
                    }
                }
                out[y as usize * n + x as usize] = sum;
            }
        }
        out
    };
    let soft = soften(&soften(&up, 1, 0), 0, 1);
    let texels = soft
        .iter()
        .map(|p| {
            let a = p[3];
            if a <= 1.0 / 512.0 {
                [0, 0, 0, 0]
            } else {
                [
                    (p[0] / a).round().clamp(0.0, 255.0) as u8,
                    (p[1] / a).round().clamp(0.0, 255.0) as u8,
                    (p[2] / a).round().clamp(0.0, 255.0) as u8,
                    (a * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            }
        })
        .collect();
    Texture {
        width: side,
        height: side,
        mode_word: KEYED_MODE,
        texels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_takes_each_look_by_its_words() {
        for word in ["flipbook", " Classic ", "8bit", "8-BIT"] {
            assert_eq!(lever_rotor(word), Some(Rotor::Flipbook), "{word}");
        }
        for word in ["spun", "modern", "Blades"] {
            assert_eq!(lever_rotor(word), Some(Rotor::Spun), "{word}");
        }
        for word in ["blur", "remade"] {
            assert_eq!(lever_rotor(word), Some(Rotor::Blur), "{word}");
        }
        assert_eq!(lever_rotor("grey"), None);
    }

    /// **The spun image**: the hub covered, clear past the tips, a blade's
    /// head denser than its trail and its trail fading; the still image has
    /// no disc and no trail.
    #[test]
    fn the_spun_blades_lead_and_trail_and_the_still_ones_do_not() {
        let at = |image: &Texture, u: f32, v: f32| -> u8 {
            let side = f32::from(image.width);
            let x = ((u + 1.0) / 2.0 * side) as usize;
            let y = ((v + 1.0) / 2.0 * side) as usize;
            image.texels[y * usize::from(image.width) + x][3]
        };
        let polar = |r: f32, degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            (r * c, r * s)
        };
        for blurred in [true, false] {
            let image = spun_blades(IMAGE_SIDE, blurred);
            assert!(image.is_consistent());
            assert!(image.carries_alpha(), "keyed");
            assert!(at(&image, 0.0, 0.0) > 200, "the hub");
            let (u, v) = polar(0.9, 10.0);
            assert_eq!(at(&image, u, v), 0, "clear past the tips");
            // On blade 1's chord (90 degrees, the strip's middle).
            let (u, v) = polar(0.6, 90.0);
            let head = at(&image, u, v);
            assert!(head > 150, "the blade: {head}");
            // Behind it: 20 and 60 degrees.
            let (u, v) = polar(0.6, 70.0);
            let near = at(&image, u, v);
            let (u, v) = polar(0.6, 30.0);
            let far = at(&image, u, v);
            // Ahead of it, past the chord: 110 degrees.
            let (u, v) = polar(0.6, 110.0);
            let ahead = at(&image, u, v);
            if blurred {
                assert!(head > near && near > far, "{head} {near} {far}");
                assert!(far > 0, "the disc under the trail");
                assert!(ahead < near, "the leading side is the sharp one");
            } else {
                assert_eq!((near, far, ahead), (0, 0, 0), "crisp, nothing between");
            }
        }
    }

    /// **The disc's depth lever** (ADR 0150): `written` or `old` (any case)
    /// is the old, culling disc, `unwritten` or `none` the disc that writes
    /// nothing; unset or anything else the blades' floor.
    #[test]
    fn the_depth_lever_reads_its_three_choices() {
        assert_eq!(disc_depth_of(None), DiscDepth::Blades);
        for written in ["written", " Written ", "old", "OLD"] {
            assert_eq!(
                disc_depth_of(Some(written)),
                DiscDepth::Written,
                "{written}"
            );
        }
        for unwritten in ["unwritten", "NONE", " none"] {
            assert_eq!(
                disc_depth_of(Some(unwritten)),
                DiscDepth::Unwritten,
                "{unwritten}"
            );
        }
        for blades in ["", "blades", "off", "on", "new"] {
            assert_eq!(disc_depth_of(Some(blades)), DiscDepth::Blades, "{blades}");
        }
    }

    /// **The blades' floor falls between the spun image's blur and its
    /// blades** (ADR 0150): in flight the hub and some of the chord reach it
    /// and no texel of the blur or the faint disc does (none lies between
    /// the blur's head and the floor); stopped, the whole blades reach it.
    #[test]
    fn the_blades_floor_parts_the_blades_from_the_blur() {
        let alphas = |image: &Texture, keep: &dyn Fn(f32) -> bool| -> Vec<u8> {
            image
                .texels
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    #[allow(clippy::cast_precision_loss)]
                    let (x, y) = ((i % 64) as f32 + 0.5 - 32.0, (i / 64) as f32 + 0.5 - 32.0);
                    keep((x * x + y * y).sqrt() / 32.0)
                })
                .map(|(_, t)| t[3])
                .collect()
        };
        let flying = spun_blades_at(64, 1.0);
        let hub = alphas(&flying, &|r| r < HUB_RADIUS * 0.8);
        assert!(
            !hub.is_empty() && hub.iter().all(|&a| a >= BLADE_FLOOR),
            "{hub:?}"
        );
        let disc = alphas(&flying, &|r| r > HUB_RADIUS * 1.5 && r < TIP_RADIUS * 0.9);
        let chord = disc.iter().filter(|&&a| a >= BLADE_FLOOR).count();
        assert!(chord > 0, "the chord writes");
        assert!(chord * 4 < disc.len(), "most of the disc writes nothing");
        // At half the radius: the chord's middle reaches the floor, and the
        // blur a degree behind the chord's trailing edge does not.
        let r = 0.5f32;
        let half = (CHORD / 2.0 / r).atan().to_degrees();
        let at = |behind: f32| {
            let angle = (half - behind).to_radians();
            blade_sample_at(r * angle.cos(), r * angle.sin(), 1.0).0 * 255.0
        };
        assert!(at(half) >= f32::from(BLADE_FLOOR), "chord {}", at(half));
        assert!(
            at(2.0 * half + 1.0) < f32::from(BLADE_FLOOR),
            "blur {}",
            at(2.0 * half + 1.0)
        );
        let still = spun_blades_at(64, 0.0);
        let stopped = alphas(&still, &|r| r > HUB_RADIUS * 1.5 && r < TIP_RADIUS * 0.9);
        // Stopped, the blades are whole where the flying chord reaches the
        // floor: about as many texels at 255 as the chord had over it.
        let whole = stopped.iter().filter(|&&a| a == 255).count();
        assert!(
            whole * 2 > chord && whole * 4 < stopped.len(),
            "{whole} whole of {}, the chord {chord}",
            stopped.len()
        );
    }

    /// **A face turns about its hub**: every corner keeps its distance from
    /// the axis and its height along it, and a quarter turn moves `+X` to
    /// `-Z` about `+Y` (right-handed).
    #[test]
    fn a_face_turns_about_its_hub() {
        let mut face = Face::triangle(
            [
                Vec3::new(2_400.0, 481.0, 0.0),
                Vec3::new(0.0, 481.0, 2_400.0),
                Vec3::new(-2_400.0, 481.0, 0.0),
            ],
            [0, 0, 0],
        );
        let hub = Vec3::new(0.0, 481.0, 0.0);
        let axis = Vec3::new(0.0, 1.0, 0.0);
        turn_face(&mut face, hub, axis, 90.0);
        let p = face.positions[0];
        assert!((p.x).abs() < 0.01 && (p.y - 481.0).abs() < 0.01 && (p.z + 2_400.0).abs() < 0.01);
        for corner in &face.positions[..face.corners] {
            let d = corner.minus(hub);
            assert!((d.length() - 2_400.0).abs() < 0.01);
            assert!(d.y.abs() < 0.01);
        }
    }

    /// **The graded images meet V11's at both ends**, texel for texel: the
    /// full speed is the blurred image, standing still the still one; in
    /// between, a slower blur trails less and covers less disc.
    #[test]
    fn the_spin_images_run_from_the_blur_to_the_still_blades() {
        assert_eq!(
            spun_blades_at(IMAGE_SIDE, 1.0).texels,
            spun_blades(IMAGE_SIDE, true).texels
        );
        assert_eq!(
            spun_blades_at(IMAGE_SIDE, 0.0).texels,
            spun_blades(IMAGE_SIDE, false).texels
        );
        let cover =
            |image: &Texture| -> u64 { image.texels.iter().map(|t| u64::from(t[3])).sum::<u64>() };
        let mut last = u64::MAX;
        for level in 0..SPIN_LEVELS {
            let speed = 1.0 - level as f32 / (SPIN_LEVELS - 1) as f32;
            let image = spun_blades_at(IMAGE_SIDE, speed);
            assert!(image.is_consistent() && image.carries_alpha());
            let now = cover(&image);
            assert!(now < last, "level {level}: {now} after {last}");
            last = now;
        }
    }

    /// **A falling helicopter's rotor runs down before it is a wreck**
    /// (`RULE` 153, ADR 0325): with its engines' loss latched, its flying
    /// model's disc turns less and less, on ever crisper blades; another's
    /// beside it flies on.
    #[test]
    fn a_falling_helicopters_rotor_runs_down_in_the_air() {
        let hub = Vec3::new(0.0, 913.0, 1_853.0);
        let found = RotorFace {
            index: 0,
            channel: 0x147,
            hub,
            axis: Vec3::new(0.0, 1.0, 0.0),
            turn: 1.0,
        };
        let rotors = Rotors {
            look: Some(Rotor::Spun),
            faces: HashMap::from([("aircrfta".to_owned(), vec![found])]),
            spun: (0..SPIN_LEVELS).collect(),
            deaths: HashMap::from([(3, 1_000)]),
            spin_down: 900,
            ..Rotors::default()
        };
        let clock =
            RegistryClock::new(&mercs_formats::image_registry::RegistryAuthoring::default());
        let bound = [authored_disc(hub, 0.0)];
        let shown = |tick, actor| rotors.drawn("aircrfta", &bound, &clock, tick, Some(actor))[0];
        let image = |tick| shown(tick, 3).image.expect("blades");
        assert_eq!(image(1_000), 0, "at speed as it starts to fall");
        assert!(image(1_450) > 0 && image(1_450) < SPIN_LEVELS - 1);
        assert_eq!(image(1_900), SPIN_LEVELS - 1, "still");
        assert_eq!(shown(1_900, 3).positions, shown(2_500, 3).positions);
        assert_eq!(shown(1_900, 4).image, Some(0), "another's flies on");
        assert_ne!(shown(1_900, 4).positions, shown(1_910, 4).positions);
    }

    /// **The spin-down eases out**: the speed falls evenly from 1 to 0 over
    /// the time, the angle is half the flying rate's turn over it once
    /// still and stays there, and no spin-down stops at once.
    #[test]
    fn a_rotor_spins_down_evenly_and_stays_where_it_stopped() {
        let ticks = 905;
        assert_eq!(spin_down(0, ticks), (0.0, 1.0));
        let (half_way, speed) = spin_down(ticks / 2, ticks);
        assert!((speed - 0.5).abs() < 0.01, "{speed}");
        let (stopped, still) = spin_down(ticks, ticks);
        assert_eq!(still, 0.0);
        let whole = SPIN_DEGREES_PER_TICK * ticks as f32 / 2.0;
        assert!((stopped - whole).abs() < 0.01, "{stopped} {whole}");
        assert!(
            half_way > stopped / 2.0,
            "more than half the turn in the first half"
        );
        assert_eq!(spin_down(ticks * 3, ticks), spin_down(ticks, ticks));
        assert_eq!(spin_down(10, 0), (0.0, 0.0));
        // The turn keeps rising every tick until it stops.
        let mut previous = -1.0;
        for since in 0..=ticks {
            let (degrees, _) = spin_down(since, ticks);
            assert!(degrees > previous || since == 0);
            previous = degrees;
        }
    }

    #[test]
    fn the_spin_down_lever_takes_seconds() {
        assert_eq!(spin_down_ticks_of(None), 905);
        assert_eq!(spin_down_ticks_of(Some("0")), 0);
        assert_eq!(spin_down_ticks_of(Some(" 2.5 ")), 453);
        assert_eq!(spin_down_ticks_of(Some("-1")), 905);
        assert_eq!(spin_down_ticks_of(Some("slow")), 905);
    }

    /// A speed picks the nearest image, the full blur first.
    #[test]
    fn a_speed_picks_its_blur() {
        let levels: Vec<usize> = (100..100 + SPIN_LEVELS).collect();
        assert_eq!(level_image(&levels, 1.0), Some(100));
        assert_eq!(level_image(&levels, 0.0), Some(107));
        assert_eq!(level_image(&levels, 0.5), Some(104));
        assert_eq!(level_image(&levels, 2.0), Some(100));
        assert_eq!(level_image(&[], 0.5), None);
    }

    /// The flipbook shows the frame the clock is on, and the first where the
    /// clock names none or one past the set.
    #[test]
    fn the_flipbook_shows_the_clock_s_frame() {
        let frames = [10, 11, 12];
        assert_eq!(frame_image(&frames, Some(1)), Some(11));
        assert_eq!(frame_image(&frames, None), Some(10));
        assert_eq!(frame_image(&frames, Some(7)), Some(10));
        assert_eq!(frame_image(&[], Some(0)), None);
    }

    /// The remade frame keeps the archive frame's clear texels clear and
    /// its covered ones covered, at four times the side.
    #[test]
    fn a_remade_frame_keeps_its_cover() {
        let mut texels = vec![[0, 0, 0, 0]; 64 * 64];
        for y in 20..44 {
            for x in 28..36 {
                texels[y * 64 + x] = [206, 206, 206, 238];
            }
        }
        let source = Texture {
            width: 64,
            height: 64,
            mode_word: 3,
            texels,
        };
        let remade = remade_frame(&source, IMAGE_SIDE);
        assert!(remade.is_consistent());
        assert_eq!(remade.mode_word, 3);
        let at = |x: usize, y: usize| remade.texels[y * 256 + x];
        assert_eq!(at(10, 10)[3], 0, "clear stays clear");
        let inside = at(32 * 4, 32 * 4);
        assert!(inside[3] > 200, "covered stays covered: {inside:?}");
        assert!(
            (i32::from(inside[0]) - 206).abs() <= 2,
            "its colour: {inside:?}"
        );
    }

    /// A seven-sided rotor disc of radius 2,451 about `hub`, its texels laid
    /// as the archive's `AA1BLADE` lays them (about 76 units a texel, the hub
    /// on texel (31.14, 32.71), whole texels), moved by `offset`
    /// (`S_1AHUEY`'s are moved by 189).
    fn authored_disc(hub: Vec3, offset: f32) -> Face {
        let mut face = Face::triangle([hub, hub, hub], [0, 0, 0]);
        for k in 0..7 {
            let a = (k as f32 * 360.0 / 7.0 + 12.0).to_radians();
            let (dx, dz) = (2_451.0 * a.cos(), 2_451.0 * a.sin());
            face.positions[k] = Vec3::new(hub.x + dx, hub.y, hub.z + dz);
            face.texels[k] = [
                (31.14 + dx / 76.2).round() + offset,
                (32.71 + dz / 74.3).round() + offset,
            ];
        }
        face.corners = 7;
        face
    }

    /// Where the keyed images' normaliser puts the hub in the image, 0 to 1
    /// across (`u / w` wrapped, `v` less the face's least `v` over `h`).
    fn drawn_hub(face: &Face, hub: Vec3) -> [f32; 2] {
        let at = hub_texel(face, hub).unwrap();
        let least = face.texels[..face.corners]
            .iter()
            .map(|t| t[1])
            .fold(f32::INFINITY, f32::min);
        [(at[0] / 64.0).rem_euclid(1.0), (at[1] - least) / 64.0]
    }

    /// **A rotor disc's hub falls on the centre of what it draws** (E8; the
    /// owner's Q16 of stage 10): as authored the hub reads off the image's
    /// middle, by a texel on `AIRCRFTA`'s disc and by four on `S_1AHUEY`'s
    /// (moved by 189, three short of three repeats); centred, it falls on the
    /// target through the normaliser, the face's least `v` is 0, its
    /// handedness is kept, and **turning the face about the hub leaves the
    /// image's centre on the hub**, so the blades turn about it.
    #[test]
    fn a_rotor_disc_is_centred_on_its_hub() {
        let hub = Vec3::new(0.0, 913.0, 1_853.0);
        let axis = Vec3::new(0.0, 1.0, 0.0);
        for (offset, off_by) in [(0.0, 0.5..2.0), (189.0, 3.0..4.5)] {
            let mut face = authored_disc(hub, offset);
            let before = drawn_hub(&face, hub);
            let error = ((before[0] - 0.5).powi(2) + (before[1] - 0.5).powi(2)).sqrt() * 64.0;
            assert!(off_by.contains(&error), "{offset}: {error}");
            let turn = texel_turn(&face, axis);
            assert!(centre_texels(&mut face, hub, SPUN_CENTRE));
            let at = hub_texel(&face, hub).unwrap();
            assert!(
                (at[0] - 32.0).abs() < 1e-2 && (at[1] - 32.0).abs() < 1e-2,
                "{at:?}"
            );
            let after = drawn_hub(&face, hub);
            assert!((after[0] - 0.5).abs() < 1e-3 && (after[1] - 0.5).abs() < 1e-3);
            let least = face.texels[..7]
                .iter()
                .map(|t| t[1])
                .fold(f32::INFINITY, f32::min);
            assert!(least.abs() < 1e-3);
            assert_eq!(texel_turn(&face, axis), turn);
            for degrees in [37.0, 151.0, 300.0] {
                let mut turned = face;
                turn_face(&mut turned, hub, axis, degrees);
                let at = hub_texel(&turned, hub).unwrap();
                assert!((at[0] - 32.0).abs() < 1e-2 && (at[1] - 32.0).abs() < 1e-2);
            }
            // A blur's centre is a target too.
            let mut blur = authored_disc(hub, offset);
            assert!(centre_texels(&mut blur, hub, [31.6, 32.46]));
            let at = hub_texel(&blur, hub).unwrap();
            assert!((at[0] - 31.6).abs() < 1e-2 && (at[1] - 32.46).abs() < 1e-2);
        }
        // One blade of a fan, away from the hub, is left as it is.
        let mut blade = Face::triangle(
            [
                Vec3::new(200.0, 0.0, 300.0),
                Vec3::new(400.0, 0.0, 300.0),
                Vec3::new(300.0, 0.0, 500.0),
            ],
            [0, 0, 0],
        );
        blade.texels[..3].copy_from_slice(&[[10.0, 10.0], [20.0, 10.0], [15.0, 20.0]]);
        let kept = blade;
        assert!(!centre_texels(
            &mut blade,
            Vec3::new(0.0, 0.0, 0.0),
            SPUN_CENTRE
        ));
        assert_eq!(blade, kept);
    }

    /// **The blur's own centre** is its frames' opacity centroid, averaged;
    /// none for frames that cover nothing. The lever keeps the authored
    /// texels with `authored`.
    #[test]
    fn a_blurs_centre_is_its_opacity_centroid() {
        let ring = |cx: f32, cy: f32| {
            let mut texels = vec![[0u8; 4]; 64 * 64];
            for y in 0..64 {
                for x in 0..64 {
                    let r = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                    if (10.0..20.0).contains(&r) {
                        texels[y * 64 + x] = [90, 90, 90, 200];
                    }
                }
            }
            Texture {
                width: 64,
                height: 64,
                mode_word: KEYED_MODE,
                texels,
            }
        };
        let images = vec![
            ring(30.0, 33.0),
            ring(32.0, 32.0),
            Texture {
                width: 64,
                height: 64,
                mode_word: KEYED_MODE,
                texels: vec![[0u8; 4]; 64 * 64],
            },
        ];
        let [x, y] = blur_centre(&images, &[0, 1, 2]).unwrap();
        assert!(
            (x - 31.0).abs() < 0.05 && (y - 32.5).abs() < 0.05,
            "{x} {y}"
        );
        assert_eq!(blur_centre(&images, &[2]), None);
        assert!(centring_of(None));
        assert!(centring_of(Some("hub")));
        assert!(!centring_of(Some(" Authored ")));
    }
}
