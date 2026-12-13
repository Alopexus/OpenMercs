// **The thermal view through the cockpit's glass** (wave 5, B12; the
// owner's note 3 of stage 7, Enhanced only): the palette flash's read-back
// (`tail.wgsl`'s `fs_remap`, `PaletteRemap::apply`) where the frame shows
// the world, and the cockpit's own pixels kept and lit by a glow in
// proportion to what the glass shows.
//
// A pixel is the cockpit's where the depth buffer holds less than
// `cockpit_depth`: the cockpit pass draws in its own slice of the range at
// the near end (`COCKPIT_DEPTH_RANGE`), the interior's opaque faces write
// it, and its glass is tested and not written, so the world behind the glass
// keeps the world's depth. Two passes: `cs_measure` samples a grid over the
// frame and writes the recoloured world's mean colour, the cockpit's samples
// counting as black, so the glass's share of the view weighs it; `fs_apply`
// recolours the world and adds `glow * mean * (floor + colour)` to the
// cockpit.

const READ_BACK_BITS: u32 = {{READ_BACK_BITS}};

struct Params {
    cockpit_depth: f32,
    glow: f32,
    floor: f32,
    unused: f32,
    grid: vec2<u32>,
    unused2: vec2<u32>,
}

// The frame as composed.
@group(0) @binding(0) var source: texture_2d<f32>;
// The frame's depth.
@group(0) @binding(1) var depth: texture_depth_2d;
// The display colour of every read-back cell, `1 << READ_BACK_BITS` wide.
@group(0) @binding(2) var lookup: texture_2d<f32>;
@group(0) @binding(3) var<uniform> params: Params;
// The measure's result: the mean recoloured world colour over the grid in
// `rgb`, the world's share of the grid in `a`. Written by `cs_measure`...
@group(0) @binding(4) var<storage, read_write> measured: array<vec4<f32>, 1>;
// ...and read by `fs_apply`.
@group(0) @binding(5) var<storage, read> glow_mean: array<vec4<f32>, 1>;

// The flash's read-back, as `fs_remap`.
// **Between the cells** (ADR 0197): the light view's smoothed table is a
// smooth function of the colour and marks itself with a clear alpha, so it
// is read between its cells, the eight round the colour blended by where
// the colour falls among their centres; one cell's colour would cut a
// night's soft gradients into 5-bit steps (the owner, checklist 19: "the
// strange banding effect around the fog spheres ... is still present").
fn between_cells(colour: vec3<f32>) -> vec3<f32> {
    let width = 1u << READ_BACK_BITS;
    let step = f32(1u << (8u - READ_BACK_BITS));
    let byte = clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
    let at = clamp((byte - vec3<f32>(step * 0.5)) / step, vec3<f32>(0.0), vec3<f32>(f32(width - 1u)));
    let lo = vec3<u32>(floor(at));
    let hi = min(lo + vec3<u32>(1u), vec3<u32>(width - 1u));
    let t = at - floor(at);
    var sum = vec3<f32>(0.0);
    for (var corner = 0u; corner < 8u; corner = corner + 1u) {
        let pick = vec3<bool>((corner & 4u) != 0u, (corner & 2u) != 0u, (corner & 1u) != 0u);
        let c = select(lo, hi, pick);
        let w = select(vec3<f32>(1.0) - t, t, pick);
        let cell = (c.r << (READ_BACK_BITS * 2u)) | (c.g << READ_BACK_BITS) | c.b;
        sum = sum + w.x * w.y * w.z * textureLoad(lookup, vec2<i32>(i32(cell % width), i32(cell / width)), 0).rgb;
    }
    return sum;
}

fn remapped(colour: vec3<f32>) -> vec3<f32> {
    let bytes = vec3<u32>(round(clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    let shift = 8u - READ_BACK_BITS;
    let cell = ((bytes.r >> shift) << (READ_BACK_BITS * 2u))
        | ((bytes.g >> shift) << READ_BACK_BITS)
        | (bytes.b >> shift);
    let width = 1u << READ_BACK_BITS;
    let entry = textureLoad(lookup, vec2<i32>(i32(cell % width), i32(cell / width)), 0);
    if (entry.a < 0.5) {
        return between_cells(colour);
    }
    return entry.rgb;
}

const WORKGROUP: u32 = 256u;
var<workgroup> partial: array<vec4<f32>, 256>;

@compute @workgroup_size(256)
fn cs_measure(@builtin(local_invocation_index) i: u32) {
    let size = vec2<f32>(textureDimensions(source));
    let n = params.grid.x * params.grid.y;
    var sum = vec4<f32>(0.0);
    for (var k = i; k < n; k += WORKGROUP) {
        let g = vec2<f32>(f32(k % params.grid.x), f32(k / params.grid.x));
        let p = vec2<i32>((g + vec2<f32>(0.5)) * size / vec2<f32>(params.grid));
        if (textureLoad(depth, p, 0) >= params.cockpit_depth) {
            sum += vec4<f32>(remapped(textureLoad(source, p, 0).rgb), 1.0);
        }
    }
    partial[i] = sum;
    workgroupBarrier();
    for (var s = WORKGROUP / 2u; s > 0u; s = s / 2u) {
        if (i < s) {
            partial[i] = partial[i] + partial[i + s];
        }
        workgroupBarrier();
    }
    if (i == 0u) {
        measured[0] = partial[0] / f32(max(n, 1u));
    }
}

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
}

// One triangle over the whole frame: (-1, -1), (3, -1), (-1, 3).
@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Fullscreen {
    var out: Fullscreen;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

@fragment
fn fs_apply(in: Fullscreen) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.clip.xy);
    let colour = textureLoad(source, p, 0);
    if (textureLoad(depth, p, 0) >= params.cockpit_depth) {
        return vec4<f32>(remapped(colour.rgb), colour.a);
    }
    let mean = glow_mean[0].rgb;
    let lit = colour.rgb + params.glow * mean * (vec3<f32>(params.floor) + colour.rgb);
    return vec4<f32>(min(lit, vec3<f32>(1.0)), colour.a);
}
