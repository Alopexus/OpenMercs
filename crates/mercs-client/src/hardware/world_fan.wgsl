// **The original's fan, cut once a face a frame** (task F2b of the Enhanced
// world plan): a compute pass ahead of the world's render pass. For each
// non-affine face of a recorded call's draws (a job: the draw and the
// face's rank), the face's corners are clipped as the stage clips them and
// the polygon left is written as the stage's fan, each corner in the
// viewport's pixels with its reciprocal `w`, beside its texels. `world.wgsl`'s
// fragment stage then only finds the fan triangle under a fragment. This
// was the fragment stage's own work until F2b, rerun for every fragment of
// such a face, and for every fragment of the floor.
//
// The arithmetic is the fragment stage's as it was, a line at a time: the
// corners placed and projected, the five planes in `SIDE_PLANES`' order
// (`clip_against`: a corner strictly inside kept, a crossing edge's point at
// `d_current / (d_current - d_next)`), the normalisation's rebasing on the
// polygon the near plane leaves, and the stage's `divide`.
//
// `Frame`, `Draw` and `Fan` are `world.wgsl`'s, to the letter; a test holds
// them together.

const CORNER_SHIFT: u32 = 28u;
const FIRST_MASK: u32 = 0x0FFFFFFFu;
const REBASED: u32 = 0x40000000u;
const FLOOR: u32 = 0x80000000u;
// The most corners the stage's clip can leave of a face: seven, and one a
// plane.
const MAX_CORNERS: u32 = 12u;
// A vertex's length in four-byte words, and where its texels, its image's
// height and its word sit.
const WORDS: u32 = 25u;
const U_WORD: u32 = 3u;
const V_WORD: u32 = 4u;
const HEIGHT_WORD: u32 = 12u;
const VERTEX_WORD: u32 = 14u;

struct Frame {
    view_projection: mat4x4<f32>,
    ray: mat4x4<f32>,
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    terms: vec4<f32>,
    fog: vec4<f32>,
    fog_colour: vec4<f32>,
    near: vec4<f32>,
    sky: vec4<f32>,
    viewport: vec4<f32>,
    floor_texels: array<vec4<f32>, 2>,
    floor_map: array<vec4<f32>, 2>,
    fans: vec4<f32>,
    lights: array<vec4<f32>, 64>,
    lamps: LampTerms,
    slope_origin: vec4<f32>,
    // N12's material blend; unread here.
    blend_origin: vec4<f32>,
    // The craters' terms (ADR 0125); unread here.
    craters: vec4<f32>,
    // The building holes' terms (ADR 0125); unread here.
    holes: vec4<f32>,
    shadow: ShadowTerms,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows,
    // unread here.
    fog_layer: FogLayerTerms,
}

struct Draw {
    rows: array<vec4<f32>, 3>,
    flags: vec4<f32>,
    // The lights' gate, which `world.wgsl` reads (N04); the stride is its.
    gate: vec4<u32>,
}

struct Fan {
    count: u32,
    at: array<vec4<f32>, 12>,
    uv: array<vec2<f32>, 12>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> draws: array<Draw>;
// The vertex buffer, as words: read as bits, so a vertex's word comes back
// whole.
@group(0) @binding(2) var<storage, read> corners: array<u32>;
@group(0) @binding(3) var<storage, read_write> fans: array<Fan>;
// The pass's jobs, by slot: the draw, and the face's rank.
@group(0) @binding(4) var<storage, read> jobs: array<vec2<u32>>;
// By rank: each non-affine face's word, its first corner and its count.
@group(0) @binding(5) var<storage, read> faces: array<u32>;

fn placed(draw: Draw, p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(draw.rows[0].xyz, p) + draw.rows[0].w,
        dot(draw.rows[1].xyz, p) + draw.rows[1].w,
        dot(draw.rows[2].xyz, p) + draw.rows[2].w,
    );
}

fn word(index: u32, at: u32) -> f32 {
    return bitcast<f32>(corners[index * WORDS + at]);
}

fn corner_position(index: u32) -> vec3<f32> {
    return vec3<f32>(word(index, 0u), word(index, 1u), word(index, 2u));
}

// The stage's plane distances for a corner held as `x`, `y`, `w` in clip
// space and its distance from the near plane: the near plane, then the left,
// right, bottom and top sides of the frame, `SIDE_PLANES`' order.
fn plane_distance(c: vec4<f32>, plane: u32) -> f32 {
    switch plane {
        case 0u: {
            return c.w;
        }
        case 1u: {
            return c.x + c.z;
        }
        case 2u: {
            return c.z - c.x;
        }
        case 3u: {
            return c.y + c.z;
        }
        default: {
            return c.z - c.y;
        }
    }
}

// A corner of the stage's fan divided into the viewport's pixels, as the
// stage's `divide`, with its reciprocal `w`.
fn on_screen(c: vec4<f32>) -> vec3<f32> {
    let r = 1.0 / c.z;
    return vec3<f32>(
        (c.x * r * 0.5 + 0.5) * frame.viewport.z,
        (1.0 - (c.y * r * 0.5 + 0.5)) * frame.viewport.w,
        r,
    );
}

@compute @workgroup_size(64)
fn cs_fan(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= u32(frame.fans.y) {
        return;
    }
    let slot = u32(frame.fans.x) + id.x;
    let job = jobs[slot];
    let draw = draws[job.x];
    let face = faces[job.y];
    let first = face & FIRST_MASK;
    let count = (face >> CORNER_SHIFT) & 7u;
    let vertex_word = corners[first * WORDS + VERTEX_WORD];
    let height = word(first, HEIGHT_WORD);
    var held: array<vec4<f32>, MAX_CORNERS>;
    var texels: array<vec2<f32>, MAX_CORNERS>;
    for (var k = 0u; k < count; k++) {
        let p = placed(draw, corner_position(first + k));
        let c = frame.view_projection * vec4<f32>(p, 1.0);
        held[k] = vec4<f32>(c.x, c.y, c.w, dot(frame.near.xyz, p) + frame.near.w);
        texels[k] = vec2<f32>(word(first + k, U_WORD), word(first + k, V_WORD));
        if (vertex_word & FLOOR) != 0u {
            let row = frame.floor_texels[min(k, 3u) / 2u];
            texels[k] = select(row.xy, row.zw, (k % 2u) == 1u);
        }
    }
    var n = count;
    for (var plane = 0u; plane < 5u; plane++) {
        var kept_corners: array<vec4<f32>, MAX_CORNERS>;
        var kept_texels: array<vec2<f32>, MAX_CORNERS>;
        var kept = 0u;
        for (var i = 0u; i < n; i++) {
            let j = select(i + 1u, 0u, i + 1u == n);
            let d_current = plane_distance(held[i], plane);
            let d_next = plane_distance(held[j], plane);
            if d_current > 0.0 && kept < MAX_CORNERS {
                kept_corners[kept] = held[i];
                kept_texels[kept] = texels[i];
                kept++;
            }
            if (d_current > 0.0) != (d_next > 0.0) && kept < MAX_CORNERS {
                let t = d_current / (d_current - d_next);
                kept_corners[kept] = held[i] + (held[j] - held[i]) * t;
                kept_texels[kept] = texels[i] + (texels[j] - texels[i]) * t;
                kept++;
            }
        }
        if kept < 3u {
            // Nothing of the face is left: the fragment takes its own
            // triangle's texels, as it did.
            fans[slot].count = 0u;
            return;
        }
        held = kept_corners;
        texels = kept_texels;
        n = kept;
        // The normalisation's rebasing, between the near plane and the
        // sides, on the polygon the near plane left.
        if plane == 0u && (vertex_word & REBASED) != 0u {
            var minimum = 1.0e9;
            for (var i = 0u; i < n; i++) {
                minimum = min(minimum, texels[i].y);
            }
            for (var i = 0u; i < n; i++) {
                texels[i].y = (texels[i].y - minimum) / height;
            }
        }
    }
    fans[slot].count = n;
    for (var i = 0u; i < n; i++) {
        fans[slot].at[i] = vec4<f32>(on_screen(held[i]), 0.0);
        fans[slot].uv[i] = texels[i];
    }
}
