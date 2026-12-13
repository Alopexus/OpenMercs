// **The remade sky** (stream T, T5; `sky.rs`): one triangle over the
// viewport at its far depth, drawn where the world left the frame clear.
// Every term is read from the fragment's direction alone, so the sky lies
// at infinity: two eyes see it the same, and nothing about it moves as the
// eye moves within the cockpit. Layered back to front in linear light, as
// the original's shells are composited over its fill: the fill and its
// zenith, the stars, the panels (sun, moon, planets) and the sun's glow,
// the cloud sheet, the panorama ring, the fog's band at the horizon. The
// sum is mapped down (a channel over one gives its excess to the others,
// so a sun's core goes white rather than clipping its hue) and encoded.
//
// **The shells first** (`fs_shells`): the panels, the cloud sheet and the
// ring again, at the depth of the nearest along the ray, blended over the
// world where a world face lies beyond them, as the original's dome faces
// are drawn at their own depths over a mountain sheet farther out. Where
// the frame is clear, `fs_main` paints the whole sky over that.

const PANELS: u32 = 8u;
const TAU: f32 = 6.283185307179586;

struct Panel {
    // xyz: corner 0 about the eye; w: the image's layer.
    c0: vec4<f32>,
    // xyz: corner 1 less corner 0; w: the gain.
    e1: vec4<f32>,
    // xyz: corner 3 less corner 0; w: the core's added gain.
    e3: vec4<f32>,
    // Corners 0 and 1's, then 2 and 3's, places in the image.
    uv01: vec4<f32>,
    uv23: vec4<f32>,
}

struct Sky {
    // Clip space to a point about the eye, through the view's lens and
    // rotation alone.
    inverse: mat4x4<f32>,
    // A point about the eye to clip space (z in -1..1), for the shells'
    // depths.
    view_projection: mat4x4<f32>,
    // rgb: the fill, sRGB; w: the zenith's brightness against it.
    fill: vec4<f32>,
    // rgb: the fog, sRGB; w: 1 when the world is fogged.
    fog: vec4<f32>,
    // x: the sine of the fog band's height; y: stars; z: the ring's
    // presence; w: the panels drawn.
    terms: vec4<f32>,
    // x: the ring's radius; y: its top; z: the eye over its base.
    ring: vec4<f32>,
    // x: the sheet over the eye; y, z: where it fades along a ray; w: its
    // presence.
    cloud: vec4<f32>,
    // u = x a + z b + c, and v; w: the sheet's light (u only).
    cloud_u: vec4<f32>,
    cloud_v: vec4<f32>,
    // xyz: towards the sun; w: its presence.
    sun: vec4<f32>,
    // rgb: its colour, sRGB; w: its glow.
    sun_colour: vec4<f32>,
    // x: the glow's width as 1 - cos; y: the dusk glow along the horizon.
    sun_terms: vec4<f32>,
    // x: the depth the triangle is drawn at, the viewport's far; y: the
    // viewport's near.
    depth: vec4<f32>,
    panels: array<Panel, 8>,
}

@group(0) @binding(0) var<uniform> sky: Sky;
@group(0) @binding(1) var ring_image: texture_2d<f32>;
@group(0) @binding(2) var cloud_image: texture_2d<f32>;
@group(0) @binding(3) var panel_images: texture_2d_array<f32>;
@group(0) @binding(4) var tiled: sampler;
@group(0) @binding(5) var around: sampler;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let x = f32(i32(vertex & 1u) * 4 - 1);
    let y = f32(i32(vertex >> 1u) * 4 - 1);
    var out: Varyings;
    out.clip = vec4<f32>(x, y, sky.depth.x, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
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

// An integer hash (`lowbias32`): the stars are chosen by bits, never by a
// float a GPU may round differently.
fn mix32(v: u32) -> u32 {
    var x = v;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

// A field of stars on the six faces of a cube about the eye: a cell of
// `GRID` holds one star or none, its place and brightness from the cell's
// hash.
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

// A channel over one gives its excess to the others: the HDR part goes
// white instead of clipping its hue. Every colour at or under one is
// unchanged.
fn mapped(c: vec3<f32>) -> vec3<f32> {
    let m = max(c.r, max(c.g, c.b));
    if m <= 1.0 {
        return max(c, vec3<f32>(0.0));
    }
    let excess = m - 1.0;
    return mix(c / m, vec3<f32>(1.0), clamp(excess * 0.5, 0.0, 1.0));
}

// The fragment's direction from the eye.
fn direction(ndc: vec2<f32>) -> vec3<f32> {
    let p = sky.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

// How far along `d` the cloud sheet lies, and its coordinates there, taken
// in uniform control flow so the reduced levels can be chosen.
fn cloud_along(d: vec3<f32>) -> f32 {
    return sky.cloud.x / max(d.y, 0.02);
}

fn cloud_uv(d: vec3<f32>) -> vec2<f32> {
    let q = d * cloud_along(d);
    return vec2<f32>(
        sky.cloud_u.x * q.x + sky.cloud_u.y * q.z + sky.cloud_u.z,
        sky.cloud_v.x * q.x + sky.cloud_v.y * q.z + sky.cloud_v.z,
    );
}

// The panels over `under`, in the original's order; `.a` of the result is
// the cover they add, and the distance to the nearest drawn is returned in
// `nearest`.
struct Layer {
    colour: vec3<f32>,
    cover: f32,
    distance: f32,
}

fn panels_over(d: vec3<f32>, under: Layer) -> Layer {
    var out = under;
    let count = min(u32(sky.terms.w), PANELS);
    for (var i = 0u; i < count; i++) {
        let panel = sky.panels[i];
        let c0 = panel.c0.xyz;
        let e1 = panel.e1.xyz;
        let e3 = panel.e3.xyz;
        let n = cross(e1, e3);
        let facing = dot(n, d);
        if abs(facing) < 1.0e-9 {
            continue;
        }
        let t = dot(n, c0) / facing;
        if t <= 0.0 {
            continue;
        }
        let rel = d * t - c0;
        let s = dot(rel, e1) / dot(e1, e1);
        let r = dot(rel, e3) / dot(e3, e3);
        if s < 0.0 || s > 1.0 || r < 0.0 || r > 1.0 {
            continue;
        }
        let uv = mix(
            mix(panel.uv01.xy, panel.uv01.zw, s),
            mix(panel.uv23.zw, panel.uv23.xy, s),
            r,
        );
        let texel = textureSampleLevel(panel_images, tiled, uv, i32(panel.c0.w), 0.0);
        let bright = max(texel.r, max(texel.g, texel.b));
        let rgb = texel.rgb * (panel.e1.w + panel.e3.w * smoothstep(0.8, 1.0, bright));
        out.colour = mix(out.colour, rgb, texel.a);
        out.cover = out.cover + texel.a * (1.0 - out.cover);
        if texel.a > 0.004 {
            out.distance = min(out.distance, t);
        }
    }
    return out;
}

// The cloud sheet over `under`, faded where the original's ends.
fn clouds_over(d: vec3<f32>, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, under: Layer) -> Layer {
    var out = under;
    if sky.cloud.w > 0.5 {
        let along = cloud_along(d);
        let texel = textureSampleGrad(cloud_image, tiled, uv, gx, gy);
        let fade = (1.0 - smoothstep(sky.cloud.y, sky.cloud.z, along)) * smoothstep(0.0, 0.03, d.y);
        let a = texel.a * fade;
        out.colour = mix(out.colour, texel.rgb * sky.cloud_u.w, a);
        out.cover = out.cover + a * (1.0 - out.cover);
        if a > 0.004 {
            out.distance = min(out.distance, along);
        }
    }
    return out;
}

// The panorama ring over `under`, at the original's radius and height
// about the eye's height.
fn ring_over(d: vec3<f32>, under: Layer) -> Layer {
    var out = under;
    if sky.terms.z > 0.5 {
        let level = max(length(d.xz), 1.0e-4);
        let turn = atan2(d.x, d.z) / TAU;
        let u = turn - floor(turn);
        let height = d.y / level * sky.ring.x + sky.ring.z;
        let v = 1.0 - height / sky.ring.y;
        if v >= 0.0 {
            let texel = textureSampleLevel(ring_image, around, vec2<f32>(u, min(v, 1.0)), 0.0);
            out.colour = mix(out.colour, texel.rgb, texel.a);
            out.cover = out.cover + texel.a * (1.0 - out.cover);
            if texel.a > 0.004 {
                out.distance = min(out.distance, sky.ring.x / level);
            }
        }
    }
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let d = direction(in.ndc);
    let uv = cloud_uv(d);
    let gx = dpdx(uv);
    let gy = dpdy(uv);

    // The fill, deepening towards the zenith above the ring.
    let fill = srgb_decode(sky.fill.rgb);
    let top = select(0.0, (sky.ring.y - sky.ring.z) / max(sky.ring.x, 1.0), sky.terms.z > 0.5);
    let top_sine = top / sqrt(1.0 + top * top);
    var colour = fill * mix(1.0, sky.fill.w, smoothstep(top_sine, 1.0, d.y));

    // The stars, on a dark fill only.
    if sky.terms.y > 0.0 {
        let dark = 1.0 - smoothstep(0.004, 0.03, dot(fill, vec3<f32>(0.2126, 0.7152, 0.0722)));
        colour += vec3<f32>(star_field(d, sky.terms.y) * dark);
    }

    // The sun's glow, and the dusk's along the horizon under it.
    if sky.sun.w > 0.5 {
        let sun = srgb_decode(sky.sun_colour.rgb);
        let cosine = dot(d, sky.sun.xyz);
        colour += sun * sky.sun_colour.w * exp((cosine - 1.0) / max(sky.sun_terms.x, 1.0e-4));
        if sky.sun_terms.y > 0.0 {
            let level = max(length(d.xz), 1.0e-4);
            let flat_sun = normalize(vec2<f32>(sky.sun.x, sky.sun.z) + vec2<f32>(1.0e-6, 0.0));
            let toward = max(dot(flat_sun, d.xz / level), 0.0);
            let low = exp(-max(d.y, 0.0) / 0.08);
            colour += sun * sky.sun_terms.y * low * toward * toward * toward;
        }
    }

    // The shells: the panels, the cloud sheet, the ring.
    var layer = Layer(colour, 1.0, 1.0e30);
    layer = panels_over(d, layer);
    layer = clouds_over(d, uv, gx, gy, layer);
    layer = ring_over(d, layer);
    colour = layer.colour;

    // The fog's band, so the sky meets the fogged ground at the horizon.
    if sky.fog.w > 0.5 {
        let band = 1.0 - smoothstep(0.0, max(sky.terms.x, 1.0e-4), d.y);
        colour = mix(colour, srgb_decode(sky.fog.rgb), band);
    }

    return vec4<f32>(srgb_encode(clamp(mapped(colour), vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}

struct Shells {
    @builtin(frag_depth) depth: f32,
    @location(0) colour: vec4<f32>,
}

// **The shells in front of far world faces**: the original draws its
// dome's faces at their own depths after the opaque world, so a world face
// beyond the ring (a mountain sheet 500,000 units out) is drawn over by it.
// Drawn before `fs_main`, at the nearest shell's depth along the
// fragment's ray, blended over what the world drew; where the frame is
// clear, `fs_main` then paints the whole sky over it.
@fragment
fn fs_shells(in: Varyings) -> Shells {
    let d = direction(in.ndc);
    let uv = cloud_uv(d);
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    var layer = Layer(vec3<f32>(0.0), 0.0, 1.0e30);
    layer = panels_over(d, layer);
    layer = clouds_over(d, uv, gx, gy, layer);
    layer = ring_over(d, layer);
    if layer.cover <= 0.004 {
        discard;
    }
    // The colour the layers make over black is premultiplied by their
    // cover; encoded, it is blended over the world's encoded colour.
    let straight = layer.colour / layer.cover;
    let clip = sky.view_projection * vec4<f32>(d * layer.distance, 1.0);
    let unit = 0.5 * clip.z / clip.w + 0.5;
    var out: Shells;
    out.depth = clamp(sky.depth.y + (sky.depth.x - sky.depth.y) * unit, 0.0, 1.0);
    let encoded = srgb_encode(clamp(mapped(straight), vec3<f32>(0.0), vec3<f32>(1.0)));
    out.colour = vec4<f32>(encoded * layer.cover, layer.cover);
    return out;
}
