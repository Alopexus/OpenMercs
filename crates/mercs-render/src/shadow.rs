//! **Modern shadows: the shadow map's fit** (N18 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0045, *Modern shadows*).
//!
//! The owner asked, on N08's finding that the draped footprint shadows cost
//! 2.1 ms of the CPU's frame under the remade sheets, for "a proper modern
//! efficient shadow system" in place of the original's shadow placement,
//! under Enhanced. Classic keeps the original's draped shadows. This module
//! is the arithmetic that system shares between the client and the device:
//! where each cascade of the map stands, how it is snapped so that it does
//! not swim, and the terms a receiving shader reads. Nothing here touches a
//! GPU; the device's half is `mercs-client`'s `hardware::shadow_map`.
//!
//! # What the map is fitted to
//!
//! **The frame's eye, once.** A frame's views (the desktop's one, or a
//! headset's two eyes) share one map fitted from the frame's own eye, so
//! both eyes read the same map and see the same shadow. The cone is split
//! between two depths a cascade; each cascade is the **sphere about the
//! eye** reaching its far split (N19, [`FitShape::Eye`]), so it holds every
//! point nearer than that in every direction and a world point's cascade
//! never changes as the view turns. (N18 fitted each cascade to the sphere
//! about its slice of the views' cone, [`FitShape::View`], kept as the
//! control: its centre stood ahead along the cone's axis and moved round the
//! eye as the head turned.) The radius is rounded up to a sixteenth of its
//! power of two.
//!
//! **Snapped to its texels.** The sphere's centre is moved, across the light,
//! to a whole number of texels from the world's origin, measured in `f64`
//! along the light's own axes. A world point then falls on the same texel of
//! the map from one frame to the next however the eye moves, so the shadow's
//! edge does not crawl as the head moves; only a centre that crosses a texel
//! moves the map, by that texel, which shifts nothing on the ground.
//!
//! **Long towards the light.** A box reaches [`ShadowSettings::reach`]
//! beyond its sphere towards the light, so a tall caster outside the slice
//! (a hill, a tower, a sheet's cliff) still shadows what is in it.
//!
//! # The key light
//!
//! Only the mission's **key light** casts: the first of its two authored
//! fixed lights (`wa`, L1), when it is directional, which all 79 shipped
//! records' are; the stand-in sun where the scene's lights are the legacy
//! stand-in. The second light (`wb`, a fill) and every point light cast
//! nothing. A receiving shader takes the key's share of its light away
//! where the map says the key is hidden, and nothing else, so a night's dim
//! moon casts a faint shadow and a bright sun a deep one by the mission's own
//! numbers, with no threshold of this project's.

use crate::math::{Mat4, Vec3};

/// The most cascades a map holds; [`ShadowTerms`] always carries this many
/// matrices.
pub const MAX_CASCADES: usize = 4;

/// The floats of [`ShadowTerms::floats`], the WGSL `ShadowTerms` struct: a
/// matrix a cascade and seven `vec4`s.
pub const TERMS_FLOATS: usize = 16 * MAX_CASCADES + 28 + 16 * BLAST_FACES + 8;

/// **A blast's shadow cube's faces** ([`BlastShadow`]): `+x`, `-x`, `+y`,
/// `-y`, `+z`, `-z`, the way each looks from the blast.
pub const BLAST_FACES: usize = 6;

/// **How much wider than its quarter turn a face sees**, as its
/// projection's scale (`1 / tan` of half its field): 100 degrees for the
/// 90 a face answers for, so a receiver's filter near a face's edge reads
/// that face's own texels, never the next tile's.
pub const BLAST_SPREAD: f64 = 0.839_099_631_177_280_1;

/// **The cube's near plane**, world units: what stands within 3 m of the
/// light casts nothing, so a burning wreck does not hide its own fire (a
/// fire's light stands in or just above what burns; at 0.5 m the wreck
/// walled the light in and nothing near it had a shadow of its own).
pub const BLAST_NEAR: f64 = 300.0;

/// **A blast's shadow cube** (the city uplift, the owner, 2026-10-28: "the
/// nearby detail props don't appear to throw a shadow relative to the
/// centre of the explosion"; his pick, the strongest blast alone): where
/// the blast's light stands, how far it reaches, and the layer of the map
/// its faces are drawn in, as tiles three across and two down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlastShadow {
    pub centre: [f64; 3],
    pub reach: f64,
    pub layer: u32,
    /// Its light's colour now: how far it outshines the key light, which
    /// takes the key's shadows away near it (`shadow_receive.wgsl`).
    pub colour: [f32; 3],
}

impl BlastShadow {
    /// A local searchlight can borrow the cube. Its unit direction uses
    /// the colour lanes with x shifted outside the range of blast RGB.
    pub fn searchlight(centre: [f64; 3], direction: [f32; 3], layer: u32) -> Self {
        Self {
            centre,
            reach: 6000.0,
            layer,
            colour: [direction[0] - 4.0, direction[1], direction[2]],
        }
    }

    pub fn is_searchlight(&self) -> bool {
        self.colour[0] < -2.0
    }

    // A nearby wall must still block the beam inside a blast's 3 m gap.
    fn near(&self) -> f64 {
        if self.is_searchlight() {
            5.0
        } else {
            BLAST_NEAR
        }
    }

    /// The way face `k` looks, and its up.
    const LOOKS: [([f64; 3], [f64; 3]); BLAST_FACES] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ];

    /// **Face `k`'s view-projection about `eye`**, GL-style (depth -1 to
    /// 1; [`device_clip`] takes it to the device's): the blast's centre less
    /// the eye in `f64`, its rows the face's right, up and back, a
    /// [`BLAST_SPREAD`] perspective from [`BLAST_NEAR`] to the reach.
    #[must_use]
    pub fn face(&self, k: usize, eye: [f64; 3]) -> Mat4 {
        let (forward, up) = Self::LOOKS[k % BLAST_FACES];
        let right = cross(forward, up);
        let at: [f64; 3] = std::array::from_fn(|i| self.centre[i] - eye[i]);
        let rows = [right, up, [-forward[0], -forward[1], -forward[2]]];
        let mut view = [[0.0f64; 4]; 3];
        for (row, axis) in rows.iter().enumerate() {
            view[row] = [axis[0], axis[1], axis[2], -dot(*axis, at)];
        }
        let (n, f) = (self.near(), self.reach.max(self.near() * 2.0));
        let (a, b) = ((f + n) / (n - f), 2.0 * f * n / (n - f));
        let s = BLAST_SPREAD;
        let mut m = [0.0f64; 16];
        for c in 0..4 {
            m[c] = s * view[0][c];
            m[4 + c] = s * view[1][c];
            m[8 + c] = a * view[2][c] + if c == 3 { b } else { 0.0 };
            m[12 + c] = -view[2][c];
        }
        Mat4(m.map(|v| v as f32))
    }

    /// **The face a point `d` from the blast falls in**: the axis it lies
    /// furthest along, as [`BLAST_FACES`] counts them.
    #[must_use]
    pub fn face_of(d: [f64; 3]) -> usize {
        let a = d.map(f64::abs);
        if a[0] >= a[1] && a[0] >= a[2] {
            usize::from(d[0] < 0.0)
        } else if a[1] >= a[2] {
            2 + usize::from(d[1] < 0.0)
        } else {
            4 + usize::from(d[2] < 0.0)
        }
    }

    /// **Whether a world sphere can draw into face `k`** (ADR 0148): it
    /// reaches the face's frustum, between [`BLAST_NEAR`] and the reach, and
    /// within each of its four sides (`BLAST_SPREAD`'s, the clip volume's
    /// whole width, wider than the cube's face). Conservative at the
    /// frustum's edges and corners, never wrong the other way: a sphere it
    /// turns away has no point the face's camera draws.
    #[must_use]
    pub fn face_reaches(&self, k: usize, centre: [f64; 3], radius: f64) -> bool {
        let (forward, up) = Self::LOOKS[k % BLAST_FACES];
        let right = cross(forward, up);
        let d: [f64; 3] = std::array::from_fn(|i| centre[i] - self.centre[i]);
        let (x, y, z) = (dot(right, d), dot(up, d), dot(forward, d));
        let far = self.reach.max(self.near() * 2.0);
        if z + radius < self.near() || z - radius > far {
            return false;
        }
        // A side's plane `s |x| = z`, its outward normal `(s, -1)` over its
        // length.
        let s = BLAST_SPREAD;
        let slack = radius * (1.0 + s * s).sqrt();
        s * x.abs() - z <= slack && s * y.abs() - z <= slack
    }
}

/// The bytes of the WGSL `ShadowTerms` struct.
pub const TERMS_BYTES: u64 = TERMS_FLOATS as u64 * 4;

/// **How the map is laid out and how far it reaches**: the levers' values
/// (`MERCS_SHADOW_*` in the client), the defaults below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings {
    /// Cascades, 1 to [`MAX_CASCADES`]. One is a single map fitted to the
    /// whole shadowed reach.
    pub cascades: usize,
    /// Texels along each side of a cascade's layer.
    pub size: u32,
    /// Where the shadows end, in world units from the frame's eye, along
    /// the cone's axis; they fade out over the last [`FADE_SHARE`] of it.
    pub distance: f32,
    /// The splits between cascades: 0 even, 1 logarithmic, the practical
    /// split's blend between the two.
    pub split: f32,
    /// The first cascade's near depth, in world units.
    pub near: f32,
    /// How far towards the light past its sphere a cascade's box reaches,
    /// in world units.
    pub reach: f32,
    /// The receiving filter's radius, in texels of the cascade read.
    pub softness: f32,
    /// Where each cascade's sphere stands: about the eye (the default), or
    /// about its slice of the views' cone (N18's fit, the control).
    pub shape: FitShape,
    /// **How often the last cascade is drawn** (N19), in frames: 1 every
    /// frame; 2, the default, every other frame, the frame between reading
    /// the layer its device still holds. See [`ShadowFit::keep_held`]: it
    /// lowers the map's mean cost, not its frames' worst. The owner chose 2
    /// (his Q74 to the wave 4 review, 2026-10-12: "On please").
    pub refresh: u32,
}

/// **A cascade a device's map layer still holds** (N19): the cascade it was
/// drawn for, the light's axes it was drawn along, and how many frames have
/// begun since (0 in the frame that drew it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldLayer {
    pub cascade: Cascade,
    pub axes: [[f64; 3]; 3],
    pub age: u32,
}

/// **Where a cascade's sphere stands** (N19).
///
/// Fitted about its slice of the views' cone (N18), a cascade's centre
/// stood ahead of the eye along the cone's axis, so as the head turned a
/// world point moved from one cascade to the next with the view alone: from
/// texels of 8 cm to 26 or 136, with a filter and a lift off its surface as
/// many times wider. A shadow thinner than the coarser cascade's lift then
/// vanished while the head looked away and came back as it looked again
/// (the owner's "terrain shadows popping in and out of existence depending
/// on the angle from which they were viewed"). About the eye, cascade `i`
/// holds every point nearer than its far split, in every direction, so a
/// world point's cascade depends on where it stands from the eye and never
/// on where the eye looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitShape {
    /// Each cascade a sphere about the eye of its far split's radius.
    Eye,
    /// Each cascade the sphere about its slice of the views' cone.
    View,
}

impl FitShape {
    /// `MERCS_SHADOW_FIT`'s word: `eye` or `view`; anything else `None`.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "eye" => Some(Self::Eye),
            "view" => Some(Self::View),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Eye => "about the eye",
            Self::View => "about the view's cone",
        }
    }
}

/// The share of [`ShadowSettings::distance`] the shadows fade over at its
/// end, so the last cascade's edge is never seen as a line.
pub const FADE_SHARE: f32 = 0.15;

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            cascades: 3,
            size: 2048,
            // 800 m, where the Enhanced fog's smooth ramp (N11, 1.25 km)
            // has taken about nine tenths of the world's colour.
            distance: 80_000.0,
            split: 0.85,
            near: 100.0,
            // 4 km: past the tallest world sheet (4.2 km of extent, N13's
            // inventory) standing anywhere near the light's side.
            reach: 400_000.0,
            softness: 1.0,
            shape: FitShape::Eye,
            refresh: 2,
        }
    }
}

/// **The key light** as the receivers take it: the way its light travels,
/// in world axes, normalised; its colour as the world's Lambert takes it;
/// and whether its law is the legacy stand-in's `|n · l|`. With **the rest
/// of the fixed light**, which a shadow leaves: the ambient and the fill (the
/// second authored light, its travel and colour; a zero colour for none),
/// for a receiver that must find the whole fixed light again to take the
/// key's share from it (the stage's flat faces, whose light is folded into
/// their colour).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyLight {
    pub travel: Vec3,
    pub colour: [f32; 3],
    pub abs_law: bool,
    pub ambient: [f32; 3],
    pub fill_travel: Vec3,
    pub fill_colour: [f32; 3],
}

/// **The cone the map is fitted to**: the enclosing frustum's axis and its
/// side and vertical slopes (one over the tangent of each half-angle), as
/// `reach::Frustum` holds them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewCone {
    pub forward: Vec3,
    pub k_side: f32,
    pub k_up: f32,
}

/// One cascade: its sphere's centre in world coordinates (snapped), its
/// radius, and the slice of the cone it was fitted to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade {
    pub centre: [f64; 3],
    pub radius: f64,
    pub near: f64,
    pub far: f64,
}

/// **A frame's fit**: the light's axes (right, up, and the way it travels),
/// each cascade, and the settings and key light it was made with.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowFit {
    pub axes: [[f64; 3]; 3],
    pub cascades: Vec<Cascade>,
    pub settings: ShadowSettings,
    pub key: KeyLight,
    /// Whether each cascade is drawn this frame; `false` where the frame
    /// reads the layer its device still holds ([`Self::keep_held`]).
    pub drawn: [bool; MAX_CASCADES],
    /// **How far towards the light the cockpit interior reads the map**
    /// (G7), world units; 0 for not at all. The interior is inside the
    /// player's own body, which casts into the map, so it reads the map at
    /// each of its points moved this far along the light: the same texel
    /// (a move along the light changes only the depth), nearer the light
    /// than every part of the body, so only what stands farther towards the
    /// light than the body reaches can shadow it. The client sets it
    /// (`modern_shadows`); [`ShadowTerms::lift`] carries it to the shader.
    pub cockpit_lift: f32,
    /// **The frame's blast casting its own shadow**, if any
    /// ([`BlastShadow`]): set by the client after the fit, read by every
    /// view's terms.
    pub blast: Option<BlastShadow>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let length = dot(a, a).sqrt();
    if length > 0.0 {
        a.map(|c| c / length)
    } else {
        a
    }
}

fn wide(v: Vec3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

/// **The light's axes**: right, up and the way it travels, fixed for a
/// mission by its key light alone (never by the eye), so the map's texel
/// grid is the world's.
#[must_use]
pub fn light_axes(travel: Vec3) -> [[f64; 3]; 3] {
    let forward = unit(wide(travel));
    let hint = if forward[1].abs() > 0.99 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = unit(cross(forward, hint));
    let up = cross(right, forward);
    [right, up, forward]
}

/// **The depths that split the cone**: `cascades + 1` of them from `near`
/// to `distance`, the practical split's blend of the even and logarithmic
/// splits by `split`.
#[must_use]
pub fn splits(settings: &ShadowSettings) -> Vec<f64> {
    let n = settings.cascades.clamp(1, MAX_CASCADES);
    let near = f64::from(settings.near.max(1.0));
    let far = f64::from(settings.distance).max(near * 2.0);
    let blend = f64::from(settings.split.clamp(0.0, 1.0));
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let even = near + (far - near) * t;
            let log = near * (far / near).powf(t);
            blend * log + (1.0 - blend) * even
        })
        .collect()
}

/// **The sphere about a slice of the cone** between depths `a` and `b`: its
/// centre's depth along the axis and its radius. The corners at depth `z`
/// stand `z × sqrt(1/k_side² + 1/k_up²)` off the axis; the centre that
/// leaves the near and far corners equally far is at `(a + b)(1 + k²)/2`,
/// held to `b`.
#[must_use]
pub fn slice_sphere(cone: &ViewCone, a: f64, b: f64) -> (f64, f64) {
    let ks = f64::from(cone.k_side).max(1e-6);
    let ku = f64::from(cone.k_up).max(1e-6);
    let spread = 1.0 / (ks * ks) + 1.0 / (ku * ku);
    let centre = ((a + b) * (1.0 + spread) / 2.0).min(b);
    let radius = ((centre - a) * (centre - a) + a * a * spread)
        .max((b - centre) * (b - centre) + b * b * spread)
        .sqrt();
    (centre, radius)
}

/// A radius rounded up to a sixteenth of its power of two, so a cone that
/// changes a little does not change the texels.
#[must_use]
pub fn rounded_radius(radius: f64) -> f64 {
    if radius <= 0.0 {
        return 1.0;
    }
    let step = 2f64.powf(radius.log2().floor() - 4.0);
    (radius / step).ceil() * step
}

impl ShadowFit {
    /// **Fit the map** to the cone from the frame's `eye` (in `f64`), for
    /// `key`, by `settings`. Under [`FitShape::Eye`] (the default) the cone
    /// is not read: the fit is the eye's alone.
    #[must_use]
    pub fn new(settings: ShadowSettings, key: KeyLight, eye: [f64; 3], cone: &ViewCone) -> Self {
        let axes = light_axes(key.travel);
        let forward = unit(wide(cone.forward));
        let depths = splits(&settings);
        let size = f64::from(settings.size.max(16));
        let cascades = depths
            .windows(2)
            .map(|pair| {
                let (along, radius) = match settings.shape {
                    FitShape::Eye => (0.0, pair[1]),
                    FitShape::View => slice_sphere(cone, pair[0], pair[1]),
                };
                let radius = rounded_radius(radius);
                let centre: [f64; 3] = std::array::from_fn(|i| eye[i] + forward[i] * along);
                // **Snapped across the light** to whole texels from the
                // world's origin.
                let texel = 2.0 * radius / size;
                let mut snapped = centre;
                for axis in &axes[..2] {
                    let at = dot(centre, *axis);
                    let moved = (at / texel).round() * texel - at;
                    for (c, a) in snapped.iter_mut().zip(axis) {
                        *c += a * moved;
                    }
                }
                Cascade {
                    centre: snapped,
                    radius,
                    near: pair[0],
                    far: pair[1],
                }
            })
            .collect();
        Self {
            axes,
            cascades,
            settings,
            key,
            drawn: [true; MAX_CASCADES],
            cockpit_lift: 0.0,
            blast: None,
        }
    }

    /// **Read the last cascade from the layer its device still holds**
    /// rather than draw it again (N19), where [`ShadowSettings::refresh`]
    /// allows: the layer was drawn along these light axes fewer than
    /// `refresh` frames ago, for a cascade of the same radius whose centre
    /// stands within a 32nd of that radius of this frame's. The fit then
    /// takes the held cascade, so its terms read the layer where it was
    /// drawn (a world point is where the layer put it), and marks it not
    /// drawn. Only the last cascade, never the first, and never with one
    /// cascade: the near cascades, where a moving Mech's shadow is read
    /// closely, are drawn every frame; in the last, past 153 m, a caster's
    /// move between two frames is a few pixels at most. Returns whether the
    /// held layer is kept.
    pub fn keep_held(&mut self, i: usize, held: Option<HeldLayer>) -> bool {
        let n = self.cascades.len();
        if self.settings.refresh <= 1 || n < 2 || i + 1 != n {
            return false;
        }
        self.hold(i, held)
    }

    /// **Read the middle cascade from its held layer too** (the Mali lane's
    /// third session; the client's `MERCS_SHADOW_HOLD_MIDDLE`): as
    /// [`Self::keep_held`] takes the last, by the same tests, for the
    /// cascade before the last (never the first, so with three cascades or
    /// more), and only on a frame the last is drawn: the two take turns, so
    /// each is drawn every other frame and one of them every frame. On the
    /// owner's phone the city's props took the middle cascade (48 to 153 m,
    /// 15 cm texels) from 0.2 ms to 0.8; a Mech walking there moves about
    /// two of its texels a frame at 60 frames a second. Call it after
    /// [`Self::keep_held`].
    pub fn keep_held_middle(&mut self, held: Option<HeldLayer>) -> bool {
        let n = self.cascades.len();
        if self.settings.refresh <= 1 || n < 3 || !self.drawn[n - 1] {
            return false;
        }
        self.hold(n - 2, held)
    }

    /// The held layer taken for cascade `i` where it still fits (see
    /// [`Self::keep_held`]).
    fn hold(&mut self, i: usize, held: Option<HeldLayer>) -> bool {
        let Some(held) = held else {
            return false;
        };
        let fresh = self.cascades[i];
        let apart = (0..3)
            .map(|k| (held.cascade.centre[k] - fresh.centre[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        if held.axes != self.axes
            || held.cascade.radius != fresh.radius
            || held.age >= self.settings.refresh
            || apart > fresh.radius / 32.0
        {
            return false;
        }
        self.cascades[i] = held.cascade;
        self.drawn[i] = false;
        true
    }

    /// The world units one texel of cascade `i` spans.
    #[must_use]
    pub fn texel(&self, i: usize) -> f32 {
        let size = f64::from(self.settings.size.max(16));
        self.cascades
            .get(i)
            .map_or(0.0, |c| (2.0 * c.radius / size) as f32)
    }

    /// The length of cascade `i`'s box along the light: its sphere's
    /// diameter and the reach towards the light.
    #[must_use]
    pub fn depth(&self, i: usize) -> f64 {
        self.cascades.get(i).map_or(1.0, |c| {
            2.0 * c.radius + f64::from(self.settings.reach.max(0.0))
        })
    }

    /// **Where cascade `i`'s box starts**, its face on the light's side:
    /// the sphere's centre moved back towards the light by its radius and
    /// the reach. World coordinates.
    #[must_use]
    pub fn box_origin(&self, i: usize) -> [f64; 3] {
        let Some(c) = self.cascades.get(i) else {
            return [0.0; 3];
        };
        let back = c.radius + f64::from(self.settings.reach.max(0.0));
        std::array::from_fn(|k| c.centre[k] - self.axes[2][k] * back)
    }

    /// **Cascade `i`'s view-projection about `eye`**: the light's view from
    /// its box's origin and its orthographic box, depth into `-1..1` as
    /// [`Mat4::orthographic`] maps it, for a point given less `eye`. Made in
    /// `f64`; only the eye's small offset from the box reaches the `f32`s.
    #[must_use]
    pub fn view_projection(&self, i: usize, eye: [f64; 3]) -> Mat4 {
        let Some(c) = self.cascades.get(i) else {
            return Mat4::IDENTITY;
        };
        let origin = self.box_origin(i);
        let at: [f64; 3] = std::array::from_fn(|k| origin[k] - eye[k]);
        let [right, up, forward] = self.axes;
        let depth = self.depth(i);
        let r = c.radius;
        // The view: rows right, up and back (the camera looks down its −Z,
        // which is the way the light travels), less the origin.
        let rows = [right, up, [-forward[0], -forward[1], -forward[2]]];
        let mut m = [0.0f64; 16];
        let scale = [1.0 / r, 1.0 / r, -2.0 / depth];
        let shift = [0.0, 0.0, -1.0];
        for (row, (axis, s)) in rows.iter().zip(scale).enumerate() {
            for k in 0..3 {
                m[row * 4 + k] = axis[k] * s;
            }
            m[row * 4 + 3] = -dot(*axis, at) * s + shift[row];
        }
        m[15] = 1.0;
        Mat4(m.map(|v| v as f32))
    }

    /// **The terms a view's receivers read**, for a view whose eye is
    /// `eye`: each cascade's matrix about it into the device's depth.
    #[must_use]
    pub fn terms(&self, eye: [f64; 3]) -> ShadowTerms {
        let mut cascades = [[0.0f32; 16]; MAX_CASCADES];
        let mut texel = [0.0f32; MAX_CASCADES];
        for (i, slot) in cascades.iter_mut().enumerate().take(self.cascades.len()) {
            *slot = device_clip(self.view_projection(i, eye));
            texel[i] = self.texel(i);
        }
        let mut blast = [[0.0f32; 16]; BLAST_FACES];
        let mut blast_centre = [0.0f32; 4];
        let mut blast_light = [0.0f32; 4];
        if let Some(b) = self.blast {
            #[allow(clippy::cast_possible_truncation)]
            {
                blast_light = [b.colour[0], b.colour[1], b.colour[2], b.reach as f32];
            }
            for (k, slot) in blast.iter_mut().enumerate() {
                *slot = device_clip(b.face(k, eye));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            {
                blast_centre = [
                    (b.centre[0] - eye[0]) as f32,
                    (b.centre[1] - eye[1]) as f32,
                    (b.centre[2] - eye[2]) as f32,
                    b.layer as f32 + 1.0,
                ];
            }
        }
        ShadowTerms {
            blast,
            blast_centre,
            blast_light,
            cascades,
            count: self.cascades.len().min(MAX_CASCADES) as u32,
            texel,
            softness: self.settings.softness,
            fade: [
                self.settings.distance * (1.0 - FADE_SHARE),
                self.settings.distance,
            ],
            key: self.key,
            lift: self.cockpit_lift,
        }
    }
}

/// **A GL-style projection into the device's clip space**, depth into
/// `0..1`, column-major for WGSL: what a pass with the depth range `(0, 1)`
/// draws with (the client's `hardware::remade::clip_matrix`, whose
/// arithmetic this is for that range), so the map a caster writes and the
/// depth a receiver compares are the same function of a point.
#[must_use]
pub fn device_clip(m: Mat4) -> [f32; 16] {
    let m = m.0;
    let mut rows = [[0.0f32; 4]; 4];
    for (row, out) in rows.iter_mut().enumerate() {
        out.copy_from_slice(&m[row * 4..row * 4 + 4]);
    }
    let (z, w) = (rows[2], rows[3]);
    for column in 0..4 {
        rows[2][column] = 0.5 * z[column] + 0.5 * w[column];
    }
    std::array::from_fn(|i| rows[i % 4][i / 4])
}

/// **What one view's receivers read** (the WGSL `ShadowTerms`): each
/// cascade's matrix about the view's eye, how many there are, each one's
/// texel in world units, the filter's radius, where the shadows fade out
/// (from the view's eye), the key light, and how far towards the light the
/// cockpit interior reads the map ([`ShadowFit::cockpit_lift`]; 0 for not
/// at all), which no other receiver reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowTerms {
    /// The blast's cube's faces about the view's eye into the device's
    /// depth ([`BlastShadow::face`]), and its centre about the eye with `w`
    /// its layer plus one (0: no blast).
    pub blast: [[f32; 16]; BLAST_FACES],
    pub blast_centre: [f32; 4],
    /// Its light's colour, and its reach, world units.
    pub blast_light: [f32; 4],
    pub cascades: [[f32; 16]; MAX_CASCADES],
    pub count: u32,
    pub texel: [f32; MAX_CASCADES],
    pub softness: f32,
    pub fade: [f32; 2],
    pub key: KeyLight,
    pub lift: f32,
}

impl ShadowTerms {
    /// **As the shaders' `ShadowTerms` reads them**: the matrices, then
    /// `texel`, then `params` (the count, the filter's radius, the fade's
    /// start and end), then `key` (the way the light travels; `w` 1 for the
    /// `|n · l|` law), `key_colour` (`w` 1, live), `ambient` (`w` the
    /// cockpit's lift), `fill` (the way it travels) and `fill_colour` (`w`
    /// 1 where the blast's cube is read by one comparison).
    #[must_use]
    pub fn floats(&self) -> [f32; TERMS_FLOATS] {
        let mut out = [0.0f32; TERMS_FLOATS];
        for (i, m) in self.cascades.iter().enumerate() {
            out[i * 16..i * 16 + 16].copy_from_slice(m);
        }
        let at = 16 * MAX_CASCADES;
        out[at..at + 4].copy_from_slice(&self.texel);
        out[at + 4..at + 8].copy_from_slice(&[
            self.count as f32,
            self.softness,
            self.fade[0],
            self.fade[1],
        ]);
        let t = self.key.travel.normalised();
        out[at + 8..at + 12].copy_from_slice(&[
            t.x,
            t.y,
            t.z,
            f32::from(u8::from(self.key.abs_law)),
        ]);
        out[at + 12..at + 15].copy_from_slice(&self.key.colour);
        out[at + 15] = 1.0;
        out[at + 16..at + 19].copy_from_slice(&self.key.ambient);
        out[at + 19] = self.lift;
        let f = self.key.fill_travel.normalised();
        out[at + 20..at + 23].copy_from_slice(&[f.x, f.y, f.z]);
        out[at + 24..at + 27].copy_from_slice(&self.key.fill_colour);
        let at = at + 28;
        for (k, m) in self.blast.iter().enumerate() {
            out[at + k * 16..at + k * 16 + 16].copy_from_slice(m);
        }
        out[at + 16 * BLAST_FACES..at + 16 * BLAST_FACES + 4].copy_from_slice(&self.blast_centre);
        out[at + 16 * BLAST_FACES + 4..at + 16 * BLAST_FACES + 8]
            .copy_from_slice(&self.blast_light);
        out
    }

    /// **No shadows**: every float zero, which a receiver reads as a count
    /// of none and draws exactly as it did before.
    pub const OFF: [f32; TERMS_FLOATS] = [0.0; TERMS_FLOATS];
}

/// The floats a frame block carries for `terms`: theirs, or
/// [`ShadowTerms::OFF`].
#[must_use]
pub fn floats_of(terms: Option<&ShadowTerms>) -> [f32; TERMS_FLOATS] {
    terms.map_or(ShadowTerms::OFF, ShadowTerms::floats)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A blast's cube and its receivers agree**: a point about a blast far
    /// from the origin, through the face [`BlastShadow::face_of`] picks for
    /// it, about any eye, lands inside that face's quarter turn (within
    /// [`BLAST_SPREAD`] of its middle) and between its depths, as
    /// [`device_clip`] takes it.
    #[test]
    fn a_blast_point_lands_in_the_face_it_falls_in() {
        let centre = [164_000.0, 900.0, -82_000.0];
        let blast = BlastShadow {
            centre,
            reach: 1_500.0,
            layer: 3,
            colour: [1.0; 3],
        };
        let eye = [163_200.0, 1_400.0, -81_500.0];
        let mut seen = [false; BLAST_FACES];
        for i in 0..400u32 {
            let t = f64::from(i);
            let d = [
                (t * 0.37).sin() * 1_200.0,
                (t * 0.61).cos() * 1_100.0,
                (t * 0.23).sin() * (t * 0.11).cos() * 1_300.0,
            ];
            if d.iter().map(|v| v * v).sum::<f64>().sqrt() < 2.0 * BLAST_NEAR {
                continue;
            }
            let k = BlastShadow::face_of(d);
            seen[k] = true;
            let m = device_clip(blast.face(k, eye));
            let p: [f64; 3] = std::array::from_fn(|a| centre[a] + d[a] - eye[a]);
            let row = |r: usize| -> f64 {
                (0..3).map(|c| f64::from(m[c * 4 + r]) * p[c]).sum::<f64>() + f64::from(m[12 + r])
            };
            let w = row(3);
            assert!(w > 0.0, "{d:?}: behind face {k}");
            let (x, y, z) = (row(0) / w, row(1) / w, row(2) / w);
            assert!(
                x.abs() <= BLAST_SPREAD + 1e-3 && y.abs() <= BLAST_SPREAD + 1e-3,
                "{d:?} face {k}: {x} {y}"
            );
            assert!(z > 0.0 && z < 1.0, "{d:?} face {k}: depth {z}");
        }
        assert!(seen.iter().all(|&s| s), "{seen:?}");
    }

    /// **A sphere a face turns away draws nothing in it** (ADR 0148): no
    /// point of any sphere [`BlastShadow::face_reaches`] refuses falls in
    /// that face's clip volume; and the test does refuse some, so the cube
    /// draws less.
    #[test]
    fn a_sphere_a_face_turns_away_has_no_point_in_it() {
        let blast = BlastShadow {
            centre: [5.0e5, 1.2e3, -3.0e5],
            reach: 4_000.0,
            layer: 3,
            colour: [1.0; 3],
        };
        let eye = [5.0e5 - 900.0, 1.0e3, -3.0e5 + 700.0];
        let mut refused = 0;
        for i in 0..300u32 {
            let t = f64::from(i);
            let centre = [
                blast.centre[0] + (t * 0.37).sin() * 5_000.0,
                blast.centre[1] + (t * 0.61).cos() * 3_000.0,
                blast.centre[2] + (t * 0.23).sin() * (t * 0.11).cos() * 5_000.0,
            ];
            let radius = 100.0 + (t * 0.71).sin().abs() * 1_200.0;
            for k in 0..BLAST_FACES {
                if blast.face_reaches(k, centre, radius) {
                    continue;
                }
                refused += 1;
                let m = device_clip(blast.face(k, eye));
                // The sphere's points, its centre and a shell about it.
                for j in 0..400u32 {
                    let u = f64::from(j);
                    let (a, b) = ((u * 0.618_034).fract(), (u + 0.5) / 400.0);
                    let (theta, z) = (a * std::f64::consts::TAU, 1.0 - 2.0 * b);
                    let ring = (1.0 - z * z).max(0.0).sqrt();
                    let scale = if j == 0 {
                        0.0
                    } else {
                        radius * (0.5 + 0.5 * (u * 0.37).fract())
                    };
                    let p: [f64; 3] = [
                        centre[0] + scale * ring * theta.cos() - eye[0],
                        centre[1] + scale * z - eye[1],
                        centre[2] + scale * ring * theta.sin() - eye[2],
                    ];
                    let row = |r: usize| -> f64 {
                        (0..3).map(|c| f64::from(m[c * 4 + r]) * p[c]).sum::<f64>()
                            + f64::from(m[12 + r])
                    };
                    let w = row(3);
                    let inside = w > 0.0
                        && row(0).abs() <= w
                        && row(1).abs() <= w
                        && (0.0..=w).contains(&row(2));
                    assert!(
                        !inside,
                        "face {k} refused {centre:?} r {radius}, but holds {p:?}"
                    );
                }
            }
        }
        assert!(refused > 300, "{refused} refusals");
    }

    fn key() -> KeyLight {
        KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.0).normalised(),
            colour: [1.0, 1.0, 0.8],
            abs_law: false,
            ambient: [0.2, 0.2, 0.1],
            fill_travel: Vec3::new(1.0, 1.0, 0.0).normalised(),
            fill_colour: [0.4, 0.4, 0.2],
        }
    }

    fn cone() -> ViewCone {
        ViewCone {
            forward: Vec3::new(0.0, -0.2, -1.0).normalised(),
            k_side: 1.0,
            k_up: 1.7,
        }
    }

    fn apply(m: [f32; 16], p: [f64; 3]) -> [f64; 4] {
        // Column-major: element (row, column) at column * 4 + row.
        std::array::from_fn(|row| {
            (0..4)
                .map(|column| {
                    let v = if column < 3 { p[column] } else { 1.0 };
                    f64::from(m[column * 4 + row]) * v
                })
                .sum()
        })
    }

    /// **The splits run from the near depth to the distance**, rising, and
    /// a split of 0 is even.
    #[test]
    fn the_splits_rise_from_the_near_to_the_distance() {
        let settings = ShadowSettings::default();
        let depths = splits(&settings);
        assert_eq!(depths.len(), settings.cascades + 1);
        assert!((depths[0] - f64::from(settings.near)).abs() < 1e-6);
        assert!((depths[settings.cascades] - f64::from(settings.distance)).abs() < 1e-3);
        assert!(depths.windows(2).all(|w| w[1] > w[0]));
        let even = splits(&ShadowSettings {
            split: 0.0,
            cascades: 2,
            near: 0.0,
            distance: 100.0,
            ..settings
        });
        assert!((even[1] - (1.0 + 99.0 / 2.0)).abs() < 1e-9, "{even:?}");
    }

    /// **A slice's sphere holds its eight corners**, and no smaller sphere
    /// on the axis would: its near or its far corners lie on it.
    #[test]
    fn a_slices_sphere_holds_its_corners() {
        let c = cone();
        for (a, b) in [(100.0, 2_000.0), (2_000.0, 20_000.0), (20_000.0, 80_000.0)] {
            let (t, r) = slice_sphere(&c, a, b);
            let spread = 1.0 / f64::from(c.k_side).powi(2) + 1.0 / f64::from(c.k_up).powi(2);
            for z in [a, b] {
                let d = ((t - z) * (t - z) + z * z * spread).sqrt();
                assert!(d <= r + 1e-6, "corner at {z}: {d} > {r}");
            }
            let near = ((t - a) * (t - a) + a * a * spread).sqrt();
            let far = ((t - b) * (t - b) + b * b * spread).sqrt();
            assert!((near.max(far) - r).abs() < 1e-6);
        }
    }

    /// **A world point lands on the same texel as the eye moves** (the
    /// snapping), and every point of the cone's slice lands inside its
    /// cascade.
    #[test]
    fn the_map_does_not_swim_as_the_eye_moves() {
        let settings = ShadowSettings::default();
        let point = [164_677.25, 1_250.5, -98_003.75];
        let mut seen: Option<[f64; 2]> = None;
        for step in 0..40 {
            let eye = [
                point[0] + 300.0 + f64::from(step) * 3.7,
                point[1] + 900.0,
                point[2] + 2_000.0 - f64::from(step) * 1.3,
            ];
            let fit = ShadowFit::new(settings, key(), eye, &cone());
            let size = f64::from(settings.size);
            let terms = fit.terms(eye);
            let rel = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
            let q = apply(terms.cascades[0], rel);
            // The point's place in texels, less a whole number of texels:
            // the texel grid's phase, which must not move.
            let texels = [(q[0] + 1.0) * 0.5 * size, (1.0 - q[1]) * 0.5 * size];
            let phase = texels.map(|t| t - t.floor());
            if let Some(before) = seen {
                for (a, b) in phase.iter().zip(before) {
                    let d = (a - b).abs().min(1.0 - (a - b).abs());
                    assert!(d < 2e-3, "the grid moved by {d} texels at step {step}");
                }
            }
            seen = Some(phase);
        }
    }

    /// **Every point of a slice falls inside its cascade's box**, depth
    /// included, about any eye, under N18's fit about the view's cone.
    #[test]
    fn a_slice_falls_inside_its_cascade() {
        let settings = ShadowSettings {
            shape: FitShape::View,
            ..ShadowSettings::default()
        };
        let eye = [-12_345.0, 3_000.0, 250_000.0];
        let c = cone();
        let fit = ShadowFit::new(settings, key(), eye, &c);
        let terms = fit.terms(eye);
        let forward = unit(wide(c.forward));
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        for (i, cascade) in fit.cascades.iter().enumerate() {
            for z in [cascade.near, cascade.far] {
                for (sx, sy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                    let x = sx * z / f64::from(c.k_side);
                    let y = sy * z / f64::from(c.k_up);
                    let p: [f64; 3] =
                        std::array::from_fn(|k| forward[k] * z + right[k] * x + up[k] * y);
                    let q = apply(terms.cascades[i], p);
                    assert!(
                        q[0].abs() <= 1.0 + 1e-4 && q[1].abs() <= 1.0 + 1e-4,
                        "{q:?}"
                    );
                    assert!((0.0..=1.0).contains(&q[2]), "depth {q:?}");
                }
            }
        }
    }

    /// The cascade a receiver reads `p` (about `eye`) from, as
    /// `shadow_receive.wgsl`'s `shadow_visibility` picks it: the first whose
    /// box holds it inside the filter's margin; with the point's place in
    /// that cascade.
    fn read_from(terms: &ShadowTerms, size: u32, p: [f64; 3]) -> Option<(usize, [f64; 3])> {
        let margin = 1.0 - 2.0 * (f64::from(terms.softness.max(0.25)) + 1.5) / f64::from(size);
        (0..terms.count as usize).find_map(|c| {
            let q = apply(terms.cascades[c], p);
            let edge = q[0].abs().max(q[1].abs()) / margin;
            (edge < 1.0 && q[2] > 0.0 && q[2] < 1.0).then_some((c, [q[0], q[1], q[2]]))
        })
    }

    /// **Every point nearer the eye than a cascade's far split falls inside
    /// its box**, in every direction, about the eye (N19).
    #[test]
    fn about_the_eye_a_cascade_holds_every_point_nearer_than_its_split() {
        let settings = ShadowSettings::default();
        let eye = [-12_345.0, 3_000.0, 250_000.0];
        let fit = ShadowFit::new(settings, key(), eye, &cone());
        let terms = fit.terms(eye);
        for (i, cascade) in fit.cascades.iter().enumerate() {
            for step in 0..64 {
                let turn = f64::from(step) * std::f64::consts::TAU / 64.0;
                for rise in [-1.2f64, -0.5, 0.0, 0.5, 1.2] {
                    let d = [rise.cos() * turn.sin(), rise.sin(), rise.cos() * turn.cos()];
                    let p = d.map(|c| c * cascade.far * 0.999);
                    let q = apply(terms.cascades[i], p);
                    assert!(
                        q[0].abs() <= 1.0 && q[1].abs() <= 1.0 && (0.0..=1.0).contains(&q[2]),
                        "cascade {i}: {q:?}"
                    );
                }
            }
        }
    }

    /// **The regression for the owner's popping shadows** (N19): as the
    /// view turns in yaw and pitch about a still eye (a headset's cone and
    /// the desktop's), a fixed world point is read from the same cascade at
    /// the same place, so its shadow cannot change; the fit itself is the
    /// same to the bit. The control: fitted about the view's cone (N18),
    /// the same point moves between cascades as the view turns.
    #[test]
    fn a_turned_view_moves_no_world_points_shadow() {
        let eye = [164_677.25, 1_250.5, -98_003.75];
        // Points on the ground 30, 80, 140, 300 and 600 m from the eye.
        let points: Vec<[f64; 3]> = [3_000.0, 8_000.0, 14_000.0, 30_000.0, 60_000.0]
            .iter()
            .enumerate()
            .map(|(k, &d)| {
                let a = 0.7 + k as f64 * 1.3;
                [a.sin() * d, -1_250.0, a.cos() * d]
            })
            .collect();
        let cones = |k_side: f32, k_up: f32| {
            let mut out = Vec::new();
            for yaw in (0..360).step_by(15) {
                for pitch in [-60.0f32, -25.0, 0.0, 25.0] {
                    let (y, p) = ((yaw as f32).to_radians(), pitch.to_radians());
                    out.push(ViewCone {
                        forward: Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()),
                        k_side,
                        k_up,
                    });
                }
            }
            out
        };
        // A headset's two eyes about 50 degrees off the axis, and the
        // desktop's.
        for (k_side, k_up) in [(0.839, 0.839), (0.974, 1.732)] {
            let settings = ShadowSettings::default();
            let first = ShadowFit::new(settings, key(), eye, &cones(k_side, k_up)[0]);
            let read = |fit: &ShadowFit| -> Vec<Option<(usize, [f64; 3])>> {
                let terms = fit.terms(eye);
                points
                    .iter()
                    .map(|p| read_from(&terms, settings.size, *p))
                    .collect()
            };
            let held = read(&first);
            assert!(held.iter().all(Option::is_some), "{held:?}");
            for cone in cones(k_side, k_up) {
                let fit = ShadowFit::new(settings, key(), eye, &cone);
                assert_eq!(fit, first, "the fit moved with the view {cone:?}");
                assert_eq!(read(&fit), held, "a point's shadow moved with {cone:?}");
            }
            // The control: N18's fit about the view's cone.
            let view = ShadowSettings {
                shape: FitShape::View,
                ..settings
            };
            let mut cascades_seen = std::collections::BTreeSet::new();
            for cone in cones(k_side, k_up) {
                let terms = ShadowFit::new(view, key(), eye, &cone).terms(eye);
                if let Some((c, _)) = read_from(&terms, view.size, points[1]) {
                    cascades_seen.insert(c);
                }
            }
            assert!(
                cascades_seen.len() > 1,
                "the control: 80 m away, N18's fit reads the point from {cascades_seen:?}"
            );
        }
    }

    /// **The last cascade is read from its held layer every other frame**
    /// (N19), and only where the layer is fresh enough, along the same
    /// light, of the same size and nearly in place; never a near cascade.
    #[test]
    fn the_last_cascade_is_held_a_frame_and_no_longer() {
        let eye = [10_000.0, 500.0, -20_000.0];
        let settings = ShadowSettings {
            refresh: 2,
            ..ShadowSettings::default()
        };
        let first = ShadowFit::new(settings, key(), eye, &cone());
        let last = first.cascades.len() - 1;
        let held = |age: u32, fit: &ShadowFit, i: usize| HeldLayer {
            cascade: fit.cascades[i],
            axes: fit.axes,
            age,
        };
        // The eye a metre on: the fresh last cascade moved a texel or so.
        let on = [eye[0] + 100.0, eye[1], eye[2]];
        let mut next = ShadowFit::new(settings, key(), on, &cone());
        assert!(next.keep_held(last, Some(held(1, &first, last))));
        assert_eq!(next.cascades[last], first.cascades[last]);
        assert_eq!(next.drawn, [true, true, false, true]);
        let terms = next.terms(on);
        assert_eq!(
            terms.cascades[last],
            device_clip(first.view_projection(last, on)),
            "the terms read the layer where it was drawn"
        );
        let refused =
            |held: Option<HeldLayer>, i: usize, settings: ShadowSettings, at: [f64; 3]| {
                let mut fit = ShadowFit::new(settings, key(), at, &cone());
                let kept = fit.keep_held(i, held);
                assert_eq!(fit.drawn, [true; MAX_CASCADES]);
                !kept
            };
        assert!(
            refused(Some(held(2, &first, last)), last, settings, on),
            "two frames old"
        );
        assert!(
            refused(Some(held(0, &first, 0)), 0, settings, on),
            "a near cascade"
        );
        assert!(refused(None, last, settings, on), "nothing held");
        let every = ShadowSettings {
            refresh: 1,
            ..settings
        };
        assert!(
            refused(Some(held(1, &first, last)), last, every, on),
            "refreshed every frame"
        );
        let far = [eye[0] + first.cascades[last].radius / 16.0, eye[1], eye[2]];
        assert!(
            refused(Some(held(1, &first, last)), last, settings, far),
            "moved too far"
        );
        let mut turned = held(1, &first, last);
        turned.axes[2][0] += 1e-9;
        assert!(refused(Some(turned), last, settings, on), "another light");
    }

    /// **The middle cascade takes turns with the last** (the Mali lane's
    /// third session): held only on a frame the last is drawn, by the same
    /// tests, so one of the two is drawn every frame; never the first.
    #[test]
    fn the_middle_cascade_is_held_only_while_the_last_is_drawn() {
        let eye = [10_000.0, 500.0, -20_000.0];
        let settings = ShadowSettings {
            refresh: 2,
            ..ShadowSettings::default()
        };
        let first = ShadowFit::new(settings, key(), eye, &cone());
        let n = first.cascades.len();
        assert!(n >= 3, "{n} cascades");
        let (middle, last) = (n - 2, n - 1);
        let held = |age: u32, i: usize| HeldLayer {
            cascade: first.cascades[i],
            axes: first.axes,
            age,
        };
        let on = [eye[0] + 100.0, eye[1], eye[2]];
        // The last held this frame: the middle is drawn.
        let mut fit = ShadowFit::new(settings, key(), on, &cone());
        assert!(fit.keep_held(last, Some(held(1, last))));
        assert!(!fit.keep_held_middle(Some(held(1, middle))));
        assert!(fit.drawn[middle] && !fit.drawn[last]);
        // The last too old, so drawn: the middle is held.
        let mut fit = ShadowFit::new(settings, key(), on, &cone());
        assert!(!fit.keep_held(last, Some(held(2, last))));
        assert!(fit.keep_held_middle(Some(held(1, middle))));
        assert!(!fit.drawn[middle] && fit.drawn[last] && fit.drawn[0]);
        assert_eq!(fit.cascades[middle], first.cascades[middle]);
        // Its own layer too old, or every frame refreshed: drawn.
        let mut fit = ShadowFit::new(settings, key(), on, &cone());
        assert!(!fit.keep_held_middle(Some(held(2, middle))));
        let every = ShadowSettings {
            refresh: 1,
            ..settings
        };
        let mut fit = ShadowFit::new(every, key(), on, &cone());
        assert!(!fit.keep_held_middle(Some(held(1, middle))));
        assert_eq!(fit.drawn, [true; MAX_CASCADES]);
    }

    /// **A caster nearer the light writes a smaller depth** than the
    /// ground it shadows, and the box reaches past the sphere towards it.
    #[test]
    fn nearer_the_light_is_shallower() {
        let settings = ShadowSettings::default();
        let eye = [0.0, 1_000.0, 0.0];
        let fit = ShadowFit::new(settings, key(), eye, &cone());
        let terms = fit.terms(eye);
        let ground = [0.0, -1_000.0, -3_000.0];
        let travel = wide(key().travel.normalised());
        let lifted: [f64; 3] = std::array::from_fn(|k| ground[k] - travel[k] * 5_000.0);
        let a = apply(terms.cascades[0], ground);
        let b = apply(terms.cascades[0], lifted);
        assert!(b[2] < a[2], "{b:?} against {a:?}");
        assert!((b[0] - a[0]).abs() < 1e-4 && (b[1] - a[1]).abs() < 1e-4);
    }

    /// **No shadows reads as none**: the count lane is zero.
    #[test]
    fn the_terms_are_laid_out_as_the_shader_reads_them() {
        let settings = ShadowSettings::default();
        let eye = [0.0; 3];
        let terms = ShadowFit::new(settings, key(), eye, &cone()).terms(eye);
        let floats = terms.floats();
        assert_eq!(floats.len(), TERMS_FLOATS);
        assert_eq!(floats[16 * MAX_CASCADES + 4], settings.cascades as f32);
        assert_eq!(floats[16 * MAX_CASCADES + 15], 1.0);
        assert_eq!(floats[16 * MAX_CASCADES + 24], 0.4);
        assert_eq!(floats_of(None)[16 * MAX_CASCADES + 4], 0.0);
        // The cockpit's lift (G7) in the ambient's fourth lane: none unless
        // the client sets it.
        assert_eq!(floats[16 * MAX_CASCADES + 19], 0.0);
        let mut fit = ShadowFit::new(settings, key(), eye, &cone());
        fit.cockpit_lift = 650.0;
        assert_eq!(fit.terms(eye).floats()[16 * MAX_CASCADES + 19], 650.0);
        // The fill colour's fourth lane is unread, with a blast or without
        // (it named the simple cube until the row became off or on).
        assert_eq!(floats[16 * MAX_CASCADES + 27], 0.0);
        fit.blast = Some(BlastShadow {
            centre: [100.0, 50.0, -200.0],
            reach: 1_500.0,
            layer: settings.cascades as u32,
            colour: [1.0; 3],
        });
        let blast = fit.terms(eye).floats();
        assert_eq!(blast[16 * MAX_CASCADES + 27], 0.0);
        assert_eq!(blast[16 * MAX_CASCADES + 24], 0.4, "the fill's colour");
        // Four matrices and seven vec4s, as the shader's struct.
        assert_eq!(TERMS_BYTES, 784);
    }
}
