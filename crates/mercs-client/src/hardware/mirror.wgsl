// The window as a mirror of a frame of another size (V3): the frame scaled
// to fit the window whole, its aspect kept, the rest of the window black.
// The headset's two eyes side by side are such a frame.

struct Fit {
    // The frame's place in the window, in the window's pixels: its top left
    // corner and its size.
    origin: vec2<f32>,
    size: vec2<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;
@group(0) @binding(2) var<uniform> fit: Fit;

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
}

// One triangle over the whole window: (-1, -1), (3, -1), (-1, 3).
@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Fullscreen {
    var out: Fullscreen;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

@fragment
fn fs_mirror(in: Fullscreen) -> @location(0) vec4<f32> {
    let uv = (in.clip.xy - fit.origin) / fit.size;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return vec4<f32>(textureSampleLevel(source, filtered, uv, 0.0).rgb, 1.0);
}
