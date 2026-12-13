
// **The clouds' volume laid over the sky** (ADR 0263, `sky_volume.rs`):
// appended to `sky_modern.wgsl` for the volume's own pipeline only, whose
// low layer it draws in the march's place. The quarter image's resolved
// result, sampled at this pixel by a Catmull-Rom filter (a bilinear tap of
// a quarter image leaves a stair of its blocks along a cloud's edge), over
// what the upper layers left; hazed
// toward the sky's colour with distance and faded at the horizon as the
// slab is.

struct VolumeView {
    // The view in the frame's pixels: x, y, width, height.
    viewport: vec4<f32>,
    // x, y: the quarter image's size; z: a ray's block, pixels a side.
    size: vec4<f32>,
}

@group(1) @binding(0) var<uniform> volume_view: VolumeView;
@group(1) @binding(1) var volume_colour: texture_2d<f32>;
@group(1) @binding(2) var volume_clamp: sampler;

// **The quarter image at `texel`** (its texels, from its corner) by a
// Catmull-Rom filter of four by four texels, in five bilinear taps.
fn volume_sample(texel: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let centre = floor(texel - vec2<f32>(0.5)) + vec2<f32>(0.5);
    let f = texel - centre;
    let w0 = f * (vec2<f32>(-0.5) + f * (vec2<f32>(1.0) - 0.5 * f));
    let w1 = vec2<f32>(1.0) + f * f * (vec2<f32>(-2.5) + 1.5 * f);
    let w2 = f * (vec2<f32>(0.5) + f * (vec2<f32>(2.0) - 1.5 * f));
    let w3 = f * f * (vec2<f32>(-0.5) + 0.5 * f);
    let w12 = w1 + w2;
    let at0 = (centre - vec2<f32>(1.0)) / size;
    let at3 = (centre + vec2<f32>(2.0)) / size;
    let at12 = (centre + w2 / w12) / size;
    var sum = textureSampleLevel(volume_colour, volume_clamp, vec2<f32>(at12.x, at0.y), 0.0) * (w12.x * w0.y);
    sum += textureSampleLevel(volume_colour, volume_clamp, vec2<f32>(at0.x, at12.y), 0.0) * (w0.x * w12.y);
    sum += textureSampleLevel(volume_colour, volume_clamp, at12, 0.0) * (w12.x * w12.y);
    sum += textureSampleLevel(volume_colour, volume_clamp, vec2<f32>(at3.x, at12.y), 0.0) * (w3.x * w12.y);
    sum += textureSampleLevel(volume_colour, volume_clamp, vec2<f32>(at12.x, at3.y), 0.0) * (w12.x * w3.y);
    let weight = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return sum / weight;
}

fn volume_clouds(frag: vec2<f32>, d: vec3<f32>, under: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let layer = m.layers[0];
    if d.y < 0.012 || layer.shape.z <= 0.0 || layer.shape.x <= 0.0 {
        return under;
    }
    let texel = (frag - volume_view.viewport.xy) / volume_view.size.z;
    let c = volume_sample(texel, max(volume_view.size.xy, vec2<f32>(1.0)));
    let alpha = clamp(c.a, 0.0, 1.0);
    let transmit = 1.0 - alpha;
    let t0 = layer.shape.x / d.y;
    let far = 1.0 - exp(-t0 / 2.5e6);
    let fade = smoothstep(0.012, 0.07, d.y);
    let cloud = max(c.rgb, vec3<f32>(0.0)) + under * transmit;
    let hazed = mix(cloud, sky * alpha + under * transmit, far);
    clear_ray *= mix(1.0, transmit, fade);
    return mix(under, hazed, fade);
}
