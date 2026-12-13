// **The space missions' starfield** (wave 5, S10; `sky_stars.rs`): one
// triangle over the viewport at its far depth, tested against what the
// frame holds and writing no depth, so it lands only where the world left
// the frame clear: the whole sphere about the eye, below the horizon as
// above it. Every term is read from the fragment's direction alone, so the
// stars lie at infinity and two eyes see the same sky.
//
// **Stable stars.** The sphere is the six faces of a cube about the eye, each
// cut into `GRID` by `GRID` cells; a cell holds one star or none, its place,
// light and colour taken from an integer hash of the cell (`lowbias32`), never
// from a float a GPU may round differently. A fragment sums the stars of its
// own cell and the eight about it.
//
// **No shimmer.** A star is a small Gaussian on the sphere, at least a pixel's
// angular footprint wide (read from the direction's own derivatives), and its
// light is divided by its spread, so the light it adds to the frame is the
// same whatever pixels it falls across: a star turning across the view keeps
// its brightness instead of flickering as it crosses pixel centres.
//
// **Their light.** The number of stars brighter than a light falls off as a
// power of it (most are faint, a few bright), and their colours run from
// blue-white through white to orange, most near white. A broad band across
// the sky holds more of the faint ones, a galaxy seen edge on.

const GRID: f32 = 384.0;
const TAU: f32 = 6.283185307179586;

struct Stars {
    // Clip space to a point about the eye, through the view's lens and
    // rotation alone.
    inverse: mat4x4<f32>,
    // x: density against the recommendation; y: brightness against it;
    // z: how far a colour may leave white; w: the depth the triangle is
    // drawn at, the viewport's far.
    terms: vec4<f32>,
}

@group(0) @binding(0) var<uniform> stars: Stars;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let x = f32(i32(vertex & 1u) * 4 - 1);
    let y = f32(i32(vertex >> 1u) * 4 - 1);
    var out: Varyings;
    out.clip = vec4<f32>(x, y, stars.terms.w, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
}

fn direction(ndc: vec2<f32>) -> vec3<f32> {
    let p = stars.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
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

// The cube face a direction meets (0..6) and where on it, -1..1.
fn face_of(d: vec3<f32>) -> vec3<f32> {
    let a = abs(d);
    if a.x >= a.y && a.x >= a.z {
        return vec3<f32>(select(0.0, 1.0, d.x < 0.0), d.y / a.x, d.z / a.x);
    }
    if a.y >= a.z {
        return vec3<f32>(select(2.0, 3.0, d.y < 0.0), d.x / a.y, d.z / a.y);
    }
    return vec3<f32>(select(4.0, 5.0, d.z < 0.0), d.x / a.z, d.y / a.z);
}

// The direction of a point `uv` on cube face `face`, `face_of`'s inverse.
fn direction_on(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let s = select(1.0, -1.0, (face & 1u) == 1u);
    if face < 2u {
        return normalize(vec3<f32>(s, uv.x, uv.y));
    }
    if face < 4u {
        return normalize(vec3<f32>(uv.x, s, uv.y));
    }
    return normalize(vec3<f32>(uv.x, uv.y, s));
}

// A star's colour from a uniform draw: blue-white, white, yellow-white,
// orange; most near white.
fn star_colour(t: f32) -> vec3<f32> {
    if t < 0.18 {
        return vec3<f32>(0.72, 0.82, 1.0);
    }
    if t < 0.62 {
        return vec3<f32>(1.0, 1.0, 1.0);
    }
    if t < 0.86 {
        return vec3<f32>(1.0, 0.93, 0.80);
    }
    return vec3<f32>(1.0, 0.76, 0.55);
}

// The galaxy's band: 1 on its great circle, falling to 0 a few tens of
// degrees off it.
fn band(d: vec3<f32>) -> f32 {
    let normal = normalize(vec3<f32>(0.32, 0.81, -0.49));
    let off = dot(d, normal);
    return exp(-off * off / (2.0 * 0.16 * 0.16));
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let d = direction(in.ndc);
    // A pixel's angular footprint, from the direction's own change across
    // it (radians), taken before any branch.
    let pixel = max(length(dpdx(d)), length(dpdy(d)));
    let density = stars.terms.x;
    if density <= 0.0 {
        discard;
    }
    let f = face_of(d);
    let face = u32(f.x);
    let g = (f.yz * 0.5 + vec2<f32>(0.5)) * GRID;
    let cell = vec2<i32>(floor(g));
    // A star at least a pixel wide (its standard deviation), its own width
    // a fifth of a cell's.
    let sigma = max(0.62 * pixel, 0.06 / GRID);
    let spread = 1.0 / (TAU * sigma * sigma);
    let chance = 0.024 * density * (1.0 + 2.5 * band(d));
    var light = vec3<f32>(0.0);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let c = cell + vec2<i32>(dx, dy);
            if c.x < 0 || c.y < 0 || c.x >= i32(GRID) || c.y >= i32(GRID) {
                continue;
            }
            let h = mix32(u32(c.x) ^ mix32(u32(c.y) ^ mix32(face + 0x5bd1e995u)));
            if f32(h & 0xFFFFu) >= chance * 65536.0 {
                continue;
            }
            let h2 = mix32(h ^ 0x68bc21ebu);
            let h3 = mix32(h2 ^ 0x02e5be93u);
            let at = vec2<f32>(c) + vec2<f32>(0.15) + 0.7 * vec2<f32>(
                f32(h2 & 0xFFFFu) / 65536.0,
                f32(h2 >> 16u) / 65536.0,
            );
            let s = direction_on(face, at / GRID * 2.0 - vec2<f32>(1.0));
            let chord = d - s;
            let r2 = dot(chord, chord);
            // Its light: the number brighter than a light falls as its
            // power -1.5, from a faintest to a brightest.
            let u = f32(h3 & 0xFFFFu) / 65536.0;
            let energy = min(0.054 * pow(1.0 - u * 0.9993, -0.667), 7.2);
            let tint = mix(vec3<f32>(1.0), star_colour(f32(h3 >> 16u) / 65536.0), stars.terms.z);
            light += tint * (energy * pixel * pixel * spread * exp(-r2 / (2.0 * sigma * sigma)));
        }
    }
    light *= stars.terms.y;
    // A channel over one gives its excess to the others, so a bright star
    // goes white rather than clipping its hue.
    let over = max(max(light.r, light.g), light.b);
    if over > 1.0 {
        light = mix(light / over, vec3<f32>(1.0), clamp((over - 1.0) * 0.5, 0.0, 1.0));
    }
    if over <= 0.0 {
        discard;
    }
    return vec4<f32>(srgb_encode(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
