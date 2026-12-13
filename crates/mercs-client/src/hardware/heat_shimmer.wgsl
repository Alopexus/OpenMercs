// **The heat shimmer** (ADR 0233, `hardware/mech_glow.rs`): the scene
// behind an overheating Mech moved a little, in a soft ellipse over it,
// rising. Drawn over the current frame inside the hazes' rectangle (a
// scissor), from a copy of that rectangle (`behind`). A pixel moves only
// where the scene lies at or behind its haze's front, never on the
// cockpit's pixels (depth under `frame.z`), and never takes a cockpit pixel
// from where it moved to. Unmoved, a pixel is read at its own centre, its
// own value.

struct Haze {
    // xy the middle, zw the radii, in the scene's pixels.
    place: vec4<f32>,
    // x the depth of the haze's front; y the offset at its strongest, in
    // pixels.
    more: vec4<f32>,
}

struct Terms {
    hazes: array<Haze, 8>,
    // x the hazes' count; y seconds; z the cockpit's depth slice.
    frame: vec4<f32>,
}

@group(0) @binding(0) var<uniform> terms: Terms;
@group(0) @binding(1) var behind: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var linear_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(behind));
    let here = textureLoad(depth, vec2<i32>(frag.xy), 0);
    let t = terms.frame.y;
    var offset = vec2<f32>(0.0);
    if here >= terms.frame.z {
        let count = min(u32(terms.frame.x), 8u);
        for (var i = 0u; i < count; i++) {
            let haze = terms.hazes[i];
            let q = (frag.xy - haze.place.xy) / haze.place.zw;
            let e = dot(q, q);
            if e < 1.0 && here >= haze.more.x {
                let fall = (1.0 - e) * (1.0 - e);
                // Stronger over the Mech's middle, where the hot air rises.
                let rise = 0.6 + 0.4 * clamp(-q.y, 0.0, 1.0);
                let wave = vec2<f32>(
                    sin(q.y * 19.0 + t * 7.0 + 1.5 * sin(q.x * 7.0 + t * 2.3)),
                    0.5 * sin(q.x * 15.0 - t * 5.0 + q.y * 6.0),
                );
                offset += wave * (haze.more.y * fall * rise);
            }
        }
    }
    var at = frag.xy + offset;
    let moved = vec2<i32>(clamp(at, vec2<f32>(0.0), size - vec2<f32>(1.0)));
    if textureLoad(depth, moved, 0) < terms.frame.z {
        at = frag.xy;
    }
    return textureSampleLevel(behind, linear_sampler, at / size, 0.0);
}
