// **The distant spires as geometry** (N17, `MERCS_SKY=modern`;
// `sky_spires.rs`): the mesh `mercs_texgen::spires` builds from the dome's
// skyline, standing in the world about its centre, drawn after the modern
// sky where the world left the frame clear. Every fragment is put at the
// frame's far depth and tested LessEqual, writing none, so the world always
// stands in front; the triangles come outermost row first with their backs
// culled, which orders the mesh against itself from inside its inner ring.
//
// Lit by the mission's key light and ambient (linear light), its rock the
// painted ring's own colour with a finer grain, paled by the air toward the
// sky's horizon with distance, and fogged by the world's
// fog: through the modern sky's layer (`fogged()`'s `k / sin e`, the depth
// capped by it) so its feet are the fog's colour at the horizon and its
// peaks clear as the sky behind them is, or by distance alone, as the
// world fogs (`terms.w`).

struct Spires {
    // A point about the centre to clip space: the projection times the
    // view's rotation; `offset` takes the centre about the eye first.
    view_projection: mat4x4<f32>,
    // xyz: the centre less the eye; w: the depth the frame's far lies at.
    offset: vec4<f32>,
    // xyz: towards the key light; w: 1 where there is one.
    light: vec4<f32>,
    // rgb: its colour (linear); w: the clearing, the share of the air's and
    // the fog's paling the spires are spared (S9, the map's row; 0 as N17).
    light_colour: vec4<f32>,
    // rgb: the ambient (linear); w: the deck's darkening.
    ambient: vec4<f32>,
    // rgb: the fog colour (linear); w: 1 where the world is fogged.
    fog: vec4<f32>,
    // x: the fog's distance; y: the layer's share of it; z: the ramp; w: 1
    // through the layer, 0 by distance alone.
    terms: vec4<f32>,
    // rgb: the sky's horizon colour (linear); w: the air's length, world
    // units, over which the range halves toward it.
    air: vec4<f32>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

@group(0) @binding(0) var<uniform> s: Spires;
@group(0) @binding(1) var strip: texture_2d<f32>;
@group(0) @binding(2) var around: sampler;

struct Corner {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texel: vec2<f32>,
    @location(3) colour: vec4<f32>,
}

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) about_eye: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texel: vec2<f32>,
    @location(3) colour: vec3<f32>,
    @location(4) world: vec3<f32>,
    // The view depth, which the world's fog reads.
    @location(5) depth: f32,
}

@vertex
fn vs_main(corner: Corner) -> Varyings {
    var out: Varyings;
    let p = corner.position + s.offset.xyz;
    let clip = s.view_projection * vec4<f32>(p, 1.0);
    // At the frame's far depth, whatever the distance: past the world's far
    // plane, and behind everything the world drew.
    out.clip = vec4<f32>(clip.xy, s.offset.w * clip.w, clip.w);
    out.about_eye = p;
    out.normal = corner.normal;
    out.texel = corner.texel;
    out.colour = corner.colour.rgb;
    out.world = corner.position;
    out.depth = clip.w;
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

// Value noise from integer lattice hashes (no sine hash: one GPU's large
// argument is not another's), `0..1`.
fn lattice(c: vec3<i32>) -> f32 {
    let h = mix32(u32(c.x) ^ mix32(u32(c.y) ^ mix32(u32(c.z) + 0x51ab0005u)));
    return f32(h & 0xFFFFu) / 65535.0;
}

fn value(p: vec3<f32>) -> f32 {
    let base = floor(p);
    let f = p - base;
    let u = f * f * (3.0 - 2.0 * f);
    let c = vec3<i32>(base);
    let x00 = mix(lattice(c), lattice(c + vec3<i32>(1, 0, 0)), u.x);
    let x10 = mix(lattice(c + vec3<i32>(0, 1, 0)), lattice(c + vec3<i32>(1, 1, 0)), u.x);
    let x01 = mix(lattice(c + vec3<i32>(0, 0, 1)), lattice(c + vec3<i32>(1, 0, 1)), u.x);
    let x11 = mix(lattice(c + vec3<i32>(0, 1, 1)), lattice(c + vec3<i32>(1, 1, 1)), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

// The fog's share: the world's ramp at the depth the ray crosses, that
// depth capped by the layer's `k / sin e` of the fog's distance (as the
// modern sky's `fogged()` takes it), or by distance alone.
fn fog_share(p: vec3<f32>, depth: f32) -> f32 {
    if s.fog.w < 0.5 || s.terms.x <= 0.0 {
        return 0.0;
    }
    var x = depth / s.terms.x;
    if s.terms.w > 0.5 {
        let d = normalize(p);
        x = min(x, s.terms.y / max(d.y, 1.0e-4));
    }
    x = clamp(x, 0.0, 1.0);
    if s.terms.z < 0.5 {
        return x;
    }
    if s.terms.z < 1.5 {
        return x * x * (3.0 - 2.0 * x);
    }
    return x * (2.0 - x);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    // The painted rock where the strip holds mountain, the column's mean
    // above it; a finer grain over both.
    let painted = textureSampleLevel(strip, around, in.texel, 0.0);
    let mean = srgb_decode(in.colour);
    var rock = mix(mean, srgb_decode(painted.rgb), smoothstep(0.85, 0.97, painted.a));
    let grain = value(in.world / 9000.0) * 0.6 + value(in.world / 2600.0) * 0.4;
    let strata = value(vec3<f32>(in.world.x / 40000.0, in.world.y / 1800.0, in.world.z / 40000.0));
    rock = rock * (0.72 + 0.4 * grain) * (0.9 + 0.2 * strata);
    let n = normalize(in.normal);
    var lit = s.ambient.rgb * 1.6;
    if s.light.w > 0.5 {
        let facing = max(dot(n, s.light.xyz), 0.0);
        lit += s.light_colour.rgb * (0.25 + 0.75 * facing) * (1.0 - 0.8 * s.ambient.w);
    }
    var colour = rock * lit;
    // The map's clearing (S9): the paling below, the air's and the fog's,
    // each spared this share, so the spires sit near the painted range.
    let kept = 1.0 - clamp(s.light_colour.w, 0.0, 1.0);
    // The air between: toward the sky's horizon colour with distance, as
    // far mountains pale in clear air (the painted range's haze, N13).
    if s.air.w > 0.0 {
        colour = mix(colour, s.air.rgb, kept * (1.0 - exp2(-length(in.about_eye) / s.air.w)));
    }
    // The depth fog through the sky's layer, then the mist's layer of fog
    // (ADR 0207), nearer the eye, toward its own colour (linear here).
    colour = mix(colour, s.fog.rgb, kept * fog_share(in.about_eye, in.depth));
    let share = kept * fog_layer_share(s.fog_layer, in.about_eye);
    if share > 0.0 {
        colour = mix(colour, fog_layer_mist_linear(s.fog_layer, in.about_eye), share);
    }
    return vec4<f32>(srgb_encode(clamp(mapped(colour), vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
