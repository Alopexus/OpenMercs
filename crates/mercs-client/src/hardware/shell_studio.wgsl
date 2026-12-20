// **A preview studio's picture laid into the frame** (ADR 0310), at the
// lane's rectangle (`settings.lane`: x, y, width, height in frame pixels;
// the pass's viewport and scissor), over what the device drew there: first
// the interface's underlay, the toolkit's shapes drawn before the Mech
// (premultiplied, as the interface's own layer is), then the Mech.
//
// The Mech's colour is the room's display (`shell_post.wgsl`'s `display`):
// its bloom added, the exposure, the room's display transform or the plain
// curve without one, the fade. It is held in `source` as its own colour
// and its coverage (`shell_studio_resolve.wgsl`), so the transform works on
// the Mech's colour alone and the edge is laid by the coverage after it:
// premultiplied, over the backdrop the page shows.
struct Settings { effects: vec4<f32>, lut: vec4<f32>, lane: vec4<f32> };
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var look: texture_3d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> settings: Settings;
@group(0) @binding(5) var underlay: texture_2d<f32>;

@vertex fn fullscreen(@builtin(vertex_index) id: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

// The lane's texel under this fragment, clamped inside the picture.
fn texel(at: vec4<f32>, size: vec2<u32>) -> vec2<i32> {
    let local = vec2<i32>(floor(at.xy - settings.lane.xy));
    return clamp(local, vec2(0), vec2<i32>(size) - vec2(1));
}

@fragment fn place_underlay(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(underlay, texel(at, textureDimensions(underlay)), 0);
}

@fragment fn place_mech(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = textureDimensions(source);
    let held = textureLoad(source, texel(at, size), 0);
    let cover = clamp(held.a, 0.0, 1.0);
    if cover <= 0.0 {
        return vec4(0.0);
    }
    let uv = (at.xy - settings.lane.xy) / settings.lane.zw;
    var c = (max(held.rgb, vec3(0.0))
        + textureSampleLevel(bloom, linear_sampler, uv, 0.0).rgb * settings.effects.z)
        * exp2(settings.effects.x);
    if settings.lut.w > 0.5 {
        let n = settings.lut.x;
        let uvw = clamp((log2(max(c, vec3(0.0000001))) - vec3(settings.lut.y))
            / (settings.lut.z - settings.lut.y), vec3(0.0), vec3(1.0));
        c = textureSampleLevel(look, linear_sampler, uvw * (n - 1.0) / n + vec3(0.5 / n), 0.0).rgb;
    } else {
        c = pow(max(c / (vec3(1.0) + c), vec3(0.0)), vec3(1.0 / 2.2));
    }
    let shown = cover * (1.0 - settings.effects.w);
    return vec4(c * shown, shown);
}

// **The Mech from a picture smaller than its lane** (the studio at the rooms'
// render scale, `shell_world::studio_scale`: 0.67 on Android): the same
// display as `place_mech`, its colour and coverage read bilinearly at the
// fragment's place in the lane, so the smaller picture fills it. A lane at
// its own size keeps `place_mech`, whose text this leaves as it was.
@fragment fn place_mech_scaled(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (at.xy - settings.lane.xy) / settings.lane.zw;
    let held = textureSampleLevel(source, linear_sampler, uv, 0.0);
    let cover = clamp(held.a, 0.0, 1.0);
    if cover <= 0.0 {
        return vec4(0.0);
    }
    // The resolve keeps the colour unweighted by coverage, so a texel half
    // outside the Mech is read back to the Mech's own colour.
    var c = (max(held.rgb / max(cover, 0.001), vec3(0.0))
        + textureSampleLevel(bloom, linear_sampler, uv, 0.0).rgb * settings.effects.z)
        * exp2(settings.effects.x);
    if settings.lut.w > 0.5 {
        let n = settings.lut.x;
        let uvw = clamp((log2(max(c, vec3(0.0000001))) - vec3(settings.lut.y))
            / (settings.lut.z - settings.lut.y), vec3(0.0), vec3(1.0));
        c = textureSampleLevel(look, linear_sampler, uvw * (n - 1.0) / n + vec3(0.5 / n), 0.0).rgb;
    } else {
        c = pow(max(c / (vec3(1.0) + c), vec3(0.0)), vec3(1.0 / 2.2));
    }
    let shown = cover * (1.0 - settings.effects.w);
    return vec4(c * shown, shown);
}
