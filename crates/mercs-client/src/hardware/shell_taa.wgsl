// **Temporal anti-aliasing for the shell's rooms** (`MERCS_SHELL_AA=taa`).
//
// Every frame the room is drawn a fraction of a pixel off from the last,
// through eight positions, and this pass blends each frame into the history
// of the ones before. A still view gathers eight shading and coverage
// samples a pixel over eight frames, which is what resolves a highlight or a
// cable thinner than a pixel, and it costs one pass a frame rather than four
// samples of everything.
//
// - **Where a pixel was last frame** comes from its depth, through the
//   inverse of this frame's camera and then last frame's, so the camera's
//   constant drift does not smear.
// - **What moves on its own** (a Mech on its stand, a cable, a spark) has no
//   motion of its own here, so the history is clipped to the spread of this
//   frame's colours around the pixel, the usual guard against trails.
// - **Blending is weighted toward the dark**, 1 / (1 + brightest channel), as
//   the MSAA resolve is, so a highlight does not flicker as it comes and goes.
struct Settings {
    // Clip space of this frame, without its jitter, back to the world.
    inverse: mat4x4<f32>,
    // The world to last frame's clip space, without its jitter.
    previous: mat4x4<f32>,
    // x, y: this frame's jitter in texels. z: the share of this frame in the
    // blend. w: 1 to ignore the history, on the first frame and after a cut.
    params: vec4<f32>,
};
@group(0) @binding(0) var current: texture_2d<f32>;
@group(0) @binding(1) var history: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> settings: Settings;

struct Out {
    @location(0) display: vec4<f32>,
    @location(1) history: vec4<f32>,
};

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn weight(c: vec3<f32>) -> f32 {
    return 1.0 / (1.0 + max(c.r, max(c.g, c.b)));
}

fn to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn from_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// **The history at `uv`, Catmull-Rom filtered** (the usual five bilinear taps
// for the sixteen of a bicubic). While the camera moves, every frame reads
// the history between texels and writes the result back, and a bilinear read
// averages neighbours each time, so detail drains away for as long as the
// camera keeps moving. Catmull-Rom reconstructs between texels without that
// averaging. It can overshoot a little at a hard edge, which the clip below
// takes back into this frame's spread.
fn history_at(uv: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let at = uv * size;
    let centre = floor(at - 0.5) + 0.5;
    let f = at - centre;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (centre - 1.0) / size;
    let t12 = (centre + w2 / w12) / size;
    let t3 = (centre + 2.0) / size;
    var sum = textureSampleLevel(history, linear_sampler, vec2(t12.x, t0.y), 0.0).rgb * (w12.x * w0.y);
    sum += textureSampleLevel(history, linear_sampler, vec2(t0.x, t12.y), 0.0).rgb * (w0.x * w12.y);
    sum += textureSampleLevel(history, linear_sampler, t12, 0.0).rgb * (w12.x * w12.y);
    sum += textureSampleLevel(history, linear_sampler, vec2(t3.x, t12.y), 0.0).rgb * (w3.x * w12.y);
    sum += textureSampleLevel(history, linear_sampler, vec2(t12.x, t3.y), 0.0).rgb * (w12.x * w3.y);
    let total = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(sum / total, vec3(0.0));
}

@fragment fn fragment(@builtin(position) at: vec4<f32>) -> Out {
    let size = vec2<f32>(textureDimensions(current));
    let pixel = vec2<i32>(at.xy);
    let top = vec2<i32>(size) - vec2(1);

    // This frame, and the spread of its neighbourhood, in YCoCg with the
    // brightness weighting applied so a lamp does not widen it unduly.
    var mean = vec3(0.0);
    var square = vec3(0.0);
    for (var j = -1; j <= 1; j += 1) {
        for (var i = -1; i <= 1; i += 1) {
            let c = max(textureLoad(current, clamp(pixel + vec2(i, j), vec2(0), top), 0).rgb, vec3(0.0));
            let y = to_ycocg(c * weight(c));
            mean += y;
            square += y * y;
        }
    }
    mean /= 9.0;
    let sigma = sqrt(max(square / 9.0 - mean * mean, vec3(0.0)));
    let here = max(textureLoad(current, pixel, 0).rgb, vec3(0.0));

    if settings.params.w > 0.5 {
        var out: Out;
        out.display = vec4(here, 1.0);
        out.history = vec4(here, 1.0);
        return out;
    }

    // Where this pixel was last frame.
    let uv = (at.xy - settings.params.xy) / size;
    let d = textureLoad(depth, pixel, 0);
    let ndc = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let world = settings.inverse * ndc;
    let before = settings.previous * vec4(world.xyz / world.w, 1.0);
    // The history is on the unjittered grid, so the lookup is this pixel
    // less the point's own motion: its last position plus this frame's
    // jitter. Without the jitter a still camera would read the history half
    // a texel off each frame, and the resampling would compound into blur.
    let last = vec2(before.x / before.w * 0.5 + 0.5, 0.5 - before.y / before.w * 0.5)
        + settings.params.xy / size;
    // **Trust this frame more while the pixel moves**: its share rises from
    // the still 0.1 by 0.05 a texel of motion, to 0.25 at three texels. What
    // is resampled less is blurred less; the extra shimmer that lets in comes
    // only with motion, where it does not show.
    let motion = length((last - at.xy / size) * size - settings.params.xy);
    var blend = clamp(settings.params.z + 0.05 * motion, settings.params.z, 0.25);
    var past = here;
    if all(last >= vec2(0.0)) && all(last <= vec2(1.0)) {
        past = history_at(last, size);
        // Clip the history into this frame's spread, weighted as it was.
        let wp = weight(past);
        let y = to_ycocg(past * wp);
        let lo = mean - 1.25 * sigma;
        let hi = mean + 1.25 * sigma;
        let clipped = clamp(y, lo, hi);
        let unweighted = from_ycocg(clipped);
        // Undo the weighting: c * w(c) = u gives c = u / (1 - max(u)).
        let m = max(unweighted.r, max(unweighted.g, unweighted.b));
        past = max(unweighted / max(1.0 - m, 0.05), vec3(0.0));
    } else {
        blend = 1.0;
    }
    let wh = weight(here) * blend;
    let wp = weight(past) * (1.0 - blend);
    let result = (here * wh + past * wp) / max(wh + wp, 0.000001);
    var out: Out;
    out.display = vec4(result, 1.0);
    out.history = vec4(result, 1.0);
    return out;
}
