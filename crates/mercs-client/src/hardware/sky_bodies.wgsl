// **The space missions' remade planets, nebulae and sun** (wave 5, S11;
// `sky_bodies.rs`; `crate::sky_celestial` builds them): one triangle over the
// viewport at its far depth, tested against what the frame holds and writing
// no depth, so it lands only where the world left the frame clear. Drawn after
// the stars (S10), in place of the original's dome faces, which it lays over
// them as the original does.
//
// Every term is read from the fragment's direction alone, so the bodies lie at
// infinity and two eyes see them the same. Each body is a face of the dome, its
// corner 0 and two edges about the eye; the remade image is made over the
// face's own square, `s` along its first edge and `t` along its last, so it is
// sampled at `(s, t)` with gradients taken before any branch (its reduced
// levels chosen in uniform control flow) and clamped at its edges. The faces
// are laid in the original's order, each over the ones before by its alpha.
// The sum is blended over the frame by its cover (premultiplied); a sun's core
// is lit past white by its face's core gain and mapped down, as the remade
// sky's (T5) is.

const BODIES: u32 = 8u;

struct Body {
    // xyz: corner 0 about the eye; w: the image's layer.
    c0: vec4<f32>,
    // xyz: corner 1 less corner 0; w: the gain.
    e1: vec4<f32>,
    // xyz: corner 3 less corner 0; w: the core's added gain.
    e3: vec4<f32>,
}

struct Bodies {
    // Clip space to a point about the eye, through the view's lens and
    // rotation alone.
    inverse: mat4x4<f32>,
    // x: the bodies drawn; y: their light; w: the depth the triangle is
    // drawn at, the viewport's far.
    terms: vec4<f32>,
    bodies: array<Body, 8>,
}

@group(0) @binding(0) var<uniform> sky: Bodies;
@group(0) @binding(1) var images: texture_2d_array<f32>;
@group(0) @binding(2) var clamped: sampler;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let x = f32(i32(vertex & 1u) * 4 - 1);
    let y = f32(i32(vertex >> 1u) * 4 - 1);
    var out: Varyings;
    out.clip = vec4<f32>(x, y, sky.terms.w, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

// A channel over one gives its excess to the others: the HDR part goes white
// instead of clipping its hue. Every colour at or under one is unchanged.
fn mapped(c: vec3<f32>) -> vec3<f32> {
    let m = max(c.r, max(c.g, c.b));
    if m <= 1.0 {
        return max(c, vec3<f32>(0.0));
    }
    let excess = m - 1.0;
    return mix(c / m, vec3<f32>(1.0), clamp(excess * 0.5, 0.0, 1.0));
}

fn direction(ndc: vec2<f32>) -> vec3<f32> {
    let p = sky.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let d = direction(in.ndc);
    // Premultiplied light and the cover the bodies add.
    var light = vec3<f32>(0.0);
    var cover = 0.0;
    let count = min(u32(sky.terms.x), BODIES);
    for (var i = 0u; i < count; i++) {
        let body = sky.bodies[i];
        let c0 = body.c0.xyz;
        let e1 = body.e1.xyz;
        let e3 = body.e3.xyz;
        let n = cross(e1, e3);
        let facing = dot(n, d);
        let safe = select(facing, 1.0e-9, abs(facing) < 1.0e-9);
        let t = dot(n, c0) / safe;
        let rel = d * t - c0;
        let st = vec2<f32>(dot(rel, e1) / dot(e1, e1), dot(rel, e3) / dot(e3, e3));
        // The gradients first, every fragment alike: the levels' choice.
        let gx = dpdx(st);
        let gy = dpdy(st);
        let texel = textureSampleGrad(images, clamped, st, i32(body.c0.w), gx, gy);
        let inside = t > 0.0 && abs(facing) >= 1.0e-9 && all(st >= vec2<f32>(0.0))
            && all(st <= vec2<f32>(1.0));
        let a = select(0.0, texel.a, inside);
        let bright = max(texel.r, max(texel.g, texel.b));
        let rgb = texel.rgb * sky.terms.y * (body.e1.w + body.e3.w * smoothstep(0.8, 1.0, bright));
        light = light * (1.0 - a) + rgb * a;
        cover = cover + a * (1.0 - cover);
    }
    if cover <= 0.0005 {
        discard;
    }
    // The light over black, encoded, blended over the frame by its cover.
    let straight = light / cover;
    let encoded = srgb_encode(clamp(mapped(straight), vec3<f32>(0.0), vec3<f32>(1.0)));
    return vec4<f32>(encoded * cover, cover);
}
