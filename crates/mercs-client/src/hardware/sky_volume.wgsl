// **The clouds' volume** (ADR 0263, `MERCS_SKY_CLOUDS=volume`, an
// evaluation; `sky_volume.rs`): the modern sky's low layer marched as a
// volume at a quarter of the view's resolution, one ray a 4 x 4 block of
// pixels jittered over the block from frame to frame, last frame's result
// reprojected and blended with this one's, and laid over the sky at full
// resolution by the modern sky's own pass (`sky_volume_composite.wgsl`),
// which draws only where the world left the depth clear.
//
// The technique is outback-australia's quality 0 (`roadkit/life/clouds/`:
// a shape volume of Perlin-Worley noise carving a coverage map, a detail
// volume eroding its edges, a few light steps towards the sun, a resolve
// that clamps last frame's result to this frame's neighbourhood); the code
// is written again here. What is ours: the coverage is the sheets' own
// pattern (`sky_modern.wgsl`'s `sheet`, kind 0, on the same noise image at
// the same place), so the volume's clouds stand where the sheets' do and
// the same mission reads as the same weather; the light is the sky's (the
// key light, the clouds' ambient, the storm's grey and the lightning).
//
// Entry points: `bake_shape` and `bake_detail` (once, when the volume is
// first asked for), `march` and `resolve` (each frame the volume draws).

const PI: f32 = 3.141592653589793;

struct Volume {
    // Clip space to a point about the eye, this frame.
    inverse: mat4x4<f32>,
    // Last frame's view-projection, about last frame's eye.
    previous: mat4x4<f32>,
    // xyz: towards the sun or moon; w: 0 none, 1 a sun, 2 a moon.
    sun: vec4<f32>,
    // rgb: its light, linear; w: the storm's darkening.
    sun_colour: vec4<f32>,
    // rgb: the clouds' shadowed light; w: the lightning's flash.
    ambient: vec4<f32>,
    // x: the layer's base over the eye; y: its thickness; z: its cover;
    // w: its opacity (`sky_modern.wgsl`'s layer 0).
    layer: vec4<f32>,
    // x: the span of one repeat; y, z: where the pattern stands under the
    // eye, in repeats; w: the simulated seconds.
    place: vec4<f32>,
    // xz: how far a cloud's point moved against the eye since last frame,
    // world units; y: the same up; w: 1 where last frame's result may be
    // read.
    shift: vec4<f32>,
    // x, y: the quarter image's size; z: the frame's count; w: the share
    // of this frame's result in the blend.
    info: vec4<f32>,
    // The view in the frame's pixels: x, y, width, height.
    viewport: vec4<f32>,
    // x: the steps through the layer; y: the steps towards the sun; z: the
    // detail volume (1) or none (0); w: the extinction a world unit at
    // density one.
    steps: vec4<f32>,
    // x: a ray's block, pixels a side (4); y: the share of the key light
    // scattered many times that reaches deep into a cloud (its bases); z: 1
    // where the resolve reads last frame's result by a Catmull-Rom filter, 0
    // bilinear; w: none.
    extra: vec4<f32>,
    // x: 1 where the probe's texel writes what its ray found
    // (`MERCS_SKY_VOLUME_PROBE`); y: **the deck's light**, the weather's
    // deck (its `storm`) times `MERCS_SKY_VOLUME_DECK`; z: how fast it falls
    // with the cloud towards the sun; w: the deck's bellies
    // (`MERCS_SKY_VOLUME_BELLIES` where the weather has a deck, else 0).
    tune: vec4<f32>,
    // The checklist's candidates (`sky_volume.rs`'s `march_source`, whose
    // lines are in this text only when a lever asks): x **the undersides**
    // (`MERCS_SKY_VOLUME_UNDERSIDE`), how far, in shares of the layer's
    // thickness, a dense cloud's base hangs below the layer's; y none; z
    // **the cover taken off** (`MERCS_SKY_VOLUME_COVER`, where the weather
    // has no deck); w none.
    shape: vec4<f32>,
}

@group(0) @binding(0) var<uniform> v: Volume;
// The march's.
@group(0) @binding(1) var shape_volume: texture_3d<f32>;
@group(0) @binding(2) var detail_volume: texture_3d<f32>;
@group(0) @binding(3) var weather: texture_2d<f32>;
@group(0) @binding(4) var tiled: sampler;
@group(0) @binding(5) var march_colour: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var march_far: texture_storage_2d<rgba16float, write>;
// The resolve's.
@group(0) @binding(7) var current_colour: texture_2d<f32>;
@group(0) @binding(8) var current_far: texture_2d<f32>;
@group(0) @binding(9) var history_colour: texture_2d<f32>;
@group(0) @binding(10) var history_far: texture_2d<f32>;
@group(0) @binding(11) var clamped: sampler;
@group(0) @binding(12) var resolved_colour: texture_storage_2d<rgba16float, write>;
@group(0) @binding(13) var resolved_far: texture_storage_2d<rgba16float, write>;
// The bakes'.
@group(0) @binding(14) var shape_out: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(15) var detail_out: texture_storage_3d<rgba8unorm, write>;
// The probe's (`MERCS_SKY_VOLUME_PROBE`): what one ray found, read back once.
@group(0) @binding(16) var<storage, read_write> probe: array<vec4<f32>, 8>;

// The lowbias32 hash, as `sky_modern.wgsl`'s `mix32`.
fn mix32(x0: u32) -> u32 {
    var x = x0;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

fn saturate1(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn remap(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    return c + (x - a) * (d - c) / (b - a);
}

// ---- The bakes: periodic noise, the same on every machine but for the
// device's rounding.

fn wrap3(c: vec3<i32>, period: i32) -> vec3<u32> {
    return vec3<u32>(((c % period) + vec3<i32>(period)) % period);
}

fn cell_hash(c: vec3<i32>, period: i32, seed: u32) -> u32 {
    let w = wrap3(c, period);
    return mix32(w.x ^ mix32(w.y ^ mix32(w.z ^ mix32(seed))));
}

// One less the distance to the nearest cell's point, `period` cells round.
fn worley(p: vec3<f32>, period: i32, seed: u32) -> f32 {
    let base = vec3<i32>(floor(p));
    var nearest = 9.0;
    for (var dz = -1; dz <= 1; dz++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let c = base + vec3<i32>(dx, dy, dz);
                let h = cell_hash(c, period, seed);
                let h2 = mix32(h ^ 0x9e3779b9u);
                let at = vec3<f32>(f32(h & 0xFFFFu), f32(h >> 16u), f32(h2 & 0xFFFFu)) / 65536.0;
                let d = vec3<f32>(c) + at - p;
                nearest = min(nearest, dot(d, d));
            }
        }
    }
    return saturate1(1.0 - sqrt(nearest));
}

fn fade3(t: vec3<f32>) -> vec3<f32> {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

fn gradient(c: vec3<i32>, period: i32, seed: u32) -> vec3<f32> {
    let h = cell_hash(c, period, seed) % 12u;
    // The twelve edges of a cube.
    var g = array<vec3<f32>, 12>(
        vec3<f32>(1.0, 1.0, 0.0), vec3<f32>(-1.0, 1.0, 0.0), vec3<f32>(1.0, -1.0, 0.0), vec3<f32>(-1.0, -1.0, 0.0),
        vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(-1.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, -1.0), vec3<f32>(-1.0, 0.0, -1.0),
        vec3<f32>(0.0, 1.0, 1.0), vec3<f32>(0.0, -1.0, 1.0), vec3<f32>(0.0, 1.0, -1.0), vec3<f32>(0.0, -1.0, -1.0),
    );
    return g[h];
}

// Periodic gradient noise, about `0..1`.
fn perlin(p: vec3<f32>, period: i32, seed: u32) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = p - floor(p);
    let u = fade3(f);
    var corners: array<f32, 8>;
    for (var k = 0; k < 8; k++) {
        let o = vec3<i32>(k & 1, (k >> 1) & 1, (k >> 2) & 1);
        corners[k] = dot(gradient(i + o, period, seed), f - vec3<f32>(o));
    }
    let x0 = mix(corners[0], corners[1], u.x);
    let x1 = mix(corners[2], corners[3], u.x);
    let x2 = mix(corners[4], corners[5], u.x);
    let x3 = mix(corners[6], corners[7], u.x);
    let n = mix(mix(x0, x1, u.y), mix(x2, x3, u.y), u.z);
    return saturate1(n * 0.75 + 0.5);
}

fn worley_fbm(p: vec3<f32>, period: i32, seed: u32) -> f32 {
    return worley(p, period, seed) * 0.625 + worley(p * 2.0, period * 2, seed + 1u) * 0.25
        + worley(p * 4.0, period * 4, seed + 2u) * 0.125;
}

// **The shape volume**, 128 cubed: red Perlin-Worley (gradient noise of
// three octaves carved by cell noise), green, blue and alpha cell noise
// 4, 8 and 16 cells round; all periodic over the volume.
@compute @workgroup_size(4, 4, 4)
fn bake_shape(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = textureDimensions(shape_out);
    if any(id >= n) {
        return;
    }
    let s = (vec3<f32>(id) + vec3<f32>(0.5)) / vec3<f32>(n);
    let p4 = s * 4.0;
    let gradient_fbm = perlin(p4, 4, 0x3d10u) * 0.625 + perlin(p4 * 2.0, 8, 0x3d11u) * 0.25
        + perlin(p4 * 4.0, 16, 0x3d12u) * 0.125;
    let cells = worley_fbm(p4, 4, 0x3d20u);
    let carved = saturate1(remap(gradient_fbm, cells - 1.0, 1.0, 0.0, 1.0));
    let out = vec4<f32>(
        carved,
        worley_fbm(p4, 4, 0x3d30u),
        worley_fbm(s * 8.0, 8, 0x3d40u),
        worley_fbm(s * 16.0, 16, 0x3d50u),
    );
    textureStore(shape_out, id, out);
}

// **The detail volume**, 32 cubed: cell noise 2, 4 and 8 cells round.
@compute @workgroup_size(4, 4, 4)
fn bake_detail(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = textureDimensions(detail_out);
    if any(id >= n) {
        return;
    }
    let s = (vec3<f32>(id) + vec3<f32>(0.5)) / vec3<f32>(n);
    let out = vec4<f32>(
        worley_fbm(s * 2.0, 2, 0x3d60u),
        worley_fbm(s * 4.0, 4, 0x3d70u),
        worley_fbm(s * 8.0, 8, 0x3d80u),
        1.0,
    );
    textureStore(detail_out, id, out);
}

// ---- The march.

// The ray's direction at `at`, a share of the view across and down.
fn direction(at: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0);
    let p = v.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

fn fbm(n: vec4<f32>) -> f32 {
    return dot(n, vec4<f32>(0.5333, 0.2667, 0.1333, 0.0667));
}

// **The cover at `uv`** (whole repeats of the pattern): the sheets' heaped
// layer's pattern, two octaves of the noise image, as `sheet` draws it,
// against the layer's cover.
// x: the cover; y: the pattern itself, before the cover's step.
fn cover_at(uv: vec2<f32>, lod: f32) -> vec2<f32> {
    let a = textureSampleLevel(weather, tiled, uv, lod);
    let warp = (a.xy - vec2<f32>(0.5)) * 0.12;
    let b = textureSampleLevel(weather, tiled, uv * 3.17 + vec2<f32>(0.31, 0.73) + warp, lod + 1.66);
    let shape = fbm(a) * 0.7 + fbm(b) * 0.3;
    let cover = v.layer.z;
    return vec2<f32>(smoothstep(1.0 - cover, 1.0 - cover + 0.22, shape), shape);
}

// The cover for the light march: the pattern's first octave alone, one
// sample for `cover_at`'s two.
fn cover_light(uv: vec2<f32>, lod: f32) -> vec2<f32> {
    let a = textureSampleLevel(weather, tiled, uv, lod);
    let cover = v.layer.z;
    let shape = fbm(a);
    return vec2<f32>(smoothstep(1.0 - cover, 1.0 - cover + 0.22, shape), shape);
}

// **A deck's bellies** (`v.tune.w`, an overcast's only): where the cover
// is whole the cover's step throws the pattern away and the deck is one
// even slab, so the pattern itself thins the deck where it is low and
// thickens it where it is high: thin, brighter patches and darker bellies.
// One where the weather has no deck.
fn belly(shape: f32) -> f32 {
    return mix(1.0, 0.25 + 1.5 * saturate1((shape - 0.35) / 0.4), v.tune.w);
}

// A rounded profile up the cloud: in over the bottom fifth, full to a
// third, then a dome.
fn profile(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    let up = smoothstep(0.0, 0.2, t);
    let x = saturate1((t - 0.35) / 0.65);
    return up * sqrt(max(1.0 - x * x, 0.0));
}

// **The density at `p`** (about the eye) of cover `wc`: the shape volume
// carves the cover, taller where the cover is fuller, and the detail volume
// erodes its edges (wisps under the base, billows above).
fn density(p: vec3<f32>, wc: f32, uv: vec2<f32>, detail: bool) -> f32 {
    if wc <= 0.0 {
        return 0.0;
    }
    let base = v.layer.x;
    let thick = v.layer.y;
    let span = v.place.x;
    let h = (p.y - base) / thick;
    let ht = h / mix(0.4, 1.0, wc);
    let pr = profile(ht);
    if pr <= 0.0 {
        return 0.0;
    }
    // The shape volume repeats twice a repeat of the pattern, so the wrap
    // of the pattern's place (`sky_modern.rs`'s hundred repeats) is
    // seamless; it turns slowly with time.
    let turn = v.place.w * 0.002;
    let q = vec3<f32>(uv.x * 2.0, (p.y - base) / span * 2.0 + turn, uv.y * 2.0);
    let s = textureSampleLevel(shape_volume, tiled, q, 0.0);
    let low = s.g * 0.625 + s.b * 0.25 + s.a * 0.125;
    let n = saturate1(remap(s.r, low - 1.0, 1.0, 0.0, 1.0));
    var d = saturate1(remap(n * pr, 1.0 - wc, 1.0, 0.0, 1.0)) * wc;
    if detail && d > 0.0 {
        let e = textureSampleLevel(detail_volume, tiled, q * 8.0, 0.0);
        let df = e.r * 0.625 + e.g * 0.25 + e.b * 0.125;
        let dm = mix(1.0 - df, df, saturate1(ht * 4.0));
        d = saturate1(remap(d, dm * 0.35, 1.0, 0.0, 1.0));
    }
    return d * v.layer.w;
}

// Henyey-Greenstein, times four pi: one for light scattered evenly.
fn hg(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * g * c, 1.0e-4), 1.5);
}

// Interleaved gradient noise over the quarter image's texels.
fn ign(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

@compute @workgroup_size(8, 8, 1)
fn march(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(v.info.xy);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let g = vec2<i32>(id.xy);
    let frame = u32(v.info.z);
    // Where in its block this frame's ray goes: an R2 sequence.
    let block = v.extra.x;
    let sub = fract(vec2<f32>(0.7548776662, 0.5698402910) * f32(frame % 256u) + 0.5);
    let at = (vec2<f32>(id.xy) + sub) * block / v.viewport.zw;
    let d = direction(at);
    let base = v.layer.x;
    let thick = max(v.layer.y, 1.0);
    let span = v.place.x;
    // Below the sheets' horizon the volume draws nothing (as the slab), and
    // the distance stored is the layer's plane's, for the resolve.
    if d.y < 0.012 || v.layer.z <= 0.0 || base <= 0.0 {
        textureStore(march_colour, g, vec4<f32>(0.0));
        textureStore(march_far, g, vec4<f32>(0.0));
        return;
    }
    let t0 = base / d.y;
    let path = min(thick / d.y, thick * 8.0);
    let steps = max(u32(v.steps.x), 1u);
    let dt = path / f32(steps);
    // The pattern's level of detail where the ray enters: a quarter
    // image's texel across, on a 256-texel image a repeat.
    let pixel = length(direction(at + vec2<f32>(block, 0.0) / v.viewport.zw) - d);
    let lod = log2(max(t0 * pixel / sqrt(max(d.y, 0.02)) / span * 256.0, 1.0));
    let jitter = fract(ign(vec2<f32>(id.xy)) + 0.61803398875 * f32(frame % 64u));
    let sigma = v.steps.w;
    let has_sun = v.sun.w > 0.5;
    let cosine = dot(d, v.sun.xyz);
    let ph0 = mix(hg(cosine, 0.6), hg(cosine, -0.2), 0.3);
    let ph1 = mix(hg(cosine, 0.3), hg(cosine, -0.1), 0.3);
    let light_steps = u32(v.steps.y);
    // The light march reaches 0.95 of the layer's thickness towards the sun
    // whatever its count of steps, each 1.8 times the last.
    let first_light = thick * 0.76 / max(pow(1.8, f32(light_steps)) - 1.0, 0.8);
    let lift = v.extra.y;
    // **The deck's light** (an overcast: the weather's deck over nought):
    // the key light and the sky's, scattered many times through the deck
    // above and let down through it, less where more cloud lies towards
    // the light, so a thick belly reads darker than a thin one. A
    // two-stream transmission, `1 / (1 + k od)`, falls far slower than the
    // single scattering's `exp(-od)`, which leaves a 0.9 deck's base the
    // ambient's tone alone, the tone of the fogged sky behind it.
    let deck = v.tune.y;
    let deck_fall = v.tune.z;
    var deck_energy = 0.0;
    // The probe's texel: the view's middle across, a sixth down.
    let probing = v.tune.x > 0.5 && id.x == size.x / 2u && id.y == size.y / 6u;
    var done = false;
    var column = 0.0;
    var first = vec4<f32>(-1.0);
    var first_t = -1.0;
    var taken = 0u;
    var transmit = 1.0;
    var sun_energy = 0.0;
    var ambient_energy = 0.0;
    var weighted_t = 0.0;
    var flash_energy = 0.0;
    for (var k = 0u; k < steps; k++) {
        let t = t0 + (f32(k) + jitter) * dt;
        let p = d * t;
        let uv = p.xz / span + v.place.yz;
        let cs = cover_at(uv, lod);
        let wc = cs.x;
        if wc <= 0.0 {
            continue;
        }
        let den = density(p, wc, uv, v.steps.z > 0.5) * belly(cs.y);
        if den <= 0.002 {
            continue;
        }
        column += den * sigma * dt;
        if done {
            continue;
        }
        taken = k + 1u;
        let sig = den * sigma;
        let a = 1.0 - exp(-sig * dt);
        let w = transmit * a;
        let h = saturate1((p.y - base) / thick);
        var od = 0.0;
        if has_sun {
            var ds = first_light;
            var s = 0.0;
            for (var j = 0u; j < light_steps; j++) {
                let q = p + v.sun.xyz * (s + ds * 0.5);
                let uq = q.xz / span + v.place.yz;
                let cl = cover_light(uq, lod + 1.0);
                od += density(q, cl.x, uq, false) * belly(cl.y) * ds;
                s += ds;
                ds *= 1.8;
            }
            od *= sigma;
        }
        // Three octaves of scattering stand in for the many, and a fourth,
        // `lift`, for the key light scattered many times that reaches a
        // thick cloud's base (without it a base takes only the sky's hue).
        let scatter = exp(-od) * ph0 + 0.35 * exp(-od * 0.3) * ph1 + 0.12 * exp(-od * 0.1)
            + lift * exp(-od * 0.03);
        sun_energy += w * scatter;
        deck_energy += w / (1.0 + deck_fall * od);
        if first_t < 0.0 {
            first = vec4<f32>(wc, den, od, scatter);
            first_t = t;
        }
        ambient_energy += w * mix(0.45, 1.0, h);
        flash_energy += w * den;
        weighted_t += w * t;
        transmit *= 1.0 - a;
        if transmit < 0.02 {
            // The probe goes on through the layer for the column's depth.
            if probing {
                done = true;
            } else {
                break;
            }
        }
    }
    let alpha = 1.0 - transmit;
    if alpha < 0.002 {
        if probing {
            probe[0] = first;
            probe[1] = vec4<f32>(alpha, transmit, sun_energy, ambient_energy);
            probe[6] = vec4<f32>(t0, path, first_t, column);
            probe[7] = vec4<f32>(f32(id.x), f32(id.y), lod, 2.0);
        }
        textureStore(march_colour, g, vec4<f32>(0.0));
        textureStore(march_far, g, vec4<f32>(t0, 0.0, 0.0, 0.0) / 100000.0);
        return;
    }
    // The sky's light on the clouds, as `sky_modern.wgsl`'s `cloud_light`
    // gives the sheets theirs: the ambient under a storm's darkening, the
    // key light through what lies towards it, a storm's grey whatever the
    // sky's hue, and the lightning's flash.
    let storm = v.sun_colour.w;
    var lit = v.ambient.rgb * ambient_energy * (1.0 - 0.5 * storm);
    if has_sun {
        lit += v.sun_colour.rgb * sun_energy * 0.55 * (1.0 - 0.85 * storm);
    }
    let unlit = lit;
    if has_sun {
        lit += (v.sun_colour.rgb * 0.55 + v.ambient.rgb) * deck_energy * deck;
    } else {
        lit += v.ambient.rgb * deck_energy * deck;
    }
    lit = mix(lit, vec3<f32>(dot(lit, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.8 * storm);
    lit += vec3<f32>(0.85, 0.88, 1.0) * v.ambient.w * flash_energy * 2.0;
    if probing {
        probe[0] = first;
        probe[1] = vec4<f32>(alpha, transmit, sun_energy, ambient_energy);
        probe[2] = vec4<f32>(unlit, deck_energy);
        probe[3] = vec4<f32>(lit, f32(taken));
        probe[4] = vec4<f32>(v.ambient.rgb, storm);
        probe[5] = vec4<f32>(v.sun_colour.rgb, d.y);
        probe[6] = vec4<f32>(t0, path, first_t, column);
        probe[7] = vec4<f32>(f32(id.x), f32(id.y), lod, 1.0);
    }
    textureStore(march_colour, g, vec4<f32>(lit, alpha));
    // The cloud's distance, in thousands of metres, for the resolve.
    textureStore(march_far, g, vec4<f32>(weighted_t / alpha, 0.0, 0.0, 0.0) / 100000.0);
}

// **Last frame's result at `texel`** (its texels, from its corner) by a
// Catmull-Rom filter of four by four texels in five bilinear taps
// (`MERCS_SKY_VOLUME_HISTORY=cubic`): a bilinear tap, taken again every
// frame at a moving point, smears a turning view's clouds along the turn;
// this one smears them less but lays a lattice of grain over them.
fn history_sample(texel: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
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
    var sum = textureSampleLevel(history_colour, clamped, vec2<f32>(at12.x, at0.y), 0.0) * (w12.x * w0.y);
    sum += textureSampleLevel(history_colour, clamped, vec2<f32>(at0.x, at12.y), 0.0) * (w0.x * w12.y);
    sum += textureSampleLevel(history_colour, clamped, at12, 0.0) * (w12.x * w12.y);
    sum += textureSampleLevel(history_colour, clamped, vec2<f32>(at3.x, at12.y), 0.0) * (w3.x * w12.y);
    sum += textureSampleLevel(history_colour, clamped, vec2<f32>(at12.x, at3.y), 0.0) * (w12.x * w3.y);
    let weight = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return sum / weight;
}

// **The resolve**: this frame's march blended with last frame's result,
// taken where the same cloud stood then and clamped to this frame's
// neighbourhood, so a moved cloud leaves no ghost.
@compute @workgroup_size(8, 8, 1)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(v.info.xy);
    let g = vec2<i32>(id.xy);
    if g.x >= size.x || g.y >= size.y {
        return;
    }
    let c = textureLoad(current_colour, g, 0);
    let far = textureLoad(current_far, g, 0).r;
    var low = c;
    var high = c;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let n = textureLoad(current_colour, clamp(g + vec2<i32>(x, y), vec2<i32>(0), size - 1), 0);
            low = min(low, n);
            high = max(high, n);
        }
    }
    var out = c;
    var out_far = far;
    if v.shift.w > 0.5 && far > 0.0 {
        let at = (vec2<f32>(g) + vec2<f32>(0.5)) * v.extra.x / v.viewport.zw;
        let d = direction(at);
        let x = d * far * 100000.0 + v.shift.xyz;
        let clip = v.previous * vec4<f32>(x, 1.0);
        if clip.w > 0.0 {
            let ndc = clip.xy / clip.w;
            let back = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
            if all(back >= vec2<f32>(0.0)) && all(back <= vec2<f32>(1.0)) {
                let texel = back * v.viewport.zw / v.extra.x;
                var h: vec4<f32>;
                if v.extra.z > 0.5 {
                    h = history_sample(texel, vec2<f32>(size));
                } else {
                    h = textureSampleLevel(history_colour, clamped, texel / vec2<f32>(size), 0.0);
                }
                let pad = (high - low) * 0.25;
                let kept = clamp(h, low - pad, high + pad);
                out = mix(kept, c, v.info.w);
                let hf = textureLoad(history_far, clamp(vec2<i32>(texel), vec2<i32>(0), size - 1), 0).r;
                out_far = select(far, mix(hf, far, v.info.w), hf > 0.0);
            }
        }
    }
    textureStore(resolved_colour, g, out);
    textureStore(resolved_far, g, vec4<f32>(out_far, 0.0, 0.0, 0.0));
}
