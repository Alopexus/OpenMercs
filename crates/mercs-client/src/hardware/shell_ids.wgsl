// The section IDs out of the multisampled room pass. Integer targets cannot be
// resolved by averaging, so one sample stands for the pixel: picking asks
// which section is under the pointer, and sample 0 answers that.
@group(0) @binding(0) var ids: texture_multisampled_2d<u32>;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) u32 {
    return textureLoad(ids, vec2<i32>(at.xy), 0).r;
}
