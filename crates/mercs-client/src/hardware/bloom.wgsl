// **Bloom in flight** (ADR 0230, Enhanced, `MERCS_BLOOM`): the scene's
// bright parts, found at a quarter of its size, blurred there and again at
// an eighth, and laid back over the scene by a screen blend before the HUD.
//
// The flight's frame is eight bits a channel with nothing above 1, so the
// bright pass weighs a texel by how far its luma stands over the threshold,
// toward 1 (bloom-2: the luma, not the brightest channel, so sunlit orange
// sand stays out). The cockpit's pixels (the depth buffer nearer than
// `terms.z`, the cockpit pass's slice) give no light unless the lever lets
// them (`terms.z` 0).
//
// **The emissive feed** (`terms.w`, its gain): the effects that give light
// (beams, bolts, explosions, flames, lamps' lenses) drawn again into a
// texture of the scene's shape, a quarter of its size, against the
// farthest of the scene's depths under each of its texels (`farthest`,
// bloom-3; `bloom.rs`, `encode_glow`), added to the bright pass
// unthresholded: `second` in the
// bright pass, read at the scene's four taps and never where the cockpit
// stands (`more.x`). Unfed, a texel of black and never read.

struct Settings {
    // x strength, y threshold, z the cockpit's depth for the scene's own
    // light, w the emissive feed's gain (0 unfed).
    terms: vec4<f32>,
    // x the cockpit's depth for the feed (always the cockpit's slice).
    more: vec4<f32>,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var second: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> settings: Settings;
// The depth's four texels at a time (`farthest`), unfiltered.
@group(0) @binding(5) var point_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn fullscreen(@builtin(vertex_index) id: u32) -> Out {
    let uv = vec2(f32((id << 1u) & 2u), f32(id & 2u));
    var out: Out;
    out.position = vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

// A texel's light: its colour by how far its luma stands over the
// threshold, the share squared for a soft knee.
fn light(c: vec3<f32>) -> vec3<f32> {
    let luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    let t = settings.terms.y;
    let share = clamp((luma - t) / max(1.0 - t, 0.0001), 0.0, 1.0);
    return c * share * share;
}

// One bilinear tap of the scene (four texels), nothing where the depth there
// is the cockpit's; and of the feed where it is fed, nothing behind the
// cockpit's frame.
fn tap(uv: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
    let at = vec2<i32>(clamp(uv * size, vec2(0.0), size - vec2(1.0)));
    let d = textureLoad(depth, at, 0);
    var lit = select(vec3(0.0), light(c), d >= settings.terms.z);
    if settings.terms.w > 0.0 && d >= settings.more.x {
        lit += textureSampleLevel(second, linear_sampler, uv, 0.0).rgb * settings.terms.w;
    }
    return lit;
}

// The bright pass, into a quarter of the scene's size: four taps a texel,
// the four-by-four block of the scene's texels under it.
@fragment fn bright(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    let d = vec2(1.0) / size;
    var c = tap(in.uv + vec2(-d.x, -d.y), size) + tap(in.uv + vec2(d.x, -d.y), size);
    c += tap(in.uv + vec2(-d.x, d.y), size) + tap(in.uv + vec2(d.x, d.y), size);
    c *= 0.25;
    return vec4(c, 1.0);
}

// Nine texels along `axis` in five bilinear taps (the shell's weights).
fn blurred(uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
    let step = axis / vec2<f32>(textureDimensions(source));
    var c = textureSampleLevel(source, linear_sampler, uv, 0.0).rgb * 0.227027;
    c += (textureSampleLevel(source, linear_sampler, uv + step * 1.384615, 0.0).rgb
        + textureSampleLevel(source, linear_sampler, uv - step * 1.384615, 0.0).rgb) * 0.316216;
    c += (textureSampleLevel(source, linear_sampler, uv + step * 3.230769, 0.0).rgb
        + textureSampleLevel(source, linear_sampler, uv - step * 3.230769, 0.0).rgb) * 0.070270;
    return vec4(c, 1.0);
}

@fragment fn across(in: Out) -> @location(0) vec4<f32> {
    return blurred(in.uv, vec2(1.0, 0.0));
}

@fragment fn down(in: Out) -> @location(0) vec4<f32> {
    return blurred(in.uv, vec2(0.0, 1.0));
}

// **The scene's depth at the glow's quarter size** (bloom-3): the farthest
// of the four-by-four block of the scene's depths under each texel (the
// blocks spread to fill the scene where its size is no multiple of four),
// so an effect is hidden only where all the block stands before it: a near
// wall still hides a beam, and an edge lets a glow through rather than
// cutting it. Four gathers of four texels each, one at the meeting corner
// of each two-by-two quarter of the block: on the GTX 960 the sixteen
// loads one at a time cost 0.24 ms a frame, four of them 0.06 (bloom-3).
@fragment fn farthest(in: Out) -> @builtin(frag_depth) f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let quarter = max(floor(size / 4.0), vec2(1.0));
    let base = floor(floor(in.position.xy) * size / quarter);
    let a = textureGather(depth, point_sampler, (base + vec2(1.0, 1.0)) / size);
    let b = textureGather(depth, point_sampler, (base + vec2(3.0, 1.0)) / size);
    let c = textureGather(depth, point_sampler, (base + vec2(1.0, 3.0)) / size);
    let d = textureGather(depth, point_sampler, (base + vec2(3.0, 3.0)) / size);
    let m = max(max(a, b), max(c, d));
    return max(max(m.x, m.y), max(m.z, m.w));
}

// The two levels over the scene, half each, by the strength: the pipeline's
// screen blend (`1 - (1 - scene)(1 - glow)`) keeps the scene's alpha and
// never passes white.
@fragment fn composite(in: Out) -> @location(0) vec4<f32> {
    let near = textureSampleLevel(source, linear_sampler, in.uv, 0.0).rgb;
    let far = textureSampleLevel(second, linear_sampler, in.uv, 0.0).rgb;
    let glow = (near + far) * 0.5 * settings.terms.x;
    return vec4(clamp(glow, vec3(0.0), vec3(1.0)), 0.0);
}
