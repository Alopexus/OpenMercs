//! A software triangle rasteriser with a depth buffer.
//!
//! Deliberately small and dependency-free. It exists to look at decoded
//! geometry, not to be the engine's renderer — hardware acceleration is the
//! real implementation, and nothing here should grow toward it.
//!
//! **There are two paths and both are kept.** [`draw`] takes triangles and
//! shades them flat; [`draw_faces`] takes whole faces and samples an image.
//! Neither supersedes the other: a caller with no images, or one that wants the
//! surface-class-coloured view that makes a decomposition visible, uses the
//! flat path, and a face whose image does not resolve falls back to it inside
//! the textured one.
//!
//! The flat path was once the only path, on the grounds that the two trailing
//! per-vertex halfwords are *not* texture coordinates — they reach 18,900
//! against a maximum image dimension of 128, and 83.9 percent of faces would
//! place a corner outside the image they resolve to. **That is withdrawn.**
//! They are texel coordinates, and the measurement failed because it asked
//! whether a value fits *inside* its image, which presumes clamping. The engine
//! divides by the image dimension and lets the device wrap, so 18,900 against a
//! 64-texel image is three hundred tiles.
//!
//! The chain is recovered instruction by instruction — see
//! `docs/formats/poly.md`, *The trailing halfwords are texel coordinates* — and
//! the wrap it depends on is read out of all three renderer plugins rather than
//! assumed. What the textured path adds beyond flat shading is that wrap
//! addressing, perspective correction through the reciprocal W the submission
//! carries, and the per-polygon V rebasing applied after clipping. The
//! normalisation itself lives in [`crate::texture`].

use crate::device::Device;
use crate::math::{Mat4, Vec3};
use crate::software::SoftwareDevice;
use crate::submit::Stage;
use crate::texture::{SkyAnimation, Texture};

/// Colour and depth targets of matching size.
#[derive(Debug, Clone)]
pub struct Framebuffer {
    pub width: u32,
    pub height: u32,
    /// RGBA, row-major from the top.
    pub colour: Vec<[u8; 4]>,
    /// Normalised device depth; nearer is smaller.
    pub depth: Vec<f32>,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let texels = (width as usize) * (height as usize);
        Self {
            width,
            height,
            colour: vec![[0, 0, 0, 255]; texels],
            depth: vec![f32::INFINITY; texels],
        }
    }

    pub fn clear(&mut self, colour: [u8; 4]) {
        self.colour.fill(colour);
        self.clear_depth();
    }

    /// Clear the colour to transparent black and the depth: a layer the 2D
    /// work draws into, which a device composites over its frame once. See
    /// `Device::overlay`.
    pub fn clear_transparent(&mut self) {
        self.colour.fill([0, 0, 0, 0]);
        self.clear_depth();
    }

    /// Clear the depth target and keep the colour.
    ///
    /// **For a pass that draws in front of everything already drawn and
    /// still has to sort against itself** — the cockpit, which wraps the eye
    /// and is projected with its own near distance, so its normalised depths
    /// are not comparable with the world's. See the cockpit pass in
    /// `mercs-client`.
    pub fn clear_depth(&mut self) {
        self.depth.fill(f32::INFINITY);
    }

    /// A copy of the rectangle at `(x, y)` of the given size, colour only,
    /// with the depth cleared: a pane that starts as what the frame already
    /// shows under it. Pixels off the frame come back black.
    #[must_use]
    pub fn copy_rect(&self, x: i32, y: i32, width: u32, height: u32) -> Self {
        let mut pane = Self::new(width, height);
        for row in 0..height {
            let sy = y + row as i32;
            if sy < 0 || sy >= self.height as i32 {
                continue;
            }
            for column in 0..width {
                let sx = x + column as i32;
                if sx < 0 || sx >= self.width as i32 {
                    continue;
                }
                pane.colour[(row * width + column) as usize] =
                    self.colour[sy as usize * self.width as usize + sx as usize];
            }
        }
        pane
    }

    /// [`Framebuffer::copy_rect`] sampled every `step` pixels: a pane drawn
    /// at a coarser step starts from the frame under it at that step.
    #[must_use]
    pub fn copy_rect_stepped(&self, x: i32, y: i32, width: u32, height: u32, step: u32) -> Self {
        let step = step.max(1);
        let mut pane = Self::new(width.div_ceil(step), height.div_ceil(step));
        for row in 0..pane.height {
            let sy = y + (row * step) as i32;
            if sy < 0 || sy >= self.height as i32 {
                continue;
            }
            for column in 0..pane.width {
                let sx = x + (column * step) as i32;
                if sx < 0 || sx >= self.width as i32 {
                    continue;
                }
                pane.colour[(row * pane.width + column) as usize] =
                    self.colour[sy as usize * self.width as usize + sx as usize];
            }
        }
        pane
    }

    /// Write another framebuffer's colour into this one with its top-left
    /// corner at `(x, y)`, clipped to this frame. Colour only: the depth
    /// stays the frame's, so a blitted pane does not count as geometry to
    /// [`Framebuffer::covered_fraction`].
    pub fn blit(&mut self, source: &Self, x: i32, y: i32) {
        self.blit_scaled(source, x, y, 1, source.width, source.height);
    }

    /// [`Framebuffer::blit`] with every source pixel a `step × step`
    /// block, clipped to `width × height` from `(x, y)` and to the frame:
    /// how a pane drawn at a coarser step fills its rectangle.
    pub fn blit_scaled(
        &mut self,
        source: &Self,
        x: i32,
        y: i32,
        step: u32,
        width: u32,
        height: u32,
    ) {
        let step = step.max(1);
        for ty in y.max(0)..(y + height as i32).min(self.height as i32) {
            let row = ((ty - y) as u32 / step).min(source.height.saturating_sub(1));
            for tx in x.max(0)..(x + width as i32).min(self.width as i32) {
                let column = ((tx - x) as u32 / step).min(source.width.saturating_sub(1));
                self.colour[ty as usize * self.width as usize + tx as usize] =
                    source.colour[(row * source.width + column) as usize];
            }
        }
    }

    /// Fraction of texels written at least once, which is how a render that
    /// silently produced nothing is told from one that produced something.
    pub fn covered_fraction(&self) -> f32 {
        let covered = self.depth.iter().filter(|d| d.is_finite()).count();
        covered as f32 / self.depth.len().max(1) as f32
    }
}

/// A triangle in model space, with the surface data the shader uses.
#[derive(Debug, Clone, Copy)]
pub struct Triangle {
    pub positions: [Vec3; 3],
    pub albedo: [u8; 3],
}

/// A single directional light, plus an ambient term so faces turned away are
/// shaded rather than black — and the dynamic point lights of the frame.
#[derive(Debug, Clone, Copy)]
pub struct Lighting<'a> {
    /// Authored mission lights; None preserves the legacy/viewer law.
    pub scene: Option<crate::scene_light::SceneLight>,
    pub direction: Vec3,
    pub ambient: f32,
    /// **How much of the directional term reaches a face**, `0..=1`.
    ///
    /// One for everything the original does, which is what [`Default`] gives
    /// and what every mission pass takes: the recovered expression is
    /// `ambient + (1 − ambient) × lambert`, and at one that is exactly what
    /// [`intensity_channels`] computes. So this field changes no mission and
    /// no corpus test; a run with it left alone is bit-for-bit the run it was
    /// before the field existed.
    ///
    /// **It exists for the shell's authored Mech bay**, which is indoors and
    /// has no sun. The recovered expression has no handle for that: the
    /// directional term runs to full on any surface square to the light, and
    /// its `abs` means both sides of a surface take it, so an axis-aligned
    /// room lit by it has a floor at nine tenths of full whatever the ambient
    /// is. A pool of light laid on a surface already at nine tenths is
    /// clipped by [`intensity_channels`]'s own clamp and does not read at all,
    /// which is what the first flight of the authored bay looked like.
    ///
    /// Turning it down is what makes the bay's practicals the thing lighting
    /// the bay, which is the whole composition. It is a presentation choice on
    /// presentation geometry — see ADR 0022 — and it is a field rather than a
    /// constant in the hangar so that the scene file can set it without a
    /// rebuild.
    pub directional: f32,
    /// The frame's point lights: what the original's light pool holds while
    /// dynamic lighting is on — a projectile's, an effect's. Empty draws as
    /// before. See [`PointLight`].
    pub dynamic: &'a [PointLight],
    /// **Which way a hurt section's parts go**, which the map authors and the
    /// filter branches on. See [`DamageAppearance`] and [`Face::damage_level`].
    pub damage: DamageAppearance,
}

impl Lighting<'_> {
    /// Primary authored world light, used by material highlights and canopy shadows.
    #[must_use]
    pub fn sun_direction(&self) -> Vec3 {
        self.scene
            .map_or(self.direction, |s| s.lights[0].vector)
            .normalised()
    }
}

impl Default for Lighting<'_> {
    fn default() -> Self {
        Self {
            scene: None,
            direction: Vec3::new(-0.4, -0.8, -0.45),
            ambient: 0.25,
            // The recovered expression, whole. See the field.
            directional: 1.0,
            dynamic: &[],
            damage: DamageAppearance::default(),
        }
    }
}

/// How a face carrying a damage level is shaded, which is a **property of the
/// map** rather than of the Mech: `PLNT +0x3C`, stored raw at `0x100A6710`
/// by the planet chunk's loader (`0x10070FCB`) and branched on at
/// `0x1001B5C7`.
///
/// The two arms sit side by side in the surface filter and they do opposite
/// things, which is the first surprise in this mechanism and is recorded
/// rather than smoothed over. On a `0..15` light index `L` and a level `d`
/// of at least one:
///
/// ```text
/// non-zero (21 maps):  L' = L + (int)( d * (15 - L) / 15.0 )      0x1001B5D4
/// zero     (47 maps):  L' = (int)( (int)((16 - d) / 16.0) * L )   0x1001B657
/// ```
///
/// The second **collapses**: `(16 - d) / 16` is under one for every level the
/// consumer accepts, `_ftol` truncates it to zero, and the light with it. So
/// on the 47 maps that author zero a section goes black on its first level and
/// stays there, and on the other 21 it is washed towards full brightness in
/// proportion. Which arm the map takes is authored; that the darkening arm has
/// no gradient in it is the original's arithmetic and not a reading of it.
///
/// The intensities here are continuous where the original's index is one of
/// sixteen steps, so the same expressions are written over `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DamageAppearance {
    /// `PLNT +0x3C` is zero, which 47 of the 68 shipped maps author, **with
    /// the truncation**: any level at all takes the section to black.
    ///
    /// The module's own arm on those maps, and not this project's default
    /// since 2026-09-11; see [`Self::DarkensGraded`].
    #[default]
    Darkens,
    /// The same arm **without** the truncation — `intensity × (16 − level) / 16`,
    /// which is the ratio the expression is plainly written to compute and
    /// which grades the section from its own light down towards black.
    ///
    /// **What this project draws by default, on every map**, which is a
    /// departure from both of the module's arms and is the owner's call after
    /// flying all three. `MERCS_DAMAGE_SHADE=classic` restores the module's
    /// own choice; see ADR 0019's presentation group.
    DarkensGraded,
    /// `PLNT +0x3C` is non-zero, which the other 21 author.
    Brightens,
}

impl DamageAppearance {
    /// One channel's intensity with the level folded in.
    #[must_use]
    pub fn applied(self, intensity: f32, level: u8) -> f32 {
        if level == 0 {
            return intensity;
        }
        let level = f32::from(level.min(15));
        match self {
            Self::Brightens => intensity + level * (1.0 - intensity) / 15.0,
            Self::DarkensGraded => intensity * (16.0 - level) / 16.0,
            Self::Darkens => 0.0,
        }
    }
}

/// The depth fog the original's device applies, from the fog byte every
/// render vertex carries.
///
/// **The byte's law, as the model path writes it** at `0x1005657E`–
/// `0x100565F2` (and the sprite dispatcher's arms at `0x10053234`,
/// `0x10053438` and `0x10053544` the same):
///
/// ```text
/// t    = distance == 0 ? 1 : 1 − min(depth / distance, 1)
/// byte = ftol(t × scale × 255)        /* the high byte of vertex +0x18 */
/// ```
///
/// where `depth` is the vertex's view-space Z, `distance` is twice the
/// mission's third `density` field and `scale` is the view block's `+0xE0`
/// — see `mercs_formats::skygnd::MissionParameters::fog_distance` and
/// `fog_scale`. The byte is **visibility**: the device takes `255 − byte` as
/// the fog's alpha (`docs/formats/render-vertex.md`, *Fog*) and blends the
/// vertex towards the fog colour by it. With the fog switched off — the
/// cockpit pass clears `[0x1008FCF0]` — the byte is 255 and nothing fogs.
///
/// The interpolation across a triangle is this rasteriser's: linear in
/// screen space on the fraction, which is what a device interpolating a
/// per-vertex byte does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// The depth at which the fog is complete; zero skips the depth term.
    pub distance: f32,
    /// What the world fogs towards: the mission's `fog=` colour.
    pub colour: [u8; 3],
    /// The byte's scale, `0..=1`.
    pub scale: f32,
    /// How the fog's share ramps up to `distance`: the original's straight
    /// line unless Enhanced chose another (N11, [`FogCurve`]).
    pub curve: FogCurve,
    /// **The mist's layer** (ADR 0207, option C): a level layer of fog under
    /// a height, drawn by the hardware passes beside the depth fog; `None`
    /// everywhere but the records that author one under Enhanced. This
    /// software rasteriser does not draw it.
    pub layer: Option<FogLayer>,
}

/// **The mist's layer of fog with depth** (ADR 0207): its law and its
/// shader terms live in [`crate::fog_layer`].
pub use crate::fog_layer::FogLayer;

/// **How the depth fog ramps to its distance** (task N11, ADR 0047): the
/// share of the fog colour as a function of `x`, the depth over the fog's
/// distance clamped to `0..=1`. Every curve is 0 at the eye and 1 at the
/// distance, so the world beyond it is the fog's colour whatever the curve,
/// and the sky meets it there.
///
/// **The original's is [`FogCurve::Linear`]**: the byte's law above, and the
/// device's table fog in mode 3, `D3DFOG_LINEAR` (startup `0x10047158`;
/// `docs/reverse-engineering/fog-window-materials.md`). Classic keeps it.
/// The other two are Enhanced presentation departures behind
/// `MERCS_FOG_CURVE`, offered for the owner's longer range (B4, "a bit more
/// of a ramp"), and not a reading of either build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FogCurve {
    /// `x`: the original's straight ramp, with its corner at the distance.
    #[default]
    Linear,
    /// `x²(3 − 2x)`, a smoothstep: clearer near the eye than the line,
    /// steepest at half the distance, and no corner at either end.
    Smooth,
    /// `x(2 − x)`, an ease-out: haze from near the eye (about the line's at
    /// 0.6 of the distance), softening into the distance with no corner.
    Haze,
}

impl FogCurve {
    /// Every curve, in its shader index's order.
    pub const ALL: [Self; 3] = [Self::Linear, Self::Smooth, Self::Haze];

    /// The fog's share at `x`, the depth over the distance; `x` is clamped
    /// to `0..=1`. `Linear` returns its input unchanged, to the bit.
    #[must_use]
    pub fn share(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Smooth => x * x * (3.0 - 2.0 * x),
            Self::Haze => x * (2.0 - x),
        }
    }

    /// The visibility term `t = 1 − share(x)` from the linear law's own
    /// `t = 1 − x`: the line's `t` comes back exactly, so a pass under it is
    /// computed as before.
    #[must_use]
    pub fn visibility(self, linear_t: f32) -> f32 {
        match self {
            Self::Linear => linear_t,
            _ => 1.0 - self.share(1.0 - linear_t),
        }
    }

    /// The index the shaders read (`fog_ramp` in each fogging shader).
    #[must_use]
    pub fn index(self) -> f32 {
        match self {
            Self::Linear => 0.0,
            Self::Smooth => 1.0,
            Self::Haze => 2.0,
        }
    }

    /// The lever's word for it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Smooth => "smooth",
            Self::Haze => "haze",
        }
    }

    /// A lever's word, or `None` for one this does not know.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "linear" | "line" | "original" => Some(Self::Linear),
            "smooth" | "smoothstep" => Some(Self::Smooth),
            "haze" | "ease-out" => Some(Self::Haze),
            _ => None,
        }
    }
}

impl Fog {
    /// The visibility byte at a depth.
    #[must_use]
    pub fn visibility_byte(self, depth: f32) -> u8 {
        let t = if self.distance > 0.0 {
            self.curve
                .visibility((1.0 - (depth / self.distance).min(1.0)).clamp(0.0, 1.0))
        } else {
            1.0
        };
        // `ftol` truncates, as the original's does.
        (t * self.scale * 255.0).clamp(0.0, 255.0) as u8
    }

    /// The fraction of the fog colour at a depth: the device's alpha.
    #[must_use]
    pub fn fraction(self, depth: f32) -> f32 {
        f32::from(255 - self.visibility_byte(depth)) / 255.0
    }

    /// A colour blended towards the fog colour by a fraction.
    ///
    /// In 8.8 fixed point: the fraction becomes `0..=256` once, and each
    /// channel is one integer multiply and shift, rounded. A fragment loop
    /// spends most of its time in blends like this one.
    #[must_use]
    pub fn blend(self, colour: [u8; 4], fraction: f32) -> [u8; 4] {
        if fraction <= 0.0 {
            return colour;
        }
        // `+ 0.5` and truncate rather than `round()`, which is a library call
        // per fragment; the fraction is never negative here.
        let weight = (fraction.min(1.0) * 256.0 + 0.5) as i32;
        let mix = |c: u8, f: u8| -> u8 {
            (i32::from(c) + (((i32::from(f) - i32::from(c)) * weight + 128) >> 8)) as u8
        };
        [
            mix(colour[0], self.colour[0]),
            mix(colour[1], self.colour[1]),
            mix(colour[2], self.colour[2]),
            colour[3],
        ]
    }
}

/// How deep a pass draws, and what fogs it: the two per-pass terms the
/// original's frame sets before each of its passes.
///
/// The main frame (`0x1001BEA2`) runs the sky and the far scenery with the
/// far distance lifted to `FLT_MAX` (`0x1006AAA9` at `0x1001BFBC`,
/// `0x1001C031`) and the grid pass with the view block's own, which the
/// mission's `VIEW` record authors; the fog is on for all three and off for
/// the cockpit. See `docs/reverse-engineering/frame-draw-reach.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// The far distance: a face whose every corner is deeper is not
    /// submitted. Infinite draws everything.
    pub far: f32,
    /// The fog, or none.
    pub fog: Option<Fog>,
    /// The camera's position, for the emitter's back-face test; `None`
    /// draws both sides of every face, which is what this rasteriser did
    /// until 2026-09-08.
    ///
    /// **The test is the face emitter's first, after the corner count**
    /// (`0x10056F1A`–`0x10056FB0` in `0x10056EB6`): the face's world normal
    /// at `+0x14..+0x1C`, dotted with its **first** vertex less the camera
    /// (`[0x100B6848]`, `[0x100B6844]`, `[0x100B684C]`), and the face returns
    /// code 2 — not submitted — when the result's **sign bit is clear**. So
    /// a face turned away from the eye is not drawn, and neither is one
    /// seen exactly edge-on (`+0.0`), while `-0.0` is. A second branch,
    /// gated on `[0x100B00BC]`, culls on the normal's `Y` against `0.0`
    /// instead; that word has one reference in the module, the read, and
    /// is zero-initialised `.data`, so the branch is dead and the dot test
    /// is the whole of the cull.
    ///
    /// The normal here is the geometric one from the archive's winding,
    /// which is what the original computes its stored normal from too — the
    /// shipped archive carries none — so the decision is the original's
    /// whatever the winding of a given model. Every pass through the model
    /// path takes it: the world, the far scenery, the backdrop, the cockpit
    /// and the panes; the ground quad, the sprites, the shadows and the
    /// glows go through their own submitters and do not. See
    /// `docs/reverse-engineering/frame-draw-reach.md`, *The back-face cull*.
    pub eye: Option<Vec3>,
}

impl Reach {
    /// Everything, unfogged, both sides: what every pass drew before the
    /// reading.
    pub const UNBOUNDED: Self = Self {
        far: f32::INFINITY,
        fog: None,
        eye: None,
    };
}

impl Default for Reach {
    fn default() -> Self {
        Self::UNBOUNDED
    }
}

/// One entry of the original's dynamic light pool (`0x102492E0`, 256 of
/// them), as the lighting pass at `0x1002F198` reads it.
///
/// **The law, as read.** For every model whose vertex array has any vertex
/// inside the axis-aligned box of half-size `radius` about `position`
/// (`0x1002EA96`), each vertex adds `sum(colour) × cos θ` to its intensity,
/// `θ` between its normal and the direction to the light (`0x1002F27A`–
/// `0x1002F2FF`), clamped to the full intensity. **There is no distance
/// falloff**: the box is the whole of the reach, and inside it the light is
/// Lambert only. The sixteen-bit devices take the summed colour as one
/// scalar and the eight-bit device the three channels apart
/// (`0x1002F359`); this rasteriser has one intensity and takes the sum.
///
/// **Per face, not per vertex, and against the face's centre.** This
/// rasteriser shades a face flat from its geometric normal, so the term is
/// evaluated once at the face's centre, and the box test is on that centre
/// rather than on the whole model's vertices. A face whose centre is just
/// outside the box while a corner is inside is unlit here and lit in the
/// original; that is the size of the approximation.
///
/// **One-sided, as both builds have it** (the owner's Q10 of the wave 4
/// review, 2026-10-12, a correction in both presets): a face is lit only
/// where its normal faces the light, `d · n > 0`. The 16-bit loops add only
/// past that compare (`0x1002F1C9` and `0x1002F359`, against `0.0` at
/// `0x10087DF0`), and so does the 8-bit build's per-face shade
/// (`0x10021F60`, the cosine `0x10040FC2` added at `0x100221C9` only when
/// positive). Until then this term took the `abs` the stand-in's
/// directional term takes, and lit a face from behind as from in front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    pub position: Vec3,
    /// Half the side of the box the light reaches: `+0x30` of the entry.
    pub radius: f32,
    /// The three channels, `+0x44..+0x4C`, in the original's scale where
    /// `1.0` is the full intensity.
    pub colour: [f32; 3],
    /// **A distance falloff in place of the box** (the owner's Q8 of the
    /// wave 4 review, 2026-10-12; `MERCS_LIGHT_FALLOFF=on` while it is
    /// judged): the light weighs `(1 - (d / radius)²)²` at distance `d`,
    /// nothing at the radius and beyond, so an impact lights the ground and
    /// walls round it rather than every face its box reaches. `false` is the
    /// original's box. See [`falloff_weight`].
    pub falloff: bool,
}

/// **The falloff's weight** at `distance` from a light of `radius`:
/// `(1 - (d / r)²)²`, one at the light, zero at the radius and beyond,
/// smooth at both ends.
#[must_use]
pub fn falloff_weight(distance: f32, radius: f32) -> f32 {
    if radius <= 0.0 {
        return 0.0;
    }
    let q = (distance / radius) * (distance / radius);
    if q >= 1.0 {
        return 0.0;
    }
    let w = 1.0 - q;
    w * w
}

impl PointLight {
    /// The radius as the shaders take it: negative for a light that falls
    /// off ([`Self::falloff`]), so one float carries both, and positive for
    /// the original's box.
    #[must_use]
    pub fn packed_radius(&self) -> f32 {
        if self.falloff {
            -self.radius
        } else {
            self.radius
        }
    }

    /// What this light adds to the intensity of a face with `normal` centred
    /// at `centre`, **per channel**, in `0..`: zero outside the box, else
    /// each channel's colour by the cosine where it is positive (the face
    /// turned toward the light), and nothing where it is not.
    ///
    /// **Three channels apart is the eight-bit device's law** —
    /// `0x1002F359`–`0x1002F4DB`, each of the light's three colour floats by
    /// the cosine into the vertex's `+0x30`, `+0x34` and `+0x38`, each
    /// clamped at 255 — so an explosion's `(0.6, 0.6, 0.2)` tints what it
    /// lights brown-yellow and a red laser's first bolt tints it red. The
    /// sixteen-bit devices' branch (`0x1002EDB8`) sums the colour into one
    /// scalar, which a caller reproduces by summing the colour onto every
    /// channel before it gets here; the client's `MERCS_LIGHT_CHANNELS=sum`
    /// does. This rasteriser summed until 2026-09-05 and lit every face in
    /// the box to white.
    #[must_use]
    pub fn term(&self, centre: Vec3, normal: Vec3) -> [f32; 3] {
        let d = self.position.minus(centre);
        if d.x.abs() > self.radius || d.y.abs() > self.radius || d.z.abs() > self.radius {
            return [0.0; 3];
        }
        let length = d.length();
        if length <= f32::EPSILON {
            return [0.0; 3];
        }
        // One-sided: a face turned away from the light takes none of it.
        let cosine = (normal.dot(d) / length).max(0.0);
        if !self.falloff {
            return self.colour.map(|channel| channel * cosine);
        }
        // The sphere inside the box: weighed by the falloff, nothing past it.
        let weight = falloff_weight(length, self.radius);
        self.colour.map(|channel| channel * cosine * weight)
    }
}

/// The dynamic term for one face: every light's [`PointLight::term`] summed,
/// per channel.
pub(crate) fn dynamic_term(lights: &[PointLight], centre: Vec3, normal: Vec3) -> [f32; 3] {
    lights.iter().fold([0.0; 3], |sum, light| {
        let term = light.term(centre, normal);
        [sum[0] + term[0], sum[1] + term[1], sum[2] + term[2]]
    })
}

/// The face's light per channel: the ambient and directional term, which
/// has no colour, plus the dynamic term's channel, clamped to full — the
/// original's clamp at 255 per channel (`0x1002F4E1`–`0x1002F52A`).
///
/// `ambient + (1 − ambient) × lambert` is the recovered expression and
/// [`Lighting::directional`] scales the second half of it. At the default of
/// one — every mission pass — the scale is the identity and this is the
/// expression as recovered; see that field for the one caller that turns it
/// down and why.
pub(crate) fn intensity_channels(lighting: &Lighting, lambert: f32, dynamic: [f32; 3]) -> [f32; 3] {
    let fixed = lighting.ambient + (1.0 - lighting.ambient) * lambert * lighting.directional;
    dynamic.map(|channel| (fixed + channel).clamp(0.0, 1.0))
}

/// Select authored mission lighting without changing the legacy kernel.
pub(crate) fn intensity_at(
    lighting: &Lighting,
    lambert: f32,
    dynamic: [f32; 3],
    normal: Vec3,
    position: Vec3,
) -> [f32; 3] {
    if let Some(scene) = lighting.scene {
        let fixed = scene.at(normal, position);
        std::array::from_fn(|i| (fixed[i] + dynamic[i]).clamp(0., 1.))
    } else {
        intensity_channels(lighting, lambert, dynamic)
    }
}

/// The centre of a polygon's live corners.
pub(crate) fn centre_of(positions: &[Vec3]) -> Vec3 {
    let count = positions.len().max(1) as f32;
    let sum = positions.iter().fold(Vec3::new(0.0, 0.0, 0.0), |acc, p| {
        Vec3::new(acc.x + p.x, acc.y + p.y, acc.z + p.z)
    });
    Vec3::new(sum.x / count, sum.y / count, sum.z / count)
}

/// A glow the original draws on the ground under a projectile's muzzle and
/// under an explosion: mark kinds `2` and `6` of the pool at `0x100D7B60`,
/// drawn by `0x1005CB49` only while dynamic lighting is on
/// (`0x1005D5AA`).
///
/// **Its shape, as read.** Four quads about the centre, each a fan from the
/// centre through a corner at `(±size, ±size)`, a tip at `±size × 1.5` on
/// one axis and the next corner; the centre vertex carries alpha `0x80` and
/// every rim vertex `0`, so the device's Gouraud alpha fades the colour
/// from half at the centre to nothing at the rim. Submitted untextured in
/// the mark's colour word at a reciprocal W of `1.0` (`0x1005CA1D`), which
/// puts it in front of the world like a sprite.
///
/// **This project tests it where it lies instead**, under the same
/// [`EffectDepth`] the sprites and particles take and with the pull of
/// [`GLOW_DEPTH_STEPS`], because a glow draped on a ridge's far side drawing
/// over the ridge is what the owner reported on 2026-09-11.
/// `MERCS_EFFECT_DEPTH=classic` restores the reciprocal W of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundGlow {
    pub centre: Vec3,
    /// The mark's `+0x2C`: half the square's side.
    pub size: f32,
    pub colour: [u8; 3],
    /// A height per rim point, in [`GroundGlow::rim_points`]'s order, when
    /// the glow is draped on the support under each of them; `None` is the
    /// flat square at the centre's height the mark pool draws. A labelled
    /// divergence of the client's, as the shadows' per-corner drape is.
    pub rim_heights: Option<[f32; 8]>,
}

impl GroundGlow {
    /// The eight rim points, in the order the stage fans them from the
    /// centre: a corner, a tip, a corner, a tip, round the square; flat at
    /// the centre's height, or at the draped heights where they are given.
    #[must_use]
    pub fn rim_points(&self) -> [Vec3; 8] {
        let s = self.size;
        let tip = s + s / GLOW_TIP_DIVISOR;
        let c = self.centre;
        let mut rim = [
            Vec3::new(c.x + s, c.y, c.z - s),
            Vec3::new(c.x + tip, c.y, c.z),
            Vec3::new(c.x + s, c.y, c.z + s),
            Vec3::new(c.x, c.y, c.z + tip),
            Vec3::new(c.x - s, c.y, c.z + s),
            Vec3::new(c.x - tip, c.y, c.z),
            Vec3::new(c.x - s, c.y, c.z - s),
            Vec3::new(c.x, c.y, c.z - tip),
        ];
        if let Some(heights) = self.rim_heights {
            for (point, height) in rim.iter_mut().zip(heights) {
                point.y = height;
            }
        }
        rim
    }
}

/// The centre's alpha, `0x43000000` in the mark's vertex at `0x1005CBED`,
/// carried across as the device vertex's alpha byte at `0x1005CAE7`.
pub const GLOW_CENTRE_ALPHA: f32 = 128.0 / 255.0;
/// The tip's reach beyond the corners: `size + size / [0x10088294]`, and the
/// divisor is two.
pub const GLOW_TIP_DIVISOR: f32 = 2.0;

/// The glows are drawn at this fraction of the frame's resolution on each
/// axis and composited up.
///
/// **A host choice, and the reason is fill rate.** The original submits
/// every mark as four alpha-blended quads to a device whose fill is free;
/// this rasteriser blends each covered pixel itself, and a profiled
/// chain-fire on `lut4scn1` put thirty to fifty glows on the ground at
/// once with the player's own passing under the eye, at up to 250 ms a
/// frame for the glows alone. A glow is a smooth gradient from half alpha
/// at its centre to nothing at its rim, which a quarter-resolution layer
/// sampled bilinearly reproduces to within a level or two, at a sixteenth
/// of the fill.
pub const GLOW_LAYER_DOWNSCALE: u32 = 4;

/// How far **towards the eye** a ground glow is tested from where it lies,
/// in the device steps [`DEVICE_DEPTH_STEP`] counts.
///
/// **A glow is a decal, not a card**, which is why this exists beside
/// [`SPRITE_NEAR_FACE`] rather than reusing it. A sprite stands in front of
/// the surface it is anchored to and is pulled by a fraction of its own
/// world size; a glow is draped *on* the support under it
/// (`Client::ground_glows`, `MERCS_GLOW_DRAPE=off` for the flat square), so
/// its centre and its eight rim points carry the ground's own height and the
/// compare against the ground is a tie. A world-space pull has no meaning
/// for a surface with no thickness; a depth-buffer pull does, and it is
/// exactly what [`Face::depth_offset_steps`] exists for.
///
/// **Two steps, where the road takes one against the floor.** One step is
/// already far wider than the interpolation difference between two coplanar
/// triangles, so the second step is not there for the tie: it is there for
/// the *chord*. The drape samples the support at nine points and the fan
/// between them is flat, so wherever a glow spans a terrain edge its
/// triangles cut below the surface they lie on, and that sag is a real
/// geometric depth rather than a rounding one. Two steps covers the gentle
/// case; a glow on a sharply convex ridge is not a depth-offset problem at
/// all and would want more rim points.
///
/// **Flat, not slope-scaled**, like the shadow's and for the same reason:
/// the blended paths of both devices apply `offset_steps` without the
/// gradient, and a larger offset is what would let a glow show through a
/// thin wall near the camera.
pub const GLOW_DEPTH_STEPS: f32 = 2.0;

/// Draw ground glows over the frame: each as eight triangles from its centre
/// with the alpha interpolated to nothing at the rim, source-over, tested
/// against the world where it lies and writing no depth — into a layer at
/// [`GLOW_LAYER_DOWNSCALE`], composited once. Returns how many glows wrote
/// a texel.
pub fn draw_glows(target: &mut Framebuffer, mvp: Mat4, glows: &[GroundGlow]) -> usize {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, &[]);
    Stage::new(&mut device, size).glows(&mut stats, mvp, glows);
    device.frame_boundary();
    stats.rasterised
}

/// One face of a shadow: the flattened copy of a model face the original
/// submits under an actor, and the height it is cast onto.
///
/// **The shadow is the light pool's mark kind `1`, and its drawing half is
/// the node walk.** The pool at `0x100D7B60` registers a kind-`1` mark for
/// every actor object at its init — the Mech classes' `0x1003844D` and the
/// static object's `0x100589C8`, handle kept at the object's `+0x140` — and
/// the mark's own four-vertex quad carries a class-`9` surface word whose
/// dispatcher arm (`0x10053146`) calls `0x1005D52C`. That routine's kind-`1`
/// arm, with the shadow option `[0x1009F71C]` on, calls `0x1005D44E` on the
/// owner's root node: it walks the node tree, re-skins each node's geometry
/// (`0x1005AB44`) and hands every face to `0x1005D2EC`, which copies the
/// world `X` and `Z`, substitutes `Y`, and submits through `0x1005C979`.
///
/// So the mark is not a blob and the node walk is not a separate feature:
/// `0x1005D2EC`'s only caller is `0x1005D44E`, whose only caller outside its
/// own recursion is that kind-`1` arm. They are one feature, and this is its
/// face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// The owner's face in **world** space, as the re-skin leaves it. The
    /// `Y` of these is the model's own and is read only by
    /// [`casts_shadow`]; what is drawn takes its `Y` from
    /// [`Self::heights`].
    pub corners: [Vec3; MAX_FACE_CORNERS],
    /// The height each corner is cast onto, in [`Self::corners`] order.
    ///
    /// **The original has one height for the whole shadow** — the mark's
    /// `+0x18`, which `0x1005D2EC` substitutes into every corner alike — and
    /// this is per corner, which is a divergence and is labelled as one. See
    /// [`Shadow::flat`] for the original's own shape, and `MERCS_SHADOW_DRAPE`
    /// in `mercs-client` for the lever that restores it.
    ///
    /// **Why it diverges.** A single height makes the shadow a flat plane,
    /// and the ground under a Mech is not flat; depth-tested against the
    /// world — which the owner's first flight settled that it must be, see
    /// [`rasterise_shadow`] — the terrain then cuts a bite out of the uphill
    /// side of the silhouette. That reads as the shadow clipping *into* the
    /// hill rather than lying on it, and it was reported as a fault the first
    /// time it was flown. The original's own z-buffered device drew the same
    /// bite; its other two devices drew the shadow whole and in front, and
    /// neither of those is a shadow that lies on the ground. Sampling the
    /// support under each corner is the only arrangement that both lies on
    /// the ground and goes behind a building, so it is the one built.
    pub heights: [f32; MAX_FACE_CORNERS],
    /// How many of [`Self::corners`] are live. Fewer than three draws
    /// nothing, as `0x1005C979`'s own `count < 3` return does.
    pub count: usize,
}

impl Shadow {
    /// A shadow cast onto **one** height, as the original's mark carries it.
    ///
    /// This is the faithful shape and the one the tests below pin. The client
    /// drapes instead; see [`Shadow::heights`].
    #[must_use]
    pub fn flat(corners: [Vec3; MAX_FACE_CORNERS], count: usize, height: f32) -> Self {
        Self {
            corners,
            heights: [height; MAX_FACE_CORNERS],
            count,
        }
    }
}

/// The alpha every shadow vertex carries.
///
/// `0x1005D2EC` writes `0x43000000` — `128.0` — into each flattened vertex's
/// `+0x20`, and `0x1005CAE7` turns exactly that value into the device
/// vertex's alpha byte `0x80`. Unlike a glow, which fades from its centre,
/// every corner carries it, so a shadow polygon is a flat half.
pub const SHADOW_ALPHA: f32 = 128.0 / 255.0;

/// How far a shadow is lifted off the surface it lies on: `[0x10088298]`,
/// added at `0x1005D3EE`.
pub const SHADOW_GROUND_BIAS: f32 = 5.0;

/// The `Y` a shadow is drawn at, given the owner's support height — the
/// object's `+0x74`, which the physical update fills from the support query
/// `0x100186B1` and `0x1005C154` copies into the mark's `+0x18` every frame.
///
/// **The zero case is the original's, not a shortcut.** `0x1005D3CF` compares
/// the mark's `+0x18` against `[0x10088288]` = `0.0` and takes the bias only
/// when they differ, so a body standing on the world plane casts its shadow
/// at exactly `0` and one standing on terrain casts it five units above.
///
/// It is there for the static object. The object initialiser `0x10015B3C`
/// zeroes `+0x74` at creation and **none of class 3's four methods ever
/// writes it again** — only the Mech classes' physical update does, from the
/// support query at `0x100391FA` and `0x10039588` — so a building's shadow is
/// cast onto `Y = 0` however high the ground under it stands, and this branch
/// is the one it takes.
#[must_use]
pub fn shadow_height(support: f32) -> f32 {
    if support == 0.0 {
        0.0
    } else {
        support + SHADOW_GROUND_BIAS
    }
}

/// How far a shadow is pulled **towards** the camera before its depth
/// compare, in whole steps of the original's own depth buffer — the same unit
/// [`Face::depth_offset_steps`] pushes a road away by, for the mirror-image
/// reason.
///
/// **Without it the depth test is unusable**, because a shadow at
/// `shadow_height(0.0)` lies in the *same plane* as the floor it is cast onto
/// — the zero case takes no five-unit lift — while being a different set of
/// triangles, so the two screen-space interpolations disagree in the last bits
/// and `LESSEQUAL` throws the shadow away a pixel at a time. Measured over a
/// coplanar floor at three camera heights: 36 per cent of the shadow survives
/// from above and **none of it** from near the ground. With one step, all of
/// it at all three.
///
/// One step and no more, because that is the width of a tie on the original's
/// own device: [`DEVICE_DEPTH_STEP`] is one part in 65,535 of a view that
/// reaches millions of units, so a shadow and the floor under it landed in one
/// bucket there and the draw order decided them. A surface the original could
/// not have separated from a shadow is not separated here either.
///
/// **Flat, where [`Face::depth_offset_steps`] is slope-scaled** — and that is
/// a measurement, not an oversight. The face path needs the gradient because
/// it separates two *authored* surfaces by pushing one of them away, which is
/// a tight margin on a floor that reaches the camera's feet. Here a whole
/// device step is far wider than the disagreement: adding the gradient changed
/// nothing at four cameras, including one whose floor runs to within a couple
/// of hundred units of the eye. It is left out because a *larger* offset is
/// not free — it is exactly what would let a shadow show through a thin wall
/// near the camera, which is the fault this depth test exists to fix.
///
/// It recovers nothing where the ground genuinely stands above the shadow's
/// plane, and it is not meant to.
pub const SHADOW_DEPTH_STEPS: f32 = 1.0;

/// Whether a face casts a shadow: `0x1005D2F5`–`0x1005D30C` culls a face
/// whose world normal's `Y` is below `[0x10088288]` = `0.0`, so only the
/// upward-facing half of a body reaches the ground.
///
/// **The sign is the archive's own.** The original stores a model-space
/// normal in the face record at `+0x08`, which the re-skin rotates into
/// `+0x14`; this project's meshes carry no authored normal, so the normal is
/// the geometric one. That is only usable if the archive's winding is
/// consistent, and it is: the signed volume of every one of the 86 parts of
/// six shipped chassis is positive, so `(v1 − v0) × (v2 − v0)` points out of
/// the body. `corpus_winding` holds it up.
#[must_use]
pub fn casts_shadow(corners: &[Vec3]) -> bool {
    if corners.len() < 3 {
        return false;
    }
    let normal = corners[1]
        .minus(corners[0])
        .cross(corners[2].minus(corners[0]));
    normal.y >= 0.0
}

/// Draw the shadows: each face flattened onto the heights it carries and
/// filled black at [`SHADOW_ALPHA`], depth-tested against the world and
/// writing no depth of its own.
///
/// **Each face blends once and faces blend over one another.** The original
/// submits one polygon per face, so a polygon's own interior is blended once
/// however the device fans it — reproduced here by the top-left rule on the
/// fan's shared edges — while two faces that overlap on the ground are two
/// submissions and darken twice. A Mech's shoulders over its legs really do
/// print a darker patch, and flattening the silhouette to one layer would be
/// a different picture.
///
/// Returns how many shadows wrote a pixel.
pub fn draw_shadows(target: &mut Framebuffer, mvp: Mat4, shadows: &[Shadow]) -> usize {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, &[]);
    Stage::new(&mut device, size).shadows(&mut stats, mvp, shadows);
    device.frame_boundary();
    stats.rasterised
}

/// How many triangles a draw call consumed, and why the rest were dropped.
///
/// Counts are per **submitted** triangle, not per piece: a triangle the near
/// plane splits in two is one `rasterised` and one `clipped_near_plane`, so the
/// totals stay comparable with `submitted`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DrawStats {
    pub submitted: usize,
    pub rasterised: usize,
    /// Rejected because **every** vertex lay at or behind the near plane, which
    /// means the triangle is wholly behind the camera and contributes nothing.
    pub rejected_near_plane: usize,
    /// Split by the near plane and rasterised as the part in front of it.
    ///
    /// This is not a fault. It is expected the moment the camera sits inside
    /// the world, which is what M3 is; it is reported because a large count on
    /// a camera that should be outside its subject says the view is wrong.
    pub clipped_near_plane: usize,
    /// Rejected because the clip volume's **side** planes left nothing, which
    /// means the triangle is beside the view rather than behind it.
    ///
    /// Kept apart from `rejected_near_plane` because the two say different things
    /// about a view: everything off to one side is ordinary, and everything
    /// behind the camera is a camera pointing the wrong way.
    pub rejected_off_screen: usize,
    /// Rejected for zero screen area.
    pub degenerate: usize,
    /// Rejected because **every** corner lay beyond the pass's far distance,
    /// which is the face emitter's own test (`0x100570CE`–`0x1005713C`: a
    /// corner deeper than `[0x100B67F8]` takes flag `2`, and a face whose
    /// corners all carry it returns `3`). See [`Reach`].
    pub rejected_far: usize,
    /// Rejected because the face turned away from the camera, or lay
    /// exactly edge-on to it: the emitter's own test, at `0x10056F85`. See
    /// [`Reach::eye`]. Zero for a pass drawn with no eye.
    pub rejected_back_facing: usize,
    /// Fragments inside a triangle that reached the depth compare. An
    /// instrument: with `pixels_written` it says whether a pass's time is in
    /// its faces or in its pixels.
    pub pixels_tested: u64,
    /// Fragments that passed the depth compare and were written.
    pub pixels_written: u64,
}

impl DrawStats {
    /// Sum another pass's counts into this one, every field.
    pub fn add(&mut self, other: &Self) {
        self.submitted += other.submitted;
        self.rasterised += other.rasterised;
        self.rejected_near_plane += other.rejected_near_plane;
        self.clipped_near_plane += other.clipped_near_plane;
        self.rejected_off_screen += other.rejected_off_screen;
        self.degenerate += other.degenerate;
        self.rejected_far += other.rejected_far;
        self.rejected_back_facing += other.rejected_back_facing;
        self.pixels_tested += other.pixels_tested;
        self.pixels_written += other.pixels_written;
    }
}

/// The original's depth compare, recovered rather than chosen.
///
/// `grDepthBufferFunction(3)` at `0x10001B24` in `zglide.dll` is
/// `GR_CMP_LEQUAL`, so a fragment at exactly the depth already in the buffer
/// **wins**. Combined with the frame order at `0x1004C64C` — ground quad first,
/// scene second — that is what puts a road drawn at `y = 0` over a floor drawn
/// at `y = 0`.
///
/// It is a constant rather than a branch because there is nothing to select: the
/// name exists so the test below reads as a recovered rule instead of an
/// arbitrary inequality.
pub const DEPTH_TEST_IS_LESS_OR_EQUAL: bool = true;

/// One step of the original's depth buffer, in this buffer's normalised depth.
///
/// The device configuration block records a **depth-range denominator of
/// 65,535** at `+0x44`, confirmed by three independent readers, one in each
/// plugin — see
/// `docs/reverse-engineering/renderer-plugin-interface.md`. So the original
/// resolves depth into 65,535 steps and anything finer than one of them is a
/// tie there whatever it is here.
///
/// [`Face::depth_offset_steps`] is counted in these.
pub const DEVICE_DEPTH_STEP: f32 = 1.0 / 65_535.0;

/// One half-space of the clip volume.
///
/// The near plane is here because the perspective divide cannot be done without
/// it. **The four side planes are here for precision**, which is a different
/// reason and the one that matters: a triangle that survives the near plane can
/// still project hundreds of thousands of pixels across, and the depth
/// interpolation below is affine in *screen* space — so a screen-space extent
/// far larger than the screen spends all of an `f32`'s significand on geometry
/// nobody can see and has none left for the part that is visible. Clipping to
/// the sides bounds that extent by the framebuffer.
///
/// The far plane is deliberately absent. Nothing needs it: a vertex beyond it
/// has a normalised depth above `1` and simply loses no test it would otherwise
/// win, where clipping to it would remove a backdrop that the projection was
/// built wide enough to include.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ClipPlane {
    Near,
    Left,
    Right,
    Bottom,
    Top,
}

/// The order the planes are applied in. It does not affect the *geometry* — the
/// intersection of half-spaces is what it is — but it is not free, because the
/// texel normalisation runs between the two groups below. See [`NEAR_PLANE`].
pub(crate) const CLIP_PLANES: [ClipPlane; 5] = [
    ClipPlane::Near,
    ClipPlane::Left,
    ClipPlane::Right,
    ClipPlane::Bottom,
    ClipPlane::Top,
];

/// **The engine's own clip**, and the only one that happens before texel
/// coordinates are normalised.
///
/// The original splits clipping across the renderer boundary and the two halves
/// sit on opposite sides of [`crate::texture::normalise_face`]:
///
/// ```text
/// engine   project  ->  clip in depth  ->  normalise texels  ->  submit pixels
/// device                                                         clip to the rectangle
/// ```
///
/// The engine projects — `docs/formats/render-vertex.md`, *Coordinate space*:
/// what crosses the boundary is screen-space pixels, so the projection, the
/// depth clip and the normalisation at `0x10001081` are all upstream of it. The
/// **four-plane Sutherland–Hodgman clip against a screen rectangle belongs to
/// the plugin** — same document, *Clipping* — so it runs on coordinates that
/// have already been divided and rebased.
///
/// That ordering is load-bearing rather than incidental, because path A of the
/// normalisation rebases V on the *minimum V of the run it is handed*. Rebase
/// after the rectangle clip and the origin of a face's texture depends on where
/// the screen edges happen to cut it, so the image slides across the surface as
/// the camera turns. On a Mech-sized face that is invisible; on a backdrop, whose
/// every face is cut by the frame at all times, it is the whole sky sliding.
pub(crate) const NEAR_PLANE: [ClipPlane; 1] = [ClipPlane::Near];

/// **The device's own clip**, on already-normalised coordinates. The
/// submission stage still runs it in clip space before the divide, as this
/// rasteriser always did, so that a generated corner's fog is computed
/// from its own depth rather than lerped from the corners off the frame;
/// the software device's rectangle clip then finds nothing to cut. Whether
/// the fog across a clipped face should be the device's screen-linear one
/// instead is a picture question the plan's harness measures, not one this
/// stage decides. See [`NEAR_PLANE`] for why the split exists at all.
pub(crate) const SIDE_PLANES: [ClipPlane; 4] = [
    ClipPlane::Left,
    ClipPlane::Right,
    ClipPlane::Bottom,
    ClipPlane::Top,
];

/// The most corners a submitted face can carry.
///
/// Seven, because a wide `POLY` face record physically stores seven index
/// slots. See `docs/formats/poly.md`, *Face record and its variable stride*.
pub const MAX_FACE_CORNERS: usize = 7;

/// A polygon gains at most one corner per plane, so five planes bound a
/// seven-corner face at twelve. This is why the buffers are fixed rather than
/// heap.
pub(crate) const MAX_CORNERS: usize = MAX_FACE_CORNERS + CLIP_PLANES.len();

/// Signed distance from one clip plane. Positive is inside.
///
/// With the `−1..1` mapping [`Mat4::perspective`] produces, the volume is
/// `−w ≤ x, y, z ≤ w`, so each face is one of these six sums and a vertex is
/// inside a face exactly when its sum is positive.
fn plane_distance(plane: ClipPlane, clip: &[f32]) -> f32 {
    match plane {
        ClipPlane::Near => clip[2] + clip[3],
        ClipPlane::Left => clip[0] + clip[3],
        ClipPlane::Right => clip[3] - clip[0],
        ClipPlane::Bottom => clip[1] + clip[3],
        ClipPlane::Top => clip[3] - clip[1],
    }
}

/// Signed distance from the near plane in clip space.
///
/// With the `−1..1` depth mapping [`Mat4::perspective`] produces, the near
/// plane is `z = −w`, so a vertex is in front of it exactly when `z + w > 0`.
/// Testing `w > 0` instead — as this rasteriser did while the camera always sat
/// outside its subject — tests the *eye* plane, which lets a vertex between the
/// eye and the near plane through with a normalised depth below `−1` and a
/// screen position that diverges as `w` approaches zero.
pub(crate) fn near_distance(clip: [f32; 4]) -> f32 {
    plane_distance(ClipPlane::Near, &clip)
}

/// A clip-space corner: `x`, `y`, `z`, `w`, then the corner's two texel
/// coordinates.
///
/// The texel pair travels **inside** the clipped corner rather than beside it
/// because the clipper generates corners the source geometry does not have, and
/// a generated corner needs a texel pair as much as it needs a position. That
/// is not this rasteriser's invention: the original's own clippers interpolate
/// the pair at every stage, and their doing so is one of the two corroborations
/// that identified the halfwords as texel coordinates in the first place — a
/// clipper has no reason to interpolate an index, a flag or a count.
///
/// Interpolating them linearly **here**, before the perspective divide, is what
/// makes them perspective-correct later. The lerp parameter in homogeneous clip
/// space is the projective one; the same interpolation done after the divide
/// would be affine and would warp.
/// **Its width is a parameter**, because one pass carries more through the
/// clip than the rest do. Every caller but one uses [`CLIP_WIDTH`], the six
/// slots described above, and pays exactly what it paid when the width was
/// written into the type. The hangar's smooth pass uses [`SMOOTH_WIDTH`],
/// which adds the three light channels so that a corner the clipper *generates*
/// carries an interpolated light as it carries an interpolated texel pair — the
/// same argument as the paragraph above, applied to the one pass that has a
/// light per corner rather than per face. See
/// [`crate::submit::Stage::faces_smooth`].
pub(crate) type ClipCorner<const N: usize = CLIP_WIDTH> = [f32; N];

/// `x`, `y`, `z`, `w`, and the two texel coordinates: what every pass that
/// shades a face flat carries.
pub(crate) const CLIP_WIDTH: usize = 6;

/// [`CLIP_WIDTH`] and the three light channels, for the smooth pass.
pub(crate) const SMOOTH_WIDTH: usize = 9;

fn lerp_corner<const N: usize>(a: ClipCorner<N>, b: ClipCorner<N>, t: f32) -> ClipCorner<N> {
    let mut out = [0.0f32; N];
    for i in 0..N {
        out[i] = a[i] + (b[i] - a[i]) * t;
    }
    out
}

#[cfg(test)]
/// Sutherland–Hodgman against the clip volume, in homogeneous clip space so no
/// perspective divide has happened yet and the interpolation is linear.
///
/// A triangle wholly inside comes back **unchanged and in its own order**: the
/// walk copies a vertex when it is inside and adds nothing when no edge crosses,
/// so an untouched triangle is not reinterpolated into an approximation of
/// itself.
///
/// Every surviving vertex has `w ≥ near`, because `z + w > 0` is `z_eye < −near`
/// for this projection. That is the property the rasteriser relies on: after
/// clipping, the perspective divide cannot blow up. Every surviving vertex also
/// satisfies `|x| ≤ w` and `|y| ≤ w`, which is the property the *depth*
/// interpolation relies on: it puts the projected triangle inside the
/// framebuffer, where an affine interpolation over `f32` can still resolve it.
fn clip_polygon(corners: &[ClipCorner]) -> ([ClipCorner; MAX_CORNERS], usize) {
    clip_against(corners, &CLIP_PLANES)
}

/// [`clip_polygon`] against a chosen subset of the volume, which is what lets
/// the near clip and the side clips sit on opposite sides of the texel
/// normalisation. See [`NEAR_PLANE`].
pub(crate) fn clip_against<const N: usize>(
    corners: &[ClipCorner<N>],
    planes: &[ClipPlane],
) -> ([ClipCorner<N>; MAX_CORNERS], usize) {
    let mut polygon = [[0.0f32; N]; MAX_CORNERS];
    let mut count = corners.len().min(MAX_CORNERS);
    polygon[..count].copy_from_slice(&corners[..count]);

    for plane in planes.iter().copied() {
        let mut kept = [[0.0f32; N]; MAX_CORNERS];
        let mut keeping = 0;
        for index in 0..count {
            let current = polygon[index];
            let next = polygon[(index + 1) % count];
            let d_current = plane_distance(plane, &current);
            let d_next = plane_distance(plane, &next);
            // Strictly greater than zero, so `d_current − d_next` is at least
            // `d_current` on a crossing edge and the parameter stays in `(0, 1]`.
            // A tolerance here would not have that guarantee.
            if d_current > 0.0 {
                kept[keeping] = current;
                keeping += 1;
            }
            if (d_current > 0.0) != (d_next > 0.0) {
                kept[keeping] = lerp_corner(current, next, d_current / (d_current - d_next));
                keeping += 1;
            }
        }
        polygon = kept;
        count = keeping;
        // Nothing survives this plane, so nothing survives the volume. Returning
        // here rather than continuing keeps the `% count` above from dividing by
        // zero.
        if count < 3 {
            return (polygon, 0);
        }
    }
    (polygon, count)
}

#[cfg(test)]
/// The triangle-shaped face of [`clip_polygon`], for the untextured path and
/// for the tests that pin the clipper's corner counts.
fn clip_frustum(triangle: &[[f32; 4]; 3]) -> ([[f32; 4]; MAX_CORNERS], usize) {
    let attributed: [ClipCorner; 3] = std::array::from_fn(|i| {
        let c = triangle[i];
        [c[0], c[1], c[2], c[3], 0.0, 0.0]
    });
    let (clipped, count) = clip_polygon(&attributed);
    let mut polygon = [[0.0f32; 4]; MAX_CORNERS];
    for (out, corner) in polygon.iter_mut().zip(clipped.iter()) {
        out.copy_from_slice(&corner[..4]);
    }
    (polygon, count)
}

/// Rasterise triangles through `mvp` into `target`.
pub fn draw(
    target: &mut Framebuffer,
    mvp: Mat4,
    triangles: &[Triangle],
    lighting: Lighting,
) -> DrawStats {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, &[]);
    Stage::new(&mut device, size).triangles(&mut stats, mvp, triangles, lighting);
    device.frame_boundary();
    stats
}

/// One face as the original submits one: a convex run of corners, fanned from
/// corner 0.
///
/// **A face rather than a triangle, deliberately.** The submission contract is
/// a run of `n` corners expanded into `n − 2` triangles anchored at corner 0 —
/// confirmed from two independently written plugin emitters, so it is a
/// property of the interface and not a device convention. More to the point,
/// one recovered rule is *about* the run: for an image whose mode word is
/// non-zero the engine rebases every corner's V on the minimum V **of the run
/// being submitted**. Fan first and rebase per triangle and a quad's two halves
/// disagree along their shared diagonal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub positions: [Vec3; MAX_FACE_CORNERS],
    /// Each corner's archive texel coordinates, in `positions` order and
    /// **unnormalised** — absolute texel counts, which routinely exceed the
    /// image's dimensions because a face may tile its image hundreds of times.
    /// [`draw_faces`] normalises them, because normalising needs the bound
    /// image and needs to happen after clipping.
    pub texels: [[f32; 2]; MAX_FACE_CORNERS],
    /// How many of the arrays above are live. Fewer than three draws nothing,
    /// which is what the original's submission does too and is not an error.
    pub corners: usize,
    /// The colour drawn when no image resolves.
    ///
    /// Not a tint under the image and not a fallback texture: the flat path is
    /// kept whole, so an unbound face renders exactly as it did before there
    /// was a textured path at all.
    pub albedo: [u8; 3],
    /// Index into the image slice [`draw_faces`] is given, or `None` for a face
    /// whose class carries no image and for one whose image did not resolve.
    pub image: Option<usize>,
    /// The face's texture channel, already biased by `+0x100` as the runtime
    /// table is addressed — `mercs_assets::mesh::MeshFace::biased_channel`.
    ///
    /// It is carried because the channel, not only the image, chooses the
    /// normalisation: see [`crate::texture::ANIMATED_SKY_CHANNEL`]. Zero on a
    /// face built by [`Face::triangle`], which is not a channel any textured
    /// face can name — a biased channel is at least `0x100` — so an untextured
    /// face cannot fall into a channel's arm by omission.
    pub channel: u16,
    /// Whether [`Face::texels`] already hold **image repeats** rather than
    /// absolute texel counts, so that [`crate::texture::normalise_face`] must
    /// not run on them.
    ///
    /// **False for everything the archive holds, and true for the ground
    /// quad.** A `POLY` face carries absolute counts and the engine normalises
    /// them at submission — that is `0x10001081`, and the whole of
    /// [`crate::texture::normalise_face`]. The ground path does not go through
    /// it: `0x1005521B` divides each corner's world coordinate by the tile-extent
    /// chain's `repeat_span` itself, and the submitter at `0x10001ACD` copies
    /// the pair into the vertex verbatim with no call to the normaliser at all.
    ///
    /// So this is not a convenience flag. Normalising the ground's coordinates a
    /// second time would divide them by the image's dimensions and stretch one
    /// tile of floor across a hundred and twenty-eight, and rebasing `V` on the
    /// polygon minimum — which is what a mode-nonzero image would ask for —
    /// would additionally re-anchor the floor to wherever the frame happens to
    /// cut it, which is the fault the sky work spent a session on.
    pub texels_normalised: bool,
    /// The authored ground quad uses its distinct fixed-light consumer.
    pub ground_light: bool,
    /// How far this face is pushed **away from the camera** before the depth
    /// test, in whole steps of the original's own depth buffer.
    ///
    /// **Zero for everything the archive holds, and one for the ground quad.**
    ///
    /// It exists because two surfaces can be exactly coplanar and the original's
    /// device does not mind while this rasteriser does. `bet1scn1` authors **574
    /// road and pavement triangles at exactly `y = 0`**, in the same plane as
    /// the ground quad to the bit; `bet3scn1` authors 464 more.
    ///
    /// The original settles them with two properties this rasteriser does not
    /// share:
    ///
    /// - **the depth compare is less-or-equal**, and the frame at `0x1004C64C`
    ///   draws the ground quad *first* and the scene second, so a tie goes to
    ///   the road. Confirmed on both plugins that compare depth at all —
    ///   `grDepthBufferFunction(3)` in `zglide.dll` and
    ///   `SetRenderState(D3DRENDERSTATE_ZFUNC, D3DCMP_LESSEQUAL)` in
    ///   `dx5draw.dll`, an immediate in both. That half is reproduced directly;
    ///   see [`DEPTH_TEST_IS_LESS_OR_EQUAL`];
    /// - **the buffer resolves 65,535 steps.** The engine's device configuration
    ///   block records that denominator at `+0x44`, read by all three plugins,
    ///   so two coplanar surfaces land in one bucket and *tie exactly* — which
    ///   is what makes the compare's tie-break decide them at all.
    ///
    /// This buffer holds `f32` normalised depth, which is some four hundred
    /// times finer, so the two surfaces do not tie: they are interpolated from
    /// endpoints 640,000 units apart and a few thousand apart respectively, and
    /// disagree in the last bits. The tie-break never runs and the road flickers
    /// against the floor as the camera moves.
    ///
    /// So the offset is **one step of the original's depth buffer**, which is a
    /// recovered magnitude rather than a tuned one: a surface this rasteriser
    /// would separate but the original's device would not is pushed to the far
    /// side of the tie, exactly where `GR_CMP_LEQUAL` and the draw order put it.
    /// It is a divergence in mechanism and not in outcome, and quantising the
    /// whole buffer instead would reproduce the mechanism and lose far more:
    /// this projection reaches four million units where the device's own limit
    /// is 50,000, so 65,535 buckets spread over it would sort the far field by
    /// draw order.
    ///
    /// **This is the answer here rather than a stand-in for one.** An earlier
    /// note called a W-buffer the honest fix, on the grounds that
    /// `grDepthBufferMode(2)` is recovered behaviour. Reading the other two
    /// plugins retired that: `dx5draw.dll` uses an ordinary Direct3D z-buffer
    /// and `zredline.dll` has **no depth buffer at all** — every one of its
    /// seven Z entry points is resolved and never called. W-buffering is one
    /// device's choice out of three, so adopting it would be picking a device
    /// rather than reproducing the engine. See
    /// `docs/reverse-engineering/renderer-plugin-interface.md`.
    ///
    /// **A step is not a fixed distance, and the offset follows the surface's
    /// own gradient as well.** Measured on `bet1scn1`: with a flat one-step
    /// offset the floor still took 16,982 pixels from the road, all of them in
    /// the bottom fifth of the frame, and all by less than one further step. That
    /// is where the floor's depth changes fastest per pixel — it is rushing
    /// toward the camera — and a normalised depth that moves that fast is where a
    /// sampling difference of a fraction of a pixel becomes a depth difference of
    /// a whole step. So the offset is `steps * (one step + the polygon's own
    /// depth gradient per pixel)`, which is the ordinary slope-scaled form and
    /// costs a small constant everywhere the gradient is gentle.
    pub depth_offset_steps: f32,
    /// **How hurt the body section this face belongs to is**, `0` untouched
    /// and `15` stripped, folded into the face's light by
    /// [`DamageAppearance::applied`].
    ///
    /// Zero for everything that is not part of a Mech. The original does not
    /// carry it on a face either: `0x1005B367` writes the level into the
    /// **node descriptor** of every node tagged to the section, and the
    /// surface filter reads it back off the descriptor of the node it is
    /// filtering (`0x1001B5A6`). A face here is already the product of a part
    /// node, so the level rides on the face rather than on a descriptor the
    /// draw would have to look up again.
    pub damage_level: u8,
    /// **The image enhancement view's line colour**, or `None` for a face
    /// drawn as it always is.
    ///
    /// Render mode 1 (`0x1006A1D1`, *Image enhancement engaged*) gives most
    /// faces a palette index from their node (`0x1001B11A`) and the draw
    /// dispatch (`0x10055869`) then draws each such face **twice**: filled
    /// with index 0, and again as the untextured line class in that index.
    /// A face carrying a colour here is drawn the same way by
    /// `crate::submit::Stage::faces`: a black fill, then its edges.
    pub outline: Option<[u8; 3]>,
    /// The three corners the face's normal is taken from, positions within
    /// [`Face::positions`]: `mercs_assets::mesh::normal_corners`, which is the
    /// loader's own choice. `[0, 1, 2]` for a triangle and for any face this
    /// project builds itself.
    pub normal_corners: [u8; 3],
    /// **A class 0 or class 1 surface word the stage draws from its
    /// palette** (wave 5, E6), or `None` for a face drawn from its albedo:
    /// with [`crate::submit::Stage::palette`] set, a class 0 word's entry
    /// whatever the light and a class 1 word's ramp at the entry the face's
    /// light chooses, each at full intensity, as both builds' surface filter
    /// and dispatcher draw them ([`crate::palette_shade`]). Only the stage
    /// reads it, so a client keeps such a face off any other path. `None`
    /// on everything the archive's faces are assembled into.
    pub palette_word: Option<u16>,
}

impl Face {
    /// A three-corner face with no image, which is what the flat path draws.
    pub fn triangle(positions: [Vec3; 3], albedo: [u8; 3]) -> Self {
        let mut face = Self {
            positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
            texels: [[0.0; 2]; MAX_FACE_CORNERS],
            corners: 3,
            albedo,
            image: None,
            channel: 0,
            texels_normalised: false,
            ground_light: false,
            depth_offset_steps: 0.0,
            damage_level: 0,
            outline: None,
            normal_corners: [0, 1, 2],
            palette_word: None,
        };
        face.positions[..3].copy_from_slice(&positions);
        face
    }

    /// The corners this face actually has, which is `corners` of `positions`.
    ///
    /// Public because a caller that builds faces has to be able to check the
    /// winding it built, and a test that could not would be checking the
    /// emitter against itself.
    #[must_use]
    pub fn live_positions(&self) -> &[Vec3] {
        &self.positions[..self.corners.min(MAX_FACE_CORNERS)]
    }

    /// **The face's normal, from the corners the original's loader chose**,
    /// unnormalised: what the back-face test and the flat Lambert term read.
    /// `None` for a face of fewer than three corners. Corners out of range fall
    /// back to the first three. See `mercs_assets::mesh::normal_corners`.
    #[must_use]
    pub fn normal(&self) -> Option<Vec3> {
        let live = self.live_positions();
        if live.len() < 3 {
            return None;
        }
        let [a, b, c] = self.normal_corners.map(usize::from);
        let (a, b, c) = if a.max(b).max(c) < live.len() {
            (a, b, c)
        } else {
            (0, 1, 2)
        };
        Some(crate::device::winding_normal(live[a], live[b], live[c]))
    }
}

/// A face carrying **a normal at every corner**, for the one pass that shades
/// between them.
///
/// # Why this is a second type rather than a field on [`Face`]
///
/// Corner normals are eight `Vec3` — ninety-six bytes — on a record that a
/// mission moves by the hundred thousand and that every pass in this project
/// but one has no use for. The submission stage reads [`Face`] in its hot loop
/// and the cost of widening it would be paid on every mission frame to serve
/// scenery that a mission never draws. So the smooth pass carries its own
/// record, and [`Face`] is exactly what it was.
///
/// # What it is for, and what it is not
///
/// **It is not a repair of the flat shading.** `mercs_render::submit::faces`
/// computes one normal, one Lambert term and one dynamic term per face and
/// writes that single intensity to every vertex of the fan, because that is
/// what the original does; nothing in this type changes that and no mission
/// reaches it. It exists for `mercs_client::bay`, the shell's authored Mech
/// bay, which reproduces nothing and is reached only from the campaign shell.
/// ADR 0022 is where that line is drawn and why.
///
/// # What it buys, stated as the measurement that motivated it
///
/// A [`PointLight`] is evaluated at a face's **centre** on the flat path, so a
/// light pools across a surface only if the surface is cut into faces small
/// enough to sample it: a floor of one quad takes one light value, and a floor
/// meant to catch a pool of light has to be a grid. Here the term is evaluated
/// at each corner and the device interpolates between them, so a pool falls off
/// across a quad without the quad being subdivided at all.
///
/// # Faceted geometry costs nothing to express
///
/// A corner normal is not an instruction to look round. A box whose every
/// corner carries its own face's normal shades exactly as the flat path would
/// shade it — the three corners agree, and interpolating between equal values
/// is those values. So a scene that wants crisp facets and soft light pools
/// asks for both by writing the face normal at every corner, which is what
/// `mercs_client::bay` does for everything it does not mark `smooth`.
#[derive(Debug, Clone, Copy)]
pub struct SmoothFace {
    pub face: Face,
    /// The normal at each corner, in [`Face::positions`] order and expected
    /// normalised. Corners past [`Face::corners`] are not read.
    pub normals: [Vec3; MAX_FACE_CORNERS],
}

impl SmoothFace {
    /// A face whose every corner carries the face's own winding normal: the
    /// faceted case, which is most of a Mech bay.
    ///
    /// The winding normal is taken from the corners the loader chose, exactly as
    /// the flat path's back-face test and Lambert term take it, so a face built
    /// this way and the same face on the flat path light identically under a
    /// directional light. They differ only where a [`PointLight`] reaches,
    /// which is the whole point.
    #[must_use]
    pub fn faceted(face: Face) -> Self {
        let normal = face
            .normal()
            .map_or(Vec3::new(0.0, 1.0, 0.0), |normal| normal.normalised());
        Self {
            face,
            normals: [normal; MAX_FACE_CORNERS],
        }
    }

    /// The light at one corner, per channel: the ambient and directional term
    /// from **that corner's** normal, plus every point light's term evaluated
    /// at **that corner's** position, clamped to full.
    ///
    /// This is [`intensity_channels`] over [`dynamic_term`] with the corner
    /// standing where the face's centre stands on the flat path, and nothing
    /// else about the law differs. A face whose corners share one normal
    /// therefore reaches the same directional term the flat path reaches.
    #[must_use]
    pub fn corner_light(&self, lighting: &Lighting, light: Vec3, corner: usize) -> [f32; 3] {
        let normal = self.normals[corner.min(MAX_FACE_CORNERS - 1)];
        let position = self.face.positions[corner.min(MAX_FACE_CORNERS - 1)];
        let lambert = (-normal.dot(light)).abs();
        let dynamic = dynamic_term(lighting.dynamic, position, normal);
        let intensity = intensity_at(lighting, lambert, dynamic, normal, position);
        intensity.map(|channel| lighting.damage.applied(channel, self.face.damage_level))
    }
}

/// Rasterise faces through `mvp` into `target`, sampling `images`.
///
/// This is the textured path. [`draw`] is the flat one and stays exactly as it
/// was; a caller that has no images, or wants the class-coloured view, keeps
/// using it.
///
/// # What is reproduced
///
/// - **the texel coordinates are the archive's own, normalised here.** They
///   arrive absolute and are divided by the bound image's dimensions on one of
///   two paths chosen by that image's mode word, which is `0x10001081` in
///   `mercsw.dll`. See [`crate::texture::normalise_face`];
/// - **the normalisation runs between the two clips, and there are two.** The
///   non-zero-mode path rebases V on the polygon's minimum, taken over the
///   corner list the *engine's* clipper produced rather than over the authored
///   face: a view that cuts a face in depth changes its minimum, and the
///   original recomputes it every time it submits. The **rectangle** clip is
///   the device's and runs afterwards, on coordinates already normalised, so
///   the screen edges do not touch the minimum. See [`NEAR_PLANE`] for the
///   boundary this reproduces and for what collapsing it looks like;
/// - **interpolation is perspective-correct.** Texel coordinates travel through
///   the clipper inside each corner so the clip-space lerp is projective, and
///   the fragment loop interpolates `u/w`, `v/w` and `1/w` in screen space and
///   divides. Affine interpolation warps visibly on large near-field polygons,
///   which is most of a world seen from inside it;
/// - **sampling wraps.** Read out of all three plugins rather than assumed; see
///   [`crate::texture`].
///
/// # What is not
///
/// Four divergences, each labelled here rather than left to be discovered:
/// - **blending is source-over, and the order it needs is not enforced.** The
///   original submits an opaque mode for a zero-mode image and an
///   alpha-blended one for a non-zero image, so a mode-nonzero face composites
///   rather than covers, and the archive's own data insists on it: a skydome's
///   panorama ring carries a smooth vertical alpha fade from opaque at the
///   mountains to clear at the top, which is a *blend* mask and is meaningless
///   as a cutout. What is reproduced is `dst = src*a + dst*(1 - a)`. What is
///   **not** is ordering: correct compositing needs the translucent surfaces
///   drawn far to near, and this rasteriser draws them in submission order
///   against a depth buffer. Where a nearer translucent surface is submitted
///   before a farther one, the farther one is depth-rejected instead of showing
///   through. The backdrop is authored far-to-near and the world's translucent
///   faces are few, so the case is rare rather than handled;
/// - **a fully clear texel is a cutout and writes no depth**, which is separate
///   from the blend above and is what keeps a hole in the cloud sheet from
///   claiming the depth buffer. The transparency-key *index* is still not
///   settled — the engine writes 0 and the plugins disagree, one reading it
///   from the descriptor and one hard-coding `0xFF` — so what is keyed here is
///   an alpha of zero and not a palette entry;
/// - **the light term is this rasteriser's own.** The original modulates each
///   channel by a per-vertex intensity it computes and submits, with a
///   truncating `(channel * intensity) >> 8`. That intensity is not archived
///   and its derivation is not recovered, so the flat Lambert term [`draw`]
///   already used is applied instead. Same divergence as the flat path, now
///   visible on a texel;
/// - **the filter is nearest.** See [`crate::texture::Texture::sample_wrapped`].
///
/// # Counting
///
/// [`DrawStats`] counts **faces** here, where [`draw`] counts triangles. The
/// two are different units and a caller comparing them is comparing the wrong
/// things.
pub fn draw_faces(
    target: &mut Framebuffer,
    mvp: Mat4,
    faces: &[Face],
    lighting: Lighting,
    images: &[Texture],
) -> DrawStats {
    draw_faces_animated(target, mvp, faces, lighting, images, SkyAnimation::STILL)
}

/// [`draw_faces`], with the animated sky channel's per-frame terms.
///
/// **Only a pass that draws the backdrop needs this**, and only one face in a
/// shipped `skydome` is on the channel at all: the cloud sheet. Every other pass
/// calls [`draw_faces`], which is exactly this with [`SkyAnimation::STILL`] —
/// the two terms are additive and zero leaves the coordinates alone, so a pass
/// with no sky face in it cannot tell the difference.
///
/// It is a second entry point rather than a sixth parameter on the first because
/// twenty-one of the twenty-two call sites in this workspace draw no sky, and
/// making each of them name a still one would be ceremony that hides the one
/// call that matters.
pub fn draw_faces_animated(
    target: &mut Framebuffer,
    mvp: Mat4,
    faces: &[Face],
    lighting: Lighting,
    images: &[Texture],
    sky: SkyAnimation,
) -> DrawStats {
    draw_faces_reach(target, mvp, faces, lighting, images, sky, Reach::UNBOUNDED)
}

/// [`draw_faces_animated`], bounded and fogged by a [`Reach`].
///
/// The far test is the emitter's, on the clip-space `w` — the view-space
/// depth for the projection [`crate::math::Mat4::perspective`] builds — and
/// runs before the near clip, as the original's does on the untransformed
/// corners. The fog reaches the fragment loop through the same `w`.
pub fn draw_faces_reach(
    target: &mut Framebuffer,
    mvp: Mat4,
    faces: &[Face],
    lighting: Lighting,
    images: &[Texture],
    sky: SkyAnimation,
    reach: Reach,
) -> DrawStats {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, images);
    Stage::new(&mut device, size).faces(&mut stats, mvp, faces, lighting, images, sky, reach);
    device.frame_boundary();
    stats
}

/// A screen-aligned textured square, described by the two world points the
/// original's sprite builder reads and nothing else.
///
/// **A class-3 `POLY` face is not a polygon.** Its dispatcher arm at
/// `0x100535F0` hands it to the builder at `0x1004ED0C`, which discards the
/// face's geometry and keeps two of its first three corners: the one tagged with
/// texel `(0, 0)` and the one tagged with texel `(0, v)`. It then draws a square
/// in **screen space** between their projections — see [`sprite_corners`] —
/// and submits it through the textured path with the argument that skips both
/// the channel bias and the texel normalisation. The face's orientation never
/// enters: an explosion card looks the same from every side because only a
/// vertical edge of it is ever projected, and a vertical edge projects the same
/// from every side. That is the mechanism the effects leg spent a session
/// looking for on the scene node, where it is not.
///
/// The texel V of the marker corner selects a mirrored variant in the builder,
/// which swaps U between paired corners of its four-corner table. **With the
/// shipped table that swap is a no-op** — the paired corners share U — and no
/// shipped face has a negative marker V, so no flag is carried here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    /// The corner tagged `(0, 0)`, in world space. The square hangs from its
    /// projection.
    pub anchor: Vec3,
    /// The corner tagged `(0, v)`, in world space. The square's far edge is
    /// centred on its projection, and the distance between the two projections
    /// is the square's side.
    pub marker: Vec3,
    /// Index into the image slice [`draw_sprites`] is given, or `None` for a
    /// tag whose registry identifier resolved to nothing.
    pub image: Option<usize>,
    /// Drawn flat where no image resolves. As with a [`Face`], a stand-in for
    /// diagnosis rather than a colour the archive assigns.
    pub albedo: [u8; 3],
}

/// The four pixel corners the original builds from a projected anchor and
/// marker, in its own order.
///
/// Read off `0x1004EEB5`–`0x1004EF6B`, with `half_x` and `half_y` the two
/// half-differences the builder computes first. For a marker straight below
/// its anchor on screen — every shipped tag, since every anchor-to-marker edge
/// is vertical in model space — this is an axis-aligned square of side
/// `|marker.y − anchor.y|` whose top edge is centred on the anchor and whose
/// bottom edge is centred on the marker. For any other direction it is the same
/// four points with the halves crossed, which is what the builder does and is
/// reproduced rather than tidied.
///
/// The corner order pairs with [`sprite_texels`]: the first two corners share
/// texel `U = 0` and the last two `U = 1`.
#[must_use]
pub fn sprite_corners(anchor: [f32; 2], marker: [f32; 2]) -> [[f32; 2]; 4] {
    let half_y = (marker[1] - anchor[1]) / 2.0;
    let half_x = (marker[0] - anchor[0]) / 2.0;
    [
        [anchor[0] - half_y, anchor[1] - half_x],
        [marker[0] - half_y, marker[1] + half_x],
        [anchor[0] + half_y, marker[1] - half_x],
        [marker[0] + half_y, anchor[1] + half_x],
    ]
}

/// The builder's four-corner texel table at `0x1009DFA0`, in [`sprite_corners`]
/// order: `(0,0) (0,1) (1,1) (1,0)`. Already normalised, which is why the
/// submitter is told to skip normalisation.
pub const fn sprite_texels() -> [[f32; 2]; 4] {
    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]
}

/// Whether an effect is sorted against the world it stands in, or drawn in
/// front of all of it.
///
/// **The original draws it in front, and that is a reading rather than a
/// guess.** Depth is a device-wide state in the renderer plugin interface and
/// there is no per-submission switch: two of the three plugins compare, both
/// with less-or-equal and both with writes on, and `zredline.dll` has no depth
/// buffer at all and resolves by draw order. What puts an effect in front is
/// not the compare being off but **the depth the engine hands it** — the
/// sprite builder submits every corner with a reciprocal W of `1.0`
/// (`0x1004EEB5`-`0x1004EF6B`), while a world vertex carries the focal length
/// over its distance (`0x100014F7`), so a sprite beats every world vertex
/// farther from the eye than the focal length. On the plugin with no buffer it
/// beats everything by being drawn last. See
/// `docs/reverse-engineering/renderer-plugin-interface.md`, *Depth is the
/// least engine-neutral thing in this interface*, and
/// `docs/formats/bwd-effect-bindings.md`, *What the constant depth does on a
/// device*.
///
/// So an explosion behind a building is visible through it in the original.
/// The owner reported that as a fault on `sol4scn1`, 2026-09-10, and it is an
/// **Enhanced** entry rather than a repair: ADR 0019's presentation group, with
/// `MERCS_EFFECT_DEPTH=classic` for the original's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectDepth {
    /// The effect stands where it is: its own depth, tested against the
    /// buffer and never written. The default.
    ///
    /// The ground glow takes this too, and takes it with a pull of
    /// [`GLOW_DEPTH_STEPS`] rather than the sprite's; see
    /// `DepthPolicy::GLOW`.
    #[default]
    World,
    /// The original's: at the near plane, ahead of every world fragment.
    InFront,
}

/// How far **towards the eye** a sprite is tested from its anchor, as a
/// fraction of the square's own world side.
///
/// **A host choice with a reason, and the reason is a flight.** A sprite is a
/// flat card standing in for something round — an explosion, a burst of
/// debris — and an impact card is anchored *on* the surface it hit. Tested at
/// the anchor's own depth, the half of the card over the nearer part of an
/// oblique wall fails the compare and the explosion is cut in half, which the
/// owner flew and reported before this pass was put in front of the world at
/// all. Testing at the near face of the ball the card stands for is what keeps
/// a hit on a wall whole while still letting the wall hide what is behind it.
///
/// Half the side is the radius of that ball. See [`EffectDepth`].
pub const SPRITE_NEAR_FACE: f32 = 0.5;

/// Draw every sprite, **back to front among themselves and sorted against
/// the world** unless the run asks for the original's policy.
///
/// Each square is built in pixel space exactly as [`sprite_corners`] says and
/// then lifted back to clip space at one depth for the whole square, which is
/// what the original's submission does too. Which depth is [`EffectDepth`],
/// and it is the one thing here that is not the original's.
///
/// **What the original does.** The builder submits every sprite vertex with a
/// reciprocal W of `1.0`, and both hardware devices order by a depth derived
/// from the reciprocal W — Glide through its W-buffer, DirectDraw through the
/// depth its transform recomputes from that field — while a world vertex
/// carries the focal length over its distance. A sprite therefore sorts in
/// front of every world vertex farther from the eye than the focal length,
/// which is everything an explosion is ever seen against, and the third plugin
/// has no depth buffer at all. So in the original an explosion behind a
/// building shows through it. `EffectDepth::InFront` is that, and
/// `MERCS_EFFECT_DEPTH=classic` selects it.
///
/// **What this draws by default.** The square is tested at the near face of
/// the ball it stands for — its anchor pulled towards the eye by
/// [`SPRITE_NEAR_FACE`] of the square's own world side — and writes no depth,
/// so the world hides it and overlapping effects still blend. The pull is what
/// keeps a hit on a wall whole: an earlier revision drew the square at the
/// anchor's own depth with nothing pulled, and the project owner saw
/// explosions cut off by the walls they had hit.
///
/// Among sprites the display list's painter's sort decides, and that sort is
/// reproduced here by drawing the farthest anchor first — which still matters,
/// because an effect writes no depth under either policy.
///
/// A sprite either of whose points is behind the near plane is rejected whole,
/// which is where the original's clipper would lose the square too — a square
/// built from a point behind the eye has no meaningful projection.
///
/// **What is not reproduced.** The builder submits its corners with a vertex
/// colour of `(0xC8, 0xC8, 0xC8)` and alpha `0x80`, at a light intensity of
/// `0xFF`. How the DirectDraw device folds that vertex colour and alpha into a
/// palettised texture is below the plugin boundary and was not read, so the
/// image is drawn at full intensity with its own alpha and nothing else. The
/// colour is recorded here so the divergence is a known one.
pub fn draw_sprites(
    target: &mut Framebuffer,
    mvp: Mat4,
    sprites: &[Sprite],
    images: &[Texture],
) -> DrawStats {
    draw_sprites_reach(target, mvp, sprites, images, Reach::UNBOUNDED)
}

/// [`draw_sprites`], bounded and fogged by a [`Reach`]: a sprite's square
/// carries its anchor's fog word (`0x1004EEE1` copies it from the source
/// vertices), so the whole square fogs by the anchor's depth, and one whose
/// anchor and marker both lie beyond the far distance is not submitted.
pub fn draw_sprites_reach(
    target: &mut Framebuffer,
    mvp: Mat4,
    sprites: &[Sprite],
    images: &[Texture],
    reach: Reach,
) -> DrawStats {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, images);
    Stage::new(&mut device, size).sprites(&mut stats, mvp, sprites, images, reach);
    device.frame_boundary();
    stats
}

/// One trail particle: a point the device draws as a small screen-aligned
/// square in one colour. See [`draw_particles`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub position: Vec3,
    pub colour: [u8; 3],
    /// Source-over coverage, `0..=255`. The original submits `0x32`.
    pub alpha: u8,
}

/// A particle's side in pixels at a view depth, `0x1004E1A7`: five at the
/// eye, shrinking by a four-thousandth a unit to two at 12,000, and two
/// beyond 20,000 or behind the eye.
#[must_use]
pub fn particle_size(depth: f32) -> f32 {
    const NEAR: f32 = 5.0;
    const LEAST: f32 = 2.0;
    const PER_UNIT: f32 = 0.000_25;
    const FAR: f32 = 20_000.0;
    if depth <= 0.0 || depth > FAR {
        LEAST
    } else {
        (NEAR - depth * PER_UNIT).max(LEAST)
    }
}

/// Draw trail particles as the original's particle draw (`0x1004E018`)
/// does: each projected to the screen and drawn as a square of
/// [`particle_size`] pixels hanging right and down from its projection,
/// submitted with a reciprocal W of `1.0` like a sprite, so it lands in
/// front of the world and among the sprites in submission order. The
/// original textures the square through a fixed handle that was not
/// identified; this fills it with the particle's colour at its alpha.
/// Returns how many particles drew a pixel.
pub fn draw_particles(target: &mut Framebuffer, mvp: Mat4, particles: &[Particle]) -> usize {
    let mut stats = DrawStats::default();
    let size = (target.width, target.height);
    let mut device = SoftwareDevice::new(target, &[]);
    Stage::new(&mut device, size).particles(&mut stats, mvp, particles);
    device.frame_boundary();
    stats.rasterised
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// **The identity the fragment loop's mask rests on.** Its texel wrap
    /// is `(scaled as i32).rem_euclid(extent)`, which for a runtime extent
    /// is an integer division; where the extent is a power of two it uses
    /// `& (extent - 1)` instead. The two agree for every value, negative
    /// ones included, because two's complement makes the mask the
    /// Euclidean residue — and they disagree for an extent that is not a
    /// power of two, which is why the division is kept for those.
    #[test]
    fn masking_and_the_euclidean_remainder_agree_on_a_power_of_two() {
        let values = [
            i32::MIN,
            -100_000,
            -257,
            -256,
            -255,
            -129,
            -1,
            0,
            1,
            127,
            128,
            255,
            100_000,
            i32::MAX,
        ];
        for extent in [1i32, 2, 4, 8, 16, 32, 64, 128, 256, 1024] {
            let mask = extent - 1;
            for value in values {
                assert_eq!(
                    value.rem_euclid(extent),
                    value & mask,
                    "extent {extent}, value {value}"
                );
            }
        }
        // And a non-power-of-two extent is exactly the case the mask would
        // get wrong, so the fragment loop keeps the division there.
        assert_ne!(129i32.rem_euclid(96), 129 & 95);
    }

    fn camera(distance: f32, aspect: f32) -> Mat4 {
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, distance),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        Mat4::perspective(std::f32::consts::FRAC_PI_2, aspect, 0.1, 1000.0).multiply(view)
    }

    fn quad(albedo: [u8; 3]) -> Vec<Triangle> {
        let a = Vec3::new(-1.0, -1.0, 0.0);
        let b = Vec3::new(1.0, -1.0, 0.0);
        let c = Vec3::new(1.0, 1.0, 0.0);
        let d = Vec3::new(-1.0, 1.0, 0.0);
        vec![
            Triangle {
                positions: [a, b, c],
                albedo,
            },
            Triangle {
                positions: [a, c, d],
                albedo,
            },
        ]
    }

    /// A checkerboard whose two colours are pure red and pure blue, so a
    /// sampled fragment names its own texel without a tolerance.
    fn checker(size: u16, mode_word: u16) -> Texture {
        let texels = (0..usize::from(size) * usize::from(size))
            .map(|i| {
                let x = i % usize::from(size);
                let y = i / usize::from(size);
                if (x + y) % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                }
            })
            .collect();
        Texture {
            width: size,
            height: size,
            mode_word,
            texels,
        }
    }

    /// An image whose every texel is distinct, so a fragment's colour identifies
    /// the texel it came from exactly.
    fn ramp(width: u16, mode_word: u16) -> Texture {
        let texels = (0..usize::from(width))
            .map(|i| [i as u8, 0, 0, 255])
            .collect();
        Texture {
            width,
            height: 1,
            mode_word,
            texels,
        }
    }

    fn textured_quad(texels: [[f32; 2]; 4], image: Option<usize>) -> Face {
        let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [120, 120, 120]);
        face.corners = 4;
        face.positions[..4].copy_from_slice(&[
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(-1.0, 1.0, 0.0),
        ]);
        face.texels[..4].copy_from_slice(&texels);
        face.image = image;
        face
    }

    /// Lighting that leaves a texel alone, so a colour assertion is about
    /// sampling rather than about the Lambert term.
    fn unlit() -> Lighting<'static> {
        Lighting {
            scene: None,
            direction: Vec3::new(0.0, 0.0, -1.0),
            ambient: 1.0,
            directional: 1.0,
            dynamic: &[],
            damage: DamageAppearance::default(),
        }
    }

    /// The colour of every fragment a face left, or nothing where it drew
    /// none.
    fn drawn(fb: &Framebuffer) -> Vec<[u8; 4]> {
        fb.depth
            .iter()
            .zip(&fb.colour)
            .filter(|(depth, _)| depth.is_finite())
            .map(|(_, colour)| *colour)
            .collect()
    }

    /// One flat face at a damage level, under one arm of the appearance.
    ///
    /// **Half lit rather than unlit**, because the brightening arm's whole
    /// expression is `light + level x (15 - light) / 15` and a face already
    /// at full light has nowhere to go.
    fn at_level(appearance: DamageAppearance, level: u8) -> Vec<[u8; 4]> {
        let mut face = textured_quad([[0.0, 0.0]; 4], None);
        face.albedo = [200, 100, 50];
        face.damage_level = level;
        let mut fb = Framebuffer::new(32, 32);
        draw_faces(
            &mut fb,
            camera(4.0, 1.0),
            &[face],
            Lighting {
                damage: appearance,
                // Edge-on to the sun with half ambient, so the face starts
                // at half light and the brightening arm has somewhere to go.
                direction: Vec3::new(1.0, 0.0, 0.0),
                ambient: 0.5,
                ..unlit()
            },
            &[],
        );
        drawn(&fb)
    }

    /// **The darkening arm takes a hurt section to black on its first
    /// level**, which is the original's truncation and not a reading of it:
    /// `(16 - level) / 16` is under one for every level the consumer accepts
    /// and `_ftol` throws the fraction away. `0x1001B657`.
    fn the_darkening_arm_collapses_on_the_first_level() {
        let intact = at_level(DamageAppearance::Darkens, 0);
        assert!(!intact.is_empty());
        assert!(intact.iter().all(|c| c[0] > 0), "{:?}", &intact[..1]);
        for level in 1..=15 {
            let hurt = at_level(DamageAppearance::Darkens, level);
            assert!(
                hurt.iter().all(|c| c[..3] == [0, 0, 0]),
                "level {level} left {:?}",
                &hurt[..hurt.len().min(2)]
            );
        }
    }

    /// The lever's arm grades instead: every level darker than the one
    /// before it, and a sixteenth of its own light left at the top of the
    /// scale, which is where `(16 - 15) / 16` puts it.
    fn the_graded_arm_falls_with_the_level() {
        let mut previous = 256i32;
        for level in 0..=15 {
            let hurt = at_level(DamageAppearance::DarkensGraded, level);
            let red = i32::from(hurt[0][0]);
            assert!(red < previous, "level {level}: {red} against {previous}");
            previous = red;
        }
        let intact = i32::from(at_level(DamageAppearance::DarkensGraded, 0)[0][0]);
        assert_eq!(previous, intact / 16, "level 15 keeps a sixteenth");
    }

    /// **And the other arm goes the other way**, which is the surprise in
    /// this mechanism: on the 21 maps whose `PLNT +0x3C` is non-zero a hurt
    /// section is washed towards full brightness. `0x1001B5D4`.
    fn the_brightening_arm_rises_with_the_level() {
        let intact = at_level(DamageAppearance::Brightens, 0);
        let hurt = at_level(DamageAppearance::Brightens, 8);
        let gone = at_level(DamageAppearance::Brightens, 15);
        assert!(hurt[0][2] > intact[0][2], "{:?} {:?}", hurt[0], intact[0]);
        assert!(gone[0][2] > hurt[0][2], "{:?} {:?}", gone[0], hurt[0]);
        assert_eq!(
            gone[0][..3],
            at_level(DamageAppearance::Brightens, 0)
                .first()
                .map(|c| [
                    (f32::from(c[0]) * 2.0) as u8,
                    (f32::from(c[1]) * 2.0) as u8,
                    (f32::from(c[2]) * 2.0) as u8,
                ])
                .expect("the face drew"),
            "level 15 is the albedo at full light"
        );
    }

    /// **A face that is not part of a hurt Mech is untouched by any arm.**
    /// Everything in the world carries level zero, so the three arms have to
    /// agree there or the appearance would tint the whole picture.
    fn a_level_of_zero_draws_the_same_under_every_arm() {
        let plain = at_level(DamageAppearance::Darkens, 0);
        assert_eq!(plain, at_level(DamageAppearance::DarkensGraded, 0));
        assert_eq!(plain, at_level(DamageAppearance::Brightens, 0));
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the damage appearance's arms at a level). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_damage_arms_at_each_level() {
        run_rows(&[
            (
                "the_darkening_arm_collapses_on_the_first_level",
                the_darkening_arm_collapses_on_the_first_level,
            ),
            (
                "the_graded_arm_falls_with_the_level",
                the_graded_arm_falls_with_the_level,
            ),
            (
                "the_brightening_arm_rises_with_the_level",
                the_brightening_arm_rises_with_the_level,
            ),
            (
                "a_level_of_zero_draws_the_same_under_every_arm",
                a_level_of_zero_draws_the_same_under_every_arm,
            ),
        ]);
    }

    /// **An outlined face is a black fill inside its closed edges**, as the
    /// image enhancement view draws it: palette entry 0 filled, then every
    /// edge — the last corner back to the first included — in the outline's
    /// colour, and nothing of the face's own albedo. `camera(4, _)` puts the
    /// quad's sides four pixels either side of the centre of a 32-pixel
    /// frame.
    #[test]
    fn an_outlined_face_draws_black_inside_its_coloured_edges() {
        const RED: [u8; 4] = [200, 10, 10, 255];
        let mut face = textured_quad([[0.0, 0.0]; 4], None);
        face.outline = Some([200, 10, 10]);
        let mut fb = Framebuffer::new(32, 32);
        draw_faces_reach(
            &mut fb,
            camera(4.0, 1.0),
            &[face],
            unlit(),
            &[],
            SkyAnimation::STILL,
            Reach::UNBOUNDED,
        );
        let at = |x: usize, y: usize| fb.colour[y * 32 + x];
        assert_eq!(at(16, 16), [0, 0, 0, 255], "the fill is palette entry 0");
        assert!(
            drawn(&fb)
                .iter()
                .all(|colour| *colour == [0, 0, 0, 255] || *colour == RED),
            "only the fill and the outline are drawn"
        );
        let left = (8..16).any(|x| at(x, 16) == RED);
        let right = (17..24).any(|x| at(x, 16) == RED);
        let top = (8..16).any(|y| at(16, y) == RED);
        let bottom = (17..24).any(|y| at(16, y) == RED);
        assert!(
            left && right && top && bottom,
            "all four edges, the closing one included"
        );
    }

    /// **The far distance, as the emitter applies it**: a face whose every
    /// corner is deeper than the reach is not submitted, one inside it is
    /// drawn, and an unbounded reach draws everything. `camera(4, _)` puts
    /// the quad at a depth of four.
    #[test]
    fn a_face_wholly_beyond_the_far_distance_is_not_submitted() {
        let face = textured_quad([[0.0, 0.0]; 4], None);
        let draw = |far: f32| {
            let mut fb = Framebuffer::new(32, 32);
            let stats = draw_faces_reach(
                &mut fb,
                camera(4.0, 1.0),
                &[face],
                unlit(),
                &[],
                SkyAnimation::STILL,
                Reach {
                    far,
                    ..Reach::UNBOUNDED
                },
            );
            (stats.rasterised, stats.rejected_far)
        };
        assert_eq!(draw(f32::INFINITY), (1, 0));
        assert_eq!(draw(5.0), (1, 0));
        assert_eq!(draw(3.0), (0, 1));
    }

    /// **The emitter's back-face test**, in its three cases. The quad's
    /// winding gives it a normal along `+Z`; a camera on that side draws it,
    /// the same quad wound the other way is rejected, a camera in its own
    /// plane sees it edge-on and the `+0.0` dot is rejected too (the sign
    /// bit is clear), and with no eye both windings draw as before.
    #[test]
    fn a_face_turned_away_from_the_eye_is_not_submitted() {
        let facing = textured_quad([[0.0, 0.0]; 4], None);
        let mut turned = facing;
        turned.positions[..4].reverse();
        let draw = |face: Face, eye: Option<Vec3>| {
            let mut fb = Framebuffer::new(32, 32);
            let stats = draw_faces_reach(
                &mut fb,
                camera(4.0, 1.0),
                &[face],
                unlit(),
                &[],
                SkyAnimation::STILL,
                Reach {
                    eye,
                    ..Reach::UNBOUNDED
                },
            );
            (stats.rasterised, stats.rejected_back_facing)
        };
        let in_front = Some(Vec3::new(0.0, 0.0, 4.0));
        assert_eq!(draw(facing, in_front), (1, 0));
        assert_eq!(draw(turned, in_front), (0, 1));
        assert_eq!(
            draw(facing, Some(Vec3::new(3.0, 0.0, 0.0))),
            (0, 1),
            "edge-on"
        );
        assert_eq!(draw(facing, None), (1, 0));
        assert_eq!(draw(turned, None), (1, 0));
    }

    /// The fog byte's law: full visibility at the eye, none at the distance,
    /// truncated to a byte, scaled, and the depth term skipped at a zero
    /// distance.
    #[test]
    fn the_fog_byte_follows_the_original_law() {
        let fog = Fog {
            distance: 100.0,
            colour: [0, 0, 0],
            scale: 1.0,
            curve: FogCurve::Linear,
            layer: None,
        };
        assert_eq!(fog.visibility_byte(0.0), 255);
        assert_eq!(fog.visibility_byte(50.0), 127);
        assert_eq!(fog.visibility_byte(100.0), 0);
        assert_eq!(fog.visibility_byte(1000.0), 0);
        assert!((fog.fraction(50.0) - 128.0 / 255.0).abs() < 1e-6);
        let scaled = Fog { scale: 0.5, ..fog };
        assert_eq!(scaled.visibility_byte(0.0), 127);
        let flat = Fog {
            distance: 0.0,
            ..scaled
        };
        assert_eq!(flat.visibility_byte(1e9), 127);
    }

    /// **N11's curves**: each is 0 at the eye and 1 at the distance,
    /// monotone, without a step anywhere; the line gives back the linear
    /// law's term to the bit; the smoothstep is clearer than the line before
    /// half the distance and the ease-out hazier; and a zero distance still
    /// skips the depth term whatever the curve.
    #[test]
    fn the_fog_curves_meet_the_line_at_both_ends() {
        for curve in FogCurve::ALL {
            assert_eq!(curve.share(0.0), 0.0, "{curve:?} at the eye");
            assert_eq!(curve.share(1.0), 1.0, "{curve:?} at the distance");
            assert_eq!(curve.share(2.0), 1.0, "{curve:?} beyond it");
            let samples: Vec<f32> = (0..=1000).map(|n| curve.share(n as f32 / 1000.0)).collect();
            assert!(
                samples
                    .windows(2)
                    .all(|w| w[1] >= w[0] && w[1] - w[0] < 0.0021),
                "{curve:?} is monotone with no step"
            );
            assert_eq!(FogCurve::from_word(curve.name()), Some(curve));
            let flat = Fog {
                distance: 0.0,
                colour: [0; 3],
                scale: 0.5,
                curve,
                layer: None,
            };
            assert_eq!(flat.visibility_byte(1e9), 127);
        }
        for n in 0..=1000 {
            let t = n as f32 / 1000.0;
            assert_eq!(FogCurve::Linear.visibility(t).to_bits(), t.to_bits());
        }
        assert!(FogCurve::Smooth.share(0.3) < 0.3 && FogCurve::Smooth.share(0.7) > 0.7);
        assert!(FogCurve::Haze.share(0.3) > 0.3 && FogCurve::Haze.share(0.7) > 0.7);
        assert!((FogCurve::Smooth.share(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(FogCurve::from_word("nonsense"), None);
        let smooth = Fog {
            distance: 100.0,
            colour: [0; 3],
            scale: 1.0,
            curve: FogCurve::Smooth,
            layer: None,
        };
        // At a quarter of the distance the smoothstep's share is 0.15625:
        // visibility 0.84375, byte 215; the line's is 191.
        assert_eq!(smooth.visibility_byte(25.0), 215);
        assert_eq!(smooth.visibility_byte(100.0), 0);
    }

    /// A black face half way to the fog distance comes out half fogged
    /// towards a white fog: byte 127, fraction 128/255, value 128.
    #[test]
    fn a_fogged_face_blends_toward_the_fog_colour_by_depth() {
        let mut face = textured_quad([[0.0, 0.0]; 4], None);
        face.albedo = [0, 0, 0];
        let mut fb = Framebuffer::new(32, 32);
        let reach = Reach {
            far: f32::INFINITY,
            fog: Some(Fog {
                distance: 8.0,
                colour: [255, 255, 255],
                scale: 1.0,
                curve: FogCurve::Linear,
                layer: None,
            }),
            eye: None,
        };
        draw_faces_reach(
            &mut fb,
            camera(4.0, 1.0),
            &[face],
            unlit(),
            &[],
            SkyAnimation::STILL,
            reach,
        );
        let drawn: Vec<[u8; 4]> = fb
            .depth
            .iter()
            .zip(&fb.colour)
            .filter(|(depth, _)| depth.is_finite())
            .map(|(_, colour)| *colour)
            .collect();
        assert!(!drawn.is_empty());
        assert!(
            drawn
                .iter()
                .all(|c| c[0] == 128 && c[1] == 128 && c[2] == 128),
            "{:?}",
            &drawn[..drawn.len().min(4)]
        );
    }

    /// The pixel counters: every covered pixel was written and tested, and
    /// on a fresh buffer every tested pixel is written. A pixel on the quad's
    /// diagonal belongs to both of its triangles and counts twice, so the
    /// count may exceed the coverage by up to one row's worth.
    #[test]
    fn the_pixel_counters_count_fragments_tested_and_written() {
        let face = textured_quad([[0.0, 0.0]; 4], None);
        let mut fb = Framebuffer::new(32, 32);
        let stats = draw_faces(&mut fb, camera(4.0, 1.0), &[face], unlit(), &[]);
        let written = fb.depth.iter().filter(|d| d.is_finite()).count() as u64;
        assert!(written > 0);
        assert!(stats.pixels_written >= written && stats.pixels_written <= written + 32);
        assert_eq!(
            stats.pixels_tested, stats.pixels_written,
            "a fresh buffer refuses nothing"
        );
    }

    /// **How long a pixel costs**, for a full-frame textured quad, a flat
    /// one, and a fogged textured one: the instrument behind the fragment
    /// loop's rewrite. Ignored because it is a measurement, not a check;
    /// `cargo test --release -p mercs-render a_full_frame_quad -- --ignored
    /// --nocapture` prints nanoseconds per fragment.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore]
    fn a_full_frame_quad_reports_its_cost_per_pixel() {
        let mut fb = Framebuffer::new(960, 600);
        let image = checker(128, 0);
        let mut face = textured_quad(
            [[0.0, 0.0], [512.0, 0.0], [512.0, 512.0], [0.0, 512.0]],
            Some(0),
        );
        for corner in &mut face.positions[..4] {
            *corner = Vec3::new(corner.x * 4.0, corner.y * 4.0, 0.0);
        }
        let mvp = camera(4.0, 960.0 / 600.0);
        let fog = Reach {
            far: f32::INFINITY,
            fog: Some(Fog {
                distance: 8.0,
                colour: [40, 5, 0],
                scale: 1.0,
                curve: FogCurve::Linear,
                layer: None,
            }),
            eye: None,
        };
        let flat = Face {
            image: None,
            ..face
        };
        for (name, face, reach) in [
            ("textured", face, Reach::UNBOUNDED),
            ("textured, fogged", face, fog),
            ("flat", flat, Reach::UNBOUNDED),
        ] {
            let started = std::time::Instant::now();
            let mut pixels = 0u64;
            for _ in 0..40 {
                fb.clear([0, 0, 0, 255]);
                let stats = draw_faces_reach(
                    &mut fb,
                    mvp,
                    &[face],
                    unlit(),
                    std::slice::from_ref(&image),
                    SkyAnimation::STILL,
                    reach,
                );
                pixels += stats.pixels_written;
            }
            let nanos = started.elapsed().as_nanos() as f64 / pixels.max(1) as f64;
            println!(
                "{name}: {nanos:.1} ns per fragment over {} fragments",
                pixels / 40
            );
        }
    }

    /// **The run fill draws exactly what the triangle path draws.** The
    /// software device fills an axis-aligned sprite square by texel runs
    /// when the submission is a sprite's (four corners, the builder's texel
    /// table, one reciprocal W, never depth-tested); the same square with
    /// the depth test on takes the triangle path, and on a cleared buffer
    /// the test passes everywhere, so the two pictures must agree pixel for
    /// pixel, alpha ramp and all.
    #[test]
    fn the_run_fill_draws_the_triangle_paths_pixels() {
        use crate::device::{
            DepthPolicy, Device, DeviceVertex, Mode, Submission, TextureHandle, VertexShading,
        };
        use crate::software::SoftwareDevice;
        let mut image = checker(16, 1);
        for (i, texel) in image.texels.iter_mut().enumerate() {
            texel[3] = match i % 4 {
                0 => 0,
                1 => 96,
                2 => 200,
                _ => 255,
            };
        }
        let images = [image];
        let corners = sprite_corners([40.25, 12.5], [40.25, 61.75]);
        let (width, height) = (96u32, 80u32);
        let mut by_runs = Framebuffer::new(width, height);
        let mut by_triangles = Framebuffer::new(width, height);
        for fb in [&mut by_runs, &mut by_triangles] {
            for (i, texel) in fb.colour.iter_mut().enumerate() {
                *texel = [(i % 7) as u8 * 30, (i % 5) as u8 * 40, 9, 255];
            }
        }
        let texels = sprite_texels();
        let vertices: [DeviceVertex; 4] = std::array::from_fn(|i| DeviceVertex {
            x: corners[i][0],
            y: corners[i][1],
            depth: 0.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour: [255; 4],
            fog: 255,
            u: texels[i][0],
            v: texels[i][1],
        });
        fn submission(depth: DepthPolicy, vertices: &[DeviceVertex]) -> Submission<'_> {
            Submission {
                mode: Mode::TexturedBlended,
                texture: Some(TextureHandle(0)),
                depth,
                shading: VertexShading::Flat,
                vertices,
            }
        }
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut by_runs, &images);
            device.submit(submission(DepthPolicy::IN_FRONT, &vertices), &mut stats);
        }
        assert_eq!(stats.rasterised, 1);
        let mut reference = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut by_triangles, &images);
            device.submit(submission(DepthPolicy::FACE, &vertices), &mut reference);
        }
        let differing = by_runs
            .colour
            .iter()
            .zip(&by_triangles.colour)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differing, 0,
            "{differing} pixels differ between the run fill and the triangles"
        );
        assert_eq!(by_runs.depth, by_triangles.depth);
    }

    /// A sprite far larger than the frame costs its visible texels and not
    /// its fragments: a wholly clear image writes nothing and tests nothing,
    /// and an opaque one tests no more than the frame holds.
    #[test]
    fn a_sprite_larger_than_the_frame_costs_its_runs_not_its_fragments() {
        use crate::device::{
            DepthPolicy, Device, DeviceVertex, Mode, Submission, TextureHandle, VertexShading,
        };
        use crate::software::SoftwareDevice;
        let mut clear = checker(8, 1);
        for texel in &mut clear.texels {
            texel[3] = 0;
        }
        let opaque = checker(8, 0);
        let images = [clear, opaque];
        let texels = sprite_texels();
        let square = |corners: [[f32; 2]; 4]| -> [DeviceVertex; 4] {
            std::array::from_fn(|i| DeviceVertex {
                x: corners[i][0],
                y: corners[i][1],
                depth: 0.0,
                reciprocal_w: 1.0,
                intensity: [DeviceVertex::FULL; 3],
                colour: [255; 4],
                fog: 255,
                u: texels[i][0],
                v: texels[i][1],
            })
        };
        let mut fb = Framebuffer::new(64, 48);
        let huge = square(sprite_corners([32.0, -20_000.0], [32.0, 30_000.0]));
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut fb, &images);
            device.submit(
                Submission {
                    mode: Mode::TexturedBlended,
                    texture: Some(TextureHandle(0)),
                    depth: DepthPolicy::IN_FRONT,
                    shading: VertexShading::Flat,
                    vertices: &huge,
                },
                &mut stats,
            );
        }
        assert_eq!((stats.pixels_tested, stats.pixels_written), (0, 0));
        let mut stats = DrawStats::default();
        {
            let mut device = SoftwareDevice::new(&mut fb, &images);
            device.submit(
                Submission {
                    mode: Mode::TexturedOpaque,
                    texture: Some(TextureHandle(1)),
                    depth: DepthPolicy::IN_FRONT,
                    shading: VertexShading::Flat,
                    vertices: &huge,
                },
                &mut stats,
            );
        }
        assert_eq!(stats.pixels_written, 64 * 48);
        assert!(
            fb.depth.iter().all(|d| *d == 0.0),
            "the near plane, depth 0"
        );
        // Off the frame entirely: nothing.
        let mut stats = DrawStats::default();
        let away = square(sprite_corners([500.0, 10.0], [500.0, 40.0]));
        {
            let mut device = SoftwareDevice::new(&mut fb, &images);
            device.submit(
                Submission {
                    mode: Mode::TexturedOpaque,
                    texture: Some(TextureHandle(1)),
                    depth: DepthPolicy::IN_FRONT,
                    shading: VertexShading::Flat,
                    vertices: &away,
                },
                &mut stats,
            );
        }
        assert_eq!(stats.pixels_tested, 0);
    }

    /// The whole point of the change: an image reaches the framebuffer, and it
    /// is the image rather than the fallback colour.
    #[test]
    fn a_textured_face_draws_its_image_and_not_its_albedo() {
        let mut fb = Framebuffer::new(64, 64);
        let image = ramp(2, 0);
        let face = textured_quad([[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 0.0]], Some(0));
        let stats = draw_faces(&mut fb, camera(4.0, 1.0), &[face], unlit(), &[image]);
        assert_eq!(stats.rasterised, 1, "one face, not two triangles");
        // By depth rather than by colour: texel 0 of the ramp is black, which is
        // also the cleared background, and filtering on colour would drop it.
        let drawn: Vec<[u8; 4]> = fb
            .depth
            .iter()
            .zip(fb.colour.iter())
            .filter(|(depth, _)| depth.is_finite())
            .map(|(_, colour)| *colour)
            .collect();
        assert!(!drawn.is_empty(), "nothing was drawn");
        assert!(
            drawn.iter().all(|c| c[0] < 2),
            "the fallback albedo leaked through: {:?}",
            &drawn[..drawn.len().min(4)]
        );
        // Path B over a two-texel image is `value / 1`, so U runs 0..1 and both
        // texels must appear.
        assert!(drawn.iter().any(|c| c[0] == 0));
        assert!(drawn.iter().any(|c| c[0] == 1));
    }

    /// A face with no image, or one whose index resolves to nothing, must render
    /// exactly as the flat path would. Inventing a substitute surface is the
    /// failure this asserts against.
    #[test]
    fn a_face_whose_image_does_not_resolve_falls_back_to_flat() {
        let mvp = camera(4.0, 1.0);
        let render = |image: Option<usize>, images: &[Texture]| {
            let mut fb = Framebuffer::new(48, 48);
            let face = textured_quad([[7.0, 9.0]; 4], image);
            draw_faces(&mut fb, mvp, &[face], Lighting::default(), images);
            fb.colour
        };
        let unbound = render(None, &[]);
        let dangling = render(Some(3), &[ramp(2, 0)]);
        let inconsistent = render(
            Some(0),
            &[Texture {
                width: 8,
                height: 8,
                mode_word: 0,
                texels: vec![[9, 9, 9, 255]],
            }],
        );
        assert_eq!(
            unbound, dangling,
            "a dangling index must not change the draw"
        );
        assert_eq!(
            unbound, inconsistent,
            "an image inconsistent with its own dimensions must not change the draw"
        );
        assert!(unbound.iter().any(|c| *c != [0, 0, 0, 255]));
    }

    /// **Perspective correction, asserted as the thing it prevents.** A quad
    /// steeply inclined to the view has one edge far nearer than the other, and
    /// its texture's midpoint must land where perspective puts it — much closer
    /// to the far edge in screen space — not at the screen-space midpoint an
    /// affine interpolation would give.
    ///
    /// The assertion is a comparison against the affine answer rather than
    /// against a number, so it fails for exactly one reason.
    #[test]
    fn interpolation_is_perspective_correct_and_not_affine() {
        let mut fb = Framebuffer::new(256, 64);
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let mvp = Mat4::perspective(std::f32::consts::FRAC_PI_2, 4.0, 0.1, 1000.0).multiply(view);

        // A floor strip running away from the eye: the near edge is 1 unit off
        // and the far edge 41, a depth ratio of 41.
        let near_z = -1.0f32;
        let far_z = -41.0f32;
        let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [200, 200, 200]);
        face.corners = 4;
        face.positions[..4].copy_from_slice(&[
            Vec3::new(-1.0, -1.0, near_z),
            Vec3::new(-40.0, -1.0, far_z),
            Vec3::new(40.0, -1.0, far_z),
            Vec3::new(1.0, -1.0, near_z),
        ]);
        // U runs 0 at the near edge to 1 at the far edge, over a 2-texel image
        // on path B, so U is exactly the fraction along the strip.
        face.texels[..4].copy_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 0.0]]);
        face.image = Some(0);
        // 256 texels, so a fragment's red channel *is* its U in 1/256ths and the
        // measurement needs no tolerance of its own.
        let image = ramp(256, 0);
        draw_faces(&mut fb, mvp, &[face], unlit(), &[image]);

        // Walk the centre column downward and find the row where U first
        // reaches one half.
        let column = 128usize;
        let mut rows: Vec<(usize, u8)> = Vec::new();
        for y in 0..64usize {
            let index = y * 256 + column;
            if fb.depth[index].is_finite() {
                rows.push((y, fb.colour[index][0]));
            }
        }
        assert!(rows.len() > 8, "the strip barely drew: {} rows", rows.len());
        // Rows run from the far edge at the top to the near edge at the bottom,
        // so U decreases down the column.
        let (top, _) = *rows.first().unwrap();
        let (bottom, _) = *rows.last().unwrap();
        let half = rows
            .iter()
            .find(|(_, u)| *u <= 128)
            .expect("U must cross one half somewhere down the strip");
        let fraction = (half.0 - top) as f32 / (bottom - top) as f32;

        // Affine interpolation puts U = 1/2 at the screen-space midpoint, so a
        // fraction near 0.5 is the failure. Perspective puts it where the
        // reciprocal depth is halfway between the two edges: with a depth ratio
        // of 41 that is a long way up the strip.
        assert!(
            fraction < 0.25,
            "U reached one half {fraction} of the way down the strip, which is \
             the affine answer; perspective correction puts it far higher"
        );
    }

    /// The recovered rule that is easiest to implement in the wrong place.
    /// `vmin` belongs to the clipped run, so a face the near plane cuts must
    /// rebase on the corner the clipper produced and not on the corner the
    /// author wrote. The two runs here differ only in whether the view cuts the
    /// face, and the sampled row must differ with them.
    #[test]
    fn path_a_rebases_on_the_clipped_run_rather_than_the_authored_face() {
        // A 4-tall image whose rows are distinguishable, so the V that reached
        // the sampler can be read off the colour.
        let image = Texture {
            width: 1,
            height: 4,
            mode_word: 1,
            texels: vec![
                [0, 0, 0, 255],
                [60, 0, 0, 255],
                [120, 0, 0, 255],
                [180, 0, 0, 255],
            ],
        };
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let mvp = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 1.0, 1000.0).multiply(view);

        let render = |near_z: f32| {
            let mut fb = Framebuffer::new(64, 64);
            let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [10, 10, 10]);
            face.corners = 3;
            face.positions[..3].copy_from_slice(&[
                Vec3::new(-4.0, -2.0, -6.0),
                Vec3::new(4.0, -2.0, -6.0),
                Vec3::new(0.0, 3.0, near_z),
            ]);
            // The apex carries the run's minimum V. Cut it off and the minimum
            // becomes whatever the clipper interpolates in its place.
            face.texels[..3].copy_from_slice(&[[0.0, 8.0], [0.0, 8.0], [0.0, 0.0]]);
            face.image = Some(0);
            let stats = draw_faces(&mut fb, mvp, &[face], unlit(), std::slice::from_ref(&image));
            (stats, fb)
        };

        let (whole, whole_frame) = render(-6.0);
        let (cut, cut_frame) = render(2.0);
        assert_eq!(whole.clipped_near_plane, 0, "this one is wholly in front");
        assert_eq!(
            cut.clipped_near_plane, 1,
            "this one is cut by the near plane"
        );

        // The base row is authored at V = 8. Whole, the run's minimum is 0, so
        // the base normalises to 8/4 = 2 — two images down, wrapping to row 0.
        // Cut, the minimum is whatever survives above the near plane, which is
        // strictly greater than 0, so the base lands somewhere else.
        let base_row = |frame: &Framebuffer| -> Option<[u8; 4]> {
            (0..64usize)
                .rev()
                .flat_map(|y| (0..64usize).map(move |x| y * 64 + x))
                .find(|&i| frame.depth[i].is_finite())
                .map(|i| frame.colour[i])
        };
        let whole_base = base_row(&whole_frame).expect("the whole face drew");
        let cut_base = base_row(&cut_frame).expect("the cut face drew");
        assert_ne!(
            whole_base, cut_base,
            "clipping did not change the polygon minimum, so vmin was taken \
             from the source geometry rather than from the submitted run"
        );
    }

    /// The reason faces are submitted whole rather than pre-fanned. Both
    /// triangles of a quad must be rebased on the *quad's* minimum V, so the
    /// two halves agree along the shared diagonal.
    #[test]
    fn a_quads_two_triangles_share_one_polygon_minimum() {
        let image = Texture {
            width: 1,
            height: 8,
            mode_word: 3,
            texels: (0..8).map(|i| [i as u8 * 30, 0, 0, 255]).collect(),
        };
        let mut fb = Framebuffer::new(96, 96);
        // The fan is (0, 1, 2) then (0, 2, 3). Corner 1 carries the run's
        // minimum V and belongs to the **first** triangle only; corners 0, 2
        // and 3 all carry the same V, so the second triangle is uniform and its
        // colour states outright which minimum was used.
        let face = textured_quad([[0.0, 4.0], [0.0, 0.0], [0.0, 4.0], [0.0, 4.0]], Some(0));
        draw_faces(&mut fb, camera(4.0, 1.0), &[face], unlit(), &[image]);

        // The quad spans a quarter of the frame about its centre, so this point
        // is inside the second triangle: its screen diagonal runs from bottom
        // left to top right and this is above it.
        let upper_left = fb.colour[42 * 96 + 42];
        assert!(
            fb.depth[42 * 96 + 42].is_finite(),
            "the quad missed the sample"
        );
        // Rebased on the quad's minimum of 0, the uniform V of 4 normalises to
        // 4/8, which selects row 4. Rebased on the second triangle's own corners
        // it would normalise to 0 and select row 0.
        assert_eq!(
            upper_left,
            [4 * 30, 0, 0, 255],
            "the second triangle rebased on its own corners, so vmin was taken \
             per triangle rather than per face"
        );
    }

    /// Fewer than three corners draws nothing at all, which is what the
    /// submission contract does and is not an error.
    #[test]
    fn a_face_with_fewer_than_three_corners_draws_nothing() {
        let mut fb = Framebuffer::new(32, 32);
        let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [255, 255, 255]);
        face.corners = 2;
        face.positions[..2].copy_from_slice(&[Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)]);
        let stats = draw_faces(&mut fb, camera(4.0, 1.0), &[face], Lighting::default(), &[]);
        assert_eq!(stats.rasterised, 0);
        assert_eq!(stats.degenerate, 1);
        assert_eq!(fb.covered_fraction(), 0.0);
    }

    /// The flat path must be untouched by the textured one. A face carrying no
    /// image and a triangle carrying the same corners must produce the same
    /// frame, or "kept and selectable" is not true.
    #[test]
    fn the_flat_path_agrees_with_an_unbound_face() {
        let mvp = camera(4.0, 1.0);
        let corners = [
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
        ];
        let albedo = [200, 60, 60];

        let mut flat = Framebuffer::new(64, 64);
        let flat_stats = draw(
            &mut flat,
            mvp,
            &[Triangle {
                positions: corners,
                albedo,
            }],
            Lighting::default(),
        );

        let mut faced = Framebuffer::new(64, 64);
        let face_stats = draw_faces(
            &mut faced,
            mvp,
            &[Face::triangle(corners, albedo)],
            Lighting::default(),
            &[],
        );

        assert_eq!(flat.colour, faced.colour);
        assert_eq!(flat.depth, faced.depth);
        assert_eq!(flat_stats, face_stats);
    }

    /// A face that tiles its image hundreds of times must still draw the image,
    /// not one smeared edge texel. This is the corpus case that made the earlier
    /// reading reject texel coordinates outright.
    #[test]
    fn a_face_tiling_its_image_draws_every_texel_rather_than_one_edge() {
        let mut fb = Framebuffer::new(128, 128);
        let image = checker(8, 0);
        // Path B over an 8-texel image divides by 7, so 700 is 100 tiles.
        let face = textured_quad(
            [[0.0, 0.0], [700.0, 0.0], [700.0, 700.0], [0.0, 700.0]],
            Some(0),
        );
        draw_faces(&mut fb, camera(4.0, 1.0), &[face], unlit(), &[image]);
        let reds = fb.colour.iter().filter(|c| **c == [255, 0, 0, 255]).count();
        let blues = fb.colour.iter().filter(|c| **c == [0, 0, 255, 255]).count();
        assert!(reds > 0 && blues > 0, "reds {reds}, blues {blues}");
        // A clamping sampler would return one corner texel everywhere and leave
        // one of these at zero.
        let ratio = reds.min(blues) as f32 / reds.max(blues) as f32;
        assert!(ratio > 0.5, "the checker did not tile evenly: {ratio}");
    }

    #[test]
    fn a_fresh_framebuffer_has_covered_nothing() {
        let fb = Framebuffer::new(16, 16);
        assert_eq!(fb.covered_fraction(), 0.0);
    }

    /// Coverage is asserted against the geometry rather than a threshold, which
    /// makes it a test of the projection scale. At distance 4 with a 90-degree
    /// vertical field of view the visible extent at the subject's depth is 8
    /// units across, so a 2-unit quad covers `(2/8)^2` of the frame.
    #[test]
    fn a_quad_covers_exactly_the_fraction_the_projection_implies() {
        let mut fb = Framebuffer::new(256, 256);
        let stats = draw(
            &mut fb,
            camera(4.0, 1.0),
            &quad([200, 60, 60]),
            Lighting::default(),
        );
        assert_eq!(stats.rasterised, 2);
        assert_eq!(stats.rejected_near_plane, 0);
        let expected = (2.0f32 / 8.0).powi(2);
        let actual = fb.covered_fraction();
        assert!(
            (actual - expected).abs() < 0.005,
            "covered {actual}, projection implies {expected}"
        );
    }

    #[test]
    fn geometry_wholly_behind_the_camera_is_rejected_and_counted() {
        let mut fb = Framebuffer::new(32, 32);
        // Camera at +Z looking at the origin; put the quad well behind it.
        let far_behind: Vec<Triangle> = quad([255, 255, 255])
            .into_iter()
            .map(|mut t| {
                for p in &mut t.positions {
                    p.z += 100.0;
                }
                t
            })
            .collect();
        let stats = draw(&mut fb, camera(4.0, 1.0), &far_behind, Lighting::default());
        assert_eq!(stats.rejected_near_plane, 2);
        assert_eq!(stats.clipped_near_plane, 0);
        assert_eq!(fb.covered_fraction(), 0.0);
    }

    /// The corner counts the clipper is specified to produce. A triangle cut by
    /// one plane can gain at most one vertex, and which case applies is decided
    /// by how many vertices are behind — not by how many edges cross, which is
    /// the same number in both cases.
    #[test]
    fn clipping_produces_the_corner_count_the_case_implies() {
        // Clip space directly: the near plane is `z = −w`, so `z + w` is the
        // signed distance and these are chosen to have the sign wanted.
        let front = [0.0f32, 0.0, 0.0, 1.0]; // distance +1
        let behind = [0.0f32, 0.0, -2.0, 1.0]; // distance −1

        let (_, none) = clip_frustum(&[front, front, front]);
        assert_eq!(none, 3, "an unclipped triangle passes through unchanged");
        let (_, one) = clip_frustum(&[behind, front, front]);
        assert_eq!(one, 4, "one vertex behind leaves a quadrilateral");
        let (_, two) = clip_frustum(&[behind, behind, front]);
        assert_eq!(two, 3, "two vertices behind leave a triangle");
        let (_, all) = clip_frustum(&[behind, behind, behind]);
        assert_eq!(all, 0, "nothing survives with all three behind");
    }

    /// Every clipped vertex must sit at or beyond the near plane, which for
    /// this projection means `w ≥ near`. That is what stops the perspective
    /// divide diverging, so it is asserted rather than assumed.
    #[test]
    fn clipping_leaves_no_vertex_the_perspective_divide_can_blow_up_on() {
        let near = 0.1f32;
        let mvp = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, near, 1000.0).multiply(
            Mat4::look_at(
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, -1.0),
                Vec3::new(0.0, 1.0, 0.0),
            ),
        );
        // Straddles the eye itself: one vertex behind the camera, one exactly
        // at it, one in front.
        let clip = [
            mvp.transform_point(Vec3::new(-1.0, 0.0, 5.0)),
            mvp.transform_point(Vec3::new(1.0, 0.0, 0.0)),
            mvp.transform_point(Vec3::new(0.0, 1.0, -5.0)),
        ];
        let (polygon, corners) = clip_frustum(&clip);
        assert!(corners >= 3, "the part in front should survive");
        for vertex in &polygon[..corners] {
            assert!(
                vertex[3] >= near - 1e-5,
                "w={} is nearer than the near plane {near}",
                vertex[3]
            );
        }
    }

    /// The geometric case the whole change exists for, asserted against what
    /// the projection implies rather than against a threshold.
    ///
    /// A ground plane one unit below a camera looking at the horizon, with a
    /// 90-degree vertical field of view, meets the eye ray at a depth equal to
    /// its drop — so its near edge leaves the bottom of the frame and its far
    /// edge at 100 units lands just below centre, at normalised `−0.01`. The
    /// covered fraction is therefore `(1 − 0.01) / 2`.
    ///
    /// Rejecting rather than clipping loses the whole plane: its near edge is
    /// level with the camera, so every triangle has a vertex at `w = 0`.
    #[test]
    fn a_ground_plane_running_under_the_camera_is_clipped_rather_than_lost() {
        let mut fb = Framebuffer::new(256, 256);
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let mvp = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 1000.0).multiply(view);
        // Wide enough that the full frame width is covered at every visible
        // depth, so the assertion is about the vertical extent alone.
        let a = Vec3::new(-500.0, -1.0, 0.0);
        let b = Vec3::new(500.0, -1.0, 0.0);
        let c = Vec3::new(500.0, -1.0, -100.0);
        let d = Vec3::new(-500.0, -1.0, -100.0);
        let ground = vec![
            Triangle {
                positions: [a, b, c],
                albedo: [90, 96, 104],
            },
            Triangle {
                positions: [a, c, d],
                albedo: [90, 96, 104],
            },
        ];
        let stats = draw(&mut fb, mvp, &ground, Lighting::default());
        assert_eq!(stats.rejected_near_plane, 0, "the plane is visible");
        assert_eq!(stats.clipped_near_plane, 2, "both triangles cross it");
        assert_eq!(stats.rasterised, 2);

        let expected = (1.0 - 0.01) / 2.0;
        let actual = fb.covered_fraction();
        assert!(
            (actual - expected).abs() < 0.01,
            "covered {actual}, geometry implies {expected}"
        );
    }

    /// Clipping must not perturb geometry that never touched the plane. A
    /// clipper that reorders or reinterpolates unclipped vertices would show up
    /// here and nowhere else.
    #[test]
    fn a_triangle_clear_of_the_near_plane_is_untouched_by_clipping() {
        let mvp = camera(4.0, 1.0);
        let mut with_clipping = Framebuffer::new(64, 64);
        let stats = draw(
            &mut with_clipping,
            mvp,
            &quad([200, 60, 60]),
            Lighting::default(),
        );
        assert_eq!(stats.clipped_near_plane, 0);
        let clip = [
            mvp.transform_point(Vec3::new(-1.0, -1.0, 0.0)),
            mvp.transform_point(Vec3::new(1.0, -1.0, 0.0)),
            mvp.transform_point(Vec3::new(1.0, 1.0, 0.0)),
        ];
        let (polygon, corners) = clip_frustum(&clip);
        assert_eq!(corners, 3);
        assert_eq!(&polygon[..3], &clip[..]);
    }

    /// **The fault this rasteriser had from its first frame.** A surface that
    /// crosses the near plane and is *large* projects to a screen-space triangle
    /// hundreds of thousands of pixels across, and interpolating depth across one
    /// of those in screen space loses the precision to place it: the depth stops
    /// tracking the surface and snaps to a couple of constants, one of which is
    /// near enough to beat geometry several times closer to the camera.
    ///
    /// The numbers here are the ones that produced it in the client. `bet3scn1`'s
    /// skydome has a horizontal underside at `y = 113,651` reaching 1.4 million
    /// units on each axis, so one of its corners sits behind a camera standing at
    /// `y = 900`; the building it struck through is 1.8 km away and 900 m tall.
    /// Measured against the projection, the backdrop's true normalised depth
    /// there is `0.999889` and the building's is `0.999477` — the backdrop is four
    /// times further off — and the rasteriser gave the backdrop `0.996906` on two
    /// rows in every three.
    ///
    /// The assertion is that the two do not **interleave**, which is the symptom,
    /// rather than a depth within a tolerance: a tolerance would have to be
    /// invented and the failure is not a tolerance failure.
    #[test]
    fn a_huge_surface_crossing_the_near_plane_does_not_win_over_nearer_geometry() {
        let mut fb = Framebuffer::new(256, 256);
        let eye = Vec3::new(0.0, 900.0, 0.0);
        let view = Mat4::look_at(
            eye,
            Vec3::new(0.0, 900.0, 10_000.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 50.0, 4_000_000.0).multiply(view);

        // The backdrop: a horizontal plane far above the camera, wide enough that
        // one corner is behind it. Drawn first, as a backdrop is.
        let far = 1_400_000.0;
        let sky = 113_651.0;
        let mut triangles = vec![Triangle {
            positions: [
                Vec3::new(far, sky, -far),
                Vec3::new(far, sky, far),
                Vec3::new(-far, sky, far),
            ],
            albedo: [40, 40, 40],
        }];
        // The near surface: an upright wall 1.8 km away and 900 m tall, spanning
        // the frame. Nothing about it is clipped.
        let wall = 184_518.0;
        let top = 93_993.0;
        for corners in [
            [
                Vec3::new(-200_000.0, 0.0, wall),
                Vec3::new(200_000.0, 0.0, wall),
                Vec3::new(200_000.0, top, wall),
            ],
            [
                Vec3::new(-200_000.0, 0.0, wall),
                Vec3::new(200_000.0, top, wall),
                Vec3::new(-200_000.0, top, wall),
            ],
        ] {
            triangles.push(Triangle {
                positions: corners,
                albedo: [220, 220, 220],
            });
        }
        draw(&mut fb, mvp, &triangles, Lighting::default());

        // The wall's top edge sits below the top of the frame, so the backdrop is
        // legitimately visible above it. The fault was never that the backdrop
        // appeared — it was that it appeared in stripes *through* the wall. So in
        // every column, every backdrop texel must lie above every wall texel.
        //
        // The wall's albedo is far brighter than the backdrop's and flat shading
        // cannot bring them within reach of each other, so brightness tells them
        // apart.
        let mut interleaved = Vec::new();
        for x in 0..256usize {
            let mut lowest_backdrop = None;
            let mut highest_wall = None;
            for y in 0..256usize {
                let red = fb.colour[y * 256 + x][0];
                if (20..100).contains(&red) {
                    lowest_backdrop = Some(y);
                } else if red >= 100 && highest_wall.is_none() {
                    highest_wall = Some(y);
                }
            }
            if let (Some(backdrop), Some(wall)) = (lowest_backdrop, highest_wall)
                && backdrop > wall
            {
                interleaved.push((x, wall, backdrop));
            }
        }
        assert!(
            interleaved.is_empty(),
            "the backdrop struck through the wall in {} columns; first (column, first wall row, \
             last backdrop row) {:?}",
            interleaved.len(),
            &interleaved[..interleaved.len().min(6)]
        );
    }

    #[test]
    fn a_zero_area_triangle_is_counted_rather_than_drawn() {
        let mut fb = Framebuffer::new(32, 32);
        let degenerate = vec![Triangle {
            positions: [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
            ],
            albedo: [255, 255, 255],
        }];
        let stats = draw(&mut fb, camera(4.0, 1.0), &degenerate, Lighting::default());
        assert_eq!(stats.degenerate, 1);
        assert_eq!(stats.rasterised, 0);
    }

    /// The depth test must keep the nearer surface. Without it a model renders
    /// with its far side showing through, which is easy to miss on a silhouette
    /// and obvious once shaded.
    #[test]
    fn the_nearer_surface_wins_regardless_of_submission_order() {
        let near_colour = [255, 0, 0];
        let far_colour = [0, 0, 255];
        let render = |order_far_first: bool| {
            let mut fb = Framebuffer::new(32, 32);
            let mut near = quad(near_colour);
            let mut far = quad(far_colour);
            for t in &mut far {
                for p in &mut t.positions {
                    p.z -= 2.0;
                }
            }
            for t in &mut near {
                for p in &mut t.positions {
                    p.z += 0.0;
                }
            }
            let mut all = Vec::new();
            if order_far_first {
                all.extend(far);
                all.extend(near);
            } else {
                all.extend(near);
                all.extend(far);
            }
            draw(&mut fb, camera(6.0, 1.0), &all, Lighting::default());
            fb.colour[32 * 16 + 16]
        };
        let a = render(true);
        let b = render(false);
        assert_eq!(a, b, "submission order changed the result");
        assert!(a[0] > a[2], "the nearer red surface should win: {a:?}");
    }

    #[test]
    fn nothing_is_drawn_outside_the_framebuffer() {
        let mut fb = Framebuffer::new(16, 16);
        let offscreen: Vec<Triangle> = quad([255, 255, 255])
            .into_iter()
            .map(|mut t| {
                for p in &mut t.positions {
                    p.x += 500.0;
                }
                t
            })
            .collect();
        draw(&mut fb, camera(4.0, 1.0), &offscreen, Lighting::default());
        assert_eq!(fb.covered_fraction(), 0.0);
    }

    /// A subject to the camera's right must land right of centre. This is the
    /// last place a mirrored image could be introduced after the converter.
    #[test]
    fn a_subject_to_the_right_lands_right_of_centre() {
        let mut fb = Framebuffer::new(64, 64);
        let shifted: Vec<Triangle> = quad([255, 255, 255])
            .into_iter()
            .map(|mut t| {
                for p in &mut t.positions {
                    p.x += 2.0;
                }
                t
            })
            .collect();
        draw(&mut fb, camera(8.0, 1.0), &shifted, Lighting::default());
        let covered_x: Vec<usize> = (0..64)
            .filter(|&x| (0..64).any(|y| fb.depth[y * 64 + x].is_finite()))
            .collect();
        assert!(!covered_x.is_empty(), "nothing drawn");
        let mean = covered_x.iter().sum::<usize>() as f32 / covered_x.len() as f32;
        assert!(mean > 32.0, "subject landed left of centre at x={mean}");
    }

    #[test]
    fn a_subject_above_centre_lands_in_the_upper_half() {
        let mut fb = Framebuffer::new(64, 64);
        let raised: Vec<Triangle> = quad([255, 255, 255])
            .into_iter()
            .map(|mut t| {
                for p in &mut t.positions {
                    p.y += 2.0;
                }
                t
            })
            .collect();
        draw(&mut fb, camera(8.0, 1.0), &raised, Lighting::default());
        let covered_y: Vec<usize> = (0..64)
            .filter(|&y| (0..64).any(|x| fb.depth[y * 64 + x].is_finite()))
            .collect();
        assert!(!covered_y.is_empty(), "nothing drawn");
        let mean = covered_y.iter().sum::<usize>() as f32 / covered_y.len() as f32;
        assert!(mean < 32.0, "raised subject drew low at y={mean}");
    }

    /// A flat face at a given `z`, filling the view, in a chosen colour.
    fn slab(z: f32, albedo: [u8; 3]) -> Face {
        let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], albedo);
        face.corners = 4;
        face.positions[..4].copy_from_slice(&[
            Vec3::new(-4.0, -4.0, z),
            Vec3::new(4.0, -4.0, z),
            Vec3::new(4.0, 4.0, z),
            Vec3::new(-4.0, 4.0, z),
        ]);
        face
    }

    fn drawn_colour(faces: &[Face]) -> [u8; 4] {
        let mut fb = Framebuffer::new(16, 16);
        fb.clear([0, 0, 0, 255]);
        draw_faces(&mut fb, camera(8.0, 1.0), faces, unlit(), &[]);
        fb.colour[8 * 16 + 8]
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_slab_fixture_holds() {
        // the_later_of_two_coplanar_faces_wins
        // **The later of two coplanar faces is the one seen**, because the
        // original's depth compare is `GR_CMP_LEQUAL` and it draws the ground quad
        // before the scene. `bet1scn1` authors 574 road triangles in the ground
        // quad's own plane, so this is the rule that decides whether a city has
        // roads. See [`DEPTH_TEST_IS_LESS_OR_EQUAL`].
        {
            let first = slab(0.0, [200, 0, 0]);
            let second = slab(0.0, [0, 200, 0]);
            assert_eq!(
                drawn_colour(&[first, second]),
                [0, 200, 0, 255],
                "the_later_of_two_coplanar_faces_wins"
            );
            assert_eq!(
                drawn_colour(&[second, first]),
                [200, 0, 0, 255],
                "the_later_of_two_coplanar_faces_wins"
            );
        }
        // a_face_offset_by_one_device_step_loses_to_a_coplanar_one
        // **A face offset by a device depth step loses to a coplanar one**, whether
        // it is drawn before or after. That is what the ground quad carries, and it
        // is what stops a floor and a road interpolated from wildly different
        // endpoints from deciding the tie per pixel on `f32` rounding.
        {
            let floor = Face {
                depth_offset_steps: 1.0,
                ..slab(0.0, [200, 0, 0])
            };
            let road = slab(0.0, [0, 200, 0]);
            assert_eq!(
                drawn_colour(&[floor, road]),
                [0, 200, 0, 255],
                "a_face_offset_by_one_device_step_loses_to_a_coplanar_one"
            );
            assert_eq!(
                drawn_colour(&[road, floor]),
                [0, 200, 0, 255],
                "a_face_offset_by_one_device_step_loses_to_a_coplanar_one"
            );
        }
        // an_offset_face_still_occludes_what_is_behind_it
        // **And it still occludes what is genuinely behind it.** The offset is one
        // step of a 65,535-step buffer, not a licence to draw last: a surface a
        // long way under the floor stays under it, which is what `gra3scn1` needs —
        // its geometry reaches 3,208 units below `Y = 0`.
        {
            let floor = Face {
                depth_offset_steps: 1.0,
                ..slab(0.0, [200, 0, 0])
            };
            let under = slab(-2.0, [0, 200, 0]);
            assert_eq!(
                drawn_colour(&[floor, under]),
                [200, 0, 0, 255],
                "an_offset_face_still_occludes_what_is_behind_it"
            );
            assert_eq!(
                drawn_colour(&[under, floor]),
                [200, 0, 0, 255],
                "an_offset_face_still_occludes_what_is_behind_it"
            );
        }
    }

    /// The builder's arithmetic, pinned on both shapes it can take. A vertical
    /// projected edge — every shipped tag — gives an axis-aligned square
    /// hanging from the anchor; any other direction crosses the halves, which
    /// is reproduced rather than tidied because it is what the code at
    /// `0x1004EEB5` does.
    /// A particle ahead of the eye draws a square of its size, hanging right
    /// and down from its projection, blended at its alpha; one behind the eye
    /// draws nothing.
    #[test]
    fn a_particle_draws_a_small_square_at_its_projection() {
        let (width, height) = (64u32, 64u32);
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let projection = Mat4::perspective(90f32.to_radians(), 1.0, 1.0, 100_000.0);
        let mvp = projection.multiply(view);
        let mut frame = Framebuffer::new(width, height);
        frame.clear([0, 0, 0, 255]);
        assert!((particle_size(100.0) - 4.975).abs() < 1e-4);
        assert_eq!(particle_size(30_000.0), 2.0);
        assert_eq!(particle_size(-5.0), 2.0);
        let ahead = Particle {
            position: Vec3::new(0.0, 0.0, -100.0),
            colour: [255, 0, 0],
            alpha: 255,
        };
        let behind = Particle {
            position: Vec3::new(0.0, 0.0, 100.0),
            colour: [0, 255, 0],
            alpha: 255,
        };
        assert_eq!(draw_particles(&mut frame, mvp, &[ahead, behind]), 1);
        let red: Vec<(u32, u32)> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|(x, y)| frame.colour[(*y * width + *x) as usize] == [255, 0, 0, 255])
            .collect();
        assert_eq!(red.len(), 25, "a five-pixel square: {red:?}");
        assert!(red.contains(&(32, 32)), "hanging from the centre");
        assert!(!red.contains(&(31, 31)));
        // At alpha 50 the square tints rather than covers.
        let mut tinted = Framebuffer::new(width, height);
        tinted.clear([0, 0, 0, 255]);
        let faint = Particle { alpha: 50, ..ahead };
        draw_particles(&mut tinted, mvp, &[faint]);
        assert_eq!(tinted.colour[(32 * width + 32) as usize], [50, 0, 0, 255]);
    }

    #[test]
    fn sprite_corners_follow_the_builders_two_half_differences() {
        let square = sprite_corners([100.0, 40.0], [100.0, 140.0]);
        assert_eq!(
            square,
            [[50.0, 40.0], [50.0, 140.0], [150.0, 140.0], [150.0, 40.0]],
            "side equals the edge's length, top edge centred on the anchor"
        );
        // The texel table pairs with the corner order: the two corners sharing
        // the anchor's column take U = 0, the other two U = 1.
        let texels = sprite_texels();
        assert_eq!(texels[0][0], 0.0);
        assert_eq!(texels[1][0], 0.0);
        assert_eq!(texels[2][0], 1.0);
        assert_eq!(texels[3][0], 1.0);
        assert_eq!(
            sprite_corners([0.0, 0.0], [20.0, 10.0]),
            [[-5.0, -10.0], [15.0, 20.0], [5.0, 0.0], [25.0, 10.0]],
            "the crossed halves of a diagonal edge"
        );
    }

    /// A vertical edge two units tall at the origin, seen from a camera four
    /// units away.
    fn edge() -> Sprite {
        Sprite {
            anchor: Vec3::new(0.0, 1.0, 0.0),
            marker: Vec3::new(0.0, -1.0, 0.0),
            image: None,
            albedo: [200, 120, 40],
        }
    }

    fn orbit(bearing_degrees: f32, distance: f32) -> Mat4 {
        let (sin, cos) = bearing_degrees.to_radians().sin_cos();
        let view = Mat4::look_at(
            Vec3::new(distance * sin, 0.0, distance * cos),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 1000.0).multiply(view)
    }

    fn covered(fb: &Framebuffer) -> usize {
        fb.depth.iter().filter(|d| d.is_finite()).count()
    }

    /// Which pixels an **effect** left, by colour rather than by depth.
    ///
    /// An effect writes no depth — see `DepthPolicy::EFFECT` — so the depth
    /// buffer is not a record of what one covered, and a test that asks it
    /// gets an empty answer rather than a wrong one.
    fn painted(fb: &Framebuffer) -> Vec<usize> {
        fb.colour
            .iter()
            .enumerate()
            .filter(|(_, colour)| **colour != [0, 0, 0, 255])
            .map(|(i, _)| i)
            .collect()
    }

    /// **The property the project owner described.** An explosion looks about
    /// the same from every angle, and this is why: the square is built from
    /// the projection of one vertical edge, and a vertical edge projects the
    /// same from every bearing. A card drawn as geometry would thin to nothing
    /// at 90 degrees; the sprite covers the same pixels at every one of these.
    #[test]
    fn a_sprite_reads_the_same_from_every_bearing() {
        let mut counts = Vec::new();
        for bearing in [0.0f32, 30.0, 90.0, 135.0, 180.0, 270.0] {
            let mut fb = Framebuffer::new(96, 96);
            let stats = draw_sprites(&mut fb, orbit(bearing, 4.0), &[edge()], &[]);
            assert_eq!(stats.rasterised, 1, "bearing {bearing}");
            counts.push(painted(&fb).len());
        }
        assert!(counts[0] > 0, "nothing drawn");
        assert!(
            counts.iter().all(|c| *c == counts[0]),
            "coverage varies with bearing: {counts:?}"
        );
    }

    /// The square hangs from the anchor: its top row is the anchor's projected
    /// row, its bottom row the marker's, and it is as wide as it is tall.
    #[test]
    fn a_sprite_hangs_from_its_anchor_and_is_square() {
        let mvp = orbit(0.0, 4.0);
        let mut fb = Framebuffer::new(100, 100);
        draw_sprites(&mut fb, mvp, &[edge()], &[]);
        let project = |point: Vec3| -> [f32; 2] {
            let clip = mvp.transform_point(point);
            [
                (clip[0] / clip[3] * 0.5 + 0.5) * 100.0,
                (1.0 - (clip[1] / clip[3] * 0.5 + 0.5)) * 100.0,
            ]
        };
        let anchor = project(edge().anchor);
        let marker = project(edge().marker);

        let (mut min_x, mut max_x, mut min_y, mut max_y) = (u32::MAX, 0, u32::MAX, 0);
        for i in painted(&fb) {
            let (x, y) = ((i % 100) as u32, (i / 100) as u32);
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let side = marker[1] - anchor[1];
        assert!(
            side > 10.0,
            "the edge projects to {side} pixels, too few to measure"
        );
        assert!(
            (min_y as f32 - anchor[1]).abs() <= 1.0,
            "top row {min_y} vs anchor {anchor:?}"
        );
        assert!(
            (max_y as f32 - marker[1]).abs() <= 1.0,
            "bottom row {max_y} vs marker {marker:?}"
        );
        assert!(
            ((max_x - min_x) as i64 - (max_y - min_y) as i64).abs() <= 1,
            "not square: {}x{}",
            max_x - min_x,
            max_y - min_y
        );
        assert!(
            ((min_x + max_x) as f32 / 2.0 - anchor[0]).abs() <= 1.0,
            "not centred on the anchor's column"
        );
    }

    /// A wall filling the view between the eye and a sprite behind it, with
    /// the pixels the sprite covers when it is alone.
    fn wall_over(sprite: Sprite, mvp: Mat4, z: f32) -> (Framebuffer, Vec<usize>) {
        let mut alone = Framebuffer::new(64, 64);
        draw_sprites(&mut alone, mvp, &[sprite], &[]);
        let covered = painted(&alone);
        assert!(!covered.is_empty());

        let mut fb = Framebuffer::new(64, 64);
        let mut wall = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [0, 0, 200]);
        wall.corners = 4;
        wall.positions[..4].copy_from_slice(&[
            Vec3::new(-3.0, -3.0, z),
            Vec3::new(3.0, -3.0, z),
            Vec3::new(3.0, 3.0, z),
            Vec3::new(-3.0, 3.0, z),
        ]);
        draw_faces(&mut fb, mvp, &[wall], unlit(), &[]);
        assert!(fb.covered_fraction() > 0.9, "the wall fills the view");
        (fb, covered)
    }

    /// Draw sprites through the stage under one effect policy.
    fn sprites_at(
        target: &mut Framebuffer,
        mvp: Mat4,
        sprites: &[Sprite],
        effects: EffectDepth,
        reach: Reach,
    ) {
        let size = (target.width, target.height);
        let images: [crate::texture::Texture; 0] = [];
        let mut device = crate::software::SoftwareDevice::new(target, &images);
        let mut stage = crate::submit::Stage::new(&mut device, size);
        stage.effects = effects;
        stage.sprites(&mut DrawStats::default(), mvp, sprites, &images, reach);
        device.frame_boundary();
    }

    /// **An effect behind a wall is hidden by it**, which the owner reported
    /// on `sol4scn1` and which the original does not do.
    #[test]
    fn a_sprite_behind_a_wall_is_hidden_by_it() {
        let mvp = orbit(0.0, 4.0);
        // A wall at z = 2, between the eye at z = 4 and the edge at z = 0.
        let (mut fb, sprite_pixels) = wall_over(edge(), mvp, 2.0);
        sprites_at(
            &mut fb,
            mvp,
            &[edge()],
            EffectDepth::World,
            Reach::UNBOUNDED,
        );
        for i in sprite_pixels {
            assert_eq!(fb.colour[i], [0, 0, 200, 255], "pixel {i} shows the wall");
        }
    }

    /// **And the original's policy is still one setting away.** The lever is
    /// there because the module's own devices draw an effect in front of
    /// everything: the sprite builder hands every corner a reciprocal W of
    /// one, and the plugin without a depth buffer resolves by draw order.
    #[test]
    fn the_classic_policy_draws_a_sprite_over_the_wall_in_front_of_it() {
        let mvp = orbit(0.0, 4.0);
        let (mut fb, sprite_pixels) = wall_over(edge(), mvp, 2.0);
        sprites_at(
            &mut fb,
            mvp,
            &[edge()],
            EffectDepth::InFront,
            Reach::UNBOUNDED,
        );
        for i in sprite_pixels {
            assert_eq!(
                fb.colour[i],
                [200, 120, 40, 255],
                "pixel {i} shows the sprite"
            );
        }
    }

    /// **A hit on a wall is not cut in half by the wall it hit.** The square
    /// is tested at the near face of the ball it stands for, not at its
    /// anchor, so an explosion anchored on a surface still draws whole. That
    /// is the fault the owner flew before this pass was put in front of the
    /// world, and it is why the pull exists; see `SPRITE_NEAR_FACE`.
    #[test]
    fn a_sprite_anchored_on_a_wall_is_not_cut_by_it() {
        let mvp = orbit(0.0, 4.0);
        let eye = Vec3::new(0.0, 0.0, 4.0);
        let reach = Reach {
            eye: Some(eye),
            ..Reach::UNBOUNDED
        };
        // The sprite's anchor sits exactly in the wall's plane.
        let on_wall = Sprite {
            anchor: Vec3::new(0.0, 1.0, 2.0),
            marker: Vec3::new(0.0, -1.0, 2.0),
            ..edge()
        };
        let mut alone = Framebuffer::new(64, 64);
        sprites_at(
            &mut alone,
            mvp,
            &[on_wall],
            EffectDepth::World,
            Reach::UNBOUNDED,
        );
        let covered = painted(&alone);
        assert!(!covered.is_empty());

        let (mut fb, _) = wall_over(on_wall, mvp, 2.0);
        sprites_at(&mut fb, mvp, &[on_wall], EffectDepth::World, reach);
        let shown = covered
            .iter()
            .filter(|i| fb.colour[**i] == [200, 120, 40, 255])
            .count();
        assert_eq!(
            shown,
            covered.len(),
            "the wall cut {} of the square's {} pixels",
            covered.len() - shown,
            covered.len()
        );
    }

    /// **An effect sorted against the world leaves no depth behind**, so one
    /// drawn in front of another does not stop it blending and nothing drawn
    /// after the effects is occluded by them. The original's policy does write,
    /// which is what the lever restores along with the depth itself.
    #[test]
    fn a_sprite_sorted_against_the_world_writes_no_depth() {
        let mvp = orbit(0.0, 4.0);
        let mut fb = Framebuffer::new(64, 64);
        sprites_at(
            &mut fb,
            mvp,
            &[edge()],
            EffectDepth::World,
            Reach::UNBOUNDED,
        );
        assert!(!painted(&fb).is_empty(), "the sprite drew");
        assert!(
            fb.depth.iter().all(|d| !d.is_finite()),
            "the sprite left depth behind"
        );
    }

    /// Two overlapping sprites: the nearer one is on top whichever order they
    /// were submitted in, because the draw sorts them back to front.
    #[test]
    fn overlapping_sprites_are_drawn_back_to_front() {
        let mvp = orbit(0.0, 4.0);
        let far = edge();
        let near = Sprite {
            anchor: Vec3::new(0.0, 1.0, 1.0),
            marker: Vec3::new(0.0, -1.0, 1.0),
            albedo: [20, 200, 20],
            ..edge()
        };
        for sprites in [[far, near], [near, far]] {
            let mut fb = Framebuffer::new(64, 64);
            draw_sprites(&mut fb, mvp, &sprites, &[]);
            // The centre pixel is inside both squares.
            let centre = 32 * 64 + 32;
            assert_eq!(fb.colour[centre], [20, 200, 20, 255]);
        }
    }

    /// The image spans the square, U across and V down, without the texel
    /// normalisation a face gets: the builder's table is already unit.
    #[test]
    fn a_sprite_draws_its_image_across_the_square() {
        let mut fb = Framebuffer::new(64, 64);
        // **Cleared to something the ramp does not hold**, because the square
        // is found by colour now that an effect writes no depth, and the
        // ramp's own first texel is black.
        const BACKGROUND: [u8; 4] = [255, 0, 255, 255];
        fb.clear(BACKGROUND);
        let sprite = Sprite {
            image: Some(0),
            ..edge()
        };
        let stats = draw_sprites(&mut fb, orbit(0.0, 4.0), &[sprite], &[ramp(2, 0)]);
        assert_eq!(stats.rasterised, 1);
        let drawn: Vec<[u8; 4]> = fb
            .colour
            .iter()
            .copied()
            .filter(|c| *c != BACKGROUND)
            .collect();
        assert!(drawn.iter().all(|c| c[0] < 2), "the albedo leaked through");
        assert!(drawn.iter().any(|c| c[0] == 0) && drawn.iter().any(|c| c[0] == 1));
    }

    /// A square built from a point behind the eye has no projection, so the
    /// sprite is dropped whole rather than drawn from garbage.
    #[test]
    fn a_sprite_behind_the_near_plane_is_rejected_whole() {
        let mut fb = Framebuffer::new(32, 32);
        let behind = Sprite {
            anchor: Vec3::new(0.0, 1.0, 10.0),
            marker: Vec3::new(0.0, -1.0, 10.0),
            ..edge()
        };
        let stats = draw_sprites(&mut fb, orbit(0.0, 4.0), &[behind], &[]);
        assert_eq!(stats.rejected_near_plane, 1);
        assert_eq!(stats.rasterised, 0);
        assert_eq!(covered(&fb), 0);
    }

    /// A point light adds each channel of its colour by the cosine inside its
    /// box and nothing outside it, with no falloff in between.
    /// **The owner's falloff** (2026-10-12): the light weighs one at its
    /// position, `(1 - (d / r)^2)^2` between, nothing at the radius and in
    /// the box's corners beyond it; the box's own law is untouched.
    #[test]
    fn a_falling_light_weighs_by_distance_and_ends_at_its_radius() {
        assert_eq!(falloff_weight(0.0, 100.0), 1.0);
        assert_eq!(falloff_weight(50.0, 100.0), 0.5625);
        assert_eq!(falloff_weight(100.0, 100.0), 0.0);
        assert_eq!(falloff_weight(150.0, 100.0), 0.0);
        assert_eq!(falloff_weight(10.0, 0.0), 0.0);
        let boxed = PointLight {
            position: Vec3::new(0.0, 10.0, 0.0),
            radius: 100.0,
            colour: [0.6, 0.6, 0.2],
            falloff: false,
        };
        let falling = PointLight {
            falloff: true,
            ..boxed
        };
        assert_eq!(falling.packed_radius(), -100.0);
        assert_eq!(boxed.packed_radius(), 100.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        // Straight under it, ten away: the box gives the colour; the falloff
        // takes 0.99 squared of it.
        let near = falling.term(Vec3::new(0.0, 0.0, 0.0), up);
        let weight = falloff_weight(10.0, 100.0);
        assert!((near[0] - 0.6 * weight).abs() < 1e-6, "{near:?}");
        assert_eq!(boxed.term(Vec3::new(0.0, 0.0, 0.0), up), [0.6, 0.6, 0.2]);
        // In the box's corner, past the radius, a face turned toward the
        // light: the box lights it, the falloff does not.
        let corner = Vec3::new(90.0, 10.0, 90.0);
        let toward = Vec3::new(-1.0, 0.0, 0.0);
        assert!(boxed.term(corner, toward)[0] > 0.0);
        assert_eq!(falling.term(corner, toward), [0.0; 3]);
    }

    #[test]
    fn a_point_light_lights_only_the_side_of_a_face_that_faces_it() {
        // Q10 of the wave 4 review: one-sided, as both builds have it.
        for falloff in [false, true] {
            let light = PointLight {
                position: Vec3::new(0.0, 0.0, 0.0),
                radius: 10_000.0,
                colour: [0.6, 0.6, 0.2],
                falloff,
            };
            let centre = Vec3::new(0.0, 0.0, 1_000.0);
            let facing = light.term(centre, Vec3::new(0.0, 0.0, -1.0));
            assert!(facing[0] > 0.5, "{facing:?}");
            // The same face seen from its back: nothing, under either law.
            assert_eq!(light.term(centre, Vec3::new(0.0, 0.0, 1.0)), [0.0; 3]);
            // Turned away a little past edge-on: nothing either.
            let past = Vec3::new(1.0, 0.0, 0.01).normalised();
            assert_eq!(light.term(centre, past), [0.0; 3]);
        }
    }

    #[test]
    fn a_point_light_adds_by_the_cosine_inside_its_box_and_nothing_outside() {
        let light = PointLight {
            position: Vec3::new(0.0, 1_000.0, 0.0),
            radius: 10_000.0,
            colour: [0.2, 0.2, 0.2],
            falloff: false,
        };
        let up = Vec3::new(0.0, 1.0, 0.0);
        let sum = |t: [f32; 3]| t[0] + t[1] + t[2];
        // Straight under the light: the full term.
        let under = sum(light.term(Vec3::new(0.0, 0.0, 0.0), up));
        assert!((under - 0.6).abs() < 1e-5, "{under}");
        // Nine thousand units along: still inside the box, the cosine only.
        let along = sum(light.term(Vec3::new(9_000.0, 0.0, 0.0), up));
        let expected = 0.6 * (1_000.0f32 / (9_000.0f32.powi(2) + 1_000.0f32.powi(2)).sqrt());
        assert!((along - expected).abs() < 1e-5, "{along} vs {expected}");
        // Eleven thousand along: outside the box, nothing.
        assert_eq!(light.term(Vec3::new(11_000.0, 0.0, 0.0), up), [0.0; 3]);
        // Edge-on: nothing.
        assert!(sum(light.term(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0))).abs() < 1e-6);
        // **The channels stay apart**: a red light under a grey face makes it
        // red, not brighter grey, and an explosion's colour makes it
        // brown-yellow.
        let red = PointLight {
            colour: [1.0, 0.0, 0.0],
            falloff: false,
            ..light
        };
        let mut fb = Framebuffer::new(16, 16);
        // Wound to face up, toward the light: a point light is one-sided.
        let face = Face::triangle(
            [
                Vec3::new(-1.0, 0.0, -1.0),
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, -1.0),
            ],
            [100, 100, 100],
        );
        let view = Mat4::look_at(
            Vec3::new(0.0, 4.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
        );
        let mvp = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 100.0).multiply(view);
        let lights = [red];
        draw_faces(
            &mut fb,
            mvp,
            &[face],
            Lighting {
                // Edge-on to the sun, so the fixed term is the ambient alone.
                direction: Vec3::new(1.0, 0.0, 0.0),
                ambient: 0.25,
                dynamic: &lights,
                ..Lighting::default()
            },
            &[],
        );
        let lit = fb
            .colour
            .iter()
            .zip(&fb.depth)
            .find(|(_, d)| d.is_finite())
            .map(|(c, _)| *c)
            .expect("the face drew");
        assert!(
            lit[0] > lit[1] && lit[1] == lit[2],
            "red tint expected, got {lit:?}"
        );

        let dark = Lighting {
            direction: Vec3::new(0.0, -1.0, 0.0),
            ambient: 0.0,
            dynamic: &[],
            ..Lighting::default()
        };
        let lit = Lighting {
            dynamic: std::slice::from_ref(&light),
            ..dark
        };
        // A floor facing the sun sideways is black without the light and
        // brightened by it.
        let floor = Triangle {
            positions: [
                Vec3::new(-100.0, 0.0, 100.0),
                Vec3::new(100.0, 0.0, 100.0),
                Vec3::new(0.0, 0.0, -100.0),
            ],
            albedo: [200, 200, 200],
        };
        let eye = Vec3::new(0.0, 300.0, 400.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 10_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        );
        let mut without = Framebuffer::new(64, 64);
        without.clear([0, 0, 0, 255]);
        draw(
            &mut without,
            mvp,
            &[floor],
            Lighting {
                direction: Vec3::new(1.0, 0.0, 0.0),
                ..dark
            },
        );
        let mut with = Framebuffer::new(64, 64);
        with.clear([0, 0, 0, 255]);
        draw(
            &mut with,
            mvp,
            &[floor],
            Lighting {
                direction: Vec3::new(1.0, 0.0, 0.0),
                ..lit
            },
        );
        let centre = 32 * 64 + 32;
        assert_eq!(without.colour[centre][0], 0, "unlit by a sideways sun");
        assert!(
            (39..=40).contains(&with.colour[centre][0]),
            "0.2 of 200 from the light alone, per channel: {:?}",
            with.colour[centre]
        );
    }

    /// A shadow face is a flat half-black over what is under it, and its own
    /// interior is darkened exactly once however the fan cuts it.
    #[test]
    fn a_shadow_darkens_the_ground_by_a_half_once() {
        // A square well inside the view, wound so its normal points up.
        let square = |y: f32| {
            let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
            corners[0] = Vec3::new(-1_000.0, y, -1_000.0);
            corners[1] = Vec3::new(-1_000.0, y, 1_000.0);
            corners[2] = Vec3::new(1_000.0, y, 1_000.0);
            corners[3] = Vec3::new(1_000.0, y, -1_000.0);
            corners
        };
        let shadow = Shadow::flat(square(600.0), 4, 0.0);
        assert!(
            casts_shadow(&shadow.corners[..4]),
            "wound with its normal up"
        );
        let eye = Vec3::new(0.0, 6_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(128, 128);
        frame.clear([200, 200, 200, 255]);
        let depth_before = frame.depth[64 * 128 + 64];
        assert_eq!(draw_shadows(&mut frame, mvp, &[shadow]), 1);
        // 200 × (1 − 128/255) = 99.6, truncated to 99. Twice would be 49.
        assert_eq!(
            frame.colour[64 * 128 + 64],
            [99, 99, 99, 255],
            "one half, and only one"
        );
        assert_eq!(
            frame.depth[64 * 128 + 64],
            depth_before,
            "a shadow writes no depth"
        );
        assert_eq!(
            frame.colour[0],
            [200, 200, 200, 255],
            "the corner is outside the square"
        );

        // **The fan's shared edge is owned once.** The square is drawn as two
        // triangles that share the diagonal; every pixel along it must be the
        // single half, not the double.
        let doubled = frame
            .colour
            .iter()
            .filter(|texel| texel[0] < 99 && texel[0] > 0)
            .count();
        assert_eq!(doubled, 0, "no pixel of one face darkened twice");
    }

    /// Two faces that overlap on the ground darken twice, because the
    /// original submits each as its own polygon. A Mech's shoulders over its
    /// legs really do print a darker patch.
    #[test]
    fn overlapping_shadow_faces_compound() {
        let square = |y: f32| {
            let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
            corners[0] = Vec3::new(-1_000.0, y, -1_000.0);
            corners[1] = Vec3::new(-1_000.0, y, 1_000.0);
            corners[2] = Vec3::new(1_000.0, y, 1_000.0);
            corners[3] = Vec3::new(1_000.0, y, -1_000.0);
            corners
        };
        let one = Shadow::flat(square(600.0), 4, 0.0);
        let eye = Vec3::new(0.0, 6_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(128, 128);
        frame.clear([200, 200, 200, 255]);
        assert_eq!(draw_shadows(&mut frame, mvp, &[one, one]), 2);
        // 99 × (1 − 128/255) = 49.3, truncated to 49.
        assert_eq!(frame.colour[64 * 128 + 64], [49, 49, 49, 255]);
    }

    /// The cull: `0x1005D2F5` drops a face whose world normal points down, so
    /// only the upward-facing half of a body reaches the ground.
    #[test]
    fn a_downward_facing_face_casts_no_shadow() {
        let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
        // The same square wound the other way about, which points its normal
        // at the floor.
        corners[0] = Vec3::new(-1_000.0, 600.0, -1_000.0);
        corners[1] = Vec3::new(1_000.0, 600.0, -1_000.0);
        corners[2] = Vec3::new(1_000.0, 600.0, 1_000.0);
        corners[3] = Vec3::new(-1_000.0, 600.0, 1_000.0);
        assert!(!casts_shadow(&corners[..4]), "its normal points down");
        let eye = Vec3::new(0.0, 6_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(128, 128);
        frame.clear([200, 200, 200, 255]);
        assert_eq!(
            draw_shadows(&mut frame, mvp, &[Shadow::flat(corners, 4, 0.0)]),
            0
        );
        assert_eq!(frame.colour[64 * 128 + 64], [200, 200, 200, 255]);
    }

    /// **A body standing between the eye and a shadow hides it**, and the
    /// shadow still leaves the depth buffer for whatever draws next.
    ///
    /// This is the arm the owner's flight chose. The first build drew shadows
    /// in front of the world, on the argument that two of the three shipped
    /// devices do; flown on `bet1scn1` and `lut4scn1` the shadows showed
    /// through buildings, which is a fault anyone sees. See
    /// [`rasterise_shadow`].
    #[test]
    fn a_shadow_is_hidden_by_what_stands_in_front_of_it() {
        let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
        corners[0] = Vec3::new(-1_000.0, 600.0, -1_000.0);
        corners[1] = Vec3::new(-1_000.0, 600.0, 1_000.0);
        corners[2] = Vec3::new(1_000.0, 600.0, 1_000.0);
        corners[3] = Vec3::new(1_000.0, 600.0, -1_000.0);
        let shadow = Shadow::flat(corners, 4, 0.0);
        let eye = Vec3::new(0.0, 6_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(128, 128);
        frame.clear([200, 200, 200, 255]);
        // A lid between the eye and the ground, drawn first so its depth
        // stands.
        draw(
            &mut frame,
            mvp,
            &[
                Triangle {
                    positions: [
                        Vec3::new(-1_000.0, 3_000.0, -1_000.0),
                        Vec3::new(-1_000.0, 3_000.0, 1_000.0),
                        Vec3::new(1_000.0, 3_000.0, 1_000.0),
                    ],
                    albedo: [200, 200, 200],
                },
                Triangle {
                    positions: [
                        Vec3::new(-1_000.0, 3_000.0, -1_000.0),
                        Vec3::new(1_000.0, 3_000.0, 1_000.0),
                        Vec3::new(1_000.0, 3_000.0, -1_000.0),
                    ],
                    albedo: [200, 200, 200],
                },
            ],
            Lighting {
                ambient: 1.0,
                ..Lighting::default()
            },
        );
        let lit = frame.colour[64 * 128 + 64];
        let depth_before = frame.depth[64 * 128 + 64];
        draw_shadows(&mut frame, mvp, &[shadow]);
        assert_eq!(
            frame.colour[64 * 128 + 64],
            lit,
            "the lid stands between the eye and the shadow"
        );
        assert_eq!(
            frame.depth[64 * 128 + 64],
            depth_before,
            "and the shadow leaves the depth for whatever draws next"
        );

        // **And the same shadow with nothing over it still draws**, so the
        // test above is about the lid and not about the shadow having gone
        // missing.
        let mut clear = Framebuffer::new(128, 128);
        clear.clear([200, 200, 200, 255]);
        assert_eq!(draw_shadows(&mut clear, mvp, &[shadow]), 1);
        assert_eq!(clear.colour[64 * 128 + 64], [99, 99, 99, 255]);
    }

    /// **A shadow wins its tie against the surface it is cast onto**, at every
    /// camera height — which is what makes the depth test above usable at all.
    ///
    /// The worst case is `shadow_height(0.0)`, which takes no five-unit lift,
    /// so the shadow's plane and the floor's are one plane. They are not the
    /// same *triangles*, so their screen-space interpolations disagree in the
    /// last bits and a bare `LESSEQUAL` eats the shadow. Measured at three
    /// camera heights with [`SHADOW_DEPTH_STEPS`] forced to zero: 36 per cent
    /// of the shadow survives from above and **none of it** from near the
    /// ground, where the floor's depth changes fastest per pixel. With the one
    /// step, all of it survives at all three. Same fault, and the same unit of
    /// fix, as [`Face::depth_offset_steps`] on a road coplanar with the floor
    /// under it.
    #[test]
    fn a_shadow_is_not_z_fought_by_the_floor_it_lies_on() {
        let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
        corners[0] = Vec3::new(-1_000.0, 600.0, -1_000.0);
        corners[1] = Vec3::new(-1_000.0, 600.0, 1_000.0);
        corners[2] = Vec3::new(1_000.0, 600.0, 1_000.0);
        corners[3] = Vec3::new(1_000.0, 600.0, -1_000.0);
        let shadow = Shadow::flat(corners, 4, shadow_height(0.0));
        let floor = |a: Vec3, b: Vec3, c: Vec3| Triangle {
            positions: [a, b, c],
            albedo: [200, 200, 200],
        };
        let shadowed = |frame: &Framebuffer| {
            frame
                .colour
                .iter()
                .filter(|texel| texel[0] > 0 && texel[0] < 150)
                .count()
        };
        for (label, eye) in [
            ("from above", Vec3::new(0.0, 3_000.0, 4_000.0)),
            ("at head height", Vec3::new(0.0, 600.0, 5_000.0)),
            ("near the ground", Vec3::new(0.0, 200.0, 4_000.0)),
        ] {
            let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
                Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
            );

            // What the shadow covers with nothing under it to fight.
            let mut bare = Framebuffer::new(256, 256);
            bare.clear([200, 200, 200, 255]);
            assert_eq!(draw_shadows(&mut bare, mvp, &[shadow]), 1);
            let alone = bare.colour.iter().filter(|texel| texel[0] < 200).count();
            assert!(alone > 500, "{label}: the probe should cover something");

            // The same shadow over a floor in its own plane, from two
            // triangles a hundred times its size so the two interpolations
            // are not the same arithmetic.
            let mut frame = Framebuffer::new(256, 256);
            frame.clear([0, 0, 0, 255]);
            draw(
                &mut frame,
                mvp,
                &[
                    floor(
                        Vec3::new(-20_000.0, 0.0, -20_000.0),
                        Vec3::new(-20_000.0, 0.0, 20_000.0),
                        Vec3::new(20_000.0, 0.0, 20_000.0),
                    ),
                    floor(
                        Vec3::new(-20_000.0, 0.0, -20_000.0),
                        Vec3::new(20_000.0, 0.0, 20_000.0),
                        Vec3::new(20_000.0, 0.0, -20_000.0),
                    ),
                ],
                Lighting {
                    ambient: 1.0,
                    ..Lighting::default()
                },
            );
            let before = shadowed(&frame);
            draw_shadows(&mut frame, mvp, &[shadow]);
            let kept = shadowed(&frame) - before;
            assert_eq!(
                kept,
                alone,
                "{label}: the floor took {} of the shadow's {alone} pixels",
                alone - kept
            );
        }
    }

    /// **A draped shadow rides over ground a flat one would be buried in.**
    ///
    /// The original casts onto one height; the client samples the support
    /// under each corner, because the flat plane depth-tests away against
    /// rising ground and reads as the shadow clipping into the hill. Here the
    /// ground under the far half of the square stands a hundred units above
    /// the near half: cast flat onto the lower half's height the far half
    /// vanishes, and draped it does not.
    #[test]
    fn a_draped_shadow_survives_ground_a_flat_one_sinks_into() {
        const LOW: f32 = 0.0;
        const HIGH: f32 = 100.0;
        let mut corners = [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS];
        corners[0] = Vec3::new(-1_000.0, 600.0, -1_000.0);
        corners[1] = Vec3::new(-1_000.0, 600.0, 1_000.0);
        corners[2] = Vec3::new(1_000.0, 600.0, 1_000.0);
        corners[3] = Vec3::new(1_000.0, 600.0, -1_000.0);
        // The step in the ground runs across `z`, so corners 1 and 2 stand on
        // the high half and 0 and 3 on the low.
        let mut draped = Shadow::flat(corners, 4, shadow_height(LOW));
        draped.heights[1] = shadow_height(HIGH);
        draped.heights[2] = shadow_height(HIGH);
        let flat = Shadow::flat(corners, 4, shadow_height(LOW));

        let eye = Vec3::new(0.0, 2_500.0, 3_000.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        );
        let step = |a: Vec3, b: Vec3, c: Vec3| Triangle {
            positions: [a, b, c],
            albedo: [200, 200, 200],
        };
        let ground = |target: &mut Framebuffer| {
            target.clear([0, 0, 0, 255]);
            draw(
                target,
                mvp,
                &[
                    // The low half, `z` negative.
                    step(
                        Vec3::new(-9_000.0, LOW, -9_000.0),
                        Vec3::new(-9_000.0, LOW, 0.0),
                        Vec3::new(9_000.0, LOW, 0.0),
                    ),
                    step(
                        Vec3::new(-9_000.0, LOW, -9_000.0),
                        Vec3::new(9_000.0, LOW, 0.0),
                        Vec3::new(9_000.0, LOW, -9_000.0),
                    ),
                    // The high half, `z` positive.
                    step(
                        Vec3::new(-9_000.0, HIGH, 0.0),
                        Vec3::new(-9_000.0, HIGH, 9_000.0),
                        Vec3::new(9_000.0, HIGH, 9_000.0),
                    ),
                    step(
                        Vec3::new(-9_000.0, HIGH, 0.0),
                        Vec3::new(9_000.0, HIGH, 9_000.0),
                        Vec3::new(9_000.0, HIGH, -0.0),
                    ),
                ],
                Lighting {
                    ambient: 1.0,
                    ..Lighting::default()
                },
            );
        };
        let shadowed = |frame: &Framebuffer| {
            frame
                .colour
                .iter()
                .filter(|texel| texel[0] > 0 && texel[0] < 150)
                .count()
        };

        let mut with_flat = Framebuffer::new(256, 256);
        ground(&mut with_flat);
        let before = shadowed(&with_flat);
        draw_shadows(&mut with_flat, mvp, &[flat]);
        let flat_kept = shadowed(&with_flat) - before;

        let mut with_drape = Framebuffer::new(256, 256);
        ground(&mut with_drape);
        let before = shadowed(&with_drape);
        draw_shadows(&mut with_drape, mvp, &[draped]);
        let draped_kept = shadowed(&with_drape) - before;

        assert!(
            flat_kept > 0,
            "the flat shadow should still reach the low half"
        );
        assert!(
            draped_kept > flat_kept * 3 / 2,
            "draping should recover the half the step buries: {draped_kept} against {flat_kept}"
        );
    }

    /// The height a shadow is cast onto, `0x1005D3CF`–`0x1005D3F4`: the bias
    /// is taken only when the support height is not exactly zero, which is
    /// the branch a static object — whose `+0x74` no method ever writes —
    /// falls into.
    #[test]
    fn a_shadow_takes_the_ground_bias_only_off_the_world_plane() {
        assert_eq!(shadow_height(0.0), 0.0);
        assert_eq!(shadow_height(1_200.0), 1_200.0 + SHADOW_GROUND_BIAS);
        assert_eq!(shadow_height(-40.0), -40.0 + SHADOW_GROUND_BIAS);
    }

    /// A glow is brightest at its centre and gone at its rim, writes no
    /// depth, and one behind the eye draws nothing.
    #[test]
    fn a_glow_fades_from_its_centre_to_its_rim() {
        let glow = GroundGlow {
            rim_heights: None,
            centre: Vec3::new(0.0, 0.0, 0.0),
            size: 2_000.0,
            colour: [0, 200, 200],
        };
        // From nine thousand up the frame's half-height is 5,196 units, so
        // the star's three-thousand-unit tips sit inside it and the frame's
        // corners, 7,348 out, lie beyond its reach.
        let eye = Vec3::new(0.0, 9_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(256, 256);
        frame.clear([0, 0, 0, 255]);
        let depth_before = frame.depth[128 * 256 + 128];
        assert_eq!(draw_glows(&mut frame, mvp, &[glow]), 1);
        let centre = frame.colour[128 * 256 + 128];
        let edge = frame.colour[128 * 256 + 8];
        assert!(
            centre[1] >= 90 && centre[1] <= 105,
            "half of 200 at the centre, less the layer's resolution: {centre:?}"
        );
        assert!(
            edge[1] < centre[1],
            "fading outward: {edge:?} vs {centre:?}"
        );
        assert_eq!(frame.colour[0][1], 0, "the corner is outside the star");
        assert_eq!(
            frame.depth[128 * 256 + 128],
            depth_before,
            "no depth written"
        );

        // Above the eye, which looks down: every corner behind the near plane.
        let behind = GroundGlow {
            rim_heights: None,
            centre: Vec3::new(0.0, 12_000.0, 0.0),
            ..glow
        };
        let mut frame = Framebuffer::new(256, 256);
        frame.clear([0, 0, 0, 255]);
        assert_eq!(draw_glows(&mut frame, mvp, &[behind]), 0);
    }

    /// **What a face costs that is never drawn**, which on the chain-fire
    /// profile is 96 per cent of them: 3,742 submitted and 159 rasterised.
    /// Printed rather than asserted; run with `--ignored --nocapture` in
    /// release.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a timing, printed rather than asserted; run with --nocapture"]
    fn a_rejected_face_reports_its_cost() {
        let mvp =
            Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(Mat4::look_at(
                Vec3::new(0.0, 300.0, 0.0),
                Vec3::new(0.0, 300.0, 1.0),
                Vec3::new(0.0, 1.0, 0.0),
            ));
        let images: Vec<Texture> = Vec::new();
        let face_at = |x: f32, y: f32, z: f32| {
            Face::triangle(
                [
                    Vec3::new(x, y, z),
                    Vec3::new(x + 60.0, y, z),
                    Vec3::new(x + 30.0, y + 60.0, z),
                ],
                [200, 180, 160],
            )
        };
        // Behind the camera: rejected at the near plane, the cheapest exit.
        let behind: Vec<Face> = (0..4_000)
            .map(|i| face_at(i as f32 * 3.0, 300.0, -4_000.0))
            .collect();
        // In front but far off to the side: transformed, clipped, then
        // rejected off screen — which is the arm the profile takes most.
        let aside: Vec<Face> = (0..4_000)
            .map(|i| face_at(400_000.0 + i as f32 * 3.0, 300.0, 20_000.0))
            .collect();

        for (label, faces) in [("behind the eye", &behind), ("off to the side", &aside)] {
            let mut frame = Framebuffer::new(320, 200);
            frame.clear([0, 0, 0, 255]);
            // One pass to warm, then timed passes.
            let stats = draw_faces(&mut frame, mvp, faces, Lighting::default(), &images);
            let rounds = 40;
            let started = std::time::Instant::now();
            for _ in 0..rounds {
                draw_faces(&mut frame, mvp, faces, Lighting::default(), &images);
            }
            let seconds = started.elapsed().as_secs_f64();
            let each = seconds / (rounds as f64 * faces.len() as f64);
            println!(
                "{label}: {:.1} ns a face over {} faces ({} rasterised, {} near, {} off screen)",
                each * 1e9,
                faces.len(),
                stats.rasterised,
                stats.rejected_near_plane,
                stats.rejected_off_screen
            );
        }
    }

    /// A glow filling the whole frame and twenty of them, timed: the drawer
    /// writes straight into the frame, and an owner's missile salvo puts
    /// twenty on the ground at once under a camera that may be inside one.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a timing, printed rather than asserted; run with --nocapture"]
    fn a_full_frame_glow_is_cheap() {
        let glow = GroundGlow {
            rim_heights: None,
            centre: Vec3::new(0.0, 0.0, 0.0),
            size: 5_000.0,
            colour: [0x96, 0x80, 0x00],
        };
        let eye = Vec3::new(0.0, 300.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.6, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(960, 600);
        frame.clear([0, 0, 0, 255]);
        let started = std::time::Instant::now();
        assert_eq!(draw_glows(&mut frame, mvp, &[glow]), 1);
        let one = started.elapsed();
        let twenty: Vec<GroundGlow> = (0..20)
            .map(|i| GroundGlow {
                rim_heights: None,
                centre: Vec3::new(i as f32 * 100.0, 0.0, 0.0),
                ..glow
            })
            .collect();
        let started = std::time::Instant::now();
        draw_glows(&mut frame, mvp, &twenty);
        println!(
            "one full-frame glow {one:?}, twenty {:?}",
            started.elapsed()
        );
    }

    /// Two triangles sharing a spoke blend a pixel on it once: the centre
    /// column of a glow seen from straight above is no brighter than its
    /// neighbours.
    #[test]
    fn a_glow_has_no_seam_down_its_spokes() {
        let glow = GroundGlow {
            rim_heights: None,
            centre: Vec3::new(0.0, 0.0, 0.0),
            size: 2_000.0,
            colour: [0, 200, 0],
        };
        let eye = Vec3::new(0.0, 9_000.0, 1.0);
        let mvp = Mat4::perspective(60f32.to_radians(), 1.0, 10.0, 100_000.0).multiply(
            Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        );
        let mut frame = Framebuffer::new(260, 260);
        frame.clear([0, 0, 0, 255]);
        draw_glows(&mut frame, mvp, &[glow]);
        // Along the row through the centre, no pixel is brighter than the
        // apex's half alpha — a doubled blend would reach three quarters —
        // and each is within a few levels of its neighbours' mean, the apex
        // itself included: no spike where a spoke crosses.
        let row = 130;
        for x in 80..180 {
            let here = i32::from(frame.colour[row * 260 + x][1]);
            let left = i32::from(frame.colour[row * 260 + x - 1][1]);
            let right = i32::from(frame.colour[row * 260 + x + 1][1]);
            assert!(here <= 101, "over the apex's half alpha at x {x}: {here}");
            assert!(
                (here - (left + right) / 2).abs() <= 6,
                "seam at x {x}: {left} {here} {right}"
            );
        }
    }
}

#[cfg(test)]
mod glow_depth_tests {
    use super::*;
    use crate::software::SoftwareDevice;
    use crate::submit::Stage;

    /// A floor at `Y = 0` and, when asked for, a wall standing across the
    /// right half of it between the eye and the ground behind.
    fn scene(wall: bool) -> Vec<Face> {
        let grey = [90, 90, 90];
        let mut faces = Vec::new();
        let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
            faces.push(Face::triangle([a, b, c], grey));
            faces.push(Face::triangle([a, c, d], grey));
        };
        quad(
            Vec3::new(-40_000.0, 0.0, -40_000.0),
            Vec3::new(-40_000.0, 0.0, 40_000.0),
            Vec3::new(40_000.0, 0.0, 40_000.0),
            Vec3::new(40_000.0, 0.0, -40_000.0),
        );
        if wall {
            quad(
                Vec3::new(1_000.0, 0.0, 6_000.0),
                Vec3::new(1_000.0, 6_000.0, 6_000.0),
                Vec3::new(14_000.0, 6_000.0, 6_000.0),
                Vec3::new(14_000.0, 0.0, 6_000.0),
            );
        }
        faces
    }

    /// The eye behind and above the origin, looking down the `Z` axis.
    fn eye() -> Mat4 {
        Mat4::perspective(60f32.to_radians(), 320.0 / 240.0, 64.0, 200_000.0).multiply(
            Mat4::look_at(
                Vec3::new(0.0, 4_000.0, 18_000.0),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ),
        )
    }

    /// One frame: the faces, then two glows lying on the floor — one on the
    /// left in the open, one on the right behind where the wall stands.
    fn frame(effects: EffectDepth, wall: bool) -> Framebuffer {
        let faces = scene(wall);
        let mvp = eye();
        let mut target = Framebuffer::new(320, 240);
        target.clear([0, 0, 0, 255]);
        draw_faces(&mut target, mvp, &faces, Lighting::default(), &[]);
        let glow = |x: f32| GroundGlow {
            centre: Vec3::new(x, 0.0, 0.0),
            size: 2_500.0,
            colour: [0, 255, 0],
            rim_heights: None,
        };
        let glows = [glow(-6_000.0), glow(6_000.0)];
        let size = (target.width, target.height);
        {
            let mut device = SoftwareDevice::new(&mut target, &[]);
            let mut stage = Stage::new(&mut device, size);
            stage.effects = effects;
            stage.glows(&mut DrawStats::default(), mvp, &glows);
            device.frame_boundary();
        }
        target
    }

    /// How many pixels of the left and right halves carry the glow's green
    /// over the grey the floor and the wall are.
    fn glowing(target: &Framebuffer) -> (usize, usize) {
        let half = target.width as usize / 2;
        let mut left = 0;
        let mut right = 0;
        for y in 0..target.height as usize {
            for x in 0..target.width as usize {
                let p = target.colour[y * target.width as usize + x];
                if i32::from(p[1]) - i32::from(p[0]) > 10 {
                    if x < half {
                        left += 1;
                    } else {
                        right += 1;
                    }
                }
            }
        }
        (left, right)
    }

    /// **The closing condition of the ground glow's depth**, both halves of
    /// it at once.
    ///
    /// With no wall, both glows lie in the floor at the floor's own depth
    /// and both must survive the compare: that is the tie the policy's pull
    /// exists for, and a glow that loses it is a glow nobody sees. Put the
    /// wall in front of the right one and it must go, while the left one is
    /// untouched — that is the fault the owner reported on 2026-09-11.
    #[test]
    fn a_glow_survives_the_ground_it_lies_on_and_not_the_wall_in_front_of_it() {
        let (open_left, open_right) = glowing(&frame(EffectDepth::World, false));
        assert!(open_left > 200, "the glow in the open: {open_left} px");
        assert!(open_right > 200, "the glow in the open: {open_right} px");
        let (walled_left, walled_right) = glowing(&frame(EffectDepth::World, true));
        assert_eq!(
            walled_left, open_left,
            "the wall is on the right and must not touch the left glow"
        );
        assert!(
            walled_right * 20 < open_right,
            "the wall hides all but the edge of the glow behind it:              {walled_right} px of {open_right}"
        );
    }

    /// **And the original's policy still draws through it**, which is what
    /// `MERCS_EFFECT_DEPTH=classic` is for: the same wall, the same glow,
    /// and the glow in front of the wall rather than behind it.
    #[test]
    fn the_classic_policy_still_draws_the_glow_over_the_wall() {
        let (_, open_right) = glowing(&frame(EffectDepth::InFront, false));
        let (_, walled_right) = glowing(&frame(EffectDepth::InFront, true));
        assert!(open_right > 200, "the glow in the open: {open_right} px");
        assert!(
            walled_right >= open_right,
            "the original draws its glow over the wall:              {walled_right} px against {open_right}"
        );
    }
}

#[cfg(test)]
mod glow_rim_tests {
    use super::*;

    /// The rim is flat at the centre's height until heights are given, and
    /// then each point takes its own, in the fan's order; the tips reach
    /// half a size past the corners.
    #[test]
    fn the_rim_is_flat_until_draped_and_then_each_point_takes_its_height() {
        let mut glow = GroundGlow {
            centre: Vec3::new(10.0, 5.0, 20.0),
            size: 2.0,
            colour: [1, 2, 3],
            rim_heights: None,
        };
        let flat = glow.rim_points();
        assert!(flat.iter().all(|p| p.y == 5.0));
        assert_eq!((flat[0].x, flat[0].z), (12.0, 18.0), "a corner");
        assert_eq!(
            (flat[1].x, flat[1].z),
            (13.0, 20.0),
            "a tip, a size and a half out"
        );
        assert_eq!((flat[7].x, flat[7].z), (10.0, 17.0));
        glow.rim_heights = Some([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let draped = glow.rim_points();
        for (i, point) in draped.iter().enumerate() {
            assert_eq!(point.y, (i + 1) as f32);
            assert_eq!((point.x, point.z), (flat[i].x, flat[i].z));
        }
    }
}
