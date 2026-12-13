// **The half-resolution plumes over the frame** (`MERCS_PLUMES_HALF`,
// `plumes.rs`): one triangle over the view, the plumes' premultiplied
// colour read between its four nearest texels and laid over the frame as
// the plumes themselves are, `src + dst × (1 − src.a)`.

@group(0) @binding(0) var half_plumes: texture_2d<f32>;
@group(0) @binding(1) var half_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(index & 1u) * 4.0 - 1.0;
    let y = f32(index >> 1u) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(half_plumes));
    return textureSampleLevel(half_plumes, half_sampler, at.xy * 0.5 / size, 0.0);
}
