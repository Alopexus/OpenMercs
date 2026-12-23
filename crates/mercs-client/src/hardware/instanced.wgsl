// **Copies of one mesh, drawn instanced** (stream F, F6; `instanced.rs`):
// the world's dressing (D3). Each copy is placed about the eye by its own
// rows, coloured by its own colour and swayed by the wind by its own
// amplitude and phase, a vertex as far as its sway weight lets it.
//
// **Its material** (D3, group 1): an albedo whose alpha is cut out at one
// half where the material says so, a tangent-space normal (+Y up the image)
// and occlusion, roughness and metal in red, green and blue, sampled
// trilinearly with their levels. A mesh held with no material binds a white
// texel, which draws exactly as F6 drew before materials. A **card** (a
// tree's impostor) is turned about `y` to face the eye and shaded by its own
// normal map, drawn in the card's frame. Under the remade textures
// (`MERCS_TEXTURES=remade`) the normal and the ORM light each fragment as the
// world's material slots do (`world.wgsl`'s `with_material`): in gamma
// space, the occlusion on the ambient, the highlight added in linear light.

const LINEAR_LIGHT: bool = {{LINEAR_LIGHT}};
const EXPOSURE: f32 = {{EXPOSURE}};

const TAU: f32 = 6.283185307179586;
const MAX_LIGHTS: u32 = 32u;

struct Frame {
    // The projection about the eye, into the viewport's depth range.
    clip: mat4x4<f32>,
    // xyz: the light's direction; w: the ambient term.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: the directional term; y: 1 when the pass is fogged; z: the fog's
    // complete distance (<= 0: the byte's law); w: its scale.
    terms: vec4<f32>,
    // rgb: the fog colour; w: the fog's ramp (N11, `fog_ramp`).
    fog_colour: vec4<f32>,
    // xy: the wind's direction along x and z; z: its seconds; w: its
    // cycles a second.
    wind: vec4<f32>,
    // **The low cover drawn into the ground** (ADR 0206 section 6,
    // `GroundBlend`): [0] the ground's colour (sRGB) and 1 when on; [1] the
    // normal's bend toward the copy's up, the saturation taken away, the
    // pull toward the ground's colour, the root's share of the height;
    // [2] the root's darkness, the cut edge's share of the ground, the far
    // melt's most; [3] xy the melt's near and far distances, w marks
    // visible plants for the wet-ground composite after the cutout test.
    ground: array<vec4<f32>, 4>,
    // Two rows a blast (`device::WindBlast`): where it went off, about the
    // eye, and the seconds since; its reach, its push and its front's speed.
    blasts: array<vec4<f32>, 16>,
    // x: the frame's point lights' count; y: the blasts', the first so many.
    point: vec4<f32>,
    // Two rows a light: its place about the eye and its packed radius
    // (`raster::PointLight::packed_radius`); its three channels.
    lights: array<vec4<f32>, 64>,
    // The street lamps lighting the copies (`lamp_light.wgsl`); none
    // outside a lit city.
    lamps: LampTerms,
    // The modern shadows' terms for this view (N18,
    // `shadow_receive.wgsl`); a count of none outside the Enhanced views.
    shadow: ShadowTerms,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

@group(0) @binding(0) var<uniform> frame: Frame;

// **The fog's ramp** (N11, `mercs_render::raster::FogCurve`): the share of
// the fog at `x`, the depth over the fog's distance, for the curve's index
// (0 the original's line, 1 a smoothstep, 2 an ease-out). Applied to the
// line's visibility `t` as `1 - fog_ramp(1 - t)`, and not at all under the
// line, so a linear pass is computed as before.
fn fog_ramp(x: f32, curve: f32) -> f32 {
    if curve < 1.5 { return x * x * (3.0 - 2.0 * x); }
    return x * (2.0 - x);
}

struct Material {
    // x: 1 to cut out at alpha one half; y: 1 for a card that faces the
    // eye; z: 1 to light by the normal and ORM maps; w: the highlight's
    // strength.
    flags: vec4<f32>,
}

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var material_albedo: texture_2d<f32>;
@group(1) @binding(2) var material_normal: texture_2d<f32>;
@group(1) @binding(3) var material_orm: texture_2d<f32>;
@group(1) @binding(4) var material_sampler: sampler;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // x: the sway weight; y: one over the height of the low plant the mesh
    // is part of (ADR 0206 section 6), or 0 for a mesh drawn as before.
    @location(3) sway: vec2<f32>,
    // Its morph target on the next coarser level (N10): position and sway
    // weight, normal (the coarser surface's, not normalised), coordinates.
    @location(10) morph_position: vec4<f32>,
    @location(11) morph_normal: vec3<f32>,
    @location(12) morph_uv: vec2<f32>,
}

struct Instance {
    @location(4) row0: vec4<f32>,
    @location(5) row1: vec4<f32>,
    @location(6) row2: vec4<f32>,
    @location(7) colour: vec4<f32>,
    // x: the most a vertex of weight one moves; y: the copy's phase.
    @location(8) sway: vec2<f32>,
    @location(9) lod_right: vec2<f32>,
    // How far the copy's level is morphed onto the next (N10), 0 to 1.
    @location(13) morph: f32,
    // The band of the mesh's own heights drawn (item 10): a splintered
    // tree's stump below its cut, its top above; then how hot it glows.
    @location(14) keep: vec4<f32>,
    // The frame's point lights and the street lamps that reach the copy
    // (ADR 0147, `light_cull.rs`): x bit `i` for light `i`, y for lamp `i`.
    @location(15) lights: vec2<u32>,
}

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) depth: f32,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) uv: vec2<f32>,
    // The fragment's place about the eye.
    @location(4) at: vec3<f32>,
    // A card's right and forward (toward the eye), about `y`.
    @location(5) @interpolate(flat) right: vec3<f32>,
    @location(6) @interpolate(flat) forward: vec3<f32>,
    @location(7) lod_at: vec2<f32>,
    @location(8) @interpolate(flat) lod_seed: u32,
    // The fragment's height in the mesh's own coordinates, and the band
    // kept (item 10).
    @location(9) height: f32,
    @location(10) @interpolate(flat) keep: vec2<f32>,
    @location(11) @interpolate(flat) glow: f32,
    @location(12) @interpolate(flat) lights: vec2<u32>,
    // A low plant's share of the way up from its foot, 0 to 1, or -1 for
    // a copy drawn as before (ADR 0206 section 6); and its copy's up.
    @location(13) root: f32,
    @location(14) @interpolate(flat) up: vec3<f32>,
}

@vertex
fn vs_main(vertex: Vertex, instance: Instance) -> Varyings {
    var p = vertex.position;
    var n = vertex.normal;
    var uv = vertex.uv;
    var sway_weight = vertex.sway.x;
    // **The geomorph** (N10): the vertex slid toward its place on the next
    // coarser level. Untouched at 0, so an unmorphed copy draws as before
    // to the bit.
    if instance.morph > 0.0 {
        let m = min(instance.morph, 1.0);
        p = mix(p, vertex.morph_position.xyz, m);
        n = mix(n, vertex.morph_normal, m);
        uv = mix(uv, vertex.morph_uv, m);
        sway_weight = mix(sway_weight, vertex.morph_position.w, m);
    }
    let origin = vec3<f32>(instance.row0.w, instance.row1.w, instance.row2.w);
    var at: vec3<f32>;
    var local: vec3<f32>;
    var normal: vec3<f32>;
    var right = vec3<f32>(1.0, 0.0, 0.0);
    var forward = vec3<f32>(0.0, 0.0, 1.0);
    if material.flags.y > 0.5 {
        // **A card turned to the eye** about `y`, at the copy's scale.
        let scale = length(instance.row0.xyz);
        // The CPU supplies the centre-eye basis to both eyes.
        right = vec3<f32>(instance.lod_right.x, 0.0, instance.lod_right.y);
        forward = vec3<f32>(-instance.lod_right.y, 0.0, instance.lod_right.x);
        local = (right * p.x + vec3<f32>(0.0, p.y, 0.0) + forward * p.z) * scale;
        at = origin + local;
        normal = forward;
    } else {
        local = vec3<f32>(dot(instance.row0.xyz, p), dot(instance.row1.xyz, p), dot(instance.row2.xyz, p));
        at = origin + local;
        normal = vec3<f32>(dot(instance.row0.xyz, n), dot(instance.row1.xyz, n), dot(instance.row2.xyz, n));
    }
    // Coverage is anchored before wind displacement, in a shared centre-eye
    // projection of the instance. Never hash eye-screen pixels or time.
    // Compute from local coordinates directly: subtracting two large f32
    // eye-relative points could move a hash cell differently in each eye.
    let lod_at = vec2<f32>(dot(local.xz, instance.lod_right), local.y);
    // **The sway**: along the wind, by the vertex's weight and the copy's
    // amplitude, at the copy's phase.
    let swing = sin(TAU * frame.wind.w * frame.wind.z + instance.sway.y);
    at += vec3<f32>(frame.wind.x, 0.0, frame.wind.y) * (sway_weight * instance.sway.x * swing);
    // **And the blasts' push**, by the same weight and amplitude: a rigid
    // copy (a rock, a street prop, a broken tree) has none to move by.
    at += blast_push(origin) * (sway_weight * instance.sway.x);
    var out: Varyings;
    out.clip = frame.clip * vec4<f32>(at, 1.0);
    out.normal = normal;
    out.depth = out.clip.w;
    out.colour = instance.colour;
    out.uv = uv;
    out.at = at;
    out.right = right;
    out.forward = forward;
    out.lod_at = lod_at;
    out.lod_seed = bitcast<u32>(instance.sway.y);
    out.height = p.y;
    out.keep = instance.keep.xy;
    out.glow = instance.keep.z;
    out.lights = instance.lights;
    // **A low plant drawn into the ground** (ADR 0206 section 6): its
    // share of the way up, after the morph, and its copy's up (the rows'
    // `y` column: the slope a tilted copy stands on, else straight up).
    out.root = -1.0;
    out.up = vec3<f32>(0.0, 1.0, 0.0);
    if vertex.sway.y > 0.0 && frame.ground[0].w > 0.5 {
        out.root = clamp(p.y * vertex.sway.y, 0.0, 1.0);
        let up = vec3<f32>(instance.row0.y, instance.row1.y, instance.row2.y);
        if dot(up, up) > 0.0 {
            out.up = normalize(up);
        }
    }
    return out;
}

const MAX_BLASTS: u32 = 8u;
// **A blast's shove and the spring back** (the owner, 2026-11-01): from the
// front's arrival a copy is shoved away over about `BLAST_RISE` seconds,
// swings back through upright at `BLAST_SWING` cycles a second, and the
// swing dies away by `1/e` every `BLAST_SETTLE` seconds. Chosen by eye, not
// measured.
const BLAST_RISE: f32 = 0.05;
const BLAST_SWING: f32 = 0.7;
const BLAST_SETTLE: f32 = 0.9;

// **The frame's blasts' push on a copy standing at `origin`**, about the
// eye, in multiples of its sway: each blast whose front has passed it,
// straight away from the blast along the ground, falling off as the square
// of the share of its reach still to go.
fn blast_push(origin: vec3<f32>) -> vec3<f32> {
    var push = vec3<f32>(0.0);
    let count = min(u32(frame.point.y), MAX_BLASTS);
    for (var i = 0u; i < count; i += 1u) {
        let place = frame.blasts[i * 2u];
        let terms = frame.blasts[i * 2u + 1u];
        if terms.y <= 0.0 || terms.z <= 0.0 {
            continue;
        }
        let away = origin - place.xyz;
        let d = length(away);
        if d >= terms.x {
            continue;
        }
        let t = place.w - d / terms.z;
        let flat = vec2<f32>(away.x, away.z);
        let across = length(flat);
        if t <= 0.0 || across < 1.0 {
            continue;
        }
        let left = 1.0 - d / terms.x;
        let shove = (1.0 - exp(-t / BLAST_RISE)) * exp(-t / BLAST_SETTLE) * cos(TAU * BLAST_SWING * t);
        push += vec3<f32>(flat.x, 0.0, flat.y) * (terms.y * left * left * shove / across);
    }
    return push;
}

// The glow's colour at one (item 10): a hot rock's orange.
const GLOW: vec3<f32> = vec3<f32>(1.0, 0.42, 0.1);

// Whether a fragment lies outside its copy's kept band (item 10).
fn cut_away(in: Varyings) -> bool {
    return in.height < in.keep.x || in.height > in.keep.y;
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

// The sun's highlight off a material, as `world.wgsl`'s `highlight` takes
// it: GGX from its roughness and metal under the directional share of the
// light. Linear.
fn highlight(n: vec3<f32>, p: vec3<f32>, base: vec3<f32>, orm: vec3<f32>) -> vec3<f32> {
    let view = normalize(-p);
    let toward = -frame.light.xyz;
    let h = normalize(view + toward);
    let nv = max(dot(n, view), 0.001);
    let nl = max(dot(n, toward), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(view, h), 0.0);
    let roughness = clamp(orm.g, 0.08, 1.0);
    let a2 = pow(roughness, 4.0);
    let f0 = mix(vec3<f32>(0.04), base, clamp(orm.b, 0.0, 1.0));
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265 * denominator * denominator, 0.000001);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let geometry = (nv / (nv * (1.0 - k) + k)) * (nl / max(nl * (1.0 - k) + k, 0.00001));
    let specular = fresnel * distribution * geometry / max(4.0 * nv * max(nl, 0.001), 0.001);
    if frame.authored[0].w > 0.5 { return specular * nl * frame.authored[2].rgb; }
    return specular * nl * (1.0 - frame.light.w) * frame.terms.x;
}

// Integer-only spatial hash, stable between eyes and across frames.
fn coverage_hash(at: vec2<f32>, seed: u32) -> f32 {
    let cell = vec2<i32>(floor(at / 20.0));
    var h = bitcast<u32>(cell.x) * 0x9e3779b9u ^ bitcast<u32>(cell.y) * 0x85ebca6bu ^ seed;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65536.0;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    // Every map and gradient is taken here, ahead of any branch or
    // discard, so the levels are chosen from the fragment's own gradient.
    let albedo = textureSample(material_albedo, material_sampler, in.uv);
    let encoded = textureSample(material_normal, material_sampler, in.uv).xyz * 2.0 - vec3<f32>(1.0);
    let orm = textureSample(material_orm, material_sampler, in.uv).rgb;
    let dp_x = dpdx(in.at);
    let dp_y = dpdy(in.at);
    let duv_x = dpdx(in.uv);
    let duv_y = dpdy(in.uv);
    let coverage = in.colour.a;
    let rank = coverage_hash(in.lod_at, in.lod_seed);
    if (coverage >= 0.0 && rank >= coverage) || (coverage < 0.0 && rank < 1.0 + coverage) {
        discard;
    }
    if material.flags.x > 0.5 && albedo.a < 0.5 {
        discard;
    }
    if cut_away(in) {
        discard;
    }
    let size = max(length(in.normal), 1.0e-20);
    var n = in.normal / size;
    // Seen from either side: the normal toward the eye.
    if dot(n, in.at) > 0.0 {
        n = -n;
    }
    let mapped = material.flags.z > 0.5;
    // A low plant drawn into the ground (ADR 0206 section 6) takes no
    // normal map: its normal is bent toward its copy's up below.
    let low = in.root >= 0.0;
    if material.flags.y > 0.5 {
        // A card: its own normal, drawn in its frame.
        n = normalize(in.right * encoded.x + vec3<f32>(0.0, encoded.y, 0.0) + in.forward * encoded.z);
    } else if mapped && !low {
        // The tangent frame from the screen's gradients: `u` across and `v`
        // down the image, as the maps were made, the sign the mapping's.
        let det = duv_x.x * duv_y.y - duv_x.y * duv_y.x;
        let s = select(1.0, -1.0, det < 0.0);
        let across = (dp_x * duv_y.y - dp_y * duv_x.y) * s;
        let down = (dp_y * duv_x.x - dp_x * duv_y.x) * s;
        let t = across - n * dot(n, across);
        let b = down - n * dot(n, down);
        if dot(t, t) > 0.0 && dot(b, b) > 0.0 {
            n = normalize(normalize(t) * encoded.x - normalize(b) * encoded.y + n * encoded.z);
        }
    }
    if low {
        // Lit as the ground it stands on: its card's normal (toward the
        // eye) bent toward its copy's up.
        n = normalize(mix(n, in.up, frame.ground[1].x));
    }
    let ambient = frame.light.w;
    let lambert = abs(dot(n, normalize(frame.light.xyz)));
    var occlusion = 1.0;
    if mapped {
        occlusion = orm.r;
    }
    var tint = in.colour.rgb;
    if LINEAR_LIGHT { tint = srgb_decode(tint); }
    var base = albedo.rgb * tint;
    if low {
        base = low_colour(base, albedo.a, in.root, in.depth);
    }
    var fixed = vec3<f32>(ambient * occlusion + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 { fixed = clamp(authored_fixed(n, in.at, occlusion), vec3<f32>(0.0), vec3<f32>(1.0)); }
    // **The key light's visibility here** (N18), and its share taken away
    // where the map hides it; the map not read where this view has none.
    // No highlight off a low plant: it reads as the ground does.
    var shine_gain = select(material.flags.w, 0.0, low);
    if frame.shadow.params.x > 0.5 {
        shadow_lit = shadow_visibility(frame.shadow, in.at, in.normal);
        if shadow_lit < 1.0 {
            fixed = max(fixed - key_share(n) * (1.0 - shadow_lit), vec3<f32>(0.0));
            shine_gain *= shadow_lit;
        }
    }
    // **The street lamps** under which the copy stands (the city uplift),
    // after the key light's shadow, which they are not.
    fixed += searchlight(frame.shadow, in.at, n);
    fixed += lamp_light_marked(n, in.at, in.lights.y);
    // **The frame's point lights** (a burning wreck by a car, a blast, a
    // shot going by), as the Mechs take them.
    fixed = shouldered(fixed + point_lights(n, in.at, in.lights.x));
    if LINEAR_LIGHT && EXPOSURE != 0.0 {
        if EXPOSURE < 0.0 { fixed = pow(max(fixed, vec3<f32>(0.0)), vec3<f32>(2.2)); }
        else { fixed *= EXPOSURE; }
    }
    var colour = base * fixed;
    if mapped {
        if LINEAR_LIGHT {
            colour += highlight(n, in.at, base, orm) * shine_gain;
        } else {
            colour = srgb_encode(srgb_decode(colour) + highlight(n, in.at, srgb_decode(base), orm) * shine_gain);
        }
    }
    // **A hot thing's glow** (item 10), over its lit colour, before the fog.
    colour += GLOW * in.glow;
    if frame.terms.y > 0.5 {
        var fraction: f32;
        if frame.terms.z > 0.0 {
            var t = clamp(1.0 - min(in.depth / frame.terms.z, 1.0), 0.0, 1.0);
            if frame.fog_colour.w > 0.5 { t = 1.0 - fog_ramp(1.0 - t, frame.fog_colour.w); }
            fraction = clamp(1.0 - t * frame.terms.w, 0.0, 1.0);
        } else {
            let byte = floor(clamp(frame.terms.w * 255.0, 0.0, 255.0));
            fraction = (255.0 - byte) / 255.0;
        }
        var fog_colour = frame.fog_colour.rgb;
        if LINEAR_LIGHT { fog_colour = srgb_decode(fog_colour); }
        colour = mix(colour, fog_colour, fraction);
        // The mist's layer of fog (ADR 0207), nearer the eye than the depth
        // fog's colour, toward its own.
        let share = fog_layer_share(frame.fog_layer, in.at);
        if share > 0.0 {
            var mist = fog_layer_mist(frame.fog_layer, in.at);
            if LINEAR_LIGHT { mist = fog_layer_mist_linear(frame.fog_layer, in.at); }
            colour = mix(colour, mist, share);
        }
    }
    if LINEAR_LIGHT { colour = srgb_encode(colour); }
    let plant = low || material.flags.x > 0.5;
    return vec4<f32>(colour, select(1.0, 0.0, plant && frame.ground[3].w > 0.5));
}

// **A low plant's colour drawn into the ground's** (ADR 0206 section 6),
// in the pass's light space: some of its saturation taken away and its
// colour drawn toward the ground's; its root, up to its share of the
// height, in the ground's colour made darker; its cut edge easing into
// the ground's colour from one half's alpha up; and the far ones melting
// into it between the near and far distances.
fn low_colour(base: vec3<f32>, alpha: f32, root: f32, depth: f32) -> vec3<f32> {
    var ground = frame.ground[0].rgb;
    if LINEAR_LIGHT { ground = srgb_decode(ground); }
    let terms = frame.ground[1];
    let more = frame.ground[2];
    let far = frame.ground[3];
    let grey = dot(base, vec3<f32>(0.299, 0.587, 0.114));
    var c = mix(base, vec3<f32>(grey), terms.y);
    c = mix(c, ground, terms.z);
    c = mix(ground * more.x, c, smoothstep(0.0, max(terms.w, 1.0e-3), root));
    c = mix(c, ground, more.y * (1.0 - smoothstep(0.5, 0.9, alpha)));
    let melt = smoothstep(far.x, max(far.y, far.x + 1.0), depth) * more.z;
    return mix(c, ground, melt);
}

// **More light than full, eased off** (the owner, 2026-12-23, of a tree beside
// a blast at night burnt to flat white): the ground holds its light at full,
// and here each flash was added to the last without an end, so a leaf took
// three times its colour and lost its shape. Up to full nothing changes; past
// it the light rises ever more slowly to `LIGHT_MOST`, its colour kept.
const LIGHT_MOST: f32 = 1.8;
fn shouldered(light: vec3<f32>) -> vec3<f32> {
    let most = max(light.r, max(light.g, light.b));
    if most <= 1.0 {
        return light;
    }
    let room = LIGHT_MOST - 1.0;
    return light * ((1.0 + room * (1.0 - exp((1.0 - most) / room))) / most);
}

// **A point light's reach** at `d` from it, as `remade.wgsl`'s: the
// original's box while the packed radius `w` is positive, the falloff
// `(1 - (d / r)^2)^2` while it is negative.
fn light_reach(d: vec3<f32>, w: f32) -> f32 {
    if w >= 0.0 {
        return select(1.0, 0.0, any(abs(d) > vec3<f32>(w)));
    }
    let q = dot(d, d) / (w * w);
    if q >= 1.0 {
        return 0.0;
    }
    let k = 1.0 - q;
    return k * k;
}

// **The frame's point lights at a fragment**, each on the side facing it
// (Q10 of the wave 4 review), as the Mechs are lit; only those `marked`
// for the copy (ADR 0147), every one whose reach meets it, in the same
// order, so the sum is the same.
fn point_lights(n: vec3<f32>, p: vec3<f32>, marked: u32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = min(u32(frame.point.x), MAX_LIGHTS);
    var left = marked;
    if count < 32u {
        left &= (1u << count) - 1u;
    }
    while left != 0u {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let place = frame.lights[i * 2u];
        let d = place.xyz - p;
        let weight = light_reach(d, place.w);
        if weight <= 0.0 {
            continue;
        }
        let reach = length(d);
        if reach <= 0.0001 {
            continue;
        }
        sum += frame.lights[i * 2u + 1u].rgb
            * (max(dot(n, d) / reach, 0.0) * weight * blast_lit(frame.shadow, place.xyz, p, n));
    }
    return sum;
}

// RGB fixed lights from SKYGND.PAR, world axes with point positions about the eye.
fn authored_fixed(n: vec3<f32>, p: vec3<f32>, occlusion: f32) -> vec3<f32> {
    var sum = frame.authored[0].rgb * occlusion;
    for (var i = 0u; i < 2u; i++) {
        let source = frame.authored[1u + 2u*i];
        var direction = -source.xyz;
        if source.w > 0.5 {
            let delta = source.xyz - p;
            direction = delta / max(length(delta), 1.1920929e-7);
        }
        sum += frame.authored[2u + 2u*i].rgb * max(dot(n, direction), 0.0);
    }
    return sum;
}
fn authored_ground() -> vec3<f32> {
    var sum = frame.authored[0].rgb;
    for (var i = 0u; i < 2u; i++) {
        let source = frame.authored[1u + 2u*i];
        sum += frame.authored[2u + 2u*i].rgb * select(abs(source.y), 1.0, source.w > 0.5);
    }
    return clamp(sum, vec3<f32>(0.0), vec3<f32>(1.0));
}

// **The key light's share of a prop's fixed light** (N18): the first
// authored light's, or the stand-in's directional term, which the shadow
// map hides.
fn key_share(n: vec3<f32>) -> vec3<f32> {
    if frame.authored[0].w > 0.5 {
        let source = frame.authored[1];
        if source.w > 0.5 {
            return vec3<f32>(0.0);
        }
        return frame.authored[2].rgb * max(dot(n, -source.xyz), 0.0);
    }
    return vec3<f32>((1.0 - frame.light.w) * abs(dot(n, normalize(frame.light.xyz))) * frame.terms.x);
}

// **A prop cast into the shadow map** (N18): where it draws, as `fs_main`
// decides it, the level's coverage and a cut-out's alpha; nothing else.
@fragment
fn fs_shadow(in: Varyings) {
    let albedo = textureSample(material_albedo, material_sampler, in.uv);
    let coverage = in.colour.a;
    let rank = coverage_hash(in.lod_at, in.lod_seed);
    if (coverage >= 0.0 && rank >= coverage) || (coverage < 0.0 && rank < 1.0 + coverage) {
        discard;
    }
    if material.flags.x > 0.5 && albedo.a < 0.5 {
        discard;
    }
    if cut_away(in) {
        discard;
    }
}
