// The scene scaled up to the frame (the render scale, ADR 0186): the frame
// the scene was drawn into, smaller than the frame's own, stretched over the
// whole of it through a linear sampler. No aspect is kept and nothing is
// left black: the two sizes differ only by the rounding of a share.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle over the whole frame: (-1, -1), (3, -1), (-1, 3). The
// source's top row is the frame's top row.
@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Fullscreen {
    var out: Fullscreen;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

@fragment
fn fs_scale(in: Fullscreen) -> @location(0) vec4<f32> {
    return textureSampleLevel(source, filtered, in.uv, 0.0);
}
