// **The ground relief drawn** (stream G, G4; `terrain.rs`): the terrain
// hook's tiles in the floor quad's own look. A cell the relief leaves flat
// is drawn as the floor was, its image at the floor's texel scale under the
// floor's own light; a raised cell takes the same image, lit by its own
// triangle's plane as the stage lights a face, plus the point lights' share
// of the floor's light. Under the Enhanced look's `enhanced` variant the
// images' materials (F4's slots, T4's remade ground) are drawn instead, the
// map's rock blended in on the steep.
//
// **One triangle a vertex's three**: the draw is not indexed but
// instanced, a tile an instance; vertex `t` of a tile reads its index from
// the tile's index list (bound as storage) at the list's start plus `t`,
// and finds its triangle's other two corners at `t - t % 3`, so each
// corner computes the triangle's own plane. The double-braced holes are filled from
// `mercs_render`'s definitions before compiling, and one of the image
// variants is kept, as for `world.wgsl`.

const SIDE: u32 = 17u;
const VERTICES: u32 = 289u;
const DEVICE_DEPTH_STEP: f32 = {{DEVICE_DEPTH_STEP}};
const MODULATION_SHIFT: u32 = {{MODULATION_SHIFT}};

struct Frame {
    // The projection about the eye, into the viewport's depth range.
    clip: mat4x4<f32>,
    // xyz: the light's direction, normalised; w: the ambient term.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: the directional term; y: the depth offset in steps; z: 1 when the
    // pass is fogged; w: the debug view's contour interval (unread here).
    terms: vec4<f32>,
    // x: the fog's complete distance (<= 0: the byte's law); y: its scale;
    // z: its ramp (N11, `fog_fraction`).
    fog: vec4<f32>,
    // rgb: the fog colour.
    fog_colour: vec4<f32>,
    // xyz: the eye less the anchor.
    eye: vec4<f32>,
    // xy: the texels at the anchor; z: one over the repeat span; w: 1 when
    // the floor's image is bound.
    texels: vec4<f32>,
    // rgb: the floor quad's light this frame; w: half the floor's side.
    floor_light: vec4<f32>,
    // rgb: the point lights' share of it.
    dynamic: vec4<f32>,
    // xy: the floor's centre less the eye; zw: the slopes the steep
    // material fades in over, as `1 - n.y`.
    square: vec4<f32>,
    // rgb: the floor's albedo, 0 to 255, where no image bound; w: 1 when a steep
    // material is bound.
    albedo: vec4<f32>,
    slope_origin: vec4<f32>,
    // N12's material blend, as `world.wgsl`'s: xy the eye on the blend's
    // mask, zw its phase in the second material's repeat.
    blend_origin: vec4<f32>,
    // The craters (ADR 0125, `craters.wgsl`): xy the grid's origin less the
    // anchor, z a cell's side, w 1 when the craters' words are bound and
    // hold any.
    craters: vec4<f32>,
    // Their bake (ADR 0125's "Cost", `crater_bake.wgsl`): xy its window's
    // base less the grid's origin (x below 0 for none), zw its turn.
    crater_bake: vec4<f32>,
    // **The foliage's place** (ADR 0209): `plant_shade.xy` the eye's world
    // x and z modulo its window; `plant_keep.xy` the same modulo the
    // moisture's wrap; `plant_near.w` 1 where the map takes its ground
    // layer. The rest are spare: they were the carpet's baked shadows'
    // (ADR 0206 section 7, removed with the carpet), whose names stay.
    plant_shade: vec4<f32>,
    plant_keep: vec4<f32>,
    plant_near: vec4<f32>,
    // The modern shadows' terms for this view (N18,
    // `shadow_receive.wgsl`); a count of none outside the Enhanced views.
    shadow: ShadowTerms,
    // Under the owner's falloff, the point lights by the pixel, `dynamic.w`
    // of them: xyz about the eye, w the radius; then rgb the colour.
    lights: array<vec4<f32>, 64>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

// **The falloff lights' share at a pixel** (2026-10-12): each light's colour
// by the cosine where it is positive, one-sided as the stage's and both
// builds' (Q10 of the wave 4 review), by `(1 - (d / r)^2)^2` and none past
// `r` (`raster::falloff_weight`). None under the box, where the floor's one
// share stands for them.
//
// **Only the lights `marked` for the fragment's tile** (ADR 0147,
// `light_cull.rs`): the CPU marks every light whose reach meets the tile's
// box, widened along the ground by `LIGHT_CULL_ALONG` for the craters'
// parallax; a fragment the craters moved farther than that takes every
// light (`cratered`). A light left out is one the loop below would have skipped at
// every fragment of the tile, and the marked ones are taken in the same
// order, so the sum is the same.
const LIGHT_CULL_ALONG: f32 = {{LIGHT_CULL_ALONG}};
fn ground_point_lights(n: vec3<f32>, p: vec3<f32>, marked: u32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = min(u32(frame.dynamic.w), 32u);
    var left = marked;
    if count < 32u {
        left &= (1u << count) - 1u;
    }
    while left != 0u {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let light = frame.lights[2u * i];
        let d = light.xyz - p;
        let q = dot(d, d) / (light.w * light.w);
        let length_d = length(d);
        if q >= 1.0 || length_d <= 0.0001 {
            continue;
        }
        let k = 1.0 - q;
        // The strongest blast's light, where its cube hides the ground.
        sum += frame.lights[2u * i + 1u].rgb * max(dot(n, d) / length_d, 0.0) * k * k
            * blast_lit(frame.shadow, light.xyz, p, n);
    }
    return sum;
}

struct Draw {
    // xyz: vertex (0, 0) less the anchor, whole units; w: the vertex spacing.
    origin: vec4<f32>,
    // x: where the tile's index list starts; y: how long it is (whole
    // numbers); each triangle says whether it is raised. z, w: the point
    // lights that reach the tile (ADR 0147), the mask's low and high 16
    // bits as whole numbers.
    colour: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> draws: array<Draw>;
@group(0) @binding(2) var<storage, read> heights: array<f32>;
@group(0) @binding(3) var<storage, read> indices: array<u32>;
// The ground's slope at each vertex, `xy`; the cliffs' share's alone, two
// halves in `z` (R9, recipe 6; zero elsewhere); and the riverbed's share of
// the ground, `w` (item 11, recipe 7; zero elsewhere). Read as words, each
// float's bits (`terrain_tiles::pack_halves`): a packed word may be a
// subnormal float, which a float load may flush.
@group(0) @binding(4) var<storage, read> slopes: array<vec4<u32>>;
{{CRATERS}}
// **The craters' bake** (ADR 0125's "Cost", `crater_bake.wgsl`): the
// field about the eye, `a` and `b` filtered, `c` by the texel.
@group(0) @binding(6) var crater_bake_a: texture_2d<f32>;
@group(0) @binding(7) var crater_bake_b: texture_2d<f32>;
@group(0) @binding(8) var crater_bake_c: texture_2d<u32>;
@group(0) @binding(9) var crater_bake_sampler: sampler;
const CRATER_BAKE_WINDOW: f32 = {{CRATER_BAKE_WINDOW}};
const CRATER_BAKE_SIDE: f32 = {{CRATER_BAKE_SIDE}};
// **The foliage's window on the ground** (ADR 0209): about the eye, held
// as a torus, a texel's four bytes the cover field, how bare and how
// charred the cover's wear has left the ground, and a spare. (It was the
// carpet's baked shadows', ADR 0206 section 7, and keeps their names.)
@group(0) @binding(10) var plant_shade_map: texture_2d<f32>;
@group(0) @binding(11) var plant_shade_sampler: sampler;
const PLANT_SHADE_WINDOW: f32 = {{PLANT_SHADE_WINDOW}};

// **The foliage's ground layer** (ADR 0209 section 1): compiled in only
// under its lever; the bare earth's colour over the ground's brightness and
// its share, the cover's colour over the ground's under the plants and past
// them, and the distances between.
const FOLIAGE_GROUND: bool = {{FOLIAGE_GROUND}};
const FOLIAGE_EARTH: vec4<f32> = vec4<f32>({{FOLIAGE_EARTH}});
const FOLIAGE_UNDER: vec3<f32> = vec3<f32>({{FOLIAGE_UNDER}});
const FOLIAGE_CANOPY: vec3<f32> = vec3<f32>({{FOLIAGE_CANOPY}});
const FOLIAGE_FAR: vec2<f32> = vec2<f32>({{FOLIAGE_FAR}});
// **Its cover field** (`mercs_dressing::foliage`): the field's table, held
// in the plants' bake's window (the foliage bakes nothing, and its field
// wraps where the window does), read once at `p` about the eye; 0 bare
// earth, 1 covered. The table's levels soften the field with distance, and
// the edge is no sharper than the pixel: wider by its footprint over the
// clump octave's cell.
const FOLIAGE_GAIN: f32 = {{FOLIAGE_GAIN}};
// **The moisture** (`mercs_dressing::foliage::moisture`), 0 dry to 1 lush:
// the same four sines, from the eye's place modulo their wrap
// (`frame.plant_keep.xy`), at `p` about the eye. Where the cover begins in
// the field moves with it by `FOLIAGE_SPAN` either way, and the dry parts'
// far cover is `FOLIAGE_DRY` of the ground's brightness.
const FOLIAGE_SPAN: f32 = {{FOLIAGE_SPAN}};
const FOLIAGE_DRY: vec3<f32> = vec3<f32>({{FOLIAGE_DRY}});
fn foliage_moisture(p: vec3<f32>) -> f32 {
    let q = p.xz + frame.plant_keep.xy;
    let sum = {{FOLIAGE_WAVES}};
    return smoothstep(-{{FOLIAGE_MOISTURE_EDGE}}, {{FOLIAGE_MOISTURE_EDGE}}, sum);
}
// **What the cover has been through** (ADR 0209 sections 10 to 12,
// `mercs_dressing::wear`) rides in the same texel: green how bare the
// ground has been left (a blast's clearing, a fire's burning down), blue
// how charred. They are true only in the window about the eye (the field
// repeats, the wear does not), so they are read to `FOLIAGE_WEAR_REACH`
// and no farther. x: the cover, less what was cleared; y: the char.
const FOLIAGE_WEAR_REACH: f32 = {{FOLIAGE_WEAR_REACH}};
const FOLIAGE_CHARRED: vec3<f32> = vec3<f32>(0.2, 0.185, 0.17);
fn foliage_cover(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, m: f32) -> vec2<f32> {
    let uv = (p.xz + frame.plant_shade.xy) / PLANT_SHADE_WINDOW;
    let held = textureSampleGrad(plant_shade_map, plant_shade_sampler, uv, px.xz / PLANT_SHADE_WINDOW, py.xz / PLANT_SHADE_WINDOW);
    let raw = (held.r - 0.5) / FOLIAGE_GAIN + 0.5;
    let footprint = max(length(px), length(py));
    let edge = 0.03 + 0.25 * clamp(footprint / 400.0, 0.0, 1.0);
    let begins = 0.5 + (1.0 - 2.0 * m) * FOLIAGE_SPAN;
    let near = 1.0 - smoothstep(FOLIAGE_WEAR_REACH * 0.88, FOLIAGE_WEAR_REACH, length(p.xz));
    return vec2<f32>(smoothstep(begins - edge, begins + edge, raw) * (1.0 - held.g * near), held.b * near);
}
// The ground charred by a fire in the cover: its colour darkened to soot.
fn foliage_char(colour: vec3<f32>, char: f32) -> vec3<f32> {
    return mix(colour, colour * FOLIAGE_CHARRED, char);
}
// The ground's colour under the field: bare earth where it is 0; where it
// is 1 the cover's: near the eye the earth in the plants' shade (the green
// there is the plants'), and their own mean colour where they are too
// small to draw (`d` the distance): green where the ground is lush, tan
// where it is dry (`m` the moisture), as the plants are.
fn foliage_ground(colour: vec3<f32>, c: f32, d: f32, m: f32) -> vec3<f32> {
    let lum = dot(colour, vec3<f32>(0.299, 0.587, 0.114));
    let earth = mix(colour, lum * FOLIAGE_EARTH.xyz, FOLIAGE_EARTH.w);
    // Tan only in the dry half of the moisture (`foliage::dryness`).
    let canopy = mix(lum * FOLIAGE_DRY, colour * FOLIAGE_CANOPY, clamp(m * 2.0, 0.0, 1.0));
    let cover = mix(earth * FOLIAGE_UNDER, canopy, smoothstep(FOLIAGE_FAR.x, FOLIAGE_FAR.y, d));
    return mix(earth, cover, c);
}
// How far inside the window's edge a fragment must be to read it: the
// parallax's farthest (six times the deepest) and two texels.
const CRATER_BAKE_MARGIN: f32 = 6.0 * CRATER_DEEPEST + 2.0 * CRATER_BAKE_WINDOW / CRATER_BAKE_SIDE;
// The floor's image, in the device's own two bindings: see `device.wgsl`.
//{{nearest}}
@group(1) @binding(0) var image: texture_2d<u32>;
//{{linear}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
//{{enhanced}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
const MIPS: bool = {{MIPS}};
const LINEAR_LIGHT: bool = {{LINEAR_LIGHT}};
// One shading channel drawn flat (`MERCS_SHADING_DEBUG`, task N04), as
// `world.wgsl` draws it: 1 albedo, 2 geometric normal, 3 bumped normal,
// 4 masks (red steep weight, green smooth ground, blue turned to the eye),
// 5 light term, 6 the triangle's plane, 7 N12's material blend (red the
// second material's share, green the variation, blue the turned layer's). No
// fog on a channel.
const SHADING_DEBUG: u32 = {{SHADING_DEBUG}};
var<private> debug_albedo: vec3<f32>;
var<private> debug_normal: vec3<f32>;
var<private> debug_bumped: vec3<f32>;
var<private> debug_light: vec3<f32>;
var<private> debug_mask: vec3<f32>;
var<private> debug_blend: vec3<f32>;
// The craters' share here (ADR 0125, `cratered`): the offset along the
// ground the view's ray carries on by into a bowl, the scorch, the
// cavity's shade, and the image look's light by the bowl's slope over the
// ground's own.
var<private> crater_offset: vec2<f32> = vec2<f32>(0.0);
var<private> crater_scorch: f32 = 0.0;
var<private> crater_cavity: f32 = 0.0;
var<private> crater_light: f32 = 1.0;
// The field at the parallax's last step, whose dirt the colour takes.
var<private> crater_seen: CraterField = CraterField(0.0, vec2<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, false, 0.0, vec2<f32>(0.0), 0u);

fn debug_channel(face: vec3<f32>) -> vec3<f32> {
    switch SHADING_DEBUG {
        case 1u: { return debug_albedo; }
        case 2u: { return debug_normal * 0.5 + vec3<f32>(0.5); }
        case 3u: { return debug_bumped * 0.5 + vec3<f32>(0.5); }
        case 4u: { return debug_mask; }
        case 5u: { return debug_light; }
        case 7u: { return debug_blend; }
        default: { return face * 0.5 + vec3<f32>(0.5); }
    }
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

fn sample_image(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    if MIPS {
        return textureSampleGrad(image, image_sampler, uv, gx, gy);
    }
    return textureSampleLevel(image, image_sampler, uv, 0.0);
}
//{{end}}
//[[materials]]
// **The images' materials** (F4, `world_materials.rs`): the floor's in the
// third group, the steep material's in the fourth, each as the world binds
// an image's.
struct Material {
    flags: vec4<f32>,
    glow: vec4<f32>,
    slope: vec4<f32>,
    // N12, as `world.wgsl`'s: the second shallow material's switch, repeat
    // and band; its edge, variation and push.
    blend: vec4<f32>,
    blend_terms: vec4<f32>,
    // T5: xy the steep band on the relief ground, as `1 - n.y`, apart from
    // `slope.xy`, the faces' and sheets' (`world_materials.rs`). T6: z what
    // the ground's slope is multiplied by for its material (0 reads as 1).
    // P9: w the sky at the horizon ice's sheen reflects, and `flags.w` its
    // strength (`slope_materials.wgsl`'s `ice_sheen`).
    relief: vec4<f32>,
    // M8 (`terrain_variety.wgsl`): x on, y the height's strength, z the
    // shape's, w the patches'; then the variants' cell in metres (0 off),
    // the macro variation's strength, the joins' edge and the debug view.
    variety: vec4<f32>,
    variety_terms: vec4<f32>,
}
@group(2) @binding(0) var<uniform> material: Material;
@group(2) @binding(1) var material_albedo: texture_2d<f32>;
@group(2) @binding(2) var material_normal: texture_2d<f32>;
@group(2) @binding(3) var material_orm: texture_2d<f32>;
@group(2) @binding(4) var material_emission: texture_2d<f32>;
@group(2) @binding(5) var material_sampler: sampler;
@group(3) @binding(0) var<uniform> steep: Material;
@group(3) @binding(1) var steep_albedo: texture_2d<f32>;
@group(3) @binding(2) var steep_normal: texture_2d<f32>;
@group(3) @binding(3) var steep_orm: texture_2d<f32>;
@group(3) @binding(4) var steep_emission: texture_2d<f32>;
@group(3) @binding(5) var steep_sampler: sampler;
{{SLOPE_MATERIALS}}
{{TERRAIN_VARIETY}}
//[[done]]

// **The riverbed's look** (item 11): silt's colour and its share over the
// stone, how much the wet darkens it, how much smoother its roughness, and
// the wet stone's shine.
const BED_SILT: vec3<f32> = vec3<f32>(0.33, 0.29, 0.22);
const BED_SILT_SHARE: f32 = 0.35;
const BED_WET: vec3<f32> = vec3<f32>(0.58, 0.56, 0.52);
const BED_SMOOTH: f32 = 0.55;
const BED_SHINE: f32 = 0.6;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    // Where the fragment stands from the anchor, which the texels are read
    // off, and its view depth, which the fog reads.
    @location(0) from_anchor: vec3<f32>,
    @location(1) depth: f32,
    // The triangle's plane, its normal turned up, and whether it is
    // raised.
    @location(2) @interpolate(flat) plane: vec3<f32>,
    @location(3) @interpolate(flat) raised: f32,
    // The ground's normal from the relief's slopes at the corners.
    @location(4) smooth_normal: vec3<f32>,
    // The cliffs' own slope at the corners (R9), `[dc/dx, dc/dz]`.
    @location(5) cliff_slope: vec2<f32>,
    // The riverbed's share of the ground at the corners (item 11).
    @location(6) bed: f32,
    // The point lights marked for the tile (ADR 0147).
    @location(7) @interpolate(flat) lights: u32,
}

// Vertex `index` of the heights buffer, from the anchor.
fn corner(draw: Draw, index: u32) -> vec3<f32> {
    let local = index % VERTICES;
    let i = local % SIDE;
    let j = local / SIDE;
    let spacing = draw.origin.w;
    return draw.origin.xyz + vec3<f32>(f32(i) * spacing, heights[index], f32(j) * spacing);
}

@vertex
fn vs_main(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> Varyings {
    return ground_vertex(vertex, instance);
}

// **The floor's depth offset at the vertex** (`terrain::GroundDepth::Bias`,
// where the device cannot test a written depth before shading): the
// offset's constant part here, `steps` device steps on the window depth,
// and its slope part the pipeline's slope-scaled bias, so the fragment
// writes no depth and the device drops hidden ground unshaded. The shadow
// caster keeps `vs_main`.
@vertex
fn vs_offset(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> Varyings {
    var out = ground_vertex(vertex, instance);
    out.clip.z += max(frame.terms.y, 0.0) * DEVICE_DEPTH_STEP * out.clip.w;
    return out;
}

fn ground_vertex(vertex: u32, instance: u32) -> Varyings {
    let draw = draws[instance];
    var out: Varyings;
    // **Past the tile's list, nothing**: the draw covers the longest list
    // for every tile at once, and a list's length is a multiple of three,
    // so a whole triangle falls outside the clip volume.
    if vertex >= u32(draw.colour.y) {
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    let at_list = u32(draw.colour.x) + vertex;
    let first = at_list - vertex % 3u;
    let ia = indices[first];
    let ib = indices[first + 1u];
    let ic = indices[first + 2u];
    let a = corner(draw, ia);
    let b = corner(draw, ib);
    let c = corner(draw, ic);
    let index = indices[at_list];
    let me = corner(draw, index);
    var n = cross(b - a, c - a);
    if n.y < 0.0 {
        n = -n;
    }
    let record = slopes[index];
    let slope = bitcast<vec2<f32>>(record.xy);
    out.clip = frame.clip * vec4<f32>(me - frame.eye.xyz, 1.0);
    out.from_anchor = me;
    out.depth = out.clip.w;
    out.plane = normalize(n);
    // **Raised or in the floor's plane**: a triangle with a corner off zero
    // is raised; one whose three corners are all exactly zero lies in the
    // floor's plane, whether its cell is flat or not, and takes the floor's
    // light.
    let level = heights[ia] == 0.0 && heights[ib] == 0.0 && heights[ic] == 0.0;
    out.raised = select(1.0, 0.0, level);
    out.smooth_normal = vec3<f32>(-slope.x, 1.0, -slope.y);
    out.cliff_slope = unpack2x16float(record.z);
    out.bed = bitcast<f32>(record.w);
    out.lights = u32(draw.colour.z) | (u32(draw.colour.w) << 16u);
    return out;
}

//{{nearest}}
// The device's nearest fetch, to the letter: wrap addressing, a floor texel
// centre, and the modulation as the integer shift.
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let extent = vec2<i32>(textureDimensions(image));
    let scaled = vec2<i32>(floor(uv * vec2<f32>(extent)));
    let at = ((scaled % extent) + extent) % extent;
    let texel = textureLoad(image, at, 0);
    let lit = (texel.rgb * intensity) >> vec3<u32>(MODULATION_SHIFT);
    return vec4<f32>(vec3<f32>(lit) / 255.0, 1.0);
}
//{{linear}}
// The device's filtered fetch, to the letter.
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let texel = textureSampleLevel(image, image_sampler, uv, 0.0);
    let full = f32(1u << MODULATION_SHIFT);
    return vec4<f32>(texel.rgb * vec3<f32>(intensity) / full, 1.0);
}
//{{enhanced}}
// Unused by this variant (`shade_enhanced` samples), kept so `shade` compiles.
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let texel = textureSampleLevel(image, image_sampler, uv, 0.0);
    let full = f32(1u << MODULATION_SHIFT);
    return vec4<f32>(texel.rgb * vec3<f32>(intensity) / full, 1.0);
}
//{{end}}

// **The light a fragment takes**: the floor's own on a flat cell; on a
// raised one, the stage's flat term from the triangle's plane plus the
// point lights' share of the floor's, clamped.
fn light_of(in: Varyings) -> vec3<f32> {
    if in.raised < 0.5 {
        if frame.authored[0].w > 0.5 { return authored_ground(); }
        if frame.dynamic.w > 0.5 {
            let up = vec3<f32>(0.0, 1.0, 0.0);
            let lit = ground_point_lights(up, in.from_anchor - frame.eye.xyz, in.lights);
            return clamp(frame.floor_light.rgb + lit, vec3<f32>(0.0), vec3<f32>(1.0));
        }
        return frame.floor_light.rgb;
    }
    let ambient = frame.light.w;
    let lambert = abs(dot(in.plane, frame.light.xyz));
    var fixed = vec3<f32>(ambient + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 { fixed = authored_fixed(in.plane, in.from_anchor - frame.eye.xyz, 1.0); }
    if frame.dynamic.w > 0.5 {
        let lit = ground_point_lights(in.plane, in.from_anchor - frame.eye.xyz, in.lights);
        return clamp(vec3<f32>(fixed) + lit, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return clamp(vec3<f32>(fixed) + frame.dynamic.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The device's fog: per fragment from its own depth where the law has a
// distance, else the byte's constant; the fraction of the fog's colour.
// `fog.z` is the Enhanced ramp's index (N11, `mercs_render::raster::FogCurve`:
// 0 the original's line, 1 a smoothstep, 2 an ease-out); under the line the
// visibility is used as computed.
fn fog_fraction(depth: f32) -> f32 {
    if frame.fog.x > 0.0 {
        var t = clamp(1.0 - min(depth / frame.fog.x, 1.0), 0.0, 1.0);
        if frame.fog.z > 0.5 {
            let x = 1.0 - t;
            if frame.fog.z < 1.5 {
                t = 1.0 - x * x * (3.0 - 2.0 * x);
            } else {
                t = 1.0 - x * (2.0 - x);
            }
        }
        return clamp(1.0 - t * frame.fog.y, 0.0, 1.0);
    }
    let byte = floor(clamp(frame.fog.y * 255.0, 0.0, 255.0));
    return (255.0 - byte) / 255.0;
}

// The depth fog toward `fog`, then the mist's layer (ADR 0207), nearer the
// eye, toward its own colour (decoded when `linear`), for a fragment at
// `depth`, `about` the eye.
fn fogged_layered(colour: vec3<f32>, fog: vec3<f32>, depth: f32, about: vec3<f32>, linear: bool) -> vec3<f32> {
    var fogged = mix(colour, fog, fog_fraction(depth));
    let share = fog_layer_share(frame.fog_layer, about);
    if share > 0.0 {
        var mist = fog_layer_mist(frame.fog_layer, about);
        if linear {
            mist = fog_layer_mist_linear(frame.fog_layer, about);
        }
        fogged = mix(fogged, mist, share);
    }
    return fogged;
}

// **The original look**: the image modulated as the device modulates a
// textured face's texel, in 8.8, or the albedo lit as a flat face, then the
// fog.
fn shade(in: Varyings, uv: vec2<f32>, px: vec3<f32>, py: vec3<f32>) -> vec3<f32> {
    let light = light_of(in);
    var colour: vec3<f32>;
    if frame.texels.w > 0.5 {
        let full = f32(1u << MODULATION_SHIFT);
        let intensity = vec3<u32>(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)) * full);
        colour = fetch(uv, intensity).rgb;
    } else {
        colour = floor(frame.albedo.rgb * light) / 255.0;
    }
    // The foliage's ground layer (ADR 0209 section 1) over the original
    // images too (a set of rows with the world's textures original);
    // compiled out unless its lever is on, read only where a map takes it.
    if FOLIAGE_GROUND && frame.plant_near.w > 0.5 {
        let about = in.from_anchor - frame.eye.xyz;
        let moist = foliage_moisture(about);
        let cover = foliage_cover(about, px, py, moist);
        colour = foliage_char(foliage_ground(colour, cover.x, in.depth, moist), cover.y);
    }
    if frame.terms.z > 0.5 {
        colour = fogged_layered(colour, frame.fog_colour.rgb, in.depth, in.from_anchor - frame.eye.xyz, false);
    }
    return colour;
}

//{{enhanced}}
//[[materials]]
// The sun's highlight off a material, as `world.wgsl`'s `highlight`.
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

// **The ground's material at this fragment**: the floor's, with the steep
// material blended in by the ground's slope, then lit as `world.wgsl`'s
// `with_material` lights a face's: the stage's law with the material's
// normal (in the frame the texels give, `u` along `+x` and `v` along `+z`)
// about the ground's own, its occlusion on the ambient, the point lights'
// share of the floor's light, then the highlight and the emission.
// **The steep material's weight on the relief ground** (T5): as
// `slope_weight`, through the relief ground's own band.
fn relief_weight(n: vec3<f32>) -> f32 {
    if material.slope.w < 0.5 { return 0.0; }
    return smoothstep(material.relief.x, material.relief.y, 1.0 - abs(n.y));
}

// **The ground's normal for its material** (T6,
// `resident_world/terrain_texturing.rs`): its slope's horizontal part times
// `material.relief.z`, the slope the ground would have at the reference
// strength's height; the ground's own where that is 1 (or unset). The light
// keeps the ground's own normal. **A cliff keeps its own slope** (R9): the
// cliffs' share of the slope (`cliff_slope`, recipe 6's terraces alone) is
// taken whole, and only the rest is read at the reference strength, so a
// riser takes the map's steep rock at any strength while recipe 5's ridges
// keep T6's rule (the owner's Q22). Where there is no cliff the share is
// zero and the normal is T6's to the bit.
fn texturing_normal(in: Varyings) -> vec3<f32> {
    let k = select(1.0, material.relief.z, material.relief.z > 0.0);
    let cliff = in.cliff_slope * (1.0 - k);
    return normalize(vec3<f32>(in.smooth_normal.x * k - cliff.x, in.smooth_normal.y, in.smooth_normal.z * k - cliff.y));
}{{CLIFF_ROCK_FN}}

fn with_material(in: Varyings, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, px: vec3<f32>, py: vec3<f32>) -> vec3<f32> {
    var n = normalize(in.smooth_normal);
    let p = in.from_anchor - frame.eye.xyz;
    let paired = material.slope.w > 0.5;
    // Shallow ground uses the same physical repeat as sheets. Its projection
    // is within 12 degrees of horizontal in the default review band.
    let base_uv = select(uv, (p.xz + frame.slope_origin.xz) * frame.slope_origin.w, paired);
    let base_x = select(gx, px.xz * frame.slope_origin.w, paired);
    let base_y = select(gy, py.xz * frame.slope_origin.w, paired);
    let chosen_by = texturing_normal(in);
    // **M8's variety** (`terrain_variety.wgsl`) in place of the paired
    // layer's one sample, where the steep rock leaves any of it; else the
    // layer as before, with N12's blend where it is on.
    let varied = paired && material.variety.x > 0.5 && relief_weight(chosen_by) < 1.0;
    var albedo: vec3<f32>;
    var encoded: vec3<f32>;
    var orm: vec3<f32>;
    var variety_rock = 0.0;
    var samples = 1.0;
    if varied {
        let v = variety_layers(p, px, py, base_uv, base_x, base_y);
        albedo = v.albedo;
        encoded = v.normal * 0.5 + vec3<f32>(0.5);
        orm = v.orm;
        variety_rock = v.rock;
        debug_blend = v.debug;
        samples += v.samples;
    } else {
        albedo = textureSampleGrad(material_albedo, material_sampler, base_uv, base_x, base_y).rgb;
        encoded = textureSampleGrad(material_normal, material_sampler, base_uv, base_x, base_y).xyz;
        orm = textureSampleGrad(material_orm, material_sampler, base_uv, base_x, base_y).rgb;
        samples += 3.0;
    }
    var glow = vec3<f32>(0.0);
    // **No emission map where nothing emits** (`VARIETY_EMISSION`, ADR
    // 0146's amendment; not the default, `MERCS_TERRAIN_VARIETY_PATH=emission`
    // takes it): the glow reaches the pixel only as `emission *
    // emits`, and `emits` is the material's `flags.z` mixed with the steep
    // rock's, so where both are 0 the term is 0 whatever was sampled and the
    // pixel the same to the bit without either sample.
    let glows = !variety_has(VARIETY_EMISSION) || material.flags.z != 0.0 || steep.flags.z != 0.0;
    if !glows {
        samples -= 1.0;
    }
    if !variety_probe(1024u) && glows {
        glow = textureSampleGrad(material_emission, material_sampler, base_uv, base_x, base_y).rgb;
    }
    // **A second shallow material** (N12), as `world.wgsl` blends it.
    if !varied && paired && material.blend.x > 0.5 && relief_weight(chosen_by) < 1.0 {
        let layered = blend_layers(p, px, py, albedo, encoded * 2.0 - vec3<f32>(1.0), orm);
        albedo = layered.albedo;
        encoded = layered.normal * 0.5 + vec3<f32>(0.5);
        orm = layered.orm;
        debug_blend = layered.debug;
        samples += layered.samples;
    }
    var shine = material.flags.y;
    var emits = material.flags.z;
    if material.slope.w < 0.5 && frame.albedo.w > 0.5 && steep.flags.x > 0.5 {
        let w = smoothstep(frame.square.z, frame.square.w, 1.0 - chosen_by.y);
        if w > 0.0 {
            samples += select(3.0, 4.0, glows);
            albedo = mix(albedo, textureSampleGrad(steep_albedo, steep_sampler, uv, gx, gy).rgb, w);
            encoded = mix(encoded, textureSampleGrad(steep_normal, steep_sampler, uv, gx, gy).xyz, w);
            orm = mix(orm, textureSampleGrad(steep_orm, steep_sampler, uv, gx, gy).rgb, w);
            if glows {
                glow = mix(glow, textureSampleGrad(steep_emission, steep_sampler, uv, gx, gy).rgb, w);
            }
            shine = mix(shine, steep.flags.y, w);
            emits = mix(emits, steep.flags.z, w);
        }
    }
    let bump = encoded * 2.0 - vec3<f32>(1.0);
    var turned_to_eye = 0.0;
    if dot(n, p) > 0.0 {
        n = -n;
        turned_to_eye = 1.0;
    }
    let across = vec3<f32>(1.0, 0.0, 0.0) - n * n.x;
    let down = vec3<f32>(0.0, 0.0, 1.0) - n * n.z;
    var bumped = normalize(normalize(across) * bump.x - normalize(down) * bump.y + n * bump.z);
    // M8: the shape's and height's rock joins the slope's.
    let weight = max(relief_weight(chosen_by), variety_rock);
    // The blend's channel shows what the steep rock leaves of it.
    debug_blend *= 1.0 - weight;
    if weight > 0.0 {
        samples += 9.0;
        let surface = slope_surface(p, n, px, py);
        albedo = mix(albedo, surface.albedo, weight);
        orm = mix(orm, surface.orm, weight);
        bumped = normalize(mix(bumped, surface.normal, weight));
        glow *= 1.0 - weight;
    }
    // **The riverbed** (item 11): the slope's stone lying flat, wet, dark
    // and silted, smoother and shinier, across the bed and fading up its
    // banks.
    if in.bed > 0.0 {
        samples += 9.0;
        let stones = slope_surface(p, n, px, py);
        let silted = mix(stones.albedo, BED_SILT, BED_SILT_SHARE) * BED_WET;
        albedo = mix(albedo, silted, in.bed);
        orm = mix(orm, vec3<f32>(stones.orm.r, stones.orm.g * BED_SMOOTH, stones.orm.b), in.bed);
        bumped = normalize(mix(bumped, stones.normal, in.bed));
        glow *= 1.0 - in.bed;
        shine = mix(shine, max(shine, BED_SHINE), in.bed);
    }
    let ambient = frame.light.w;
    let lambert = abs(dot(bumped, frame.light.xyz));
    var base = vec3<f32>(ambient * orm.r + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 { base = authored_fixed(bumped, p, orm.r); }
    // N18: the key light's share taken away where the map hides it.
    if shadow_lit < 1.0 {
        base = max(base - key_share(bumped) * (1.0 - shadow_lit), vec3<f32>(0.0));
    }
    var point_lit = frame.dynamic.rgb;
    if frame.dynamic.w > 0.5 {
        point_lit = ground_point_lights(bumped, p, in.lights);
    }
    point_lit += searchlight(frame.shadow, p, bumped);
    let light = clamp(vec3<f32>(base) + point_lit, vec3<f32>(0.0), vec3<f32>(1.0));
    debug_albedo = albedo;
    debug_normal = n;
    debug_bumped = bumped;
    debug_light = light;
    debug_mask = vec3<f32>(weight, 1.0, turned_to_eye);
    // M8's views (`MERCS_TERRAIN_VARIETY_DEBUG`): 1 the parts' weights, 2 the
    // relief ground in one colour (a mask), 3 the texture samples taken,
    // thirty-seconds in red.
    switch u32(material.variety_terms.w + 0.5) {
        case 1u: { variety_debug = vec4<f32>(debug_blend, 1.0); }
        case 2u: { variety_debug = vec4<f32>(1.0, 0.0, 1.0, 1.0); }
        case 3u: { variety_debug = vec4<f32>(samples / 32.0, select(0.0, 1.0, varied), 0.0, 1.0); }
        default: { variety_debug = vec4<f32>(0.0); }
    }
    var lit = albedo * light;
    var linear_albedo = albedo;
    var emission = glow;
    if !LINEAR_LIGHT {
        linear_albedo = srgb_decode(albedo);
        emission = srgb_decode(glow);
    }
    var spark = highlight(bumped, p, linear_albedo, orm);
    if shadow_lit < 1.0 {
        spark *= shadow_lit;
    }
    let extra = spark * shine + emission * emits;
    if LINEAR_LIGHT {
        lit = lit + extra;
    } else {
        lit = srgb_encode(srgb_decode(lit) + extra);
    }
    // P9: ice's slight sheen, on its shallow layer (none on any other).
    return ice_sheen(lit, p, bumped, orm, 1.0 - weight);
}
//[[done]]

// **The craters at this fragment** (ADR 0125): where the view's ray meets
// the pressed ground, the fragment moved there (its texels with it, by
// `crater_offset`) and its normal bent by the bowl's slope, which the
// material's light reads; the image look's light by the bowl's slope over
// the ground's own (`crater_light`); and the scorch. The fragment as it
// was where no crater reaches.
fn cratered(in: Varyings) -> Varyings {
    var out = in;
    if frame.craters.w < 0.5 {
        return out;
    }
    let view = in.from_anchor - frame.eye.xyz;
    let q = in.from_anchor.xz - frame.craters.xy;
    var hit: CraterHit;
    if crater_bake_holds(q) {
        hit = crater_hit_baked(q, view);
    } else {
        hit = crater_hit(q, view, frame.craters.z);
    }
    if !hit.field.near {
        return out;
    }
    crater_offset = hit.offset;
    crater_scorch = hit.field.scorch;
    crater_cavity = hit.field.cavity;
    crater_seen = hit.field;
    let slope = vec3<f32>(hit.field.bent.x, 0.0, hit.field.bent.y);
    // Along the ground only: the drawn height kept, as the shadow map
    // holds the drawn ground, under which a lowered point is in its own
    // shadow.
    out.from_anchor = in.from_anchor + vec3<f32>(hit.offset.x, 0.0, hit.offset.y);
    // Moved past what its tile's lights were marked for (ADR 0147): every
    // light.
    if dot(hit.offset, hit.offset) > LIGHT_CULL_ALONG * LIGHT_CULL_ALONG {
        out.lights = 0xFFFFFFFFu;
    }
    out.smooth_normal = in.smooth_normal - slope;
    let own = select(vec3<f32>(0.0, 1.0, 0.0), in.plane, in.raised > 0.5);
    let bent = normalize(own / max(own.y, 0.05) - slope);
    let ambient = frame.light.w;
    let plain = ambient + (1.0 - ambient) * abs(dot(own, frame.light.xyz)) * frame.terms.x;
    let pressed = ambient + (1.0 - ambient) * abs(dot(bent, frame.light.xyz)) * frame.terms.x;
    crater_light = clamp(pressed / max(plain, 0.05), 0.5, 1.5);
    return out;
}

// **Whether the craters' bake holds `q`** (a point from the grid's
// origin), far enough inside its window.
fn crater_bake_holds(q: vec2<f32>) -> bool {
    let u = q - frame.crater_bake.xy;
    return frame.crater_bake.x >= 0.0 && all(u > vec2<f32>(CRATER_BAKE_MARGIN))
        && all(u < vec2<f32>(CRATER_BAKE_WINDOW - CRATER_BAKE_MARGIN));
}

// `q` in the bake's texels, a texel's centre at a half.
fn crater_bake_texel(q: vec2<f32>) -> vec2<f32> {
    var t = (q - frame.crater_bake.xy + frame.crater_bake.zw) * (CRATER_BAKE_SIDE / CRATER_BAKE_WINDOW);
    t -= CRATER_BAKE_SIDE * floor(t / CRATER_BAKE_SIDE);
    return t;
}

fn crater_bake_read(q: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(crater_bake_a, crater_bake_sampler, crater_bake_texel(q) / CRATER_BAKE_SIDE, 0.0);
}

// **`crater_hit` from the bake**: the same steps, each a texel's height,
// and the field where the ray meets the bowl read there; the dirt's place
// from its crater's centre from the nearest texel's, moved by the
// fragment's place in it.
fn crater_hit_baked(q: vec2<f32>, view: vec3<f32>) -> CraterHit {
    var field = CraterField(0.0, vec2<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, false, 0.0, vec2<f32>(0.0), 0u);
    var offset = vec2<f32>(0.0);
    let first = crater_bake_read(q);
    if all(first == vec4<f32>(0.0)) {
        return CraterHit(offset, field);
    }
    let down = min(view.y, -0.001);
    var run = view.xz / down;
    let most = 6.0;
    let l = length(run);
    if l > most {
        run *= most / l;
    }
    var height = first.x;
    for (var i = 0; i < 2; i++) {
        offset = run * height;
        height = crater_bake_read(q + offset).x;
    }
    offset = run * height;
    let t = crater_bake_texel(q + offset);
    let a = textureSampleLevel(crater_bake_a, crater_bake_sampler, t / CRATER_BAKE_SIDE, 0.0);
    let b = textureSampleLevel(crater_bake_b, crater_bake_sampler, t / CRATER_BAKE_SIDE, 0.0);
    field.near = true;
    field.height = a.x;
    field.bent = a.yz;
    field.cavity = a.w;
    field.scorch = b.x;
    let texel = min(vec2<i32>(floor(t)), vec2<i32>(i32(CRATER_BAKE_SIDE) - 1));
    let c = textureLoad(crater_bake_c, texel, 0).xy;
    if c.y != 0u {
        field.dirt = b.y;
        let place = vec2<f32>(f32(c.y & 0xffffu), f32(c.y >> 16u)) / 32.0 - 1024.0;
        field.dirt_at = place + (t - vec2<f32>(texel) - 0.5) * (CRATER_BAKE_WINDOW / CRATER_BAKE_SIDE);
        field.dirt_seed = c.x;
    }
    return CraterHit(offset, field);
}

// **The Enhanced look**: the image's texel by the fragment's gradient where
// the images carry levels, or its material where it has one; the light and
// the fog in linear light under that lever, encoded at the end.
fn shade_enhanced(in: Varyings, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, px: vec3<f32>, py: vec3<f32>) -> vec3<f32> {
    var light = light_of(in) * crater_light;
    var colour: vec3<f32>;
    // The albedo `colour` is lit from, in its space (the craters' dirt
    // takes their ratio for its light).
    var albedo: vec3<f32>;
    var done = false;
    let plane = select(vec3<f32>(0.0, 1.0, 0.0), in.plane, in.raised > 0.5);
    // **The key light's visibility here** (N18), and its share of the
    // ground's light taken away where the map hides it; left at 1, and the
    // map not read, where this view has no shadows.
    if frame.shadow.params.x > 0.5 {
        // **Held to 1, which it never passes: a guard for the GTX 960's
        // driver, measured** (Vulkan, 2026-11-16, bet1's city flight). The
        // carpet's baked shadows were read here, behind a test that was
        // never true once they were off, and taking them out cost this
        // pass 0.75 ms there (6.09 to 6.84 ms, with the foliage and without
        // it): the shader's shape, not its work, moved the code the driver
        // makes. Any write to `shadow_lit` after the call brings it back;
        // this one makes it 5.88 ms. Time the ground's row there before
        // changing these lines.
        shadow_lit = min(shadow_visibility(frame.shadow, in.from_anchor - frame.eye.xyz, plane), 1.0);
        if shadow_lit < 1.0 {
            light = max(light - key_ground(in) * (1.0 - shadow_lit), vec3<f32>(0.0));
        }
    }
    debug_albedo = frame.albedo.rgb / 255.0;
    debug_normal = plane;
    debug_bumped = plane;
    debug_light = light;
    debug_mask = vec3<f32>(0.0);
    debug_blend = vec3<f32>(0.0);
//[[materials]]
    if frame.texels.w > 0.5 && material.flags.x > 0.5 {
        colour = with_material(in, uv, gx, gy, px, py);
        albedo = debug_albedo;
        done = true;
        if variety_debug.w > 0.5 {
            return variety_debug.rgb;
        }
    }
//[[done]]
    if !done {
        // **The searchlight** (ADR 0314) on the floor's own image, by the
        // face's plane; the material's path adds its own.
        light += searchlight(frame.shadow, in.from_anchor - frame.eye.xyz, plane);
        if frame.texels.w > 0.5 {
            let texel = sample_image(uv, gx, gy);
            let full = f32(1u << MODULATION_SHIFT);
            let intensity = vec3<u32>(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)) * full);
            colour = texel.rgb * vec3<f32>(intensity) / full;
            // The riverbed (item 11) where the floor has no material: its
            // image wet and silted.
            colour = mix(colour, mix(colour, BED_SILT * light, BED_SILT_SHARE) * BED_WET, in.bed);
            debug_albedo = texel.rgb;
            albedo = texel.rgb;
        } else if LINEAR_LIGHT {
            albedo = srgb_decode(frame.albedo.rgb / 255.0);
            colour = albedo * light;
        } else {
            albedo = frame.albedo.rgb / 255.0;
            colour = floor(frame.albedo.rgb * light) / 255.0;
        }
    }
    // The craters' scorch and cavity (ADR 0125), in the light the colour
    // is in.
    // The foliage's ground layer (ADR 0209 section 1): compiled out
    // unless its lever is on, and read only on a map that takes it.
    if FOLIAGE_GROUND && frame.plant_near.w > 0.5 {
        let about = in.from_anchor - frame.eye.xyz;
        let moist = foliage_moisture(about);
        let cover = foliage_cover(about, px, py, moist);
        colour = {{FOLIAGE_BARE_ROCK}}foliage_char(foliage_ground(colour, cover.x{{FOLIAGE_OFF_ROCK}}, in.depth, moist), cover.y){{FOLIAGE_BARE_ROCK_COLOUR}};
        albedo = {{FOLIAGE_BARE_ROCK}}foliage_char(foliage_ground(albedo, cover.x{{FOLIAGE_OFF_ROCK}}, in.depth, moist), cover.y){{FOLIAGE_BARE_ROCK_ALBEDO}};
    }
    if crater_scorch > 0.0 || crater_cavity > 0.0 || crater_seen.dirt > 0.0 {
        // Since 2026-11-04 the churned dirt in the bowl first.
        colour = crater_dirt_over(colour, albedo, crater_seen, max(length(px), length(py)), LINEAR_LIGHT);
        let soot = select(srgb_encode(CRATER_SOOT), CRATER_SOOT, LINEAR_LIGHT);
        colour = mix(colour, colour * soot, crater_scorch * (1.0 - crater_dirt_soot(albedo, LINEAR_LIGHT) * crater_seen.dirt)) * (1.0 - crater_cavity);
    }
    if SHADING_DEBUG != 0u {
        return debug_channel(plane);
    }
    if frame.terms.z > 0.5 {
        var fog = frame.fog_colour.rgb;
        if LINEAR_LIGHT {
            fog = srgb_decode(fog);
        }
        colour = fogged_layered(colour, fog, in.depth, in.from_anchor - frame.eye.xyz, LINEAR_LIGHT);
    }
    if LINEAR_LIGHT {
        colour = srgb_encode(colour);
    }
    return colour;
}
//{{end}}

struct Output {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fs_main(in: Varyings) -> Output {
    // The texels and the gradients first, ahead of the discard.
    let uv = frame.texels.xy + in.from_anchor.xz * frame.texels.z;
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    let px = dpdx(in.from_anchor);
    let py = dpdy(in.from_anchor);
    let gradient = max(abs(dpdx(in.clip.z)), abs(dpdy(in.clip.z)));
    // **Only within the floor's square**, as the floor was drawn.
    let off = abs(in.from_anchor.xz - frame.eye.xz - frame.square.xy);
    if max(off.x, off.y) > frame.floor_light.w {
        discard;
    }
    var out: Output;
//{{nearest}}
    out.colour = vec4<f32>(shade(in, uv, px, py), 1.0);
//{{linear}}
    out.colour = vec4<f32>(shade(in, uv, px, py), 1.0);
//{{enhanced}}
    let pressed = cratered(in);
    out.colour = vec4<f32>(shade_enhanced(pressed, uv + crater_offset * frame.texels.z, gx, gy, px, py), 1.0);
//{{end}}
    // The floor's depth offset, as the world's `fs_offset` writes it.
    // Only ever pushed back (the steps are never below zero), which is what
    // lets the device test depth before shading where it can
    // (`@early_depth_test(greater_equal)`, `terrain::conservative`).
    out.depth = clamp(in.clip.z + max(frame.terms.y, 0.0) * (DEVICE_DEPTH_STEP + gradient), 0.0, 1.0);
    return out;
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

// **The key light's share of a surface's fixed light** (N18): the first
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
    return vec3<f32>((1.0 - frame.light.w) * abs(dot(n, frame.light.xyz)) * frame.terms.x);
}

// The key's share of `light_of`'s light: a raised cell's by its plane, a
// flat one's by the ground's law (the direction's `|y|`).
fn key_ground(in: Varyings) -> vec3<f32> {
    if in.raised > 0.5 {
        return key_share(in.plane);
    }
    if frame.authored[0].w > 0.5 {
        let source = frame.authored[1];
        if source.w > 0.5 {
            return vec3<f32>(0.0);
        }
        return frame.authored[2].rgb * abs(source.y);
    }
    return vec3<f32>((1.0 - frame.light.w) * abs(frame.light.y) * frame.terms.x);
}
