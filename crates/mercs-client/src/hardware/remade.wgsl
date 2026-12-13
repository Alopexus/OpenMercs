// The remade Mechs' mission pipeline (ADR 0043): a model the device holds,
// each part turned on the GPU, lit by the mission's own law per pixel, its
// livery drawn here rather than composed into its albedo, and its windscreen
// coated glass reflecting the mission's sky.
//
// **Three references, each held equal to this by a test or a render.** The
// livery is `crate::remake::compose`, line for line, which is itself
// `tools/remake/camo_preview.py`'s shader measured to a mean of 0.026 levels
// in 255; the glass is `camo_preview.py`'s `glass_material`; the light is
// `mercs_render::submit::Stage::faces` and `raster::intensity_channels`,
// evaluated at each fragment instead of once a face. The double-braced holes are
// filled from `crate::remake`'s own constants before compiling.

const PAINT: f32 = {{PAINT}};
const STRIPE_CUTS: vec2<f32> = vec2<f32>({{STRIPE_CUT_0}}, {{STRIPE_CUT_1}});
const BLOTCH_CUTS: vec2<f32> = vec2<f32>({{BLOTCH_CUT_0}}, {{BLOTCH_CUT_1}});
const EDGE: f32 = {{EDGE}};
const NUMBER_FILL: vec3<f32> = vec3<f32>({{NUMBER_FILL}});
const NUMBER_EDGE: vec3<f32> = vec3<f32>({{NUMBER_EDGE}});
const INSIGNIA_WEAR: f32 = {{INSIGNIA_WEAR}};
const INSIGNIA_FADE: f32 = {{INSIGNIA_FADE}};
const DIGITS: f32 = {{DIGITS}};
// The glass, `camo_preview.py`'s look "B".
const GLASS_BODY: vec3<f32> = vec3<f32>(0.008, 0.010, 0.014);
const GLASS_F0: f32 = 0.14;
const GLASS_COAT: f32 = 0.35;
const SKY_RADIANCE: f32 = 0.9;
const SHEET_SCALE: f32 = 0.35;
const HAZE: f32 = 0.30;
const GROUND_SUNLIT: f32 = 2.6;
const GROUND_TURN: vec2<f32> = vec2<f32>(-0.95, -0.25);
const GROUND_HAZE: f32 = 0.35;
const HORIZON: vec2<f32> = vec2<f32>(0.8, 0.05);
const COAT_BLEND: vec2<f32> = vec2<f32>(-0.7, 0.5);
const BROW: vec2<f32> = vec2<f32>(0.30, 0.043);
const GLINT: vec2<f32> = vec2<f32>(200.0, 6.0);
// The clear coating's tint, linear (`visors.json`'s 237, 249, 255), and the
// weights a brightness is measured by.
const CLEAR_TINT: vec3<f32> = vec3<f32>(0.846, 0.947, 1.0);
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
const MAX_LIGHTS: u32 = 32u;
const PART_MASK: u32 = 0xFFu;
const GLASS_BIT: u32 = 0x100u;
// The part's section in the word's third byte, 0xFF for none.
const SECTION_SHIFT: u32 = 16u;

struct Frame {
    // The projection times the view's rotation, with the depth mapped into
    // the viewport's range: positions reach it relative to the eye.
    view_projection: mat4x4<f32>,
    // xyz: the way the light travels, normalised; w: the ambient.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: how much of the directional term reaches; y: 1 for the recovered
    // law's `abs`, 0 for the clamped one; z: the highlight's strength;
    // w: the point lights' count.
    law: vec4<f32>,
    // x: the fog's complete distance (<= 0: none), y: its scale, z: 1 when
    // the pass is fogged at all; w: its ramp (N11, `fog_ramped`).
    fog: vec4<f32>,
    fog_colour: vec4<f32>,
    // The glass's sky, all linear: the sky colour, the reflected ground,
    // the cloud sheet's mean (w: 1 when there is a sheet), the horizon band.
    sky: vec4<f32>,
    ground: vec4<f32>,
    sheet: vec4<f32>,
    horizon: vec4<f32>,
    // xy: the sky channel's scroll, in sheet repeats; z: the camera's
    // heading in radians; w: the glass's strength, what its reflection is
    // scaled by against the mission's darker light (1: the reference's).
    drift: vec4<f32>,
    // The look's levers (ADR 0043, step 5): x how much of the brightness a
    // windscreen coating takes from the reflection it gives back, against the
    // clear coating's (0: none); y how far the battle wear is lifted toward
    // the clean paint (0: the bay's); z 1 for the damage's detail (torn
    // plating, cables, buckling, embers, sparks and flames), 0 for none;
    // w 1 when the world lights in linear light (F4, `image_look`).
    extra: vec4<f32>,
    // Two rows a light: its place about the eye and its box's half side;
    // its three channels.
    lights: array<vec4<f32>, 64>,
    // The street lamps lighting the Mech (`lamp_light.wgsl`); none outside
    // a lit city.
    lamps: LampTerms,
    // The modern shadows' terms for this view (N18,
    // `shadow_receive.wgsl`); a count of none outside the Enhanced views.
    shadow: ShadowTerms,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

struct Draw {
    // Three rows a part, `[linear | translation]`, about the eye. A part
    // left out is all zeros, which collapses it to a point.
    parts: array<vec4<f32>, 96>,
    // The scheme, linear: up to eight base colours, a stripe's outer and
    // inner, two blotches and the dark.
    base: array<vec4<f32>, 8>,
    stripes: array<vec4<f32>, 2>,
    blotches: array<vec4<f32>, 3>,
    // The stripe cuts, then the blotch cuts.
    cuts: vec4<f32>,
    // x: the base's count; y: 1 with stripes; z: 1 with blotches, 2 with the
    // dark too; w: the dark's cut.
    scheme: vec4<f32>,
    // x, y: the number's two digits; z: 1 with a number; w: 1 with an insignia.
    marks: vec4<f32>,
    // xy: the insignia's fit in its square; z: the glass's top in the rest
    // pose's y; w: the Mech's height.
    fit: vec4<f32>,
    // The windscreen's coating, linear: what its reflection is tinted by
    // (`assets/remake/visors.json`); w its shade, 1 but for `dark`.
    tint: vec4<f32>,
    // **The battle wear**, 0 to 1, by section: its damage level over 15, and
    // 1 on every section of a wreck.
    wear: array<vec4<f32>, 2>,
    // Where the bay's model space puts this chassis's rest pose: xyz the
    // offset in the bay's axes before its metres, so the scorch lies where
    // the bay's does on the same Mech; w the mission's clock in seconds,
    // which the embers, sparks and flames move by.
    hull: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var maps: sampler;
@group(0) @binding(2) var wrap: sampler;
@group(0) @binding(3) var digits: texture_2d<f32>;
@group(0) @binding(4) var sheet: texture_2d<f32>;
@group(1) @binding(0) var albedo_map: texture_2d<f32>;
@group(1) @binding(1) var normal_map: texture_2d<f32>;
@group(1) @binding(2) var orm_map: texture_2d<f32>;
@group(1) @binding(3) var paint_map: texture_2d<f32>;
@group(1) @binding(4) var camo_map: texture_2d<f32>;
@group(1) @binding(5) var number_map: texture_2d<f32>;
@group(1) @binding(6) var insignia_map: texture_2d<f32>;
@group(2) @binding(0) var<uniform> draw: Draw;
// The insignia, linear and premultiplied, so a cut-out's clear texels do not
// bleed into its edge when it is filtered.
@group(2) @binding(1) var insignia: texture_2d<f32>;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) part: u32,
}

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    // About the eye, in world axes.
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The view depth the fog law reads, `w` of the clip position.
    @location(3) depth: f32,
    // The rest pose's height, which the glass's brow is measured in.
    @location(4) rest_y: f32,
    @location(5) @interpolate(flat) glass: u32,
    // The part's section, 0xFF for none; and the rest pose in the bay's
    // model space, metres, where the battle wear's scorch is fixed.
    @location(6) @interpolate(flat) section: u32,
    @location(7) hull: vec3<f32>,
}

@vertex
fn vs_main(v: Vertex) -> Varyings {
    let at = (v.part & PART_MASK) * 3u;
    let r0 = draw.parts[at];
    let r1 = draw.parts[at + 1u];
    let r2 = draw.parts[at + 2u];
    let p = vec3<f32>(
        dot(r0.xyz, v.position) + r0.w,
        dot(r1.xyz, v.position) + r1.w,
        dot(r2.xyz, v.position) + r2.w,
    );
    var out: Varyings;
    out.clip = frame.view_projection * vec4<f32>(p, 1.0);
    out.position = p;
    out.normal = vec3<f32>(dot(r0.xyz, v.normal), dot(r1.xyz, v.normal), dot(r2.xyz, v.normal));
    out.uv = v.uv;
    out.depth = out.clip.w;
    out.rest_y = v.position.y;
    out.glass = select(0u, 1u, (v.part & GLASS_BIT) != 0u);
    out.section = (v.part >> SECTION_SHIFT) & 0xFFu;
    // The rest pose is the archive's axes, the bay's `x` and `z` turned; the
    // bay's model space is centred on the feet, `z` up, in metres.
    out.hull = vec3<f32>(
        -v.position.x - draw.hull.x,
        v.position.z - draw.hull.y,
        v.position.y - draw.hull.z,
    ) * 0.01;
    return out;
}

// **The modern shadows' caster** (ADR 0148): a corner's place alone, from
// the model's corners welded where they share a place and a part
// (`hardware::remade::caster_mesh`), placed as `vs_main` places it, the
// same arithmetic, into the map's depth.
struct CasterVertex {
    @location(0) position: vec3<f32>,
    @location(3) part: u32,
}

@vertex
fn vs_caster(v: CasterVertex) -> @builtin(position) vec4<f32> {
    let at = (v.part & PART_MASK) * 3u;
    let r0 = draw.parts[at];
    let r1 = draw.parts[at + 1u];
    let r2 = draw.parts[at + 2u];
    let p = vec3<f32>(
        dot(r0.xyz, v.position) + r0.w,
        dot(r1.xyz, v.position) + r1.w,
        dot(r2.xyz, v.position) + r2.w,
    );
    return frame.view_projection * vec4<f32>(p, 1.0);
}

// The battle wear, `shell_world.wgsl`'s lines as they are (a test holds the
// two equal) and `crate::battle_wear`'s: change one, change all three.
fn wear_hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.547); }
fn wear_noise(p: vec3<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(wear_hash(i), wear_hash(i + vec3(1.0, 0.0, 0.0)), u.x),
                mix(wear_hash(i + vec3(0.0, 1.0, 0.0)), wear_hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(wear_hash(i + vec3(0.0, 0.0, 1.0)), wear_hash(i + vec3(1.0, 0.0, 1.0)), u.x),
                mix(wear_hash(i + vec3(0.0, 1.0, 1.0)), wear_hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}
fn scorch_at(p: vec3<f32>) -> f32 {
    let n = 0.65 * wear_noise(p * 1.3) + 0.35 * wear_noise(p * 3.7 + vec3(5.2, 1.3, 7.7));
    return clamp((n - 0.25) / 0.5, 0.0, 1.0);
}
fn worn(colour: vec3<f32>, wear: f32, scorch: f32) -> vec3<f32> {
    let sooted = colour * (1.0 - 0.45 * wear);
    let charred = smoothstep(scorch - 0.12, scorch + 0.12, wear * 1.05);
    return mix(sooted, colour * vec3(0.17, 0.15, 0.13), charred);
}

// **A damaged section wears the bay's battle wear**, on the lit colour as the
// bay puts it (`shell_world.wgsl`'s fragment), linear: soot, the scorch that
// spreads as the wear rises, and the pitting finer than a face.
fn battle_worn(colour: vec3<f32>, section: u32, hull: vec3<f32>) -> vec3<f32> {
    if section >= 8u {
        return colour;
    }
    let wear = draw.wear[section / 4u][section % 4u];
    if wear <= 0.0 {
        return colour;
    }
    let bays = worn(colour, wear, scorch_at(hull)) * (1.0 - 0.3 * wear * wear_noise(hull * 9.0));
    return mix(bays, colour, frame.extra.y);
}

// **The damage's detail** (the owner's request, 2026-09-26, over the bay's
// wear alone): where the charring runs deepest on a badly hurt section the
// plating is torn open on the Mech's insides, a dark frame crossed by
// cables; its torn edge is bare steel; the plating round it is buckled; and
// near the worst the insides glow with embers. All of it fixed to the hull
// as the scorch is, and none of it in the bay.
const HOLE: vec2<f32> = vec2<f32>(0.60, 0.63);
const RIM: vec2<f32> = vec2<f32>(0.55, 0.58);
const OPEN: vec2<f32> = vec2<f32>(0.6, 0.9);
const BUCKLE: f32 = 6.0;
const STEEL: vec3<f32> = vec3<f32>(0.42, 0.42, 0.44);
const CAVITY: vec3<f32> = vec3<f32>(0.035, 0.034, 0.033);
const EMBER: vec3<f32> = vec3<f32>(1.8, 0.5, 0.08);

struct Damage {
    wear: f32,
    // Torn through, and the torn edge round it, 0 to 1.
    hole: f32,
    rim: f32,
}

fn damage_at(section: u32, hull: vec3<f32>) -> Damage {
    var d: Damage;
    if section >= 8u || frame.extra.z <= 0.0 {
        return d;
    }
    d.wear = draw.wear[section / 4u][section % 4u];
    if d.wear <= 0.0 {
        return d;
    }
    // How far the wear has passed the scorch here, broken up by a finer field
    // so a tear has a ragged edge.
    let depth = d.wear * 1.05 - scorch_at(hull) - 0.3 * wear_noise(hull * 4.0 + vec3(3.1, 0.7, 5.3));
    let open = smoothstep(OPEN.x, OPEN.y, d.wear);
    d.hole = open * smoothstep(HOLE.x, HOLE.y, depth);
    d.rim = open * smoothstep(RIM.x, RIM.y, depth) - d.hole;
    return d;
}

// The insides a tear shows: a dark frame, and bundles of cables across it,
// most black or grey, a few red, yellow or blue, each rounded by its own
// shading.
fn insides(hull: vec3<f32>) -> vec3<f32> {
    let bundle = smoothstep(0.35, 0.55, wear_noise(hull * 2.0 + vec3(9.1, 2.2, 4.4)));
    let across = (hull.x * 0.6 + hull.y * 0.8) * 34.0 + wear_noise(hull * 3.0) * 5.0;
    let strand = floor(across);
    let t = fract(across);
    let pick = wear_hash(vec3(strand, 1.7, 3.1));
    var cable = vec3<f32>(0.015, 0.015, 0.015);
    if pick < 0.12 {
        cable = vec3<f32>(0.22, 0.03, 0.02);
    } else if pick < 0.22 {
        cable = vec3<f32>(0.26, 0.19, 0.03);
    } else if pick < 0.3 {
        cable = vec3<f32>(0.03, 0.05, 0.17);
    } else if pick < 0.5 {
        cable = vec3<f32>(0.06, 0.06, 0.06);
    }
    let round = sin(t * 3.14159265);
    let on = bundle * smoothstep(0.05, 0.2, round);
    return mix(CAVITY, cable * (0.35 + 0.65 * round), on);
}

// The embers in a tear near the worst, unlit and flickering with the clock.
fn embers(d: Damage, hull: vec3<f32>) -> vec3<f32> {
    let hot = d.hole * smoothstep(0.9, 1.0, d.wear) * frame.extra.z;
    if hot <= 0.0 {
        return vec3<f32>(0.0);
    }
    // Pinpoints in the torn insides, not the whole tear.
    let t = draw.hull.w;
    let glow = smoothstep(0.72, 0.9, wear_noise(hull * 11.0 + vec3(0.0, -t * 0.6, t * 0.25)));
    let flicker = 0.7 + 0.3 * sin(t * 13.0 + hull.x * 40.0);
    return EMBER * 0.6 * glow * flicker * hot;
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// `camo_preview.py`'s `cut`: 0 below `at`, 1 above, over a soft EDGE.
fn cut(x: f32, at: f32) -> f32 {
    return clamp((x - (at - EDGE / 2.0)) / EDGE, 0.0, 1.0);
}

fn ramp(x: f32, lo: f32, hi: f32) -> f32 {
    return clamp((x - lo) / (hi - lo), 0.0, 1.0);
}

// The scheme's colour at a texel, from camo.png's fields: the plate's
// patchwork, the tiger stripes, the blotches.
fn paint_of(fields: vec4<f32>) -> vec3<f32> {
    let count = u32(draw.scheme.x);
    var paint = draw.base[0].rgb;
    for (var i = 1u; i < count; i += 1u) {
        paint = mix(paint, draw.base[i].rgb, cut(fields.x, f32(i) / f32(count)));
    }
    if draw.scheme.y > 0.5 {
        paint = mix(paint, draw.stripes[0].rgb, cut(fields.y, draw.cuts.x));
        paint = mix(paint, draw.stripes[1].rgb, cut(fields.y, draw.cuts.y));
    }
    if draw.scheme.z > 0.5 {
        paint = mix(paint, draw.blotches[0].rgb, cut(fields.z, draw.cuts.z));
        paint = mix(paint, draw.blotches[1].rgb, cut(fields.w, draw.cuts.w));
        if draw.scheme.z > 1.5 {
            paint = mix(paint, draw.blotches[2].rgb, cut(fields.z, draw.scheme.w));
        }
    }
    return paint;
}

// One digit's glyph, `compose`'s `glyph`: the strip at the digit's own cell,
// clipped outside the strip as the reference's `CLIP` extension is.
fn glyph(digit: f32, x2: f32, start: f32, v: f32) -> vec4<f32> {
    let u = (digit + x2 - start) / DIGITS;
    if u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0 {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(digits, maps, vec2<f32>(u, v), 0.0);
}

// **The livery**, `crate::remake::compose` per fragment: the scheme tints the
// paint, then the unit number, then the insignia, both under the paint mask.
// Linear in, linear out. The slot maps are sampled here as the atlas is; the
// digit strip and the insignia at their own resolution.
fn livery(
    albedo: vec3<f32>,
    mask: f32,
    fields: vec4<f32>,
    number_slot: vec4<f32>,
    insignia_slot: vec4<f32>,
) -> vec3<f32> {
    let paint = paint_of(fields);
    var c = albedo * (vec3<f32>(1.0) + (paint / PAINT - vec3<f32>(1.0)) * mask);
    let shade = min(albedo.g / PAINT, 1.3);
    if draw.marks.z > 0.5 && number_slot.b > 0.5 {
        let x2 = min(number_slot.r, 0.9999) * 2.0;
        let second = floor(x2);
        let g0 = glyph(draw.marks.x, x2, 0.0, number_slot.g);
        let g1 = glyph(draw.marks.y, x2, 1.0, number_slot.g);
        let fill_t = mix(g0.r, g1.r, second) * mask;
        let edge_t = mix(g0.g, g1.g, second) * mask;
        c = mix(c, NUMBER_EDGE * shade, edge_t);
        c = mix(c, NUMBER_FILL * shade, fill_t);
    }
    if draw.marks.w > 0.5 && insignia_slot.b > 0.5 {
        let u = 0.5 + (insignia_slot.r - 0.5) * draw.fit.x;
        // Blender's `v` runs up, the image's rows down.
        let v = 0.5 + (insignia_slot.g - 0.5) * draw.fit.y;
        var ink = vec4<f32>(0.0);
        if u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 {
            ink = textureSampleLevel(insignia, maps, vec2<f32>(u, 1.0 - v), 0.0);
        }
        var rgb = ink.rgb;
        if ink.a > 0.0 {
            rgb = rgb / ink.a;
        }
        let on = mask * ink.a * (1.0 - cut(insignia_slot.a, INSIGNIA_WEAR));
        let inked = rgb * shade;
        let drawn = inked + (c - inked) * INSIGNIA_FADE;
        c = mix(c, drawn, on);
    }
    return c;
}

// The recovered law's directional term, `|−n · L|`, or clamped at the
// terminator: the trial the owner is judging (ADR 0043, step 4).
fn facing(cosine: f32) -> f32 {
    return select(max(cosine, 0.0), abs(cosine), frame.law.y > 0.5);
}

// **A point light's reach** at `d` from it (2026-10-12): the original's box,
// one inside it and none outside, while the packed radius `w` is positive
// (`raster::PointLight::packed_radius`); the owner's falloff while it is
// negative, `(1 - (d / r)^2)^2` and none past `r` (`raster::falloff_weight`).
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

// `raster::intensity_channels` at this fragment: the ambient, the
// directional term, and each point light's box and cosine, clamped per
// channel. The ambient is taken down by the bake's occlusion.
fn intensity(n: vec3<f32>, p: vec3<f32>, occlusion: f32) -> vec3<f32> {
    let ambient = frame.light.w;
    let lambert = facing(dot(-n, frame.light.xyz));
    var fixed = vec3<f32>(ambient * occlusion + (1.0 - ambient) * lambert * frame.law.x);
    if frame.authored[0].w > 0.5 { fixed = authored_fixed(n, p, occlusion); }
    // N18: the key light's share taken away where the map hides it.
    if shadow_lit < 1.0 {
        fixed = max(fixed - key_share(n) * (1.0 - shadow_lit), vec3<f32>(0.0));
    }
    var dynamic = vec3<f32>(0.0);
    let count = min(u32(frame.law.w), MAX_LIGHTS);
    for (var i = 0u; i < count; i += 1u) {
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
        // One-sided under either look (Q10 of the wave 4 review): the
        // stage's point lights, and both builds', light only the side that
        // faces them; the recovered law's `abs` is the stand-in key's.
        if place.w < 0.0 {
            dynamic += frame.lights[i * 2u + 1u].rgb * max(dot(n, d) / reach, 0.0) * weight
                * blast_lit(frame.shadow, place.xyz, p, n);
        } else {
            dynamic += frame.lights[i * 2u + 1u].rgb * max(dot(n, d) / reach, 0.0);
        }
    }
    // **The street lamps** the Mech stands under (the city uplift).
    dynamic += searchlight(frame.shadow, p, n);
    dynamic += lamp_light(n, p);
    return clamp(vec3<f32>(fixed) + dynamic, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The sun's highlight off the paint: GGX from the bake's roughness and metal,
// under the directional share of the light. The trial's second half.
fn highlight(n: vec3<f32>, p: vec3<f32>, base: vec3<f32>, orm: vec3<f32>) -> vec3<f32> {
    let view = normalize(-p);
    let light = -frame.light.xyz;
    let h = normalize(view + light);
    let nv = max(dot(n, view), 0.001);
    let nl = max(dot(n, light), 0.0);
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
    if frame.authored[0].w > 0.5 { return specular * nl * frame.authored[2].rgb * frame.law.z; }
    return specular * nl * (1.0 - frame.light.w) * frame.law.x * frame.law.z;
}

// **The windscreen**: coated glass reflecting the mission's sky, as
// `camo_preview.py`'s `glass_material` builds it, with the world's `y` for
// Blender's `z`. Unlit, as a reflection is. Linear.
fn glass(n: vec3<f32>, p: vec3<f32>, rest_y: f32) -> vec3<f32> {
    let toward = normalize(p);
    let r = reflect(toward, n);
    var sheet_colour = frame.sheet.rgb;
    if frame.sheet.w > 0.5 {
        let up = max(r.y, 0.05);
        // The sheet as a layer overhead, drifting with the sky channel's
        // scroll and turning with the camera as the archive's canopies do.
        let s = sin(frame.drift.z);
        let c = cos(frame.drift.z);
        let layer = vec2<f32>(r.x * c - r.z * s, r.x * s + r.z * c) / up * SHEET_SCALE;
        sheet_colour = textureSampleLevel(sheet, wrap, layer + vec2<f32>(0.5) + frame.drift.xy, 0.0).rgb;
    }
    let sky = frame.sky.rgb;
    let haze = ramp(r.y, 0.0, HAZE);
    let below = ramp(-r.y, 0.0, 0.02);
    let far = 1.0 - ramp(-r.y, 0.0, GROUND_HAZE);
    let sunlit = mix(1.0, GROUND_SUNLIT, ramp(r.y, GROUND_TURN.x, GROUND_TURN.y));
    let near_horizon = 1.0 - ramp(abs(r.y), 0.0, HORIZON.y);
    let band = near_horizon * near_horizon * HORIZON.x;
    let up_share = ramp(r.y, COAT_BLEND.x, COAT_BLEND.y);
    let brow = mix(1.0, BROW.x, 1.0 - ramp(draw.fit.z - rest_y, 0.0, BROW.y * draw.fit.w));
    let cosine = max(dot(n, -toward), 0.0);
    let fresnel = GLASS_F0 + (1.0 - GLASS_F0) * pow(1.0 - cosine, 5.0);
    let sun = -frame.light.xyz;
    var glint = pow(max(dot(r, sun), 0.0), GLINT.x) * fresnel * GLINT.y * frame.drift.w;
    // N18: no sun's glint off glass the map shadows.
    if shadow_lit < 1.0 {
        glint *= shadow_lit;
    }
    let sky_c = mix(sky, sheet_colour, haze);
    let seen_ground = mix(sunlit * frame.ground.rgb, sky, far * far);
    let sharp = mix(sky_c, seen_ground, below) * SKY_RADIANCE + band * frame.horizon.rgb * SKY_RADIANCE;
    let sky_mean = (0.5 * sky + 0.5 * frame.sheet.rgb) * SKY_RADIANCE;
    let blur = mix(frame.ground.rgb * SKY_RADIANCE, sky_mean, up_share);
    let plain = (sharp + blur * (GLASS_COAT / GLASS_F0)) * brow * frame.drift.w;
    // **A coating keeps some of its brightness** (the owner's note,
    // 2026-09-26: gold and emerald read nearly black under a blue sky, which
    // they filter away): part of the light it takes against the clear
    // coating's is given back, its hue kept. Clear itself is unchanged.
    let tinted = plain * draw.tint.rgb;
    let clear = dot(plain * CLEAR_TINT, LUMA);
    let own = dot(tinted, LUMA);
    var given = 1.0;
    if own > 0.000001 {
        given = clamp(mix(1.0, clear / own, frame.extra.x), 1.0, 4.0);
    }
    // **A shaded coating darkens it again** (`visors.json`'s `shade`, the
    // tint's w; 1 for every coating but `dark`, the Atlas's default, the
    // owner's word 2026-12-06): the reflection kept at that share.
    let reflection = tinted * given * draw.tint.a;
    return GLASS_BODY + (reflection - GLASS_BODY) * fresnel + vec3<f32>(glint * brow);
}

// **The Enhanced ramp on the line's visibility `t`** (N11,
// `mercs_render::raster::FogCurve`): `fog.w` is the curve's index (0 the
// original's line, returned as computed; 1 a smoothstep; 2 an ease-out).
fn fog_ramped(t: f32) -> f32 {
    if frame.fog.w < 0.5 {
        return t;
    }
    let x = 1.0 - t;
    if frame.fog.w < 1.5 {
        return 1.0 - x * x * (3.0 - 2.0 * x);
    }
    return 1.0 - x * (2.0 - x);
}

// The fog law the device evaluates per fragment, `shade` in `device.wgsl`,
// and the mist's layer of fog (ADR 0207) for the fragment `about` the eye.
fn fogged(colour: vec3<f32>, depth: f32, about: vec3<f32>) -> vec3<f32> {
    if frame.fog.z < 0.5 {
        return colour;
    }
    var t = 1.0;
    if frame.fog.x > 0.0 {
        t = fog_ramped(clamp(1.0 - min(depth / frame.fog.x, 1.0), 0.0, 1.0));
    }
    let fraction = clamp(1.0 - t * frame.fog.y, 0.0, 1.0);
    // The mist's layer, nearer the eye than the depth fog's colour, toward
    // its own.
    let share = fog_layer_share(frame.fog_layer, about);
    // Under the world's linear light (F4) the fog blends in linear light too.
    if frame.extra.w > 0.5 {
        var linear = mix(srgb_decode(colour), srgb_decode(frame.fog_colour.rgb), fraction);
        if share > 0.0 {
            linear = mix(linear, fog_layer_mist_linear(frame.fog_layer, about), share);
        }
        return srgb_encode(linear);
    }
    var fogged = mix(colour, frame.fog_colour.rgb, fraction);
    if share > 0.0 {
        fogged = mix(fogged, fog_layer_mist(frame.fog_layer, about), share);
    }
    return fogged;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    // Every map sampled here, in uniform control flow.
    let albedo = textureSample(albedo_map, maps, in.uv).rgb;
    let encoded = textureSample(normal_map, maps, in.uv).xyz * 2.0 - vec3<f32>(1.0);
    let orm = textureSample(orm_map, maps, in.uv).rgb;
    let mask = textureSample(paint_map, maps, in.uv).r;
    let fields = textureSample(camo_map, maps, in.uv);
    let number_slot = textureSample(number_map, maps, in.uv);
    let insignia_slot = textureSample(insignia_map, maps, in.uv);
    let geometry = normalize(in.normal);
    // **The key light's visibility here** (N18), which `intensity`, the
    // highlight and the glass's glint take the key's share away by; left at
    // 1, and the map not read, where this view has no shadows.
    if frame.shadow.params.x > 0.5 {
        shadow_lit = shadow_visibility(frame.shadow, in.position, geometry);
    }
    // The tangent frame from the derivatives, as `shell_world.wgsl` builds
    // it; the package's texture `v` is flipped against Blender's tangents.
    let dx = dpdx(in.position);
    let dy = dpdy(in.position);
    let du = dpdx(in.uv);
    let dv = dpdy(in.uv);
    let determinant = du.x * dv.y - du.y * dv.x;
    var n = geometry;
    if abs(determinant) > 0.00000001 && in.glass == 0u {
        let tangent = normalize((dx * dv.y - dy * du.y) / determinant);
        let bitangent = normalize((dy * du.x - dx * dv.x) / determinant);
        n = normalize(tangent * encoded.x - bitangent * encoded.y + geometry * encoded.z);
    }
    // **Buckled plating**: a crumpled height over a hurt section, turned into
    // the normal by its screen derivatives (Mikkelsen's unparametrised bump),
    // taken here in uniform control flow.
    let damage = damage_at(in.section, in.hull);
    let crumple = 1.0 - abs(2.0 * wear_noise(in.hull * 3.0 + vec3(1.3, 4.1, 2.9)) - 1.0);
    let bump = BUCKLE * damage.wear * damage.wear * crumple * frame.extra.z;
    let db_x = dpdx(bump);
    let db_y = dpdy(bump);
    if damage.wear > 0.0 && in.glass == 0u {
        let r1 = cross(dy, n);
        let r2 = cross(n, dx);
        let det = dot(dx, r1);
        let gradient = sign(det) * (db_x * r1 + db_y * r2);
        let bent = abs(det) * n - gradient;
        if dot(bent, bent) > 0.0 {
            n = normalize(bent);
        }
    }
    var colour: vec3<f32>;
    if in.glass != 0u {
        colour = srgb_encode(glass(geometry, in.position, in.rest_y));
    } else {
        var dressed = livery(albedo, mask, fields, number_slot, insignia_slot);
        // Torn open: the insides, and bare steel at the torn edge.
        dressed = mix(dressed, insides(in.hull), damage.hole);
        dressed = mix(dressed, STEEL, damage.rim);
        let surface = mix(orm, vec3<f32>(orm.r, 0.3, 1.0), damage.rim);
        // **The mission's own modulation**: the texel's bytes times the
        // light, as every archive face is drawn, so a remade Mech sits in the
        // mission's palette; the highlight is added in linear on top. Under
        // the world's linear light (`MERCS_LIGHT_SPACE=linear`, F4) the
        // light multiplies the linear albedo instead, as it does the world's.
        let light = intensity(n, in.position, surface.r);
        if frame.extra.w > 0.5 {
            colour = srgb_encode(dressed * light);
        } else {
            colour = srgb_encode(dressed) * light;
        }
        if frame.law.z > 0.0 {
            var shine = highlight(n, in.position, dressed, surface);
            if shadow_lit < 1.0 {
                shine *= shadow_lit;
            }
            colour = srgb_encode(srgb_decode(colour) + shine);
        }
    }
    let lit = srgb_decode(colour);
    // The torn plating keeps its own look under the soot, a little darkened.
    let worn_colour = mix(battle_worn(lit, in.section, in.hull), lit * 0.75, damage.hole + damage.rim);
    colour = srgb_encode(worn_colour + embers(damage, in.hull));
    return vec4<f32>(fogged(colour, in.depth, in.position), 1.0);
}

// **The livery alone, in the atlas's own space**: one fragment a texel, each
// map read at that texel as `crate::remake::compose` reads it, so the two can
// be held equal texel for texel (`remake_mission`'s test). Not drawn in a
// mission.
struct Atlas {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vs_atlas(@builtin(vertex_index) index: u32) -> Atlas {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Atlas;
    out.clip = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

@fragment
fn fs_atlas(in: Atlas) -> @location(0) vec4<f32> {
    let at = vec2<i32>(floor(in.clip.xy));
    let dressed = livery(
        textureLoad(albedo_map, at, 0).rgb,
        textureLoad(paint_map, at, 0).r,
        textureLoad(camo_map, at, 0),
        textureLoad(number_map, at, 0),
        textureLoad(insignia_map, at, 0),
    );
    return vec4<f32>(srgb_encode(dressed), 1.0);
}

// **Sparks and flames off a hurt section** (the owner's request,
// 2026-09-26): presentation only, and stateless: each anchor on a section's
// surface throws PARTICLES particles a cycle, each placed by the clock and
// its own seed alone, so nothing is stepped and nothing reaches the
// simulation. Sparks from a section past SPARKS_AT, in bursts; flames past
// FLAMES_AT, licking upward. Carried by the anchor's part, so they ride the
// Mech as it walks and falls, and left out with a part that is.
// Blended additively, tested against the world's depth, not written to it.
const PARTICLES: u32 = 12u;
const FLAME_COUNT: u32 = 6u;
const SMOKE_COUNT: u32 = 3u;
const SPARKS_AT: f32 = 0.4;
const FLAMES_AT: f32 = 0.7;

struct Anchor {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // The part's slot, and its section from SECTION_SHIFT.
    @location(2) part: u32,
    @location(3) seed: f32,
}

struct Particle {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    // Premultiplied: a flame or a spark adds its light with no cover, the
    // smoke covers what is behind it.
    @location(1) colour: vec4<f32>,
    // 0 a flame, 1 smoke, 2 a spark: the shape it is drawn in.
    @location(2) @interpolate(flat) kind: u32,
}

fn seeded(x: f32) -> f32 {
    return fract(sin(x * 91.3458) * 47453.5453);
}

@vertex
fn vs_effect(@builtin(vertex_index) index: u32, anchor: Anchor) -> Particle {
    var out: Particle;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let section = (anchor.part >> SECTION_SHIFT) & 0xFFu;
    let at = (anchor.part & PART_MASK) * 3u;
    let r0 = draw.parts[at];
    let r1 = draw.parts[at + 1u];
    let r2 = draw.parts[at + 2u];
    if section >= 8u || frame.extra.z <= 0.0 || dot(r0.xyz, r0.xyz) < 0.000001 {
        return out;
    }
    let wear = draw.wear[section / 4u][section % 4u];
    let which = index / 6u;
    var kind = 2u;
    if which < FLAME_COUNT {
        kind = 0u;
    } else if which < FLAME_COUNT + SMOKE_COUNT {
        kind = 1u;
    }
    let strength = select(smoothstep(FLAMES_AT, FLAMES_AT + 0.2, wear), smoothstep(SPARKS_AT, SPARKS_AT + 0.2, wear), kind == 2u);
    if strength <= 0.0 {
        return out;
    }
    let base = vec3<f32>(dot(r0.xyz, anchor.position) + r0.w, dot(r1.xyz, anchor.position) + r1.w, dot(r2.xyz, anchor.position) + r2.w);
    let normal = normalize(vec3<f32>(dot(r0.xyz, anchor.normal), dot(r1.xyz, anchor.normal), dot(r2.xyz, anchor.normal)));
    let tall = draw.fit.w;
    let seed = anchor.seed * 17.0 + f32(which) * 1.618;
    let clock = draw.hull.w;
    var place = base;
    var size = 0.0;
    var stretch = 1.0;
    var colour = vec4<f32>(0.0);
    if kind == 0u {
        // A tongue of flame: born at the surface, licking up, thinning out.
        let period = 0.45 + 0.35 * seeded(seed);
        let t = fract(clock / period + seeded(seed + 1.0));
        let sway = vec3<f32>(sin(clock * 5.1 + seed), 0.0, cos(clock * 4.3 + seed)) * tall * 0.006;
        let spread = (vec3<f32>(seeded(seed + 3.0), 0.0, seeded(seed + 4.0)) - vec3<f32>(0.5, 0.0, 0.5)) * tall * 0.025;
        place = base + normal * tall * 0.008 + spread + vec3<f32>(0.0, tall * 0.06 * t, 0.0) + sway * t;
        size = tall * mix(0.018, 0.006, t) * (0.7 + 0.6 * seeded(seed + 2.0));
        stretch = 1.9;
        let heat = mix(vec3<f32>(1.0, 0.62, 0.16), vec3<f32>(0.75, 0.12, 0.02), smoothstep(0.1, 0.9, t));
        colour = vec4<f32>(heat * pow(sin(3.14159265 * t), 0.6) * 0.85, 0.0);
    } else if kind == 1u {
        // Smoke off the flames: dark, rising slower, spreading as it goes.
        let period = 2.2 + 1.2 * seeded(seed);
        let t = fract(clock / period + seeded(seed + 1.0));
        let drift = vec3<f32>(0.6, 0.0, 0.3) * tall * 0.08 * t;
        place = base + normal * tall * 0.01 + vec3<f32>(0.0, tall * (0.05 + 0.3 * t), 0.0) + drift;
        size = tall * mix(0.03, 0.1, t);
        let cover = 0.6 * sin(3.14159265 * t) * (1.0 - t * 0.4);
        colour = vec4<f32>(vec3<f32>(0.035, 0.032, 0.03) * cover, cover);
    } else {
        let period = 1.1 + 0.8 * seeded(seed);
        let cycle = floor(clock / period + seeded(seed + 1.0));
        // Only some cycles throw: sparks come in bursts.
        if seeded(cycle + seed) > 0.45 {
            return out;
        }
        let t = fract(clock / period + seeded(seed + 1.0)) * period / 0.6;
        if t >= 1.0 {
            return out;
        }
        let spread = vec3<f32>(seeded(seed + cycle * 3.0) - 0.5, seeded(seed + cycle * 5.0), seeded(seed + cycle * 7.0) - 0.5);
        let velocity = normalize(normal + spread * 1.4) * tall * 0.9;
        let seconds = t * 0.6;
        place = base + velocity * seconds - vec3<f32>(0.0, tall * 1.6 * seconds * seconds, 0.0);
        size = tall * 0.003;
        colour = vec4<f32>(vec3<f32>(3.0, 2.0, 0.8) * (1.0 - t), 0.0);
    }
    // A billboard, sized in clip space: each of the first two rows of the
    // projection times the view's rotation has its focal length as its length.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[index % 6u];
    let m = frame.view_projection;
    let focal = vec2<f32>(length(vec3<f32>(m[0][0], m[1][0], m[2][0])), length(vec3<f32>(m[0][1], m[1][1], m[2][1])));
    var clip = m * vec4<f32>(place, 1.0);
    clip = vec4<f32>(clip.xy + corner * vec2<f32>(1.0, stretch) * size * focal, clip.zw);
    out.clip = clip;
    out.corner = corner;
    // What the fog leaves of it, as an additive light fades into the fog.
    var visible = 1.0;
    if frame.fog.z > 0.5 {
        var f = 1.0;
        if frame.fog.x > 0.0 {
            f = fog_ramped(clamp(1.0 - min(clip.w / frame.fog.x, 1.0), 0.0, 1.0));
        }
        visible = 1.0 - clamp(1.0 - f * frame.fog.y, 0.0, 1.0);
        // And what the mist's layer of fog leaves (ADR 0207).
        visible *= 1.0 - fog_layer_share(frame.fog_layer, place);
    }
    out.colour = colour * strength * visible;
    out.kind = kind;
    return out;
}

@fragment
fn fs_effect(in: Particle) -> @location(0) vec4<f32> {
    var r = length(in.corner);
    if in.kind == 0u {
        // A flame's tongue: round below, pointed above.
        let c = in.corner;
        r = length(vec2<f32>(c.x * (1.0 + 0.8 * max(c.y, 0.0)), c.y));
    }
    let soft = 1.0 - smoothstep(0.15, 1.0, r);
    let a = soft * soft;
    if in.kind == 1u {
        // Smoke covers: its colour is premultiplied by its cover already.
        return vec4<f32>(srgb_encode(in.colour.rgb * a / max(in.colour.a, 0.0001)) * in.colour.a * a, in.colour.a * a);
    }
    return vec4<f32>(srgb_encode(in.colour.rgb * a), 0.0);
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

// **The key light's share of the fixed light** `intensity` sums (N18): the
// first authored light's, or the stand-in's directional term, which the
// shadow map hides.
fn key_share(n: vec3<f32>) -> vec3<f32> {
    if frame.authored[0].w > 0.5 {
        let source = frame.authored[1];
        if source.w > 0.5 {
            return vec3<f32>(0.0);
        }
        return frame.authored[2].rgb * max(dot(n, -source.xyz), 0.0);
    }
    return vec3<f32>((1.0 - frame.light.w) * facing(dot(-n, frame.light.xyz)) * frame.law.x);
}
