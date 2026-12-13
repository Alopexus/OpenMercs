// **The cockpit paint's noise** (`interior.rs`, `NOISE`): appended to the
// interior's shader and to its paint's bake (`interior_paint.wgsl`, ADR 0149)
// alike, so the bake takes every lattice gradient as the shaded pass would.

// **The mottle** (`interior.wgsl`'s `fs_main`): the paint's slowest noise,
// which the bake holds.
const MOTTLE_SCALE: f32 = 0.12;
const MOTTLE_OCTAVES: i32 = 4;

// **Blender's noise texture, near enough**: gradient noise summed over
// octaves at half the amplitude each, into 0..1 about a half. The recipe's
// thresholds were chosen on Blender's; the shape of the distribution, not
// the pattern, is what they need.
fn gradient(p: vec3<f32>) -> vec3<f32> {
    let q = vec3<f32>(
        dot(p, vec3<f32>(127.1, 311.7, 74.7)),
        dot(p, vec3<f32>(269.5, 183.3, 246.1)),
        dot(p, vec3<f32>(113.5, 271.9, 124.6)),
    );
    return -1.0 + 2.0 * fract(sin(q) * 43758.5453123);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let n000 = dot(gradient(i), f);
    let n100 = dot(gradient(i + vec3<f32>(1.0, 0.0, 0.0)), f - vec3<f32>(1.0, 0.0, 0.0));
    let n010 = dot(gradient(i + vec3<f32>(0.0, 1.0, 0.0)), f - vec3<f32>(0.0, 1.0, 0.0));
    let n110 = dot(gradient(i + vec3<f32>(1.0, 1.0, 0.0)), f - vec3<f32>(1.0, 1.0, 0.0));
    let n001 = dot(gradient(i + vec3<f32>(0.0, 0.0, 1.0)), f - vec3<f32>(0.0, 0.0, 1.0));
    let n101 = dot(gradient(i + vec3<f32>(1.0, 0.0, 1.0)), f - vec3<f32>(1.0, 0.0, 1.0));
    let n011 = dot(gradient(i + vec3<f32>(0.0, 1.0, 1.0)), f - vec3<f32>(0.0, 1.0, 1.0));
    let n111 = dot(gradient(i + vec3<f32>(1.0, 1.0, 1.0)), f - vec3<f32>(1.0, 1.0, 1.0));
    let x0 = mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y);
    let x1 = mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y);
    return mix(x0, x1, u.z);
}

fn fbm(p: vec3<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    var q = p;
    for (var i = 0; i < octaves; i += 1) {
        sum += noise(q) * amplitude;
        total += amplitude;
        amplitude *= 0.5;
        q *= 2.0;
    }
    return clamp(0.5 + 0.75 * sum / total, 0.0, 1.0);
}

