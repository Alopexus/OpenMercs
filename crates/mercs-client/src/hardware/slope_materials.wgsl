// Shared by authored sheets, remade sheets and relief ground. Positions are
// eye-relative plus the eye's phase reduced on the CPU in f64. No world-sized
// subtraction in f32, no camera swimming, and no UV stretch on vertical walls.
@group(2) @binding(6) var slope_albedo: texture_2d<f32>;
@group(2) @binding(7) var slope_normal: texture_2d<f32>;
@group(2) @binding(8) var slope_orm: texture_2d<f32>;

struct SlopeSurface {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    orm: vec3<f32>,
}

fn slope_weight(n: vec3<f32>) -> f32 {
    if material.slope.w < 0.5 { return 0.0; }
    return smoothstep(material.slope.x, material.slope.y, 1.0 - abs(n.y));
}

fn slope_surface(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>) -> SlopeSurface {
    let q = (p + frame.slope_origin.xyz) * frame.slope_origin.w;
    let dx = px * frame.slope_origin.w;
    let dy = py * frame.slope_origin.w;
    let raw = pow(abs(n), vec3<f32>(4.0));
    let w = raw / max(dot(raw, vec3<f32>(1.0)), 0.00001);
    let ax = textureSampleGrad(slope_albedo, material_sampler, q.zy, dx.zy, dy.zy).rgb;
    let ay = textureSampleGrad(slope_albedo, material_sampler, q.xz, dx.xz, dy.xz).rgb;
    let az = textureSampleGrad(slope_albedo, material_sampler, q.xy, dx.xy, dy.xy).rgb;
    let ox = textureSampleGrad(slope_orm, material_sampler, q.zy, dx.zy, dy.zy).rgb;
    let oy = textureSampleGrad(slope_orm, material_sampler, q.xz, dx.xz, dy.xz).rgb;
    let oz = textureSampleGrad(slope_orm, material_sampler, q.xy, dx.xy, dy.xy).rgb;
    let nx = textureSampleGrad(slope_normal, material_sampler, q.zy, dx.zy, dy.zy).xy * 2.0 - vec2<f32>(1.0);
    let ny = textureSampleGrad(slope_normal, material_sampler, q.xz, dx.xz, dy.xz).xy * 2.0 - vec2<f32>(1.0);
    let nz = textureSampleGrad(slope_normal, material_sampler, q.xy, dx.xy, dy.xy).xy * 2.0 - vec2<f32>(1.0);
    // Add tangent perturbations to the geometric normal: a neutral normal map
    // leaves n unchanged even where the three projection weights blend.
    let bump = vec3<f32>(0.0, -nx.y, nx.x) * w.x
             + vec3<f32>(ny.x, 0.0, -ny.y) * w.y
             + vec3<f32>(nz.x, -nz.y, 0.0) * w.z;
    var out: SlopeSurface;
    out.albedo = ax * w.x + ay * w.y + az * w.z;
    out.orm = ox * w.x + oy * w.y + oz * w.z;
    out.normal = normalize(n + bump - n * dot(n, bump));
    return out;
}

// **A second shallow material blended into the paired one** (N12,
// `resident_world/material_blend.rs`), a pilot off by default: its albedo
// and its surface (normal x and y, roughness, occlusion) at its own repeat,
// the phase reduced on the CPU as above, and the world-space mask of its
// weight, one byte a texel in red. One weight drives albedo, normal and
// roughness; the steep rock is blended over the result as before.
@group(2) @binding(9) var blend_albedo: texture_2d<f32>;
@group(2) @binding(10) var blend_surface: texture_2d<f32>;
@group(2) @binding(11) var<storage, read> blend_mask: array<u32>;
// **The ground's noise baked** (item 17, `ground_noise.rs`): the 13 m
// breakup, and three layers of the rest (`ground_noise::layer_channels`;
// packed for the variety since ADR 0146's amendment, `GROUND_NOISE_PACKED`),
// over the blend's domain, its `uv`; one texel each and never read under
// `MERCS_GROUND_NOISE=live`.
@group(2) @binding(12) var noise_fine: texture_2d<f32>;
@group(2) @binding(13) var noise_layers: texture_2d_array<f32>;
{{GROUND_NOISE}}

// **Whether the bake answers at `uv`**: asked for, ready (layer 2's mark,
// none until it is up), and inside the domain by a texel. Else the noise
// is evaluated as before.
fn noise_baked(uv: vec2<f32>) -> bool {
    return noise_marked(uv, 2).w > 0.5;
}

// **A layer of the bake that carries its mark** (`layer` 2, or 1 where the
// layers are packed, `GROUND_NOISE_PACKED`), where the bake is asked for and
// `uv` inside the domain by a texel; zero elsewhere, so its alpha says
// whether the bake answers and its other channels are the layer's when it
// does, from the one fetch.
fn noise_marked(uv: vec2<f32>, layer: i32) -> vec4<f32> {
    if !GROUND_NOISE_BAKED {
        return vec4<f32>(0.0);
    }
    let margin = 1.0 / GROUND_NOISE_SIDE;
    if any(uv < vec2<f32>(margin)) || any(uv > vec2<f32>(1.0 - margin)) {
        return vec4<f32>(0.0);
    }
    return noise_layer(uv, layer);
}

fn noise_layer(uv: vec2<f32>, layer: i32) -> vec4<f32> {
    return textureSampleLevel(noise_layers, material_sampler, uv, layer, 0.0);
}

fn noise_breakup(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(noise_fine, material_sampler, uv, 0.0).r;
}

const BLEND_SIDE: u32 = 512u;
const BLEND_DOMAIN: f32 = 1280000.0;

struct Layered {
    albedo: vec3<f32>,
    // Tangent space, -1 to 1, not normalised: the caller's frame does it.
    normal: vec3<f32>,
    orm: vec3<f32>,
    // Red: the second material's share; green: the variation; blue: the
    // turned layer's share (`MERCS_SHADING_DEBUG=blend`).
    debug: vec3<f32>,
    // The texture samples it took (M8's count, `terrain_variety.wgsl`).
    samples: f32,
}

fn blend_texel(i: i32, j: i32) -> f32 {
    let last = i32(BLEND_SIDE) - 1;
    let at = u32(clamp(j, 0, last)) * BLEND_SIDE + u32(clamp(i, 0, last));
    return unpack4x8unorm(blend_mask[at]).x;
}

// The mask's field at `uv`, filtered between texel centres, held at its
// edges.
fn blend_field(uv: vec2<f32>) -> f32 {
    let t = clamp(uv, vec2<f32>(-1.0), vec2<f32>(2.0)) * f32(BLEND_SIDE) - vec2<f32>(0.5);
    let f = floor(t);
    let s = t - f;
    let i = vec2<i32>(f);
    let top = mix(blend_texel(i.x, i.y), blend_texel(i.x + 1, i.y), s.x);
    let bottom = mix(blend_texel(i.x, i.y + 1), blend_texel(i.x + 1, i.y + 1), s.x);
    return mix(top, bottom, s.y);
}

// A lattice point's value in [0, 1) from its integer indices: the same bits
// on every device.
fn blend_hash(x: i32, y: i32, salt: u32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

// Value noise on a unit lattice, smoothly interpolated.
fn blend_noise(q: vec2<f32>, salt: u32) -> f32 {
    let f = floor(q);
    let t = q - f;
    let s = t * t * (vec2<f32>(3.0) - 2.0 * t);
    let i = vec2<i32>(f);
    let top = mix(blend_hash(i.x, i.y, salt), blend_hash(i.x + 1, i.y, salt), s.x);
    let bottom = mix(blend_hash(i.x, i.y + 1, salt), blend_hash(i.x + 1, i.y + 1, salt), s.x);
    return mix(top, bottom, s.y);
}

// A layer's height for the edge: its occlusion and its brightness.
fn blend_height(albedo: vec3<f32>, occlusion: f32) -> f32 {
    let brightness = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    return 0.5 * occlusion + 0.5 * clamp(2.0 * brightness, 0.0, 1.0);
}

// **A weight led by the layers' heights**: `w` as it is at `edge` 0; toward
// 1 the higher layer takes the edge, crisply. 0 and 1 stay where they are.
fn blend_edge(w: f32, below: f32, above: f32, edge: f32) -> f32 {
    let lead = (above - below) * edge * 0.25;
    return clamp((w - 0.5 + lead) / (1.0 - 0.9 * edge) + 0.5, 0.0, 1.0);
}

// The turned layer's repeat in metres and its turn, 3-4-5 (36.9 degrees):
// the paired layer drawn again at 19 m, turned, so its 16 m period has no
// grid to line up along.
const BLEND_TURN_REPEAT: f32 = 19.0;
const BLEND_TURN: mat2x2<f32> = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);

// **The paired shallow layer at `p` with the second material blended in**:
// `albedo`, `normal` (tangent space, -1 to 1, in the paired layer's frame,
// `u` along +x and `v` along +z, which the second material shares) and
// `orm`. First, where `blend_terms.w` asks, the paired layer itself drawn
// again turned and at 19 m in patches of the variation's third octave
// (90 m), its normal turned back into the paired frame. Then the mask's
// field through the driver's band (`material.blend.zw`), pushed by the
// variation (`blend_terms.z`); the two layers' heights lead the edge
// (`blend_terms.x`, 0 the weight as it is); then the variation brightens or
// darkens both and moves their roughness with it (`blend_terms.y`). A layer
// whose share is 0 is not sampled: the partner where the weight is 0, the
// turned layer outside its patches or where the partner covers it all.
fn blend_layers(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, albedo: vec3<f32>, normal: vec3<f32>, orm: vec3<f32>) -> Layered {
    let uv = frame.blend_origin.xy + p.xz / BLEND_DOMAIN;
    let metres = uv * (BLEND_DOMAIN * 0.01);
    // The noises from the bake where it answers (`ground_noise.rs`): layer 2
    // holds the spots and the mark, and where the layers are packed the
    // variation too.
    let marked = noise_marked(uv, 2);
    let baked = marked.w > 0.5;
    var variation: f32;
    var spotted: f32;
    if baked {
        var l0 = marked;
        if !GROUND_NOISE_PACKED {
            l0 = noise_layer(uv, 0);
        }
        variation = 0.6 * l0.x + 0.4 * l0.y;
        spotted = marked.z;
    } else {
        variation = 0.6 * blend_noise(metres / 47.0, 1u) + 0.4 * blend_noise(metres / 173.0, 2u);
        spotted = blend_noise(metres / 90.0, 3u);
    }
    let edge = material.blend_terms.x;
    let field = blend_field(uv);
    let w = smoothstep(material.blend.z, material.blend.w, field + (variation - 0.5) * material.blend_terms.z);
    var a_albedo = albedo;
    var a_normal = normal;
    var a_orm = orm;
    var turned = 0.0;
    var samples = 0.0;
    let spots = smoothstep(0.38, 0.62, spotted);
    if material.blend_terms.w > 0.5 && spots > 0.0 && w < 1.0 {
        samples += 3.0;
        let raw = BLEND_TURN * metres / BLEND_TURN_REPEAT;
        let tq = raw - floor(raw);
        let scale = 0.01 / BLEND_TURN_REPEAT;
        let tx = BLEND_TURN * px.xz * scale;
        let ty = BLEND_TURN * py.xz * scale;
        let t_albedo = textureSampleGrad(material_albedo, material_sampler, tq, tx, ty).rgb;
        let t_encoded = textureSampleGrad(material_normal, material_sampler, tq, tx, ty).xyz * 2.0 - vec3<f32>(1.0);
        let t_normal = vec3<f32>(BLEND_TURN * t_encoded.xy, t_encoded.z);
        let t_orm = textureSampleGrad(material_orm, material_sampler, tq, tx, ty).rgb;
        turned = blend_edge(spots, blend_height(albedo, orm.r), blend_height(t_albedo, t_orm.r), edge);
        a_albedo = mix(albedo, t_albedo, turned);
        a_normal = mix(normal, t_normal, turned);
        a_orm = mix(orm, t_orm, turned);
    }
    var mixed_albedo = a_albedo;
    var mixed_normal = a_normal;
    var mixed_orm = a_orm;
    var t = 0.0;
    if w > 0.0 {
        samples += 2.0;
        let r = material.blend.y;
        let q = frame.blend_origin.zw + p.xz * r;
        let b_albedo = textureSampleGrad(blend_albedo, material_sampler, q, px.xz * r, py.xz * r).rgb;
        let b_surface = textureSampleGrad(blend_surface, material_sampler, q, px.xz * r, py.xz * r);
        let nxy = b_surface.xy * 2.0 - vec2<f32>(1.0);
        let b_normal = vec3<f32>(nxy, sqrt(max(1.0 - dot(nxy, nxy), 0.0)));
        let b_orm = vec3<f32>(b_surface.w, b_surface.z, 0.0);
        t = blend_edge(w, blend_height(a_albedo, a_orm.r), blend_height(b_albedo, b_orm.r), edge);
        mixed_albedo = mix(a_albedo, b_albedo, t);
        mixed_normal = mix(a_normal, b_normal, t);
        mixed_orm = mix(a_orm, b_orm, t);
    }
    let tint = 1.0 + (variation - 0.5) * 2.0 * material.blend_terms.y;
    var out: Layered;
    out.albedo = clamp(mixed_albedo * tint, vec3<f32>(0.0), vec3<f32>(1.0));
    out.normal = mixed_normal;
    out.orm = mixed_orm;
    out.orm.g = clamp(out.orm.g + (variation - 0.5) * material.blend_terms.y, 0.0, 1.0);
    out.debug = vec3<f32>(t, variation, turned);
    out.samples = samples;
    return out;
}

// **Ice's slight sheen** (P9, the owner's Q11 of stage 5: "a slight
// reflective property"; `resident_world/textures/ice_sheen.rs`). On an ice
// material alone (the block's `flags.w`, its strength: 0 on every other
// material and under `MERCS_ICE_SHEEN=off`, which returns `lit` untouched),
// and on its shallow layer only (`share`, what the steep rock leaves of it):
// toward grazing angles the ice takes a share of the sky's colour at the
// horizon (`relief.w`, the mission's, 24-bit display bytes) by Schlick's
// Fresnel from ice's index (f0 0.02) and the texel's smoothness; and the
// sun's highlight is added again as a soft lobe about its reflection (the
// texel's own roughness, 0.08 on the glazed ice, draws it as sub-pixel
// sparkle only). Linear terms, on the colour as `with_material` holds it,
// before the fog.
const ICE_F0: f32 = 0.02;
// The sky's share at a grazing view of a smooth texel, at strength 1.
const ICE_SKY: f32 = 0.25;
// The sheen's highlight: its share at strength 1, and its lobe's roughness.
const ICE_GLINT: f32 = 0.35;
const ICE_GLINT_ROUGHNESS: f32 = 0.22;

fn ice_sky() -> vec3<f32> {
    let packed = u32(material.relief.w + 0.5);
    let bytes = vec3<f32>(f32((packed >> 16u) & 255u), f32((packed >> 8u) & 255u), f32(packed & 255u));
    return srgb_decode(bytes / 255.0);
}

fn ice_sheen(lit: vec3<f32>, p: vec3<f32>, n: vec3<f32>, orm: vec3<f32>, share: f32) -> vec3<f32> {
    let strength = material.flags.w * clamp(share, 0.0, 1.0);
    if strength <= 0.0 {
        return lit;
    }
    var colour = lit;
    if !LINEAR_LIGHT {
        colour = srgb_decode(colour);
    }
    let view = normalize(-p);
    let nv = clamp(dot(n, view), 0.0, 1.0);
    let fresnel = ICE_F0 + (1.0 - ICE_F0) * pow(1.0 - nv, 5.0);
    let polish = 1.0 - clamp(orm.g, 0.0, 1.0);
    colour = mix(colour, ice_sky(), clamp(strength * ICE_SKY * fresnel * polish, 0.0, 1.0));
    let lobe = vec3<f32>(orm.r, ICE_GLINT_ROUGHNESS, 0.0);
    colour += highlight(n, p, vec3<f32>(ICE_F0), lobe) * (strength * ICE_GLINT * polish * shadow_lit);
    if !LINEAR_LIGHT {
        colour = srgb_encode(colour);
    }
    return colour;
}
