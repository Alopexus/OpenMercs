// The room's multisampled colour, resolved to one sample per pixel for the
// post passes, **weighted toward the dark samples**.
//
// The hardware resolve is a plain average, and in HDR that fails at exactly
// the edges an eye picks out: a pixel one quarter lamp at 20 and three
// quarters wall at 0.02 averages to 5, which the display transform still
// shows as full white, so a lamp's edge stays stair-stepped however many
// samples it has. Weighting each sample by 1 / (1 + its brightest channel)
// averages them roughly as they will be seen, after the transform, and
// leaves a pixel whose samples agree exactly as it was.
@group(0) @binding(0) var colour: texture_multisampled_2d<f32>;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(at.xy);
    let count = i32(textureNumSamples(colour));
    var sum = vec3(0.0);
    var weights = 0.0;
    for (var s = 0; s < count; s += 1) {
        let c = max(textureLoad(colour, pixel, s).rgb, vec3(0.0));
        let w = 1.0 / (1.0 + max(c.r, max(c.g, c.b)));
        sum += c * w;
        weights += w;
    }
    return vec4(sum / weights, 1.0);
}
