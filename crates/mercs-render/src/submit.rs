//! The submission stage: the engine's half of the renderer, written once
//! and run for both backends.
//!
//! Everything here is what the original's engine does before it hands a
//! device a vertex: the back-face test, the transform, the far test on
//! every corner, the near clip in clip space with the texel pair carried
//! inside each corner, the light term, the texel normalisation over the
//! clipped run, the fog byte from view depth, the sprite square from its
//! anchor and marker, the shadow's flatten, the glow's eight rim points,
//! the particle's size, and the perspective divide into screen pixels. What
//! comes out is a [`Submission`] per face: a convex fan of
//! [`DeviceVertex`] in a [`Mode`] with a [`DepthPolicy`], which a
//! [`Device`] clips to its rectangle, fans and fills. The laws in this
//! module are documented where they were recovered; see the type and
//! function documentation in [`crate::raster`], which this module reads as
//! its specification, and `docs/PLAN_GPU_PORT.md`, section 1.4.
//!
//! Every function takes the viewport's size for the pixel mapping and the
//! device it submits to; the counts a caller reads are in the
//! [`DrawStats`] it hands in, this stage counting what it rejects and the
//! device counting what it fills.

use crate::device::{
    DepthPolicy, Device, DeviceVertex, Mode, QuadRun, Submission, TextureHandle, VertexShading,
    intensity_fixed, winding_normal,
};
use crate::math::{Mat4, Vec3};
use crate::raster::{
    CLIP_PLANES, ClipCorner, DrawStats, EffectDepth, Face, GLOW_CENTRE_ALPHA, GroundGlow, Lighting,
    MAX_CORNERS, MAX_FACE_CORNERS, NEAR_PLANE, Particle, Reach, SHADOW_ALPHA, SHADOW_DEPTH_STEPS,
    SIDE_PLANES, SMOOTH_WIDTH, SPRITE_NEAR_FACE, Shadow, SmoothFace, Sprite, Triangle,
    casts_shadow, centre_of, clip_against, dynamic_term, intensity_at, near_distance,
    particle_size, sprite_corners, sprite_texels,
};
use crate::texture::{SkyAnimation, Texture};

/// A clip-space corner divided into a device vertex: pixels of a viewport
/// of `size`, depth `0..=1` with `0` at the near plane, the reciprocal W,
/// and the texel pair as it stands.
fn divide<const N: usize>(corner: ClipCorner<N>, size: (u32, u32)) -> (f32, f32, f32, f32) {
    let w = corner[3];
    let reciprocal_w = 1.0 / w;
    let x = (corner[0] * reciprocal_w * 0.5 + 0.5) * size.0 as f32;
    let y = (1.0 - (corner[1] * reciprocal_w * 0.5 + 0.5)) * size.1 as f32;
    let depth = corner[2] * reciprocal_w * 0.5 + 0.5;
    (x, y, depth, reciprocal_w)
}

/// The fog byte for a corner's view depth, or clear.
fn fog_byte(reach: &Reach, w: f32) -> u8 {
    reach.fog.map_or(255, |fog| fog.visibility_byte(w))
}

/// Set the device's fog colour from the reach, once per pass.
fn fog_colour(reach: &Reach) -> Option<[u8; 3]> {
    reach.fog.map(|fog| fog.colour)
}

/// **A face's light as [`Stage::faces`] computes it**: per channel, `0..=1`,
/// the flat term from the face's normal and the pass's light, plus the
/// point lights at the face's centre, clamped, then the damage appearance;
/// and the point lights' share alone. What the stage hands the device for a
/// textured face is [`intensity_fixed`] of the first.
///
/// For a caller that draws a face's surface by other means and must light
/// it as the stage would: the ground relief's terrain (stream G, G4) lights
/// a cell the relief leaves flat as the floor quad is lit.
#[must_use]
pub fn face_light(face: &Face, lighting: &Lighting) -> ([f32; 3], [f32; 3]) {
    let positions = face.live_positions();
    if positions.len() < 3 {
        return ([0.0; 3], [0.0; 3]);
    }
    let light = lighting.direction.normalised();
    let face_normal = face
        .normal()
        .unwrap_or_else(|| winding_normal(positions[0], positions[1], positions[2]));
    let normal = face_normal.normalised();
    let lambert = (-normal.dot(light)).abs();
    let dynamic = dynamic_term(lighting.dynamic, centre_of(positions), normal);
    let intensity = face_intensity(
        face,
        lighting,
        lambert,
        dynamic,
        normal,
        centre_of(positions),
    );
    (
        intensity.map(|channel| lighting.damage.applied(channel, face.damage_level)),
        dynamic,
    )
}

fn face_intensity(
    face: &Face,
    lighting: &Lighting,
    lambert: f32,
    dynamic: [f32; 3],
    normal: Vec3,
    position: Vec3,
) -> [f32; 3] {
    if let Some(scene) = lighting.scene.filter(|_| face.ground_light) {
        let fixed = scene.ground();
        std::array::from_fn(|i| (fixed[i] + dynamic[i]).clamp(0., 1.))
    } else {
        intensity_at(lighting, lambert, dynamic, normal, position)
    }
}

/// The pass's fog depth law, which the device evaluates per fragment.
fn fog_depth(reach: &Reach) -> Option<crate::device::FogDepth> {
    reach.fog.map(|fog| crate::device::FogDepth {
        distance: fog.distance,
        scale: fog.scale,
        curve: fog.curve,
    })
}

/// The submission stage over a device, holding the viewport size the
/// pixels are mapped into.
pub struct Stage<'d> {
    pub device: &'d mut dyn Device,
    pub size: (u32, u32),
    /// Whether the sprite, particle and ground-glow passes sort against the
    /// world or draw in front of all of it. A field rather than a parameter
    /// because it is a property of the run and not of a pass; see
    /// [`EffectDepth`].
    pub effects: EffectDepth,
    /// **The channels whose faces are drawn at their full colour whatever
    /// the light** (wave 5, stage 2, K6): the light, the point lights and
    /// the damage appearance leave them at full, and the fog still covers
    /// them. Empty by default, which lights every face as before. The client
    /// fills it with Classic's restored fire cards and billboard, which the
    /// 8-bit build paints in palette entries its light tables hold at every
    /// level. A property of the run, as [`Self::effects`] is.
    pub full_colour: Vec<u16>,
    /// **The palette a face's [`Face::palette_word`] is drawn from** (wave
    /// 5, E6): the mission's, the base its day clock holds. `None`, the
    /// default, draws every face from its albedo as before.
    pub palette: Option<[[u8; 3]; 256]>,
    /// **The images whose faces test the depth but do not write it** (ADR
    /// 0150), as indices into the slice [`Self::faces`] is given, but where
    /// a texel is at least [`Self::unwritten_floor`] opaque: a helicopter's
    /// rotor disc, a translucent layer whose clear and faint texels must
    /// leave what is drawn after it behind it seen, and whose blades hide
    /// it. Empty by default, which writes every face's depth as before. A
    /// property of the run, as [`Self::full_colour`] is.
    pub unwritten: Vec<usize>,
    /// **The texel alpha from which an [`Self::unwritten`] image's fragments
    /// still write the depth** (ADR 0150, [`DepthPolicy::write_floor`]): a
    /// rotor's near-opaque blades. `0` leaves every fragment of those images
    /// unwritten.
    pub unwritten_floor: u8,
}

/// **The texel alpha, out of 255, from which a rotor disc's texel writes the
/// depth** (ADR 0150, the client's `rotor::DiscDepth::Blades`, through
/// [`Stage::unwritten_floor`]): the blades and the hub, not the faint disc
/// or the blur trailing the blades. Chosen from the images: Enhanced's spun
/// blades in flight carry 217 along their chord and 235 at the hub, their
/// blur at most 192 at its head and the disc 44, and a stopped rotor's
/// blades are whole; Classic's flipbook frames (`A9HELE`, measured over
/// the nine bound on `bet1scn1`) hold every texel either clear or between
/// 230 and 254, so at their own size every drawn texel writes, as the 8-bit
/// build's key draws every texel that is not `0xFF`, and the floor trims
/// only the rim the bilinear filter softens about it.
pub const ROTOR_BLADE_FLOOR: u8 = 200;

/// How far an outline is drawn **in front of** the fill it outlines, in the
/// original's depth steps.
///
/// The original draws a face's fill and then its lines at the same corners,
/// and its less-or-equal compare lets the lines through. This rasteriser
/// draws each line as a quad half a pixel either side of the edge, whose
/// depth is interpolated at other points than the fill's, so a tie becomes a
/// fight along every edge. One step toward the camera settles it the way the
/// tie did; see `Face::depth_offset_steps` for the step.
const OUTLINE_DEPTH_STEPS: f32 = -1.0;

impl<'d> Stage<'d> {
    /// **The depth policy a lit face is drawn under**: [`DepthPolicy::FACE`]
    /// at the face's own offset, or, where its image is one the run leaves
    /// [`Self::unwritten`], tested and written only from
    /// [`Self::unwritten_floor`] (ADR 0150).
    fn face_depth(&self, face: &Face) -> DepthPolicy {
        let unwritten = face.image.is_some_and(|i| self.unwritten.contains(&i));
        DepthPolicy {
            offset_steps: face.depth_offset_steps,
            write: !unwritten || self.unwritten_floor > 0,
            write_floor: if unwritten { self.unwritten_floor } else { 0 },
            ..DepthPolicy::FACE
        }
    }

    pub fn new(device: &'d mut dyn Device, size: (u32, u32)) -> Self {
        Self {
            device,
            size,
            effects: EffectDepth::default(),
            full_colour: Vec::new(),
            palette: None,
            unwritten: Vec::new(),
            unwritten_floor: 0,
        }
    }

    /// One face's clipped screen polygon as its edges, closed back to the
    /// first corner, each a one-pixel line in `colour` at full brightness
    /// and unfogged.
    ///
    /// **Every edge of the clipped polygon**, the frame's border included:
    /// `dx5draw.dll`'s line arms (`0x100049C5`, `0x10004A64`) clip the
    /// polygon to the frame (`0x10001F70`) and then list the pairs
    /// `v0 v1, v1 v2, … vn−1 v0` as a Direct3D line list, and `zredline.dll`
    /// (`0x100047F0`) walks the same closed loop. The class-`0xA` submitter
    /// (`0x100532E8`) gives each corner the palette entry at intensity 255
    /// and a fog byte of 255, which is no fog.
    ///
    /// Neither device here has a line primitive, so a line is a quad half a
    /// pixel either side of the edge **across its minor axis**, which covers
    /// one pixel per column of a shallow line and one per row of a steep one,
    /// as a device's line does.
    fn submit_edges(&mut self, stats: &mut DrawStats, polygon: &[DeviceVertex], colour: [u8; 4]) {
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON {
                continue;
            }
            let (nx, ny) = if dx.abs() >= dy.abs() {
                (0.0, 0.5)
            } else {
                (0.5, 0.0)
            };
            let corner = |v: DeviceVertex, sign: f32| DeviceVertex {
                x: v.x + nx * sign,
                y: v.y + ny * sign,
                intensity: [DeviceVertex::FULL; 3],
                colour,
                fog: 255,
                u: 0.0,
                v: 0.0,
                ..v
            };
            let quad = [
                corner(a, 1.0),
                corner(b, 1.0),
                corner(b, -1.0),
                corner(a, -1.0),
            ];
            self.device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy {
                        offset_steps: OUTLINE_DEPTH_STEPS,
                        ..DepthPolicy::FACE
                    },
                    shading: VertexShading::Flat,
                    vertices: &quad,
                },
                stats,
            );
        }
    }

    /// Fill the viewport with one colour and leave its depth alone: what a
    /// pane's own framebuffer started as when it was cleared, and what the
    /// map's `0x1004FA29` fill and the target pane's black are.
    pub fn fill(&mut self, stats: &mut DrawStats, colour: [u8; 4]) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let at = |x: f32, y: f32| DeviceVertex {
            x,
            y,
            depth: 1.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour,
            fog: 255,
            u: 0.0,
            v: 0.0,
        };
        let vertices = [at(0.0, 0.0), at(0.0, h), at(w, h), at(w, 0.0)];
        self.device.submit(
            Submission {
                mode: Mode::Flat,
                texture: None,
                depth: DepthPolicy::OVERLAY,
                shading: VertexShading::Flat,
                vertices: &vertices,
            },
            stats,
        );
    }

    /// Submit faces: the textured path, exactly as `draw_faces_reach`
    /// documents it, through the device. `images` resolves a face's image
    /// for the normalisation and the mode; the device samples the same
    /// slice by handle.
    #[allow(clippy::too_many_arguments)] // the pass's own terms, as `draw_faces_reach` takes them
    pub fn faces(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        faces: &[Face],
        lighting: Lighting,
        images: &[Texture],
        sky: SkyAnimation,
        reach: Reach,
    ) {
        stats.submitted += faces.len();
        let light = lighting.direction.normalised();
        if let Some(colour) = fog_colour(&reach) {
            self.device.set_fog_colour(colour);
        }
        self.device.set_fog_depth(fog_depth(&reach));
        let mut vertices = [DeviceVertex {
            x: 0.0,
            y: 0.0,
            depth: 0.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour: [255; 4],
            fog: 255,
            u: 0.0,
            v: 0.0,
        }; MAX_CORNERS];
        let mut edges: Vec<DeviceVertex> = Vec::new();
        let mut outlines: Vec<(std::ops::Range<usize>, [u8; 3])> = Vec::new();

        for face in faces {
            let positions = face.live_positions();
            if positions.len() < 3 {
                stats.degenerate += 1;
                continue;
            }

            // **The back-face test, before anything is transformed.** See
            // `Reach::eye`. The normal is from the corners the loader chose,
            // not the first three; see `Face::normal`.
            let face_normal = face
                .normal()
                .unwrap_or_else(|| winding_normal(positions[0], positions[1], positions[2]));
            if let Some(eye) = reach.eye {
                let normal = face_normal;
                if normal.dot(positions[0].minus(eye)).is_sign_positive() {
                    stats.rejected_back_facing += 1;
                    continue;
                }
            }

            let mut corners = [[0.0f32; 6]; MAX_FACE_CORNERS];
            for (index, position) in positions.iter().enumerate() {
                let clip = mvp.transform_point(*position);
                corners[index] = [
                    clip[0],
                    clip[1],
                    clip[2],
                    clip[3],
                    face.texels[index][0],
                    face.texels[index][1],
                ];
            }
            let corners = &corners[..positions.len()];

            let behind = corners
                .iter()
                .filter(|c| near_distance([c[0], c[1], c[2], c[3]]) <= 0.0)
                .count();
            if behind == positions.len() {
                stats.rejected_near_plane += 1;
                continue;
            }
            if reach.far.is_finite() && corners.iter().all(|c| c[3] > reach.far) {
                stats.rejected_far += 1;
                continue;
            }
            if behind > 0 {
                stats.clipped_near_plane += 1;
            }

            // **The engine's half of the clip, and only it.** The device
            // clips to its rectangle after the divide.
            let (mut polygon, kept) = clip_against(corners, &NEAR_PLANE);
            if kept < 3 {
                stats.rejected_off_screen += 1;
                continue;
            }

            let normal = face_normal.normalised();
            let lambert = (-normal.dot(light)).abs();
            let dynamic = dynamic_term(lighting.dynamic, centre_of(positions), normal);
            let intensity = face_intensity(
                face,
                &lighting,
                lambert,
                dynamic,
                normal,
                centre_of(positions),
            );
            // **The damage appearance, at the seam the original applies it
            // at.** `0x1001AFB0` is the per-face filter the model emitter runs
            // between the cull and the display list, and it folds the node's
            // damage level into the face's shade and into every one of its
            // vertices' light levels. This is the same point in the same
            // order, and it is upstream of both devices, so the software
            // rasteriser and the hardware one take it from one place.
            let intensity =
                intensity.map(|channel| lighting.damage.applied(channel, face.damage_level));
            // **A face the run holds at full colour** ([`Self::full_colour`]).
            let intensity = if self.full_colour.contains(&face.channel) {
                [1.0; 3]
            } else {
                intensity
            };

            // **A class 0 or class 1 word drawn from the palette** (E6), at
            // the entry the word names (class 1's by the face's light), at
            // full intensity: `crate::palette_shade`.
            let from_palette =
                face.palette_word
                    .zip(self.palette.as_ref())
                    .and_then(|(word, palette)| {
                        crate::palette_shade::entry(word, crate::palette_shade::light_of(intensity))
                            .map(|entry| palette[usize::from(entry)])
                    });
            let image = face
                .image
                .and_then(|index| images.get(index))
                .filter(|image| image.is_consistent() && from_palette.is_none());

            let (mode, texture, colour, fixed) = match (image, from_palette) {
                (None, Some([r, g, b])) => {
                    (Mode::Flat, None, [r, g, b, 255], [DeviceVertex::FULL; 3])
                }
                (Some(image), _) => {
                    if !face.texels_normalised {
                        let mut texels = [[0.0f32; 2]; MAX_CORNERS];
                        for (pair, corner) in texels.iter_mut().zip(polygon.iter()).take(kept) {
                            *pair = [corner[4], corner[5]];
                        }
                        crate::texture::normalise_face(
                            image,
                            face.channel,
                            sky,
                            &mut texels[..kept],
                        );
                        for (corner, pair) in polygon.iter_mut().zip(texels.iter()).take(kept) {
                            corner[4] = pair[0];
                            corner[5] = pair[1];
                        }
                    }
                    // **The image decides, except on the animated sky
                    // channel, where the pass does.** One sheet serves the
                    // sky's stacked shells and every Mech's windscreen; the
                    // shells key against each other and a canopy must not key
                    // against the hull behind it. See
                    // [`crate::texture::SkyAnimation::keyed`].
                    let keys = image.carries_alpha()
                        && (sky.keyed || face.channel != crate::texture::ANIMATED_SKY_CHANNEL);
                    let mode = if keys {
                        Mode::TexturedBlended
                    } else {
                        Mode::TexturedOpaque
                    };
                    (
                        mode,
                        face.image.map(|index| TextureHandle(index as u32)),
                        [255, 255, 255, 255],
                        intensity_fixed(intensity),
                    )
                }
                // A flat face carries its lit colour and an unmodulated
                // intensity, so the device draws exactly what the flat path
                // drew: `albedo × intensity`, truncated, per channel.
                (None, None) => (
                    Mode::Flat,
                    None,
                    [
                        (f32::from(face.albedo[0]) * intensity[0]) as u8,
                        (f32::from(face.albedo[1]) * intensity[1]) as u8,
                        (f32::from(face.albedo[2]) * intensity[2]) as u8,
                        255,
                    ],
                    [DeviceVertex::FULL; 3],
                ),
            };

            // **The device's half, run here in clip space** on coordinates
            // already normalised, so a corner the frame edge generates
            // carries the fog of its own depth. See `SIDE_PLANES`.
            let (polygon, kept) = clip_against(&polygon[..kept], &SIDE_PLANES);
            if kept < 3 {
                stats.rejected_off_screen += 1;
                continue;
            }
            for (out, corner) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
                let (x, y, depth, reciprocal_w) = divide(*corner, self.size);
                *out = DeviceVertex {
                    x,
                    y,
                    depth,
                    reciprocal_w,
                    intensity: fixed,
                    colour,
                    fog: fog_byte(&reach, corner[3]),
                    u: corner[4],
                    v: corner[5],
                };
            }
            // **An outlined face is filled with palette entry 0 and its edges
            // are kept for after the pass.** The dispatch's mode-1 arm
            // (`0x10055869`) submits it as class 0 with flags 0 — the palette's
            // first entry, fogged like any class-0 face (`0x1005322B`) — and
            // then again as the line class. The lines go after the whole pass
            // rather than after each fill so that the fog is switched off once
            // for all of them; against a depth buffer the picture is the same,
            // since a line either passes the fills in front of it or does not.
            if let Some(line) = face.outline {
                for vertex in &mut vertices[..kept] {
                    vertex.colour = [0, 0, 0, 255];
                    vertex.intensity = [DeviceVertex::FULL; 3];
                }
                self.device.submit(
                    Submission {
                        mode: Mode::Flat,
                        texture: None,
                        depth: DepthPolicy {
                            offset_steps: face.depth_offset_steps,
                            ..DepthPolicy::FACE
                        },
                        shading: VertexShading::Flat,
                        vertices: &vertices[..kept],
                    },
                    stats,
                );
                outlines.push((edges.len()..edges.len() + kept, line));
                edges.extend_from_slice(&vertices[..kept]);
                continue;
            }
            self.device.submit(
                Submission {
                    mode,
                    texture,
                    depth: self.face_depth(face),
                    shading: VertexShading::Flat,
                    vertices: &vertices[..kept],
                },
                stats,
            );
        }
        if !outlines.is_empty() {
            self.device.set_fog_depth(None);
            for (range, [r, g, b]) in outlines {
                self.submit_edges(stats, &edges[range], [r, g, b, 255]);
            }
            self.device.set_fog_depth(fog_depth(&reach));
        }
    }

    /// Submit faces **with a light at every corner**: the shell's authored
    /// Mech bay, and nothing else in this project.
    ///
    /// # What differs from [`Stage::faces`], and what does not
    ///
    /// Everything but the light. The back-face test is the same test against
    /// the same winding normal, the transform is the same transform, the far
    /// test, the two clips, the texel normalisation, the mode choice, the fog
    /// byte and the perspective divide are all the code above with a wider
    /// corner. What changes is that [`SmoothFace::corner_light`] is evaluated
    /// once **per corner** instead of once per face, the three channels travel
    /// through both clips inside the corner, and the submission tells the
    /// device to interpolate them with [`VertexShading::Gouraud`].
    ///
    /// # Why the light travels inside the corner
    ///
    /// For the same reason the texel pair does, which
    /// [`crate::raster::ClipCorner`] sets out: **the clipper generates corners
    /// the source geometry does not have.** A hall is looked at from inside
    /// it, so its near wall is cut by the near plane on most frames; a
    /// generated corner that took some authored corner's light would put a
    /// light pool's edge wherever the frame happened to cut the wall, and it
    /// would move as the camera turned.
    ///
    /// # What this is not
    ///
    /// It is **not** a second way to draw a mission, and no mission pass calls
    /// it. `mercs_app` does not know it exists. The original's engine computes
    /// one light term per face and this project reproduces that everywhere it
    /// reproduces anything; this pass exists because the campaign shell's bay
    /// reproduces nothing, which is the whole of ADR 0022. See
    /// [`SmoothFace`] for the measurement that motivated it — a point light is
    /// evaluated at a face's centre on the flat path, so a pool of light falls
    /// off across a surface only if the surface is cut into a grid fine enough
    /// to sample it.
    #[allow(clippy::too_many_arguments)] // the same terms `faces` takes
    pub fn faces_smooth(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        faces: &[SmoothFace],
        lighting: Lighting,
        images: &[Texture],
        sky: SkyAnimation,
        reach: Reach,
    ) {
        stats.submitted += faces.len();
        let light = lighting.direction.normalised();
        if let Some(colour) = fog_colour(&reach) {
            self.device.set_fog_colour(colour);
        }
        self.device.set_fog_depth(fog_depth(&reach));
        let mut vertices = [DeviceVertex {
            x: 0.0,
            y: 0.0,
            depth: 0.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour: [255; 4],
            fog: 255,
            u: 0.0,
            v: 0.0,
        }; MAX_CORNERS];

        for smooth in faces {
            let face = &smooth.face;
            let positions = face.live_positions();
            if positions.len() < 3 {
                stats.degenerate += 1;
                continue;
            }

            // The back-face test, against the face's own normal and before
            // anything is transformed, exactly as `faces` does it. A corner
            // normal is a shading quantity and says nothing about which way
            // the polygon faces.
            if let Some(eye) = reach.eye {
                let normal = face
                    .normal()
                    .unwrap_or_else(|| winding_normal(positions[0], positions[1], positions[2]));
                if normal.dot(positions[0].minus(eye)).is_sign_positive() {
                    stats.rejected_back_facing += 1;
                    continue;
                }
            }

            let mut corners = [[0.0f32; SMOOTH_WIDTH]; MAX_FACE_CORNERS];
            for (index, position) in positions.iter().enumerate() {
                let clip = mvp.transform_point(*position);
                let corner_light = smooth.corner_light(&lighting, light, index);
                let fixed = intensity_fixed(corner_light);
                corners[index] = [
                    clip[0],
                    clip[1],
                    clip[2],
                    clip[3],
                    face.texels[index][0],
                    face.texels[index][1],
                    f32::from(fixed[0]),
                    f32::from(fixed[1]),
                    f32::from(fixed[2]),
                ];
            }
            let corners = &corners[..positions.len()];

            let behind = corners
                .iter()
                .filter(|c| near_distance([c[0], c[1], c[2], c[3]]) <= 0.0)
                .count();
            if behind == positions.len() {
                stats.rejected_near_plane += 1;
                continue;
            }
            if reach.far.is_finite() && corners.iter().all(|c| c[3] > reach.far) {
                stats.rejected_far += 1;
                continue;
            }
            if behind > 0 {
                stats.clipped_near_plane += 1;
            }

            let (mut polygon, kept) = clip_against(corners, &NEAR_PLANE);
            if kept < 3 {
                stats.rejected_off_screen += 1;
                continue;
            }

            let image = face
                .image
                .and_then(|index| images.get(index))
                .filter(|image| image.is_consistent());

            let (mode, texture, colour, shading) = match image {
                Some(image) => {
                    if !face.texels_normalised {
                        let mut texels = [[0.0f32; 2]; MAX_CORNERS];
                        for (pair, corner) in texels.iter_mut().zip(polygon.iter()).take(kept) {
                            *pair = [corner[4], corner[5]];
                        }
                        crate::texture::normalise_face(
                            image,
                            face.channel,
                            sky,
                            &mut texels[..kept],
                        );
                        for (corner, pair) in polygon.iter_mut().zip(texels.iter()).take(kept) {
                            corner[4] = pair[0];
                            corner[5] = pair[1];
                        }
                    }
                    let keys = image.carries_alpha()
                        && (sky.keyed || face.channel != crate::texture::ANIMATED_SKY_CHANNEL);
                    let mode = if keys {
                        Mode::TexturedBlended
                    } else {
                        Mode::TexturedOpaque
                    };
                    (
                        mode,
                        face.image.map(|index| TextureHandle(index as u32)),
                        [255, 255, 255, 255],
                        VertexShading::Gouraud,
                    )
                }
                // **An unbound face is shaded flat, from its first corner.**
                // A flat face carries its light multiplied into its colour
                // and there is nowhere left to put a light that varies; the
                // bay binds every surface it authors and reports what does
                // not, so a face here is a surface that failed to resolve and
                // it should look like one. See `mercs_client::bay`.
                None => {
                    let intensity = smooth.corner_light(&lighting, light, 0);
                    (
                        Mode::Flat,
                        None,
                        [
                            (f32::from(face.albedo[0]) * intensity[0]) as u8,
                            (f32::from(face.albedo[1]) * intensity[1]) as u8,
                            (f32::from(face.albedo[2]) * intensity[2]) as u8,
                            255,
                        ],
                        VertexShading::Flat,
                    )
                }
            };

            let (polygon, kept) = clip_against(&polygon[..kept], &SIDE_PLANES);
            if kept < 3 {
                stats.rejected_off_screen += 1;
                continue;
            }
            for (out, corner) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
                let (x, y, depth, reciprocal_w) = divide(*corner, self.size);
                // Clamped at the intensity that leaves a texel alone, which
                // `intensity_fixed` already clamped each corner to; the clip
                // only ever interpolates between them.
                let full = f32::from(DeviceVertex::FULL);
                let channel = |slot: usize| -> u16 { corner[slot].round().clamp(0.0, full) as u16 };
                *out = DeviceVertex {
                    x,
                    y,
                    depth,
                    reciprocal_w,
                    intensity: [channel(6), channel(7), channel(8)],
                    colour,
                    fog: fog_byte(&reach, corner[3]),
                    u: corner[4],
                    v: corner[5],
                };
            }
            self.device.submit(
                Submission {
                    mode,
                    texture,
                    depth: DepthPolicy {
                        offset_steps: face.depth_offset_steps,
                        ..DepthPolicy::FACE
                    },
                    shading,
                    vertices: &vertices[..kept],
                },
                stats,
            );
        }
    }

    /// Submit flat triangles: the flat path `draw` documents, through the
    /// device. Counts triangles.
    pub fn triangles(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        triangles: &[Triangle],
        lighting: Lighting,
    ) {
        stats.submitted += triangles.len();
        let light = lighting.direction.normalised();
        for triangle in triangles {
            let clip: [ClipCorner; 3] = std::array::from_fn(|i| {
                let c = mvp.transform_point(triangle.positions[i]);
                [c[0], c[1], c[2], c[3], 0.0, 0.0]
            });
            let behind = clip
                .iter()
                .filter(|c| near_distance([c[0], c[1], c[2], c[3]]) <= 0.0)
                .count();
            if behind == 3 {
                stats.rejected_near_plane += 1;
                continue;
            }
            if behind > 0 {
                stats.clipped_near_plane += 1;
            }
            let (polygon, kept) = clip_against(&clip, &CLIP_PLANES);
            if kept < 3 {
                stats.rejected_off_screen += 1;
                continue;
            }
            let normal = winding_normal(
                triangle.positions[0],
                triangle.positions[1],
                triangle.positions[2],
            )
            .normalised();
            let lambert = (-normal.dot(light)).abs();
            let dynamic = dynamic_term(lighting.dynamic, centre_of(&triangle.positions), normal);
            let intensity = intensity_at(
                &lighting,
                lambert,
                dynamic,
                normal,
                centre_of(&triangle.positions),
            );
            let shaded = [
                (triangle.albedo[0] as f32 * intensity[0]) as u8,
                (triangle.albedo[1] as f32 * intensity[1]) as u8,
                (triangle.albedo[2] as f32 * intensity[2]) as u8,
                255,
            ];
            let mut vertices = [DeviceVertex {
                x: 0.0,
                y: 0.0,
                depth: 0.0,
                reciprocal_w: 1.0,
                intensity: [DeviceVertex::FULL; 3],
                colour: shaded,
                fog: 255,
                u: 0.0,
                v: 0.0,
            }; MAX_CORNERS];
            for (out, corner) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
                let (x, y, depth, reciprocal_w) = divide(*corner, self.size);
                out.x = x;
                out.y = y;
                out.depth = depth;
                out.reciprocal_w = reciprocal_w;
            }
            self.device.submit(
                Submission {
                    mode: Mode::Flat,
                    texture: None,
                    depth: DepthPolicy::FACE,
                    shading: VertexShading::Flat,
                    vertices: &vertices[..kept],
                },
                stats,
            );
        }
    }

    /// Submit sprites: each a screen-aligned square from its anchor and
    /// marker, farthest anchor first, at the near plane with a reciprocal W
    /// of one and the anchor's fog, as `draw_sprites_reach` documents.
    pub fn sprites(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        sprites: &[Sprite],
        images: &[Texture],
        reach: Reach,
    ) {
        stats.submitted += sprites.len();
        if let Some(colour) = fog_colour(&reach) {
            self.device.set_fog_colour(colour);
        }
        self.device.set_fog_depth(fog_depth(&reach));
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let to_pixels = |clip: [f32; 4]| -> [f32; 2] {
            let reciprocal_w = 1.0 / clip[3];
            [
                (clip[0] * reciprocal_w * 0.5 + 0.5) * width,
                (1.0 - (clip[1] * reciprocal_w * 0.5 + 0.5)) * height,
            ]
        };
        let mut order: Vec<(f32, usize)> = sprites
            .iter()
            .enumerate()
            .map(|(index, sprite)| (mvp.transform_point(sprite.anchor)[3], index))
            .collect();
        order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        for (_, index) in order {
            let sprite = &sprites[index];
            let anchor = mvp.transform_point(sprite.anchor);
            let marker = mvp.transform_point(sprite.marker);
            if near_distance(anchor) <= 0.0 || near_distance(marker) <= 0.0 {
                stats.rejected_near_plane += 1;
                continue;
            }
            if reach.far.is_finite() && anchor[3] > reach.far && marker[3] > reach.far {
                stats.rejected_far += 1;
                continue;
            }
            let corners = sprite_corners(to_pixels(anchor), to_pixels(marker));
            let texels = sprite_texels();
            let image = sprite
                .image
                .and_then(|index| images.get(index))
                .filter(|image| image.is_consistent());
            let (mode, texture, colour) = match image {
                Some(image) => (
                    if image.carries_alpha() {
                        Mode::TexturedBlended
                    } else {
                        Mode::TexturedOpaque
                    },
                    sprite.image.map(|index| TextureHandle(index as u32)),
                    [255, 255, 255, 255],
                ),
                None => (
                    Mode::Flat,
                    None,
                    [sprite.albedo[0], sprite.albedo[1], sprite.albedo[2], 255],
                ),
            };
            let fog = fog_byte(&reach, anchor[3]);
            // **Where the square is tested.** Under the original's policy it
            // is the near plane, ahead of the world; under this project's it
            // is the near face of the ball the card stands for — the anchor
            // pulled towards the eye by half the square's own world side. See
            // `EffectDepth` and `SPRITE_NEAR_FACE`.
            let (depth, reciprocal_w, policy) = match self.effects {
                EffectDepth::InFront => (0.0, 1.0, DepthPolicy::IN_FRONT),
                EffectDepth::World => {
                    let side = sprite.marker.minus(sprite.anchor).length();
                    let near_face = reach
                        .eye
                        .map(|eye| {
                            let towards = eye.minus(sprite.anchor);
                            let distance = towards.length();
                            let pull = (side * SPRITE_NEAR_FACE).min(distance);
                            if distance <= 0.0 {
                                sprite.anchor
                            } else {
                                let step = pull / distance;
                                Vec3::new(
                                    sprite.anchor.x + towards.x * step,
                                    sprite.anchor.y + towards.y * step,
                                    sprite.anchor.z + towards.z * step,
                                )
                            }
                        })
                        .map(|point| mvp.transform_point(point))
                        .filter(|clip| near_distance(*clip) > 0.0)
                        .unwrap_or(anchor);
                    let reciprocal_w = 1.0 / near_face[3];
                    (
                        near_face[2] * reciprocal_w * 0.5 + 0.5,
                        reciprocal_w,
                        DepthPolicy::EFFECT,
                    )
                }
            };
            let vertices: [DeviceVertex; 4] = std::array::from_fn(|i| DeviceVertex {
                x: corners[i][0],
                y: corners[i][1],
                depth,
                reciprocal_w,
                intensity: [DeviceVertex::FULL; 3],
                colour,
                fog,
                u: texels[i][0],
                v: texels[i][1],
            });
            self.device.submit(
                Submission {
                    mode,
                    texture,
                    depth: policy,
                    shading: VertexShading::Flat,
                    vertices: &vertices,
                },
                stats,
            );
        }
    }

    /// Submit shadows: each face flattened onto the heights it carries,
    /// black at `SHADOW_ALPHA`, depth-tested a step towards the eye and
    /// writing nothing, as `draw_shadows` documents.
    pub fn shadows(&mut self, stats: &mut DrawStats, mvp: Mat4, shadows: &[Shadow]) {
        stats.submitted += shadows.len();
        let alpha = (SHADOW_ALPHA * 255.0).round() as u8;
        for shadow in shadows {
            let live = &shadow.corners[..shadow.count.min(MAX_FACE_CORNERS)];
            if !casts_shadow(live) {
                continue;
            }
            let mut corners = [[0.0f32; 6]; MAX_FACE_CORNERS];
            for ((out, corner), height) in corners.iter_mut().zip(live).zip(&shadow.heights) {
                let clip = mvp.transform_point(Vec3::new(corner.x, *height, corner.z));
                *out = [clip[0], clip[1], clip[2], clip[3], 0.0, 0.0];
            }
            let (polygon, kept) = clip_against(&corners[..live.len()], &CLIP_PLANES);
            if kept < 3 {
                continue;
            }
            let mut vertices = [DeviceVertex {
                x: 0.0,
                y: 0.0,
                depth: 0.0,
                reciprocal_w: 1.0,
                intensity: [DeviceVertex::FULL; 3],
                colour: [0, 0, 0, alpha],
                fog: 255,
                u: 0.0,
                v: 0.0,
            }; MAX_CORNERS];
            for (out, corner) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
                let (x, y, depth, reciprocal_w) = divide(*corner, self.size);
                out.x = x;
                out.y = y;
                out.depth = depth;
                out.reciprocal_w = reciprocal_w;
            }
            self.device.submit(
                Submission {
                    mode: Mode::FlatBlended,
                    texture: None,
                    depth: DepthPolicy {
                        test: true,
                        write: false,
                        offset_steps: -SHADOW_DEPTH_STEPS,
                        write_floor: 0,
                    },
                    shading: VertexShading::Flat,
                    vertices: &vertices[..kept],
                },
                stats,
            );
        }
    }

    /// Submit ground glows: eight triangles from the centre with the alpha
    /// falling to nothing at the rim, writing no depth, as `draw_glows`
    /// documents.
    ///
    /// **Where it is tested is [`EffectDepth`]**, as the sprites and the
    /// particles are, and the glow reaches that later than they did: this
    /// pass was not touched with them, so until 2026-09-11 it divided each
    /// corner and bound the depth and the reciprocal W to `_`, leaving every
    /// vertex on the near plane, and submitted under a policy that neither
    /// tested nor wrote. Both halves of the fault the sprites had. A glow on
    /// the far side of a ridge therefore drew over the ridge, which the
    /// owner reported on 2026-09-11 in the flight that cleared the rest.
    ///
    /// The pull towards the eye is `DepthPolicy::GLOW`'s and not the
    /// sprite's world-space one, because a glow lies *in* the ground rather
    /// than in front of it; see [`GLOW_DEPTH_STEPS`].
    pub fn glows(&mut self, stats: &mut DrawStats, mvp: Mat4, glows: &[GroundGlow]) {
        stats.submitted += glows.len();
        let centre_alpha = (GLOW_CENTRE_ALPHA * 255.0).round();
        let policy = match self.effects {
            EffectDepth::InFront => DepthPolicy::OVERLAY,
            EffectDepth::World => DepthPolicy::GLOW,
        };
        for glow in glows {
            let c = glow.centre;
            // Flat at the centre's height as the mark pool has it, or draped
            // on the support under each rim point where the client says so.
            let rim = glow.rim_points();
            // The alpha travels in the corner's fifth slot through the near
            // clip, as a glow's vertex alpha is interpolated by the device.
            let corner = |p: Vec3, alpha: f32| -> ClipCorner {
                let clip = mvp.transform_point(p);
                [clip[0], clip[1], clip[2], clip[3], alpha, 0.0]
            };
            let centre = corner(c, centre_alpha);
            let before = stats.rasterised;
            for i in 0..rim.len() {
                let triangle = [
                    centre,
                    corner(rim[i], 0.0),
                    corner(rim[(i + 1) % rim.len()], 0.0),
                ];
                let (near, kept) = clip_against(&triangle, &NEAR_PLANE);
                if kept < 3 {
                    continue;
                }
                let (polygon, kept) = clip_against(&near[..kept], &SIDE_PLANES);
                if kept < 3 {
                    continue;
                }
                let mut vertices = [DeviceVertex {
                    x: 0.0,
                    y: 0.0,
                    depth: 0.0,
                    reciprocal_w: 1.0,
                    intensity: [DeviceVertex::FULL; 3],
                    colour: [glow.colour[0], glow.colour[1], glow.colour[2], 0],
                    fog: 255,
                    u: 0.0,
                    v: 0.0,
                }; MAX_CORNERS];
                for (out, c) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
                    let (x, y, depth, reciprocal_w) = divide(*c, self.size);
                    out.x = x;
                    out.y = y;
                    // The near plane under the original's policy, which is
                    // what its builder submits; where it lies under this
                    // project's.
                    if self.effects == EffectDepth::World {
                        out.depth = depth;
                        out.reciprocal_w = reciprocal_w;
                    }
                    out.colour[3] = c[4].round().clamp(0.0, 255.0) as u8;
                }
                self.device.submit(
                    Submission {
                        mode: Mode::FlatBlended,
                        texture: None,
                        depth: policy,
                        shading: VertexShading::Flat,
                        vertices: &vertices[..kept],
                    },
                    stats,
                );
            }
            // One glow, however many of its triangles wrote.
            if stats.rasterised > before {
                stats.rasterised = before + 1;
            }
        }
    }

    /// Submit trail particles: each a square of `particle_size` pixels
    /// hanging right and down from its projection, at the near plane, in
    /// its colour at its alpha, as `draw_particles` documents.
    ///
    /// **Handed to the device a run at a time** (2026-10-12), not one
    /// submission each: every particle is the same state, so the quads go
    /// in runs of [`PARTICLE_RUN`] through [`Device::submit_quads`], the
    /// same fans in the same order.
    pub fn particles(&mut self, stats: &mut DrawStats, mvp: Mat4, particles: &[Particle]) {
        stats.submitted += particles.len();
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        // A particle is a **point**, so there is no ball to test the near
        // face of: it takes its own depth. See `EffectDepth`.
        let policy = match self.effects {
            EffectDepth::InFront => DepthPolicy::IN_FRONT,
            EffectDepth::World => DepthPolicy::EFFECT,
        };
        let blank = DeviceVertex {
            x: 0.0,
            y: 0.0,
            depth: 0.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour: [0; 4],
            fog: 255,
            u: 0.0,
            v: 0.0,
        };
        let mut run = [[blank; 4]; PARTICLE_RUN];
        let mut held = 0;
        let device = &mut *self.device;
        let mut flush = |quads: &[[DeviceVertex; 4]], stats: &mut DrawStats| {
            device.submit_quads(
                QuadRun {
                    mode: Mode::FlatBlended,
                    texture: None,
                    depth: policy,
                    shading: VertexShading::Flat,
                    quads,
                },
                stats,
            );
        };
        for particle in particles {
            let clip = mvp.transform_point(particle.position);
            if near_distance(clip) <= 0.0 {
                stats.rejected_near_plane += 1;
                continue;
            }
            let reciprocal_w = 1.0 / clip[3];
            let px = (clip[0] * reciprocal_w * 0.5 + 0.5) * width;
            let py = (1.0 - (clip[1] * reciprocal_w * 0.5 + 0.5)) * height;
            let size = particle_size(clip[3]);
            let colour = [
                particle.colour[0],
                particle.colour[1],
                particle.colour[2],
                particle.alpha,
            ];
            let (depth, particle_w) = match self.effects {
                EffectDepth::InFront => (0.0, 1.0),
                EffectDepth::World => (clip[2] * reciprocal_w * 0.5 + 0.5, reciprocal_w),
            };
            let at = |x: f32, y: f32| DeviceVertex {
                x,
                y,
                depth,
                reciprocal_w: particle_w,
                intensity: [DeviceVertex::FULL; 3],
                colour,
                fog: 255,
                u: 0.0,
                v: 0.0,
            };
            run[held] = [
                at(px, py),
                at(px, py + size),
                at(px + size, py + size),
                at(px + size, py),
            ];
            held += 1;
            if held == PARTICLE_RUN {
                flush(&run, stats);
                held = 0;
            }
        }
        if held > 0 {
            flush(&run[..held], stats);
        }
    }
}

/// How many particles' quads [`Stage::particles`] hands the device at once:
/// a run held on the stack, so a frame's thousands go in a few calls with
/// nothing allocated.
const PARTICLE_RUN: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{ClipRect, FogDepth, Viewport};
    use crate::palette::{DisplayPalette, PaletteRemap, Transition, Vignette};
    use crate::raster::{DamageAppearance, Framebuffer, PointLight};

    /// A device that keeps the intensities of what it is handed.
    #[derive(Default)]
    struct Kept(Vec<[u16; 3]>);

    impl Device for Kept {
        fn begin_viewport(&mut self, _: Viewport) {}
        fn set_fog_colour(&mut self, _: [u8; 3]) {}
        fn set_fog_depth(&mut self, _: Option<FogDepth>) {}
        fn set_clip(&mut self, _: ClipRect) {}
        fn submit(&mut self, submission: Submission<'_>, _: &mut DrawStats) {
            self.0
                .extend(submission.vertices.iter().map(|v| v.intensity));
        }
        fn frame_boundary(&mut self) {}
        fn remap(&mut self, _: &PaletteRemap, _: &DisplayPalette) {}
        fn transition(&mut self, _: &Transition) {}
        fn vignette(&mut self, _: &Vignette) {}
        fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
            None
        }
        fn overlay(&mut self, _: &Framebuffer) {}
        fn screen(&mut self, _: &Framebuffer, _: u64) {}
    }

    /// **[`face_light`] is the light the stage hands the device**: a
    /// textured quad at `y = 0` as the floor is built, under a slanted light
    /// and two point lights over it, one coloured, every corner's 8.8
    /// intensity the helper's to the bit, under each damage appearance.
    #[test]
    fn a_faces_light_is_the_stages() {
        let image = Texture {
            width: 2,
            height: 2,
            mode_word: 0,
            texels: vec![[200, 150, 100, 255]; 4],
        };
        let mut face = Face::triangle(
            [
                Vec3::new(-500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, -500.0),
            ],
            [90, 90, 90],
        );
        face.positions[3] = Vec3::new(-500.0, 0.0, -500.0);
        face.corners = 4;
        face.image = Some(0);
        face.texels_normalised = true;
        let lights = [
            PointLight {
                position: Vec3::new(30.0, 120.0, -40.0),
                radius: 400.0,
                colour: [0.3, 0.1, 0.05],
                falloff: false,
            },
            PointLight {
                position: Vec3::new(-60.0, 50.0, 10.0),
                radius: 900.0,
                colour: [0.2, 0.2, 0.2],
                falloff: false,
            },
        ];
        for (damage, level) in [
            (DamageAppearance::Darkens, 0),
            (DamageAppearance::DarkensGraded, 6),
            (DamageAppearance::Brightens, 9),
        ] {
            face.damage_level = level;
            let lighting = Lighting {
                direction: Vec3::new(0.4, -0.7, 0.3),
                ambient: 0.31,
                dynamic: &lights,
                damage,
                ..Lighting::default()
            };
            let (light, dynamic) = face_light(&face, &lighting);
            assert!(dynamic.iter().all(|c| *c > 0.0), "{dynamic:?}");
            let mut kept = Kept::default();
            let projection =
                Mat4::perspective(1.0, 1.5, 10.0, 100_000.0).multiply(Mat4::look_along(
                    Vec3::new(0.0, 300.0, 900.0),
                    Vec3::new(0.0, -0.4, -1.0).normalised(),
                    Vec3::new(0.0, 1.0, 0.0),
                ));
            Stage::new(&mut kept, (320, 200)).faces(
                &mut DrawStats::default(),
                projection,
                std::slice::from_ref(&face),
                lighting,
                std::slice::from_ref(&image),
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: None,
                },
            );
            assert!(!kept.0.is_empty(), "the stage drew the face");
            for intensity in kept.0 {
                assert_eq!(intensity, intensity_fixed(light), "{damage:?} {level}");
            }
        }
    }

    /// **A channel the run holds at full colour is drawn at full whatever
    /// the light** (K6): a dim scene's face on that channel takes every
    /// corner at the full 8.8 intensity, damage level and all, and a face on
    /// any other channel is lit as before.
    #[test]
    fn a_channel_held_at_full_colour_ignores_the_light() {
        let image = Texture {
            width: 2,
            height: 2,
            mode_word: 0,
            texels: vec![[200, 150, 100, 255]; 4],
        };
        let mut face = Face::triangle(
            [
                Vec3::new(-500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, -500.0),
            ],
            [90, 90, 90],
        );
        face.positions[3] = Vec3::new(-500.0, 0.0, -500.0);
        face.corners = 4;
        face.image = Some(0);
        face.texels_normalised = true;
        face.channel = 0x1A2;
        face.damage_level = 9;
        let lighting = Lighting {
            direction: Vec3::new(0.4, -0.7, 0.3),
            ambient: 0.1,
            damage: DamageAppearance::DarkensGraded,
            ..Lighting::default()
        };
        let projection = Mat4::perspective(1.0, 1.5, 10.0, 100_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 300.0, 900.0),
            Vec3::new(0.0, -0.4, -1.0).normalised(),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let draw = |held: Vec<u16>| {
            let mut kept = Kept::default();
            let mut stage = Stage::new(&mut kept, (320, 200));
            stage.full_colour = held;
            stage.faces(
                &mut DrawStats::default(),
                projection,
                std::slice::from_ref(&face),
                lighting,
                std::slice::from_ref(&image),
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: None,
                },
            );
            kept.0
        };
        let (lit, _) = face_light(&face, &lighting);
        let lit_fixed = intensity_fixed(lit);
        assert_ne!(lit_fixed, intensity_fixed([1.0; 3]), "the scene is dim");
        let held = draw(vec![0x1A2]);
        assert!(!held.is_empty());
        assert!(held.iter().all(|i| *i == intensity_fixed([1.0; 3])));
        let other = draw(vec![0x1A3]);
        assert!(other.iter().all(|i| *i == lit_fixed));
        assert_eq!(draw(Vec::new()), other);
    }

    /// **The turned death card is lit as any face is** (ADR 0039; the
    /// self-lit card was reverted on the owner's word, 2026-11-07): a card
    /// facing `-Z` and the same card turned to face `+X` are lit apart by the
    /// scene's light, neither at full; a point light on the eye's side of
    /// the turned card adds to its light and one behind its plane adds
    /// nothing; the back-face test reads the face's own normal.
    #[test]
    fn a_turned_card_is_lit_by_its_own_normal_and_the_scene_s_lights() {
        let card = |corners: [Vec3; 4]| {
            let mut face = Face::triangle([corners[0], corners[1], corners[2]], [90, 90, 90]);
            face.positions[3] = corners[3];
            face.corners = 4;
            face.image = Some(0);
            face.texels_normalised = true;
            face.channel = 0x1A2;
            face.damage_level = 9;
            face
        };
        let image = Texture {
            width: 2,
            height: 2,
            mode_word: 0,
            texels: vec![[200, 150, 100, 255]; 4],
        };
        // Wound so its normal is -Z, and the same card turned to face +X.
        let fixed = card([
            Vec3::new(-500.0, 500.0, 0.0),
            Vec3::new(500.0, 500.0, 0.0),
            Vec3::new(500.0, -500.0, 0.0),
            Vec3::new(-500.0, -500.0, 0.0),
        ]);
        let turned = card([
            Vec3::new(0.0, 500.0, -500.0),
            Vec3::new(0.0, 500.0, 500.0),
            Vec3::new(0.0, -500.0, 500.0),
            Vec3::new(0.0, -500.0, -500.0),
        ]);
        let unit = |face: &Face| face.normal().expect("a face").normalised();
        assert!(unit(&fixed).dot(Vec3::new(0.0, 0.0, -1.0)) > 0.999);
        assert!(unit(&turned).dot(Vec3::new(1.0, 0.0, 0.0)) > 0.999);
        let lighting = Lighting {
            direction: Vec3::new(0.7, -0.5, 0.2),
            ambient: 0.1,
            damage: DamageAppearance::DarkensGraded,
            ..Lighting::default()
        };
        let draw_lit = |face: &Face, eye: Vec3, lighting: Lighting| {
            let mut kept = Kept::default();
            let mut stage = Stage::new(&mut kept, (320, 200));
            let toward = Vec3::new(0.0, 0.0, 0.0).minus(eye).normalised();
            let projection = Mat4::perspective(1.0, 1.5, 10.0, 100_000.0)
                .multiply(Mat4::look_along(eye, toward, Vec3::new(0.0, 1.0, 0.0)));
            stage.faces(
                &mut DrawStats::default(),
                projection,
                std::slice::from_ref(face),
                lighting,
                std::slice::from_ref(&image),
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: Some(eye),
                },
            );
            kept.0
        };
        let draw = |face: &Face, eye: Vec3| draw_lit(face, eye, lighting);
        let (front, side) = (Vec3::new(0.0, 0.0, -3000.0), Vec3::new(3000.0, 0.0, 0.0));
        let (lit_front, lit_side) = (draw(&fixed, front), draw(&turned, side));
        assert!(!lit_front.is_empty() && !lit_side.is_empty());
        assert_ne!(lit_front, lit_side, "the two sides are lit apart");
        let full = intensity_fixed([1.0; 3]);
        assert!(lit_front.iter().chain(&lit_side).all(|i| *i != full));
        // A light on the eye's side brightens the turned card; the same
        // light behind the card's plane leaves it as it was.
        let toward_eye = [PointLight {
            position: Vec3::new(300.0, 0.0, 0.0),
            radius: 20_000.0,
            colour: [0.6, 0.6, 0.2],
            falloff: false,
        }];
        let behind = [PointLight {
            position: Vec3::new(-300.0, 0.0, 0.0),
            ..toward_eye[0]
        }];
        let lit_by = |lights: &[PointLight]| {
            draw_lit(
                &turned,
                side,
                Lighting {
                    dynamic: lights,
                    ..lighting
                },
            )
        };
        let brighter = lit_by(&toward_eye);
        assert_eq!(brighter.len(), lit_side.len());
        assert!(brighter.iter().zip(&lit_side).all(|(a, b)| a[0] > b[0]));
        assert_eq!(lit_by(&behind), lit_side);
        assert!(draw(&turned, Vec3::new(-3000.0, 0.0, 0.0)).is_empty());
    }

    /// The depth policies a device was handed.
    #[derive(Default)]
    struct Policies(Vec<DepthPolicy>);

    impl Device for Policies {
        fn begin_viewport(&mut self, _: Viewport) {}
        fn set_fog_colour(&mut self, _: [u8; 3]) {}
        fn set_fog_depth(&mut self, _: Option<FogDepth>) {}
        fn set_clip(&mut self, _: ClipRect) {}
        fn submit(&mut self, submission: Submission<'_>, _: &mut DrawStats) {
            self.0.push(submission.depth);
        }
        fn frame_boundary(&mut self) {}
        fn remap(&mut self, _: &PaletteRemap, _: &DisplayPalette) {}
        fn transition(&mut self, _: &Transition) {}
        fn vignette(&mut self, _: &Vignette) {}
        fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
            None
        }
        fn overlay(&mut self, _: &Framebuffer) {}
        fn screen(&mut self, _: &Framebuffer, _: u64) {}
    }

    /// **An image the run leaves unwritten tests the depth and does not
    /// write it** (ADR 0150, a rotor disc): a keyed face with that image is
    /// submitted tested and unwritten; under a floor, written from that
    /// floor's alpha; with the list naming another image, or empty, as
    /// before, whatever the floor.
    #[test]
    fn an_image_left_unwritten_tests_the_depth_without_writing_it() {
        let image = Texture {
            width: 2,
            height: 2,
            mode_word: 3,
            texels: vec![[200, 150, 100, 44]; 4],
        };
        let mut face = Face::triangle(
            [
                Vec3::new(-500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, -500.0),
            ],
            [90, 90, 90],
        );
        face.image = Some(0);
        face.texels_normalised = true;
        face.channel = 0x247;
        let projection = Mat4::perspective(1.0, 1.5, 10.0, 100_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 300.0, 900.0),
            Vec3::new(0.0, -0.4, -1.0).normalised(),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let draw = |unwritten: Vec<usize>, floor: u8| {
            let mut kept = Policies::default();
            let mut stage = Stage::new(&mut kept, (320, 200));
            stage.unwritten = unwritten;
            stage.unwritten_floor = floor;
            stage.faces(
                &mut DrawStats::default(),
                projection,
                std::slice::from_ref(&face),
                Lighting::default(),
                std::slice::from_ref(&image),
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: None,
                },
            );
            kept.0
        };
        let left = draw(vec![0], 0);
        assert_eq!(left.len(), 1, "the stage drew the face");
        assert!(left[0].test && !left[0].write, "{:?}", left[0]);
        let floored = draw(vec![0], 200);
        assert_eq!(floored.len(), 1);
        assert!(
            floored[0].test && floored[0].write && floored[0].write_floor == 200,
            "{:?}",
            floored[0]
        );
        for written in [
            draw(vec![1], 0),
            draw(Vec::new(), 0),
            draw(vec![1], 200),
            draw(Vec::new(), 200),
        ] {
            assert_eq!(written.len(), 1);
            assert_eq!(written[0], DepthPolicy::FACE, "{:?}", written[0]);
        }
    }

    /// The colours and intensities a device was handed.
    #[derive(Default)]
    struct Coloured(Vec<([u8; 4], [u16; 3])>);

    impl Device for Coloured {
        fn begin_viewport(&mut self, _: Viewport) {}
        fn set_fog_colour(&mut self, _: [u8; 3]) {}
        fn set_fog_depth(&mut self, _: Option<FogDepth>) {}
        fn set_clip(&mut self, _: ClipRect) {}
        fn submit(&mut self, submission: Submission<'_>, _: &mut DrawStats) {
            self.0
                .extend(submission.vertices.iter().map(|v| (v.colour, v.intensity)));
        }
        fn frame_boundary(&mut self) {}
        fn remap(&mut self, _: &PaletteRemap, _: &DisplayPalette) {}
        fn transition(&mut self, _: &Transition) {}
        fn vignette(&mut self, _: &Vignette) {}
        fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
            None
        }
        fn overlay(&mut self, _: &Framebuffer) {}
        fn screen(&mut self, _: &Framebuffer, _: u64) {}
    }

    /// **A palette word is drawn from the stage's palette** (E6): class 0
    /// at its entry whatever the light, class 1 at its ramp's entry by the
    /// face's light, each flat at full intensity; with no palette, or no
    /// word, the albedo lit as before.
    #[test]
    fn a_palette_word_draws_its_entry_at_full_intensity() {
        let mut face = Face::triangle(
            [
                Vec3::new(-500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, 500.0),
                Vec3::new(500.0, 0.0, -500.0),
            ],
            [90, 90, 90],
        );
        let lighting = Lighting {
            direction: Vec3::new(0.4, -0.7, 0.3),
            ambient: 0.1,
            ..Lighting::default()
        };
        let projection = Mat4::perspective(1.0, 1.5, 10.0, 100_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 300.0, 900.0),
            Vec3::new(0.0, -0.4, -1.0).normalised(),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let mut palette = [[0u8; 3]; 256];
        for (index, entry) in palette.iter_mut().enumerate() {
            *entry = [index as u8, 7, 9];
        }
        let draw = |face: &Face, palette: Option<[[u8; 3]; 256]>| {
            let mut kept = Coloured::default();
            let mut stage = Stage::new(&mut kept, (320, 200));
            stage.palette = palette;
            stage.faces(
                &mut DrawStats::default(),
                projection,
                std::slice::from_ref(face),
                lighting,
                &[],
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: None,
                    eye: None,
                },
            );
            kept.0
        };
        let (lit, _) = face_light(&face, &lighting);
        let full = [DeviceVertex::FULL; 3];
        face.palette_word = Some(0x00B0);
        let class0 = draw(&face, Some(palette));
        assert!(!class0.is_empty());
        assert!(class0.iter().all(|v| *v == ([11, 7, 9, 255], full)));
        face.palette_word = Some(0x1C80);
        let level = crate::palette_shade::class1_level(0x1C80, crate::palette_shade::light_of(lit));
        assert!(level < 7, "the scene is dim: {level}");
        let class1 = draw(&face, Some(palette));
        assert!(
            class1
                .iter()
                .all(|v| *v == ([0xC0 | level, 7, 9, 255], full))
        );
        // No palette: the albedo, lit.
        let plain = draw(&face, None);
        let lit_albedo = lit.map(|c| (90.0 * c) as u8);
        assert!(
            plain
                .iter()
                .all(|v| v.0 == [lit_albedo[0], lit_albedo[1], lit_albedo[2], 255])
        );
        face.palette_word = None;
        assert_eq!(draw(&face, Some(palette)), plain);
    }

    /// A device that keeps every submission it is handed, whole, and takes
    /// a run of quads through the trait's default.
    #[derive(Default)]
    struct Fans(Vec<String>);

    impl Device for Fans {
        fn begin_viewport(&mut self, _: Viewport) {}
        fn set_fog_colour(&mut self, _: [u8; 3]) {}
        fn set_fog_depth(&mut self, _: Option<FogDepth>) {}
        fn set_clip(&mut self, _: ClipRect) {}
        fn submit(&mut self, submission: Submission<'_>, stats: &mut DrawStats) {
            self.0.push(format!("{submission:?}"));
            stats.rasterised += 1;
        }
        fn frame_boundary(&mut self) {}
        fn remap(&mut self, _: &PaletteRemap, _: &DisplayPalette) {}
        fn transition(&mut self, _: &Transition) {}
        fn vignette(&mut self, _: &Vignette) {}
        fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
            None
        }
        fn overlay(&mut self, _: &Framebuffer) {}
        fn screen(&mut self, _: &Framebuffer, _: u64) {}
    }

    /// **The particles in runs are the particles one at a time**
    /// (2026-10-12): [`Stage::particles`] hands the device the submissions
    /// the per-particle loop it replaced did, kept here as the reference,
    /// in the same order and counted the same, for more particles than
    /// three runs hold, some behind the eye and some past the size's far
    /// end, under each effect depth.
    #[test]
    fn particles_in_runs_are_the_particles_one_at_a_time() {
        fn reference(
            stage: &mut Stage<'_>,
            stats: &mut DrawStats,
            mvp: Mat4,
            particles: &[Particle],
        ) {
            stats.submitted += particles.len();
            let (width, height) = (stage.size.0 as f32, stage.size.1 as f32);
            for particle in particles {
                let clip = mvp.transform_point(particle.position);
                if near_distance(clip) <= 0.0 {
                    stats.rejected_near_plane += 1;
                    continue;
                }
                let reciprocal_w = 1.0 / clip[3];
                let px = (clip[0] * reciprocal_w * 0.5 + 0.5) * width;
                let py = (1.0 - (clip[1] * reciprocal_w * 0.5 + 0.5)) * height;
                let size = particle_size(clip[3]);
                let colour = [
                    particle.colour[0],
                    particle.colour[1],
                    particle.colour[2],
                    particle.alpha,
                ];
                let (depth, particle_w, policy) = match stage.effects {
                    EffectDepth::InFront => (0.0, 1.0, DepthPolicy::IN_FRONT),
                    EffectDepth::World => (
                        clip[2] * reciprocal_w * 0.5 + 0.5,
                        reciprocal_w,
                        DepthPolicy::EFFECT,
                    ),
                };
                let at = |x: f32, y: f32| DeviceVertex {
                    x,
                    y,
                    depth,
                    reciprocal_w: particle_w,
                    intensity: [DeviceVertex::FULL; 3],
                    colour,
                    fog: 255,
                    u: 0.0,
                    v: 0.0,
                };
                let vertices = [
                    at(px, py),
                    at(px, py + size),
                    at(px + size, py + size),
                    at(px + size, py),
                ];
                stage.device.submit(
                    Submission {
                        mode: Mode::FlatBlended,
                        texture: None,
                        depth: policy,
                        shading: VertexShading::Flat,
                        vertices: &vertices,
                    },
                    stats,
                );
            }
        }
        let mvp = Mat4::perspective(1.0, 1.5, 10.0, 100_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 300.0, 900.0),
            Vec3::new(0.0, -0.2, -1.0).normalised(),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        // Ahead to 30,000 units, every seventh behind the eye.
        let particles: Vec<Particle> = (0..700u32)
            .map(|k| {
                let ahead = if k % 7 == 3 {
                    1_500.0
                } else {
                    -(k as f32) * 43.0
                };
                Particle {
                    position: Vec3::new(
                        (k % 23) as f32 * 31.0 - 350.0,
                        (k % 11) as f32 * 17.0,
                        ahead,
                    ),
                    colour: [k as u8, (k * 3) as u8, (k * 7) as u8],
                    alpha: 0x32,
                }
            })
            .collect();
        for effects in [EffectDepth::World, EffectDepth::InFront] {
            let (mut ours, mut theirs) = (Fans::default(), Fans::default());
            let (mut ours_stats, mut theirs_stats) = (DrawStats::default(), DrawStats::default());
            let mut stage = Stage::new(&mut ours, (1280, 720));
            stage.effects = effects;
            stage.particles(&mut ours_stats, mvp, &particles);
            let mut stage = Stage::new(&mut theirs, (1280, 720));
            stage.effects = effects;
            reference(&mut stage, &mut theirs_stats, mvp, &particles);
            assert_eq!(ours.0, theirs.0, "{effects:?}");
            assert_eq!(ours_stats, theirs_stats, "{effects:?}");
            assert_eq!(theirs_stats.rejected_near_plane, 100, "{effects:?}");
            assert!(ours.0.len() > 2 * PARTICLE_RUN, "{}", ours.0.len());
        }
    }
}
