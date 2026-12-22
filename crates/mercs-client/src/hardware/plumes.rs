//! **The Enhanced plumes of smoke and fire on the device** (item 9,
//! `plumes.wgsl`): a view's plumes, each an instance whose PUFFS
//! billboards the shader places by the clock and its seed. One draw a view,
//! after the world's translucent faces, premultiplied over them, tested
//! against the world's depth and not written to it.

use super::plumes_dynamic::{self, Resolution, Sample};
use super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{Plume, PlumeFrame, PlumeKind};
use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

/// The shader.
pub const SHADER: &str = concat!(include_str!("plumes.wgsl"), include_str!("fog_layer.wgsl"));

/// **The half-resolution plumes' entry** ([`half_source`]): the scene's
/// depth, which their pass has none of, and `fs_half`, `fs_main`'s pixel
/// tested against each of the four full-resolution depths it covers as
/// the full pass's depth test would test it (`LessEqual`), kept by the
/// share in front, so an edge of what stands before it is softened rather
/// than stepped.
const HALF_ENTRY: &str = r"
@group(1) @binding(0) var scene_depth: texture_depth_2d;

@fragment
fn fs_half(in: Puff) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let base = vec2<i32>(floor(in.clip.xy)) * 2;
    var seen = 0.0;
    for (var k = 0; k < 4; k++) {
        let at = clamp(base + vec2<i32>(k % 2, k / 2), vec2<i32>(0), size - 1);
        if in.clip.z <= textureLoad(scene_depth, at, 0) {
            seen += 0.25;
        }
    }
    if seen == 0.0 {
        discard;
    }
    return shade_puff(in) * seen;
}
";

/// **`MERCS_PLUMES_HALF_SCALE=2|3|4`** (the Mali lane's second session):
/// the half-resolution plumes' target a half (the default), a third or a
/// quarter of the frame a side, so a quarter, a ninth or a sixteenth of the
/// pixels. What every write-up of low-resolution particles measures (GPU
/// Gems 3, chapter 23: 25, 46 and 61 frames a second at full, half and
/// quarter): the plumes' cost is the pixels they cover, and a tile-based
/// GPU culls no blended layer behind another. Smaller, the smoke is softer
/// and an edge of what stands before it coarser: each fragment still weighs
/// four of the scene's depths, spread over the block it covers
/// ([`scaled_entry`]), and is laid over the frame between its four nearest
/// texels. Not a default: a look for the owner to judge.
pub const HALF_SCALE_LEVER: &str = "MERCS_PLUMES_HALF_SCALE";

/// The lever's scale: 2, 3 or 4; unset or anything else, 2.
#[must_use]
pub fn half_scale_of(word: Option<&str>) -> u32 {
    match word.map(str::trim) {
        Some("3") => 3,
        Some("4") => 4,
        _ => 2,
    }
}

/// [`HALF_SCALE_LEVER`]'s scale, read once.
#[must_use]
pub fn half_scale() -> u32 {
    static READ: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let scale = half_scale_of(std::env::var(HALF_SCALE_LEVER).ok().as_deref());
        if scale != 2 {
            println!(
                "plumes: their low-resolution target a side 1/{scale} of the frame's ({HALF_SCALE_LEVER}={scale})"
            );
        }
        scale
    })
}

/// **[`HALF_ENTRY`] for a target `scale` times smaller a side**: the
/// fragment's block of the scene's depth `scale` texels a side, its four
/// depths read at the block's corners (a third) or its quadrants' middles
/// (a quarter). At 2 the text as it is.
#[must_use]
pub fn scaled_entry(scale: u32) -> String {
    let (step, first) = match scale {
        3 => (2, 0),
        4 => (2, 1),
        _ => return HALF_ENTRY.to_owned(),
    };
    let swaps = [
        (
            "let base = vec2<i32>(floor(in.clip.xy)) * 2;".to_owned(),
            format!("let base = vec2<i32>(floor(in.clip.xy)) * {scale} + vec2<i32>({first});"),
        ),
        (
            "base + vec2<i32>(k % 2, k / 2)".to_owned(),
            format!("base + vec2<i32>(k % 2, k / 2) * {step}"),
        ),
    ];
    let mut text = HALF_ENTRY.to_owned();
    for (from, to) in swaps {
        debug_assert_eq!(text.matches(from.as_str()).count(), 1, "{from}");
        text = text.replacen(from.as_str(), &to, 1);
    }
    text
}

/// **The laying-over's shader** (`plumes_half.wgsl`) for a target `scale`
/// times smaller a side: the frame's pixel's place in it. At 2 the text as
/// it is.
#[must_use]
pub fn scaled_composite(scale: u32) -> String {
    let source = include_str!("plumes_half.wgsl");
    if scale == 2 {
        return source.to_owned();
    }
    let from = "at.xy * 0.5 / size";
    debug_assert_eq!(source.matches(from).count(), 1);
    source.replacen(from, &format!("at.xy / {scale}.0 / size"), 1)
}

/// **The census's entry** ([`census_source`], `MERCS_PLUMES_CENSUS=on`):
/// `fs_main`'s pixel as ever, and each fragment counted by its plume's kind
/// (the instance's kind byte, carried to the pixel by a census-only
/// varying; an explosion's smoke and a fire's flames apart), four counts a
/// kind: every
/// fragment the quad's raster shades; those inside its disc; those whose
/// pixel adds nothing to an eight-bit frame (every channel under half a
/// level); and those of a puff whose colour and glow are nothing at all,
/// which no pixel of it can show (faded at the eye, or its alpha at its
/// life's ends). Counted before the depth test: writing a buffer keeps
/// the fragment shader ahead of it.
const CENSUS_ENTRY: &str = r"
@group(1) @binding(0) var<storage, read_write> tally: array<atomic<u32>, 128>;

@fragment
fn fs_census(in: Puff) -> @location(0) vec4<f32> {
    var bucket = min(in.kind, 19u);
    if in.kind == KIND_EXPLOSION && in.look.z < 0.5 {
        bucket = 20u;
    }
    if in.kind == KIND_FIRE && in.look.z > 0.5 {
        bucket = 21u;
    }
    let look = bucket * 4u;
    atomicAdd(&tally[look], 1u);
    let c = in.corner;
    if dot(c, c) >= 1.0 {
        discard;
    }
    atomicAdd(&tally[look + 1u], 1u);
    let shade = shade_puff(in);
    if max(max(shade.r, shade.g), max(shade.b, shade.a)) < 0.5 / 255.0 {
        atomicAdd(&tally[look + 2u], 1u);
    }
    if all(in.colour == vec4<f32>(0.0)) && all(in.glow == vec3<f32>(0.0)) {
        atomicAdd(&tally[look + 3u], 1u);
    }
    return shade;
}
";

/// **The census's shader**: [`SHADER`] with `fs_main` made a function, as
/// [`half_source`] makes it, and [`CENSUS_ENTRY`] after it.
#[must_use]
pub fn census_source() -> String {
    SHADER
        .replacen(FS_MAIN, "fn shade_puff(in: Puff) -> vec4<f32> {", 1)
        .replacen(
            "    @location(7) @interpolate(flat) fog: vec3<f32>,\n}",
            "    @location(7) @interpolate(flat) fog: vec3<f32>,\n    @location(8) @interpolate(flat) kind: u32,\n}",
            1,
        )
        .replacen(
            "    var out: Puff;\n",
            "    var out: Puff;\n    out.kind = plume.kind_seed.x & 0xFFu;\n",
            1,
        )
        + CENSUS_ENTRY
}

/// The census's counts' bytes: four a kind, thirty-two kinds.
const CENSUS_BYTES: u64 = 128 * 4;

/// The census's kinds, by the shader's kind byte; 20 and 21 an
/// explosion's smoke and a fire's flames.
#[rustfmt::skip]
const LOOKS: [&str; 32] = [
    "smoke", "fire-smoke", "spray", "splash", "dust", "mark", "explosion", "streak", "puff",
    "shock", "sear", "gauss", "hit", "beam", "bolt", "arc", "globe", "kind17", "jet", "kind19",
    "blast-smoke", "fire-flames", "", "", "", "", "", "", "", "", "", "",
];

/// The `fs_main` the shader's text opens with, which [`half_source`] makes
/// a function of.
const FS_MAIN: &str = "@fragment\nfn fs_main(in: Puff) -> @location(0) vec4<f32> {";

/// **The half-resolution plumes' shader**: [`SHADER`]'s text with its
/// `fs_main` made a function, `shade_puff`, and [`HALF_ENTRY`] after it.
/// The full pass keeps [`SHADER`] as it is: moving its pixel into a
/// function called from the entry moved six pixels of a fight's frame by
/// one level on the M2, its compiler rounding them otherwise.
#[must_use]
pub fn half_source() -> String {
    half_of(SHADER)
}

/// [`half_source`] of another form of [`SHADER`] (under [`F16_LEVER`]).
fn half_of(source: &str) -> String {
    debug_assert_eq!(source.matches(FS_MAIN).count(), 1);
    source.replacen(FS_MAIN, "fn shade_puff(in: Puff) -> vec4<f32> {", 1)
        + &scaled_entry(half_scale())
}
/// **`MERCS_PLUMES_PROBE`**, a diagnostic lever for timing the pass by its
/// stages (ADR 0145's step one): `collapse` works every corner out as ever
/// and then lays it outside the view, so nothing is rasterised and the pass
/// costs its vertex stage alone; `flat` keeps every pixel the puffs cover
/// (the disc's discard and the blend) but shades none of them; `quiet`
/// shades them as ever but with the value noise's lattice a constant, so
/// its hashes are not worked out (the noise's share of the pixels' work).
/// Off (the default) the shader is [`SHADER`] as it is and the block's
/// spare word 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    /// The pass as it is.
    Off,
    /// The vertex stage alone.
    Collapse,
    /// The vertex stage and the pixels covered, unshaded.
    Flat,
    /// Shaded with no hash in the noise.
    Quiet,
}

/// The lever's reading, once.
#[must_use]
pub fn probe() -> Probe {
    static ASKED: std::sync::OnceLock<Probe> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        match std::env::var("MERCS_PLUMES_PROBE")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "collapse" => Probe::Collapse,
            "flat" => Probe::Flat,
            "quiet" => Probe::Quiet,
            _ => Probe::Off,
        }
    })
}

/// **`MERCS_PLUMES_PROBE=none`**, the same lever's fourth word (the Mali
/// lane's second session): no view's plumes are recorded at all, so against
/// `collapse` (their vertex stage alone) a timed flight says what handing
/// them to the device and placing their corners costs. The shader is as it
/// is ([`probe`] reads the word as off).
fn probe_none() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var("MERCS_PLUMES_PROBE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("none"))
    })
}

/// The vertex stage's last line, which [`probe_source`]'s `collapse` puts
/// its outside-the-view position before.
const VS_END: &str = "    out.look = vec4<f32>(1.0 - fog_share_at(out.clip.w, at), f32(which) + r1 * 61.0, lit, r2);\n    out.spin = spin_of(out.look);\n    out.right = vec4<f32>(sides[0], pow(clamp(dot(frame.forward.xyz, -frame.sun.xyz), 0.0, 1.0), 4.0));\n    out.up = sides[1];\n    return out;\n}";
/// The fragment stage's disc, after which `flat` returns nothing.
const FS_DISC: &str =
    "    if r2 >= 1.0 {\n        discard;\n    }\n    // Each puff's texture its own";

/// The lattice's opening, after which `quiet` returns a constant.
const LATTICE: &str = "fn lattice(p: vec2<f32>) -> f32 {\n";

/// **The probe's shader**: [`SHADER`] with the probe's line, guarded by the
/// block's spare word (the wind's `w`, 1 under a probe) so the compiler
/// cannot drop the work it would leave unused.
#[must_use]
pub fn probe_source(probe: Probe) -> String {
    debug_assert_eq!(SHADER.matches(VS_END).count(), 1);
    debug_assert_eq!(SHADER.matches(FS_DISC).count(), 1);
    match probe {
        Probe::Off => SHADER.to_owned(),
        Probe::Collapse => SHADER.replacen(
            VS_END,
            &VS_END.replacen(
                "    return out;",
                "    out.clip = select(out.clip, vec4<f32>(2.0, 2.0, 2.0, 1.0), frame.wind.w > 0.5);\n    return out;",
                1,
            ),
            1,
        ),
        Probe::Flat => SHADER.replacen(
            FS_DISC,
            &FS_DISC.replacen(
                "    // Each puff's",
                "    if frame.wind.w > 0.5 {\n        return vec4<f32>(0.0);\n    }\n    // Each puff's",
                1,
            ),
            1,
        ),
        Probe::Quiet => SHADER.replacen(
            LATTICE,
            &format!("{LATTICE}    if frame.wind.w > 0.5 {{\n        return fract(p.x * 0.37 + p.y * 0.61);\n    }}\n"),
            1,
        ),
    }
}

/// **The lattice's hashes** (`plumes.wgsl`'s `hashes`, ADR 0145): the
/// first lattice point the table holds on each axis, and its side.
pub const HASH_FROM: i32 = -16;
pub const HASH_SIDE: u32 = 128;

/// The shader's `pcg`, to the bit.
#[must_use]
pub fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// **The shader's lattice hash at `(x, y)`**: `random(u32(x + 4096),
/// u32(y + 4096), 7u)`, a 24-bit number over 2^24, exact in an `f32`.
#[must_use]
#[allow(clippy::cast_sign_loss, clippy::cast_precision_loss)]
pub fn lattice_hash(x: i32, y: i32) -> f32 {
    let a = (x + 4096) as u32;
    let b = (y + 4096) as u32;
    (pcg(a ^ pcg(b ^ pcg(7))) >> 8) as f32 / 16_777_216.0
}

/// The table's texels, a row a lattice `y`, as the device takes them.
#[must_use]
#[allow(clippy::cast_possible_wrap)]
pub fn hash_texels() -> Vec<u8> {
    let side = HASH_SIDE as i32;
    let mut bytes = Vec::with_capacity((HASH_SIDE * HASH_SIDE * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            bytes.extend_from_slice(&lattice_hash(x + HASH_FROM, y + HASH_FROM).to_le_bytes());
        }
    }
    bytes
}

/// `MERCS_PLUMES_NOISE=filtered`: **the smoke's value noise read in one
/// filtered sample** (the android lane's Mali work, 2026-11-28). A smoke
/// pixel's noise is two lattice cells, each four hashes gathered from an
/// `R32Float` table and blended with smoothstep weights: on the owner's
/// phone (Mali G1) a smoke pixel costs 17.5 arithmetic cycles, and Arm
/// prices 32-bit float texture formats at twice the rate. Under the lever
/// the table is held as 16-bit floats with a linear sampler, and a cell
/// inside it is one bilinear read at its corner's texel centre moved by
/// the smoothstep weights, so the sampler's own interpolation is the
/// blend. The look is close but not exact (the hashes rounded to 16 bits,
/// the sampler's weights to its own precision). A cell outside the table
/// hashes as before. **Unset: `filtered` on Android, off elsewhere** (the
/// owner, 2026-11-29); `off` off anywhere.
pub const NOISE_LEVER: &str = "MERCS_PLUMES_NOISE";

/// Whether [`NOISE_LEVER`] says `filtered`, said once.
#[must_use]
pub fn filtered_noise() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = super::lever_or_android(
            std::env::var(NOISE_LEVER).ok().as_deref(),
            "filtered",
            super::ANDROID,
        );
        if on {
            println!("plumes: the smoke's noise read in one filtered sample a cell ({NOISE_LEVER}=filtered)");
        }
        on
    })
}

/// The lattice's gathered cell, which [`filtered`] replaces.
const GATHERED: &str =
    "        let g = textureGather(0, hashes, hash_sampler, vec2<f32>(at + 1) / f32(HASH_SIDE));
        a = g.w;
        b = g.z;
        c = g.x;
        d = g.y;
";

/// [`NOISE_LEVER`]'s cell: one bilinear read.
const FILTERED: &str = "        // MERCS_PLUMES_NOISE=filtered: the four corners blended by the
        // sampler, at the corner's texel centre moved by the smoothstep.
        return textureSampleLevel(hashes, hash_sampler, (vec2<f32>(at) + 0.5 + u) / f32(HASH_SIDE), 0.0).x;
";

/// A shader's text under [`NOISE_LEVER`]: the lattice's gathered cell made
/// one filtered read.
#[must_use]
pub fn filtered(source: &str) -> String {
    debug_assert_eq!(source.matches(GATHERED).count(), 1);
    source.replacen(GATHERED, FILTERED, 1)
}

/// **`MERCS_IMPACT_NORMAL=off`**: a shot's impact drawn about the world's
/// up and this shader's text as it was (ADR 0239; `crate::debris`'s
/// `NORMAL_LEVER` is this lever, read here, where the shell examples build
/// it too).
pub const IMPACT_NORMAL_LEVER: &str = "MERCS_IMPACT_NORMAL";

/// Whether [`IMPACT_NORMAL_LEVER`] leaves a shot's impact along the normal
/// of what it struck: not `off`. Said once.
#[must_use]
pub fn impact_normal_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(IMPACT_NORMAL_LEVER)
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        if on {
            println!(
                "impacts: a shot's impact drawn along the normal of the surface it struck ({IMPACT_NORMAL_LEVER}=off for the world's up)"
            );
        } else {
            println!(
                "impacts: a shot's impact drawn about the world's up, as before ({IMPACT_NORMAL_LEVER}=off)"
            );
        }
        on
    })
}

/// **The impacts' helpers** (ADR 0239, [`tilted`]): set before `vs_main`.
const VS_MAIN: &str =
    "@vertex\nfn vs_main(@builtin(vertex_index) index: u32, plume: Plume) -> Puff {";
const IMPACT_HELPERS: &str = "// MERCS_IMPACT_NORMAL (ADR 0239): **the surface a shot struck**, its normal as
// `debris.rs` packs it (`octahedral`: two fields, each 1 up, 0 none), and the
// shortest turn taking the world's up to it (`debris::turn_up`'s).
const IMPACT_LEVEL: mat3x3<f32> = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
fn impact_turn(o: vec2<f32>) -> mat3x3<f32> {
    var n = vec3<f32>(o.x, 1.0 - abs(o.x) - abs(o.y), o.y);
    if n.y < 0.0 {
        n = vec3<f32>((1.0 - abs(o.y)) * select(-1.0, 1.0, o.x >= 0.0), n.y, (1.0 - abs(o.x)) * select(-1.0, 1.0, o.y >= 0.0));
    }
    n = normalize(n);
    let k = 1.0 / max(1.0 + n.y, 0.05);
    return mat3x3<f32>(
        vec3<f32>(1.0 - n.x * n.x * k, -n.x, -n.x * n.z * k),
        n,
        vec3<f32>(-n.x * n.z * k, -n.z, 1.0 - n.z * n.z * k),
    );
}
// A dust's, a hit's or an explosion's: four bits a field in its seed's top byte.
fn impact_tilt_of(code: u32) -> mat3x3<f32> {
    if code == 0u {
        return IMPACT_LEVEL;
    }
    return impact_turn((vec2<f32>(f32(code & 0xFu), f32(code >> 4u)) - 8.0) / 7.0);
}
// A ring's, a scorch's or a sear's: eleven bits a field in its height.
fn impact_tilt_at(h: f32) -> mat3x3<f32> {
    if h < 0.5 {
        return IMPACT_LEVEL;
    }
    let c = u32(h + 0.5);
    return impact_turn((vec2<f32>(f32(c >> 11u), f32(c & 0x7FFu)) - 1024.0) / 1023.0);
}
// What rises from the surface: along its normal at first, bending to the
// world's up by `k`; the world's up itself, to the bit, where it is level.
fn rising(face: mat3x3<f32>, v: vec3<f32>, k: f32) -> vec3<f32> {
    if face[1].y >= 1.0 {
        return v;
    }
    return mix(face * v, v, k);
}

";

/// **`plumes.wgsl`'s lines an impact's normal turns** (ADR 0239, [`tilted`]):
/// each line as it is, and as it is unless [`IMPACT_NORMAL_LEVER`] is `off`.
/// The world's up (no normal) gives the same numbers to the bit: a turn by
/// the identity, sums kept in their order.
const TILTED: [(&str, &str); 17] = [
    // A scorch or a sear: lying in the face's plane, lifted off it.
    (
        "        let x = vec3<f32>(cos(turn), 0.0, sin(turn));\n        let z = vec3<f32>(-sin(turn), 0.0, cos(turn));\n",
        "        let face = impact_tilt_at(h);\n        let x = face * vec3<f32>(cos(turn), 0.0, sin(turn));\n        let z = face * vec3<f32>(-sin(turn), 0.0, cos(turn));\n",
    ),
    (
        "        at.y += dot(rise, vec2<f32>(at.x - plume.base.x, at.z - plume.base.z)) + w * MARK_LIFT;\n",
        "        at.y += dot(rise, vec2<f32>(at.x - plume.base.x, at.z - plume.base.z)) + w * MARK_LIFT;\n        at += (face[1] - vec3<f32>(0.0, 1.0, 0.0)) * w * MARK_LIFT;\n",
    ),
    // The shockwave: a ring in the surface's plane.
    (
        "    } else if kind == KIND_SHOCK {\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
        "    } else if kind == KIND_SHOCK {\n        let face = impact_tilt_at(h);\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
    ),
    (
        "        place = plume.base + vec3<f32>(cos(around), 0.0, sin(around)) * out_to + vec3<f32>(0.0, w * 0.025 * (1.0 + s), 0.0);\n",
        "        place = plume.base + face * (vec3<f32>(cos(around), 0.0, sin(around)) * out_to) + face * vec3<f32>(0.0, w * 0.025 * (1.0 + s), 0.0);\n",
    ),
    // A laser's or a round's hit: sparks thrown off the face, the wisp
    // rising off it, the kick of dust along it.
    (
        "    } else if kind == KIND_HIT {\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
        "    } else if kind == KIND_HIT {\n        let face = impact_tilt_of(seed >> 24u);\n        let seed = seed & 0xFFFFFFu;\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
    ),
    (
        "            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 0.8 + 0.2, q4 - 0.5));\n",
        "            let thrown = face * normalize(vec3<f32>(q2 - 0.5, q3 * 0.8 + 0.2, q4 - 0.5));\n",
    ),
    (
        "            place = plume.base + vec3<f32>((q2 - 0.5) * w * s, w * (0.5 + 6.0 * s), (q3 - 0.5) * w * s) + wind * w * 3.0 * s * s;\n",
        "            place = plume.base + rising(face, vec3<f32>((q2 - 0.5) * w * s, w * (0.5 + 6.0 * s), (q3 - 0.5) * w * s), smoothstep(0.0, 0.5, s)) + wind * w * 3.0 * s * s;\n",
    ),
    (
        "            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 0.9, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
        "            let thrown = face * normalize(vec3<f32>(q2 - 0.5, q3 * 0.9, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
    ),
    (
        "            place = plume.base + way * w * 1.5 * s + vec3<f32>(0.0, w * (0.3 + 1.5 * q4) * sqrt(s), 0.0);\n",
        "            place = plume.base + face * (way * w * 1.5 * s) + face * vec3<f32>(0.0, w * (0.3 + 1.5 * q4) * sqrt(s), 0.0);\n",
    ),
    // An explosion: its flash, fire and sparks thrown about the normal, its
    // smoke rising off it and bending up.
    (
        "    } else if kind == KIND_EXPLOSION {\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
        "    } else if kind == KIND_EXPLOSION {\n        let face = impact_tilt_of(seed >> 24u);\n        let seed = seed & 0xFFFFFFu;\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
    ),
    (
        "        let way = normalize(vec3<f32>(q2 - 0.5, q3 * 0.9 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
        "        let way = face * normalize(vec3<f32>(q2 - 0.5, q3 * 0.9 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
    ),
    (
        "            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 1.1 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
        "            let thrown = face * normalize(vec3<f32>(q2 - 0.5, q3 * 1.1 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));\n",
    ),
    (
        "            place = plume.base + way * w * 0.4 * (0.5 + 0.5 * q1) * (1.0 + 1.5 * s) + vec3<f32>(0.0, w * 0.2 + up, 0.0) + wind * h * 0.5 * s * s;\n",
        "            place = plume.base + way * w * 0.4 * (0.5 + 0.5 * q1) * (1.0 + 1.5 * s) + rising(face, vec3<f32>(0.0, w * 0.2 + up, 0.0), smoothstep(0.0, 0.5, s)) + wind * h * 0.5 * s * s;\n",
    ),
    // Dust: the column thrown off the surface and bending up as it hangs,
    // the skirt rolling out along it.
    (
        "    } else if kind == KIND_DUST {\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
        "    } else if kind == KIND_DUST {\n        let face = impact_tilt_of(seed >> 24u);\n        let seed = seed & 0xFFFFFFu;\n        let age = clock - f32(seed) / TICKS_PER_SECOND;\n",
    ),
    (
        "            place = plume.base + way * w * (0.05 + 0.3 * fill) * (0.3 + 0.7 * sqrt(s)) + vec3<f32>(0.0, up, 0.0);\n",
        "            place = plume.base + face * (way * w * (0.05 + 0.3 * fill) * (0.3 + 0.7 * sqrt(s))) + rising(face, vec3<f32>(0.0, up, 0.0), smoothstep(0.2, 0.7, s));\n",
    ),
    (
        "            place = plume.base + way * w * (0.1 + 0.5 * sqrt(s)) + vec3<f32>(0.0, w * 0.06 * (1.0 + s), 0.0);\n",
        "            place = plume.base + face * (way * w * (0.1 + 0.5 * sqrt(s))) + face * vec3<f32>(0.0, w * 0.06 * (1.0 + s), 0.0);\n",
    ),
    // The helpers, before `vs_main`.
    (VS_MAIN, ""),
];

/// **A shader's text with the impacts along their surface's normal** (ADR
/// 0239, [`IMPACT_NORMAL_LEVER`]): [`TILTED`]'s lines replaced and
/// [`IMPACT_HELPERS`] set before `vs_main`.
#[must_use]
pub fn tilted(source: &str) -> String {
    let mut text = source.to_owned();
    for (old, new) in TILTED {
        debug_assert_eq!(text.matches(old).count(), 1, "{old}");
        let new = if old == VS_MAIN {
            format!("{IMPACT_HELPERS}{VS_MAIN}")
        } else {
            new.to_owned()
        };
        text = text.replacen(old, &new, 1);
    }
    text
}

/// **`MERCS_IMPACT_SPARKS=off`**: four of a shot's impact effects left as
/// they were drawn before ADR 0239's second part, which is not at all
/// (`crate::debris`'s further plumes: a shell's sparks, a PPC's and a Gauss
/// slug's further sparks, a Gauss slug's dust, whose seeds were their tick
/// XORed with a constant, and the shader reads a seed as the tick it starts
/// at), and this shader's text as it was. Unset or anything else: each
/// starts at its tick, numbered by its `again` in the kind byte's bits 5 to
/// 7 ([`sparked`]), which gives it its own puffs.
pub const IMPACT_SPARKS_LEVER: &str = "MERCS_IMPACT_SPARKS";

/// Whether [`IMPACT_SPARKS_LEVER`] draws the four: not `off`. Said once.
#[must_use]
pub fn impact_sparks_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(IMPACT_SPARKS_LEVER)
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        if on {
            println!(
                "impacts: a shell's sparks, a PPC's and a Gauss slug's further sparks and a Gauss slug's dust drawn from their tick ({IMPACT_SPARKS_LEVER}=off as before: not drawn)"
            );
        } else {
            println!(
                "impacts: a shell's sparks, a PPC's and a Gauss slug's further sparks and a Gauss slug's dust as before, not drawn ({IMPACT_SPARKS_LEVER}=off)"
            );
        }
        on
    })
}

/// A further plume's `again` (0 to 7) as the kind byte's bits 5 to 7:
/// every kind's number is under 32.
fn again_bits(again: u8) -> u32 {
    u32::from(again & 7) << 5
}

/// The kind byte's reading, which [`sparked`] narrows to bits 0 to 4 and
/// follows with the further plume's `again`.
const KIND_BYTE: &str = "    let kind = plume.kind_seed.x & 0xFFu;\n";
const KIND_AND_AGAIN: &str = "    let kind = plume.kind_seed.x & 0x1Fu;
    // MERCS_IMPACT_SPARKS (ADR 0239): a further plume of an effect from the
    // same tick, its number in the kind byte's bits 5 to 7, throws its own
    // puffs (0, the first, as ever).
    let again = ((plume.kind_seed.x >> 5u) & 7u) * 0x9E3779B9u;
";
/// The census's kind byte ([`census_source`]), narrowed as the shader's.
const CENSUS_KIND: &str = "    out.kind = plume.kind_seed.x & 0xFFu;\n";

/// The puffs' draws an explosion's, a Gauss strike's and a dust's take from
/// their seed, which [`sparked`] takes from the seed and `again`.
const AGAIN_CHANNELS: [u32; 14] = [41, 42, 43, 44, 45, 71, 72, 73, 74, 75, 21, 22, 23, 24];

/// **A shader's text with a further plume's own puffs** (ADR 0239,
/// [`IMPACT_SPARKS_LEVER`]): the kind byte read as its low five bits and
/// `again`, and an explosion's, a Gauss strike's and a dust's draws taken
/// from their seed XOR `again` (the seed itself where it is 0); the census's
/// kind byte narrowed as well where the text is the census's. Its time is
/// its seed's, as every plume's.
#[must_use]
pub fn sparked(source: &str) -> String {
    debug_assert_eq!(source.matches(KIND_BYTE).count(), 1);
    let mut text = source.replacen(KIND_BYTE, KIND_AND_AGAIN, 1);
    for channel in AGAIN_CHANNELS {
        let old = format!("random(seed, which, {channel}u)");
        debug_assert_eq!(text.matches(&old).count(), 1, "{old}");
        text = text.replacen(&old, &format!("random(seed ^ again, which, {channel}u)"), 1);
    }
    text.replacen(
        CENSUS_KIND,
        "    out.kind = plume.kind_seed.x & 0x1Fu;\n",
        1,
    )
}

/// A shader's text as the levers say: [`filtered`] under [`NOISE_LEVER`],
/// [`wrapped`] under [`WRAP_LEVER`], [`layered`] under [`LAYERS_LEVER`],
/// [`tilted`] unless [`IMPACT_NORMAL_LEVER`] is `off`, [`sparked`] unless
/// [`IMPACT_SPARKS_LEVER`] is `off`, else as it is.
fn noised(source: String) -> String {
    let source = if impact_normal_on() {
        tilted(&source)
    } else {
        source
    };
    let source = if filtered_noise() {
        filtered(&source)
    } else {
        source
    };
    let source = if wrapped_table() {
        wrapped(&source)
    } else {
        source
    };
    let source = match layers() {
        Some(layers) => layered(&source, layers),
        None => source,
    };
    if impact_sparks_on() {
        sparked(&source)
    } else {
        source
    }
}

/// `MERCS_PLUMES_LAYERS`: **fewer, larger, richer puffs, and none filling
/// the view** (the android lane's Mali work, 2026-11-28; a look change:
/// **unset, `on` on Android, none elsewhere**, the owner 2026-11-29; `off`
/// none anywhere). On the owner's phone a frame after a missile volley shades
/// about five screens of smoke fragments (the census in the window: an
/// explosion's smoke 48% of them, the single trail puffs 25%, a fire's smoke
/// 16%), and on a tiler every blended layer is shaded whole. For those kinds
/// (an explosion's smoke, a fire's smoke, a smoke column, a single puff)
/// the lever keeps a share of the puffs, chosen by their seed's hash, and
/// makes each kept one larger and its cover thicker by the smoke it stands
/// for: the same optical depth (`-ln(1 - a)`) in all, spread over the kept
/// puffs' area (`1 - (1 - a)^(1 / (keep * grow^2))`; the first form,
/// `^(1 / keep)`, drew a thicker cloud than none); and a puff whose radius on the screen
/// passes `near` of the viewport's half height fades away by twice that and
/// is not drawn past it (as `NEAR_FADE` does by distance). `on` is
/// [`Layers::ON`]; three numbers `keep,grow,near` set them (`near` 0: no
/// clamp; `keep` 1: every puff).
pub const LAYERS_LEVER: &str = "MERCS_PLUMES_LAYERS";

/// [`LAYERS_LEVER`]'s numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layers {
    /// The share of the layered kinds' puffs drawn, 0 to 1.
    pub keep: f32,
    /// How much wider each one drawn is.
    pub grow: f32,
    /// The radius on the screen, in half heights, from which a puff fades
    /// (gone by twice it); 0 for none.
    pub near: f32,
}

impl Layers {
    /// `on`: a quarter of the puffs, 1.35 times wider, fading from 0.6 (the
    /// owner, 2026-11-28: the strong form fine, further where it pays,
    /// performance before likeness; `0.5,1.25,0.6` was the first `on`).
    pub const ON: Self = Self {
        keep: 0.25,
        grow: 1.35,
        near: 0.6,
    };

    /// The lever's value: `on`, or `keep,grow,near`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        if value.eq_ignore_ascii_case("on") {
            return Some(Self::ON);
        }
        let numbers: Vec<f32> = value
            .split(',')
            .map(|n| n.trim().parse::<f32>())
            .collect::<Result<_, _>>()
            .ok()?;
        let [keep, grow, near] = numbers[..] else {
            return None;
        };
        let fine = (0.05..=1.0).contains(&keep)
            && (0.5..=3.0).contains(&grow)
            && (0.0..=10.0).contains(&near);
        fine.then_some(Self { keep, grow, near })
    }
}

/// [`LAYERS_LEVER`]'s reading, said once.
#[must_use]
pub fn layers() -> Option<Layers> {
    static ASKED: std::sync::OnceLock<Option<Layers>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        // Unset: `on` on Android (the owner, 2026-11-29), none elsewhere;
        // `off` none anywhere.
        let value = match std::env::var(LAYERS_LEVER).ok() {
            Some(value) if !value.trim().is_empty() => value,
            _ if super::ANDROID => "on".to_owned(),
            _ => return None,
        };
        if value.trim().eq_ignore_ascii_case("off") {
            return None;
        }
        let layers = Layers::parse(&value);
        match layers {
            Some(l) => println!(
                "plumes: fewer, larger, richer puffs ({LAYERS_LEVER}={value}: keep {}, grow {}, near {})",
                l.keep, l.grow, l.near
            ),
            None => println!(
                "plumes: {LAYERS_LEVER}={value} not understood (on, or keep,grow,near): every puff as ever"
            ),
        }
        layers
    })
}

/// Where [`layered`] puts its lines: after every kind has placed its puff,
/// before its corners are laid.
const LAID: &str = "    let sides = across();\n";

/// A shader's text under [`LAYERS_LEVER`].
#[must_use]
pub fn layered(source: &str, layers: Layers) -> String {
    debug_assert_eq!(source.matches(LAID).count(), 1);
    let Layers { keep, grow, near } = layers;
    let lines = format!(
        "    // MERCS_PLUMES_LAYERS: fewer, larger, richer puffs; none filling the view.
    let layered = (kind == KIND_EXPLOSION && lit == 0.25 && ((plume.kind_seed.x >> 10u) & 1u) == 0u)
        || (kind == KIND_FIRE && !flame) || kind == KIND_SMOKE || kind == KIND_PUFF;
    if layered && {keep:?} < 1.0 {{
        if random(seed, which, 77u) >= {keep:?} {{
            return out;
        }}
        radius *= {grow:?};
        colour.a = 1.0 - pow(1.0 - clamp(colour.a, 0.0, 1.0), {depth:?});
    }}
    if layered && {near:?} > 0.0 {{
        let vp = frame.view_projection;
        let depth = dot(vec4<f32>(vp[0].w, vp[1].w, vp[2].w, vp[3].w), vec4<f32>(place, 1.0));
        let focal = length(vec3<f32>(vp[0].y, vp[1].y, vp[2].y));
        let screen = radius * focal / max(depth, 1.0);
        let shown = 1.0 - smoothstep({near:?}, {twice:?}, screen);
        if shown <= 0.0 {{
            return out;
        }}
        // (A smoke pixel's glow is weighed by its cover too.)
        colour.a *= shown;
    }}
{LAID}",
        twice = 2.0 * near,
        // The same smoke in all: the dropped puffs' optical depth
        // (`-ln(1 - a)`) spread over the kept ones' larger area.
        depth = 1.0 / (keep * grow * grow),
    );
    source.replacen(LAID, &lines, 1)
}

/// `MERCS_PLUMES_WRAP=on`: **the lattice's table wraps** (the android lane's
/// Mali work, 2026-11-28). The table holds the lattice's hashes for 128 cells
/// a side; a cell outside it hashes its four corners in integer maths (three
/// PCG steps each). An explosion's churn runs on with the mission's clock and
/// leaves the table within a minute, so a fireball's pixel then hashes 24
/// corners, and that path's 50 registers hold the whole pixel shader at half
/// occupancy on the owner's phone (`malioc`, Mali G1: the fireball's path
/// 5.08 arithmetic cycles out of the table, 2.03 in it). Under the lever the
/// cell is taken modulo the table and the sampler repeats, so every cell is
/// read from it: the noise repeats every 128 cells, the same inside the
/// table to the bit, another (still the table's) pattern outside it.
/// **Unset: on on Android, off elsewhere** (the owner, 2026-11-29); `off`
/// off anywhere.
pub const WRAP_LEVER: &str = "MERCS_PLUMES_WRAP";

/// Whether [`WRAP_LEVER`] says `on`, said once.
#[must_use]
pub fn wrapped_table() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = super::lever_or_android(
            std::env::var(WRAP_LEVER).ok().as_deref(),
            "on",
            super::ANDROID,
        );
        if on {
            println!(
                "plumes: the lattice's table wraps, every cell read from it ({WRAP_LEVER}=on)"
            );
        }
        on
    })
}

/// The lattice's cell in the table, and its test, which [`wrapped`] replaces.
const CELL: &str = "    let at = i - vec2<i32>(HASH_FROM);\n";
const IN_TABLE: &str = "    if all(at >= vec2<i32>(0)) && all(at < vec2<i32>(HASH_SIDE - 1)) {\n";

/// A shader's text under [`WRAP_LEVER`]: the cell taken modulo the table's
/// side (a power of two, so a mask, which is a modulo for negative cells
/// too) and always read from it, the hashing fallback dead.
#[must_use]
pub fn wrapped(source: &str) -> String {
    debug_assert_eq!(source.matches(CELL).count(), 1);
    debug_assert_eq!(source.matches(IN_TABLE).count(), 1);
    source
        .replacen(
            CELL,
            "    // MERCS_PLUMES_WRAP=on: the cell modulo the table, the sampler repeating.\n    let at = (i - vec2<i32>(HASH_FROM)) & vec2<i32>(HASH_SIDE - 1);\n",
            1,
        )
        .replacen(IN_TABLE, "    if true {\n", 1)
}

/// `MERCS_PLUMES_F16=on`: **the plumes' pixel in 16-bit maths** (the android
/// lane's Mali work, 2026-11-28). On the owner's phone a smoke frame spends
/// 5.1 ms shading the puffs, all of it 32-bit (`malioc`: 0% 16-bit
/// arithmetic), and Mali runs two 16-bit operations in a 32-bit lane. Under
/// the lever, and only where the device offers `SHADER_F16` (asked of it then
/// alone, [`f16_features`]), the full pass's `fs_main` is
/// `plumes_f16.wgsl`'s twin: colour, light, density and fog in `f16`, the
/// noise's coordinates and lattice and the varyings 32-bit. Not exact by
/// design. Off, nothing is asked of the device and the shader is as it was.
pub const F16_LEVER: &str = "MERCS_PLUMES_F16";

/// Whether [`F16_LEVER`] says `on`, read once.
#[must_use]
pub fn f16_requested() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(F16_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on")))
}

/// The features [`F16_LEVER`] asks of the device: `SHADER_F16` where it is
/// asked and the adapter has it, else none.
#[must_use]
pub fn f16_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    if f16_requested() {
        adapter.features() & wgpu::Features::SHADER_F16
    } else {
        wgpu::Features::empty()
    }
}

/// Whether the plumes shade in 16 bits on `device`: the lever on and the
/// feature granted. Said once.
fn f16_shading(device: &wgpu::Device) -> bool {
    static SAID: std::sync::Once = std::sync::Once::new();
    let on = f16_requested() && device.features().contains(wgpu::Features::SHADER_F16);
    SAID.call_once(|| {
        if on {
            println!("plumes: the pixel shaded in 16-bit maths ({F16_LEVER}=on)");
        } else if f16_requested() {
            println!("plumes: {F16_LEVER}=on, but the device has no SHADER_F16: 32-bit as ever");
        }
    });
    on
}

/// `plumes.wgsl`'s own text, whose `fs_main` runs to its end.
const PLUMES_TEXT: &str = include_str!("plumes.wgsl");

/// The 16-bit twin of `plumes.wgsl`'s `fs_main` ([`F16_LEVER`]).
const FS_MAIN_F16: &str = include_str!("plumes_f16.wgsl");

/// The 32-bit `fs_main`'s text, which [`sixteen`] replaces.
fn fs_main_text() -> &'static str {
    let at = PLUMES_TEXT.find(FS_MAIN).expect("plumes.wgsl's fs_main");
    &PLUMES_TEXT[at..]
}

/// A shader's text under [`F16_LEVER`]: `enable f16;` first and its 32-bit
/// `fs_main` the twin's. The source holds [`SHADER`]'s `fs_main` as it is
/// (after [`filtered`], which changes only the lattice above it).
#[must_use]
pub fn sixteen(source: &str) -> String {
    let f32_main = fs_main_text();
    debug_assert_eq!(source.matches(f32_main).count(), 1);
    format!("enable f16;\n{}", source.replacen(f32_main, FS_MAIN_F16, 1))
}

/// A 32-bit float as a 16-bit one's bits, rounded to the nearest (ties to
/// even): for the hashes' table under [`NOISE_LEVER`], whose numbers are 0
/// to 1.
#[must_use]
pub fn half_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xFF) as i32;
    let mantissa = bits & 0x007F_FFFF;
    if exponent == 0xFF {
        return sign | 0x7C00 | if mantissa != 0 { 0x200 } else { 0 };
    }
    let e = exponent - 127 + 15;
    if e >= 0x1F {
        return sign | 0x7C00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = mantissa | 0x0080_0000;
        let shift = (14 - e) as u32;
        let half = m >> shift;
        let rest = m & ((1 << shift) - 1);
        let mid = 1 << (shift - 1);
        let up = rest > mid || (rest == mid && half & 1 == 1);
        return sign | (half + u32::from(up)) as u16;
    }
    let half = ((e as u32) << 10) | (mantissa >> 13);
    let rest = mantissa & 0x1FFF;
    let up = rest > 0x1000 || (rest == 0x1000 && half & 1 == 1);
    sign | (half + u32::from(up)) as u16
}

/// The shader's `Frame`: one matrix and ten vec4s.
const BLOCK_SIZE: u64 = 64 + 10 * 16 + mercs_render::fog_layer::TERMS_BYTES;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;
/// A plume's bytes: its base, its card's size, its kind and seed.
pub const PLUME_BYTES: u64 = 12 + 8 + 8;
/// The shader's PUFFS: each plume's billboards, [`CORNERS`] corners each.
const PUFFS: u32 = 48;
/// The shader's CORNERS: a puff's octagon's (`plumes.wgsl`'s `octagon`).
const CORNERS: u32 = 8;
/// **A puff's six triangles** over its octagon's corners: the four cut
/// corners, then the square inside them (its diagonal 0 4 the quad's).
const OCTAGON: [u16; 18] = [0, 1, 2, 2, 3, 4, 4, 5, 6, 6, 7, 0, 0, 2, 4, 0, 4, 6];
/// A puff's indices.
const PUFF_INDICES: u32 = OCTAGON.len() as u32;

/// **The index buffer's bytes**: [`OCTAGON`] for each of a plume's
/// [`PUFFS`], each puff's corners after the last's.
#[must_use]
pub fn octagon_indices() -> Vec<u8> {
    let corners = u16::try_from(CORNERS).expect("eight");
    (0..u16::try_from(PUFFS).expect("48"))
        .flat_map(|puff| OCTAGON.iter().map(move |k| puff * corners + k))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// What the device holds for the plumes.
pub(super) struct Plumes {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    plumes: wgpu::Buffer,
    /// The puffs' octagons' triangles ([`octagon_indices`]).
    indices: wgpu::Buffer,
    /// The lattice's hashes ([`hash_texels`]) and the sampler its gather takes.
    hashes: wgpu::TextureView,
    hash_sampler: wgpu::Sampler,
    /// The half-resolution plumes' pipelines and target (`MERCS_PLUMES_HALF`),
    /// made on their first draw; `Err` where the device refused them.
    half: Option<Result<Half, String>>,
    /// The census's counts and their group (`MERCS_PLUMES_CENSUS=on`).
    census: Option<GpuCensus>,
}

/// The census's counts on the device, and a buffer to read them back by.
struct GpuCensus {
    counts: wgpu::Buffer,
    readback: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// **The half-resolution plumes** (the M2's heavy fights, 2026-10-28: the
/// plumes' pixels cost about 19 ms of 40 at 1920x1200, and 3 at 960x600):
/// each view's plumes drawn into a target of half the frame's width and
/// height, tested against the scene's depth there (`fs_half`), and laid
/// over the frame at the point the full-resolution draw stood
/// (`plumes_half.wgsl`). The frame's render pass is ended for them and
/// begun again. Drawn where the particles' resolution
/// ([`plumes_dynamic::resolution`]: the Graphics page's, `MERCS_PLUMES_HALF`
/// over it) is Half, or Dynamic and its rule says so; never while the GPU
/// counts or the timers' marks inside passes are taken, which a broken pass
/// would lose ([`Hardware::plumes_at_half`]).
///
/// The half-resolution plumes' pipelines, and their target at the size it
/// was made for.
pub(super) struct Half {
    pipeline: wgpu::RenderPipeline,
    depth_layout: wgpu::BindGroupLayout,
    composite: wgpu::RenderPipeline,
    composite_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    target: super::scene_scale::Kept<HalfTarget>,
}

struct HalfTarget {
    size: (u32, u32),
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(super) struct Held {
    store: Option<Plumes>,
    refused: bool,
    dynamic: DynamicHeld,
}

impl Held {
    /// The window's display rate, for Dynamic's budget.
    pub(super) fn set_hertz(&mut self, hertz: Option<f64>) {
        self.dynamic.hertz = hertz;
    }

    /// The window's display rate, as [`Self::set_hertz`] was given it.
    pub(super) const fn hertz(&self) -> Option<f64> {
        self.dynamic.hertz
    }
}

/// **The particles' Dynamic resolution on this device**
/// ([`plumes_dynamic::Dynamic`]): made at the first frame it decides, with
/// the frames drawn and not yet timed.
#[derive(Default)]
struct DynamicHeld {
    hertz: Option<f64>,
    state: Option<plumes_dynamic::Dynamic>,
    started: Option<Instant>,
    /// The timer's frame decided last, and how it is drawn.
    decided: Option<u64>,
    half: bool,
    /// The frames drawn and not yet timed: the timer's number, when, at
    /// half or not, the puffs.
    drawn: VecDeque<(u64, Duration, bool, u32)>,
    /// That no timer runs, said once.
    said: bool,
}

/// The frames held for their timings, at most.
const DRAWN_HELD: usize = 64;

/// **The puffs a pass's plumes draw**: one each of its single billboards,
/// [`PUFFS`] each of the rest.
fn puffs_of(commands: &[super::Command]) -> u32 {
    commands
        .iter()
        .filter_map(|command| match command {
            super::Command::Plumes(recorded) => {
                let all = recorded.plumes.end - recorded.plumes.start;
                Some(recorded.single + (all - recorded.single) * PUFFS)
            }
            _ => None,
        })
        .sum()
}

/// A pass's plumes: the views' blocks and every view's plumes, end to end.
#[derive(Default)]
pub(super) struct Pending {
    blocks: Vec<u8>,
    plumes: Vec<u8>,
}

/// One recorded draw: its block's offset and its run of plumes.
#[derive(Clone)]
pub(super) struct Recorded {
    block: u32,
    plumes: std::ops::Range<u32>,
    /// How many of them, from the first, draw one billboard only (a blast
    /// mark, a trail's puff): drawn one octagon each, not [`PUFFS`] times
    /// each (item 13's cost run: 8,675 plumes, nearly all puffs).
    single: u32,
}

/// **How many of `plumes`, from the first, draw one billboard only**: the
/// shader draws a [`PlumeKind::Mark`] and a [`PlumeKind::Puff`] from
/// their first puff alone.
#[must_use]
pub fn single_run(plumes: &[Plume]) -> u32 {
    plumes
        .iter()
        .take_while(|p| {
            matches!(
                p.kind,
                PlumeKind::Mark(_) | PlumeKind::Puff(_) | PlumeKind::Sear
            )
        })
        .count() as u32
}

/// **`MERCS_PLUMES_CENSUS=on`**: what each recorded draw hands the shader,
/// counted by kind, in the run drawn one billboard each and in the tail
/// drawn [`PUFFS`] each; a cumulative line every 120 draws (the last one
/// printed is the run's), with the vertex invocations they cost.
#[must_use]
pub fn census_requested() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var("MERCS_PLUMES_CENSUS")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on"))
    })
}

/// A kind's name in the census.
fn kind_name(kind: PlumeKind) -> &'static str {
    match kind {
        PlumeKind::Smoke => "smoke",
        PlumeKind::Fire => "fire",
        PlumeKind::FireOut(_) => "fire-out",
        PlumeKind::Spray => "spray",
        PlumeKind::Splash => "splash",
        PlumeKind::Plunge(_) => "plunge",
        PlumeKind::Dust(..) => "dust",
        PlumeKind::Explosion { .. } => "explosion",
        PlumeKind::Nuke { .. } => "nuke",
        PlumeKind::Streak { .. } => "streak",
        PlumeKind::Puff(_) => "puff",
        PlumeKind::Shock(_) => "shock",
        PlumeKind::Sear => "sear",
        PlumeKind::Bolt { .. } => "bolt",
        PlumeKind::Arc => "arc",
        PlumeKind::Jet => "jet",
        PlumeKind::Globe => "globe",
        PlumeKind::Beam(_) => "beam",
        PlumeKind::Hit(_) => "hit",
        PlumeKind::Gauss { .. } => "gauss",
        PlumeKind::Mark(_) => "mark",
    }
}

#[derive(Default)]
struct Census {
    draws: u64,
    /// By kind: (in the single run, in the tail), summed over draws.
    kinds: std::collections::BTreeMap<&'static str, (u64, u64)>,
    most_single: u64,
    most_tail: u64,
    /// The device's counts, read every [`CENSUS_READ`] draws and the
    /// device's own cleared then (its words would overflow over a run).
    fragments: Vec<u64>,
}

/// How often the device's census is read and cleared, in draws.
const CENSUS_READ: u64 = 10;

thread_local! {
    static CENSUS: std::cell::RefCell<Census> = std::cell::RefCell::default();
}

/// The device's counts so far, the device waited for.
fn read_census(device: &wgpu::Device, queue: &wgpu::Queue, census: &GpuCensus) -> Option<Vec<u32>> {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("plumes census read"),
    });
    encoder.copy_buffer_to_buffer(&census.counts, 0, &census.readback, 0, CENSUS_BYTES);
    encoder.clear_buffer(&census.counts, 0, None);
    queue.submit([encoder.finish()]);
    let slice = census.readback.slice(..);
    super::gpu_wait::map_read(device, slice, "the plumes' census").ok()?;
    let words = slice
        .get_mapped_range()
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    census.readback.unmap();
    Some(words)
}

fn census(plumes: &[Plume], single: u32, fragments: Option<&[u32]>) {
    CENSUS.with(|c| {
        let mut c = c.borrow_mut();
        c.draws += 1;
        if let Some(f) = fragments {
            c.fragments.resize(128, 0);
            for (sum, &w) in c.fragments.iter_mut().zip(f) {
                *sum += u64::from(w);
            }
        }
        for (i, p) in plumes.iter().enumerate() {
            let entry = c.kinds.entry(kind_name(p.kind)).or_default();
            if i < single as usize {
                entry.0 += 1;
            } else {
                entry.1 += 1;
            }
        }
        let tail = (plumes.len() - single as usize) as u64;
        c.most_single = c.most_single.max(u64::from(single));
        c.most_tail = c.most_tail.max(tail);
        if c.draws % 120 == 0 {
            let n = c.draws as f64;
            let (s, t): (u64, u64) = c.kinds.values().fold((0, 0), |a, v| (a.0 + v.0, a.1 + v.1));
            let mut line = format!(
                "plumes census: {} draws; a draw's mean single {:.0} (most {}), tail {:.0} (most {}); vertices a draw {:.0} (single {:.0}, tail {:.0});",
                c.draws,
                s as f64 / n,
                c.most_single,
                t as f64 / n,
                c.most_tail,
                (s * u64::from(CORNERS) + t * u64::from(PUFFS) * u64::from(CORNERS)) as f64 / n,
                (s * u64::from(CORNERS)) as f64 / n,
                (t * u64::from(PUFFS) * u64::from(CORNERS)) as f64 / n,
            );
            for (name, (s, t)) in &c.kinds {
                line += &format!(" {name} {:.0}/{:.0}", *s as f64 / n, *t as f64 / n);
            }
            println!("{line}");
            // The device's: a draw's mean fragments by look (shaded, in the
            // disc, adding nothing, of a puff of no colour at all).
            if c.fragments.iter().any(|&w| w > 0) {
                let f = c.fragments.clone();
                let mut line = format!("plumes census: fragments a draw over {} draws:", c.draws);
                let mut all = [0u64; 4];
                for (look, name) in LOOKS.iter().enumerate() {
                    let q: [u64; 4] = std::array::from_fn(|k| f[look * 4 + k]);
                    if q[0] == 0 {
                        continue;
                    }
                    for (a, q) in all.iter_mut().zip(q) {
                        *a += q;
                    }
                    line += &format!(
                        " {name} {:.0} (disc {:.0}, nothing {:.0}, colourless {:.0});",
                        q[0] as f64 / n,
                        q[1] as f64 / n,
                        q[2] as f64 / n,
                        q[3] as f64 / n
                    );
                }
                line += &format!(
                    " all {:.0} (disc {:.0}, nothing {:.0}, colourless {:.0})",
                    all[0] as f64 / n,
                    all[1] as f64 / n,
                    all[2] as f64 / n,
                    all[3] as f64 / n
                );
                println!("{line}");
            }
        }
    });
}

/// **The puffs' octagons** (`plumes.wgsl`'s `octagon`, ADR 0145): a puff
/// whose radius on the screen is at least this many of the viewport's
/// pixels is drawn as the octagon about its disc, a smaller one as its
/// quad. `MERCS_PLUMES_OCTAGON_FROM=<pixels>` sets it (0 every puff an
/// octagon). Off by default, every puff its quad, the frames as before to
/// the bit: on the GTX 960 the octagons took 17% of the pass's fragments
/// and none of its time (13.09 ms either way at 0, 8, 16 and 32 pixels),
/// the corners they cut being the fragments `fs_main` discards on its first
/// lines. Kept as a lever for a GPU where a discarded fragment costs more.
pub const OCTAGON_FROM: f32 = f32::INFINITY;

/// The lever's reading, once: the pixels from which a puff is an octagon.
#[must_use]
pub fn octagon_from() -> f32 {
    static ASKED: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let asked = std::env::var("MERCS_PLUMES_OCTAGON_FROM").unwrap_or_default();
        asked
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|p| *p >= 0.0)
            .unwrap_or(OCTAGON_FROM)
    })
}

/// **One view's block**, as the shader's `Frame` reads it; `height` the
/// viewport's, pixels, by which the octagons' threshold is put in its half
/// heights (the up's `w`).
#[must_use]
pub fn block(frame: &PlumeFrame, depth_range: (f32, f32), height: f32) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    floats.extend(super::remade::clip_matrix(
        frame.view_projection,
        depth_range,
    ));
    let f = frame.forward.normalised();
    floats.extend([f.x, f.y, f.z, frame.seconds]);
    let u = frame.up.normalised();
    let from = octagon_from();
    let quads_under = if from.is_finite() {
        from / (height * 0.5).max(1.0)
    } else {
        1e30
    };
    floats.extend([u.x, u.y, u.z, quads_under]);
    for (towards, colour) in [
        (frame.sun, frame.sun_colour),
        (frame.fill, frame.fill_colour),
    ] {
        let d = towards.normalised();
        let lit = towards.dot(towards) > 0.0;
        floats.extend([d.x, d.y, d.z, if lit { 1.0 } else { 0.0 }]);
        floats.extend(colour);
        floats.push(0.0);
    }
    floats.extend(frame.ambient);
    floats.push(0.0);
    match frame.fog {
        Some(fog) => {
            floats.extend([fog.distance, fog.scale, 1.0, fog.curve.index()]);
            floats.extend(fog.colour.map(|c| f32::from(c) / 255.0));
            floats.push(0.0);
        }
        None => floats.extend([0.0; 8]),
    }
    let probing = if probe() == Probe::Off { 0.0 } else { 1.0 };
    floats.extend([frame.wind[0], 0.0, frame.wind[1], probing]);
    // The mist's layer of fog (ADR 0207).
    floats.extend(mercs_render::raster::FogLayer::terms(
        frame.fog.and_then(|fog| fog.layer),
    ));
    floats
}

/// **A plume as the instance buffer holds it.**
pub fn plume_bytes(plume: &Plume, out: &mut Vec<u8>) {
    for f in plume.base.iter().chain(&[plume.width, plume.height]) {
        out.extend_from_slice(&f.to_le_bytes());
    }
    // The kind in the low byte; a dust's colour in the three above it, a
    // mark's slopes in twelve bits each.
    let kind: u32 = match plume.kind {
        PlumeKind::Smoke => 0,
        PlumeKind::Fire => 1,
        // A fire going out: its out tick in the 24 bits over the kind.
        PlumeKind::FireOut(tick) => 1 | tick.min(0xFF_FFFF) << 8,
        PlumeKind::Spray => 2,
        PlumeKind::Splash => 3,
        // A heavy body's entry: the splash's kind, bit 8, its part in the
        // two bits over it and its copy in the two over those.
        PlumeKind::Plunge(part) => 3 | 1 << 8 | u32::from(part & 0xF) << 9,
        // (A further plume's `again` in the kind byte's bits 5 to 7, which
        // no kind's number reaches: [`sparked`].)
        PlumeKind::Dust([r, g, b], again) => {
            4 | again_bits(again) | u32::from(r) << 8 | u32::from(g) << 16 | u32::from(b) << 24
        }
        PlumeKind::Explosion {
            electric,
            sparks_only,
            again,
        } => 6 | again_bits(again) | u32::from(electric) << 8 | u32::from(sparks_only) << 9,
        // A nuke's: bit 10, its part in the four bits over it, the ground's
        // colour in five bits a channel over those.
        PlumeKind::Nuke {
            part,
            soil: [r, g, b],
        } => {
            let five = |c: u8| u32::from(c >> 3);
            6 | 1 << 10
                | u32::from(part & 0xF) << 11
                | five(r) << 15
                | five(g) << 20
                | five(b) << 25
        }
        PlumeKind::Streak { bearing, climb } => {
            let twelve = |v: i32| (v as u32) & 0xFFF;
            7 | twelve(i32::from(bearing)) << 8 | twelve(i32::from(climb.clamp(-2047, 2047))) << 20
        }
        PlumeKind::Puff([r, g, b]) => {
            8 | u32::from(r) << 8 | u32::from(g) << 16 | u32::from(b) << 24
        }
        PlumeKind::Shock([r, g, b]) => {
            9 | u32::from(r) << 8 | u32::from(g) << 16 | u32::from(b) << 24
        }
        PlumeKind::Sear => 10,
        PlumeKind::Bolt { ppc } => 14 | u32::from(ppc) << 8,
        PlumeKind::Arc => 15,
        PlumeKind::Jet => 18,
        PlumeKind::Globe => 16,
        PlumeKind::Beam([r, g, b]) => {
            13 | u32::from(r) << 8 | u32::from(g) << 16 | u32::from(b) << 24
        }
        PlumeKind::Hit([r, g, b]) => {
            12 | u32::from(r) << 8 | u32::from(g) << 16 | u32::from(b) << 24
        }
        PlumeKind::Gauss {
            bearing,
            climb,
            again,
        } => {
            let twelve = |v: i32| (v as u32) & 0xFFF;
            11 | again_bits(again)
                | twelve(i32::from(bearing)) << 8
                | twelve(i32::from(climb.clamp(-2047, 2047))) << 20
        }
        PlumeKind::Mark([x, z]) => {
            let twelve = |v: i16| u32::from(v.clamp(-2047, 2047) as u16 & 0xFFF);
            5 | twelve(x) << 8 | twelve(z) << 20
        }
    };
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&plume.seed.to_le_bytes());
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
    hashes: &wgpu::TextureView,
    hash_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("plumes"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: blocks,
                    offset: 0,
                    size: NonZeroU64::new(BLOCK_SIZE),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(hashes),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(hash_sampler),
            },
        ],
    })
}

/// The lattice's hashes on the device, written once.
fn hash_table(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::TextureView, wgpu::Sampler) {
    let size = wgpu::Extent3d {
        width: HASH_SIDE,
        height: HASH_SIDE,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("plumes hashes"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if filtered_noise() {
            wgpu::TextureFormat::R16Float
        } else {
            wgpu::TextureFormat::R32Float
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &if filtered_noise() {
            hash_texels()
                .chunks_exact(4)
                .flat_map(|b| half_bits(f32::from_le_bytes([b[0], b[1], b[2], b[3]])).to_le_bytes())
                .collect::<Vec<u8>>()
        } else {
            hash_texels()
        },
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(HASH_SIDE * if filtered_noise() { 2 } else { 4 }),
            rows_per_image: Some(HASH_SIDE),
        },
        size,
    );
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("plumes hashes"),
        // Repeating under MERCS_PLUMES_WRAP, so a cell on the table's last
        // row or column reads its far corners from the first.
        address_mode_u: if wrapped_table() {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        },
        address_mode_v: if wrapped_table() {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        },
        mag_filter: if filtered_noise() {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        },
        min_filter: if filtered_noise() {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        },
        ..wgpu::SamplerDescriptor::default()
    });
    (
        texture.create_view(&wgpu::TextureViewDescriptor::default()),
        sampler,
    )
}

fn blocks_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("plumes blocks"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn plumes_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("plumes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Plumes {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plumes"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(BLOCK_SIZE),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float {
                            filterable: filtered_noise(),
                        },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(if filtered_noise() {
                        wgpu::SamplerBindingType::Filtering
                    } else {
                        wgpu::SamplerBindingType::NonFiltering
                    }),
                    count: None,
                },
            ],
        });
        let census = census_requested();
        let source = match probe() {
            Probe::Off if census => {
                println!(
                    "plumes: MERCS_PLUMES_CENSUS, each fragment counted (never time a run with it)"
                );
                // The levers' text too, so the census counts what they draw.
                noised(census_source()).into()
            }
            Probe::Off if f16_shading(device) => noised(sixteen(SHADER)).into(),
            Probe::Off => noised(SHADER.to_owned()).into(),
            probe => {
                println!(
                    "plumes: MERCS_PLUMES_PROBE={probe:?}, a diagnostic: the pass is not drawn as it is"
                );
                probe_source(probe).into()
            }
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plumes.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source),
        });
        let census_layout = (census && probe() == Probe::Off).then(|| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("plumes census"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(CENSUS_BYTES),
                    },
                    count: None,
                }],
            })
        });
        let layouts: Vec<&wgpu::BindGroupLayout> = std::iter::once(&layout)
            .chain(census_layout.as_ref())
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plumes"),
            bind_group_layouts: &layouts,
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x2, 2 => Uint32x2
        ];
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("plumes"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: PLUME_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            // Against the world's depth, and not written to it.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if census_layout.is_some() {
                    "fs_census"
                } else {
                    "fs_main"
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: OVER,
                        alpha: OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let census = census_layout.map(|layout| {
            let counts = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("plumes census"),
                size: CENSUS_BYTES,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("plumes census read"),
                size: CENSUS_BYTES,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("plumes census"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: counts.as_entire_binding(),
                }],
            });
            GpuCensus {
                counts,
                readback,
                group,
            }
        });
        let blocks = blocks_buffer(device, 4 * BLOCK_SLOT);
        let (hashes, hash_sampler) = hash_table(device, queue);
        let group = make_group(device, &layout, &blocks, &hashes, &hash_sampler);
        let bytes = octagon_indices();
        let indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("plumes octagons"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&indices, 0, &bytes);
        Self {
            pipeline,
            layout,
            group,
            blocks,
            plumes: plumes_buffer(device, 64 * PLUME_BYTES),
            indices,
            hashes,
            hash_sampler,
            half: None,
            census,
        }
    }
}

/// Premultiplied: a flame adds its light with no cover, the smoke covers
/// what is behind it.
const OVER: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
    operation: wgpu::BlendOperation::Add,
};

impl Half {
    fn new(device: &wgpu::Device, plumes_layout: &wgpu::BindGroupLayout) -> Self {
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plumes half depth"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plumes.wgsl half"),
            source: wgpu::ShaderSource::Wgsl(
                noised(if f16_shading(device) {
                    half_of(&sixteen(SHADER))
                } else {
                    half_source()
                })
                .into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plumes half"),
            bind_group_layouts: &[plumes_layout, &depth_layout],
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x2, 2 => Uint32x2
        ];
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("plumes half"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: PLUME_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            // The depth test is the fragment's own (`fs_half`).
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_half"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: OVER,
                        alpha: OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plumes half composite"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let composite_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plumes_half.wgsl"),
            source: wgpu::ShaderSource::Wgsl(scaled_composite(half_scale()).into()),
        });
        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("plumes half composite"),
                bind_group_layouts: &[&composite_layout],
                push_constant_ranges: &[],
            });
        let composite = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("plumes half composite"),
            layout: Some(&composite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &composite_module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &composite_module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: OVER,
                        alpha: OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("plumes half"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            pipeline,
            depth_layout,
            composite,
            composite_layout,
            sampler,
            target: super::scene_scale::Kept::default(),
        }
    }

    /// The target for a frame of `width` by `height`, made again when the
    /// frame's size changed.
    /// With those for each of `all`, the sizes the render scale can step to.
    fn ensure_target(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        all: &[(u32, u32)],
    ) {
        let scale = half_scale();
        let (composite_layout, sampler) = (&self.composite_layout, &self.sampler);
        let make = |(width, height): (u32, u32)| {
            let size = (width.div_ceil(scale).max(1), height.div_ceil(scale).max(1));
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("plumes half"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FRAME_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("plumes half composite"),
                layout: composite_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            });
            HalfTarget { size, view, group }
        };
        self.target
            .take("the half-size smoke's target", (width, height), all, make);
    }
}

impl Hardware {
    pub(in crate::hardware) fn prepare_plumes(&mut self) -> bool {
        if self.plumes.refused || probe_none() {
            return false;
        }
        if self.plumes.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Plumes::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("plumes: the device will not draw the plumes ({error})");
                self.plumes.refused = true;
                return false;
            }
            self.plumes.store = Some(made);
        }
        true
    }

    /// **Record one view's plumes**: the view's block, its plumes after
    /// the pass's others, one command. `false` with none, or when the
    /// device refused the pipeline.
    pub(super) fn record_plumes(&mut self, frame: &PlumeFrame, plumes: &[Plume]) -> bool {
        if plumes.is_empty() || !self.prepare_plumes() {
            return false;
        }
        let floats = block(
            frame,
            self.viewport.depth_range,
            self.viewport.rect.height.max(0) as f32,
        );
        let pending = &mut self.pass.plumes;
        let at = pending.blocks.len().div_ceil(256) * 256;
        pending.blocks.resize(at, 0);
        for f in &floats {
            pending.blocks.extend_from_slice(&f.to_le_bytes());
        }
        pending.blocks.resize(at + BLOCK_SLOT as usize, 0);
        let first = (pending.plumes.len() as u64 / PLUME_BYTES) as u32;
        for plume in plumes {
            plume_bytes(plume, &mut pending.plumes);
        }
        let single = single_run(plumes);
        if census_requested() {
            let fragments = self.plumes.store.as_ref().and_then(|store| {
                let census = store.census.as_ref()?;
                if CENSUS.with(|c| (c.borrow().draws + 1) % CENSUS_READ != 0) {
                    return None;
                }
                read_census(&self.gpu.device, &self.gpu.queue, census)
            });
            census(plumes, single, fragments.as_deref());
        }
        self.pass.commands.push(super::Command::Plumes(Recorded {
            block: at as u32,
            plumes: first..first + plumes.len() as u32,
            single,
        }));
        true
    }

    /// Put the pass's blocks and plumes in their buffers, growing them.
    pub(super) fn upload_plumes_pass(&mut self) {
        let Some(store) = &mut self.plumes.store else {
            return;
        };
        let pending = &self.pass.plumes;
        if pending.blocks.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let wanted = pending.blocks.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = blocks_buffer(device, wanted.next_power_of_two());
            store.group = make_group(
                device,
                &store.layout,
                &store.blocks,
                &store.hashes,
                &store.hash_sampler,
            );
        }
        let wanted = pending.plumes.len() as u64;
        if wanted > store.plumes.size() {
            store.plumes = plumes_buffer(device, wanted.next_power_of_two());
        }
        self.gpu
            .queue
            .write_buffer(&store.blocks, 0, &pending.blocks);
        self.gpu
            .queue
            .write_buffer(&store.plumes, 0, &pending.plumes);
    }

    /// Replay one recorded draw in the world's render pass. Leaves the
    /// pass's pipeline, first group and vertex buffer changed.
    pub(super) fn encode_plumes(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "plumes encode_plumes");
        let Some(store) = &self.plumes.store else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[recorded.block]);
        if let Some(census) = &store.census {
            pass.set_bind_group(1, &census.group, &[]);
        }
        pass.set_pipeline(&store.pipeline);
        draw_plumes(pass, store, recorded);
    }

    /// **Whether this pass draws its plumes at half resolution**
    /// ([`plumes_dynamic::resolution`]): asked for (Half, or Dynamic's rule,
    /// [`Self::dynamic_half`]), the plumes' store made, and neither the GPU
    /// counts nor the timers' marks inside passes taken. Makes the half
    /// pipelines on the first call, Dynamic's too so that a switch does not
    /// wait for them; a refusal draws them at full resolution, and says so
    /// once.
    pub(super) fn plumes_at_half(&mut self) -> bool {
        let resolution = plumes_dynamic::resolution();
        if !self.can_draw_half(resolution) {
            return false;
        }
        let dynamic_half = resolution == Resolution::Dynamic && {
            let puffs = puffs_of(&self.pass.commands);
            self.dynamic_half(puffs)
        };
        self.prepare_half(resolution) && (resolution == Resolution::Half || dynamic_half)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn warm_half_plumes(&mut self) {
        let resolution = plumes_dynamic::resolution();
        if self.can_draw_half(resolution) {
            self.prepare_half(resolution);
        }
    }

    fn can_draw_half(&self, resolution: Resolution) -> bool {
        !(resolution == Resolution::Full
            || census_requested()
            || super::gpu_counts::requested()
            // A mark inside the world's pass is lost where the half path
            // breaks it; drawn after the pass, it breaks nothing.
            || (plumes_dynamic::half_form() == plumes_dynamic::HalfForm::Split
                && self.gpu.timer.marks_inside_passes(&self.gpu.device))
            || self.plumes.store.is_none())
    }

    fn prepare_half(&mut self, resolution: Resolution) -> bool {
        let Some(store) = &mut self.plumes.store else {
            return false;
        };
        if store.half.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let half = Half::new(device, &store.layout);
            let made = match block_on(device.pop_error_scope()) {
                Some(error) => {
                    eprintln!(
                        "plumes: the device will not draw them at half resolution ({error}); drawn at full"
                    );
                    Err(error.to_string())
                }
                None => {
                    println!(
                        "plumes: the particles' resolution {}: drawn at half resolution and laid over the frame{}",
                        resolution.word(),
                        if resolution == Resolution::Dynamic {
                            " while Dynamic's rule says so"
                        } else {
                            ""
                        }
                    );
                    Ok(half)
                }
            };
            store.half = Some(made);
        }
        matches!(store.half, Some(Ok(_)))
    }

    /// **Dynamic's choice for the frame being drawn**
    /// ([`plumes_dynamic::Dynamic`]): decided at the frame's first pass,
    /// from the timings that have come back, each matched to how its frame
    /// was drawn; a later pass of the frame adds its puffs and keeps the
    /// choice. With no timer recording the frame, the last choice (at
    /// first, full), and said once where no timer runs at all.
    fn dynamic_half(&mut self, puffs: u32) -> bool {
        let timer = &self.gpu.timer;
        let held = &mut self.plumes.dynamic;
        let Some(frame) = timer.timed_frame() else {
            if held.state.is_none() && !held.said {
                held.said = true;
                println!(
                    "plumes: the particles' resolution dynamic, with no GPU timer to judge by here: drawn at full"
                );
            }
            return held.half;
        };
        if held.decided == Some(frame) {
            if let Some(last) = held.drawn.back_mut()
                && last.0 == frame
            {
                last.3 += puffs;
            }
            return held.half;
        }
        let hertz = held.hertz;
        let state = held.state.get_or_insert_with(|| {
            timer.feed_dynamic();
            let budget = plumes_dynamic::budget(hertz);
            let heavy = plumes_dynamic::heavy();
            println!(
                "plumes: the particles' resolution dynamic: half while the GPU's frame is over {budget:.2} ms and the plumes heavy, {heavy} puffs a frame (the display {})",
                hertz.map_or_else(|| "rate unknown".to_owned(), |hz| format!("at {hz:.1} Hz"))
            );
            plumes_dynamic::Dynamic::new(budget).heavy_from(heavy)
        });
        let now = held.started.get_or_insert_with(Instant::now).elapsed();
        for fed in timer.take_fed() {
            while let Some(&(number, at, half, drawn_puffs)) = held.drawn.front() {
                if number > fed.frame {
                    break;
                }
                held.drawn.pop_front();
                if number < fed.frame {
                    continue;
                }
                let sample = Sample {
                    at,
                    busy: fed.busy,
                    plumes: if half { fed.plumes } else { 0.0 },
                    half,
                    puffs: drawn_puffs,
                };
                if plumes_dynamic::tracing() {
                    println!(
                        "plumes dynamic: frame {number} at {:.3} s {} busy {:.3} ms plumes {:.3} ms puffs {drawn_puffs} estimated full {:.3} ms",
                        at.as_secs_f64(),
                        if half { "half" } else { "full" },
                        fed.busy,
                        sample.plumes,
                        state.estimated(&sample),
                    );
                }
                state.observe(sample);
                break;
            }
        }
        if let Some(switch) = state.decide(now) {
            println!("{} (frame {frame})", switch.line());
        }
        held.decided = Some(frame);
        held.half = state.half();
        held.drawn.push_back((frame, now, held.half, puffs));
        while held.drawn.len() > DRAWN_HELD {
            held.drawn.pop_front();
        }
        held.half
    }

    /// **One view's plumes at half resolution** ([`Self::plumes_at_half`]),
    /// between two halves of the frame's render pass: drawn into the half
    /// target, cleared, in the view's `rect` and `scissor` halved, against
    /// the scene's depth; then laid over the frame in the view's own.
    pub(super) fn encode_plumes_half(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        recorded: &Recorded,
        rect: [f32; 4],
        scissor: [u32; 4],
    ) {
        let (width, height) = (self.width, self.height);
        let device = &self.gpu.device;
        if let Some(store) = &mut self.plumes.store
            && let Some(Ok(half)) = &mut store.half
        {
            half.ensure_target(device, width, height, &self.scale_dynamic.sizes);
        }
        let Some(store) = &self.plumes.store else {
            return;
        };
        let Some(Ok(half)) = &store.half else {
            return;
        };
        let Some(target) = &half.target.now else {
            return;
        };
        let depth_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plumes half depth"),
            layout: &half.depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&self.depth),
            }],
        });
        let (tw, th) = target.size;
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("plumes half"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "plumes encode_plumes_half pass");
            let [x, y, w, h] = rect;
            #[allow(clippy::cast_precision_loss)]
            let share = 1.0 / half_scale() as f32;
            pass.set_viewport(x * share, y * share, w * share, h * share, 0.0, 1.0);
            let [sx, sy, sw, sh] = scissor;
            let by = half_scale();
            let (x0, y0) = ((sx / by).min(tw), (sy / by).min(th));
            let (x1, y1) = (
                (sx + sw).div_ceil(by).min(tw),
                (sy + sh).div_ceil(by).min(th),
            );
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.set_bind_group(0, &store.group, &[recorded.block]);
            pass.set_bind_group(1, &depth_group, &[]);
            pass.set_pipeline(&half.pipeline);
            draw_plumes(&mut pass, store, recorded);
        }
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("plumes half composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.frames.views[self.frames.current],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass =
            crate::hardware::pass_census::Pass::new(pass, "plumes encode_plumes_half pass");
        let [x, y, w, h] = rect;
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        let [sx, sy, sw, sh] = scissor;
        pass.set_scissor_rect(sx, sy, sw, sh);
        pass.set_pipeline(&half.composite);
        pass.set_bind_group(0, &target.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// A recorded draw's plumes, in the pipeline and groups already set: the
/// single billboards, then the rest with every puff.
fn draw_plumes(pass: &mut wgpu::RenderPass<'_>, store: &Plumes, recorded: &Recorded) {
    let pass = &mut crate::hardware::pass_census::In::new(pass, "plumes draw_plumes");
    pass.set_vertex_buffer(0, store.plumes.slice(..));
    pass.set_index_buffer(store.indices.slice(..), wgpu::IndexFormat::Uint16);
    let split = recorded.plumes.start + recorded.single;
    if recorded.single > 0 {
        pass.draw_indexed(0..PUFF_INDICES, 0, recorded.plumes.start..split);
    }
    if split < recorded.plumes.end {
        pass.draw_indexed(0..PUFFS * PUFF_INDICES, 0, split..recorded.plumes.end);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **The plumes' levers read their words** (the tests' audit,
    /// 2026-12-08: the words of `the_half_scales_shaders_validate` and
    /// `the_layers_lever_reads_and_validates`, whose shaders are in
    /// [`every_plume_shader_variant_validates`]): the low-resolution target's
    /// scale, and the layers' lever ([`LAYERS_LEVER`]), which reads `on` and
    /// three numbers and refuses the rest.
    #[test]
    fn the_plume_levers_read_their_words() {
        let half = "the_half_scales_shaders_validate";
        assert_eq!(half_scale_of(None), 2, "{half}");
        assert_eq!(half_scale_of(Some(" 4 ")), 4, "{half}");
        assert_eq!(half_scale_of(Some("3")), 3, "{half}");
        assert_eq!(half_scale_of(Some("8")), 2, "{half}");
        let layers = "the_layers_lever_reads_and_validates";
        assert_eq!(Layers::parse("on"), Some(Layers::ON), "{layers}");
        assert_eq!(
            Layers::parse(" 0.4, 1.5 ,0 "),
            Some(Layers {
                keep: 0.4,
                grow: 1.5,
                near: 0.0
            }),
            "{layers}"
        );
        for refused in [
            "",
            "off",
            "0.5,1.2",
            "0.5,1.2,0.6,1",
            "0,1,1",
            "0.5,9,1",
            "a,b,c",
        ] {
            assert_eq!(Layers::parse(refused), None, "{layers}: {refused}");
        }
    }

    /// **Every form of the plumes' shader parses and validates**, with no
    /// device: a WGSL error refuses the pipeline on every device, and the draw
    /// is then silently skipped (item 11's spray once named a value `from`, a
    /// reserved word, and every plume, item 9's too, went undrawn). The tests'
    /// audit (2026-12-08) folded ten tests of one shape into this one: each
    /// form is named for the test it came from, with that test's own checks of
    /// its text, and one loop validates them all.
    ///
    /// - The shader itself.
    /// - The third's and the quarter's entry and laying-over (the
    ///   low-resolution target), with the plumes'.
    /// - The filtered noise, in the full pass's and the half path's text: no
    ///   gather left and one filtered read.
    /// - The 16-bit pixel ([`F16_LEVER`]), in the full pass's and the half
    ///   path's text, with the filtered noise and without: `enable f16;`
    ///   first and no 32-bit `fs_main` left; off, the shader is its text as
    ///   ever.
    /// - The wrapping table ([`WRAP_LEVER`]) in every form the levers make
    ///   with it, the cell masked and the fallback dead; the mask is the
    ///   modulo for a cell left of the table too.
    /// - The layers ([`LAYERS_LEVER`]) alone and with every other lever, in
    ///   the full pass's and the half path's text.
    /// - The impacts along their normal (ADR 0239): every line [`tilted`]
    ///   turns stands once in [`SHADER`] as it is, so the lever's `off` is
    ///   [`SHADER`]'s text to the byte and its `on` is every line turned; in
    ///   every form the pass builds.
    /// - A further plume's own puffs (ADR 0239's second part,
    ///   [`IMPACT_SPARKS_LEVER`]): every line [`sparked`] changes stands once
    ///   in [`SHADER`] and in every form the levers make of it, so `off` is
    ///   their text to the byte (nothing of it reaches [`noised`]) and `on`
    ///   changes those lines alone; with the impacts' normal and without.
    /// - The census's shader.
    /// - The probes' shaders, each one line from [`SHADER`].
    #[allow(clippy::too_many_lines)]
    pub(crate) fn every_plume_shader_variant_validates() {
        let mut texts: Vec<(String, String)> = vec![(
            "the_shader_parses_and_validates".to_owned(),
            SHADER.to_owned(),
        )];

        let half = "the_half_scales_shaders_validate";
        assert_eq!(scaled_entry(2), HALF_ENTRY, "{half}");
        assert_eq!(
            scaled_composite(2),
            include_str!("plumes_half.wgsl"),
            "{half}"
        );
        for scale in [3, 4] {
            let entry = scaled_entry(scale);
            assert_ne!(entry, HALF_ENTRY, "{half}: {scale}");
            let plumes =
                SHADER.replacen(FS_MAIN, "fn shade_puff(in: Puff) -> vec4<f32> {", 1) + &entry;
            texts.push((format!("{half}: plumes at {scale}"), plumes));
            texts.push((
                format!("{half}: composite at {scale}"),
                scaled_composite(scale),
            ));
        }

        let noise = "the_filtered_noise_validates";
        for (form, source) in [
            ("full", filtered(SHADER)),
            ("half", filtered(&half_source())),
        ] {
            assert!(!source.contains("textureGather"), "{noise}: {form}");
            assert_eq!(
                source.matches("textureSampleLevel(hashes").count(),
                1,
                "{noise}: {form}"
            );
            texts.push((format!("{noise}: {form}"), source));
        }

        let f16 = "the_f16_pixel_validates";
        for (form, source) in [
            ("full", sixteen(SHADER)),
            ("filtered", sixteen(&filtered(SHADER))),
            ("half", half_of(&sixteen(SHADER))),
            ("half filtered", filtered(&half_of(&sixteen(SHADER)))),
        ] {
            assert!(source.starts_with("enable f16;\n"), "{f16}: {form}");
            assert!(!source.contains(fs_main_text()), "{f16}: {form}");
            assert_eq!(
                source.matches("fn fs_main(").count() + source.matches("fn shade_puff(").count(),
                1,
                "{f16}: {form}"
            );
            texts.push((format!("{f16}: {form}"), source));
        }
        assert!(!SHADER.contains("f16"), "{f16}: off, the shader as ever");

        let wrap = "the_wrapped_table_validates";
        for (form, source) in [
            ("full", wrapped(SHADER)),
            ("filtered", wrapped(&filtered(SHADER))),
            ("f16", wrapped(&sixteen(SHADER))),
            ("filtered f16", wrapped(&filtered(&sixteen(SHADER)))),
            ("half", wrapped(&half_source())),
            (
                "half filtered f16",
                wrapped(&filtered(&half_of(&sixteen(SHADER)))),
            ),
        ] {
            assert!(
                source.contains("& vec2<i32>(HASH_SIDE - 1)"),
                "{wrap}: {form}"
            );
            assert!(!source.contains(IN_TABLE), "{wrap}: {form}");
            texts.push((format!("{wrap}: {form}"), source));
        }
        let side = HASH_SIDE as i32;
        for cell in [-300, -129, -128, -1, 0, 5, 127, 128, 1000] {
            assert_eq!(cell & (side - 1), cell.rem_euclid(side), "{wrap}: {cell}");
        }

        let layered_name = "the_layers_lever_reads_and_validates";
        for (form, source) in [
            ("on", layered(SHADER, Layers::ON)),
            (
                "1,1,0",
                layered(
                    SHADER,
                    Layers {
                        keep: 1.0,
                        grow: 1.0,
                        near: 0.0,
                    },
                ),
            ),
            (
                "every lever",
                layered(&wrapped(&filtered(&sixteen(SHADER))), Layers::ON),
            ),
            ("half", layered(&half_source(), Layers::ON)),
        ] {
            assert_eq!(
                source.matches("MERCS_PLUMES_LAYERS").count(),
                1,
                "{layered_name}: {form}"
            );
            texts.push((format!("{layered_name}: {form}"), source));
        }

        let tilt = "the_tilted_shader_turns_every_line_and_validates";
        for (old, new) in TILTED {
            assert_eq!(SHADER.matches(old).count(), 1, "{tilt}: {old}");
            if old != VS_MAIN {
                assert_eq!(tilted(SHADER).matches(new).count(), 1, "{tilt}: {new}");
                assert!(
                    !tilted(SHADER).contains(old) || new.contains(old),
                    "{tilt}: {old}"
                );
            }
        }
        assert_eq!(tilted(SHADER).matches(IMPACT_HELPERS).count(), 1, "{tilt}");
        assert!(!SHADER.contains("impact_tilt"), "{tilt}");
        let layers = Layers::parse("0.5,1.4,0.3").expect("layers");
        for (form, source) in [
            ("full", tilted(SHADER)),
            ("census", tilted(&census_source())),
            ("half", tilted(&half_source())),
            ("f16", tilted(&sixteen(SHADER))),
            ("filtered", filtered(&tilted(SHADER))),
            ("wrapped", wrapped(&tilted(SHADER))),
            ("layered", layered(&tilted(SHADER), layers)),
        ] {
            texts.push((format!("{tilt}: {form}"), source));
        }

        let spark = "the_sparked_shader_changes_its_lines_alone_and_validates";
        let on = sparked(SHADER);
        assert_eq!(on.matches(KIND_AND_AGAIN).count(), 1, "{spark}");
        assert!(
            !on.contains(KIND_BYTE) && !SHADER.contains("let again"),
            "{spark}"
        );
        for channel in AGAIN_CHANNELS {
            assert_eq!(
                on.matches(&format!("random(seed ^ again, which, {channel}u)"))
                    .count(),
                1,
                "{spark}: {channel}"
            );
        }
        // Undo the lines: the text it came from, to the byte.
        let mut back = on.replacen(KIND_AND_AGAIN, KIND_BYTE, 1);
        back = back.replace("random(seed ^ again, which, ", "random(seed, which, ");
        assert_eq!(back, SHADER, "{spark}: undone");
        let census = sparked(&census_source());
        assert!(
            census.contains("    out.kind = plume.kind_seed.x & 0x1Fu;\n"),
            "{spark}: census"
        );
        assert!(!census.contains(CENSUS_KIND), "{spark}: census");
        for (form, source) in [
            ("full", on.clone()),
            ("tilted", sparked(&tilted(SHADER))),
            ("census", census),
            ("tilted census", sparked(&tilted(&census_source()))),
            ("half", sparked(&half_source())),
            ("f16", sparked(&sixteen(SHADER))),
            ("filtered", sparked(&filtered(&tilted(SHADER)))),
            ("wrapped", sparked(&wrapped(&tilted(SHADER)))),
            ("layered", sparked(&layered(&tilted(SHADER), layers))),
            (
                "all",
                sparked(&layered(
                    &wrapped(&filtered(&tilted(&sixteen(SHADER)))),
                    layers,
                )),
            ),
        ] {
            texts.push((format!("{spark}: {form}"), source));
        }

        let census_name = "the_census_shader_validates";
        let source = census_source();
        assert!(!source.contains("fn fs_main("), "{census_name}");
        assert!(
            source.contains("    out.kind = plume.kind_seed.x & 0xFFu;"),
            "{census_name}"
        );
        assert!(
            source.contains("@interpolate(flat) kind: u32"),
            "{census_name}"
        );
        texts.push((census_name.to_owned(), source));

        let probes = "the_probes_shaders_validate";
        for probe in [Probe::Collapse, Probe::Flat, Probe::Quiet] {
            let source = probe_source(probe);
            assert_ne!(source, SHADER, "{probes}: {probe:?} changed nothing");
            texts.push((format!("{probes}: {probe:?}"), source));
        }

        assert_eq!(texts.len(), 42, "the forms");
        for (name, source) in &texts {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name} validates: {e:?}"));
        }
    }

    /// **The 16-bit twin was written from the 32-bit `fs_main` as it is**:
    /// the hash (FNV-1a, 64 bits) of the text `plumes_f16.wgsl` was written
    /// from. A change to `plumes.wgsl`'s `fs_main` fails this until it is
    /// carried across to the twin and the hash renewed.
    #[test]
    fn the_f16_twin_matches_its_source() {
        let hash = fs_main_text()
            .bytes()
            .filter(|&b| b != b'\r')
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        assert_eq!(
            hash, 0x71be_2c34_10bd_7d02,
            "plumes.wgsl's fs_main changed: carry the change to plumes_f16.wgsl, then renew this hash"
        );
    }

    /// **The half floats** round as a 16-bit float does: exact where the
    /// number fits, to the nearest (ties to even) elsewhere, and the
    /// hashes' table within half a unit in the last place.
    #[test]
    fn a_half_float_rounds_to_the_nearest() {
        assert_eq!(half_bits(0.0), 0x0000);
        assert_eq!(half_bits(1.0), 0x3C00);
        assert_eq!(half_bits(0.5), 0x3800);
        assert_eq!(half_bits(-2.0), 0xC000);
        assert_eq!(half_bits(65504.0), 0x7BFF);
        assert_eq!(half_bits(1.0e6), 0x7C00);
        assert_eq!(half_bits(2.0f32.powi(-24)), 0x0001);
        assert_eq!(half_bits(2.0f32.powi(-14)), 0x0400);
        // 1 + 2^-11 lies halfway between 1 and 1 + 2^-10: ties to even.
        assert_eq!(half_bits(1.0 + 2.0f32.powi(-11)), 0x3C00);
        assert_eq!(half_bits(1.0 + 3.0 * 2.0f32.powi(-11)), 0x3C02);
        let back = |h: u16| -> f32 {
            let e = i32::from((h >> 10) & 0x1F);
            let m = f32::from(h & 0x3FF);
            if e == 0 {
                m * 2.0f32.powi(-24)
            } else {
                (1.0 + m / 1024.0) * 2.0f32.powi(e - 15)
            }
        };
        for b in hash_texels().chunks_exact(4) {
            let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let h = back(half_bits(v));
            let ulp = if v < 2.0f32.powi(-14) {
                2.0f32.powi(-24)
            } else {
                2.0f32.powi(v.log2().floor() as i32 - 10)
            };
            assert!((h - v).abs() <= ulp * 0.5 + f32::EPSILON * v, "{v} {h}");
        }
    }

    /// **The half-resolution shader is the full one's text** with its entry
    /// made a function and `fs_half` after it; the full pass's is untouched.
    #[test]
    fn the_half_shader_wraps_the_full_ones_pixel() {
        let half = half_source();
        assert_eq!(SHADER.matches(FS_MAIN).count(), 1);
        assert_eq!(
            half.matches("fn shade_puff(in: Puff) -> vec4<f32> {")
                .count(),
            1
        );
        assert!(!half.contains("fn fs_main("));
        assert_eq!(half.matches("fn fs_half(").count(), 1);
        assert!(half.starts_with(&SHADER[..SHADER.find(FS_MAIN).expect("fs_main")]));
    }

    #[test]
    fn the_one_billboard_plumes_lead() {
        let plume = |kind| Plume {
            base: [0.0; 3],
            width: 1.0,
            height: 1.0,
            kind,
            seed: 0,
        };
        let plumes = [
            plume(PlumeKind::Mark([0, 0])),
            plume(PlumeKind::Puff([1, 2, 3])),
            plume(PlumeKind::Fire),
            plume(PlumeKind::Puff([1, 2, 3])),
        ];
        assert_eq!(
            single_run(&plumes),
            2,
            "the run stops at the first full plume"
        );
        assert_eq!(single_run(&plumes[2..]), 0);
        assert_eq!(single_run(&[]), 0);
    }

    /// **`again` is the kind byte's bits 5 to 7, and 0 the bytes as
    /// before**: every kind's number under 32, a first plume's (and every
    /// plume's under `off`) kind word as it was, a further one's its number
    /// over the kind.
    #[test]
    fn a_further_plume_numbers_its_kind_byte() {
        // Every kind number the shader names, by its constants and its bare
        // comparisons, under 32.
        let numbers: Vec<u32> = SHADER
            .split("const KIND_")
            .skip(1)
            .filter_map(|s| s.split(" = ").nth(1)?.split('u').next()?.parse().ok())
            .chain(
                SHADER
                    .split("kind == ")
                    .skip(1)
                    .filter_map(|s| s.split('u').next()?.parse().ok()),
            )
            .collect();
        assert!(numbers.len() >= 18 && numbers.contains(&18), "{numbers:?}");
        assert!(numbers.iter().all(|&n| n < 32), "{numbers:?}");
        let word = |kind| {
            let mut out = Vec::new();
            plume_bytes(
                &Plume {
                    base: [0.0; 3],
                    width: 1.0,
                    height: 1.0,
                    kind,
                    seed: 7,
                },
                &mut out,
            );
            u32::from_le_bytes(out[20..24].try_into().unwrap())
        };
        let explosion = |again| PlumeKind::Explosion {
            electric: true,
            sparks_only: true,
            again,
        };
        let gauss = |again| PlumeKind::Gauss {
            bearing: 100,
            climb: -30,
            again,
        };
        assert_eq!(word(explosion(0)), 6 | 1 << 8 | 1 << 9);
        assert_eq!(word(explosion(2)), 6 | 2 << 5 | 1 << 8 | 1 << 9);
        assert_eq!(
            word(gauss(0)),
            11 | 100 << 8 | ((-30_i32 as u32) & 0xFFF) << 20
        );
        assert_eq!(word(gauss(5)), word(gauss(0)) | 5 << 5);
        assert_eq!(
            word(PlumeKind::Dust([1, 2, 3], 0)),
            4 | 1 << 8 | 2 << 16 | 3 << 24
        );
        assert_eq!(
            word(PlumeKind::Dust([1, 2, 3], 1)),
            4 | 1 << 5 | 1 << 8 | 2 << 16 | 3 << 24
        );
        // Low five bits the kind, as the sparked shader reads it.
        assert_eq!(word(gauss(7)) & 0x1F, 11);
    }

    /// **The lattice's table is the shader's hash**: `pcg` as `plumes.wgsl`
    /// writes it, the table's corner and side as its constants, and the
    /// texels row by row from `HASH_FROM`.
    pub(crate) fn the_hash_table_is_the_shaders() {
        assert!(SHADER.contains(&format!("const HASH_FROM: i32 = {HASH_FROM};")));
        assert!(SHADER.contains(&format!("const HASH_SIDE: i32 = {HASH_SIDE};")));
        assert!(SHADER.contains("let state = v * 747796405u + 2891336453u;"));
        assert!(
            SHADER.contains("let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;")
        );
        assert!(SHADER.contains("return f32(pcg(a ^ pcg(b ^ pcg(c))) >> 8u) / 16777216.0;"));
        let texels = hash_texels();
        assert_eq!(texels.len() as u32, HASH_SIDE * HASH_SIDE * 4);
        let at = |x: i32, y: i32| {
            let k = (((y - HASH_FROM) * HASH_SIDE as i32 + (x - HASH_FROM)) * 4) as usize;
            f32::from_le_bytes(texels[k..k + 4].try_into().unwrap())
        };
        assert_eq!(at(3, -2).to_bits(), lattice_hash(3, -2).to_bits());
        assert_eq!(at(HASH_FROM, HASH_FROM), lattice_hash(HASH_FROM, HASH_FROM));
        // Each a whole number of 2^-24, below one.
        for x in [-16, 0, 7, 111] {
            let v = lattice_hash(x, x / 2);
            assert!((0.0..1.0).contains(&v));
            assert_eq!((v * 16_777_216.0).fract(), 0.0);
        }
    }

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `plumes.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert!(SHADER.contains("const PUFFS: u32 = 48u;"));
        let start = SHADER.find("struct Frame {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in [
            "view_projection:",
            "forward:",
            "up:",
            "sun:",
            "sun_colour:",
            "fill:",
            "fill_colour:",
            "ambient:",
            "fog:",
            "fog_colour:",
            "wind:",
            "fog_layer:",
        ] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
        let frame = PlumeFrame {
            view_projection: mercs_render::math::Mat4::IDENTITY,
            forward: mercs_render::math::Vec3::new(0.0, 0.0, 1.0),
            up: mercs_render::math::Vec3::new(0.0, 1.0, 0.0),
            sun: mercs_render::math::Vec3::new(0.0, -1.0, 0.0),
            sun_colour: [1.0; 3],
            fill: mercs_render::math::Vec3::new(0.0, 0.0, 0.0),
            fill_colour: [0.0; 3],
            ambient: [0.2; 3],
            fog: None,
            seconds: 3.5,
            wind: [1.0, 0.0],
        };
        let floats = block(&frame, (0.0, 1.0), 1080.0);
        assert_eq!(floats.len() as u64 * 4, BLOCK_SIZE);
        // The clock rides in the forward's `w`.
        assert_eq!(floats[16 + 3], 3.5);
    }

    /// **A plume is 28 bytes** in the attributes' order.
    #[test]
    fn a_plume_is_its_attributes() {
        let mut bytes = Vec::new();
        plume_bytes(
            &Plume {
                base: [1.0, 2.0, 3.0],
                width: 4.0,
                height: 5.0,
                kind: PlumeKind::Fire,
                seed: 9,
            },
            &mut bytes,
        );
        assert_eq!(bytes.len() as u64, PLUME_BYTES);
        assert_eq!(f32::from_le_bytes(bytes[16..20].try_into().unwrap()), 5.0);
        assert_eq!(u32::from_le_bytes(bytes[20..24].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 9);
    }

    /// The shader's `octagon` tables: the cut corners and the square.
    fn octagon_tables() -> ([[f64; 2]; 8], [[f64; 2]; 8]) {
        let c = (std::f64::consts::PI / 8.0).tan();
        let cut = [
            [1.0, -c],
            [1.0, c],
            [c, 1.0],
            [-c, 1.0],
            [-1.0, c],
            [-1.0, -c],
            [-c, -1.0],
            [c, -1.0],
        ];
        let square = [
            [1.0, 1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
            [-1.0, 1.0],
            [-1.0, -1.0],
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, -1.0],
        ];
        (cut, square)
    }

    /// Twice a triangle's area, positive counter-clockwise.
    fn twice_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }

    /// **The octagon holds every pixel a puff draws**: `fs_main` discards
    /// outside the unit disc of the corner for every kind, so the six
    /// triangles must cover that disc (every edge at least 1 from the
    /// middle), lie inside the quad, wind one way and not overlap (their
    /// areas summing to the octagon's); the square's cut corners lie flat
    /// and its two triangles are the quad. The shader's tables are these.
    #[test]
    fn the_octagon_holds_the_disc() {
        let (cut, square) = octagon_tables();
        let tan = (std::f64::consts::PI / 8.0).tan();
        assert!(SHADER.contains(&format!("const CUT: f32 = {tan:.8};")));
        assert!(SHADER.contains("vec2<f32>(1.0, -CUT), vec2<f32>(1.0, CUT), vec2<f32>(CUT, 1.0), vec2<f32>(-CUT, 1.0),\n        vec2<f32>(-1.0, CUT), vec2<f32>(-1.0, -CUT), vec2<f32>(-CUT, -1.0), vec2<f32>(CUT, -1.0),"));
        assert!(SHADER.contains("vec2<f32>(1.0, 1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0),\n        vec2<f32>(-1.0, -1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, -1.0),"));
        assert!(SHADER.contains(&format!("const CORNERS: u32 = {CORNERS}u;")));
        for k in 0..8 {
            let (a, b) = (cut[k], cut[(k + 1) % 8]);
            assert!(a[0].abs() <= 1.0 && a[1].abs() <= 1.0);
            let edge = [b[0] - a[0], b[1] - a[1]];
            let distance = (a[0] * edge[1] - a[1] * edge[0]).abs() / edge[0].hypot(edge[1]);
            assert!(distance >= 1.0 - 1e-9, "edge {k} at {distance}");
        }
        let sum = |table: &[[f64; 2]; 8]| -> Vec<f64> {
            OCTAGON
                .chunks_exact(3)
                .map(|t| {
                    twice_area(
                        table[t[0] as usize],
                        table[t[1] as usize],
                        table[t[2] as usize],
                    ) / 2.0
                })
                .collect()
        };
        let areas = sum(&cut);
        assert!(areas.iter().all(|&a| a > 0.0));
        let octagon = 4.0 - 2.0 * (1.0 - tan) * (1.0 - tan);
        assert!((areas.iter().sum::<f64>() - octagon).abs() < 1e-9);
        assert!((octagon / 4.0 - 0.828).abs() < 0.001);
        let areas = sum(&square);
        assert!(areas[..4].iter().all(|&a| a == 0.0));
        assert!(areas[4..].iter().all(|&a| a == 2.0));
    }

    /// **The index buffer** is [`OCTAGON`] for each puff, its corners its own.
    #[test]
    fn the_indices_are_each_puffs_octagon() {
        let bytes = octagon_indices();
        assert_eq!(bytes.len(), (PUFFS * PUFF_INDICES * 2) as usize);
        let words: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        for (puff, indices) in words.chunks_exact(PUFF_INDICES as usize).enumerate() {
            for (k, &i) in indices.iter().enumerate() {
                assert_eq!(u32::from(i), puff as u32 * CORNERS + u32::from(OCTAGON[k]));
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "needs a GPU and default graphics settings"]
fn join_prepares_plumes_before_the_first_draw() {
    let mut device = Hardware::headless(128, 72).expect("an adapter");
    device.warm_join(false, false, false);
    assert!(device.plumes.store.is_none());
    device.warm_join(true, false, false);
    let store = device.plumes.store.as_ref().expect("full plumes at load");
    assert!(matches!(store.half, Some(Ok(_))), "half plumes at load");
    assert!(device.plumes.dynamic.state.is_none());
    assert!(device.pass.commands.is_empty());
}
