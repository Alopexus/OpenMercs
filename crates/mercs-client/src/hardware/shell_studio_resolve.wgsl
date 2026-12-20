// A preview studio's multisampled colour, resolved to one sample per pixel
// for its post passes, as the rooms' (`shell_resolve.wgsl`) but keeping
// **how much of the pixel the Mech covers**.
//
// A studio's colour pass is cleared to nothing, so a sample the Mech misses
// has no alpha, and one it covers has its premultiplied colour and alpha
// (the Mech's opaque faces write 1). Here the covered samples' own colour
// is averaged, weighted toward the dark as the rooms weight theirs, and the
// coverage is the plain mean of the samples' alpha: the colour is the
// Mech's at its edge, and the page's backdrop shows through by the rest.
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
    var cover = 0.0;
    for (var s = 0; s < count; s += 1) {
        let c = textureLoad(colour, pixel, s);
        let a = clamp(c.a, 0.0, 1.0);
        if a > 0.0 {
            let own = max(c.rgb, vec3(0.0)) / a;
            let w = a / (1.0 + max(own.r, max(own.g, own.b)));
            sum += own * w;
            weights += w;
            cover += a;
        }
    }
    if weights <= 0.0 {
        return vec4(0.0);
    }
    return vec4(sum / weights, cover / f32(count));
}
