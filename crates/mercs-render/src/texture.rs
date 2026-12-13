//! The image a face binds, the normalisation the engine applies to that face's
//! texel coordinates, and the wrapping sampler that reads it.
//!
//! Everything here is the *submission-time* half of texturing, which in the
//! original is arithmetic the engine performs on the vertex array immediately
//! before handing it to a device — not anything a device does. It is recovered
//! instruction by instruction in `docs/formats/poly.md`, *The trailing halfwords
//! are texel coordinates*, and the two facts that make it work are worth
//! restating because both are counter-intuitive:
//!
//! - **the archive's texel coordinates are absolute, not normalised.** They span
//!   0 through 18,900 against images at most 128 texels across. The engine
//!   divides by the bound image's dimensions and hands the quotient on
//!   unbounded, so a face may address its image several hundred times over;
//! - **so the sampler must wrap.** That is read out of all three renderer
//!   plugins rather than inferred from the values — see
//!   `docs/reverse-engineering/renderer-plugin-interface.md`, *Texture
//!   addressing is wrap on every path that carries model geometry*. A clamping
//!   sampler smears roughly a third of the corpus.

/// An image bound to a face, carrying the three facts submission needs.
///
/// This is a *presentation* type. It holds decoded texels rather than the
/// archive's palette indices, because the rasteriser below it has no colour
/// table; converting a `CEL` record into one of these belongs to
/// `mercs-assets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub width: u16,
    pub height: u16,
    /// The `CEL` record's own `mode` word, copied verbatim.
    ///
    /// It reaches this type unchanged from the archive record because it
    /// selects the normalisation path below, and because the runtime table
    /// entry copies it verbatim too — see the texture channel table's entry
    /// layout at `+0x14`.
    pub mode_word: u16,
    /// RGBA, row-major from the top, exactly `width * height` texels.
    pub texels: Vec<[u8; 4]>,
}

impl Texture {
    /// This image composited over one opaque colour, as an opaque image.
    ///
    /// **What a reflection of the sky needs under it.** The cloud sheet on
    /// [`ANIMATED_SKY_CHANNEL`] is a *layer*: two thirds of `tra1scn1`'s is
    /// fully clear, and everywhere the engine draws it there is something
    /// behind for the gaps to show — the mission's own `background`, which
    /// the frame paints flat before anything else and which the skydome's
    /// stack of shells is composited over. A Mech's windscreen names the same
    /// sheet and has the hull behind it, so the gaps showed plating; drawn
    /// opaque instead they showed the sheet's own stored colour, which where
    /// it is clear is near black. Neither is a reflection.
    ///
    /// Flattening the sheet onto the background gives the third answer and
    /// the right one: sky through the gaps, cloud where the cloud is, on a
    /// surface that is not a hole. The result carries `mode_word` zero, so
    /// everything downstream treats it as the opaque image it now is.
    ///
    /// The alpha is **straight**, not premultiplied: the archive's records
    /// store the colour and the coverage apart, which is why a clear texel
    /// here is not black by construction but merely happens to be dark.
    #[must_use]
    pub fn flattened_over(&self, colour: [u8; 3]) -> Self {
        let texels = self
            .texels
            .iter()
            .map(|texel| {
                let a = u32::from(texel[3]);
                let mix = |source: u8, under: u8| {
                    ((u32::from(source) * a + u32::from(under) * (255 - a) + 127) / 255) as u8
                };
                [
                    mix(texel[0], colour[0]),
                    mix(texel[1], colour[1]),
                    mix(texel[2], colour[2]),
                    255,
                ]
            })
            .collect();
        Self {
            width: self.width,
            height: self.height,
            mode_word: 0,
            texels,
        }
    }
}

/// The one texture channel that is **not** normalised by its image's mode word.
///
/// `0x10001081` compares its channel argument against `0x8C` *before* applying
/// the `+0x100` bias, and a match sets a flag that does three things: it skips
/// the polygon-minimum loop outright, so the face takes path B whatever mode its
/// image carries; it adds a scrolling offset to both coordinates; and it rotates
/// the pair about `(0.5, 0.5)` by the view's own angle. This constant is the
/// biased form, because that is what a decoded face carries — see
/// `mercs_assets::mesh::MeshFace::biased_channel` — and the two tests are the
/// same test.
///
/// **All three are written; two of them are used.** The scroll and the rotation
/// both live in [`SkyAnimation`], but only the scroll is fed by a caller — see
/// [`SkyAnimation::heading_degrees`] for the measurement that holds the rotation
/// back, and `docs/formats/poly.md` for the trace.
///
/// A previous session's advice was that the two "want doing together", on the
/// grounds that a sheet which slides but does not turn slides in a fixed screen
/// direction whatever the pilot faces. **That reasoning assumed a backdrop
/// anchored to the viewer and this project's is anchored to the world**, where a
/// scroll alone drifts the clouds in a fixed *world* direction — which is what
/// weather does.
///
/// The rotation's **suppression** is also not reproduced: `0x100012A0` skips it
/// when the global at `0x1009E92C` holds `2`; that global is statically `1`, is
/// written `1` or `2` from two places each, and its meaning is not recovered.
pub const ANIMATED_SKY_CHANNEL: u16 = 0x18C;

/// What the animated sky channel adds to its coordinates this frame.
///
/// **Two terms, and they are not independent of each other in the picture.** The
/// scroll drifts the cloud sheet across the sky at a rate the mission authors;
/// the rotation turns it about its own centre as the viewer turns, which is how
/// a *flat* ceiling reads as a dome. Applying one without the other is what a
/// previous session declined to do, and the reason stands: a sheet that slides
/// but does not turn slides in a fixed screen direction whatever the pilot is
/// facing.
///
/// Both apply **after** the `mode == 0` normalisation and to that channel only.
/// See [`normalise_face`] for the order, which is recovered rather than chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyAnimation {
    /// Added to `u` and `v` after normalisation, in **image repeats**. The
    /// accumulator that produces it wraps at `1.0`; see `mercs_app::sky`.
    pub scroll: [f32; 2],
    /// The **camera's heading** in degrees, which the rotation negates.
    ///
    /// **Nothing in this project feeds it, and the reason is a measurement
    /// rather than a doubt about the arithmetic.**
    ///
    /// The arithmetic is recovered: the angle is the view record's `+0x0C`, the
    /// extractor at `0x1003232A` computes that as `atan2` of the forward
    /// vector's `x` over its `z` — this project's own heading convention, see
    /// `crate::camera::direction` — and `0x10001000` turns the pair about the
    /// image's centre by its negation.
    ///
    /// What that produces here is a cloud sheet that stops holding still when
    /// the camera turns. Measured by
    /// `what_the_skys_rotation_does_to_a_pivoting_camera` on `bet1scn1`, over
    /// fixed world directions seen from 180 orientations of a camera that only
    /// pivots:
    ///
    /// ```text
    ///                            rays   mean  median  lurching
    /// still                       367    8.0       0        33
    /// scrolling only              373    8.2       0        31
    /// rotating by the heading     396   84.6      87       394
    /// ```
    ///
    /// **That is the fault the backdrop work was reported for and spent a
    /// session fixing** — *"it suddenly scrolls by quickly if the player turns"*.
    /// So the rotation cannot be right on top of a backdrop drawn as world
    /// geometry, and the economical reading is that the original's backdrop is
    /// **anchored to the viewer's rotation**, with this turn restoring the
    /// world-fixed appearance rather than destroying it. Whether it is anchored
    /// was already an open question — see `docs/formats/poly.md` — and this is
    /// now the strongest evidence for it.
    ///
    /// The field and its arithmetic are kept, tested and left unfed, because
    /// what is missing is the *other* half of a pair, not this half.
    pub heading_degrees: f32,
    /// Whether a face on this channel **keys against what is behind it**.
    ///
    /// **The sky's layers do and a canopy does not, and the sheet is the same
    /// sheet.** The archive authors one word, `0x578C`, for every use of the
    /// channel, and the mission's image on it is a 64×64 cloud sheet that is
    /// two thirds fully clear on `tra1scn1`. That is right for the sky, which
    /// is a stack of shells — `SKYD1`, `SKYDF`, `SKYDM`, `STARD`, `_SUN`, one
    /// face each — keyed so that each shows the one behind it. It is wrong on
    /// a Mech's windscreen, which is the hull there: keyed, it is a hole, and
    /// the owner flew it and saw the inside of the Mech through the canopy.
    ///
    /// So a pass that draws the sky leaves this true and a pass that draws a
    /// reflection sets it false, and [`crate::submit::Stage::faces`] then
    /// submits the face as [`crate::device::Mode::TexturedOpaque`] rather
    /// than `TexturedBlended`. Both devices already separate those two, so
    /// the distinction rides the seam rather than either backend.
    ///
    /// **What the original does is one statement in the dispatcher and it is
    /// not fully read.** Class 6 forces `[0x1009E95C]` to 1 around its
    /// submission and class 5 — the windscreen's, the sky's, the sun's — does
    /// not; the only consumer of that global is a predicate reached through a
    /// data table, and what it gates is untraced. See
    /// `docs/behavior/cockpit.md`. This flag is where that difference would
    /// land if it is ever read, and until then it is the picture that decides.
    pub keyed: bool,
}

impl SkyAnimation {
    /// No scroll and no rotation, which is what every pass that draws no sky
    /// wants and what [`crate::raster::draw_faces`] supplies.
    pub const STILL: Self = Self {
        scroll: [0.0, 0.0],
        heading_degrees: 0.0,
        keyed: true,
    };

    /// The scroll alone, with the rotation held at zero.
    ///
    /// **What a caller drawing a world-anchored backdrop should use**, and the
    /// only constructor this project's own renderer calls. See
    /// [`SkyAnimation::heading_degrees`] for what feeding the rotation measures
    /// out at and why that half is not landed.
    #[must_use]
    pub const fn drifting(scroll: [f32; 2]) -> Self {
        Self {
            scroll,
            heading_degrees: 0.0,
            keyed: true,
        }
    }

    /// **Both terms: what a Mech's windscreen wants.**
    ///
    /// The channel is not the backdrop's private property. Every shipped
    /// chassis authors its `WINSH` part on it — 284 faces across 63 of the 65
    /// chassis, every one of them class 5 and channel `0x8C`, and no other
    /// part in the corpus uses either — so a canopy is texture-mapped with
    /// the **sky's own cloud sheet**, scrolled and turned by the camera. That
    /// is what makes it read as glass, and it is why a Mech's windscreen
    /// drawn with [`SkyAnimation::STILL`] comes out as a flat patch of cloud.
    /// `corpus_cockpit`'s `the_windscreen_is_the_animated_sky_channel` is the
    /// census.
    ///
    /// **The rotation is right here and wrong on the backdrop**, which is not
    /// a contradiction. [`SkyAnimation::heading_degrees`] records the
    /// measurement that holds it back from a backdrop: this project draws the
    /// dome as world geometry, so turning its sheet with the camera lurches
    /// it. A canopy *is* world geometry in the original too, and a reflection
    /// on one is supposed to swing as the viewer moves — the same arithmetic,
    /// on a surface where it means what it says.
    #[must_use]
    pub const fn reflecting(scroll: [f32; 2], heading_degrees: f32) -> Self {
        Self {
            scroll,
            heading_degrees,
            keyed: false,
        }
    }
}

impl Default for SkyAnimation {
    fn default() -> Self {
        Self::STILL
    }
}

/// Which of the two recovered normalisations a **face** selects.
///
/// The image's mode word decides, except on [`ANIMATED_SKY_CHANNEL`]. The mode
/// selector is `mode != 0` and **not** `mode & 1`. The two disagree on
/// exactly the 45 shipped records whose mode is 2, which have bit 0 clear and
/// still take the first path; the same distinction is why
/// `mercs_formats::cel` exposes an `alpha_variant_selector` rather than a bit
/// test. See `docs/reverse-engineering/texture-channel-table.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Normalisation {
    /// `mode != 0`. `u / w`, and `v` rebased to the polygon's own minimum
    /// before `/ h`.
    RebasedByDimension,
    /// `mode == 0`. `u / (w - 1)`, `v / (h - 1)`.
    ByDimensionLessOne,
}

/// The alpha a texel has **on the device**, from the archive's eight-bit
/// `255 - transparency`: the high nibble, widened.
///
/// The shipped DirectDraw device uploads every image whose descriptor selects
/// the alpha-carrying variant as a 16-bit `ARGB4444` texture, and computes
/// each texel's alpha nibble as `15 - (transparency >> 4)` from the embedded
/// table's fourth byte — the same arithmetic the software device uses for its
/// own `ARGB4444` texels. Only the Glide device keeps the whole byte. Two
/// devices, one of them the shipped one, therefore see **sixteen levels of
/// alpha, and a transparency of 240 or more as fully transparent.** See
/// `docs/formats/cel.md`, *Position 3 is a transparency*.
///
/// The consequence this was recovered for: a laser impact's frames carry a
/// one-texel rim in the laser's colour at transparency 240 to 245, which the
/// device never draws and which this renderer, blending the whole byte, drew
/// at six per cent as a box around every hit. `15 - (t >> 4)` is exactly
/// `(255 - t) >> 4`, so the nibble is the archive alpha's own high nibble;
/// it is widened by 17 so that 15 is 255, which is what a 4-bit channel reads
/// as on the display.
#[must_use]
pub const fn device_alpha(alpha: u8) -> u8 {
    (alpha >> 4) * 17
}

impl Texture {
    /// Adopt a decoded archive image.
    ///
    /// `None` for a record that carries no mode word, which is every class A
    /// record. That is not a limitation to work around: class A has no
    /// signature, indexes an external `PAL` table, and fails the residency
    /// builder's class gate, so it never enters the runtime model texture table
    /// at all. Defaulting its mode word to zero here would invent a
    /// normalisation path for a record class the model path never reaches.
    pub fn from_decoded(decoded: &mercs_assets::texture::DecodedTexture) -> Option<Self> {
        let mode_word = decoded.mode_word?;
        let image = &decoded.image;
        let texels = image
            .pixels
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2], device_alpha(p[3])])
            .collect();
        Some(Self {
            width: image.width,
            height: image.height,
            mode_word,
            texels,
        })
    }

    /// Whether this image's alpha channel means anything.
    ///
    /// **The recovered selector is `mode != 0`**, which is the same test
    /// [`Normalisation`] turns on and is the runtime submitter's own choice of
    /// the alpha-carrying colour-table variant — see
    /// `mercs_formats::cel::EmbeddedTable::alpha_variant_selector`. It is not
    /// `mode & 1`, and the two disagree on exactly the shipped records with
    /// `mode == 2`.
    ///
    /// **A blanket "alpha zero means transparent" test is wrong**, and wrong in
    /// a way that looks plausible: 110 of the 154 images a city mission loads
    /// have alpha zero on *every* texel, because a record that does not carry
    /// alpha simply leaves the channel unset. Keying on that blanks the
    /// majority of the world — a Sentinel went from 17% of the frame to 1%.
    #[must_use]
    pub fn carries_alpha(&self) -> bool {
        self.mode_word != 0
    }

    /// What this image asks for on its own. A face asks
    /// [`Texture::normalisation_on`] instead, because one channel overrides it.
    pub fn normalisation(&self) -> Normalisation {
        if self.mode_word != 0 {
            Normalisation::RebasedByDimension
        } else {
            Normalisation::ByDimensionLessOne
        }
    }

    /// What a face on `biased_channel` takes, which is this image's own path
    /// unless the channel is [`ANIMATED_SKY_CHANNEL`].
    pub fn normalisation_on(&self, biased_channel: u16) -> Normalisation {
        if biased_channel == ANIMATED_SKY_CHANNEL {
            Normalisation::ByDimensionLessOne
        } else {
            self.normalisation()
        }
    }

    fn texel_count(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }

    /// Whether the texel array matches the declared dimensions. A caller that
    /// builds one of these from a decoded record should assert this rather than
    /// let [`Texture::sample_wrapped`] fall back.
    pub fn is_consistent(&self) -> bool {
        self.width > 0 && self.height > 0 && self.texels.len() == self.texel_count()
    }

    /// Sample at a **normalised** coordinate pair, wrapping in both axes.
    ///
    /// Two choices here are not recovered and are labelled rather than hidden:
    ///
    /// - **the filter is nearest-neighbour, and that is a divergence.** The
    ///   DirectDraw plugin sets `D3DRENDERSTATE_TEXTUREMAG` and `TEXTUREMIN` to
    ///   `D3DFILTER_LINEAR` for both of the two submission modes the model path
    ///   issues, so the original asks its device for bilinear filtering. What is
    ///   *not* established is how a device blends across the transparency key of
    ///   a palettised image, and blending a keyed texel into its neighbours is a
    ///   visible decision rather than a detail. Nearest is the choice that
    ///   invents nothing; what would settle it is reading a device's own
    ///   filtering path, which is below the plugin boundary this project has
    ///   traced.
    /// - **the texel-centre convention is `floor(coordinate * extent)`.** Where
    ///   a device places the sample point relative to a texel's centre is a
    ///   device convention and was not recovered. This one is the convention
    ///   that makes a coordinate of exactly `k / extent` select texel `k`.
    /// - **there is no mip-mapping, and that is a divergence with a visible
    ///   consequence.** The Glide plugin sets a mip-map mode at device start-up
    ///   and the DirectDraw one sets a minification filter per mode, so the
    ///   original does reduce. Point-sampling a minified surface aliases
    ///   instead: a face tiling its image a hundred times across a few screen
    ///   pixels produces sparkle that a reduced image would not. Nothing about
    ///   *which* reduction the original performs was recovered — it is below the
    ///   plugin boundary — and inventing one would put a filter kernel into a
    ///   reproduction with no evidence behind it.
    ///
    /// A non-finite coordinate selects texel zero. That case is reachable —
    /// [`normalise_face`] divides by `dimension - 1`, which is zero for a
    /// one-texel axis — and the original's arithmetic produces an infinity
    /// there too. What its *device* then samples is not established, so this is
    /// a guard against a panic rather than a reproduction of a behaviour.
    pub fn sample_wrapped(&self, u: f32, v: f32) -> [u8; 4] {
        if !self.is_consistent() {
            return [0, 0, 0, 255];
        }
        let x = usize::from(wrap_axis(u, self.width));
        let y = usize::from(wrap_axis(v, self.height));
        self.texels[y * usize::from(self.width) + x]
    }
}

/// Reduce one normalised coordinate to a texel index in `0..extent`.
///
/// `rem_euclid` rather than `%` because a negative coordinate must wrap to the
/// far edge rather than mirroring; the archive holds no negative texel
/// coordinate, but clipping interpolates and a caller may hand one in.
fn wrap_axis(coordinate: f32, extent: u16) -> u16 {
    debug_assert!(extent > 0);
    let scaled = coordinate * f32::from(extent);
    if !scaled.is_finite() {
        return 0;
    }
    let wrapped = scaled.floor().rem_euclid(f32::from(extent));
    // `rem_euclid` can return the divisor itself for inputs a hair below zero,
    // so the clamp is load-bearing rather than defensive tidiness.
    (wrapped as u16).min(extent - 1)
}

/// Normalise one polygon's texel run in place, by the image it binds.
///
/// This is `0x10001081` in `mercsw.dll`: the engine rewrites the vertex array
/// immediately before submission, and the image's mode word chooses between two
/// different instruction sequences in two different branches.
///
/// ```text
/// mode != 0:  vmin = min(v) over this polygon
///             u = u / w
///             v = (v - vmin) / h
/// mode == 0:  u = u / (w - 1)
///             v = v / (h - 1)
/// ```
///
/// …with one channel exempt from the selector entirely. See
/// [`ANIMATED_SKY_CHANNEL`], which is the sky's own, and which the cloud sheet
/// of every shipped `skydome` names while binding a mode-3 image.
///
/// Three things about it are easy to get wrong and each changes the picture:
///
/// - **one path divides by the dimension and the other by the dimension minus
///   one.** They are not a transcription of each other;
/// - **the rebasing touches `v` alone.** `u` keeps its absolute value, so a
///   mode-nonzero face still tiles horizontally while its vertical origin is
///   pinned. *Why* is not established; it is a real behavioural difference
///   between the two image classes and ignoring it misplaces every alpha-keyed
///   decal;
/// - **`vmin` belongs to the polygon being submitted, not to the model.** It is
///   computed over the run, used, and stored nowhere, so it must be taken after
///   clipping has produced the final corner list. Taking it from the source
///   face gives a different answer for any face the view cuts.
///
/// # The animated sky channel's two extra terms
///
/// On [`ANIMATED_SKY_CHANNEL`] and nowhere else, `sky` is applied to the
/// quotient. The order is read off `0x1000124C`–`0x100012C9` and is not
/// interchangeable — the scroll is added **before** the rotation, so the drift
/// turns with the viewer along with everything else on the sheet:
///
/// ```text
/// u = u / (w - 1)                 /* path B, which the channel always takes */
/// v = v / (h - 1)
/// u += scroll_u                   /* 0x10001282 */
/// v += scroll_v                   /* 0x10001294 */
/// theta = -heading * pi / 180     /* 0x100010DF, negated at 0x100010E2 */
/// rotate (u, v) about (0.5, 0.5) by theta
/// ```
///
/// The rotation is `0x10001000`, which takes `(cos, sin, &u, &v, scale)` and
/// turns about `scale * 0.5` with `scale` passed as `1.0` — so the centre is the
/// image's own middle, not the polygon's.
pub fn normalise_face(
    texture: &Texture,
    biased_channel: u16,
    sky: SkyAnimation,
    texels: &mut [[f32; 2]],
) {
    let width = f32::from(texture.width);
    let height = f32::from(texture.height);
    match texture.normalisation_on(biased_channel) {
        Normalisation::RebasedByDimension => {
            // Seeded at `1.0e9` in the original rather than at the first
            // corner, so an empty run leaves that seed behind. An empty run
            // cannot reach a rasteriser, but the seed is reproduced rather than
            // replaced by an `Option` so the arithmetic matches.
            let mut minimum = 1.0e9f32;
            for pair in texels.iter() {
                if pair[1] < minimum {
                    minimum = pair[1];
                }
            }
            for pair in texels.iter_mut() {
                pair[0] /= width;
                pair[1] = (pair[1] - minimum) / height;
            }
        }
        Normalisation::ByDimensionLessOne => {
            for pair in texels.iter_mut() {
                pair[0] /= width - 1.0;
                pair[1] /= height - 1.0;
            }
        }
    }
    if biased_channel == ANIMATED_SKY_CHANNEL {
        animate_sky(sky, texels);
    }
}

/// Where the sky's rotation turns, in normalised texture space.
///
/// `0x10001000` multiplies its `scale` argument by the `0.5` at `0x10087000`,
/// and the sky's call site passes `1.0`, so the centre is the middle of the
/// image rather than anything belonging to the polygon.
const SKY_ROTATION_CENTRE: f32 = 0.5;

/// Add the scroll and turn the pair about the image's centre.
///
/// Split out of [`normalise_face`] because it is the *only* thing in this module
/// that is per-frame rather than per-face, and because it applies after either
/// normalisation path in principle while the channel that reaches it can only
/// ever have taken one of them.
fn animate_sky(sky: SkyAnimation, texels: &mut [[f32; 2]]) {
    // Negated, at `0x100010E2`. A viewer turning to the right must see the
    // sheet turn to the left over their head, which is the same sign relation
    // the panorama ring gets for free by being geometry.
    let theta = -sky.heading_degrees.to_radians();
    let (sine, cosine) = theta.sin_cos();
    for pair in texels.iter_mut() {
        let u = pair[0] + sky.scroll[0];
        let v = pair[1] + sky.scroll[1];
        let du = u - SKY_ROTATION_CENTRE;
        let dv = v - SKY_ROTATION_CENTRE;
        pair[0] = cosine * du - sine * dv + SKY_ROTATION_CENTRE;
        pair[1] = cosine * dv + sine * du + SKY_ROTATION_CENTRE;
    }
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

    /// Any biased channel that is not the sky's. Every test below is about the
    /// mode word, and naming the channel keeps that visible.
    const ORDINARY_CHANNEL: u16 = 0x16C;

    fn image(width: u16, height: u16, mode_word: u16) -> Texture {
        let texels = (0..usize::from(width) * usize::from(height))
            .map(|i| [i as u8, 0, 0, 255])
            .collect();
        Texture {
            width,
            height,
            mode_word,
            texels,
        }
    }

    /// The device keeps the archive alpha's high nibble and no more, so a
    /// transparency of 240 is nothing, 225 is one level, and 0 is opaque.
    #[test]
    fn a_texel_has_the_alpha_nibble_the_shipped_device_computes() {
        for (transparency, expected) in [
            (0u8, 255u8),
            (15, 255),
            (16, 238),
            (225, 17),
            (239, 17),
            (240, 0),
            (255, 0),
        ] {
            let archive_alpha = 255 - transparency;
            assert_eq!(
                device_alpha(archive_alpha),
                expected,
                "transparency {transparency}"
            );
            // The device's own form of the same arithmetic.
            assert_eq!(
                u16::from(device_alpha(archive_alpha)),
                (15 - u16::from(transparency >> 4)) * 17
            );
        }
    }

    /// The selector is `mode != 0`, and the 45 shipped records at mode 2 are the
    /// whole reason it cannot be written as a bit test.
    fn the_normalisation_path_follows_mode_not_its_low_bit() {
        for (mode, expected) in [
            (0u16, Normalisation::ByDimensionLessOne),
            (1, Normalisation::RebasedByDimension),
            (2, Normalisation::RebasedByDimension),
            (3, Normalisation::RebasedByDimension),
            (7, Normalisation::RebasedByDimension),
        ] {
            assert_eq!(image(4, 4, mode).normalisation(), expected, "mode {mode}");
        }
    }

    /// Path B is `value / (dimension - 1)`, which is what makes a face whose
    /// maximum halfword is 63 span a 64-texel image exactly once. The corpus
    /// histogram piles up on multiples of 63 for the same reason.
    fn path_b_divides_by_the_dimension_less_one() {
        let texture = image(64, 64, 0);
        let mut texels = [[0.0, 0.0], [63.0, 63.0], [126.0, 31.5]];
        normalise_face(&texture, ORDINARY_CHANNEL, SkyAnimation::STILL, &mut texels);
        assert_eq!(texels[0], [0.0, 0.0]);
        assert_eq!(texels[1], [1.0, 1.0], "63 of 64 must land exactly on 1.0");
        assert_eq!(texels[2], [2.0, 0.5], "126 is two tiles, not a clamp");
    }

    /// Path A divides by the dimension itself and rebases V alone. Both halves
    /// are asserted in one test because getting either right on its own is not
    /// the behaviour.
    fn path_a_divides_by_the_dimension_and_rebases_v_alone() {
        let texture = image(64, 32, 3);
        let mut texels = [[64.0, 40.0], [128.0, 8.0], [0.0, 72.0]];
        normalise_face(&texture, ORDINARY_CHANNEL, SkyAnimation::STILL, &mut texels);
        // U keeps its absolute value: 64/64, 128/64, 0/64.
        assert_eq!(texels[0][0], 1.0);
        assert_eq!(texels[1][0], 2.0);
        assert_eq!(texels[2][0], 0.0);
        // V is rebased on this polygon's own minimum, which is 8.
        assert_eq!(texels[0][1], 1.0);
        assert_eq!(texels[1][1], 0.0);
        assert_eq!(texels[2][1], 2.0);
    }

    /// `vmin` is a property of the run handed in, so the same corner normalises
    /// differently depending on what it is submitted with. That is the whole
    /// content of "per polygon, at draw time", and a test that only ever passes
    /// one run cannot see it.
    #[test]
    fn path_a_rebasing_follows_the_run_it_is_given() {
        let texture = image(16, 16, 1);
        let mut alone = [[0.0, 32.0]];
        let mut with_a_lower_corner = [[0.0, 32.0], [0.0, 16.0]];
        normalise_face(&texture, ORDINARY_CHANNEL, SkyAnimation::STILL, &mut alone);
        normalise_face(
            &texture,
            ORDINARY_CHANNEL,
            SkyAnimation::STILL,
            &mut with_a_lower_corner,
        );
        assert_eq!(alone[0][1], 0.0, "its own minimum, so it rebases to zero");
        assert_eq!(
            with_a_lower_corner[0][1], 1.0,
            "the run's minimum is 16, so 32 is one image below it"
        );
    }

    /// **The channel can override the mode word, on exactly one channel.** A
    /// mode-3 image would otherwise rebase; on the sky's channel it does not,
    /// and the whole point is that the two disagree.
    #[test]
    fn the_animated_sky_channel_takes_path_b_whatever_its_image_says() {
        let texture = image(64, 32, 3);
        assert_eq!(
            texture.normalisation(),
            Normalisation::RebasedByDimension,
            "the image on its own asks for path A, or this test proves nothing"
        );
        assert_eq!(
            texture.normalisation_on(ANIMATED_SKY_CHANNEL),
            Normalisation::ByDimensionLessOne
        );

        // The corner that carries the run's minimum V. Under path A it would
        // rebase to zero; under path B it keeps its own value over `h - 1`.
        let mut texels = [[63.0, 62.0], [63.0, 124.0]];
        normalise_face(
            &texture,
            ANIMATED_SKY_CHANNEL,
            SkyAnimation::STILL,
            &mut texels,
        );
        assert_eq!(texels[0], [1.0, 2.0], "63/(64-1) and 62/(32-1)");
        assert_eq!(texels[1], [1.0, 4.0]);
    }

    /// The rule is the channel and nothing near it, so its neighbours must be
    /// ordinary. `0x18D` and `0x18C` sit next to each other in a shipped
    /// skydome and only one of them is the sky.
    fn the_sky_rule_is_one_channel_and_not_a_range() {
        let texture = image(64, 32, 3);
        for channel in [0x18B, 0x18D, 0x08C, 0x28C] {
            assert_eq!(
                texture.normalisation_on(channel),
                Normalisation::RebasedByDimension,
                "channel {channel:#05x} is not the sky's"
            );
        }
    }

    /// Path B leaves U alone, so this must not be confused with path A's
    /// asymmetry: there is no rebasing on this path at all.
    fn path_b_does_not_rebase() {
        let texture = image(9, 9, 0);
        let mut texels = [[8.0, 16.0], [8.0, 8.0]];
        normalise_face(&texture, ORDINARY_CHANNEL, SkyAnimation::STILL, &mut texels);
        assert_eq!(texels[1][1], 1.0, "8 of 9 is exactly one image, not zero");
    }

    fn sampling_wraps_rather_than_clamping() {
        let texture = image(4, 1, 0);
        let first = texture.sample_wrapped(0.0, 0.0);
        // One whole image further along must return to the same texel; a
        // clamping sampler returns the last one instead.
        assert_eq!(texture.sample_wrapped(1.0, 0.0), first);
        assert_eq!(texture.sample_wrapped(300.0, 0.0), first);
        assert_ne!(texture.sample_wrapped(0.75, 0.0), first);
        assert_eq!(
            texture.sample_wrapped(0.75, 0.0),
            texture.sample_wrapped(1.75, 0.0)
        );
    }

    /// Not a hypothetical: a face may address its image several hundred times
    /// over, which is exactly the measurement that made the earlier reading
    /// reject texel coordinates.
    fn a_coordinate_hundreds_of_images_out_still_selects_a_texel() {
        let texture = image(64, 64, 0);
        // 18,900 is the archive's largest halfword; over a 64-texel image at
        // path B that is 18900/63 = 300 images.
        let far = 18_900.0 / 63.0;
        assert_eq!(
            texture.sample_wrapped(far, 0.0),
            texture.sample_wrapped(0.0, 0.0)
        );
    }

    fn a_negative_coordinate_wraps_to_the_far_edge_rather_than_mirroring() {
        let texture = image(4, 1, 0);
        assert_eq!(
            texture.sample_wrapped(-0.25, 0.0),
            texture.sample_wrapped(0.75, 0.0)
        );
    }

    fn a_non_finite_coordinate_selects_texel_zero_rather_than_panicking() {
        let texture = image(4, 4, 0);
        let zero = texture.sample_wrapped(0.0, 0.0);
        assert_eq!(texture.sample_wrapped(f32::INFINITY, 0.0), zero);
        assert_eq!(texture.sample_wrapped(f32::NAN, f32::NAN), zero);
    }

    fn an_image_whose_texels_do_not_match_its_dimensions_does_not_index_out_of_range() {
        let broken = Texture {
            width: 8,
            height: 8,
            mode_word: 0,
            texels: vec![[1, 2, 3, 4]],
        };
        assert!(!broken.is_consistent());
        assert_eq!(broken.sample_wrapped(0.5, 0.5), [0, 0, 0, 255]);
    }

    /// A still animation is the identity, so every pass that draws no sky is
    /// unaffected by the channel existing at all.
    fn a_still_sky_leaves_the_coordinates_alone() {
        let texture = image(65, 33, 0);
        let mut animated = [[64.0, 32.0], [0.0, 16.0]];
        let mut plain = animated;
        normalise_face(
            &texture,
            ANIMATED_SKY_CHANNEL,
            SkyAnimation::STILL,
            &mut animated,
        );
        normalise_face(&texture, ORDINARY_CHANNEL, SkyAnimation::STILL, &mut plain);
        assert_eq!(animated, plain);
    }

    /// **The tests' audit, 2026-12-09: 11 tests folded into one table** of
    /// independent rows (the normalisation and the wrapped sampling of an `image`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_texture_facts_over_one_image() {
        run_rows(&[
            (
                "the_normalisation_path_follows_mode_not_its_low_bit",
                the_normalisation_path_follows_mode_not_its_low_bit,
            ),
            (
                "path_b_divides_by_the_dimension_less_one",
                path_b_divides_by_the_dimension_less_one,
            ),
            (
                "path_a_divides_by_the_dimension_and_rebases_v_alone",
                path_a_divides_by_the_dimension_and_rebases_v_alone,
            ),
            (
                "the_sky_rule_is_one_channel_and_not_a_range",
                the_sky_rule_is_one_channel_and_not_a_range,
            ),
            ("path_b_does_not_rebase", path_b_does_not_rebase),
            (
                "sampling_wraps_rather_than_clamping",
                sampling_wraps_rather_than_clamping,
            ),
            (
                "a_coordinate_hundreds_of_images_out_still_selects_a_texel",
                a_coordinate_hundreds_of_images_out_still_selects_a_texel,
            ),
            (
                "a_negative_coordinate_wraps_to_the_far_edge_rather_than_mirroring",
                a_negative_coordinate_wraps_to_the_far_edge_rather_than_mirroring,
            ),
            (
                "a_non_finite_coordinate_selects_texel_zero_rather_than_panicking",
                a_non_finite_coordinate_selects_texel_zero_rather_than_panicking,
            ),
            (
                "an_image_whose_texels_do_not_match_its_dimensions_does_not_index_out_of_range",
                an_image_whose_texels_do_not_match_its_dimensions_does_not_index_out_of_range,
            ),
            (
                "a_still_sky_leaves_the_coordinates_alone",
                a_still_sky_leaves_the_coordinates_alone,
            ),
        ]);
    }

    /// **The scroll shifts both axes and nothing else does.** With no rotation
    /// the offsets land on the coordinates unchanged, which is the arithmetic
    /// before the turn is folded in.
    #[test]
    fn the_scroll_offsets_both_axes() {
        let texture = image(65, 33, 0);
        let mut texels = [[64.0, 32.0]];
        normalise_face(
            &texture,
            ANIMATED_SKY_CHANNEL,
            SkyAnimation {
                scroll: [0.25, -0.5],
                heading_degrees: 0.0,
                keyed: true,
            },
            &mut texels,
        );
        // 64/(65-1) = 1.0 and 32/(33-1) = 1.0, then the offsets.
        assert!((texels[0][0] - 1.25).abs() < 1e-6, "u {}", texels[0][0]);
        assert!((texels[0][1] - 0.5).abs() < 1e-6, "v {}", texels[0][1]);
    }

    /// **The rotation turns about the image's centre, not about the origin.**
    /// A coordinate sitting exactly on `(0.5, 0.5)` is the fixed point, and any
    /// other centre would move it.
    #[test]
    fn the_rotation_leaves_the_image_centre_alone() {
        let texture = image(3, 3, 0);
        // 1/(3-1) = 0.5 on both axes.
        let mut texels = [[1.0, 1.0]];
        normalise_face(
            &texture,
            ANIMATED_SKY_CHANNEL,
            SkyAnimation {
                scroll: [0.0, 0.0],
                heading_degrees: 37.0,
                keyed: true,
            },
            &mut texels,
        );
        assert!((texels[0][0] - 0.5).abs() < 1e-6, "u {}", texels[0][0]);
        assert!((texels[0][1] - 0.5).abs() < 1e-6, "v {}", texels[0][1]);
    }

    /// A quarter turn moves a corner to the next corner, and **the sign says
    /// which way**: the angle is negated, so a viewer turning to `+90` sends a
    /// point one quarter-turn the other way about the centre.
    #[test]
    fn a_quarter_turn_of_heading_turns_the_sheet_the_other_way() {
        let texture = image(3, 3, 0);
        // (0, 0.5): half a unit left of centre.
        let mut texels = [[0.0, 1.0]];
        normalise_face(
            &texture,
            ANIMATED_SKY_CHANNEL,
            SkyAnimation {
                scroll: [0.0, 0.0],
                heading_degrees: 90.0,
                keyed: true,
            },
            &mut texels,
        );
        // theta = -90 degrees: (du, dv) = (-0.5, 0) becomes
        // (cos t * du - sin t * dv, cos t * dv + sin t * du) = (0, 0.5).
        assert!((texels[0][0] - 0.5).abs() < 1e-6, "u {}", texels[0][0]);
        assert!((texels[0][1] - 1.0).abs() < 1e-6, "v {}", texels[0][1]);
    }

    /// **The scroll is inside the rotation, not outside it.** The order is
    /// recovered and the two are not interchangeable: a drift applied after the
    /// turn would run in a fixed direction on screen whatever the pilot faced.
    #[test]
    fn the_scroll_is_applied_before_the_rotation() {
        let texture = image(3, 3, 0);
        let animation = SkyAnimation {
            scroll: [0.5, 0.0],
            heading_degrees: 90.0,
            keyed: true,
        };
        let mut together = [[1.0, 1.0]];
        normalise_face(&texture, ANIMATED_SKY_CHANNEL, animation, &mut together);

        // Scrolled first, the centre coordinate moves to (1.0, 0.5), which is
        // half a unit right of centre, and the quarter turn carries it down to
        // (0.5, 0.0). Rotating first would leave the centre fixed and the
        // scroll would then land it at (1.0, 0.5) — a different point, which is
        // what makes this an ordering test rather than a restatement.
        assert!((together[0][0] - 0.5).abs() < 1e-6, "u {}", together[0][0]);
        assert!((together[0][1] - 0.0).abs() < 1e-6, "v {}", together[0][1]);
    }

    /// And the animation reaches **only** the sky's channel.
    #[test]
    fn an_ordinary_channel_is_not_animated() {
        let texture = image(65, 33, 0);
        let mut texels = [[64.0, 32.0]];
        normalise_face(
            &texture,
            ORDINARY_CHANNEL,
            SkyAnimation {
                scroll: [0.25, 0.25],
                heading_degrees: 45.0,
                keyed: true,
            },
            &mut texels,
        );
        assert_eq!(texels[0], [1.0, 1.0]);
    }
}
