//! **The clouds' volume** (ADR 0263, `MERCS_SKY_CLOUDS=volume`, an
//! evaluation, off by default; `sky_volume.wgsl`): the modern sky's low
//! layer marched as a volume at a quarter of the view's resolution with
//! last frame's result reprojected, in a compute pass of its own ahead of
//! the world's pass, and laid over the sky by a pipeline of its own (the
//! modern sky's shader with the volume in the march's place,
//! [`composite_source`]).
//!
//! **Nothing of it exists unless the lever asks**: its pipelines, its
//! volumes and its images are made on the first modern sky recorded with
//! `CloudTechnique::Volume`, and the default's sky, shader text, blocks
//! and frames are untouched.
//!
//! **One view a pass**: the first modern sky recorded in a pass takes the
//! volume; any other in the same pass (a second eye, a mirror) draws the
//! march, as `MERCS_SKY_CLOUDS=march` would, since the history is one
//! view's. VR's two eyes would need a history each.
//!
//! **What it holds** ([`memory`]): a shape volume of 128 cubed and a detail
//! volume of 32 cubed (RGBA8), baked on the device when the volume is first
//! made; a copy of the modern sky's noise image, whose pattern the volume's
//! cover is (so its clouds stand where the sheets' do); and at a quarter of
//! the view, the march's result and two of the resolve's (RGBA16F, a
//! colour and a distance each).
//!
//! **Its levers, for the evaluation's split of the cost** (read once):
//! `MERCS_SKY_VOLUME_STEPS` (32; 48 the first version), `MERCS_SKY_VOLUME_LIGHT` (2; 4),
//! `MERCS_SKY_VOLUME_DETAIL=off`, `MERCS_SKY_VOLUME_RESOLVE=off` (the
//! march drawn as it is, no history), `MERCS_SKY_VOLUME_BLEND` (0.12, this
//! frame's share), `MERCS_SKY_VOLUME_BLOCK` (4: a ray's block, pixels a
//! side, 2 to 8), `MERCS_SKY_VOLUME_LIFT` (the key light scattered many
//! times into a thick cloud's base), `MERCS_SKY_VOLUME_HISTORY=cubic` (last
//! frame's result read by a Catmull-Rom filter, bilinear otherwise). The
//! owner's checklist 8 notes as candidates, off unless asked
//! ([`march_source`]): `MERCS_SKY_VOLUME_UNDERSIDE=<share>`,
//! `MERCS_SKY_VOLUME_COVER=<cover>`, `MERCS_SKY_VOLUME_PEAKS=on`. For the
//! cost on the GTX 960 and the turn's smear (lane wr12-clouds5), also in the
//! text only when asked: `MERCS_SKY_VOLUME_EVERY=2|3` (a block marched once
//! in that many frames), `MERCS_SKY_VOLUME_CLAMP=<share>` (the history's
//! clamp, 0.25 flown); and `MERCS_SKY_VOLUME_REPROJECT=off` (the history
//! read where the same pixel stood). The owner's checklist 10 note on the
//! clouds' shape (lane wr13-clouds7), in the text only when asked:
//! `MERCS_SKY_VOLUME_FORM=on|<name>=<value>,...` ([`Form`]).
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{ModernSky, SkyFrame};
use mercs_render::math::Mat4;
use std::num::NonZeroU64;

/// The march, the resolve and the bakes.
pub const SOURCE: &str = include_str!("sky_volume.wgsl");
/// The composite's part, appended to the modern sky's shader.
pub const COMPOSITE: &str = include_str!("sky_volume_composite.wgsl");
/// The modern sky's call of the march, and the volume's in its place.
const MARCH_CALL: &str = "colour = slab(d, pixel, jitter, colour, sky);";
const VOLUME_CALL: &str = "colour = volume_clouds(in.clip.xy, d, colour, sky);";
/// The volumes' sides.
pub const SHAPE: u32 = 128;
pub const DETAIL: u32 = 32;
/// The march's and the resolve's block (`Volume`): two matrices and
/// twelve vec4s; the composite's (`VolumeView`): two vec4s.
/// Two rows past the flown text's struct: the form's
/// (`MERCS_SKY_VOLUME_FORM`), read only by its text.
const PARAMS: u64 = 2 * 64 + 14 * 16;
/// The probe's floats: eight vec4s.
const PROBE: u64 = 8 * 16;
const VIEW: u64 = 32;
/// The pattern's place wraps over this many repeats (`sky_modern.rs`'s
/// `PATTERN_REPEATS`).
const REPEATS: f32 = 100.0;

/// **The volume's composite shader**: the modern sky's, its march's call
/// replaced by the volume's, and the composite's part after it.
#[must_use]
pub fn composite_source() -> String {
    let base = super::modern::SHADER;
    assert_eq!(base.matches(MARCH_CALL).count(), 1, "the march's call");
    format!("{}{COMPOSITE}", base.replacen(MARCH_CALL, VOLUME_CALL, 1))
}

/// A distance-weighted reconstruction for review. Reduce the negative
/// lobes of the existing cubic filter near the horizon to limit dark
/// stair-step fringes. The central sample is already fetched. Generating
/// this variant separately leaves the approved Medium shader byte-identical.
fn distant_edges(source: String, enabled: bool) -> String {
    if !enabled {
        return source;
    }
    let central = "textureSampleLevel(volume_colour, volume_clamp, at12, 0.0)";
    assert_eq!(source.matches(central).count(), 1);
    source
        .replace(
            "fn volume_sample(texel:",
            "fn volume_sample(range_weight:f32, texel:",
        )
        .replace(
            "let c = volume_sample(texel,",
            "let c = volume_sample(1.0 - smoothstep(0.06,0.24,d.y),texel,",
        )
        .replace(
            &format!("sum += {central}"),
            &format!("let central = {central}; sum += central"),
        )
        .replace(
            "return sum / weight;",
            "return mix(sum / weight, central, 0.35 * range_weight);",
        )
}

/// **The march's text for the levers** (the checklist's candidates, ADR
/// 0263's amendment of 2026-12-10): [`SOURCE`] itself where none is asked,
/// so the volume he flew on checklist 8 compiles the same text; each
/// candidate's lines put in only when its lever asks (a branch left in the
/// text costs the GTX 960 even when it is never taken).
#[must_use]
pub fn march_source(settings: &Settings) -> std::borrow::Cow<'static, str> {
    let every = settings.every_marched();
    if settings.underside <= 0.0
        && settings.cover <= 0.0
        && !settings.peaks
        && every <= 1
        && settings.pad.is_none()
        && settings.form.is_none()
    {
        return std::borrow::Cow::Borrowed(SOURCE);
    }
    let mut text = SOURCE.to_owned();
    let mut put = |from: &str, to: &str, times: usize| {
        debug_assert_eq!(text.matches(from).count(), times, "{from}");
        text = text.replace(from, to);
    };
    if settings.form.is_some() {
        put(FORM_STRUCT, FORM_STRUCT_TO, 1);
        put(
            FORM_COVER_ANCHOR,
            &format!("{FORM_COVER_FN}{FORM_COVER_ANCHOR}"),
            1,
        );
        put(FORM_STEP, FORM_STEP_TO, 2);
        put(FLAT_DENSITY, "fn density_flat(", 1);
        put(LIGHT_ANCHOR, &format!("{FORM_FNS}{LIGHT_ANCHOR}"), 1);
        if settings.underside > 0.0 {
            put(FLAT_START, UNDER_START, 1);
        }
        for (from, to) in FORM_LIGHT {
            put(from, to, 1);
        }
    } else if settings.underside > 0.0 {
        put(FLAT_DENSITY, "fn density_flat(", 1);
        put(LIGHT_ANCHOR, &format!("{UNDER_FNS}{LIGHT_ANCHOR}"), 1);
        put(FLAT_START, UNDER_START, 1);
    }
    if settings.cover > 0.0 {
        put(COVER, COVER_TAKEN, 2);
    }
    if settings.peaks {
        for (from, to) in PEAKS_LINES {
            let to = if to == HELD_SPAN && settings.wr12.span {
                HELD_SPAN_WR12
            } else {
                to
            };
            put(from, to, 1);
        }
    }
    if settings.stagger_high() {
        // A shared R2 phase moves all cloud boundaries together. Give each
        // block its own starting point in the same sequence, as for Medium.
        // Keep the full footprint and independent along-ray jitter by default.
        put(
            "f32(frame % 256u)",
            "f32((frame + id.x * 37u + id.y * 61u) % 256u)",
            1,
        );
        if settings.high_jitter == HighJitter::Narrow {
            put(
                "let at = (vec2<f32>(id.xy) + sub)",
                "let at = (vec2<f32>(id.xy) + mix(vec2<f32>(0.5), sub, 0.5))",
                1,
            );
        }
    }
    if every > 1 {
        put(MARCH_HEAD, SHARE_HEAD, 1);
        if !settings.wr12.jitter {
            for (from, to) in JITTER_LINES {
                put(from, to, 1);
            }
        }
        put(NEIGHBOURS, SHARE_NEIGHBOURS, 1);
        if settings.stable_edges() {
            if !settings.wr12.jitter {
                put(
                    "let at = (vec2<f32>(id.xy) + sub)",
                    "let at = (vec2<f32>(id.xy) + mix(vec2<f32>(0.5), sub, 0.25))",
                    1,
                );
            }
            put(
                "    var out_far = far;",
                "    var out_far = far;\n    var used_history = false;",
                1,
            );
            put(
                BLEND_COLOUR,
                "out = mix(kept, c, w_now);\n                used_history = true;",
                1,
            );
            let span = if settings.peaks {
                "    if replace_unmarched { out_span = fallback_far.gb; }\n"
            } else {
                ""
            };
            put(
                "    textureStore(resolved_colour, g, out);",
                &format!("{REJECTED_HISTORY}{span}    textureStore(resolved_colour, g, out);"),
                1,
            );
        }
        if !settings.stable_edges() {
            put(BLEND_COLOUR, SHARE_BLEND_COLOUR, 1);
        }
        put(BLEND_FAR, SHARE_BLEND_FAR, 1);
        if settings.peaks {
            put(BLEND_SPAN, SHARE_BLEND_SPAN, 1);
        }
    }
    if settings.pad.is_some() {
        put(PAD, PAD_LEVER, 1);
    }
    std::borrow::Cow::Owned(text)
}

/// **A share of the blocks marched a frame** (`MERCS_SKY_VOLUME_EVERY=2`
/// or `3`, the owner's "fewer updates per second with tweening"): the march
/// runs one block in two (a checkerboard) or one in three (diagonals) each
/// frame, the blocks taking turns, and the resolve carries the rest from
/// the reprojected history, clamped to this frame's marched neighbours.
const MARCH_HEAD: &str = "fn march(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(v.info.xy);
";
const SHARE_HEAD: &str = "fn march(@builtin(global_invocation_id) id_share: vec3<u32>) {
    // **A share of the blocks a frame** (`MERCS_SKY_VOLUME_EVERY`): this
    // frame marches the blocks of its turn, one in `every` along each row,
    // the row's first moved one on each row and each frame.
    let every = u32(v.shape.y);
    let id = vec3<u32>(id_share.x * every + (id_share.y + u32(v.info.z)) % every, id_share.yz);
    let size = vec2<u32>(v.info.xy);
";
const NEIGHBOURS: &str = "    var low = c;
    var high = c;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let n = textureLoad(current_colour, clamp(g + vec2<i32>(x, y), vec2<i32>(0), size - 1), 0);
            low = min(low, n);
            high = max(high, n);
        }
    }
    var out = c;
";
const SHARE_NEIGHBOURS: &str = "    // **A share of the blocks a frame** (`MERCS_SKY_VOLUME_EVERY`): whether
    // this block was marched this frame (else its march is `every` frames
    // old, in another view), and the neighbourhood of the marched ones
    // alone; a block not marched takes the history, or where there is none
    // its old march held inside its marched neighbours.
    // Marched this frame where `x - y - frame` is a whole number of `every`
    // (the march's `id`): `m0` nought. Every neighbour is read, as unset,
    // and kept or not by a select, with no branch round its read and one
    // division a block (a read inside a branch is not issued with the
    // others).
    let every = i32(v.shape.y);
    let turn = i32(u32(v.info.z) % u32(every));
    let m0 = (g.x + (every - 1) * (g.y + turn)) % every;
    let fresh = m0 == 0;
    var low = select(vec4<f32>(1.0e9), c, fresh);
    var high = select(vec4<f32>(-1.0e9), c, fresh);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let n = textureLoad(current_colour, clamp(g + vec2<i32>(x, y), vec2<i32>(0), size - 1), 0);
            let m = m0 + x + (every - 1) * y;
            let marched = m == 0 || m == every || m == -every || m == 2 * every;
            low = select(low, min(low, n), marched);
            high = select(high, max(high, n), marched);
        }
    }
    let unmarched = low.a > high.a;
    low = select(low, c, unmarched);
    high = select(high, c, unmarched);
    let w_now = select(0.0, v.info.w, fresh);
    var out = select(clamp(c, low, high), c, fresh);
";
/// A skipped checkerboard block has no current ray. If reprojection fails
/// (for example at the leading edge of a turn), borrow a marched horizontal
/// neighbour rather than leaving colour and depth from the old screen pixel.
const REJECTED_HISTORY: &str = "    let replace_unmarched = !fresh && !used_history && size.x > 1;
    var fallback_far = vec4<f32>(0.0);
    if replace_unmarched {
        let neighbour = g + vec2<i32>(select(-1, 1, g.x == 0), 0);
        out = textureLoad(current_colour, neighbour, 0);
        fallback_far = textureLoad(current_far, neighbour, 0);
        out_far = fallback_far.r;
    }
";
const BLEND_COLOUR: &str = "out = mix(kept, c, v.info.w);";
const SHARE_BLEND_COLOUR: &str = "out = mix(kept, c, w_now);";
const BLEND_FAR: &str = "mix(hf, far, v.info.w)";
const SHARE_BLEND_FAR: &str = "mix(hf, far, w_now)";
const BLEND_SPAN: &str = "mix(held.gb, far_now.gb, v.info.w)";
const SHARE_BLEND_SPAN: &str = "mix(held.gb, far_now.gb, w_now)";
/// **The history's clamp** (`MERCS_SKY_VOLUME_CLAMP`, for the turn's smear):
/// how far past this frame's neighbourhood last frame's result may stand, a
/// share of the neighbourhood's range (0.25 flown).
const PAD: &str = "let pad = (high - low) * 0.25;";
const PAD_LEVER: &str = "let pad = (high - low) * v.extra.w;";

/// The undersides (`MERCS_SKY_VOLUME_UNDERSIDE`): the flat density renamed,
/// and the one with each cloud's own base in its name.
const FLAT_DENSITY: &str = "fn density(";
const LIGHT_ANCHOR: &str = "// Henyey-Greenstein, times four pi";
const UNDER_FNS: &str = "// **The density with the undersides** (`MERCS_SKY_VOLUME_UNDERSIDE`, the
// owner on checklist 8: \"clouds could be a bit less flat along the
// undersides\"; outback-australia's `cl_density_f`, \"the underside follows
// the noise: dense parts hang lower (dark bulges), thin parts lift\"): each
// cloud's base is its own, below the layer's where the shape noise is dense
// and the cover whole, above it where either is thin, by up to the lever's
// share of the layer's thickness; the profile runs from that base to the
// top as the flat density's runs from the layer's.
fn density(p: vec3<f32>, wc: f32, uv: vec2<f32>, detail: bool) -> f32 {
    if wc <= 0.0 {
        return 0.0;
    }
    let under = v.shape.x;
    let base = v.layer.x;
    let thick = v.layer.y;
    let span = v.place.x;
    let h = (p.y - base) / thick;
    let reach = mix(0.4, 1.0, wc);
    if h < -under || h >= reach {
        return 0.0;
    }
    let turn = v.place.w * 0.002;
    let q = vec3<f32>(uv.x * 2.0, (p.y - base) / span * 2.0 + turn, uv.y * 2.0);
    let s = textureSampleLevel(shape_volume, tiled, q, 0.0);
    let low = s.g * 0.625 + s.b * 0.25 + s.a * 0.125;
    let n = saturate1(remap(s.r, low - 1.0, 1.0, 0.0, 1.0));
    // Its base over the layer's, in shares of the thickness: at most 0.96
    // of `under` below it, 0.84 above.
    let b0 = -under * (1.2 * (n - 0.45) + 0.6 * (wc - 0.5));
    let ht = (h - b0) / (reach - b0);
    let pr = profile(ht);
    if pr <= 0.0 {
        return 0.0;
    }
    var d = saturate1(remap(n * pr, 1.0 - wc, 1.0, 0.0, 1.0)) * wc;
    if detail && d > 0.0 {
        let e = textureSampleLevel(detail_volume, tiled, q * 8.0, 0.0);
        let df = e.r * 0.625 + e.g * 0.25 + e.b * 0.125;
        let dm = mix(1.0 - df, df, saturate1(ht * 4.0));
        d = saturate1(remap(d, dm * 0.35, 1.0, 0.0, 1.0));
    }
    return d * v.layer.w;
}

";
/// The march's start: at the layer's base flown, that much lower with the
/// undersides.
const FLAT_START: &str = "    let t0 = base / d.y;
    let path = min(thick / d.y, thick * 8.0);
";
const UNDER_START: &str =
    "    // With the undersides a cloud's base may hang below the layer's: the
    // march starts that much lower.
    let drop = v.shape.x * thick;
    let t0 = max(base - drop, 0.0) / d.y;
    let path = min((thick + drop) / d.y, (thick + drop) * 8.0);
";
/// **The clouds' form** (`MERCS_SKY_VOLUME_FORM`, lane wr13-clouds7; the
/// owner on checklist 10: "The clouds also still look like big
/// marshmellows (very flat along their undersides) and I would like to
/// improve that too so that they look a bit more cloud like and varied in
/// size"): the uniform's two more rows, the density with a base of each
/// cloud's own, the cover's broad octave and the light under a base. Every
/// number is the uniform's ([`Form`]), so one text serves every candidate.
const FORM_STRUCT: &str = "    shape: vec4<f32>,\n}";
const FORM_STRUCT_TO: &str = "    shape: vec4<f32>,
    // **The clouds' form** (`MERCS_SKY_VOLUME_FORM`): x the broad octave's
    // swing of the cover; y its scale against the pattern's; z the cover's
    // edge, a width of the pattern; w the detail's erosion added at a base.
    form: vec4<f32>,
    // x how far a cloud's base lifts where its cover thins, in shares of
    // the layer's thickness; y the base's ramp, a share of the cloud's
    // height; z the sky's light let under a thin base; w how fast the key
    // light scattered into a base falls with the cloud towards the light.
    form2: vec4<f32>,
}";
const FORM_COVER_ANCHOR: &str = "// **The cover at `uv`**";
const FORM_COVER_FN: &str = "// **The cover's step with the broad octave** (`MERCS_SKY_VOLUME_FORM`):
// the pattern sampled again at a broader scale swings the cover from place
// to place, so the same pattern makes wide clouds merged in one place and
// small ones, or none, in another (gaps of every width); the step's edge
// widened, so a cloud thins over a wider rim.
fn form_cover(uv: vec2<f32>, lod: f32, cover: f32, shape: f32) -> f32 {
    let broad = textureSampleLevel(weather, tiled, uv * v.form.y + vec2<f32>(0.37, 0.61), max(lod + log2(v.form.y), 0.0));
    let here = cover + v.form.x * (fbm(broad) - 0.5);
    return smoothstep(1.0 - here, 1.0 - here + v.form.z, shape);
}

";
const FORM_STEP: &str =
    "    return vec2<f32>(smoothstep(1.0 - cover, 1.0 - cover + 0.22, shape), shape);\n";
const FORM_STEP_TO: &str = "    return vec2<f32>(form_cover(uv, lod, cover, shape), shape);\n";
const FORM_FNS: &str = "// **The density with each cloud's own base** (`MERCS_SKY_VOLUME_FORM`):
// as the undersides' (their share, `v.shape.x`, still hangs a dense part
// lower), and a cloud's base lifts where its cover thins (a small cloud,
// whose cover never comes whole, sits higher and shallower than a big one,
// and a big one's rim curls up), the base's ramp is deeper, and the detail
// erodes the base harder (wisps and hollows under it, not a cut plane).
fn form_profile(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    let up = smoothstep(0.0, v.form2.y, t);
    let x = saturate1((t - 0.35) / 0.65);
    return up * sqrt(max(1.0 - x * x, 0.0));
}

fn density(p: vec3<f32>, wc: f32, uv: vec2<f32>, detail: bool) -> f32 {
    if wc <= 0.0 {
        return 0.0;
    }
    let under = v.shape.x;
    let base = v.layer.x;
    let thick = v.layer.y;
    let span = v.place.x;
    let h = (p.y - base) / thick;
    let reach = mix(0.4, 1.0, wc);
    if h < -under || h >= reach {
        return 0.0;
    }
    let turn = v.place.w * 0.002;
    let q = vec3<f32>(uv.x * 2.0, (p.y - base) / span * 2.0 + turn, uv.y * 2.0);
    let s = textureSampleLevel(shape_volume, tiled, q, 0.0);
    let low = s.g * 0.625 + s.b * 0.25 + s.a * 0.125;
    let n = saturate1(remap(s.r, low - 1.0, 1.0, 0.0, 1.0));
    let b0 = v.form2.x * (1.0 - wc) - under * (1.2 * (n - 0.45) + 0.6 * (wc - 0.5));
    let ht = (h - b0) / max(reach - b0, 0.05);
    let pr = form_profile(ht);
    if pr <= 0.0 {
        return 0.0;
    }
    var d = saturate1(remap(n * pr, 1.0 - wc, 1.0, 0.0, 1.0)) * wc;
    if detail && d > 0.0 {
        let e = textureSampleLevel(detail_volume, tiled, q * 8.0, 0.0);
        let df = e.r * 0.625 + e.g * 0.25 + e.b * 0.125;
        let dm = mix(1.0 - df, df, saturate1(ht * 4.0));
        let erode = 0.35 + v.form.w * (1.0 - saturate1(ht * 3.0));
        d = saturate1(remap(d, dm * erode, 1.0, 0.0, 1.0));
    }
    return d * v.layer.w;
}

";
/// The light under a base (`MERCS_SKY_VOLUME_FORM`): the sky's light let
/// under a thin base, and the key light scattered into a base falling
/// faster with the cloud towards the light (a thick belly darker than a
/// thin rim).
const FORM_LIGHT: [(&str, &str); 2] = [
    (
        "        ambient_energy += w * mix(0.45, 1.0, h);\n",
        "        ambient_energy += w * mix(0.45 + v.form2.z * (1.0 - wc), 1.0, h);\n",
    ),
    (
        "            + lift * exp(-od * 0.03);\n",
        "            + lift * exp(-od * v.form2.w);\n",
    ),
];

/// **The clouds' form's numbers** (`MERCS_SKY_VOLUME_FORM`, lane
/// wr13-clouds7): `on` (or any word that names none) [`Form::PICK`];
/// `name=value` pairs by a comma, each over the pick's; `off`, `0` or unset
/// none (the text as flown). Names: `big`, `scale`, `edge`, `erode`,
/// `lift`, `ramp`, `glow`, `fall`, the uniform's `form` and `form2` in
/// order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    /// The broad octave's swing of the cover.
    pub big: f32,
    /// The broad octave's scale against the pattern's.
    pub scale: f32,
    /// The cover's edge, a width of the pattern (0.22 flown).
    pub edge: f32,
    /// The detail's erosion added at a base (0 flown).
    pub erode: f32,
    /// How far a base lifts where the cover thins, shares of the thickness.
    pub lift: f32,
    /// The base's ramp, a share of the cloud's height (0.2 flown).
    pub ramp: f32,
    /// The sky's light let under a thin base (0 flown).
    pub glow: f32,
    /// How fast the scattered key light falls into a base (0.03 flown).
    pub fall: f32,
}

impl Form {
    /// The flown form's numbers: with them the form's text draws as the
    /// flown (or the undersides') text does; a deck (an overcast) takes them.
    pub const FLOWN: Self = Self {
        big: 0.0,
        scale: 1.0,
        edge: 0.22,
        erode: 0.0,
        lift: 0.0,
        ramp: 0.2,
        glow: 0.0,
        fall: 0.03,
    };
    /// The proposed pick (lane wr13-clouds7's candidate E): the cover
    /// swung by the broad octave (clouds of several sizes, gaps of several
    /// widths), a cloud's rim lifted a little (small clouds sit higher and
    /// shallower, a big one's base curls up at its edge, its dome kept), the
    /// base eroded and its ramp deeper (wisps, not a cut plane), and the
    /// light under a base shaped by what lies above it. Candidate A, its
    /// rim lifted 0.6 and eroded 0.35, drew long flattened lenses.
    pub const PICK: Self = Self {
        big: 1.2,
        scale: 0.3,
        edge: 0.3,
        erode: 0.5,
        lift: 0.3,
        ramp: 0.35,
        glow: 0.25,
        fall: 0.15,
    };

    #[must_use]
    fn from_word(word: Option<&str>) -> Option<Self> {
        let word = word?.trim().to_ascii_lowercase();
        if matches!(word.as_str(), "" | "off" | "0") {
            return None;
        }
        let mut form = Self::PICK;
        for pair in word.split([',', ' ', ';']) {
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let Ok(x) = value.trim().parse::<f32>() else {
                continue;
            };
            match name.trim() {
                "big" => form.big = x.clamp(0.0, 4.0),
                "scale" => form.scale = x.clamp(0.05, 1.0),
                "edge" => form.edge = x.clamp(0.05, 0.6),
                "erode" => form.erode = x.clamp(0.0, 1.0),
                "lift" => form.lift = x.clamp(0.0, 1.5),
                "ramp" => form.ramp = x.clamp(0.05, 0.8),
                "glow" => form.glow = x.clamp(0.0, 0.55),
                "fall" => form.fall = x.clamp(0.0, 1.0),
                _ => {}
            }
        }
        Some(form)
    }

    /// The uniform's `form` and `form2`.
    #[must_use]
    fn floats(self) -> [f32; 8] {
        [
            self.big, self.scale, self.edge, self.erode, self.lift, self.ramp, self.glow, self.fall,
        ]
    }
}

/// The cover taken off (`MERCS_SKY_VOLUME_COVER`), in the march's cover and
/// the light march's.
const COVER: &str = "    let cover = v.layer.z;\n";
const COVER_TAKEN: &str = "    let cover = max(v.layer.z - v.shape.z, 0.0);\n";
/// **The spires in the cloud** (`MERCS_SKY_VOLUME_PEAKS`): the march keeps
/// where its cloud starts (its alpha past 0.03) and where it is mostly
/// opaque (its transmittance under 0.25), as outback-australia's
/// reduced-resolution march stores them, in the distance image's green and
/// blue; the resolve blends them as it blends the colour.
const PEAKS_LINES: [(&str, &str); 6] = [
    (
        "    var flash_energy = 0.0;\n",
        "    var flash_energy = 0.0;\n    var front = -1.0;\n    var back = -1.0;\n",
    ),
    (
        "        transmit *= 1.0 - a;\n",
        "        transmit *= 1.0 - a;
        if front < 0.0 && transmit < 0.97 {
            front = t;
        }
        if back < 0.0 && transmit < 0.25 {
            back = t;
        }
",
    ),
    (
        "    textureStore(march_far, g, vec4<f32>(weighted_t / alpha, 0.0, 0.0, 0.0) / 100000.0);",
        "    let end = t0 + path;
    let starts = select(end, front, front > 0.0);
    let opaque = select(end, back, back > 0.0);
    textureStore(march_far, g, vec4<f32>(weighted_t / alpha, starts, opaque, 0.0) / 100000.0);",
    ),
    (
        "    let far = textureLoad(current_far, g, 0).r;\n",
        "    let far_now = textureLoad(current_far, g, 0);
    let far = far_now.r;
    var out_span = far_now.gb;
",
    ),
    (HELD_FROM, HELD_SPAN),
    (
        "    textureStore(resolved_far, g, vec4<f32>(out_far, 0.0, 0.0, 0.0));",
        "    textureStore(resolved_far, g, vec4<f32>(out_far, out_span, 0.0));",
    ),
];

/// The resolve's read of last frame's distances, as flown.
const HELD_FROM: &str = "                let hf = textureLoad(history_far, clamp(vec2<i32>(texel), vec2<i32>(0), size - 1), 0).r;
                out_far = select(far, mix(hf, far, v.info.w), hf > 0.0);
";
/// **The span read again** (lane wr13-clouds6; the owner on checklist 10,
/// "an elastic shifting of the clouds that are displaying over the peaks"
/// and "a shimmer to the edges of the clouds as they pass over the mountain
/// peaks"): where the cloud starts and turns opaque, read from last frame's
/// result bilinear over the four texels round the point it stood at (those
/// that held a cloud), and kept where this frame's ray found none but the
/// colour keeps last frame's cloud. The nearest texel (lane wr12-clouds4's
/// form, [`HELD_SPAN_WR12`]) snaps a move of less than half a texel to no
/// move, so in a turn the span stood still on the screen while the colour
/// turned and caught up when the turn stopped; and a texel whose ray missed
/// a thin edge this frame lost its span while its colour kept the cloud,
/// so the peak behind it showed through for that frame.
const HELD_SPAN: &str = "                let held_near = textureLoad(history_far, clamp(vec2<i32>(texel), vec2<i32>(0), size - 1), 0);
                let hf = held_near.r;
                out_far = select(far, mix(hf, far, v.info.w), hf > 0.0);
                let corner_at = texel - vec2<f32>(0.5);
                let corner = vec2<i32>(floor(corner_at));
                let fw = corner_at - floor(corner_at);
                var gathered = vec2<f32>(0.0);
                var spun = 0.0;
                for (var i = 0; i < 4; i++) {
                    let o = vec2<i32>(i & 1, i >> 1u);
                    let s = textureLoad(history_far, clamp(corner + o, vec2<i32>(0), size - 1), 0);
                    let wb = mix(1.0 - fw.x, fw.x, f32(o.x)) * mix(1.0 - fw.y, fw.y, f32(o.y));
                    let ws = select(0.0, wb, s.g > 0.0);
                    gathered += s.gb * ws;
                    spun += ws;
                }
                let held = vec4<f32>(hf, gathered / max(spun, 1.0e-6), 0.0);
                let had = h.a > 0.002 && spun > 1.0e-6;
                let found = c.a > 0.002 && far_now.g > 0.0;
                out_span = select(select(far_now.gb, held.gb, had), mix(held.gb, far_now.gb, v.info.w), had && found);
";
/// Lane wr12-clouds4's read of the span (`MERCS_SKY_VOLUME_WR12=span`):
/// the nearest texel, and this frame's where either had no cloud.
const HELD_SPAN_WR12: &str = "                let held = textureLoad(history_far, clamp(vec2<i32>(texel), vec2<i32>(0), size - 1), 0);
                let hf = held.r;
                out_far = select(far, mix(hf, far, v.info.w), hf > 0.0);
                let both = c.a > 0.002 && h.a > 0.002 && held.g > 0.0 && far_now.g > 0.0;
                out_span = select(far_now.gb, mix(held.gb, far_now.gb, v.info.w), both);
";
/// **A block's own count for its jitter** (lane wr13-clouds6, with
/// `MERCS_SKY_VOLUME_EVERY`; the owner on checklist 10, the 960's setting
/// "visibly pauses its scroll about twice a second"): a block marched once
/// in `every` frames takes the R2 sequence of places in its block at its
/// own marches' count, `frame / every`, offset by a number of its own, and
/// the step jitter at that count. At the frame's count (lane
/// wr12-clouds5's form) a block of the checkerboard saw every second term:
/// across, two places half a block apart drifting a fiftieth a march, so
/// each class of the checkerboard crept up to half a block over about a
/// hundred frames and sprang back, the two classes up to a third of a
/// block apart; the own count alone moves every block together, and the
/// whole image swings more; the block's own offset keeps them apart.
const JITTER_LINES: [(&str, &str); 2] = [
    (
        "f32(frame % 256u)",
        "f32((frame / every + id.x * 37u + id.y * 61u) % 256u)",
    ),
    ("f32(frame % 64u)", "f32((frame / every) % 64u)"),
];

/// **Last night's forms back** (`MERCS_SKY_VOLUME_WR12=on`, or any of
/// `span`, `jitter`, `zoom` by a comma): each mend of lane wr13-clouds6
/// left out, for the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wr12 {
    /// The span read from the nearest texel ([`HELD_SPAN_WR12`]).
    pub span: bool,
    /// The share's jitter at the frame's count ([`JITTER_LINES`]).
    pub jitter: bool,
    /// No march of every block when the projection jumps
    /// ([`projection_jumped`]).
    pub zoom: bool,
}

impl Wr12 {
    #[must_use]
    fn from_word(word: Option<&str>) -> Self {
        let Some(word) = word else {
            return Self::default();
        };
        let word = word.trim().to_ascii_lowercase();
        if matches!(word.as_str(), "on" | "1" | "all") {
            return Self {
                span: true,
                jitter: true,
                zoom: true,
            };
        }
        let has = |name: &str| word.split(',').any(|w| w.trim() == name);
        Self {
            span: has("span"),
            jitter: has("jitter"),
            zoom: has("zoom"),
        }
    }
}

/// **The projection jumped** (lane wr13-clouds6; the owner on checklist 10,
/// the 960's setting on `wol1scn1`: "a checkerboard pattern over the peaks
/// for a moment when returning to default zoom level"): the view's scale
/// across or up moved by more than a hundredth since last frame (a zoom),
/// so the view's edges hold no history and, with a share of the blocks
/// marched a frame, the blocks not marched would show their march of a
/// frame ago in the other zoom. That frame marches every block.
#[must_use]
pub fn projection_jumped(now: &Mat4, before: &Mat4) -> bool {
    let scale = |m: &Mat4, row: usize| {
        let r = &m.0[row * 4..row * 4 + 3];
        (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt()
    };
    (0..2).any(|row| {
        let (a, b) = (scale(now, row), scale(before, row));
        (a - b).abs() > 0.01 * a.abs().max(b.abs()).max(1.0e-6)
    })
}

/// High samples every block on every frame. MERCS_SKY_VOLUME_HIGH=off
/// restores the original coherent jitter. The "edge" comparison also
/// narrows the sample footprint to the central two pixels of each block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighJitter {
    Original,
    Staggered,
    Narrow,
}

/// The levers, read once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub steps: u32,
    pub light_steps: u32,
    pub detail: bool,
    pub resolve: bool,
    pub blend: f32,
    /// The extinction a world unit (a centimetre) at density one.
    pub extinction: f32,
    /// A ray's block, pixels a side.
    pub block: u32,
    /// The share of the key light scattered many times that reaches deep
    /// into a cloud.
    pub lift: f32,
    /// Last frame's result read by a Catmull-Rom filter (bilinear if not).
    pub cubic_history: bool,
    /// The deck's light (an overcast), times the weather's deck.
    pub deck: f32,
    /// How fast the deck's light falls with the cloud towards the light.
    pub deck_fall: f32,
    /// One ray's findings read back and said once (`MERCS_SKY_VOLUME_PROBE`).
    pub probe: bool,
    /// How far the pattern thins and thickens a deck (its bellies).
    pub bellies: f32,
    /// **The undersides** (`MERCS_SKY_VOLUME_UNDERSIDE`, `0..=0.5`; 0, the
    /// flat base flown on checklist 8): how far a dense cloud's base hangs
    /// below the layer's, a share of its thickness.
    pub underside: f32,
    /// **The cover taken off** a day of broken cloud
    /// (`MERCS_SKY_VOLUME_COVER`, `0..=0.5`; 0 as flown): the low layer's
    /// cover less this where the weather has no deck, so every such scene
    /// draws fewer and smaller clouds and an overcast keeps its deck.
    pub cover: f32,
    /// **The spires in the cloud** (`MERCS_SKY_VOLUME_PEAKS=on`): the
    /// distant spires keep the share of the volume's cloud that lies in
    /// front of them (outback-australia's composite against depth), so a
    /// cloud passes before or behind a peak by its distance; off, they draw
    /// over the cloud as flown.
    pub peaks: bool,
    /// **A share of the blocks marched a frame** (`MERCS_SKY_VOLUME_EVERY`,
    /// `1..=3`; 1 as flown): each block marched once in this many frames,
    /// the history carrying it between (with the resolve only).
    pub every: u32,
    /// **The history's clamp** (`MERCS_SKY_VOLUME_CLAMP`, `0..=100`; none,
    /// the flown 0.25): how far past this frame's neighbourhood last frame's
    /// result may stand, a share of the neighbourhood's range.
    pub pad: Option<f32>,
    /// **The reprojection** (`MERCS_SKY_VOLUME_REPROJECT=off`, for the
    /// turn's smear): off, last frame's result is read where the same pixel
    /// stood, the view's and the cloud's movement left out.
    pub reproject: bool,
    /// **Last night's forms back** (`MERCS_SKY_VOLUME_WR12`): lane
    /// wr13-clouds6's mends left out, each or all.
    pub wr12: Wr12,
    /// **The clouds' form** (`MERCS_SKY_VOLUME_FORM`, lane wr13-clouds7):
    /// none as flown.
    pub form: Option<Form>,
    /// The checklist 11 resolve for the 6-pixel checkerboard profile.
    pub stable_edges: bool,
    pub high_jitter: HighJitter,
}

// Only set at graphics activation. Examples without the game settings
// module keep their original layered sky. Keep explicit review overrides.
static PROFILE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn set_profile(level: u8) {
    PROFILE.store(level, std::sync::atomic::Ordering::Relaxed);
}
pub fn profile() -> u8 {
    PROFILE.load(std::sync::atomic::Ordering::Relaxed)
}
fn preset(level: u8, name: &str) -> Option<String> {
    if level == 0 {
        return None;
    }
    Some(
        match name {
            "MERCS_SKY_VOLUME_HIGH" if level == 2 && cfg!(target_os = "windows") => "on",
            "MERCS_SKY_VOLUME_BLOCK" => {
                if level == 1 {
                    "6"
                } else {
                    "4"
                }
            }
            "MERCS_SKY_VOLUME_EVERY" => {
                if level == 1 {
                    "2"
                } else {
                    "1"
                }
            }
            "MERCS_SKY_VOLUME_UNDERSIDE" => "0.25",
            "MERCS_SKY_VOLUME_COVER" => "0.04",
            "MERCS_SKY_VOLUME_HISTORY" => "cubic",
            "MERCS_SKY_VOLUME_PEAKS"
            | "MERCS_SKY_VOLUME_FORM"
            | "MERCS_SKY_VOLUME_STABLE_EDGES" => "on",
            _ => return None,
        }
        .to_owned(),
    )
}
impl Settings {
    #[must_use]
    pub fn from_words(get: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str| get(name).and_then(|v| v.trim().parse::<f32>().ok());
        let off = |name: &str| {
            get(name).is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0"))
        };
        Self {
            steps: number("MERCS_SKY_VOLUME_STEPS").map_or(32, |s| s.clamp(1.0, 256.0) as u32),
            light_steps: number("MERCS_SKY_VOLUME_LIGHT").map_or(2, |s| s.clamp(0.0, 12.0) as u32),
            detail: !off("MERCS_SKY_VOLUME_DETAIL"),
            resolve: !off("MERCS_SKY_VOLUME_RESOLVE"),
            blend: number("MERCS_SKY_VOLUME_BLEND").map_or(0.12, |b| b.clamp(0.01, 1.0)),
            extinction: number("MERCS_SKY_VOLUME_EXTINCTION").map_or(4.0e-4, |e| e.max(0.0)),
            block: number("MERCS_SKY_VOLUME_BLOCK").map_or(4, |b| b.clamp(2.0, 8.0) as u32),
            lift: number("MERCS_SKY_VOLUME_LIFT").map_or(LIFT, |l| l.clamp(0.0, 4.0)),
            cubic_history: get("MERCS_SKY_VOLUME_HISTORY")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("cubic")),
            deck: number("MERCS_SKY_VOLUME_DECK").map_or(DECK, |d| d.clamp(0.0, 8.0)),
            deck_fall: number("MERCS_SKY_VOLUME_DECK_FALL")
                .map_or(DECK_FALL, |k| k.clamp(0.0, 4.0)),
            probe: get("MERCS_SKY_VOLUME_PROBE")
                .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "1")),
            bellies: number("MERCS_SKY_VOLUME_BELLIES").map_or(BELLIES, |b| b.clamp(0.0, 1.0)),
            underside: number("MERCS_SKY_VOLUME_UNDERSIDE").map_or(0.0, |u| u.clamp(0.0, 0.5)),
            cover: number("MERCS_SKY_VOLUME_COVER").map_or(0.0, |c| c.clamp(0.0, 0.5)),
            peaks: get("MERCS_SKY_VOLUME_PEAKS")
                .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "1")),
            every: number("MERCS_SKY_VOLUME_EVERY").map_or(1, |e| e.clamp(1.0, 3.0) as u32),
            pad: number("MERCS_SKY_VOLUME_CLAMP").map(|p| p.clamp(0.0, 100.0)),
            reproject: !off("MERCS_SKY_VOLUME_REPROJECT"),
            wr12: Wr12::from_word(get("MERCS_SKY_VOLUME_WR12").as_deref()),
            form: Form::from_word(get("MERCS_SKY_VOLUME_FORM").as_deref()),
            stable_edges: !off("MERCS_SKY_VOLUME_STABLE_EDGES"),
            high_jitter: match get("MERCS_SKY_VOLUME_HIGH").as_deref() {
                Some("on") => HighJitter::Staggered,
                Some("edge") => HighJitter::Narrow,
                _ => HighJitter::Original,
            },
        }
    }

    /// The blocks' share marched a frame: one in this many, with the
    /// resolve only (without it the composite reads the march itself).
    #[must_use]
    pub fn every_marched(&self) -> u32 {
        if self.resolve { self.every.max(1) } else { 1 }
    }

    fn stagger_high(&self) -> bool {
        self.block == 4
            && self.every == 1
            && self.resolve
            && self.cubic_history
            && self.form.is_some()
            && !self.wr12.jitter
            && self.high_jitter != HighJitter::Original
    }

    fn stable_edges(&self) -> bool {
        self.stable_edges && self.block == 6 && self.every_marched() == 2
    }

    /// This frame's share in the resolve's blend for a block marched: with
    /// one block in `n` marched a frame, `1 - (1 - blend)^n`, so a block's
    /// history fades over as many frames as when every block is marched.
    #[must_use]
    pub fn blend_marched(&self) -> f32 {
        let n = self.every_marched();
        if n <= 1 {
            self.blend
        } else {
            1.0 - (1.0 - self.blend).powi(n as i32)
        }
    }

    /// The levers' (read once).
    pub(in crate::hardware) fn get() -> Self {
        static SETTINGS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        *SETTINGS.get_or_init(|| {
            Self::from_words(|name| std::env::var(name).ok().or_else(|| preset(profile(), name)))
        })
    }
}

/// The many-times-scattered key light's share, unless a lever says.
const LIFT: f32 = 0.3;
/// The deck's light's share, times the weather's deck (0 on a day of
/// broken cloud, so its clouds are as they were), unless a lever says.
const DECK: f32 = 1.0;
/// How fast the deck's light falls with the optical depth towards the
/// light, unless a lever says.
const DECK_FALL: f32 = 0.15;
/// How far a deck's pattern thins and thickens it, unless a lever says.
const BELLIES: f32 = 1.0;

/// The quarter image's size for a view of `width` by `height` pixels, a
/// ray a `block` of pixels a side.
#[must_use]
pub fn quarter(width: u32, height: u32, block: u32) -> [u32; 2] {
    [width.div_ceil(block).max(1), height.div_ceil(block).max(1)]
}

/// **The bytes the volume holds on the device** for a view of `width` by
/// `height`, a ray a `block` of pixels a side: what is made once, and the
/// quarter images.
#[must_use]
pub fn memory(width: u32, height: u32, block: u32) -> [(&'static str, u64); 4] {
    let [w, h] = quarter(width, height, block);
    let noise_2d = super::modern::MEMORY[0].1;
    [
        ("shape volume, 128 cube, RGBA8", u64::from(SHAPE).pow(3) * 4),
        (
            "detail volume, 32 cube, RGBA8",
            u64::from(DETAIL).pow(3) * 4,
        ),
        (
            "the noise image's copy, 256 square, RGBA8, with levels",
            noise_2d,
        ),
        (
            "quarter images: the march's and two resolves', a colour and a distance each, RGBA16F",
            u64::from(w) * u64::from(h) * 8 * 2 * 3,
        ),
    ]
}

/// One view's march, recorded with its modern sky and run ahead of the
/// world's pass.
struct Job {
    view_projection: Mat4,
    viewport: [f32; 4],
    sky: ModernSky,
}

/// Where last frame's march stood, for the reprojection.
struct Previous {
    view_projection: Mat4,
    offset: [f32; 2],
    height: f32,
    span: f32,
    size: [u32; 2],
}

/// The images at a quarter of a view, and their groups.
struct Targets {
    size: [u32; 2],
    viewport: [u32; 2],
    march: wgpu::BindGroup,
    /// Writing the resolve into 0 (reading 1), and into 1.
    resolve: [wgpu::BindGroup; 2],
    /// The composite over the resolve's 0, its 1, and the march's own.
    composite: [wgpu::BindGroup; 3],
    /// The spires' in the cloud, over the same three.
    spires: [wgpu::BindGroup; 3],
    _textures: Vec<wgpu::Texture>,
}

/// What the device holds for the volume.
pub(in crate::hardware) struct Volume {
    settings: Settings,
    march: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    march_layout: wgpu::BindGroupLayout,
    resolve_layout: wgpu::BindGroupLayout,
    composite: wgpu::RenderPipeline,
    composite_layout: wgpu::BindGroupLayout,
    /// The spires' group in the cloud (`MERCS_SKY_VOLUME_PEAKS`).
    spires_layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    view: wgpu::Buffer,
    shape: wgpu::TextureView,
    detail: wgpu::TextureView,
    weather: wgpu::TextureView,
    tiled: wgpu::Sampler,
    clamped: wgpu::Sampler,
    targets: Option<Targets>,
    previous: Option<Previous>,
    /// The frames marched, for the jitter.
    frame: u32,
    /// Which of [`Targets::composite`] the composite reads.
    newest: usize,
    pending: Option<Job>,
    /// The probe's buffer, its copy to read, and whether it was said.
    probe: wgpu::Buffer,
    probe_read: wgpu::Buffer,
    probed: bool,
}

/// Made on the first volume asked for; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    store: Option<Volume>,
    refused: bool,
}

fn uniform_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    size: u64,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

fn texture_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    dimension: wgpu::TextureViewDimension,
    filterable: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn storage_entry(
    binding: u32,
    format: wgpu::TextureFormat,
    dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: dimension,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 3],
    dimension: wgpu::TextureDimension,
    format: wgpu::TextureFormat,
    levels: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension,
        format,
        usage,
        view_formats: &[],
    })
}

fn view_of(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

fn compute(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    entry_point: &str,
) -> wgpu::ComputePipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry_point),
        bind_group_layouts: &[layout],
        push_constant_ranges: &[],
    });
    device.compute_pipeline_cached(&wgpu::ComputePipelineDescriptor {
        label: Some(entry_point),
        layout: Some(&pipeline_layout),
        module,
        entry_point: Some(entry_point),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// The column-major floats of a row-major matrix, as WGSL reads them.
fn columns(m: &Mat4, out: &mut Vec<f32>) {
    for column in 0..4 {
        for row in 0..4 {
            out.push(m.0[row * 4 + column]);
        }
    }
}

/// The nearer way round a wrap of [`REPEATS`] from `b` to `a`.
fn wrapped_difference(a: f32, b: f32) -> f32 {
    let d = a - b;
    d - REPEATS * (d / REPEATS).round()
}

fn history_matches(size: [u32; 2], span: f32, previous: &Previous) -> bool {
    previous.size == size && (previous.span - span).abs() <= 1.0e-3 * span.abs().max(1.0)
}

fn valid_previous<'a>(
    job: &Job,
    previous: Option<&'a Previous>,
    size: [u32; 2],
) -> Option<&'a Previous> {
    let span = job.sky.layers[0].span;
    previous.filter(|p| history_matches(size, span, p))
}

/// **The march's block** for a job, given last frame's place.
#[must_use]
fn params(
    job: &Job,
    previous: Option<&Previous>,
    size: [u32; 2],
    frame: u32,
    settings: Settings,
    every: u32,
) -> Vec<f32> {
    let mut floats = Vec::with_capacity((PARAMS / 4) as usize);
    let inverse = super::inverse(job.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    let inverse = Mat4(inverse.map(|v| v as f32));
    columns(&inverse, &mut floats);
    let low = job.sky.layers[0];
    let held = valid_previous(job, previous, size);
    // The reprojection off (`MERCS_SKY_VOLUME_REPROJECT=off`): last frame's
    // result read where the same pixel stood.
    columns(
        &held
            .filter(|_| settings.reproject)
            .map_or(job.view_projection, |p| p.view_projection),
        &mut floats,
    );
    let sky = &job.sky;
    match sky.sun {
        Some((direction, colour, _)) => {
            let d = direction.normalised();
            floats.extend([d.x, d.y, d.z, if sky.moon { 2.0 } else { 1.0 }]);
            floats.extend(colour);
        }
        None => floats.extend([0.0; 7]),
    }
    floats.push(sky.storm);
    floats.extend(sky.ambient);
    floats.push(sky.flash);
    floats.extend([low.height, low.thickness, low.cover, low.opacity]);
    floats.extend([low.span.max(1.0), low.offset[0], low.offset[1], sky.seconds]);
    match held {
        Some(_) if !settings.reproject => floats.extend([0.0, 0.0, 0.0, 1.0]),
        Some(p) => floats.extend([
            wrapped_difference(low.offset[0], p.offset[0]) * low.span,
            p.height - low.height,
            wrapped_difference(low.offset[1], p.offset[1]) * low.span,
            1.0,
        ]),
        None => floats.extend([0.0; 4]),
    }
    floats.extend([
        size[0] as f32,
        size[1] as f32,
        frame as f32,
        settings.blend_marched(),
    ]);
    floats.extend(job.viewport);
    floats.extend([
        settings.steps as f32,
        settings.light_steps as f32,
        if settings.detail { 1.0 } else { 0.0 },
        settings.extinction,
    ]);
    floats.extend([
        settings.block as f32,
        settings.lift,
        if settings.cubic_history { 1.0 } else { 0.0 },
        settings.pad.unwrap_or(0.0),
    ]);
    floats.extend([
        if settings.probe { 1.0 } else { 0.0 },
        settings.deck * sky.storm,
        settings.deck_fall,
        if sky.storm > 0.0 {
            settings.bellies
        } else {
            0.0
        },
    ]);
    floats.extend([
        settings.underside,
        // The share's text reads it (one where the projection jumped).
        if settings.every_marched() > 1 {
            every as f32
        } else {
            0.0
        },
        if sky.storm > 0.0 { 0.0 } else { settings.cover },
        0.0,
    ]);
    // The form's rows (read only by the form's text): a deck keeps the
    // flown form, so an overcast stays one.
    let form = settings
        .form
        .map(|f| if sky.storm > 0.0 { Form::FLOWN } else { f });
    floats.extend(form.map_or([0.0; 8], Form::floats));
    floats.resize((PARAMS / 4) as usize, 0.0);
    floats
}

impl Volume {
    #[allow(clippy::too_many_lines)]
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        settings: Settings,
        modern_layout: &wgpu::BindGroupLayout,
    ) -> (Self, f64) {
        let compute_stage = wgpu::ShaderStages::COMPUTE;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky_volume.wgsl"),
            source: wgpu::ShaderSource::Wgsl(march_source(&settings)),
        });
        let d2 = wgpu::TextureViewDimension::D2;
        let d3 = wgpu::TextureViewDimension::D3;
        let half = wgpu::TextureFormat::Rgba16Float;
        let march_layout = layout(
            device,
            "sky volume march",
            &[
                uniform_entry(0, compute_stage, PARAMS),
                texture_entry(1, compute_stage, d3, true),
                texture_entry(2, compute_stage, d3, true),
                texture_entry(3, compute_stage, d2, true),
                sampler_entry(4, compute_stage),
                storage_entry(5, half, d2),
                storage_entry(6, half, d2),
                wgpu::BindGroupLayoutEntry {
                    binding: 16,
                    visibility: compute_stage,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(PROBE),
                    },
                    count: None,
                },
            ],
        );
        let resolve_layout = layout(
            device,
            "sky volume resolve",
            &[
                uniform_entry(0, compute_stage, PARAMS),
                texture_entry(7, compute_stage, d2, true),
                texture_entry(8, compute_stage, d2, true),
                texture_entry(9, compute_stage, d2, true),
                texture_entry(10, compute_stage, d2, true),
                sampler_entry(11, compute_stage),
                storage_entry(12, half, d2),
                storage_entry(13, half, d2),
            ],
        );
        let rgba8 = wgpu::TextureFormat::Rgba8Unorm;
        let shape_layout = layout(
            device,
            "sky volume shape bake",
            &[storage_entry(14, rgba8, d3)],
        );
        let detail_layout = layout(
            device,
            "sky volume detail bake",
            &[storage_entry(15, rgba8, d3)],
        );
        let march = compute(device, &module, &march_layout, "march");
        let resolve = compute(device, &module, &resolve_layout, "resolve");
        let bake_shape = compute(device, &module, &shape_layout, "bake_shape");
        let bake_detail = compute(device, &module, &detail_layout, "bake_detail");
        let baked = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING;
        let shape_texture = texture(
            device,
            "sky volume shape",
            [SHAPE; 3],
            wgpu::TextureDimension::D3,
            rgba8,
            1,
            baked,
        );
        let detail_texture = texture(
            device,
            "sky volume detail",
            [DETAIL; 3],
            wgpu::TextureDimension::D3,
            rgba8,
            1,
            baked,
        );
        let shape = view_of(&shape_texture);
        let detail = view_of(&detail_texture);
        // **The bake**, timed to its end: once a device.
        let started = std::time::Instant::now();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sky volume bake"),
        });
        {
            let shape_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky volume shape bake"),
                layout: &shape_layout,
                entries: &[entry(14, wgpu::BindingResource::TextureView(&shape))],
            });
            let detail_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky volume detail bake"),
                layout: &detail_layout,
                entries: &[entry(15, wgpu::BindingResource::TextureView(&detail))],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sky volume bake"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&bake_shape);
            pass.set_bind_group(0, &shape_group, &[]);
            pass.dispatch_workgroups(SHAPE / 4, SHAPE / 4, SHAPE / 4);
            pass.set_pipeline(&bake_detail);
            pass.set_bind_group(0, &detail_group, &[]);
            pass.dispatch_workgroups(DETAIL / 4, DETAIL / 4, DETAIL / 4);
        }
        queue.submit([encoder.finish()]);
        let _ = device.poll(wgpu::PollType::Wait);
        let bake_ms = started.elapsed().as_secs_f64() * 1000.0;
        // The modern sky's noise image, the cover's pattern.
        let (levels, bytes) = super::modern::noise_2d();
        let side = super::modern::NOISE_2D;
        let weather_texture = texture(
            device,
            "sky volume cover",
            [side, side, 1],
            wgpu::TextureDimension::D2,
            rgba8,
            levels,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let (mut w, mut at) = (side, 0usize);
        for level in 0..levels {
            let n = (w * w * 4) as usize;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &weather_texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[at..at + n],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(w),
                },
                wgpu::Extent3d {
                    width: w,
                    height: w,
                    depth_or_array_layers: 1,
                },
            );
            at += n;
            w = (w / 2).max(1);
        }
        let weather = view_of(&weather_texture);
        let tiled = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky volume tiled"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let clamped = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky volume clamped"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let uniform = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let params = uniform("sky volume params", PARAMS);
        let view = uniform("sky volume view", VIEW);
        let probe = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky volume probe"),
            size: PROBE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let probe_read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky volume probe read"),
            size: PROBE,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The composite: the modern sky's layout, and the volume's group.
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let composite_layout = layout(
            device,
            "sky volume composite",
            &[
                uniform_entry(0, fragment, VIEW),
                texture_entry(1, fragment, d2, true),
                sampler_entry(2, fragment),
            ],
        );
        // The spires' in the cloud (`MERCS_SKY_VOLUME_PEAKS`): the view, the
        // resolved colour and its sampler, and where the cloud starts and
        // turns opaque.
        let spires_layout = layout(
            device,
            "sky volume for the spires",
            &[
                uniform_entry(0, fragment, VIEW),
                texture_entry(1, fragment, d2, true),
                sampler_entry(2, fragment),
                texture_entry(3, fragment, d2, true),
            ],
        );
        let source = distant_edges(
            composite_source(),
            (settings.stable_edges() || settings.stagger_high())
                && std::env::var("MERCS_SKY_VOLUME_DISTANCE").is_ok_and(|s| s == "on"),
        );
        let composite_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky_modern.wgsl with the volume"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky volume composite"),
            bind_group_layouts: &[modern_layout, &composite_layout],
            push_constant_ranges: &[],
        });
        let composite = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("sky volume composite"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &composite_module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &composite_module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        (
            Self {
                settings,
                march,
                resolve,
                march_layout,
                resolve_layout,
                composite,
                composite_layout,
                spires_layout,
                params,
                view,
                shape,
                detail,
                weather,
                tiled,
                clamped,
                targets: None,
                previous: None,
                frame: 0,
                newest: 0,
                pending: None,
                probe,
                probe_read,
                probed: false,
            },
            bake_ms,
        )
    }

    /// The quarter images for a view of `viewport` pixels, and their
    /// groups.
    fn make_targets(&self, device: &wgpu::Device, viewport: [u32; 2]) -> Targets {
        let size = quarter(viewport[0], viewport[1], self.settings.block);
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING;
        let image = |label: &str| {
            texture(
                device,
                label,
                [size[0], size[1], 1],
                wgpu::TextureDimension::D2,
                wgpu::TextureFormat::Rgba16Float,
                1,
                usage,
            )
        };
        let textures = vec![
            image("sky volume march colour"),
            image("sky volume march distance"),
            image("sky volume resolve 0 colour"),
            image("sky volume resolve 0 distance"),
            image("sky volume resolve 1 colour"),
            image("sky volume resolve 1 distance"),
        ];
        let views: Vec<wgpu::TextureView> = textures.iter().map(view_of).collect();
        use wgpu::BindingResource::{Sampler, TextureView};
        let params = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.params,
            offset: 0,
            size: NonZeroU64::new(PARAMS),
        });
        let march = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky volume march"),
            layout: &self.march_layout,
            entries: &[
                entry(0, params.clone()),
                entry(1, TextureView(&self.shape)),
                entry(2, TextureView(&self.detail)),
                entry(3, TextureView(&self.weather)),
                entry(4, Sampler(&self.tiled)),
                entry(5, TextureView(&views[0])),
                entry(6, TextureView(&views[1])),
                entry(16, self.probe.as_entire_binding()),
            ],
        });
        let resolve = |into: usize| {
            let (write, read) = (2 + into * 2, 2 + (1 - into) * 2);
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky volume resolve"),
                layout: &self.resolve_layout,
                entries: &[
                    entry(0, params.clone()),
                    entry(7, TextureView(&views[0])),
                    entry(8, TextureView(&views[1])),
                    entry(9, TextureView(&views[read])),
                    entry(10, TextureView(&views[read + 1])),
                    entry(11, Sampler(&self.clamped)),
                    entry(12, TextureView(&views[write])),
                    entry(13, TextureView(&views[write + 1])),
                ],
            })
        };
        let composite = |colour: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky volume composite"),
                layout: &self.composite_layout,
                entries: &[
                    entry(
                        0,
                        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.view,
                            offset: 0,
                            size: NonZeroU64::new(VIEW),
                        }),
                    ),
                    entry(1, TextureView(&views[colour])),
                    entry(2, Sampler(&self.clamped)),
                ],
            })
        };
        let spires = |colour: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky volume for the spires"),
                layout: &self.spires_layout,
                entries: &[
                    entry(
                        0,
                        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.view,
                            offset: 0,
                            size: NonZeroU64::new(VIEW),
                        }),
                    ),
                    entry(1, TextureView(&views[colour])),
                    entry(2, Sampler(&self.clamped)),
                    entry(3, TextureView(&views[colour + 1])),
                ],
            })
        };
        Targets {
            size,
            viewport,
            march,
            resolve: [resolve(0), resolve(1)],
            composite: [composite(2), composite(4), composite(0)],
            spires: [spires(2), spires(4), spires(0)],
            _textures: textures,
        }
    }
}

/// **The probe** (`MERCS_SKY_VOLUME_PROBE=on`): the march run once more on
/// its own, the probe's texel's findings read back and said.
fn say_probe(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    store: &Volume,
    targets: &Targets,
    size: [u32; 2],
) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("sky volume probe"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sky volume probe"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&store.march);
        pass.set_bind_group(0, &targets.march, &[]);
        pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
    }
    encoder.copy_buffer_to_buffer(&store.probe, 0, &store.probe_read, 0, PROBE);
    queue.submit([encoder.finish()]);
    let slice = store.probe_read.slice(..);
    let (tell, told) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tell.send(r.is_ok());
    });
    let _ = device.poll(wgpu::PollType::Wait);
    if told.recv().unwrap_or(false) {
        let f: Vec<f32> = slice
            .get_mapped_range()
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        store.probe_read.unmap();
        println!(
            "sky volume probe: texel ({:.0}, {:.0}) of {size:?}, lod {:.2}, written {:.0}; ray up {:.4}, \
             enters at {:.0} for {:.0}, first cloud at {:.0}; there: cover {:.4}, density {:.4}, \
             optical depth towards the light {:.3}, scattering {:.4}; the column's optical depth \
             {:.3}; steps taken {:.0}; alpha {:.4}, transmittance left {:.4}; key light's energy \
             {:.4}, ambient's {:.4}, the deck's {:.4}; ambient ({:.4}, {:.4}, {:.4}), deck (storm) \
             {:.2}, key light ({:.4}, {:.4}, {:.4}); lit before the deck's light ({:.4}, {:.4}, \
             {:.4}), after and greyed ({:.4}, {:.4}, {:.4})",
            f[28],
            f[29],
            f[30],
            f[31],
            f[23],
            f[24],
            f[25],
            f[26],
            f[0],
            f[1],
            f[2],
            f[3],
            f[27],
            f[15],
            f[4],
            f[5],
            f[6],
            f[7],
            f[11],
            f[16],
            f[17],
            f[18],
            f[19],
            f[20],
            f[21],
            f[22],
            f[8],
            f[9],
            f[10],
            f[12],
            f[13],
            f[14],
        );
    } else {
        println!("sky volume probe: the read failed");
    }
}

impl Hardware {
    /// **Take a view's modern sky for the volume**: the store made on the
    /// first ask (the bake run then, and its cost said once), and the
    /// view's march kept for the pass. `false` when the device refused the
    /// volume or the pass already holds a view's march: the caller draws
    /// the march.
    pub(super) fn record_sky_volume(&mut self, frame: &SkyFrame<'_>, sky: &ModernSky) -> bool {
        let stereo = self.stereo_eye().is_some();
        let held = &mut self.sky.volume;
        if held.refused {
            return false;
        }
        if held.store.is_none() {
            let Some(modern) = self.sky.modern.store.as_ref() else {
                return false;
            };
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut settings = Settings::get();
            if stereo {
                settings.high_jitter = HighJitter::Original;
            }
            if settings.stagger_high() {
                println!("sky: High screen jitter {:?}", settings.high_jitter);
            }
            let (made, bake_ms) = Volume::new(device, &self.gpu.queue, settings, modern.layout());
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!(
                    "sky: the device will not draw the clouds' volume ({error}); the march draws"
                );
                held.refused = true;
                return false;
            }
            let rect = self.viewport.rect;
            let bytes = memory(
                rect.width.max(1) as u32,
                rect.height.max(1) as u32,
                settings.block,
            );
            println!(
                "sky: the clouds' volume (MERCS_SKY_CLOUDS=volume, ADR 0263): baked on the device in \
                 {bake_ms:.1} ms (waited); a ray a {} pixel block, {} steps, {} towards the sun \
                 (lift {:.2}), detail {}, resolve {}, this frame's share {:.2}, extinction {:e} a \
                 unit; the undersides {:.2}, the cover taken off {:.2}, the spires in the cloud {}; \
                 a block marched every {} frames (its share {:.3}), the history's clamp {:.2}, the \
                 reprojection {}; last night's forms (MERCS_SKY_VOLUME_WR12): the span's nearest \
                 read {}, the share's jitter at the frame's count {}, no whole march at a zoom {}; \
                 the clouds' form (MERCS_SKY_VOLUME_FORM) {}; holds {} ({:.2} MB in all at {} x {})",
                settings.block,
                settings.steps,
                settings.light_steps,
                settings.lift,
                if settings.detail { "on" } else { "off" },
                if settings.resolve { "on" } else { "off" },
                settings.blend,
                settings.extinction,
                settings.underside,
                settings.cover,
                if settings.peaks { "on" } else { "off" },
                settings.every_marched(),
                settings.blend_marched(),
                settings.pad.unwrap_or(0.25),
                if settings.reproject { "on" } else { "off" },
                settings.wr12.span,
                settings.wr12.jitter,
                settings.wr12.zoom,
                settings.form.map_or_else(
                    || "none, as flown".to_owned(),
                    |f| format!(
                        "big {:.2}, scale {:.2}, edge {:.2}, erode {:.2}, lift {:.2}, ramp {:.2}, \
                         glow {:.2}, fall {:.2} (a deck keeps the flown form)",
                        f.big, f.scale, f.edge, f.erode, f.lift, f.ramp, f.glow, f.fall
                    )
                ),
                bytes
                    .iter()
                    .map(|(what, n)| format!("{what} {:.2} MB", *n as f64 / 1_048_576.0))
                    .collect::<Vec<_>>()
                    .join("; "),
                bytes.iter().map(|(_, n)| *n).sum::<u64>() as f64 / 1_048_576.0,
                rect.width,
                rect.height,
            );
            self.sky.volume.store = Some(made);
        }
        let rect = self.viewport.rect;
        let Some(store) = self.sky.volume.store.as_mut() else {
            return false;
        };
        if store.pending.is_some() || rect.width <= 0 || rect.height <= 0 {
            return false;
        }
        store.pending = Some(Job {
            view_projection: frame.view_projection,
            viewport: [
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            ],
            sky: *sky,
        });
        true
    }

    /// **The spires' group's layout in the cloud**: where the volume is made
    /// and `MERCS_SKY_VOLUME_PEAKS=on`, else none.
    pub(in crate::hardware) fn sky_volume_spires_layout(&self) -> Option<&wgpu::BindGroupLayout> {
        self.sky
            .volume
            .store
            .as_ref()
            .filter(|s| s.settings.peaks)
            .map(|s| &s.spires_layout)
    }

    /// **The spires' group in the cloud**: the volume's newest image, once a
    /// march has run.
    pub(in crate::hardware) fn sky_volume_spires_group(&self) -> Option<&wgpu::BindGroup> {
        let store = self.sky.volume.store.as_ref()?;
        Some(&store.targets.as_ref()?.spires[store.newest])
    }

    /// Whether a view's march waits for this pass.
    pub(in crate::hardware) fn sky_volume_waiting(&self) -> bool {
        self.sky
            .volume
            .store
            .as_ref()
            .is_some_and(|s| s.pending.is_some())
    }

    /// **Run the pass's march** ahead of the world's pass: its block and
    /// the composite's written, the march, then the resolve into the image
    /// the last resolve did not write.
    pub(in crate::hardware) fn encode_sky_volume(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(store) = self.sky.volume.store.as_mut() else {
            return;
        };
        let Some(job) = store.pending.take() else {
            return;
        };
        let viewport = [job.viewport[2] as u32, job.viewport[3] as u32];
        if store
            .targets
            .as_ref()
            .is_none_or(|t| t.viewport != viewport)
        {
            store.targets = Some(store.make_targets(&self.gpu.device, viewport));
            store.previous = None;
        }
        let Some(targets) = store.targets.as_ref() else {
            return;
        };
        let size = targets.size;
        let settings = store.settings;
        // A share of the blocks a frame, but every block the frame the
        // projection jumps (a zoom: `projection_jumped`).
        let jumped = !settings.wr12.zoom
            && store.previous.as_ref().is_some_and(|p| {
                p.size == size && projection_jumped(&job.view_projection, &p.view_projection)
            });
        let previous = store.previous.as_ref();
        let reset =
            settings.stable_edges() && (jumped || valid_previous(&job, previous, size).is_none());
        let every = if jumped || reset {
            1
        } else {
            settings.every_marched()
        };
        let floats = params(
            &job,
            previous.filter(|_| !reset),
            size,
            store.frame,
            settings,
            every,
        );
        let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.gpu.queue.write_buffer(&store.params, 0, &bytes);
        let mut view: Vec<f32> = job.viewport.to_vec();
        view.extend([size[0] as f32, size[1] as f32, settings.block as f32, 0.0]);
        let bytes: Vec<u8> = view.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.gpu.queue.write_buffer(&store.view, 0, &bytes);
        if settings.probe && !store.probed && job.sky.seconds >= 4.5 {
            store.probed = true;
            say_probe(&self.gpu.device, &self.gpu.queue, store, targets, size);
        }
        let into = if settings.resolve {
            1 - store.newest.min(1)
        } else {
            2
        };
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sky volume"),
                timestamp_writes: None,
            });
            let groups = [size[0].div_ceil(8), size[1].div_ceil(8)];
            // One block in `every` along a row marched this frame.
            let across = size[0].div_ceil(every).div_ceil(8);
            pass.set_pipeline(&store.march);
            pass.set_bind_group(0, &targets.march, &[]);
            pass.dispatch_workgroups(across, groups[1], 1);
            if settings.resolve {
                pass.set_pipeline(&store.resolve);
                pass.set_bind_group(0, &targets.resolve[into], &[]);
                pass.dispatch_workgroups(groups[0], groups[1], 1);
            }
        }
        store.newest = into;
        store.frame = store.frame.wrapping_add(1);
        let low = job.sky.layers[0];
        store.previous = Some(Previous {
            view_projection: job.view_projection,
            offset: low.offset,
            height: low.height,
            span: low.span,
            size,
        });
    }

    /// Replay one recorded modern sky with the volume in the world's pass:
    /// the modern sky's group at its block, the volume's newest image.
    pub(super) fn encode_modern_volume(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let (Some(modern), Some(volume)) = (
            self.sky.modern.store.as_ref(),
            self.sky.volume.store.as_ref(),
        ) else {
            return;
        };
        let Some(targets) = volume.targets.as_ref() else {
            return;
        };
        pass.set_bind_group(0, modern.bind_group(), &[block]);
        pass.set_bind_group(1, &targets.composite[volume.newest], &[]);
        pass.set_pipeline(&volume.composite);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_rejects_changed_extent_and_layer_scale() {
        let prior = Previous {
            size: quarter(1509, 873, 4),
            span: 350_000.0,
            height: 112_780.0,
            offset: [0.0; 2],
            view_projection: Mat4([0.0; 16]),
        };
        assert!(history_matches(prior.size, prior.span, &prior));
        assert!(!history_matches(quarter(1920, 1080, 4), prior.span, &prior));
        assert!(!history_matches(prior.size, 420_000.0, &prior));
        assert!((wrapped_difference(99.9, 0.1) + 0.2).abs() < 1.0e-4);
    }

    #[test]
    fn high_jitter_keeps_the_original_footprint_and_cadence() {
        let high = Settings::from_words(|key| preset(2, key));
        let original = Settings {
            high_jitter: HighJitter::Original,
            ..high
        };
        let staggered = Settings {
            high_jitter: HighJitter::Staggered,
            ..high
        };
        assert_eq!(high.stagger_high(), cfg!(target_os = "windows"));
        assert_eq!(staggered.every_marched(), 1);
        assert_eq!(staggered.block, 4);
        assert_eq!(
            march_source(&staggered),
            march_source(&original).replace(
                "f32(frame % 256u)",
                "f32((frame + id.x * 37u + id.y * 61u) % 256u)"
            )
        );
        let restored = Settings::from_words(|key| match key {
            "MERCS_SKY_VOLUME_HIGH" => Some("off".into()),
            _ => preset(2, key),
        });
        assert_eq!(march_source(&restored), march_source(&original));
    }

    /// **The volume's shaders are whole, and unset makes none of it**: the
    /// march's and the composite's WGSL validate under naga with the entry
    /// points the pipelines name, the composite is the modern sky's shader
    /// with only the march's call replaced and the composite's part after
    /// it (the default's text unchanged), its blocks are the sizes the
    /// shaders declare, the levers' defaults are the evaluation's, and a
    /// device that never asked for the volume holds none of it.
    #[test]
    fn the_volume_validates_and_unset_builds_none_of_it() {
        for (level, block, every) in [(1, 6, 2), (2, 4, 1)] {
            let s = super::Settings::from_words(|k| super::preset(level, k));
            assert_eq!(
                (s.block, s.every, s.underside, s.cover),
                (block, every, 0.25, 0.04)
            );
            assert!(s.peaks && s.form.is_some() && s.stable_edges && s.cubic_history);
        }
        let validate = |label: &str, source: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{label} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label} validates: {e:?}"));
            module
                .entry_points
                .iter()
                .map(|e| e.name.clone())
                .collect::<Vec<_>>()
        };
        let high = Settings::from_words(|name| preset(2, name));
        let original = Settings {
            high_jitter: HighJitter::Original,
            ..high
        };
        let before = march_source(&original);
        assert!(before.contains("f32(frame % 256u)"));
        for mode in [HighJitter::Staggered, HighJitter::Narrow] {
            let candidate = Settings {
                high_jitter: mode,
                ..high
            };
            let code = march_source(&candidate);
            validate("High jitter", &code);
            assert_eq!(code.matches("frame + id.x * 37u + id.y * 61u").count(), 1);
            assert!(code.contains("frame % 64u"));
            assert!(!code.contains("used_history"));
            assert_eq!(code.contains("sub, 0.5)"), mode == HighJitter::Narrow);
            let medium = Settings::from_words(|name| preset(1, name));
            assert_eq!(
                march_source(&medium),
                march_source(&Settings {
                    high_jitter: mode,
                    ..medium
                })
            );
            assert!(
                !Settings {
                    resolve: false,
                    ..candidate
                }
                .stagger_high()
            );
            assert!(
                !Settings {
                    block: 6,
                    ..candidate
                }
                .stagger_high()
            );
            assert!(
                !Settings {
                    every: 2,
                    ..candidate
                }
                .stagger_high()
            );
        }
        let entries = validate("sky_volume.wgsl", SOURCE);
        for name in ["march", "resolve", "bake_shape", "bake_detail"] {
            assert!(entries.iter().any(|e| e == name), "{name}");
        }
        let composite = composite_source();
        assert_eq!(distant_edges(composite.clone(), false), composite);
        let trial = distant_edges(composite.clone(), true);
        assert_eq!(
            trial.matches("textureSampleLevel(").count(),
            composite.matches("textureSampleLevel(").count()
        );
        validate("distance-aware composite", &trial);
        let entries = validate("the composite", &composite);
        assert!(entries.iter().any(|e| e == "fs_main"));
        let modern = super::super::modern::SHADER;
        assert!(!modern.contains("volume_clouds"), "the default's text");
        assert_eq!(
            composite.replacen(VOLUME_CALL, MARCH_CALL, 1),
            format!("{modern}{COMPOSITE}")
        );
        // The blocks.
        // Two rows past the flown text's (the form's, in its text alone).
        assert_eq!(PARAMS, 352);
        let start = SOURCE.find("struct Volume {").unwrap();
        let body = &SOURCE[start..start + SOURCE[start..].find('}').unwrap()];
        assert_eq!(body.matches("mat4x4<f32>,").count(), 2);
        assert_eq!(body.matches("vec4<f32>,").count(), 12);
        let formed = march_source(&Settings {
            form: Some(Form::PICK),
            ..Settings::from_words(|_| None)
        });
        let start = formed.find("struct Volume {").unwrap();
        let body = &formed[start..start + formed[start..].find('}').unwrap()];
        assert_eq!(body.matches("vec4<f32>,").count(), 14);
        // The levers.
        let unset = Settings::from_words(|_| None);
        assert_eq!(
            unset,
            Settings {
                steps: 32,
                light_steps: 2,
                detail: true,
                resolve: true,
                blend: 0.12,
                extinction: 4.0e-4,
                block: 4,
                lift: LIFT,
                cubic_history: false,
                deck: DECK,
                deck_fall: DECK_FALL,
                probe: false,
                bellies: BELLIES,
                underside: 0.0,
                cover: 0.0,
                peaks: false,
                every: 1,
                pad: None,
                reproject: true,
                wr12: Wr12::default(),
                form: None,
                stable_edges: true,
                high_jitter: HighJitter::Original,
            }
        );
        // The clouds' form: `on` the pick, pairs over it, `off` none.
        let form = |word: &str| {
            Settings::from_words(|name| (name == "MERCS_SKY_VOLUME_FORM").then(|| word.to_owned()))
                .form
        };
        assert_eq!(form(" On "), Some(Form::PICK));
        assert_eq!(form("off"), None);
        assert_eq!(
            form("big=0, lift=9,ramp=0.5"),
            Some(Form {
                big: 0.0,
                lift: 1.5,
                ramp: 0.5,
                ..Form::PICK
            })
        );
        assert_eq!((unset.every_marched(), unset.blend_marched()), (1, 0.12));
        let halved = Settings::from_words(|name| match name {
            "MERCS_SKY_VOLUME_STEPS" => Some("24".into()),
            "MERCS_SKY_VOLUME_LIGHT" => Some("1".into()),
            "MERCS_SKY_VOLUME_RESOLVE" => Some("off".into()),
            "MERCS_SKY_VOLUME_BLOCK" => Some("8".into()),
            "MERCS_SKY_VOLUME_HISTORY" => Some("Cubic".into()),
            "MERCS_SKY_VOLUME_UNDERSIDE" => Some(" 0.2".into()),
            "MERCS_SKY_VOLUME_COVER" => Some("0.9".into()),
            "MERCS_SKY_VOLUME_PEAKS" => Some("On".into()),
            "MERCS_SKY_VOLUME_EVERY" => Some("3".into()),
            "MERCS_SKY_VOLUME_CLAMP" => Some("0".into()),
            "MERCS_SKY_VOLUME_REPROJECT" => Some("off".into()),
            _ => None,
        });
        // The share of the blocks a frame and the history's clamp are read;
        // with the resolve off every block is marched.
        assert_eq!(
            (halved.every, halved.pad, halved.reproject),
            (3, Some(0.0), false)
        );
        assert_eq!(halved.every_marched(), 1);
        assert_eq!(
            (
                halved.steps,
                halved.light_steps,
                halved.resolve,
                halved.block
            ),
            (24, 1, false, 8)
        );
        assert!(halved.cubic_history);
        // The checklist's candidates: the undersides' share, the cover
        // taken off (at most a half), the spires in the cloud; unset, the
        // march's text is the flown one itself; each asked alone and all
        // together, every one of its lines goes in once and the text
        // validates with the same entry points.
        assert_eq!(
            (halved.underside, halved.cover, halved.peaks),
            (0.2, 0.5, true)
        );
        assert!(matches!(march_source(&unset), std::borrow::Cow::Borrowed(t) if t == SOURCE));
        let budget = Settings {
            block: 6,
            every: 2,
            peaks: true,
            ..unset
        };
        let restored = Settings {
            stable_edges: false,
            ..budget
        };
        assert!(budget.stable_edges());
        assert!(!unset.stable_edges());
        assert_eq!(march_source(&budget).matches("used_history").count(), 3);
        assert!(!march_source(&restored).contains("used_history"));
        assert!(march_source(&budget).contains("mix(vec2<f32>(0.5), sub, 0.25)"));
        assert!(!march_source(&restored).contains("mix(vec2<f32>(0.5), sub, 0.25)"));
        let alone = [
            budget,
            Settings {
                peaks: false,
                ..budget
            },
            restored,
            Settings {
                underside: 0.2,
                ..unset
            },
            Settings {
                cover: 0.1,
                ..unset
            },
            Settings {
                peaks: true,
                ..unset
            },
            Settings { every: 2, ..unset },
            Settings {
                every: 3,
                peaks: true,
                pad: Some(1.0),
                ..unset
            },
            halved,
            // Last night's forms back, all of them and one alone.
            Settings {
                every: 2,
                peaks: true,
                wr12: Wr12::from_word(Some(" On")),
                ..unset
            },
            Settings {
                every: 2,
                peaks: true,
                wr12: Wr12::from_word(Some("zoom, jitter")),
                ..unset
            },
            // The clouds' form alone, and over the pick he flew.
            Settings {
                form: Some(Form::PICK),
                ..unset
            },
            Settings {
                form: Some(Form::FLOWN),
                peaks: true,
                underside: 0.25,
                cover: 0.04,
                every: 2,
                ..unset
            },
        ];
        assert_eq!(
            Wr12::from_word(Some("all")),
            Wr12 {
                span: true,
                jitter: true,
                zoom: true
            }
        );
        assert_eq!(
            Wr12::from_word(Some("zoom, jitter")),
            Wr12 {
                span: false,
                jitter: true,
                zoom: true
            }
        );
        assert_eq!(Wr12::from_word(Some("off")), Wr12::default());
        // The projection jumps at a zoom, not at a turn: a view's scale
        // doubled across and up, against the same scale turned.
        let view = |zoom: f32, turn: f32| {
            let (s, c) = turn.sin_cos();
            Mat4([
                1.2 * zoom * c,
                0.0,
                1.2 * zoom * s,
                0.0,
                0.0,
                2.1 * zoom,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                -s,
                0.0,
                c,
                0.0,
            ])
        };
        assert!(projection_jumped(&view(2.0, 0.0), &view(1.0, 0.0)));
        assert!(projection_jumped(&view(1.0, 0.3), &view(2.0, 0.3)));
        assert!(!projection_jumped(&view(1.0, 0.3), &view(1.0, 0.0)));
        assert!(!projection_jumped(&view(1.004, 0.0), &view(1.0, 0.0)));
        for asked in alone {
            let text = march_source(&asked);
            let entries = validate("the march with candidates", text.as_ref());
            for name in ["march", "resolve", "bake_shape", "bake_detail"] {
                assert!(entries.iter().any(|e| e == name), "{name}");
            }
            let under = asked.underside > 0.0;
            let formed = asked.form.is_some();
            assert_eq!(text.contains("fn density_flat("), under || formed);
            assert_eq!(text.matches(FORM_FNS).count(), usize::from(formed));
            assert_eq!(
                text.matches(UNDER_FNS).count(),
                usize::from(under && !formed)
            );
            assert_eq!(text.matches(FORM_STEP_TO).count(), 2 * usize::from(formed));
            assert_eq!(text.matches("v.form2.w").count(), usize::from(formed));
            assert_eq!(text.matches(UNDER_START).count(), usize::from(under));
            assert_eq!(
                text.matches(COVER_TAKEN).count(),
                if asked.cover > 0.0 { 2 } else { 0 }
            );
            // A share of the blocks a frame: the march's head and the
            // resolve's neighbourhood replaced, every blend in the resolve
            // this frame's share for a marched block only.
            let shared = asked.every_marched() > 1;
            // Lane wr13-clouds6's mends: the span read bilinear (with the
            // peaks), a block's own count for the share's jitter (with a
            // share); last night's forms only where `WR12` names them.
            for (_, to) in PEAKS_LINES {
                let to = if to == HELD_SPAN && asked.wr12.span {
                    HELD_SPAN_WR12
                } else {
                    to
                };
                let to = if shared {
                    to.replace("v.info.w)", "w_now)")
                } else {
                    to.to_owned()
                };
                assert_eq!(
                    text.matches(to.as_str()).count(),
                    usize::from(asked.peaks),
                    "{to}"
                );
            }
            for to in [
                SHARE_HEAD,
                SHARE_NEIGHBOURS,
                SHARE_BLEND_COLOUR,
                SHARE_BLEND_FAR,
            ] {
                assert_eq!(text.matches(to).count(), usize::from(shared), "{to}");
            }
            assert_eq!(text.contains("v.info.w)"), !shared);
            assert_eq!(
                text.matches("(frame / every").count(),
                if shared && !asked.wr12.jitter { 2 } else { 0 }
            );
            assert_eq!(
                text.contains("frame % 256u") && text.contains("frame % 64u"),
                !shared || asked.wr12.jitter
            );
            assert_eq!(
                text.matches(PAD_LEVER).count(),
                usize::from(asked.pad.is_some())
            );
            assert_eq!(text.matches(PAD).count(), usize::from(asked.pad.is_none()));
        }
        let third = Settings { every: 3, ..unset };
        assert_eq!(third.every_marched(), 3);
        assert!((third.blend_marched() - (1.0 - 0.88f32.powi(3))).abs() < 1.0e-6);
        assert_eq!(quarter(5_120, 1_440, 4), [1_280, 360]);
        assert_eq!(quarter(1_921, 1_080, 4), [481, 270]);
        assert_eq!(quarter(1_920, 1_080, 8), [240, 135]);
        assert!((wrapped_difference(0.1, 99.9) - 0.2).abs() < 1.0e-4);
        // A device that never asked holds nothing of the volume.
        let held = Held::default();
        assert!(held.store.is_none() && !held.refused);
    }
}
