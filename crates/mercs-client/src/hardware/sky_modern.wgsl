// **The modern sky** (N13, `MERCS_SKY=modern`; `sky/modern.rs`): an
// Enhanced prototype that replaces the mission's dome with a sky read from
// its own light and fog. One triangle over the viewport at its far depth,
// drawn where the world left the frame clear, writing no depth; every term
// read from the fragment's direction, so two eyes see one sky and nothing
// in it moves as the eye moves within the cockpit.
//
// Back to front, in linear light: the sky's gradient from the zenith to the
// horizon and the sun's aureole, the stars where the sky is dark, the three
// cloud layers (high streaks, a broken middle layer, the low heaped layer),
// the sun's or moon's disc through what the clouds let pass, the distant
// range from the mission's own skyline, and over all of it the world's fog
// seen through a layer of fixed height, so the sky meets the fogged ground
// at the horizon.
//
// The low layer is drawn by one of two techniques (`weather.x`): a sheet
// at its height with a handful of samples, or a slab marched through a
// volume of noise. `weather.w = 1` writes each pixel's count of texture
// samples instead, a sample a level of grey, to count the cost.

const TAU: f32 = 6.283185307179586;
const PI: f32 = 3.141592653589793;
const MARCH_STEPS: u32 = 24u;
const LIGHT_STEPS: u32 = 4u;

struct Layer {
    // x: height over the eye; y: thickness; z: cover; w: opacity.
    shape: vec4<f32>,
    // x: span of one repeat; y, z: where the pattern stands under the eye,
    // in repeats; w: kind (0 heaped, 1 broken, 2 streaked).
    place: vec4<f32>,
}

struct Modern {
    // Clip space to a point about the eye.
    inverse: mat4x4<f32>,
    // rgb: straight up, linear; w: stars.
    zenith: vec4<f32>,
    // rgb: at the horizon, linear; w: the sine the horizon falls off over.
    horizon: vec4<f32>,
    // xyz: towards the sun or moon; w: 0 none, 1 a sun, 2 a moon.
    sun: vec4<f32>,
    // rgb: its light, linear; w: the disc's radius, radians.
    sun_colour: vec4<f32>,
    // rgb: the clouds' shadowed light; w: the simulated seconds.
    ambient: vec4<f32>,
    // rgb: the world's fog, linear; w: the fog layer's height over the fog
    // distance (0: no fog).
    fog: vec4<f32>,
    // x: technique (0 sheets, 1 march); y: storm; z: lightning; w: debug.
    weather: vec4<f32>,
    // x: the ring's radius; y: its top; z: the eye over its base; w: drawn.
    distant: vec4<f32>,
    // x: the depth the triangle is drawn at; z: the world's fog ramp (N11).
    depth: vec4<f32>,
    // The weather's air (N17): x the haze; y what falls (0 nothing, 1 rain, 2 snow,
    // 3 ash); z how thick it falls.
    air: vec4<f32>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
    layers: array<Layer, 3>,
}

@group(0) @binding(0) var<uniform> m: Modern;
@group(0) @binding(1) var noise_2d: texture_2d<f32>;
@group(0) @binding(2) var noise_3d: texture_3d<f32>;
@group(0) @binding(3) var skyline: texture_2d<f32>;
@group(0) @binding(4) var tiled: sampler;
@group(0) @binding(5) var around: sampler;
@group(0) @binding(6) var rock_image: texture_2d<f32>;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let x = f32(i32(vertex & 1u) * 4 - 1);
    let y = f32(i32(vertex >> 1u) * 4 - 1);
    var out: Varyings;
    out.clip = vec4<f32>(x, y, m.depth.x, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
}

// Every texture sample this fragment takes, for the diagnostic.
var<private> taps: u32 = 0u;

fn n2(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    taps += 1u;
    return textureSampleLevel(noise_2d, tiled, uv, lod);
}

fn n3(p: vec3<f32>) -> vec4<f32> {
    taps += 1u;
    return textureSampleLevel(noise_3d, tiled, p, 0.0);
}

fn profile(u: f32) -> vec4<f32> {
    taps += 1u;
    return textureSampleLevel(skyline, around, vec2<f32>(u, 0.5), 0.0);
}

// Four octaves in the four channels.
fn fbm(n: vec4<f32>) -> f32 {
    return dot(n, vec4<f32>(0.5333, 0.2667, 0.1333, 0.0667));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// A channel over one gives its excess to the others; every colour at or
// under one is unchanged (as `sky.wgsl`).
fn mapped(c: vec3<f32>) -> vec3<f32> {
    let top = max(c.r, max(c.g, c.b));
    if top <= 1.0 {
        return max(c, vec3<f32>(0.0));
    }
    return mix(c / top, vec3<f32>(1.0), clamp((top - 1.0) * 0.5, 0.0, 1.0));
}

fn mix32(v: u32) -> u32 {
    var x = v;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

// Henyey-Greenstein: light scattered through `c` (the cosine from the sun).
fn phase(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1.0e-4), 1.5));
}

fn star_field(d: vec3<f32>, density: f32) -> f32 {
    let grid = 640.0;
    let a = abs(d);
    var face = 0u;
    var uv = vec2<f32>(0.0);
    if a.x >= a.y && a.x >= a.z {
        face = select(0u, 1u, d.x < 0.0);
        uv = d.yz / a.x;
    } else if a.y >= a.z {
        face = select(2u, 3u, d.y < 0.0);
        uv = d.xz / a.y;
    } else {
        face = select(4u, 5u, d.z < 0.0);
        uv = d.xy / a.z;
    }
    let g = (uv * 0.5 + vec2<f32>(0.5)) * grid;
    let cell = vec2<u32>(floor(g));
    let f = g - floor(g);
    let h = mix32(cell.x ^ mix32(cell.y ^ mix32(face + 0x9e3779b9u)));
    if f32(h & 0xFFu) >= density * 255.0 * 0.05 {
        return 0.0;
    }
    let at = vec2<f32>(f32((h >> 8u) & 0xFFu), f32((h >> 16u) & 0xFFu)) / 255.0 * 0.6 + vec2<f32>(0.2);
    let bright = f32(h >> 24u) / 255.0;
    let fall = max(0.0, 1.0 - length(f - at) * 4.0);
    return bright * bright * bright * fall * fall * 1.5;
}

fn direction(ndc: vec2<f32>) -> vec3<f32> {
    let p = m.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

fn has_sun() -> bool {
    return m.sun.w > 0.5;
}

fn is_moon() -> bool {
    return m.sun.w > 1.5;
}

// The sky's own colour along `d`: the gradient, the aureole and the disc.
fn sky_colour(d: vec3<f32>) -> vec3<f32> {
    let up = max(d.y, 0.0);
    let falloff = exp(-up / max(m.horizon.w, 1.0e-3));
    var c = mix(m.zenith.rgb, m.horizon.rgb, falloff);
    if d.y < 0.0 {
        c = m.horizon.rgb * (1.0 - 0.3 * smoothstep(0.0, 0.3, -d.y));
    }
    if has_sun() {
        let cosine = dot(d, m.sun.xyz);
        let clear = 1.0 - 0.9 * m.weather.y;
        if is_moon() {
            c += m.sun_colour.rgb * phase(cosine, 0.92) * 0.004 * clear;
        } else {
            c += m.sun_colour.rgb * (phase(cosine, 0.8) * 0.04 + phase(cosine, 0.3) * 0.03) * clear;
            // A low sun warms the horizon on its own side.
            let low = 1.0 - smoothstep(0.0, 0.5, m.sun.y);
            let level = max(length(d.xz), 1.0e-4);
            let flat_sun = normalize(m.sun.xz + vec2<f32>(1.0e-6, 0.0));
            let toward = max(dot(flat_sun, d.xz / level), 0.0);
            c += m.sun_colour.rgb * low * falloff * toward * toward * 0.25 * clear;
        }
    }
    if m.zenith.w > 0.0 {
        let dark = 1.0 - smoothstep(0.004, 0.03, luma(c));
        c += vec3<f32>(star_field(d, m.zenith.w) * dark);
    }
    return c;
}

// What the clouds drawn so far let through, `1` for a clear ray: the sun's
// disc and glare (past white) are drawn after the clouds, through it, so a
// deck at nine tenths does not let a sun forty times white show.
var<private> clear_ray: f32 = 1.0;

// The disc and its glare over `under`, through what the clouds let pass.
fn sun_disc(d: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    if !has_sun() {
        return under;
    }
    let cosine = dot(d, m.sun.xyz);
    let clear = (1.0 - 0.9 * m.weather.y) * clear_ray * clear_ray;
    let r = m.sun_colour.w;
    let disc = smoothstep(cos(r * 1.3), cos(r), cosine);
    if is_moon() {
        let lit = m.sun_colour.rgb / max(max(m.sun_colour.r, max(m.sun_colour.g, m.sun_colour.b)), 1.0e-3);
        return mix(under, lit * 0.8, disc * clear);
    }
    // The glare round the disc, a few degrees across, and the disc.
    let glare = exp((cosine - 1.0) / 6.0e-4) * 1.2;
    return under + m.sun_colour.rgb * (glare + 40.0 * disc) * clear;
}

// The level of detail for a sheet `t` along the ray at height `y` over
// the eye, its pattern repeating every `span`: a 256-texel image.
fn sheet_level(t: f32, up: f32, span: f32, pixel: f32) -> f32 {
    let footprint = t * pixel / sqrt(max(up, 0.02)) / span * 256.0;
    return log2(max(footprint, 1.0));
}

// The clouds' light where their density is `density` and `toward_sun` lies
// between them and the sun.
fn cloud_light(d: vec3<f32>, density: f32, toward_sun: f32) -> vec3<f32> {
    let storm = m.weather.y;
    // Seen from below: a thick cloud's base is in its own shadow, its thin
    // edges lit through.
    var lit = m.ambient.rgb * (0.55 + 0.45 * (1.0 - density)) * (1.0 - 0.5 * storm);
    if has_sun() {
        let cosine = dot(d, m.sun.xyz);
        let transmit = exp(-toward_sun * 3.0);
        let through = mix(1.0, exp(-density * 2.5), 0.6);
        let forward = 0.6 + 4.0 * PI * phase(cosine, 0.55) * 0.4;
        lit += m.sun_colour.rgb * transmit * through * forward * (1.0 - 0.85 * storm);
    }
    // A storm's deck is grey whatever the sky's hue.
    lit = mix(lit, vec3<f32>(luma(lit)), 0.8 * storm);
    lit += vec3<f32>(0.85, 0.88, 1.0) * m.weather.z * density * 2.0;
    return lit;
}

// One sheet of clouds over `under`.
fn sheet(d: vec3<f32>, index: u32, pixel: f32, under: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let layer = m.layers[index];
    let height = layer.shape.x;
    if d.y < 0.012 || layer.shape.z <= 0.0 || height <= 0.0 {
        return under;
    }
    let t = height / d.y;
    let span = layer.place.x;
    let kind = layer.place.w;
    var uv = (d.xz * t) / span + layer.place.yz;
    if kind > 1.5 {
        // Streaks: drawn out along one axis.
        uv = vec2<f32>(uv.x * 0.3 + uv.y * 0.05, uv.y);
    }
    let lod = sheet_level(t, d.y, span, pixel);
    let a = n2(uv, lod);
    var shape = fbm(a);
    if kind < 1.5 {
        let warp = (a.xy - vec2<f32>(0.5)) * 0.12;
        let b = n2(uv * 3.17 + vec2<f32>(0.31, 0.73) + warp, lod + 1.66);
        shape = shape * 0.7 + fbm(b) * 0.3;
    }
    let cover = layer.shape.z;
    let soft = select(0.22, 0.4, kind > 1.5);
    let density = smoothstep(1.0 - cover, 1.0 - cover + soft, shape) * layer.shape.w;
    if density <= 0.002 {
        return under;
    }
    var toward_sun = 0.0;
    if kind < 0.5 && has_sun() {
        let s = n2(uv + m.sun.xz * 0.05 / max(m.sun.y, 0.2), lod);
        toward_sun = smoothstep(1.0 - cover, 1.0 - cover + soft, fbm(s));
    }
    var colour = cloud_light(d, density, toward_sun);
    // Farther clouds take the sky's colour.
    colour = mix(colour, sky, 1.0 - exp(-t / 2.5e6));
    let alpha = density * smoothstep(0.012, 0.07, d.y);
    clear_ray *= 1.0 - alpha;
    return mix(under, colour, alpha);
}

// The low layer marched as a slab over `under`.
fn slab(d: vec3<f32>, pixel: f32, jitter: f32, under: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let layer = m.layers[0];
    let base = layer.shape.x;
    let thick = max(layer.shape.y, 1.0);
    if d.y < 0.012 || layer.shape.z <= 0.0 || base <= 0.0 {
        return under;
    }
    let t0 = base / d.y;
    let path = min(thick / d.y, thick * 8.0);
    let dt = path / f32(MARCH_STEPS);
    let span = layer.place.x;
    let cover = layer.shape.z;
    let lod = sheet_level(t0, d.y, span, pixel);
    let turn = m.ambient.w * 0.002;
    var transmit = 1.0;
    var gathered = vec3<f32>(0.0);
    for (var k = 0u; k < MARCH_STEPS; k++) {
        let t = t0 + (f32(k) + jitter) * dt;
        let q = d * t;
        let h = clamp((q.y - base) / thick, 0.0, 1.0);
        let uv = q.xz / span + layer.place.yz;
        let weather = fbm(n2(uv, lod));
        let rounded = smoothstep(0.0, 0.12, h) * smoothstep(1.0, 0.4, h);
        let p = vec3<f32>(uv.x * 4.0, h * thick / span * 4.0 + turn, uv.y * 4.0);
        let w = n3(p);
        let shape = smoothstep(1.0 - cover, 1.0 - cover + 0.2, weather * rounded + 0.15 * (w.r - 0.5));
        let density = clamp(shape - (1.0 - w.g) * 0.3 - (1.0 - w.b) * 0.12, 0.0, 1.0) * layer.shape.w;
        if density > 0.01 {
            var toward_sun = 0.0;
            if has_sun() {
                for (var j = 0u; j < LIGHT_STEPS; j++) {
                    let qs = q + m.sun.xyz * (thick * 0.2 * (f32(j) + 0.5));
                    let hs = clamp((qs.y - base) / thick, 0.0, 1.0);
                    let us = qs.xz / span + layer.place.yz;
                    let ws = n3(vec3<f32>(us.x * 4.0, hs * thick / span * 4.0 + turn, us.y * 4.0));
                    toward_sun += clamp(ws.g - 0.35, 0.0, 1.0) * smoothstep(1.0, 0.4, hs);
                }
                toward_sun = toward_sun * 0.6;
            }
            let lit = cloud_light(d, density, toward_sun);
            let a = 1.0 - exp(-density * dt / thick * 6.0);
            gathered += transmit * a * lit;
            transmit *= 1.0 - a;
            if transmit < 0.02 {
                break;
            }
        }
    }
    let far = 1.0 - exp(-t0 / 2.5e6);
    let fade = smoothstep(0.012, 0.07, d.y);
    let cloud = gathered + under * transmit;
    let hazed = mix(cloud, sky * (1.0 - transmit) + under * transmit, far);
    clear_ray *= mix(1.0, transmit, fade);
    return mix(under, hazed, fade);
}

// The distant range over `under`: the mission's skyline round the horizon,
// hazed towards the horizon's colour at its feet. Drawn only where the
// spires (N17) do not stand. N13 drew a paler, farther range behind it; the
// owner's Q47 ("the paleness of it is a bit distracting ... I would keep it
// to the original colours") took it out (S7).
fn distant(d: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    if m.distant.w < 0.5 {
        return under;
    }
    let radius = m.distant.x;
    let top = m.distant.y;
    let eye = m.distant.z;
    let level = max(length(d.xz), 1.0e-4);
    let turn = atan2(d.x, d.z) / TAU;
    let u = turn - floor(turn);
    let height = d.y / level * radius + eye;
    if height > top * 1.3 {
        return under;
    }
    let near = profile(u);
    let ridge = fbm(n2(vec2<f32>(u * 16.0, 0.37), 0.0)) - 0.5;
    let near_line = near.r * top + ridge * top * 0.04;
    if height > near_line {
        return under;
    }
    let line = near_line;
    // The ring's own painted rock where its strip has mountain, the
    // column's mean colour above it (where the ridge's detail rose).
    taps += 1u;
    let painted = textureSampleLevel(rock_image, around, vec2<f32>(u, 1.0 - clamp(height / top, 0.0, 1.0)), 0.0);
    var rock = mix(srgb_decode(near.gba), srgb_decode(painted.rgb), smoothstep(0.85, 0.97, painted.a));
    let feet = clamp(height / max(near_line, 1.0), 0.0, 1.0);
    let haze = 0.08 + 0.35 * (1.0 - feet) * (1.0 - feet);
    let v = clamp(height / top, 0.0, 1.0);
    // A finer grain than the strip's 1,024 columns.
    let strata = fbm(n2(vec2<f32>(u * 192.0, v * 10.0), 0.0));
    rock = rock * (0.75 + 0.5 * strata);
    // The rock faces the eye, leaning with the skyline's slope.
    let next = profile(u + 1.0 / 1024.0);
    let slope = (next.r - near.r) * top / (radius * TAU / 1024.0);
    let outward = vec3<f32>(d.x, 0.0, d.z) / level;
    let along = vec3<f32>(d.z, 0.0, -d.x) / level;
    let normal = normalize(-outward + along * clamp(slope, -2.0, 2.0) * 0.5 + vec3<f32>(0.0, 0.35, 0.0));
    var lit = m.ambient.rgb * 1.6;
    if has_sun() {
        lit += m.sun_colour.rgb * (0.35 + 0.65 * max(dot(normal, m.sun.xyz), 0.0)) * (1.0 - 0.8 * m.weather.y);
    }
    // A lit edge along the skyline where the sun is behind it.
    let edge = 1.0 - smoothstep(0.0, top * 0.02, line - height);
    var colour = rock * lit;
    if has_sun() && !is_moon() {
        let behind = max(dot(outward, m.sun.xyz), 0.0);
        colour += m.sun_colour.rgb * edge * behind * 0.15;
    }
    return mix(colour, m.horizon.rgb, haze);
}

// **The weather's haze** (N17, from the mission's fog): the sky's colours
// drawn toward the horizon's, most near the horizon, and the sun's glare
// softened with them.
fn hazed(d: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    let haze = m.air.x;
    if haze <= 0.0 {
        return under;
    }
    let up = max(d.y, 0.0);
    let share = haze * mix(0.7, 0.25, smoothstep(0.0, 0.8, up));
    return mix(under, m.horizon.rgb, share);
}

// **What falls** (N17, the mission's `WTHR` record): veils in the sky the
// world left clear, thickest low down where the eye looks through most of
// them. Rain: grey streaks falling fast; snow: a pale veil and flakes
// drifting down slowly; ash: the same in the brown air's colour. Visual
// only.
fn falling(d: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    let kind = m.air.y;
    let thick = m.air.z;
    if kind < 0.5 || thick <= 0.0 {
        return under;
    }
    let level = max(length(d.xz), 1.0e-4);
    let turn = atan2(d.x, d.z) / TAU;
    let u = turn - floor(turn);
    let e = d.y / level;
    let low = 1.0 - smoothstep(-0.05, 0.7, d.y);
    let seconds = m.ambient.w;
    let deck = m.ambient.rgb * (0.9 - 0.4 * m.weather.y);
    if kind < 1.5 {
        // Fine streaks, long and thin, and slower curtains through them.
        let streak = n2(vec2<f32>(u * 160.0 + e * 0.5, e * 1.2 + seconds * 1.6), 0.0);
        let curtain = n2(vec2<f32>(u * 9.0 + seconds * 0.01, 0.31), 0.0);
        let streaks = smoothstep(0.55, 0.9, streak.b * 0.6 + streak.a * 0.4);
        let a = thick * low * (0.18 + 0.32 * fbm(curtain) + 0.3 * streaks);
        return mix(under, deck, clamp(a, 0.0, 0.85));
    }
    // Snow: a veil the colour of the lit deck, and flakes in a field of
    // cells drifting down. Ash (kind 3): the same fall in the colour of the
    // brown air, darker, its flakes darker still.
    let ash = kind > 2.5;
    let veil = select(deck * 1.35 + m.sun_colour.rgb * 0.08, m.horizon.rgb * 0.7 + deck * 0.15, ash);
    let flake_colour = select(veil * 1.4, veil * 0.55, ash);
    var colour = mix(under, veil, clamp(thick * low * 0.45, 0.0, 0.8));
    let grid = vec2<f32>(u * 720.0, e * 300.0 + seconds * 0.9);
    let cell = vec2<i32>(floor(grid));
    let f = grid - floor(grid);
    let h = mix32(u32(cell.x) ^ mix32(u32(cell.y) ^ 0x5eed1e55u));
    if f32(h & 0xFFu) < thick * 60.0 {
        let at = vec2<f32>(f32((h >> 8u) & 0xFFu), f32((h >> 16u) & 0xFFu)) / 255.0 * 0.6 + vec2<f32>(0.2);
        let flake = max(0.0, 1.0 - length(f - at) * 3.5);
        colour = mix(colour, flake_colour, flake * flake * low);
    }
    return colour;
}

// The share of the fog's colour along `d`: the ray crosses a layer of fog
// `fog.w` of the world's fog distance high for `fog.w / sin(elevation)`
// of that distance, and the world's fog is taken at that depth by the
// world's own ramp (N11, `depth.z`: 0 the line, 1 a smoothstep, 2 an
// ease-out), so the sky and the far ground agree at every elevation the
// layer reaches, not only at the horizon.
fn fogged(d: vec3<f32>) -> f32 {
    if m.fog.w <= 0.0 {
        return 0.0;
    }
    let x = clamp(m.fog.w / max(d.y, 1.0e-4), 0.0, 1.0);
    if m.depth.z < 0.5 {
        return x;
    }
    if m.depth.z < 1.5 {
        return x * x * (3.0 - 2.0 * x);
    }
    return x * (2.0 - x);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let d = direction(in.ndc);
    // Radians a pixel, taken in uniform control flow.
    let pixel = max(length(dpdx(d)), length(dpdy(d)));
    // The march's jitter, from the direction a pixel across, never from the
    // pixel: two eyes looking the same way take the same steps.
    let cell = vec3<i32>(floor(d / max(pixel, 1.0e-5)));
    let jitter = f32(mix32(u32(cell.x) ^ mix32(u32(cell.y) ^ mix32(u32(cell.z) + 0x68e31da4u))) & 0xFFFFu) / 65536.0;

    let sky = sky_colour(d);
    var colour = sky;
    // High streaks, the broken middle layer, then the low layer.
    colour = sheet(d, 2u, pixel, colour, sky);
    colour = sheet(d, 1u, pixel, colour, sky);
    if m.weather.x > 0.5 {
        colour = slab(d, pixel, jitter, colour, sky);
    } else {
        colour = sheet(d, 0u, pixel, colour, sky);
    }
    colour = sun_disc(d, colour);
    colour = hazed(d, colour);
    colour = distant(d, colour);
    colour = falling(d, colour);
    // The world's fog through the sky's layer, then the mist's layer of fog
    // (ADR 0207) for the ray's stretch under its top, toward its own colour
    // (linear here).
    colour = mix(colour, m.fog.rgb, fogged(d));
    let mist_share = fog_layer_sky_share(m.fog_layer, d);
    if mist_share > 0.0 {
        colour = mix(colour, fog_layer_mist_linear(m.fog_layer, d), mist_share);
    }

    if m.weather.w > 0.5 {
        let count = f32(min(taps, 255u)) / 255.0;
        return vec4<f32>(count, count, count, 1.0);
    }
    return vec4<f32>(srgb_encode(clamp(mapped(colour), vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
