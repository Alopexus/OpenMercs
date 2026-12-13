// **Modern shadows, received** (N18; `shadow_map.rs`, ADR 0045, *Modern
// shadows*): the frame's shadow map, its cascades fitted once to the frame's
// views (`mercs_render::shadow`), read by every shader variant that lights a
// fragment of the world under Enhanced. Appended after
// `shadow_terms.wgsl` to each such variant, which carries a `ShadowTerms`
// at the end of its frame block and binds the map and its comparing sampler
// in its group 0 at 14 and 15.
//
// **Only the key light's share is taken away.** A fragment in shadow keeps
// its ambient, its fill (the second authored light), every point light and
// what glows; the map says only whether the key light reaches it. So a
// night's dim moon casts a faint shadow and a bright sun a deep one, by the
// mission's own numbers.

@group(0) @binding(14) var shadow_map: texture_depth_2d_array;
@group(0) @binding(15) var shadow_compare: sampler_comparison;

// **The key light's visibility at the fragment being lit**: 1 in its light,
// 0 wholly in the shadow. A fragment stage sets it before it lights; a
// vertex stage never does, so a light a vertex computes is the unshadowed one.
var<private> shadow_lit: f32 = 1.0;

// The tent filter over a 4x4 texel footprint: nine bilinear comparisons a
// texel apart (times the radius), weighted 1 2 1 / 2 4 2 / 1 2 1; read by
// four gathers where `SHADOW_GATHER` (`shadow_map::gathers`: the radius one
// texel, and `MERCS_SHADOW_FILTER` not `taps`).
fn shadow_filtered(c: u32, q: vec3<f32>, radius: f32) -> f32 {
    let size = f32(textureDimensions(shadow_map).x);
    let step = max(radius, 0.25) / size;
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    if SHADOW_GATHER {
        // **The same tent from four gathers** (N19) of its 4x4 texels, each
        // texel weighted as the nine taps would weigh it: along each axis
        // (1 - f, 2 - f, 1 + f, f) / 4 for the texels b - 1 to b + 2, where
        // the point lies f past texel b's centre. One gathered comparison
        // costs what one bilinear one does: nine bilinear ones cost the
        // receivers about 1.4 ms of a stand-in frame at 2364x2364 an eye,
        // four gathers about 0.2 (N19's background-load A/B).
        let t = uv * size - 0.5;
        let b = floor(t);
        let f = t - b;
        let wx = vec4<f32>(1.0 - f.x, 2.0 - f.x, 1.0 + f.x, f.x) * 0.25;
        let wy = vec4<f32>(1.0 - f.y, 2.0 - f.y, 1.0 + f.y, f.y) * 0.25;
        let g00 = textureGatherCompare(shadow_map, shadow_compare, (b + vec2<f32>(0.0, 0.0)) / size, c, q.z);
        let g10 = textureGatherCompare(shadow_map, shadow_compare, (b + vec2<f32>(2.0, 0.0)) / size, c, q.z);
        let g01 = textureGatherCompare(shadow_map, shadow_compare, (b + vec2<f32>(0.0, 2.0)) / size, c, q.z);
        let g11 = textureGatherCompare(shadow_map, shadow_compare, (b + vec2<f32>(2.0, 2.0)) / size, c, q.z);
        // Gathers' order: x (i0, j1), y (i1, j1), z (i1, j0), w (i0, j0).
        var sum = 0.0;
        sum += dot(g00, vec4<f32>(wx.x * wy.y, wx.y * wy.y, wx.y * wy.x, wx.x * wy.x));
        sum += dot(g10, vec4<f32>(wx.z * wy.y, wx.w * wy.y, wx.w * wy.x, wx.z * wy.x));
        sum += dot(g01, vec4<f32>(wx.x * wy.w, wx.y * wy.w, wx.y * wy.z, wx.x * wy.z));
        sum += dot(g11, vec4<f32>(wx.z * wy.w, wx.w * wy.w, wx.w * wy.z, wx.z * wy.z));
        return sum;
    }
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y)));
            sum += weight * textureSampleCompareLevel(
                shadow_map,
                shadow_compare,
                uv + vec2<f32>(f32(x), f32(y)) * step,
                c,
                q.z,
            );
        }
    }
    return sum / 16.0;
}

// **One cascade's say at `p`**: x the visibility, y how far towards the
// cascade's edge the point lies (past 1: outside it). The point is moved off
// its surface along its normal, by more on a slope to the light, so a
// surface does not shadow itself.
fn shadow_cascade(s: ShadowTerms, c: u32, p: vec3<f32>, normal: vec3<f32>, slope: f32) -> vec2<f32> {
    let texel = s.texel[c];
    let radius = max(s.params.y, 0.25);
    let at = p + normal * texel * (1.0 + radius) * (0.75 + 1.5 * slope);
    let q = (s.cascades[c] * vec4<f32>(at, 1.0)).xyz;
    let size = f32(textureDimensions(shadow_map).x);
    let margin = 1.0 - 2.0 * (radius + 1.5) / size;
    let edge = max(abs(q.x), abs(q.y)) / margin;
    if edge >= 1.0 || q.z >= 1.0 || q.z <= 0.0 {
        return vec2<f32>(1.0, 2.0);
    }
    return vec2<f32>(shadow_filtered(c, q, radius), edge);
}

// **The key light's visibility at `p`** (about the view's eye) on a surface
// whose normal is `n` (either way round): the first cascade that holds it,
// blended into the next over its outer fifth, and faded out towards the
// shadows' end.
fn shadow_visibility(s: ShadowTerms, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let count = min(u32(s.params.x + 0.5), 4u);
    if count == 0u {
        return 1.0;
    }
    let distance = length(p);
    if distance >= s.params.w {
        return 1.0;
    }
    let toward = -s.key.xyz;
    var normal = n;
    let size = length(normal);
    if size > 0.0 {
        normal = normal / size;
    } else {
        normal = toward;
    }
    if dot(normal, toward) < 0.0 {
        normal = -normal;
    }
    let cosine = clamp(dot(normal, toward), 0.0, 1.0);
    let slope = sqrt(max(1.0 - cosine * cosine, 0.0));
    var visible = 1.0;
    for (var c = 0u; c < count; c++) {
        let here = shadow_cascade(s, c, p, normal, slope);
        if here.y >= 1.0 {
            continue;
        }
        visible = here.x;
        if here.y > 0.8 && c + 1u < count {
            let next = shadow_cascade(s, c + 1u, p, normal, slope);
            if next.y < 1.0 {
                visible = mix(here.x, next.x, smoothstep(0.8, 1.0, here.y));
            }
        }
        break;
    }
    // **Near the strongest blast its light outshines the key**, and the
    // key's shadows give way to the blast's own (the owner, 2026-10-28:
    // "That shadow should be overriden by the shadow that they should be
    // casting from the lighting origin of the largest explosion"): the
    // key's share goes, lit or shadowed alike, as far as the blast
    // outshines it, so its shadows' pattern fades without the shadowed
    // ground brightening, and the blast's are what is left.
    return mix(mix(visible, 1.0, smoothstep(s.params.z, s.params.w, distance)), 0.0, blast_outshines(s, p));
}

// **How far the strongest blast outshines the key light at `p`**, 0 to 1:
// the blast's light there (its strongest channel by `(1 - q)^2` to its
// reach) over that and the key's own; 0 with no blast or past its reach.
fn blast_outshines(s: ShadowTerms, p: vec3<f32>) -> f32 {
    if s.blast_centre.w < 0.5 || s.blast_light.w <= 0.0 || (SEARCHLIGHT && s.blast_light.x < -2.0) {
        return 0.0;
    }
    let d = p - s.blast_centre.xyz;
    let q = dot(d, d) / (s.blast_light.w * s.blast_light.w);
    if q >= 1.0 {
        return 0.0;
    }
    let k = (1.0 - q) * (1.0 - q);
    let blast = max(max(s.blast_light.r, s.blast_light.g), s.blast_light.b) * k;
    let key = max(max(max(s.key_colour.r, s.key_colour.g), s.key_colour.b), 1.0e-3);
    return clamp(blast / (blast + key), 0.0, 1.0);
}

// **The key light's term on a surface of normal `n`**, as the light law a
// vertex already summed takes it: what a hidden key takes away.
fn shadow_key_term(s: ShadowTerms, n: vec3<f32>) -> vec3<f32> {
    let cosine = dot(n, -s.key.xyz);
    let lambert = select(max(cosine, 0.0), abs(cosine), s.key.w > 0.5);
    return s.key_colour.rgb * lambert;
}

// **The whole fixed light on a surface of normal `n`**, as the stage sums
// it: the ambient, the key and the fill. For a receiver whose own light is
// folded into its colour.
fn shadow_fixed_light(s: ShadowTerms, n: vec3<f32>) -> vec3<f32> {
    let fill = s.fill_colour.rgb * max(dot(n, -s.fill.xyz), 0.0);
    return s.ambient.rgb + shadow_key_term(s, n) + fill;
}

// **What is left of a summed light `light`** when the key's share `key` is
// visible only by `visible`: per channel, as a factor on whatever that light
// already lit (a vertex's light, folded into its colour).
fn shadow_ratio(light: vec3<f32>, key: vec3<f32>, visible: f32) -> vec3<f32> {
    let held = max(light, vec3<f32>(1.0e-4));
    return clamp((light - key * (1.0 - visible)) / held, vec3<f32>(0.0), vec3<f32>(1.0));
}

// **A blast's light's visibility at `p`** on a surface of normal `n` (the
// city uplift; `mercs_render::shadow::BlastShadow`): 1 for any light but the
// one standing at the blast's centre, or with no blast; else what the
// blast's cube says, its face the axis `p` lies furthest along from the
// blast, read in that face's tile (three across, two down) of its layer by
// four comparisons half a texel apart.
const BLAST_TILE_WIDE: f32 = 3.0;
const BLAST_TILE_HIGH: f32 = 2.0;
const BLAST_SPREAD: f32 = 0.8390996;
fn blast_lit(s: ShadowTerms, light: vec3<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    if s.blast_centre.w < 0.5 {
        return 1.0;
    }
    let c = s.blast_centre.xyz;
    if dot(light - c, light - c) > 64.0 {
        return 1.0;
    }
    let d = p - c;
    let a = abs(d);
    var k = 0u;
    if a.x >= a.y && a.x >= a.z {
        k = select(0u, 1u, d.x < 0.0);
    } else if a.y >= a.z {
        k = select(2u, 3u, d.y < 0.0);
    } else {
        k = select(4u, 5u, d.z < 0.0);
    }
    let size = f32(textureDimensions(shadow_map).x);
    let reach = length(d);
    // Off the surface towards the blast, by two of the face's texels there.
    let texel = 2.0 * reach / (BLAST_SPREAD * size / BLAST_TILE_WIDE);
    var normal = n;
    let length_n = length(normal);
    normal = select(-d / max(reach, 1.0), normal / max(length_n, 1.0e-6), length_n > 0.0);
    if dot(normal, d) > 0.0 {
        normal = -normal;
    }
    let q4 = s.blast[k] * vec4<f32>(p + normal * texel * 2.0, 1.0);
    if q4.w <= 0.0 {
        return 1.0;
    }
    let q = q4.xyz / q4.w;
    if q.z <= 0.0 || q.z >= 1.0 || abs(q.x) > 1.0 || abs(q.y) > 1.0 {
        return 1.0;
    }
    let tile = vec2<f32>(f32(k % 3u), f32(k / 3u));
    let uv = (tile + vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5))
        / vec2<f32>(BLAST_TILE_WIDE, BLAST_TILE_HIGH);
    let layer = u32(s.blast_centre.w - 0.5);
    let half = 0.5 / size;
    var sum = 0.0;
    for (var t = 0u; t < 4u; t++) {
        let o = vec2<f32>(select(-half, half, (t & 1u) != 0u), select(-half, half, (t & 2u) != 0u));
        sum += textureSampleCompareLevel(shadow_map, shadow_compare, uv + o, layer, q.z);
    }
    return sum * 0.25;
}

// Local searchlight. BlastShadow::searchlight encodes the beam direction
// in place of the blast colour. Reject by range and cone before the PCF
// lookup, then add the pool before damage, material response and fog.
fn searchlight(s: ShadowTerms, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if !SEARCHLIGHT || s.blast_light.x >= -2.0 || s.blast_centre.w < 0.5 {
        return vec3<f32>(0.0);
    }
    let d = p - s.blast_centre.xyz;
    let r2 = dot(d, d);
    let along = dot(d, s.blast_light.xyz + vec3<f32>(4.0, 0.0, 0.0));
    let q = r2 / (s.blast_light.w * s.blast_light.w);
    if q >= 1.0 || along <= 0.0 || along * along <= 0.90 * r2 {
        return vec3<f32>(0.0);
    }
    let inv = inverseSqrt(r2);
    let cone = smoothstep(0.95, 0.985, along * inv);
    let facing = max(0.0, -dot(n, d) * inv);
    let visible = blast_lit(s, s.blast_centre.xyz, p, n);
    return vec3<f32>(2.0, 1.88, 1.55) * (visible * cone * facing * (1.0 - q) * (1.0 - q));
}
