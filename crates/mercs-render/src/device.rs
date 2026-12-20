//! The device seam: what the engine hands a renderer, and the trait a
//! renderer implements to receive it.
//!
//! **This is the original's own boundary, moved in.** The engine at
//! `0x10001081` and its siblings project, clip in depth, normalise texels,
//! light and fog, and then hand a device a run of 36-byte vertices in
//! screen space with a mode selector and a texture handle; the device clips
//! to its rectangle, fans from vertex 0, interpolates and fills. Three
//! shipped plugins implement that contract and agree on all of it but the
//! depth buffer, which is why [ADR 0015](../../../docs/decisions/0015-hardware-rendering.md)
//! makes it the seam between this project's two backends: the submission
//! stage in [`crate::submit`] is written once and runs for both, and what a
//! device does with a [`Submission`] is the only thing written twice. See
//! `docs/PLAN_GPU_PORT.md`, section 1, and
//! `docs/reverse-engineering/renderer-plugin-interface.md`.
//!
//! Three departures from the recovered interface, each a decision:
//!
//! - [`DeviceVertex`] carries **three** intensities where [`RenderVertex`]
//!   carries one. The single `i32` is the sixteen-bit devices' scalar; the
//!   eight-bit device's lighting branch keeps three channels apart in slots
//!   outside the record, and that is the branch this project builds
//!   (`docs/PLAN_GPU_PORT.md`, section 3.1);
//! - a [`DepthPolicy`] per submission. Depth is where the three plugins
//!   disagree completely, and this project has decided by flight what a
//!   shadow and a sprite do against the buffer; where the devices agree the
//!   mode implies the state, where they disagree the submission says;
//! - every image is resident from load and named by a [`TextureHandle`],
//!   where the original rebuilds a stack descriptor per submission on the
//!   model path. A GPU cannot work that way.
//!
//! [`RenderVertex`] is the recovered record itself, exact, with the tests
//! the four renderer documents each deferred under "no renderer code lands
//! yet". Nothing draws from it; it is the vocabulary the rest of this
//! module is measured against.

use mercs_assets::hud_art::HudArt;

use crate::hud_canvas::HudCanvas;
use crate::math::Vec3;
use crate::overlay::Rect;
use crate::palette::{DisplayPalette, GlassRemap, PaletteRemap, Transition, Vignette};
use crate::raster::{DrawStats, Framebuffer};

/// The recovered 36-byte submission record, field for field.
/// `docs/formats/render-vertex.md`, *Layout*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderVertex {
    /// `+0x00`, screen-space X in pixels.
    pub x: f32,
    /// `+0x04`, screen-space Y in pixels.
    pub y: f32,
    /// `+0x08`, the depth term.
    pub depth: f32,
    /// `+0x0C`, the reciprocal homogeneous W.
    pub reciprocal_w: f32,
    /// `+0x10`, the light intensity, `0..=255`, **an integer**.
    pub intensity: i32,
    /// `+0x14..+0x17`, red, green, blue, alpha, in that byte order.
    pub colour: [u8; 4],
    /// `+0x18`, the specular/fog word; the high byte is the fog factor and
    /// the three low bytes are retained rather than discarded.
    pub fog_word: u32,
    /// `+0x1C`, texture U, normalised and unbounded.
    pub u: f32,
    /// `+0x20`, texture V, normalised and unbounded.
    pub v: f32,
}

impl RenderVertex {
    /// The record's stride, `0x24`.
    pub const SIZE: usize = 36;

    /// Encode as the caller lays the record out in memory, little-endian.
    #[must_use]
    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0x00..0x04].copy_from_slice(&self.x.to_le_bytes());
        out[0x04..0x08].copy_from_slice(&self.y.to_le_bytes());
        out[0x08..0x0C].copy_from_slice(&self.depth.to_le_bytes());
        out[0x0C..0x10].copy_from_slice(&self.reciprocal_w.to_le_bytes());
        out[0x10..0x14].copy_from_slice(&self.intensity.to_le_bytes());
        out[0x14..0x18].copy_from_slice(&self.colour);
        out[0x18..0x1C].copy_from_slice(&self.fog_word.to_le_bytes());
        out[0x1C..0x20].copy_from_slice(&self.u.to_le_bytes());
        out[0x20..0x24].copy_from_slice(&self.v.to_le_bytes());
        out
    }

    /// Decode one record. Every field survives a round trip, the unnamed
    /// specular bytes included.
    #[must_use]
    pub fn decode(bytes: &[u8; Self::SIZE]) -> Self {
        let f = |at: usize| {
            f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let w = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        Self {
            x: f(0x00),
            y: f(0x04),
            depth: f(0x08),
            reciprocal_w: f(0x0C),
            intensity: w(0x10) as i32,
            colour: [bytes[0x14], bytes[0x15], bytes[0x16], bytes[0x17]],
            fog_word: w(0x18),
            u: f(0x1C),
            v: f(0x20),
        }
    }

    /// The fog factor, the high byte of the specular/fog word.
    #[must_use]
    pub fn fog(&self) -> u8 {
        (self.fog_word >> 24) as u8
    }

    /// The colour the device composes: each channel times the intensity,
    /// **shifted down by eight** — a truncating shift, so full intensity is
    /// `(255 × 255) >> 8 = 254`, one level under unity. Alpha passes through
    /// unmodulated. `docs/formats/render-vertex.md`, *Colour composition*:
    /// Classic keeps the shift exactly, and this is it.
    #[must_use]
    pub fn modulated(&self) -> [u8; 4] {
        let i = self.intensity.clamp(0, 255);
        let m = |c: u8| ((i32::from(c) * i) >> 8) as u8;
        [
            m(self.colour[0]),
            m(self.colour[1]),
            m(self.colour[2]),
            self.colour[3],
        ]
    }
}

/// The triangles a run of `count` vertices expands into: a convex fan
/// anchored at vertex 0, `(0, i + 1, i + 2)`, and **nothing at all below
/// three**, which is not an error. Confirmed from two independently
/// written plugin emitters, so a property of the contract.
pub fn fan(count: usize) -> impl Iterator<Item = [usize; 3]> {
    (0..count.saturating_sub(2)).map(|i| [0, i + 1, i + 2])
}

/// The submission mode selector, `0x00` through `0x14`, closed, with every
/// member the simulation never issues retained. Families from
/// `docs/formats/render-vertex.md`, *Mode selector*; the four this client
/// issues are named, the rest carry their number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Mode {
    Textured00 = 0x00,
    Textured01 = 0x01,
    /// Textured, opaque: model geometry whose image carries no alpha. On
    /// `dx5draw`: Gouraud, bilinear, wrap, no blend, no key.
    TexturedOpaque = 0x02,
    Textured03 = 0x03,
    Textured04 = 0x04,
    Textured05 = 0x05,
    Textured06 = 0x06,
    /// The clamped four-vertex quad from the fixed buffer; not issued here.
    TexturedClampedQuad = 0x07,
    /// Textured, alpha-blended and colour-keyed: model geometry whose image
    /// carries alpha, and the sprites. On `dx5draw`: Gouraud, bilinear,
    /// wrap, source-over, key on.
    TexturedBlended = 0x08,
    Textured09 = 0x09,
    Textured0A = 0x0A,
    Textured0B = 0x0B,
    Textured0C = 0x0C,
    Textured0D = 0x0D,
    Untextured0E = 0x0E,
    /// Untextured, constant colour: the flat face classes and the
    /// full-screen overlay quad.
    Flat = 0x0F,
    Untextured10 = 0x10,
    /// Untextured with a per-vertex alpha: the glows, the shadows and the
    /// particles, through `0x1005C979`.
    FlatBlended = 0x11,
    Line12 = 0x12,
    Line13 = 0x13,
    Points = 0x14,
}

impl Mode {
    /// Every member, in selector order.
    pub const ALL: [Mode; 21] = [
        Mode::Textured00,
        Mode::Textured01,
        Mode::TexturedOpaque,
        Mode::Textured03,
        Mode::Textured04,
        Mode::Textured05,
        Mode::Textured06,
        Mode::TexturedClampedQuad,
        Mode::TexturedBlended,
        Mode::Textured09,
        Mode::Textured0A,
        Mode::Textured0B,
        Mode::Textured0C,
        Mode::Textured0D,
        Mode::Untextured0E,
        Mode::Flat,
        Mode::Untextured10,
        Mode::FlatBlended,
        Mode::Line12,
        Mode::Line13,
        Mode::Points,
    ];

    /// The selector's value.
    #[must_use]
    pub fn selector(self) -> u8 {
        self as u8
    }

    /// The mode a selector names, or `None` past `0x14`.
    #[must_use]
    pub fn from_selector(selector: u8) -> Option<Self> {
        Self::ALL.get(usize::from(selector)).copied()
    }

    /// Whether the family samples an image: `0x00` through `0x0D`.
    #[must_use]
    pub fn is_textured(self) -> bool {
        self.selector() <= 0x0D
    }
}

/// The render-state channel's ids, closed over what was recovered and
/// retaining the unenumerated ones. The simulation issues only
/// [`StateId::ClipRect`]; everything else is driven inside the plugins.
/// `docs/behavior/render-state.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StateId {
    ShadingMode = 0,
    FogEnable = 1,
    TextureAddress = 2,
    TextureFilter = 3,
    BlendMode = 4,
    OpaqueScalar = 5,
    ColourKey = 6,
    Unenumerated7 = 7,
    Unenumerated8 = 8,
    Reset = 9,
    DeviceSpecific10 = 10,
    DeviceSpecific11 = 11,
    Unenumerated12 = 12,
    Unenumerated13 = 13,
    Unenumerated14 = 14,
    /// A pointer to four floats in the permuted order [`ClipRect`] keeps.
    ClipRect = 15,
}

/// The device's clip rectangle in the state channel's **permuted** order:
/// `[x min, y max, x max, y min]`. It is built from a [`Rect`] rather than
/// written by hand, because the viewport record it derives from is ordered
/// `[x0, y0, x1, y1]` and a memberwise copy is the trap the render vertex
/// document records. `docs/formats/render-vertex.md`, *Clipping*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRect {
    pub values: [f32; 4],
}

impl ClipRect {
    /// From a pixel rectangle, whose right and bottom edges are exclusive.
    #[must_use]
    pub fn from_rect(rect: Rect) -> Self {
        let x0 = rect.x as f32;
        let y0 = rect.y as f32;
        let x1 = (rect.x + rect.width.max(0)) as f32;
        let y1 = (rect.y + rect.height.max(0)) as f32;
        Self {
            values: [x0, y1, x1, y0],
        }
    }

    #[must_use]
    pub fn x_min(&self) -> f32 {
        self.values[0]
    }
    #[must_use]
    pub fn y_max(&self) -> f32 {
        self.values[1]
    }
    #[must_use]
    pub fn x_max(&self) -> f32 {
        self.values[2]
    }
    #[must_use]
    pub fn y_min(&self) -> f32 {
        self.values[3]
    }

    /// Whether a pixel position is inside.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x_min() && x < self.x_max() && y >= self.y_min() && y < self.y_max()
    }
}

/// A resident image, by the index the device was given it at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureHandle(pub u32);

/// What this project's devices consume: the record with the intensity
/// widened to three channels in 8.8 fixed point, the fog as its byte, and
/// the texel pair not yet premultiplied by the reciprocal W (the device's
/// rectangle clip does that, as the original's does).
///
/// `x` and `y` are pixels of the current [`Viewport`], from its top-left;
/// `depth` is `0..=1` with `0` at the near plane, before the viewport's
/// depth range is applied.
///
/// `repr(C)`, because the hardware device's vertex buffer is this record
/// as bytes — 36 of them, the recovered record's own stride — and its
/// layout test pins each field's offset.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct DeviceVertex {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub reciprocal_w: f32,
    /// Per channel, `0..=256` in 8.8: `256` leaves a texel alone, which is
    /// this project's unmodulated full rather than the record's 255 and its
    /// 254 ceiling; a host choice the plan's section 3.1 records.
    pub intensity: [u16; 3],
    pub colour: [u8; 4],
    /// The visibility byte: `255` is clear, and the device blends
    /// `255 - fog` of the fog colour in.
    pub fog: u8,
    pub u: f32,
    pub v: f32,
}

impl DeviceVertex {
    /// The intensity that leaves a texel alone.
    pub const FULL: u16 = 256;
}

/// What a submission does against the depth buffer. Where the three plugins
/// agree the mode implies it; where they do not, this says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthPolicy {
    /// Compare against the buffer, less-or-equal.
    pub test: bool,
    /// Write the fragment's depth back.
    pub write: bool,
    /// Steps of the original's 65,535 the fragment is pushed **away** by
    /// before the compare, slope-scaled; negative pulls it towards the eye.
    /// See `Face::depth_offset_steps` and `SHADOW_DEPTH_STEPS`.
    pub offset_steps: f32,
    /// **With [`Self::write`], the least texel alpha whose fragment writes
    /// its depth** (ADR 0150): `0` writes every drawn fragment's, as every
    /// policy but one does. A keyed face drawn under a floor is drawn and
    /// tested wherever its texel is not wholly clear, and leaves the depth
    /// only where its texel is at least this opaque: a helicopter's rotor
    /// disc, whose blades hide what is behind them and whose faint disc and
    /// clear texels hide nothing. An untextured submission ignores it.
    pub write_floor: u8,
}

impl DepthPolicy {
    /// A model face: tested and written, no offset.
    pub const FACE: Self = Self {
        test: true,
        write: true,
        offset_steps: 0.0,
        write_floor: 0,
    };
    /// A sprite or a particle at the near plane: written, never tested, so
    /// it lands in front of everything drawn before it.
    pub const IN_FRONT: Self = Self {
        test: false,
        write: true,
        offset_steps: 0.0,
        write_floor: 0,
    };
    /// A glow under the original's policy: in front of everything and
    /// leaving no depth behind.
    pub const OVERLAY: Self = Self {
        test: false,
        write: false,
        offset_steps: 0.0,
        write_floor: 0,
    };
    /// A glow standing where it lies: **tested, not written, and pulled
    /// towards the eye** by `raster::GLOW_DEPTH_STEPS`.
    ///
    /// The pull is the whole difference from [`Self::EFFECT`], and it is
    /// there because a glow is a decal *in* the surface it lies on rather
    /// than a card standing in front of one: draped on the support, its
    /// corners carry the ground's own depth and the compare is a tie. See
    /// `raster::GLOW_DEPTH_STEPS`.
    ///
    /// **The software device recognises the glow layer by this policy and
    /// by [`Self::OVERLAY`]**, so it must stay distinct from the shadow's,
    /// which is the same mode with one step; `the_glow_and_shadow_policies_
    /// are_distinct` holds that.
    pub const GLOW: Self = Self {
        test: true,
        write: false,
        offset_steps: -crate::raster::GLOW_DEPTH_STEPS,
        write_floor: 0,
    };
    /// An effect standing at its own place in the world: **tested and not
    /// written**.
    ///
    /// Tested so that the geometry in front of it hides it, which the
    /// original's devices did not do — see
    /// `mercs_render::raster::EffectDepth`. Not written for two reasons that
    /// both matter: overlapping effects have to blend rather than the nearer
    /// one occluding the farther, and an effect must not leave depth behind
    /// for anything drawn after it, which is what the untested policy beside
    /// this one does.
    pub const EFFECT: Self = Self {
        test: true,
        write: false,
        offset_steps: 0.0,
        write_floor: 0,
    };
}

/// **Whether a submission's light is one value or one per vertex.**
///
/// Every vertex has carried its own [`DeviceVertex::intensity`] since the
/// record was recovered, and until 2026-09-12 every device took the first
/// vertex's and used it for the whole fan — the software rasteriser by reading
/// `vertices[0]`, the hardware one by declaring the varying `flat`. That was
/// not an omission: the submission stage computes **one** light term per face,
/// from the face's own winding and its centre, because that is what the
/// original's engine does, so the three values were always equal and reading
/// one of them was reading all of them.
///
/// This says which reading a submission wants. It is the **first second mode**
/// in the stage both backends share, and it is deliberate rather than
/// accidental: see ADR 0022, and [`crate::raster::SmoothFace`] for what asks
/// for it and why nothing a mission draws does.
///
/// [`Self::Flat`] is the default and is what every pass but one issues, so a
/// device that ignored this field entirely would draw every mission exactly as
/// it drew it before the field existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VertexShading {
    /// One light for the fan, read off its first vertex. Every mission pass.
    #[default]
    Flat,
    /// A light per vertex, interpolated across the fan. The shell's authored
    /// Mech bay, and nothing else.
    Gouraud,
}

/// One submission: a convex fan of vertices in one mode.
#[derive(Debug, Clone, Copy)]
pub struct Submission<'a> {
    pub mode: Mode,
    /// The image sampled by a textured mode; `None` for an untextured one.
    pub texture: Option<TextureHandle>,
    pub depth: DepthPolicy,
    /// Whether the fan's light is one value or one per vertex. See
    /// [`VertexShading`]. [`VertexShading::Flat`] is what every mission pass
    /// issues, and it is written out at each site rather than defaulted so
    /// that a new pass has to say which it wants.
    pub shading: VertexShading,
    /// Fewer than three draws nothing and is not an error.
    pub vertices: &'a [DeviceVertex],
}

/// **Quads in one state**, handed over together: what
/// [`Device::submit_quads`] takes. Each quad is a fan of its four corners,
/// and the run is the submissions of those fans in order, all in this
/// mode, image, depth policy and shading.
#[derive(Debug, Clone, Copy)]
pub struct QuadRun<'a> {
    pub mode: Mode,
    pub texture: Option<TextureHandle>,
    pub depth: DepthPolicy,
    pub shading: VertexShading,
    pub quads: &'a [[DeviceVertex; 4]],
}

/// Where a pass draws: a rectangle of the frame, the depth range its
/// depths are mapped into, and whether its depth starts cleared.
///
/// A viewport is what the original's state id 15 changes "at each camera
/// or viewport change": the radar's plan and the pane views are viewports
/// into the frame, not surfaces of their own. The depth range is this
/// project's: the cockpit is drawn into a sliver at the near end so that it
/// sorts among itself and in front of the world, where the original's
/// devices order by a reciprocal W that does not move when a pass changes
/// its near distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub rect: Rect,
    /// `(min, max)`, each `0..=1`; a vertex depth `d` lands at
    /// `min + d × (max − min)`.
    pub depth_range: (f32, f32),
    /// Clear the depth under the rectangle first, as a pane's own buffer
    /// started cleared.
    pub clear_depth: bool,
    /// A hint the software device honours and a hardware device ignores:
    /// fill each `step × step` block from one fragment. The large radar's
    /// step, a fill choice of a rasteriser that pays per fragment.
    pub coarse_step: u32,
}

impl Viewport {
    /// The whole of a frame, the full depth range, nothing cleared.
    #[must_use]
    pub fn frame(width: u32, height: u32) -> Self {
        Self {
            rect: Rect::new(0, 0, width as i32, height as i32),
            depth_range: (0.0, 1.0),
            clear_depth: false,
            coarse_step: 1,
        }
    }

    /// The viewport's size in pixels, at least one each way.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (
            self.rect.width.max(1) as u32,
            self.rect.height.max(1) as u32,
        )
    }
}

/// A renderer: what receives submissions. The software rasteriser in
/// [`crate::software`] is one; the `wgpu` device in `mercs-client` is the
/// other.
/// The fog's depth law for a pass, as a device evaluates it per fragment.
///
/// See [`Device::set_fog_depth`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogDepth {
    /// The view depth at which the fog is complete. Zero or infinite leaves
    /// the depth term at one, as the byte's own law does.
    pub distance: f32,
    /// The altitude scale on the visibility byte, `0..=1`.
    pub scale: f32,
    /// The ramp to `distance` (N11): the original's line unless Enhanced
    /// chose another; see [`crate::raster::FogCurve`].
    pub curve: crate::raster::FogCurve,
}

impl FogDepth {
    /// The share of the fog colour at a view depth: `1 - t x scale`, which is
    /// what `255 - byte` gives once the byte is unclamped.
    #[must_use]
    pub fn fraction(self, depth: f32) -> f32 {
        let t = if self.distance > 0.0 && self.distance.is_finite() {
            self.curve
                .visibility((1.0 - (depth / self.distance).min(1.0)).clamp(0.0, 1.0))
        } else {
            1.0
        };
        (1.0 - t * self.scale).clamp(0.0, 1.0)
    }
}

/// **One frame's terms for models a device holds** (ADR 0043's remade
/// Mechs): the camera, the mission's light and fog, and its sky's drift.
///
/// **The camera sits at the origin.** `view_projection` is the projection
/// times the view's rotation alone, and every placement a
/// [`ResidentDraw`] carries is already relative to `eye`. A mission's
/// coordinates reach 164,677, where an `f32` is a fiftieth of a unit apart;
/// this path is the first to hand world geometry to a shader, and working
/// about the eye is what keeps those magnitudes out of it.
#[derive(Debug, Clone, Copy)]
pub struct ResidentFrame<'a> {
    pub view_projection: crate::math::Mat4,
    pub eye: Vec3,
    /// The mission's light, as [`crate::submit::Stage::faces`] takes it; its
    /// point lights stand in world axes.
    pub lighting: crate::raster::Lighting<'a>,
    pub fog: Option<crate::raster::Fog>,
    /// The sky channel's scroll and the camera's heading, which a reflection
    /// of the cloud sheet drifts and turns by.
    pub sky: crate::texture::SkyAnimation,
}

/// **One frame's terms for the mission world a device holds** (stream F's
/// resident renderer, `docs/PLAN_ENHANCED_WORLD_AND_VR.md`, F1): what
/// [`crate::submit::Stage::faces`] takes for a pass, put the way a device
/// that holds the geometry needs it.
///
/// **The camera sits at the origin**, as in [`ResidentFrame`]:
/// `view_projection` is the projection times the view's rotation alone, and
/// every [`ResidentWorldDraw`] is already placed about `eye`. The world runs
/// to ±640,000 units, so no world coordinate is handed to a shader.
#[derive(Debug, Clone, Copy)]
pub struct ResidentWorldFrame<'a> {
    pub view_projection: crate::math::Mat4,
    pub eye: Vec3,
    /// The pass's light, as the stage takes it: the direction, ambient and
    /// directional terms, the frame's point lights in world axes, and the
    /// map's damage appearance.
    pub lighting: crate::raster::Lighting<'a>,
    /// The pass's fog, as its [`crate::raster::Reach`] carries it.
    pub fog: Option<crate::raster::Fog>,
    /// The pass's far distance: a face with every corner beyond it is not
    /// drawn. Infinite for a pass with none.
    pub far: f32,
    /// Whether the back-face test runs: the reach's `eye` is `Some`.
    pub backface: bool,
    /// The pass's sky animation, as the stage takes it: the scroll and turn
    /// a face on the animated sky channel takes, and whether such a face
    /// keys. Stream F, F2.
    pub sky: crate::texture::SkyAnimation,
    /// The floor's four texel pairs this frame, in its corners' order, for
    /// a draw of the floor the device holds: the floor is re-centred on the
    /// camera and its image anchored to the world, so its texels change
    /// every frame while its corners about the eye do not. `None` in a call
    /// that draws no floor. Stream F, F2.
    pub floor_texels: Option<[[f32; 2]; 4]>,
}

/// **One run of the world's faces a device holds, drawn once**: the faces,
/// by their index in the world's face list (they must lie in one of the
/// chunks the device was given), and where the chunk is placed about the
/// eye, as the top three rows `[linear | translation]` of a rigid transform
/// taking the chunk's own coordinates to the eye's.
///
/// The face list a device holds runs on past the world's own faces: the
/// backdrop's faces follow them, and the floor's one face follows those
/// (stream F, F2); a caller names them by the same running index.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidentWorldDraw {
    /// Zero for an ordinary draw; 1 + transition fraction for an endpoint
    /// sheet geomorph. Recorded once before stereo views adjust the rows.
    pub morph: f32,
    pub faces: std::ops::Range<u32>,
    pub rows: [[f32; 4]; 3],
}

/// **The vertices along one side of a terrain tile a device draws** (stream
/// F, F6): the ground relief's tile, `mercs_sim::relief::TILE_VERTICES`,
/// whatever its level (a test in the client holds the two equal).
pub const TERRAIN_SIDE: usize = 17;

/// **One tile of a resident terrain, drawn once** (stream F, F6): a square
/// of [`TERRAIN_SIDE`]² heights, a vertex every `spacing` units along `x`
/// and `z`, each cell two triangles split along the diagonal from its `+x`
/// corner to its `+z` corner (the split the simulation's relief tiles use,
/// ADR 0048).
///
/// **Placed from an anchor near the eye** ([`TerrainFrame::eye`]): a point
/// at integer world coordinates, so that `origin`, vertex `(0, 0)` less the
/// anchor, is a whole number of units, and so is every vertex's place
/// `origin + (i, 0, j) × spacing`; in `f32` they are exact out to 167 km
/// from it. Two tiles' shared vertex is then the same point to the bit,
/// and the eye is taken off every vertex alike, so no world coordinate
/// reaches a shader and no seam opens between tiles.
#[derive(Debug, Clone, Copy)]
pub struct TerrainTile<'a> {
    /// **Names the heights.** A device holding a tile under this key draws
    /// what it holds and does not read `heights`; two tiles whose heights
    /// differ must not share a key.
    pub key: u64,
    /// [`TERRAIN_SIDE`]² heights in world units, row by row along `z`, each
    /// row along `x`: vertex `(i, j)` at `origin + (i × spacing, h, j ×
    /// spacing)`.
    pub heights: &'a [f32],
    /// The distance between neighbouring vertices, in world units.
    pub spacing: f32,
    pub origin: [f32; 3],
    /// **How many levels coarser the tile across each edge is**, along `−x`,
    /// `+x`, `−z` and `+z`: along an edge `d` levels coarser only every
    /// `2^d`th vertex is the neighbour's, and the vertices between are drawn
    /// at the nearest of them, so the two tiles meet with no crack.
    pub edges: [u8; 4],
    /// The colour of a cell with a corner off zero.
    pub raised: [u8; 3],
    /// The colour of a cell whose four corners are all exactly zero, or
    /// `None` to leave such a cell out (the simulation's rule: there the
    /// ground is the original's own).
    pub flat: Option<[u8; 3]>,
    /// **The ground's slope at each vertex** (stream G, G4), `[dh/dx,
    /// dh/dz]` in the order of `heights`, from the relief's own function
    /// across the vertex's neighbours (the tile's edge vertices included,
    /// so two tiles agree where they meet): what a [`TerrainGround`] blends
    /// its steep material by and lights a material with; and after it the
    /// slope of the cliffs' share of the height alone (R9, recipe 6's
    /// cliffs; zero elsewhere), `[dc/dx, dc/dz]`, which a cliff's material is
    /// chosen by, as two half floats in one word's bits (the client's
    /// `terrain_tiles::pack_halves`); and the riverbed's share of the ground
    /// at the vertex (item 11, recipe 7; zero elsewhere), which the bed's
    /// material is blended by. Empty for none, which reads as level ground.
    pub slopes: &'a [[f32; 4]],
}

/// **The ground's look over a resident terrain** (stream G, G4): the floor
/// quad's own image, texel scale and light carried over the relief, so a
/// cell the relief leaves flat draws as the floor did, and a raised one is
/// lit by its own triangle's plane as the stage lights a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainGround {
    /// The floor's image, by the handle the device holds it under, or
    /// `None` for `albedo`, flat, as the floor draws an image that did not
    /// bind.
    pub image: Option<u32>,
    pub albedo: [u8; 3],
    /// **The texels at the anchor** ([`TerrainFrame::eye`]): the anchor's
    /// world `x` and `z` over the floor's repeat span, less their whole
    /// parts, taken in `f64`. A point `d` units from the anchor takes
    /// `texel_origin + d / span`, as the floor's corner at world `x` takes
    /// `x / span`.
    pub texel_origin: [f32; 2],
    /// One repeat of the image along `x` and `z`, in world units.
    pub span: f32,
    /// **The floor quad's own light this frame**, per channel, `0..=1`, as
    /// the stage lights it (`crate::submit::face_light`): what a flat cell
    /// is drawn in.
    pub floor_light: [f32; 3],
    /// The point lights' share of it, which a raised cell adds to the flat
    /// term of its own plane.
    pub dynamic: [f32; 3],
    /// **The floor's square**: its centre less the view's eye along `x` and
    /// `z`, and half its side. Nothing is drawn outside it, as nothing of
    /// the floor was.
    pub centre: [f32; 2],
    pub half_extent: f32,
    /// **A steep slope's material** (the map's rock), by the image whose
    /// material it is, and the slopes it fades in over, as `1 − n_y` of
    /// the ground's normal: none at the first, whole at the second. Read
    /// only where the device draws images' materials; `None` blends
    /// nothing.
    pub steep: Option<u32>,
    pub steep_slopes: [f32; 2],
}

/// **One frame's terms for a resident terrain** (stream F, F6): the camera,
/// light and fog of `frame`, the eye's place from the anchor the tiles are
/// placed from ([`TerrainTile`]), and the depth offset every tile is drawn
/// with, in the device's steps (the floor's, one, keeps a road in its plane
/// in front of it).
#[derive(Debug, Clone, Copy)]
pub struct TerrainFrame<'a> {
    pub frame: ResidentWorldFrame<'a>,
    /// The eye less the anchor, the difference taken in `f64`.
    pub eye: [f32; 3],
    pub depth_offset_steps: f32,
    /// **A line every `contour` units of height** across a raised cell, to
    /// read its slope by (the relief's debug view draws one a metre); zero
    /// draws none.
    pub contour: f32,
    /// **The ground's look** (G4), in place of the tiles' plain colours;
    /// `None` draws them (the relief's debug view).
    pub ground: Option<TerrainGround>,
    /// **The craters pressed into the drawn ground** (ADR 0125, Enhanced
    /// only), read by the ground's look alone; `None` for none.
    pub craters: Option<TerrainCraters<'a>>,
}

/// **The craters a ground draw shows** (ADR 0125): each in world
/// coordinates, and the anchor its tiles are placed from
/// ([`TerrainTile::origin`]), in `f64`, so the device places them about
/// the anchor as it places the tiles.
#[derive(Debug, Clone, Copy)]
pub struct TerrainCraters<'a> {
    pub anchor: [f64; 3],
    pub list: &'a [TerrainCrater],
}

/// **One crater in the drawn ground** (ADR 0125): visual only, a shallow
/// bowl with a raised rim and a scorch about it, which the simulation's
/// ground never has. Its centre's world `x` and `z`, its radius and its
/// depth at the centre (world units), a seed for its scorch's rays, how
/// dark the scorch is at its darkest (0 to 1), how much harder than its
/// slope the bowl bends the light (1 as it is), and how much its cavity
/// darkens at the centre (0 to 1). And the height of the ground it was
/// pressed into (world `y`), which the world's faces (a terrain sheet, a
/// road) read so a roof over it is left alone. And the share of churned
/// dirt drawn in its bowl over the struck ground's own colour (0 to 1; 0
/// the struck ground pressed in, as before 2026-11-04).
///
/// **A footprint** (ADR 0200, Enhanced only) where [`Self::print`] is
/// `Some`: a Mech's sole pressed in where its drawn foot planted, its
/// shape the sole's mask ([`SoleMask`]); `at` is the mask's middle,
/// `radius` reaches its corners, `depth` is the sole's depth where the
/// mask is whole, `cavity` how much it darkens there and `bend` its
/// light's bend, as a crater's. No bowl, rim, scorch or dirt is drawn
/// for it; `scorch` and `dirt` are unread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainCrater {
    pub at: [f64; 2],
    pub height: f32,
    pub radius: f32,
    pub depth: f32,
    pub seed: u32,
    pub scorch: f32,
    pub bend: f32,
    pub cavity: f32,
    pub dirt: f32,
    pub print: Option<SolePrint>,
}

/// **A footprint's sole** (ADR 0200): which of the masks handed by
/// [`Device::set_sole_masks`] it takes, and the way the sole's length
/// points along the ground, world `[x, z]`, unit length (from its heel
/// to its toe). **A scrape** (ADR 0200's *Scrapes*) where `drag` is not
/// zero: the sole dragged along the ground, `drag` half the way it went
/// from the print's middle each side, in the sole's own axes `[across,
/// along]` (across is `[along.z, -along.x]`), world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolePrint {
    pub mask: u16,
    pub along: [f32; 2],
    pub drag: [f32; 2],
}

/// The texels along each side of a [`SoleMask`].
pub const SOLE_MASK_SIDE: usize = 64;

/// **A Mech's sole as seen from below** (ADR 0200), made once per chassis
/// and leg from its foot's geometry: [`SOLE_MASK_SIDE`]² coverage bytes,
/// row-major, the rows from the heel to the toe (along [`SolePrint::along`]),
/// the columns along `[along.z, -along.x]` from its negative side, 255
/// whole; and the half length and half width they span, world units.
#[derive(Debug, Clone, PartialEq)]
pub struct SoleMask {
    pub half: [f32; 2],
    pub texels: Vec<u8>,
}

/// **The foliage's window on the ground** (ADR 0209 sections 1 and 10): a
/// window about the eye held as a torus, a place's texel at the place
/// modulo the window, four bytes a texel with its levels: the cover field
/// (red), how bare and how charred the cover's wear has left the ground
/// (green, blue), and a spare. `blocks` are the blocks to write since the
/// last hand-over, each its first texel's column and row in the window and
/// its texels with their levels, row-major: the field's table once, then
/// what an event or the eye's walk changed.
///
/// The window was the carpet's baked shadows' (ADR 0206 section 7, removed
/// with the carpet on 2026-11-16); it keeps their names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlantShade {
    pub blocks: Vec<([u32; 2], Vec<u8>)>,
    /// **The foliage's ground layer** (ADR 0209 section 1): whether the
    /// ground of the frames that follow draws bare earth and cover by the
    /// foliage's field. Off draws the ground as it was.
    pub foliage_ground: bool,
}

/// The plants' bake's window, texels a side ([`PlantShade`]): forty blocks.
pub const PLANT_SHADE_SIDE: u32 = 40 * PLANT_SHADE_BLOCK;
/// A block's texels a side (one carpet cell's, 50 cm each).
pub const PLANT_SHADE_BLOCK: u32 = 32;
/// The bake's mip levels: a block's down to one texel.
pub const PLANT_SHADE_LEVELS: u32 = PLANT_SHADE_BLOCK.trailing_zeros() + 1;
/// The window's side, world units (640 m: forty carpet cells of 16 m).
pub const PLANT_SHADE_WINDOW: f64 = 64_000.0;
/// The byte offset of a block's level `l` in its levels laid end to end.
#[must_use]
pub fn plant_shade_level_offset(l: u32) -> usize {
    (0..l)
        .map(|k| 4 * ((PLANT_SHADE_BLOCK >> k) as usize).pow(2))
        .sum()
}

/// **One hole blown in a building's drawn face** (ADR 0125's building
/// holes, Enhanced only): visual only, a ragged cavity with a broken rim
/// and a scorch about it, which the scenery's geometry, its collision and
/// the simulation never have. Where on the drawn face it was blown (world
/// coordinates), the face's unit normal towards the shooter, its radius
/// and its depth into the face (world units), a seed for its outline, rim
/// and scorch, and how dark the scorch is at its darkest (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHole {
    pub at: [f64; 3],
    pub normal: [f32; 3],
    pub radius: f32,
    pub depth: f32,
    pub seed: u32,
    pub scorch: f32,
}

/// **An image of the remade sky** (stream T, T5): straight RGBA, row-major
/// from the top, sRGB.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkyImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// **The remade sky's images, held by the device** (stream T, T5): the
/// panorama ring unrolled (column 0 at azimuth 0, `atan2(x, z)`, row 0 at
/// the ring's top), one repeat of the cloud sheet, and the panels' images,
/// all one size. `revision` names them: a device takes them up when it
/// holds another number, as [`Device::screen`] does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkyAssets {
    pub revision: u64,
    pub ring: Option<SkyImage>,
    pub clouds: Option<SkyImage>,
    pub panels: Vec<SkyImage>,
    /// **The modern sky's distant range** (N13, `MERCS_SKY=modern`): the
    /// ring's skyline, one texel a column round (column 0 at azimuth 0, as
    /// [`SkyAssets::ring`]), red its height as a share of the ring's, green,
    /// blue and alpha the mountains' mean colour there (sRGB). `None` when
    /// the mission's dome binds no ring, or the sky is not the modern one.
    pub distant: Option<SkyImage>,
    /// **The distant spires' mesh** (N17), drawn by the modern sky after
    /// its own pass, in place of its painted range.
    pub spires: Option<SpireMesh>,
}

/// **The distant spires as geometry** (N17, `MERCS_SKY=modern`,
/// `MERCS_SKY_SPIRES`): a ring of mountains built from the dome's painted
/// skyline (`mercs_texgen::spires`), standing in the world about the ring's
/// centre. Positions are about that centre in world units; the triangles are
/// ordered outermost ring first, so drawn in that order with their backs
/// culled they need no depth of their own while the eye stays inside the
/// innermost ring.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpireMesh {
    /// x, y, z about the centre; then the normal's x, y, z.
    pub vertices: Vec<[f32; 6]>,
    /// Each corner's place in the ring's painted strip (`u` round from
    /// azimuth 0, `v` from the strip's top), for its rock's colour.
    pub texels: Vec<[f32; 2]>,
    /// Each corner's column's mean rock, sRGB.
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    /// The innermost and outermost radius, and the tallest top.
    pub inner: f32,
    pub outer: f32,
    pub top: f32,
}

/// **One view's distant spires** (N17): the centre less the eye (`f64`
/// subtracted by the caller), the key light, the ambient and the fog, as the
/// modern sky takes them (linear light).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpireFrame {
    pub offset: [f32; 3],
    /// Towards the key light, and its colour (linear).
    pub light: Option<(Vec3, [f32; 3])>,
    pub ambient: [f32; 3],
    /// The fog colour (linear), the world's fog distance, and the layer's
    /// share of it; `None` where the world is clear.
    pub fog: Option<([f32; 3], f32, f32)>,
    pub curve: crate::raster::FogCurve,
    /// `true`: fogged through the layer as the sky is (the default);
    /// `false`: by distance alone, as the world fogs.
    pub layer: bool,
    /// The deck's darkening, `0..=1`, as the sky's storm term.
    pub storm: f32,
    /// The air: the sky's horizon colour (linear), and the distance over
    /// which the range halves toward it, world units; zero draws none.
    pub air: ([f32; 3], f32),
    /// **The share of the paling the spires are spared**, `0..=1` (wave 5,
    /// S9: the map's row of the spire haze table): the air's and the fog's
    /// shares are each multiplied by `1 - clearing`; 0 draws them as N17 did.
    pub clearing: f32,
}

/// **The modern sky's cloud technique** (N13): both are drawn in the one
/// pass over the sky the world left clear, and both draw the two upper
/// layers as sheets; they differ in the low layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloudTechnique {
    /// Every layer a sheet at its height, its cover read from a tiled
    /// noise image: a fixed handful of samples a pixel.
    #[default]
    Layers,
    /// The low layer marched as a slab through a tiled volume of noise, a
    /// fixed number of steps a pixel and a few more towards the sun where
    /// the cloud is thick.
    March,
    /// **The low layer marched as a volume** (ADR 0263, an evaluation;
    /// `MERCS_SKY_CLOUDS=volume`): at a quarter of the view's resolution,
    /// last frame's result reprojected, in a compute pass of its own, laid
    /// over the sky by a pipeline of its own. A device without it draws
    /// the march.
    Volume,
}

/// **One layer of the modern sky's clouds** (N13): its height over the eye
/// and its thickness (the march's slab), in world units; how much of the
/// sky it covers and how opaque it is where it does, `0..=1`; the span of
/// one repeat of its pattern, world units; where that pattern stands under
/// the eye this frame, in repeats (its drift and the eye's place already
/// added, wrapped); and its kind, 0 a heaped low layer, 1 a broken middle
/// one, 2 a streaked high one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CloudLayer {
    pub height: f32,
    pub thickness: f32,
    pub cover: f32,
    pub opacity: f32,
    pub span: f32,
    pub offset: [f32; 2],
    pub kind: u32,
}

/// **The modern sky's terms** (N13, `MERCS_SKY=modern`, an Enhanced
/// prototype): a sky read from the mission's own light and fog rather than
/// drawn from its dome. Colours are linear light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernSky {
    /// The sky straight up, and at the horizon.
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    /// How quickly the horizon gives way to the zenith: the sine of the
    /// height over which the horizon's colour falls off.
    pub horizon_sine: f32,
    /// Towards the sun or the moon, its light's colour (linear), and the
    /// disc's radius in degrees.
    pub sun: Option<(Vec3, [f32; 3], f32)>,
    /// The disc is a moon: lit flat, no aureole.
    pub moon: bool,
    /// The light the clouds take where the sun does not reach.
    pub ambient: [f32; 3],
    /// The world's fog colour, and the fog layer's height as a share of the
    /// world's fog distance: a ray at elevation `e` crosses the layer for
    /// `share / sin e` of that distance. `None` where the world is clear.
    pub fog: Option<([f32; 3], f32)>,
    /// The world's fog ramp (N11), taken through the layer the same way the
    /// world takes it with depth, so the horizon does not part at the seam.
    pub fog_curve: crate::raster::FogCurve,
    /// **The mist's layer of fog** (ADR 0207) the world's fog carries for
    /// this view: the sky's rays and the spires take their share of it.
    pub fog_layer: Option<crate::raster::FogLayer>,
    pub layers: [CloudLayer; 3],
    pub technique: CloudTechnique,
    /// Stars, `0..=1`, drawn where the sky is dark.
    pub stars: f32,
    /// A storm's darkening of the clouds, `0..=1`, and the lightning's flash
    /// this frame, `0..=1`. Visual only.
    pub storm: f32,
    pub flash: f32,
    /// The distant range: the ring's radius and top, and the eye's height
    /// over its base, world units; drawn when [`SkyAssets::distant`] holds
    /// its skyline.
    pub distant: Option<[f32; 3]>,
    /// The simulated seconds, which turn the march's volume.
    pub seconds: f32,
    /// A diagnostic: 1 draws each pixel's count of texture samples instead
    /// of the sky, one sample a level of grey.
    pub debug: u32,
    /// **The weather's haze** (N17, from the mission's fog): `0..=1`, how
    /// far the sky's colours are drawn toward the horizon's.
    pub haze: f32,
    /// **What falls** (N17, from the mission's `WTHR` record): 0 nothing,
    /// 1 rain, 2 snow, 3 ash; and how thick it falls, `0..=1`. Drawn as veils in
    /// the sky the world left clear.
    pub fall: (u32, f32),
    /// **The distant spires as geometry** (N17), drawn after the sky where
    /// the frame is still clear; the painted range is then not drawn.
    pub spires: Option<SpireFrame>,
    /// **The twilight state** (ADR 0307), where the mission's record asks
    /// for it: drawn by a shader of its own, so `None` draws the day's or
    /// the night's sky with the shader it always had.
    pub twilight: Option<TwilightTerms>,
}

/// **The twilight state's terms** (ADR 0307): the horizon's glow on the
/// sun's side, in multiples of the sun's colour, and how high it reaches,
/// the sine of the height at which it falls to `1/e`. The stars are
/// [`ModernSky::stars`], the zenith [`ModernSky::zenith`], both already
/// taken by the sun's depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwilightTerms {
    pub glow: f32,
    pub reach: f32,
}

/// One panel of the sky (a sun, a moon, a planet): its four corners about
/// the eye, in the world's axes, as the original's face holds them; each
/// corner's place in its image, in image repeats; which of
/// [`SkyAssets::panels`] it shows; and its light, in multiples of its
/// image's colour, with `core` added where the image is brightest (the sun's
/// HDR core).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyPanel {
    pub corners: [Vec3; 4],
    pub texels: [[f32; 2]; 4],
    pub image: u32,
    pub gain: f32,
    pub core: f32,
}

/// **One view's remade sky** (stream T, T5): every term the device draws it
/// with. Everything is a direction from the eye, so two eyes a few
/// centimetres apart see the same sky to the pixel (no parallax).
#[derive(Debug, Clone, Copy)]
pub struct SkyFrame<'a> {
    pub assets: &'a SkyAssets,
    /// The projection times the view's rotation, as the device draws what
    /// it holds about the eye.
    pub view_projection: crate::math::Mat4,
    /// The mission's sky fill, sRGB `0..1`: the sky above the ring.
    pub fill: [f32; 3],
    /// The zenith's brightness against the fill.
    pub zenith: f32,
    /// The ring: its radius and top in world units, and the eye's height
    /// over its base. `None` draws none.
    pub ring: Option<[f32; 3]>,
    /// The cloud sheet: its height over the eye, the distance along a ray
    /// at which it starts and ends fading, and its texture coordinates from
    /// a point about the eye, `u = a x + b z + c` and `v` likewise, the
    /// scroll already added. `None` draws none.
    pub clouds: Option<SkyClouds>,
    pub panels: &'a [SkyPanel],
    /// The sun's direction and colour (sRGB `0..1`), its glow's strength
    /// and width in degrees, and the dusk glow along the horizon under it.
    pub sun: Option<SkySun>,
    /// The fog the world draws in (sRGB `0..1`), which the sky meets at the
    /// horizon, and how high its band reaches in degrees.
    pub fog: Option<([f32; 3], f32)>,
    /// Stars, 0 to 1.
    pub stars: f32,
    /// **The modern sky instead** (N13): when set, the device draws this
    /// and nothing of the dome; every term above but the projection is
    /// unread.
    pub modern: Option<ModernSky>,
    /// **The horizon's fog band instead** (N17, `MERCS_HORIZON_FOG`): when
    /// set, the device draws only this band, over what the frame holds at
    /// or beyond the world's fog distance; every term above but the
    /// projection is unread.
    pub band: Option<HorizonBand>,
    /// **The space missions' starfield instead** (wave 5, S10): when set,
    /// the device draws only these stars, at infinity over what the frame
    /// left clear, under either preset; every term above but the projection
    /// is unread.
    pub space: Option<SpaceStars>,
    /// **The space missions' remade bodies instead** (wave 5, S11): when
    /// set, the device draws only `panels` (each from its layer of
    /// [`SkyAssets::panels`], the image laid over the face's own square)
    /// and the sun's glow (`sun`), blended over what the frame left clear,
    /// after the stars and in place of the original's dome faces. Every
    /// other term but the projection is unread. Under Enhanced only: the
    /// device declines it under Classic's look and the nearest fetch.
    pub bodies: Option<SpaceBodies>,
}

/// **The space missions' remade planets, nebulae and sun** (wave 5, S11;
/// the owner's Q17 of stage 7: "redo the various other celestial textures
/// that are present for those missions ... Keep them for classic, replace
/// them for enhanced"). Each panel's image is made over the face's own
/// square (`s` along its first edge, `t` along its last), so the device
/// samples it at `(s, t)` with its reduced levels, clamped at its edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceBodies {
    /// The bodies' light against the made images (1).
    pub light: f32,
}

/// **The space missions' starfield** (wave 5, S10; the owner's "the rest of
/// the sky should be full of stars, with it being the void of space"): stars
/// at infinity over the whole sphere, below the horizon as above it, drawn
/// where the frame is clear before the original's dome panels are laid over
/// them. Each star's place, brightness and colour come from an integer hash
/// of its cell, so every frame and both eyes see the same sky, and each is
/// spread over at least a pixel's footprint with its light kept whole, so it
/// does not shimmer as the view turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceStars {
    /// How many stars against the recommendation (1); 0 draws none.
    pub density: f32,
    /// How bright against the recommendation (1).
    pub brightness: f32,
    /// How far a star's colour may leave white, 0 (all white) to 1.
    pub colour: f32,
}

/// **The fog band at the horizon** (N17, Enhanced, `MERCS_HORIZON_FOG`, on
/// by default): over the original's dome and the remade sky, the world's fog
/// colour seen through the layer the modern sky draws it through,
/// `share(e) = F(min(k / sin e, 1))` with `F` the world's ramp, blended over
/// what the frame holds beyond the world's fog distance. A world face that
/// far is the fog's colour already, so only the sky changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizonBand {
    /// The fog colour, sRGB `0..1`, as the world blends it.
    pub colour: [f32; 3],
    /// The fog layer's height as a share of the fog distance (`k`).
    pub share: f32,
    /// The world's fog ramp (N11).
    pub curve: crate::raster::FogCurve,
    /// Where the band begins in depth: the stage's depth (`0..1`, before the
    /// viewport's range) of a point at the world's fog distance straight
    /// ahead; the band draws where the frame's depth is at or beyond it.
    pub depth: f32,
}

/// The cloud sheet's place: see [`SkyFrame::clouds`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyClouds {
    pub height: f32,
    pub fade: [f32; 2],
    pub u: [f32; 3],
    pub v: [f32; 3],
    pub light: f32,
}

/// The sun: see [`SkyFrame::sun`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkySun {
    pub direction: Vec3,
    pub colour: [f32; 3],
    pub glow: f32,
    pub glow_degrees: f32,
    pub horizon_glow: f32,
}

/// **One copy of a mesh a device holds, drawn instanced** (stream F, F6,
/// for the world's dressing): where it stands about the eye as the top
/// three rows `[linear | translation]` of its transform (the translation
/// taken off the eye in `f64` by the caller), its colour, and its sway.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResidentInstance {
    pub rows: [[f32; 4]; 3],
    /// Multiplies the lit colour: the copy's variant, as its caller picks
    /// it.
    pub colour: [f32; 4],
    /// **Its sway**: the most a vertex of sway weight one moves with the
    /// wind, in world units, and the copy's phase, in radians.
    pub sway: [f32; 2],
    /// Horizontal right vector from the shared centre eye. Billboard facing
    /// and transition coverage use the same projection in both stereo eyes.
    pub lod_right: [f32; 2],
    /// **How far the copy's level is morphed onto the next coarser one**
    /// (N10), `0` to `1`: each vertex that far along to its morph target.
    /// `0` draws the mesh as it is, and a mesh with no targets ignores it.
    pub morph: f32,
    /// **The band of the mesh's own heights drawn**, lowest and highest, in
    /// its coordinates before the rows: [`KEEP_ALL`] draws it whole. A
    /// splintered tree (item 10) is drawn twice from one mesh, its stump
    /// below the cut and its top above it.
    pub keep: [f32; 2],
    /// **How hot it glows**, added over its lit colour in a hot rock's
    /// orange: `0` for none (item 10: a laser's rock chunks, a machine
    /// gun's sparks).
    pub glow: f32,
}

/// [`ResidentInstance::keep`] for a copy drawn whole.
pub const KEEP_ALL: [f32; 2] = [-3.0e38, 3.0e38];

/// **The wind the instanced copies sway in** (stream F, F6): its direction
/// along the ground (`x`, `z`; a unit vector, or zero for none), the
/// seconds it has blown, and its cycles a second. A vertex moves along the
/// direction by its weight times its copy's sway times
/// `sin(2π × frequency × seconds + phase)`.
///
/// **And the blasts it carries**: the explosions whose fronts are passing
/// through the copies this frame ([`WindBlast`]), first, the rest zero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wind {
    pub direction: [f32; 2],
    pub seconds: f32,
    pub frequency: f32,
    pub blasts: [WindBlast; MAX_WIND_BLASTS],
}

/// The most blasts one draw of copies takes.
pub const MAX_WIND_BLASTS: usize = 8;

/// **An explosion pushing the copies** (the owner, 2026-11-01): where it
/// went off, about the eye; the seconds since; its front's speed (units a
/// second) and its reach; and its push, in multiples of a copy's sway, at
/// its middle. Its front passes a copy `distance / speed` seconds after
/// it went off and shoves it straight away from it, by the vertex's weight
/// times the copy's sway times the push, falling off as the square of
/// `1 - distance / reach`; the copy springs back and settles
/// (`instanced.wgsl`'s `blast_push`). A push of zero is no blast.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WindBlast {
    pub at: [f32; 3],
    pub seconds: f32,
    pub speed: f32,
    pub reach: f32,
    pub push: f32,
}

/// **A street lamp lighting what stands under it** (the city uplift, stage
/// 4, Enhanced): its lens in world units, its colour, how far its light
/// reaches, and how much of it is given (0 to 1, faded at the edge of the
/// handful the client chooses). It shines down from the lens and falls off
/// to nothing at its reach. Apart from the frame's point lights.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LampLight {
    pub lens: [f64; 3],
    pub colour: [f32; 3],
    pub reach: f32,
    pub fade: f32,
}

/// **What a plume gives off** (item 9): a column of smoke, or fire with its
/// own smoke rising off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlumeKind {
    Smoke,
    Fire,
    /// **A Mech wading** (item 11): droplets thrown up round its feet in
    /// short arcs that fall back; `height` how high they are thrown.
    Spray,
    /// **A splash thrown once** (item 11): a shot, a jump's landing or a
    /// fall into the water, a column of white water `height` high and a
    /// ring of froth `width` across at its foot, played from the tick in
    /// `seed`.
    Splash,
    /// **Part of a heavy body's entry into the water** (ADR 0218; a Mech's
    /// landing or fall), from the tick in `seed`: part 0 its crown, white
    /// water thrown out and up to `height` and falling back `width` across;
    /// part 1 the column that rebounds where it went in; part 2 the mist
    /// that hangs over it after; part 3 the surge of mist that rolls out
    /// along the water. The part is the low two bits; the two over them a
    /// copy, each copy its own set of drops.
    Plunge(u8),
    /// **Soil and dust thrown up once** (item 13): where a burst struck the
    /// ground, in the ground's own colour (sRGB), a column `height` high and
    /// a skirt `width` across settling round it, played from the tick in
    /// `seed`. The second field is the dust's `again` (see
    /// [`PlumeKind::Explosion`]).
    Dust([u8; 3], u8),
    /// **A blast mark** (item 13): a scorched patch `width` across lying on
    /// the ground at the base, left at the tick in `seed` and fading away
    /// after a while; the ground's rise along `x` and `z` under it, in
    /// thousandths, so it lies on a slope.
    Mark([i16; 2]),
    /// **An explosion** (item 13): a white-hot flash, a fireball `width`
    /// across cooling from white to deep red, and its smoke rising `height`,
    /// thrown once from the tick in `seed`; `electric` a PPC's, a nearly
    /// white flash and white sparks, no smoke; `sparks_only` a PPC's
    /// further sparks alone. `again` (here, on a Gauss strike and on a dust)
    /// numbers a further plume of one effect from the same tick, 0 the
    /// first: each its own puffs, drawn from its tick (ADR 0239's second
    /// part, `MERCS_IMPACT_SPARKS`; 0 always with the lever `off`).
    Explosion {
        electric: bool,
        sparks_only: bool,
        again: u8,
    },
    /// **Part `part` of a nuke** (item 13, the scripted `cNUKE`): a flash,
    /// a fireball `width` across rising into a mushroom cloud whose top
    /// reaches `height`, its stem and the dust surging out along the ground
    /// in the ground's colour (sRGB), from the tick in `seed`; each part
    /// its own share of the puffs (`plumes.wgsl`'s `NUKE_PARTS`).
    Nuke {
        part: u8,
        soil: [u8; 3],
    },
    /// **A Gauss slug's strike** (item 13): no fire; a hard white-blue
    /// flash `width` across and hot sparks and fragments thrown from the
    /// base, in a cone about the way its bearing and climb give (as a
    /// streak's), as wide as `height` (0 a line, 1 all round), from the
    /// tick in `seed`; `again` as an explosion's.
    Gauss {
        bearing: u16,
        climb: i16,
        again: u8,
    },
    /// **A laser's or a machine gun's hit** (item 13), `width` across at
    /// the base, in its colour (sRGB: a beam's, or the ground's for a
    /// round's dust), from the tick in `seed`: a laser's glowing burn,
    /// molten sparks and a wisp of smoke when `height` is above zero, a
    /// round's ticks of sparks and kick of dust when it is zero.
    Hit([u8; 3]),
    /// **A laser's bolt as a beam** (the projectiles' rework): a white-hot
    /// core `height` thick in a halo of its colour (sRGB) and a faint glow
    /// round it, running `width` back from the base along the way the
    /// seed's low 24 bits give (a streak's bearing and climb, 12 bits each),
    /// flickering by its top 8.
    Beam([u8; 3]),
    /// **A PPC's bolt or a Gauss slug** (the projectiles' rework), at the
    /// base, flying the way the seed's low 24 bits give (as a beam's), its
    /// trail `width` long behind it and `height` its core's thickness: a
    /// PPC's thick blue-white beam with jagged arcs round it, or a Gauss
    /// slug's small white-hot head and its streak.
    Bolt {
        ppc: bool,
    },
    /// **A PPC's plasma ball** at the base (the owner: "a light blue
    /// pulsating ball of concentrated energy with small arcing electrical
    /// tendrils similar in appearance to a plasma globe"), `height` its
    /// core's size, flickering by `seed`.
    Globe,
    /// **A bright arc from a PPC's ball** at the base to what it passes,
    /// `width` away the way the seed's low 24 bits give (as a beam's),
    /// `height` thick, struck anew many times a second.
    Arc,
    /// **A flamer's blob of fire** (the projectiles' rework) at the base:
    /// churning flame `width` across, `height` its life's share (0 to 1,
    /// cooling white-yellow to deep red), a little smoke trailing back the
    /// way the seed's low 24 bits give (as a beam's).
    Jet,
    /// **A burning brand's flame** (item 13): soft fire trailing `width`
    /// back from the base along the way its bearing and climb give (the
    /// way it flies, in 4,096ths of a turn and 1,024ths of a quarter
    /// turn), `height` thick at its head, flickering by `seed`.
    Streak {
        bearing: u16,
        climb: i16,
    },
    /// **One ball of smoke** (item 13), `width` across at the base, in its
    /// colour (sRGB), covering `height` thousandths at its thickest: a
    /// trail's puff, the client having placed it.
    Puff([u8; 3]),
    /// **A shockwave** (item 13): a ring of dust thrown out along the
    /// ground from the base, racing to `width` across, in the ground's
    /// colour (sRGB), from the tick in `seed`.
    Shock([u8; 3]),
    /// **A PPC's sear** (item 13): a faint blue-white edge round its
    /// scorch, `width` across, lying flat at the base, fading from the
    /// tick in `seed`.
    Sear,
    /// **A fire going out** at the tick it holds (ADR 0118, the owner:
    /// "Debris flames shouldn't shrink away"): a [`PlumeKind::Fire`] whose
    /// flames stop being born at that tick, thinning over the second before
    /// it, while its smoke is born on for a few seconds after; every puff
    /// already born lives out its own life, so the fire goes out at full
    /// size and its last smoke rises off and thins away as smoke does. Up to
    /// 24 bits of ticks (25 hours of a mission's clock); 0 is no end.
    FireOut(u32),
}

/// **A Mech's heat haze** (ADR 0233, [`Device::heat_haze`]): the middle of
/// its body about the eye, how far round it the air shimmers, and how
/// strongly, all in the frame's world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Haze {
    pub at: [f32; 3],
    pub reach: f32,
    pub strength: f32,
}

/// **A shockwave's ring** (ADR 0289, [`Device::shockwave`]): the blast's
/// middle about the eye, how far the ring has grown, its band's half width
/// either side of its edge, all in the frame's world units, and how strongly
/// it pushes the scene under the band outwards, as a share of that width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shockwave {
    pub at: [f32; 3],
    pub radius: f32,
    pub width: f32,
    pub strength: f32,
}

/// **What a run of draws gives the bloom's glow** (ADR 0230,
/// [`Device::glow_effects`]): a device that feeds the bloom from the
/// effects draws them again, against the scene's depth, into a target the
/// bloom's bright pass adds to the light it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectGlow {
    /// Drawn into the frame alone (every draw unbracketed).
    #[default]
    Off,
    /// Drawn into the frame, and again into the glow.
    Also,
    /// Drawn into the glow alone: the frame never sees it.
    Only,
}

/// **One plume a device draws** (item 9, [`Device::draw_plumes`]): where it
/// rises from, about the eye, and the size of the card it stands in for,
/// archive units; its puffs are placed by the frame's clock and `seed`
/// alone, so nothing is stepped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plume {
    pub base: [f32; 3],
    pub width: f32,
    pub height: f32,
    pub kind: PlumeKind,
    pub seed: u32,
}

/// **One view's plumes' frame** (item 9): the camera about its eye, the
/// light the smoke is shaded by, linear, the fog, the clock and the wind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlumeFrame {
    /// The projection times the view's rotation: positions about the eye.
    pub view_projection: crate::math::Mat4,
    /// The view's forward and up, world axes.
    pub forward: Vec3,
    pub up: Vec3,
    /// The way the sun's light travels, and its colour; the second light's,
    /// the fill (an authored scene's ground bounce); the ambient. A zero
    /// direction is no light.
    pub sun: Vec3,
    pub sun_colour: [f32; 3],
    pub fill: Vec3,
    pub fill_colour: [f32; 3],
    pub ambient: [f32; 3],
    pub fog: Option<crate::raster::Fog>,
    /// The mission's clock, seconds.
    pub seconds: f32,
    /// Which way the smoke drifts along the ground (`x`, `z`), a unit
    /// vector or zero: the props' [`Wind`].
    pub wind: [f32; 2],
}

/// **One corner of the river's water a device draws** (item 11,
/// [`Device::draw_water`]): where it stands, about the eye, archive units;
/// `flow` its place along and across the course, metres, which the ripples
/// ride; `tangent` the course's way downstream there, world `x` and `z`;
/// `depth` the water over the ground under it, metres (less than zero
/// where the bank stands above the water, so the shore is where it
/// crosses zero).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterVertex {
    pub position: [f32; 3],
    pub flow: [f32; 2],
    pub tangent: [f32; 2],
    pub depth: f32,
}

/// **One view's water frame** (item 11): the camera about its eye, the
/// sun and the ambient the water is shaded by, the fog and the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterFrame {
    /// The projection times the view's rotation: positions about the eye.
    pub view_projection: crate::math::Mat4,
    /// The way the sun's light travels, and its colour; a zero direction
    /// is no sun.
    pub sun: Vec3,
    pub sun_colour: [f32; 3],
    pub ambient: [f32; 3],
    pub fog: Option<crate::raster::Fog>,
    /// The sky the water reflects, straight up and at the horizon, sRGB
    /// `0..1`: the sky's own, as it is drawn this frame.
    pub sky: [[f32; 3]; 2],
    /// The mission's clock, seconds.
    pub seconds: f32,
    /// Where the view's eye stands in the world, `x` and `z`: the marks'
    /// window is placed about a frame's first view, and each view finds
    /// itself in it by this.
    pub eye: [f64; 2],
    /// How much foam the view's marks lay ([`WaterMark`]): 1 their own, 0
    /// none.
    pub foam: f32,
    /// **The sky's own, for the second look's reflection** (ADR 0218);
    /// `None` where the sky has no terms to give.
    pub sky_more: Option<WaterSky>,
}

/// **What more of the sky the water's second look reflects**: its clouds,
/// its sun or moon and its stars, as the sky draws them this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterSky {
    /// The clouds' colour, sRGB `0..1`, and how much of the sky they cover.
    pub cloud: [f32; 3],
    pub cover: f32,
    /// The way to the sun's or the moon's disc and its light, sRGB `0..1`;
    /// `None` with none in the sky.
    pub disc: Option<(Vec3, [f32; 3])>,
    /// The disc is a moon.
    pub moon: bool,
    /// The stars, `0..=1`.
    pub stars: f32,
}

/// **The most marks a frame's water answers** ([`WaterMark`]): each is
/// stamped once into the marks' window, which the water's shader reads.
pub const WATER_MARKS: usize = 256;

/// **One disturbance of the water's surface** (ADR 0218): a ring of waves
/// spreading from where something struck or stepped in the water, or the
/// churn round a Mech standing or wading in it. The water's shader tilts
/// its surface by the sum of a view's marks and lays foam on the strongest
/// of them. Lengths in metres, times in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterMark {
    /// Its centre about the eye, world `x` and `z`, world units.
    pub at: [f32; 2],
    /// A ring: the seconds since it was made. A churn: the mission's
    /// clock, which its pattern moves by.
    pub age: f32,
    /// The waves' height at their strongest.
    pub height: f32,
    /// A ring's wavelength; a churn's radius.
    pub length: f32,
    /// A ring's speed outward, metres a second; a churn's foam, 0 to 1.
    pub speed: f32,
    /// A ring's life: its waves are gone at this age.
    pub life: f32,
    pub kind: WaterMarkKind,
}

/// What a [`WaterMark`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterMarkKind {
    /// Waves spreading from a point.
    Ring,
    /// The water stirred within a radius.
    Churn,
    /// **A patch of foam** left on the water: `age` its seconds, `height`
    /// how much of the water it covers at first (0 to 1), `length` the
    /// radius it spreads to, `life` when it is gone; `speed` unused.
    Foam,
}

/// **The bytes one foliage plant takes in a cell's record** (ADR 0209
/// section 3): its foot from the cell's origin (three `f32`), its drawn
/// height in world units (`f32`), four bytes (its turn about `y` in 256ths
/// of a circle, its kind's slot in the library, its sway's phase in 256ths,
/// its width over its height in 32nds), four signed bytes (the ground's
/// normal's `x` and `z` under it, then how far the plant's axis and its
/// foot's plane turn with that normal, 0 to 127: `MERCS_FOLIAGE_LEAN`, ADR
/// 0209 section 13), its colour over its
/// kind's and how dry it is, 0 green to 255 tan (four bytes), and four
/// bytes spare.
pub const FOLIAGE_PLANT_BYTES: usize = 32;

/// The floats one corner of a foliage mesh takes ([`FoliageLibrary`]).
pub const FOLIAGE_CORNER_FLOATS: usize = 12;

/// **The foliage's meshes** (ADR 0209 section 4): every kind's mesh at two
/// levels, each kind's triangles laid out corner by corner and padded with
/// corners at the origin to its group's stride, so one draw of that many
/// vertices a plant draws any kind of the group ([`FoliageCell::first`]
/// and [`FoliageCell::stride`] name a cell's group at its level). A corner
/// is its place in a mesh one unit tall and its sway weight; where it goes
/// on the coarser level and its weight there (the fine level morphs onto
/// the coarse; the coarse level's are its own); and its texture
/// coordinates and the coarser level's. Drawn in the dressing's material
/// `material` (the foliage atlas).
#[derive(Debug, Clone, Copy)]
pub struct FoliageLibrary<'a> {
    pub corners: &'a [f32],
    pub material: u32,
}

/// **One cell of the foliage, drawn once** (ADR 0209 section 3): its plants
/// by `key` (a device holding the key draws what it holds and does not
/// read `plants`; two cells whose plants differ must not share one), its
/// origin less the view's eye (the difference taken in `f64`), which
/// level it is drawn at (0 the fine, morphing onto the coarse between
/// [`FoliageTerms::morph`]'s distances; 1 the coarse), where its plants
/// ease out (world units from the eye: whole at the first, nothing at the
/// second), and whether its plants' shadows are drawn. Only its first
/// `count` plants are drawn (they are held tallest first, and the rest are
/// too small to see from where the cell is).
#[derive(Debug, Clone, Copy)]
pub struct FoliageCell<'a> {
    pub key: u64,
    pub plants: &'a [u8],
    pub count: u32,
    /// Where its kinds' meshes at its level begin in the library's
    /// corners, and the corners a kind there: a plant's kind's slot is
    /// counted from `first` in strides.
    pub first: u32,
    pub stride: u32,
    /// A plant's distance over its height it begins to sink at and is
    /// nothing at, whatever its size on the screen ([`FoliageTerms::pixels`]):
    /// what `count` was chosen by, so no plant left out of the draw was
    /// still standing.
    pub per_height: [f32; 2],
    /// The share of their size its plants are drawn at, 0 to 1: under 1
    /// while a cell that came late (after a cut) grows in.
    pub grown: f32,
    pub origin: [f32; 3],
    pub level: u8,
    pub reach: [f32; 2],
    pub shadows: bool,
    /// Its origin's `x` and `z` modulo the wear's window (world units):
    /// where its plants' feet fall in the window ([`FoliageTerms::wear`]).
    pub window: [f32; 2],
}

/// **One view's terms for the foliage** (ADR 0209 sections 2, 4 and 5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoliageTerms {
    /// The height on screen, pixels, a plant is nothing at and whole at.
    pub pixels: [f32; 2],
    /// The distances the fine level morphs onto the coarse over.
    pub morph: [f32; 2],
    /// The ground's colour under the cover (sRGB, 0 to 1), which a plant's
    /// root is drawn in, and the root's share of its height.
    pub ground: [f32; 3],
    pub root: f32,
    /// The key light's share a plant's shadow takes from the ground; 0
    /// draws none.
    pub shadow: f32,
    /// A plant's tip's sway, a share of its height.
    pub sway: f32,
    /// **What the cover has been through** (ADR 0209 sections 10 to 12,
    /// [`Device::set_foliage_wear`]): the clock the window's stamps are
    /// read against (seconds past their zero), how long a trodden plant
    /// takes to spring back and a burning one to burn down (seconds), and
    /// how far from the eye the window is read (world units; 0, not at
    /// all).
    pub wear: [f32; 4],
}

/// The foliage's wear's window, texels a side, and a texel's side in world
/// units: the foliage field's own (`mercs_dressing::foliage`).
pub const FOLIAGE_WEAR_SIDE: u32 = PLANT_SHADE_SIDE;
pub const FOLIAGE_WEAR_TEXEL: f32 = (PLANT_SHADE_WINDOW / PLANT_SHADE_SIDE as f64) as f32;
/// The seconds one step of a wear stamp is, and the second stamp's bit
/// that says cleared (`mercs_dressing::wear`).
pub const FOLIAGE_WEAR_STEP: f32 = 0.1;
pub const FOLIAGE_WEAR_CLEARED: u32 = 0x8000;

/// **Copies of one mesh a device holds** (stream F, F6): the mesh, by the
/// index it was uploaded under, and its copies, drawn in one instanced
/// draw.
#[derive(Debug, Clone, Copy)]
pub struct InstanceBatch<'a> {
    pub mesh: u32,
    pub instances: &'a [ResidentInstance],
}

/// **One model a device holds, drawn once**: which model, each of its parts'
/// placements about the eye as the top three rows `[linear | translation]`
/// of a rigid transform (`None` leaves the part out), constants whose
/// meaning is the model's shader's own, and an image the device holds for
/// the draw.
#[derive(Debug, Clone, Copy)]
pub struct ResidentDraw<'a> {
    pub model: u32,
    pub parts: &'a [Option<[[f32; 4]; 3]>],
    pub constants: &'a [[f32; 4]],
    pub image: Option<u32>,
}

/// **The cockpit interior's instruments for a frame** (ADR 0044, the plan's
/// step 5): each channel's light, in the interior's own channel numbering
/// (0 for a face on none), `[r, g, b, level]`, the colour a lamp is lit in
/// or `r` below zero for its authored one; and the screens redrawn, each a
/// rectangle of the interior's screen atlas in texels and its sRGB pixels,
/// four bytes each, top row first.
///
/// **Or drawn by the device** (`drawn`, the Enhanced HUD's step E2): each a
/// rectangle of the atlas and the instrument canvas's packed instances and
/// panels for it, in the screen's own pixels, the canvas's glyph cache
/// (`glyphs`, changing only when `glyph_revision` does) beside them.
#[derive(Debug, Clone, Copy)]
pub struct InteriorInstruments<'a> {
    pub channels: &'a [[f32; 4]],
    pub screens: &'a [InteriorScreen<'a>],
    pub drawn: &'a [InteriorDrawn<'a>],
    pub glyphs: &'a [u8],
    pub glyph_revision: u64,
    /// **The Mechs drawn into screens** (the Enhanced HUD's E5), each after
    /// its screen's canvas.
    pub dolls: &'a [InteriorDoll<'a>],
    /// **Live pictures copied into screens**: the frame's view the device
    /// last captured ([`Device::capture_feed`]), its top-left `width` by
    /// `height`, after the canvases and the dolls.
    pub feeds: &'a [InteriorFeed],
    /// **The displays' scanlines and damage** (`docs/PLAN_ENHANCED_HUD.md`,
    /// E6's *Scanlines and damage on the displays*): the look every display
    /// shares, and each display's own state this frame. At most
    /// [`MAX_INTERIOR_SCREEN_EFFECTS`] displays; the lamps' legends take
    /// none.
    pub scanlines: InteriorScanlines,
    pub screen_effects: &'a [InteriorScreenEffect],
    /// **The cockpit's sparks and smoke** as the Mech is hurt.
    pub damage: InteriorDamage,
    /// **The screens' map layer** (the dash radar's contours drawn once,
    /// 2026-10-12), which their map instances read; uploaded when its
    /// revision moves. `None` keeps what the device holds.
    pub map: Option<InstrumentMap<'a>>,
}

/// **A map layer for the instrument canvas**: `width` by `height` texels,
/// rows first, laid out as `format` says, and the revision that says when
/// it changed, of the glyph cache `atlas` (its id: two caches count their
/// revisions apart, so a device knows a map by the pair).
#[derive(Debug, Clone, Copy)]
pub struct InstrumentMap<'a> {
    pub texels: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub revision: u64,
    pub atlas: u64,
    pub format: InstrumentMapFormat,
}

/// **The map layer a device holds** ([`Device::instrument_map_held`],
/// 2026-11-01): which of its stores holds it (`store`, unique in the
/// process, a new one for every device made), and the glyph cache and
/// revision it was uploaded from; both 0 for none yet. The caller frees
/// its copy of the texels once the device holds them, and draws the map
/// again for a device that holds another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentMapHeld {
    pub store: u64,
    pub atlas: u64,
    pub revision: u64,
}

/// **How a map layer's texels are laid out** (the radar map's
/// `MERCS_RADAR_MAP_FORMAT`, a review lever of 2026-10-31).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstrumentMapFormat {
    /// Two bytes a texel, the minor contours' coverage and the major's
    /// (`Rg8Unorm`): as before.
    #[default]
    Rg8,
    /// One byte a texel, the contours' strength (`R8Unorm`).
    R8,
    /// The same one channel as BC4 (`Bc4RUnorm`): 8 bytes a 4 by 4 block,
    /// the blocks rows first, the size padded to whole blocks.
    Bc4,
}

impl InstrumentMapFormat {
    /// The size its texture takes for a map of `size` texels: whole blocks
    /// for BC4.
    #[must_use]
    pub fn padded(self, size: [u32; 2]) -> [u32; 2] {
        match self {
            Self::Rg8 | Self::R8 => size,
            Self::Bc4 => size.map(|v| v.div_ceil(4) * 4),
        }
    }

    /// The bytes a map of `size` texels takes in this format.
    #[must_use]
    pub fn bytes(self, size: [u32; 2]) -> usize {
        let [w, h] = self.padded(size).map(|v| v as usize);
        match self {
            Self::Rg8 => w * h * 2,
            Self::R8 => w * h,
            Self::Bc4 => w / 4 * (h / 4) * 8,
        }
    }

    /// The bytes a row of its copy takes (a row of blocks for BC4), and
    /// the rows of the copy, for a map of `size` texels.
    #[must_use]
    pub fn rows(self, size: [u32; 2]) -> (u32, u32) {
        let [w, h] = self.padded(size);
        match self {
            Self::Rg8 => (w * 2, h),
            Self::R8 => (w, h),
            Self::Bc4 => (w / 4 * 8, h / 4),
        }
    }

    /// Its lever's word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Rg8 => "rg8",
            Self::R8 => "r8",
            Self::Bc4 => "bc4",
        }
    }

    /// **The device says whether it takes BC blocks**
    /// (`TEXTURE_COMPRESSION_BC`), as it is made: the map's bake reads it
    /// to fall back from `bc4` to `r8`.
    pub fn announce_bc(takes: bool) {
        MAP_BC.store(
            if takes { 2 } else { 1 },
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    /// What the device said of BC blocks ([`Self::announce_bc`]); `None`
    /// where no device has.
    #[must_use]
    pub fn device_takes_bc() -> Option<bool> {
        match MAP_BC.load(std::sync::atomic::Ordering::Relaxed) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }
}

/// [`InstrumentMapFormat::announce_bc`]'s word: 0 none, 1 no, 2 yes.
static MAP_BC: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// **The cockpit's sparks and smoke** (the owner's, 2026-10-02; the
/// original has neither, `docs/behavior/damage-resolution.md`, *What the
/// player sees of a blow*): drawn statelessly by the device from its own
/// anchors on the consoles, by these alone.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InteriorDamage {
    /// The clock the smoke drifts by, seconds.
    pub seconds: f32,
    /// Seconds since the last burst of sparks began, and how strong it was,
    /// `0` none and `1` the most: how many consoles throw and how many sparks.
    pub burst_age: f32,
    pub burst: f32,
    /// What the burst's sparks are scattered by, a new one a burst.
    pub burst_seed: f32,
    /// How thick the smoke is, `0` none.
    pub smoke: f32,
}

/// The most displays an interior's screen effects name.
pub const MAX_INTERIOR_SCREEN_EFFECTS: usize = 8;

/// **The scanlines every display shares**: the clock they roll by, seconds;
/// how dark a line is (every third row of the screen's own texels, the
/// readouts' look); and the slow band that rolls down each display, its
/// period, seconds, and how much it brightens.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InteriorScanlines {
    pub seconds: f32,
    pub depth: f32,
    pub roll_seconds: f32,
    pub roll_level: f32,
}

/// **One display's state this frame**: its rectangle of the screen atlas in
/// texels, how noisy its lines are (`0` calm, `1` a heavy hit's peak), a
/// horizontal tear — the band at `tear_at` (`0` the screen's top, `1` its
/// foot) moved sideways by `tear` of the screen's width, wrapping within it,
/// `0` for none — how much of its picture shows (`1` all, `0` a frame
/// dropped dark), and **how much of its signal is lost** (`0` none, `1` the
/// picture a ghost under snow, losing sync: sensor damage's blank).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteriorScreenEffect {
    pub rect: [u32; 4],
    pub noise: f32,
    pub tear: f32,
    pub tear_at: f32,
    pub shown: f32,
    pub lost: f32,
}

impl InteriorScreenEffect {
    /// A calm display: its scanlines and nothing else.
    #[must_use]
    pub fn calm(rect: [u32; 4]) -> Self {
        Self {
            rect,
            noise: 0.0,
            tear: 0.0,
            tear_at: 0.0,
            shown: 1.0,
            lost: 0.0,
        }
    }
}

/// **A captured view copied into a rectangle of an interior's screen
/// atlas** (the ORDNANCE page's picture): where, and how much of the
/// capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteriorFeed {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// **One corner of a Mech's model as the dash draws it** (E5): where it
/// stands in the model's axes, its face's normal, and the section it is
/// shown as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DollVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub section: u32,
    /// **Where its colour is decided, at rest**: the model `x` a centre
    /// torso is divided into its sides by, and whether its face is a
    /// torso's back (its rear armour's colour). Both from the model in its
    /// rest pose, so a posed doll's twisted torso keeps its sections' and
    /// its back's colours where they belong (the owner, 2026-10-02: the
    /// colours spanned sections as the torso turned).
    pub across: f32,
    pub back: bool,
}

/// **A Mech drawn into a rectangle of an interior's screen atlas** (the
/// Enhanced HUD's E5, the dash's 3D model): its triangles (`vertices`,
/// three a triangle), held by the device under `key` once uploaded, carried
/// to the rectangle by `clip` (column-major, model space to clip space,
/// depth 0 near to 1 far) and lit in view space, its normals turned by
/// `turn` (column-major, its upper three by three). Each section in its
/// colour, sRGB and premultiplied: `colours[0..8]` the sections in the
/// simulation's order facing ahead, `[8..11]` the left, centre and right
/// torso's backs, `[11]` none. `split`, where its `z` is 1, divides a
/// centre torso into its side torsos by model `x`: past `x` the left's,
/// short of `y` the right's (the Mech's own left is +x). Its rectangle is
/// black round it, or the page's own pixels where it is drawn `over` it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteriorDoll<'a> {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub key: u64,
    pub vertices: &'a [DollVertex],
    pub clip: [f32; 16],
    pub turn: [f32; 16],
    pub colours: [[f32; 4]; 12],
    pub split: [f32; 4],
    /// **Only the model's own pixels cover the page** (the Clan band's
    /// MFD, the owner, 2026-11-01: its map shows round its models): drawn
    /// straight into the atlas over what the page drew there. Else (the
    /// Inner Sphere's pages, as ever) its rectangle, black round the model,
    /// replaces the page's pixels under it.
    pub over: bool,
    /// **How much of it shows, up from its foot**, 0 to 1 (the Enhanced
    /// HUD's E9: the model scans in from the foot as the cockpit starts);
    /// 1 whole.
    pub shown: f32,
}

/// One screen of an interior drawn by the device: where in its atlas, and
/// the canvas's packed instances and panels.
#[derive(Debug, Clone, Copy)]
pub struct InteriorDrawn<'a> {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub instances: &'a [u8],
    pub panels: &'a [u8],
    /// **How many of `instances` are the screen's still ground** (K8, the
    /// dash radar's page black and field): a device may draw them once and
    /// keep them, drawing them again only when their bytes change. 0 for
    /// none.
    pub still: usize,
}

/// One screen of an interior redrawn: where in its atlas, and its pixels.
#[derive(Debug, Clone, Copy)]
pub struct InteriorScreen<'a> {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

pub trait Device {
    /// Begin drawing into a rectangle of the frame. Ends the previous
    /// viewport, flushing anything a device holds back for it.
    fn begin_viewport(&mut self, viewport: Viewport);
    /// The colour the fog blends towards: the configuration block's `+0x14`.
    fn set_fog_colour(&mut self, colour: [u8; 3]);

    /// The fog's depth law for the pass: the distance at which it is
    /// complete, and the altitude scale on the visibility byte. `None` is no
    /// fog.
    ///
    /// **Beside the colour because the device fogs per pixel.** The vertex
    /// carries a fog byte and the byte is `t x scale x 255` with
    /// `t = 1 - min(z/far, 1)` — a **clamped** quantity, which is the whole
    /// difficulty. Interpolating clamped corners loses everything between
    /// them whenever a polygon spans the fog distance, and the floor spans it
    /// on every frame: its quad is 640,000 units about the camera and no
    /// shipped fog reaches a fifth of that, so all four corners clamp to zero
    /// and the floor draws wholly in the fog colour. The owner reported the
    /// grass washing out within a few tens of metres on a map whose fog runs
    /// to sixteen hundred.
    ///
    /// The original does not have the problem, because the accelerated device
    /// does not interpolate a byte: the plugin enables fog only when the
    /// device's raster capabilities carry `0x40000`, which is
    /// `D3DPRASTERCAPS_WFOG` — W-based table fog, evaluated at every fragment
    /// from the true depth. A device given this law does the same.
    fn set_fog_depth(&mut self, law: Option<FogDepth>);
    /// State id 15: the rectangle the device clips to, in viewport pixels.
    /// A new viewport resets it to the viewport's own rectangle.
    fn set_clip(&mut self, clip: ClipRect);
    /// One fan. Counts into `stats`: `rasterised` when a pixel was
    /// written, and the fragments tested and written.
    fn submit(&mut self, submission: Submission<'_>, stats: &mut DrawStats);
    /// **A run of quads as one call** (2026-10-12): exactly the
    /// [`Device::submit`] of each quad's fan, in order, counted into `stats`
    /// as those submissions are, which is what the default does. A device
    /// whose work per submission is most of a small quad's cost (the
    /// hardware device, under a missile trail's particles by the thousand
    /// for each eye) does that work once for the run instead.
    fn submit_quads(&mut self, run: QuadRun<'_>, stats: &mut DrawStats) {
        for quad in run.quads {
            self.submit(
                Submission {
                    mode: run.mode,
                    texture: run.texture,
                    depth: run.depth,
                    shading: run.shading,
                    vertices: quad,
                },
                stats,
            );
        }
    }
    /// The frame boundary: no primitive follows it in this pass. Flushes
    /// everything. A viewport may begin after it — the panes and the radar
    /// plan draw after the palette — and a second boundary ends that.
    fn frame_boundary(&mut self);
    /// **The scene's passes are over** (the render scale, ADR 0186): the
    /// world, its effects, the cockpit, and the fade, the flash and the
    /// vignette over them. A device that drew them into a frame smaller
    /// than its own scales that up here and answers its own size, which
    /// everything after draws at: the panes, the HUD, a menu. `None` is a
    /// device whose scene was its frame's size, as every device's is but
    /// the hardware one's under a render scale, and nothing changes.
    fn finish_scene(&mut self) -> Option<(u32, u32)> {
        None
    }
    /// The palette flash: recolour the frame through `display` as
    /// [`PaletteRemap::apply`] does, between the world's boundary and the
    /// panes. A device that composes in true colour has no index to
    /// recolour, so both read each pixel back to its nearest base entry;
    /// the plan's section 4.11 says why there is no other way.
    fn remap(&mut self, remap: &PaletteRemap, display: &DisplayPalette);
    /// **The read-back through the cockpit's glass alone** ([`GlassRemap`],
    /// wave 5's B12): [`Device::remap`] where the frame shows the world, the
    /// cockpit's own pixels kept and lit by the recoloured world's glow. A
    /// device that cannot tell the cockpit's pixels from the world's
    /// recolours the whole frame, as [`Device::remap`]; it says so in
    /// [`Device::remaps_through_glass`].
    fn remap_through_glass(
        &mut self,
        remap: &PaletteRemap,
        display: &DisplayPalette,
        glass: &GlassRemap,
    ) {
        let _ = glass;
        self.remap(remap, display);
    }
    /// Whether [`Device::remap_through_glass`] keeps the cockpit's pixels.
    fn remaps_through_glass(&self) -> bool {
        false
    }
    /// A palette transition that is arithmetic on a colour — a fade with one
    /// constant table, see [`Transition`] — applied to the frame as it
    /// stands, in place of [`Device::remap`] for that fade under
    /// `MERCS_FADES=analytic`.
    fn transition(&mut self, transition: &Transition);
    /// **A coloured edge over the frame as it stands** ([`Vignette`]), before
    /// the HUD.
    fn vignette(&mut self, vignette: &Vignette);
    /// Where the 2D work after the boundary — the HUD — draws directly,
    /// when the device has a surface for it: the software rasteriser's
    /// frame, as the original draws into its locked surface. `None` means
    /// the work is drawn into a transparent layer and handed to
    /// [`Device::overlay`] instead, which is what a device whose frame is
    /// not in memory takes.
    fn hud_surface(&mut self) -> Option<&mut Framebuffer>;
    /// **The recovered HUD drawn by the device itself**, where it can:
    /// `art` made resident, `record` run against the device's own
    /// [`HudCanvas`], and what it recorded drawn over the frame in `colours`,
    /// after the boundary, where [`Device::overlay`] would composite a layer.
    ///
    /// `false` means it was not drawn — a device with no such path, which is
    /// the default, or one that refused this frame — and the caller draws the
    /// HUD through [`Device::hud_surface`] or [`Device::overlay`] instead. A
    /// device that returns `true` must have drawn exactly what
    /// [`crate::hud_canvas::FramebufferCanvas`] draws for the same record.
    /// `docs/PLAN_GPU_HUD.md`.
    fn draw_hud(
        &mut self,
        art: &HudArt,
        colours: &[[u8; 3]; 256],
        record: &mut dyn FnMut(&mut dyn HudCanvas),
    ) -> bool {
        let _ = (art, colours, record);
        false
    }
    /// Whether this device holds models it can draw with
    /// [`Device::draw_resident`]. A caller asks before it chooses what to
    /// submit, so a device that holds none, which is the default and the
    /// software rasteriser, is handed the archive's faces instead.
    fn holds_resident(&self) -> bool {
        false
    }
    /// **Models the device holds, drawn in submission order**: depth-tested
    /// and written against everything submitted before them, and tested by
    /// everything after. `false` means nothing was drawn. ADR 0043.
    fn draw_resident(&mut self, frame: &ResidentFrame<'_>, draws: &[ResidentDraw<'_>]) -> bool {
        let _ = (frame, draws);
        false
    }
    /// Whether this device holds the mission world's meshes, which
    /// [`Device::draw_world`] draws. A caller asks before it chooses what to
    /// submit, so a device that holds none, which is the default and the
    /// software rasteriser, is handed the world's faces through the stage.
    fn holds_world(&self) -> bool {
        false
    }
    /// **Runs of the world's faces the device holds**, drawn in submission
    /// order with `frame`'s terms: depth-tested and written, each face in
    /// the mode the stage would have submitted it in (opaque, keyed and
    /// blended, or the floor's depth offset). `false` means nothing was
    /// drawn. Stream F, F1 and F2.
    fn draw_world(&mut self, frame: &ResidentWorldFrame<'_>, draws: &[ResidentWorldDraw]) -> bool {
        let _ = (frame, draws);
        false
    }
    /// Whether this device draws a resident terrain with
    /// [`Device::draw_terrain`]. The default, and the software rasteriser,
    /// does not. Stream F, F6.
    fn draws_terrain(&self) -> bool {
        false
    }
    /// **Terrain tiles, drawn in submission order** with `frame`'s terms:
    /// depth-tested and written, each tile's heights taken up the first
    /// time its key is seen and held after. `false` means nothing was
    /// drawn. Stream F, F6.
    fn draw_terrain(&mut self, frame: &TerrainFrame<'_>, tiles: &[TerrainTile<'_>]) -> bool {
        let _ = (frame, tiles);
        false
    }
    /// **The craters the world's faces that face up draw** (ADR 0125: a
    /// terrain sheet, a road), handed before this frame's
    /// [`Device::draw_world`] calls; the relief ground takes its own in
    /// [`TerrainFrame::craters`]. The default, and the software rasteriser,
    /// draws none.
    fn set_world_craters(&mut self, craters: &[TerrainCrater]) {
        let _ = craters;
    }
    /// **The soles' masks the footprints take** (ADR 0200), by
    /// [`SolePrint::mask`]: handed every frame before the ground is drawn
    /// (a device compares them with those it holds). The default, and the
    /// software rasteriser, draws no footprint.
    fn set_sole_masks(&mut self, masks: &[SoleMask]) {
        let _ = masks;
    }
    /// **The low cover's shadows baked on the ground** (ADR 0206 section
    /// 7): handed once a frame before the ground is drawn, with the blocks
    /// baked since the last. The default, and the software rasteriser,
    /// draws none.
    fn set_plant_shade(&mut self, shade: &PlantShade) {
        let _ = shade;
    }
    /// **The holes the world's faces draw** (ADR 0125's building holes: a
    /// building's wall or roof), handed before this frame's
    /// [`Device::draw_world`] calls. The default, and the software
    /// rasteriser, draws none.
    fn set_world_holes(&mut self, holes: &[WallHole]) {
        let _ = holes;
    }
    /// **The remade sky** (stream T, T5), drawn in the viewport begun for
    /// it where the world left the frame clear: behind everything, written
    /// to no depth. `false` means nothing was drawn, the default and the
    /// software rasteriser, and the caller draws the original's backdrop.
    fn draw_sky(&mut self, frame: &SkyFrame<'_>) -> bool {
        let _ = frame;
        false
    }
    /// Whether this device holds meshes it draws instanced with
    /// [`Device::draw_instances`]. Stream F, F6.
    fn holds_instances(&self) -> bool {
        false
    }
    /// **Copies of the meshes the device holds, one instanced draw a
    /// batch**, in submission order with `frame`'s camera, light and fog,
    /// swaying in `wind`: depth-tested and written. `false` means nothing
    /// was drawn. Stream F, F6.
    fn draw_instances(
        &mut self,
        frame: &ResidentWorldFrame<'_>,
        wind: Wind,
        batches: &[InstanceBatch<'_>],
    ) -> bool {
        let _ = (frame, wind, batches);
        false
    }
    /// **The foliage's meshes handed** (ADR 0209 section 4), once the
    /// dressing's meshes and materials are held. `false`: the device draws
    /// no foliage (the default, and the software rasteriser).
    fn upload_foliage(&mut self, library: &FoliageLibrary<'_>) -> bool {
        let _ = library;
        false
    }
    /// Whether the device still holds the foliage's meshes and pipelines
    /// ([`Device::upload_foliage`]): a dressing set handed after them lets
    /// them go, and they are handed again. `false` by default.
    fn holds_foliage(&self) -> bool {
        false
    }
    /// **The foliage's cells in a view** (ADR 0209), with `frame`'s camera,
    /// light and fog, swaying in `wind`: their shadows laid on the ground
    /// drawn before them, then the plants. `false` means nothing was drawn.
    fn draw_foliage(
        &mut self,
        frame: &ResidentWorldFrame<'_>,
        wind: Wind,
        terms: &FoliageTerms,
        cells: &[FoliageCell<'_>],
    ) -> bool {
        let _ = (frame, wind, terms, cells);
        false
    }
    /// The foliage's cells under `keys` are no longer drawn: a device
    /// holding them lets them go.
    fn forget_foliage(&mut self, keys: &[u64]) {
        let _ = keys;
    }
    /// **What the foliage has been through, written** (ADR 0209 sections
    /// 10 to 12): blocks of the wear's window, each its first texel's
    /// column and row and its texels row by row, two `u16` a texel: when
    /// it was last trodden, and when it caught fire or (with
    /// [`FOLIAGE_WEAR_CLEARED`]) was cleared, in steps of
    /// [`FOLIAGE_WEAR_STEP`] from 1; 0 is never. The plants' vertex stage
    /// reads the texel under a plant's foot. A device that draws no
    /// foliage ignores it.
    fn set_foliage_wear(&mut self, blocks: &[([u32; 2], Vec<u16>)]) {
        let _ = blocks;
    }
    /// **The street lamps lighting the frame's dressing and Mechs** from here
    /// on ([`LampLight`]); none until set. A device without them ignores it.
    fn set_lamps(&mut self, lamps: &[LampLight]) {
        let _ = lamps;
    }
    /// **The Enhanced plumes of smoke and fire** (item 9), lit soft
    /// particles in `frame`'s light and fog: tested against the world's
    /// depth and not written to it. `false` means nothing was drawn, the
    /// default and the software rasteriser.
    fn draw_plumes(&mut self, frame: &PlumeFrame, plumes: &[Plume]) -> bool {
        let _ = (frame, plumes);
        false
    }
    /// **Whether this frame's effects feed the bloom's glow** (ADR 0230,
    /// the client's `MERCS_BLOOM_EFFECTS`): a caller then brackets the
    /// effects that give light with [`Self::glow_effects`]. `false`, the
    /// default and the software rasteriser: nothing to bracket.
    fn glows_effects(&self) -> bool {
        false
    }
    /// **What the draws from here on give the bloom's glow** (ADR 0230):
    /// see [`EffectGlow`]. Ignored where [`Self::glows_effects`] is `false`.
    fn glow_effects(&mut self, glow: EffectGlow) {
        let _ = glow;
    }
    /// **The heat's shimmer round these Mechs** (ADR 0233), seen through
    /// `view_projection` (about the eye) in the viewport in force: the
    /// frame behind each moved a little where the scene ends. Ignored by
    /// default and by the software rasteriser.
    fn heat_haze(&mut self, view_projection: crate::math::Mat4, hazes: &[Haze]) {
        let _ = (view_projection, hazes);
    }
    /// **A Mech's reactor going up, as a shockwave** (ADR 0289), its rings
    /// seen through `view_projection` (about the eye) in the viewport in
    /// force: the scene under each ring's band pushed outwards. Ignored by
    /// default and by the software rasteriser.
    fn shockwave(&mut self, view_projection: crate::math::Mat4, rings: &[Shockwave]) {
        let _ = (view_projection, rings);
    }
    /// **Draw a river's water** (item 11): `triangles`, three corners each,
    /// in `frame`'s light and fog, blended over the world, tested against
    /// its depth and not written to it; its surface answering `marks`
    /// (ADR 0218; the first [`WATER_MARKS`] of them). `false` means nothing
    /// was drawn, the default and the software rasteriser.
    fn draw_water(
        &mut self,
        frame: &WaterFrame,
        triangles: &[WaterVertex],
        marks: &[WaterMark],
    ) -> bool {
        let _ = (frame, triangles, marks);
        false
    }
    /// Whether this device holds a cockpit interior it can draw with
    /// [`Device::draw_interior`] (ADR 0044). A caller asks before it chooses
    /// the cockpit's faces, so a device that holds none, which is the
    /// default and the software rasteriser, is handed the archive's shell.
    fn holds_interior(&self) -> bool {
        false
    }
    /// **The cockpit's interior the device holds**, drawn in the viewport
    /// begun for it: `frame` as [`Device::draw_resident`] takes one, and
    /// each of the interior's parts placed about the eye as the top three
    /// rows `[linear | translation]` of a rigid transform. `false` means
    /// nothing was drawn. ADR 0044.
    fn draw_interior(&mut self, frame: &ResidentFrame<'_>, parts: &[[[f32; 4]; 3]]) -> bool {
        let _ = (frame, parts);
        false
    }
    /// **The interior's instruments** for the draws after this one, until
    /// the next call: its lamps' levels and colours, and the screens
    /// redrawn (a screen not named keeps what it last showed). Nothing on a
    /// device that holds no interior. ADR 0044.
    fn set_interior_instruments(&mut self, instruments: &InteriorInstruments<'_>) {
        let _ = instruments;
    }
    /// **The instruments' map layer the device holds**
    /// ([`InteriorInstruments::map`]), asked before and after
    /// [`Self::set_interior_instruments`]: `None` where it draws no maps
    /// (the default, the software rasteriser); store, atlas and revision 0
    /// where it draws them and holds none yet.
    fn instrument_map_held(&self) -> Option<InstrumentMapHeld> {
        None
    }
    /// **The instrument canvas drawn by the device** (the Enhanced HUD,
    /// `docs/PLAN_ENHANCED_HUD.md`), after the boundary, over the frame:
    /// `instances` packed by the client's canvas, on the planes `panels`
    /// packs (their inverse homographies), and its glyph cache's `atlas`,
    /// which changes only when `revision` does. `false` means it was not
    /// drawn, the default, and the caller draws the same instances on the
    /// CPU into [`Device::hud_surface`] or a layer.
    fn draw_instruments(
        &mut self,
        instances: &[u8],
        panels: &[u8],
        atlas: &[u8],
        revision: u64,
    ) -> bool {
        let _ = (instances, panels, atlas, revision);
        false
    }
    /// **Keep what this frame has drawn in `rect` so far** for an interior
    /// screen ([`InteriorInstruments::feeds`]), and start the frame over:
    /// the next pass clears it as the frame's first does. For a view drawn
    /// first, into a corner, before the frame's own. `false` means nothing
    /// was kept, the default and the software rasteriser.
    fn capture_feed(&mut self, rect: Rect) -> bool {
        let _ = rect;
        false
    }
    /// **Which upload of its interior the device holds**, different after
    /// every one (and across devices), so a caller that redraws a screen
    /// only when it changes knows when the device's copy started over. 0
    /// for none.
    fn interior_generation(&self) -> u64 {
        0
    }
    /// Composite a layer over the frame once: premultiplied colour and
    /// coverage, as [`crate::overlay::Overlay::blend`] leaves them over a
    /// frame cleared transparent, the layer the frame's size.
    fn overlay(&mut self, layer: &Framebuffer);
    /// Composite the shell's screen over the frame, from a layer the device
    /// may **keep**: the same premultiplied blend as [`Device::overlay`],
    /// over the same-sized layer, but for a picture that changes only when
    /// the screen repaints.
    ///
    /// **Why it is not `overlay` with the HUD's.** The HUD is redrawn every
    /// frame, so its layer has to be handed over every frame; a screen is
    /// laid out and painted once and then stands, and on a device whose
    /// frame is not in memory the whole cost of laying it over is the
    /// upload. Milestone 0 of the campaign plan measured that: at 1440p the
    /// composite of a settled screen cost 3.9 to 4.5 ms on the CPU against
    /// the HUD's 0.57, and most of the hardware device's 2.9 ms was the
    /// upload of a layer that had not changed. A device that holds the layer
    /// in its own memory pays the upload on a repaint and the pass alone on
    /// every other frame.
    ///
    /// `revision` names the contents. The caller mints a fresh number
    /// whenever it paints a new picture into the layer, and a device that
    /// keeps the layer uploads only when the number differs from the one it
    /// holds. **A number rather than a flag** because the two backends
    /// alternate mid-flight and a device is opened and dropped around a
    /// mission: one that has never seen this layer must not be told that it
    /// is unchanged, and `None` held against any number says so.
    fn screen(&mut self, layer: &Framebuffer, revision: u64);
    /// **Modern shadows** (N18, [`crate::shadow`]): the shadow map's shape
    /// where this device draws one; `None`, the default and the software
    /// rasteriser, where it does not, and the caller keeps the draped
    /// shadows.
    fn shadow_settings(&self) -> Option<crate::shadow::ShadowSettings> {
        None
    }
    /// **Begin recording cascade `cascade`'s casters**: the world's draws
    /// until [`Device::end_shadow_casters`] go into that cascade of the map,
    /// depth alone, and read no shadows. `false` means nothing was begun,
    /// the default.
    fn begin_shadow_casters(&mut self, cascade: u32) -> bool {
        let _ = cascade;
        false
    }
    /// End the cascade [`Device::begin_shadow_casters`] began.
    fn end_shadow_casters(&mut self) {}
    /// **Draw what follows into tile `tile`** of the layer being recorded
    /// (a blast's cube's faces, three across and two down:
    /// [`crate::shadow::BlastShadow`]). Nothing by default.
    fn shadow_tile(&mut self, tile: u32) {
        let _ = tile;
    }
    /// **The cascade layer `cascade` of the map still holds** (N19), and
    /// how many frames ago it was drawn: what [`Device::hold_shadow_layer`]
    /// last said of it on this device. `None`, the default, for nothing.
    fn held_shadow_layer(&self, cascade: u32) -> Option<crate::shadow::HeldLayer> {
        let _ = cascade;
        None
    }
    /// **Say what the cascade being recorded is drawn for** (N19), the
    /// cascade and the light's axes, so a later frame may read the layer
    /// again ([`crate::shadow::ShadowFit::keep_held`]).
    fn hold_shadow_layer(&mut self, cascade: u32, held: crate::shadow::HeldLayer) {
        let _ = (cascade, held);
    }
    /// **Faces the stage would draw, cast** into the cascade being
    /// recorded, through `view_projection` about `eye` (world faces, placed
    /// about the eye by the device).
    fn draw_shadow_faces(
        &mut self,
        view_projection: crate::math::Mat4,
        eye: Vec3,
        faces: &[crate::raster::Face],
    ) {
        let _ = (view_projection, eye, faces);
    }
    /// **The terms the draws after this receive shadows by**: a view's,
    /// or `None` for none, the default.
    fn set_shadow_terms(&mut self, terms: Option<&crate::shadow::ShadowTerms>) {
        let _ = terms;
    }
    /// **Whether the stage's submissions after this receive shadows**, and
    /// the inverse they are found in the view by (rows taking a fragment's
    /// `(x w, y w, w)` back to its place about the view's eye); `None`,
    /// the default, for not.
    fn set_stage_receives(&mut self, inverse: Option<[[f32; 4]; 3]>) {
        let _ = inverse;
    }
}

/// The per-vertex light term the submission stage computes, as the device
/// takes it: each channel clamped to `0..=1` in 8.8.
#[must_use]
pub fn intensity_fixed(intensity: [f32; 3]) -> [u16; 3] {
    intensity.map(|c| (c.clamp(0.0, 1.0) * f32::from(DeviceVertex::FULL)) as u16)
}

/// The geometric normal of a face's first three corners, in the archive's
/// winding order, which is the one the original computes its stored normal
/// from. Shared by the back-face test, the shading and the shadow cull.
#[must_use]
pub fn winding_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    b.minus(a).cross(c.minus(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> RenderVertex {
        RenderVertex {
            x: 12.5,
            y: -3.25,
            depth: 0.75,
            reciprocal_w: 0.002,
            intensity: 200,
            colour: [10, 20, 30, 40],
            fog_word: 0x8F12_3456,
            u: 300.5,
            v: -1.0,
        }
    }

    /// Every field survives a round trip through the 36 bytes, the three
    /// unnamed specular bytes included, at the stride the caller uses.
    #[test]
    fn the_record_round_trips_at_its_stride_with_the_specular_bytes_kept() {
        let r = record();
        let bytes = r.encode();
        assert_eq!(bytes.len(), 0x24);
        assert_eq!(RenderVertex::decode(&bytes), r);
        assert_eq!(r.fog(), 0x8F);
        assert_eq!(bytes[0x18..0x1C], 0x8F12_3456u32.to_le_bytes());
        // The colour bytes lie R, G, B, A in ascending memory order.
        assert_eq!(&bytes[0x14..0x18], &[10, 20, 30, 40]);
        // And the intensity is a little-endian integer, not a float.
        assert_eq!(bytes[0x10..0x14], 200i32.to_le_bytes());
    }

    /// The truncating shift at its four edges: 0 blacks, 1 leaves nothing of
    /// a mid colour, 254 and 255 both stop one level short of unity, and
    /// alpha is untouched throughout.
    #[test]
    fn the_intensity_shift_truncates_and_leaves_alpha_alone() {
        let at = |intensity: i32| {
            RenderVertex {
                intensity,
                colour: [255, 128, 1, 77],
                ..record()
            }
            .modulated()
        };
        assert_eq!(at(0), [0, 0, 0, 77]);
        assert_eq!(at(1), [0, 0, 0, 77]);
        assert_eq!(at(254), [253, 127, 0, 77]);
        assert_eq!(at(255), [254, 127, 0, 77], "(255 * 255) >> 8 is 254");
    }

    /// The fan: nothing below three, one triangle at three, `n - 2` after,
    /// every one anchored at vertex 0.
    #[test]
    fn a_run_fans_from_vertex_zero_and_fewer_than_three_is_nothing() {
        assert_eq!(fan(0).count(), 0);
        assert_eq!(fan(2).count(), 0);
        assert_eq!(fan(3).collect::<Vec<_>>(), vec![[0, 1, 2]]);
        assert_eq!(
            fan(5).collect::<Vec<_>>(),
            vec![[0, 1, 2], [0, 2, 3], [0, 3, 4]]
        );
    }

    /// The clip rectangle's component order is permuted from the viewport
    /// record's, and a rectangle built here reads back through the named
    /// accessors and not by position.
    #[test]
    fn the_clip_rectangle_is_permuted_from_the_viewport_record() {
        let clip = ClipRect::from_rect(Rect::new(10, 20, 100, 50));
        assert_eq!(clip.values, [10.0, 70.0, 110.0, 20.0]);
        assert_eq!(
            (clip.x_min(), clip.y_min(), clip.x_max(), clip.y_max()),
            (10.0, 20.0, 110.0, 70.0)
        );
        assert!(clip.contains(10.0, 20.0));
        assert!(!clip.contains(110.0, 20.0), "the right edge is exclusive");
        assert!(!clip.contains(10.0, 70.0), "and so is the bottom");
    }

    /// The mode set is closed at 21 with every member kept, and the two
    /// namespaces that share the value 15 are different types.
    #[test]
    fn the_mode_selector_is_closed_and_keeps_its_unexercised_members() {
        assert_eq!(Mode::ALL.len(), 21);
        for (i, mode) in Mode::ALL.iter().enumerate() {
            assert_eq!(usize::from(mode.selector()), i);
            assert_eq!(Mode::from_selector(i as u8), Some(*mode));
        }
        assert_eq!(Mode::from_selector(0x15), None);
        assert_eq!(Mode::Flat.selector(), 0x0F);
        assert_eq!(StateId::ClipRect as u8, 15);
        assert!(Mode::TexturedBlended.is_textured());
        assert!(!Mode::FlatBlended.is_textured());
    }

    #[test]
    fn the_fixed_intensity_clamps_and_full_is_two_five_six() {
        assert_eq!(intensity_fixed([1.0, 0.5, 2.0]), [256, 128, 256]);
        assert_eq!(intensity_fixed([-1.0, 0.0, 0.25]), [0, 0, 64]);
    }

    /// **The software device tells a glow from a shadow by its policy**, and
    /// they are the same mode blended the same way, so the two policies must
    /// not collide. If a step count moves and they meet, every shadow of the
    /// frame goes into the glow layer and the fault looks like nothing to do
    /// with either constant.
    #[test]
    fn the_glow_and_shadow_policies_are_distinct() {
        let shadow = DepthPolicy {
            test: true,
            write: false,
            offset_steps: -crate::raster::SHADOW_DEPTH_STEPS,
            write_floor: 0,
        };
        assert_ne!(DepthPolicy::GLOW, shadow);
        assert_ne!(DepthPolicy::GLOW, DepthPolicy::EFFECT);
        assert_ne!(DepthPolicy::GLOW, DepthPolicy::OVERLAY);
        // Towards the eye, tested and not written, which is the whole
        // point of it.
        assert_eq!(
            DepthPolicy::GLOW.offset_steps.signum(),
            -1.0,
            "the glow's pull must be towards the eye"
        );
        assert_eq!(
            (DepthPolicy::GLOW.test, DepthPolicy::GLOW.write),
            (true, false)
        );
    }
}
