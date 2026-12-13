// The mission world resident on the GPU (stream F, tasks F1 and F2): the
// world's faces, the backdrop's and the floor's, uploaded once, placed about
// the eye, and shaded by the laws `mercs_render::submit::Stage::faces` runs
// on the CPU and `device.wgsl` runs per fragment, written a third time here.
//
// **What a face carries is what the stage computes once a face**: its flat
// light term from the mission's fixed light, its normal and centre, where its
// corners start in the vertex buffer and how many there are, its albedo,
// damage level, and what its texels take (textured, the animated sky
// channel, the rebasing of a translucent image, the floor's frame texels).
// Every corner of a face carries the same, so everything the vertex stage
// derives from them is the same at every corner, and a face is lit, culled
// and kept or dropped whole, as the stage does it. **The vertex buffer is
// bound a second time as storage**, so a corner can read its face's other
// corners: the far test and the near plane's crossings are the stage's, over
// every corner. The double-braced holes are filled from `mercs_render`'s
// definitions before compiling.
//
// **The original's fan is cut once a face a frame, not once a fragment**
// (task F2b): `world_fan.wgsl`, a compute pass ahead of the render pass,
// clips each non-affine face of the frame's draws as the stage clips it and
// writes the fan it leaves into `fans`; a fragment only finds its fan
// triangle there and interpolates in it.

const MODULATION_SHIFT: u32 = {{MODULATION_SHIFT}};
const DEVICE_DEPTH_STEP: f32 = {{DEVICE_DEPTH_STEP}};
const MAX_LIGHTS: u32 = 32u;
// The vertex word: the albedo's three bytes, the damage level in the low
// nibble of the fourth, and four flags above it.
const DAMAGE_SHIFT: u32 = 24u;
const TEXTURED: u32 = 0x10000000u;
// On the animated sky channel: the pass's scroll and turn apply.
const SKY: u32 = 0x20000000u;
// A translucent image's normalisation: `v` rebased on the minimum over the
// polygon the near plane leaves, which the vertex stage finds.
const REBASED: u32 = 0x40000000u;
// The floor: its texels are the frame's.
const FLOOR: u32 = 0x80000000u;
// The face word: the face's first corner in the vertex buffer, its corner
// count in three bits above, and the non-affine flag at the top: a textured
// face whose texels are not one affine map of its corners.
const CORNER_SHIFT: u32 = 28u;
const FIRST_MASK: u32 = 0x0FFFFFFFu;
const NON_AFFINE: u32 = 0x80000000u;
// A vertex's length in four-byte words, and where its texel `v` sits.
const WORDS: u32 = 25u;
const V_WORD: u32 = 4u;
// `f32::EPSILON`, the stage's own floor on a light's distance.
const EPSILON: f32 = 1.1920929e-7;
// Where the sky's rotation turns: the image's middle.
const SKY_ROTATION_CENTRE: f32 = 0.5;

// Per pipeline: whether a texel keys (no alpha, not drawn) and blends, as
// the stage's `TexturedBlended` mode does; and the depth offset in device
// steps, which only the floor's pipeline carries.
override KEYED: bool = false;
override OFFSET_STEPS: f32 = 0.0;
// **The faces a pipeline draws** (the M2's frame, 2026-10-29;
// `MERCS_WORLD_SPLIT`, `world.rs`): 0 any, as before; 1 textured with a
// remade material, 2 textured without one, 3 flat. Each draw holds faces of
// one kind (one image or none, and a material or not), so a pipeline that
// knows which says what the face's word and the material's flag would, and
// the device builds it without the other kinds' paths.
override FACES: u32 = 0u;
// **A face past the fog's end drawn as the fog** (the M2's frame,
// 2026-10-29; `MERCS_WORLD_FOG_EXIT`, `world.rs`): true lets the enhanced
// variant's shading leave at once where the fog has the whole of an opaque
// face's colour and nothing it glows shows through. (Not named here: the
// plain variant's text must carry nothing of the enhanced one's, as
// `image_look`'s test checks.)
override FOG_EXIT: bool = false;
// **A remade sheet's horizon** (`MERCS_SHEET_HORIZON`, `resident_world.rs`):
// the original's faces where the remade cells past the fog's end are left
// out, drawn in the fog's colour past it and not at all nearer.
override HORIZON: bool = false;
// **The shading's probe** (lane city960, a measurement instrument;
// `MERCS_WORLD_PROBE`, `world.rs`): 0, the default, draws as before. Each
// bit leaves one part of the enhanced variant's shading out (or takes an
// exact alternative), so its cost on a weak GPU is the run's difference:
// 1 the shadow map's visibility; 2 the point lights' loop; 4 the street
// lamps; 8 the highlight; 16 the windows; 32 the craters and the holes
// (1048576 the craters alone, 2097152 the holes alone); 64 the emission
// map; 128 the sRGB round trips; 256 the steep band's normal; 512 the
// normal map's bump; 1024 the authored lights; 2048 ice's sheen; 4096 the
// fog; 8192 the material's albedo alone; 16384 a flat colour at once;
// 32768 no normal or ORM samples; 65536 no blast cube in the light loop;
// 131072 a light's reach tested first (exact); 262144 the blast cube only
// where a light adds (exact); 524288 only the gate's marked lights walked;
// (lane glow-cheap, ADR 0171) 4194304 only the first half of the lights
// (the loop's cost a light); 8388608 the blast's cube read once
// (`gated_glow`, exact to a rounding).
override PROBE: u32 = 0u;
// **The point lights' fragment loops built in** (lane city960, ADR 0161;
// `MERCS_WORLD_UNLIT`, `world.rs`): false where the CPU knows no point
// light can add to any face of the piece (no light this frame, or the
// draw's gate marks none and gates every face), so the loops that would add
// nothing are not in the build at all. On the GTX 960 their code cost the
// city's faces about 2.5 ms while adding nothing to any pixel there.
override POINT_LIGHTS: bool = true;
// **The glow summed tight** (lane glow-cheap, ADR 0171; `MERCS_WORLD_GLOW`,
// `world.rs`): a gated draw's point lights on a material face summed by
// `gated_glow`'s tight law, the blast's cube read once. Built only under the
// falloff.
override GLOW_TIGHT: bool = false;

struct Frame {
    // The projection times the view's rotation, with the depth mapped into
    // the viewport's range: positions reach it relative to the eye.
    view_projection: mat4x4<f32>,
    // The projection about the eye undone: a pixel's normalised device
    // position through it is a point on the pixel's ray from the eye.
    ray: mat4x4<f32>,
    // xyz: the way the light travels, normalised; w: the ambient.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: how much of the directional term reaches; y: the damage
    // appearance (0 darkens, 1 grades down, 2 brightens); z: 1 when the
    // uploaded flat term was computed with this light; w: the point lights'
    // count.
    terms: vec4<f32>,
    // x: the fog's complete distance (<= 0: the vertex byte's law); y: its
    // scale; z: 0 when the pass is unfogged, else 1 plus the fog's ramp
    // (N11, `fog_visibility`); w: the far distance.
    fog: vec4<f32>,
    // rgb: the fog colour; w: 1 when the back-face test runs.
    fog_colour: vec4<f32>,
    // The near plane's distance as the stage measures it in clip space,
    // `z + w` of the projection about the eye, as one row.
    near: vec4<f32>,
    // xy: the sky channel's scroll; z, w: the cosine and sine of its turn.
    sky: vec4<f32>,
    // The viewport in the target's pixels: its corner and its size.
    viewport: vec4<f32>,
    // The floor's four texel pairs, two to a row.
    floor_texels: array<vec4<f32>, 2>,
    // How the floor's texels change across it, `u` then `v`, in its own
    // coordinates.
    floor_map: array<vec4<f32>, 2>,
    // x: the first of this call's fan jobs; y: how many (`world_fan.wgsl`).
    fans: vec4<f32>,
    // Two rows a light: its place about the eye and its box's half side;
    // its three channels.
    lights: array<vec4<f32>, 64>,
    // The street lamps lighting a wall (`lamp_light.wgsl`); none outside a
    // lit city.
    lamps: LampTerms,
    slope_origin: vec4<f32>,
    // N12's material blend (`slope_materials.wgsl`'s `blend_layers`): xy the
    // eye's place on the blend's mask, zw its phase in the second material's
    // repeat, both reduced on the CPU; zero when no flight draws it.
    blend_origin: vec4<f32>,
    // The craters (ADR 0125, `craters.wgsl`) on the world's faces that face
    // up (a terrain sheet, a road): xy the grid's origin less the eye, z the
    // eye's height (world `y`), w 1 when the craters' words hold any.
    craters: vec4<f32>,
    // The building holes (ADR 0125, `holes.wgsl`) on the world's faces:
    // xy the grid's origin less the eye, z the eye's height (world `y`), w 1
    // when the holes' words hold any.
    holes: vec4<f32>,
    // The modern shadows' terms for this view (N18,
    // `shadow_receive.wgsl`); a count of none outside the Enhanced views.
    shadow: ShadowTerms,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

// One draw's placement about the eye, `[linear | translation]` in three
// rows, and its flags: x is 1 when the linear part is not the identity; y
// is the slot of the fan of its first non-affine face, z that face's rank
// among the non-affine faces, so a face of rank `r` finds its fan at
// `y + r - z`.
struct Draw {
    rows: array<vec4<f32>, 3>,
    flags: vec4<f32>,
    // **The point lights that reach this draw's mesh** (N04,
    // `light_gate.rs`): x a bit a light, y 1 where that gate replaces the
    // per-face box (a remade sheet under the Enhanced variant, and an
    // ordinary draw's, Q9), 0 elsewhere; z 1 on such an ordinary draw, whose
    // faces lit at the vertex stage take the lights per fragment. w (M9,
    // `resident_world/sheet_variety.rs`): 1 on a remade terrain sheet's draw
    // that takes M8's variety, 2 on one marked for its debug view, 0 on
    // every other draw.
    gate: vec4<u32>,
}

// **The stage's fan of one face this frame**, as `world_fan.wgsl` cut it:
// how many corners the clip left (fewer than three: none), each in the
// viewport's pixels with its reciprocal `w`, and its texels.
struct Fan {
    count: u32,
    at: array<vec4<f32>, 12>,
    uv: array<vec2<f32>, 12>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> draws: array<Draw>;
// The vertex buffer itself, as words: a face's other corners.
@group(0) @binding(2) var<storage, read> corners: array<f32>;
// This pass's fans, by slot.
@group(0) @binding(3) var<storage, read> fans: array<Fan>;
// **Each vertex's steepness for the steep band** (T6, `slope_seams.rs`):
// `|n_y|` averaged over the faces that meet at it, or below zero where a
// face keeps its own; one word for the whole world where none is smoothed.
@group(0) @binding(4) var<storage, read> steepness: array<f32>;
// **The width a face's steepness blends over at each of its edges**, toward
// the edge's own (T6), world units: 25 m by default since the owner's flight
// (2026-10-15), `MERCS_SLOPE_SEAM_WIDTH` in metres (`slope_seams::width`).
const SEAM_WIDTH: f32 = {{SEAM_WIDTH}};
// The image, in the device's own two bindings: see `device.wgsl`.
//{{nearest}}
@group(1) @binding(0) var image: texture_2d<u32>;
//{{linear}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
//{{enhanced}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
// **The Enhanced look's third variant** (task F4): the linear filter's
// bindings, the images' reduced levels sampled by the fragment's own
// gradient (`MERCS_TEXTURE_MIPS`), the light, the fog and the filter in
// linear light (`MERCS_LIGHT_SPACE=linear`), and **an image's material**
// (`hardware/world_materials.rs`): the maps T's generator makes, the albedo
// sRGB with the image's alpha, a tangent-space normal with +Y up the image,
// occlusion, roughness and metal in red, green and blue, with **the scene
// light's hold on the texel in the ORM's alpha** (T3e, ADR 0047 decision
// 11: 255 lit as any surface, `255 - level` where a lamp, a screen or fire
// keeps it at `level` of its albedo whatever the light), and an emission map
// (F4's slot, empty but for a test). An image without one binds the slot's
// empty group and draws as the variant draws it. See
// `hardware/image_look.rs`; with both levers off and no material this
// variant is not compiled at all.
struct Material {
    // x: 1 when the image has a material; y: the highlight's strength;
    // z: the emission map's; w: ice's sheen (P9, `ice_sheen`), 0 elsewhere.
    flags: vec4<f32>,
    // x: the gain of the level the ORM's alpha holds (0: its alpha means
    // nothing); y: 1 when the fog covers what glows, 0 when it shows
    // through; z: the normal alpha carries the three-state window mask.
    glow: vec4<f32>,
    slope: vec4<f32>,
    // N12: x 1 when a second shallow material is blended into the paired
    // one; y one over its repeat; zw the band the mask's field is taken
    // through.
    blend: vec4<f32>,
    // N12: x how far the layers' heights lead the edge; y the variation's
    // strength; z its push on the weight.
    blend_terms: vec4<f32>,
    // The relief ground's band and slope factor (T5, T6), which only
    // `terrain_ground.wgsl` reads; declared so the next two line up. w: the
    // sky at the horizon ice's sheen reflects (P9), 24-bit display bytes.
    relief: vec4<f32>,
    // M8's variety (`terrain_variety.wgsl`, as `terrain_ground.wgsl`
    // declares them), read here on a remade sheet's draw alone (M9).
    variety: vec4<f32>,
    variety_terms: vec4<f32>,
}
// What the light a material holds added to its fragment beyond the scene's
// light, for the fog to leave alone when it shows through.
var<private> emitted: vec3<f32>;
@group(2) @binding(0) var<uniform> material: Material;
@group(2) @binding(1) var material_albedo: texture_2d<f32>;
@group(2) @binding(2) var material_normal: texture_2d<f32>;
@group(2) @binding(3) var material_orm: texture_2d<f32>;
@group(2) @binding(4) var material_emission: texture_2d<f32>;
@group(2) @binding(5) var material_sampler: sampler;
{{SLOPE_MATERIALS}}
{{TERRAIN_VARIETY}}
{{CRATERS}}
{{HOLES}}
const MIPS: bool = {{MIPS}};
const LINEAR_LIGHT: bool = {{LINEAR_LIGHT}};
// **The light's exposure under linear light** (`MERCS_LIGHT_EXPOSURE`, task
// T5): 0, the default, leaves the light as it is; -1 reads the light's term
// as the gamma-space value the original's 8.8 modulation is and decodes it
// (a 2.2 power), so a texel lit by it draws near where it does in gamma
// space (mid-grey at the default light 73 for 75); a positive number is a
// gain on the light.
const EXPOSURE: f32 = {{EXPOSURE}};
// **One shading channel drawn flat** (`MERCS_SHADING_DEBUG`, task N04), so
// a look fault can be located from one camera: 0 draws the scene; 1 the
// albedo after the steep blend, unlit; 2 the geometric normal a fragment is
// lit with, after it is turned to face the eye; 3 that normal after the
// maps' bump; 4 the masks (red the steep weight, green a smooth sheet, blue
// where the geometric normal was turned to face the eye); 5 the light term
// on white; 6 the face's own plane; 7 N12's material blend (red the second
// material's share, green the variation, blue the turned layer's). Normals are
// world axes, `n * 0.5 + 0.5`. The fog is not applied to a channel.
const SHADING_DEBUG: u32 = {{SHADING_DEBUG}};
var<private> debug_albedo: vec3<f32>;
var<private> debug_normal: vec3<f32>;
var<private> debug_bumped: vec3<f32>;
var<private> debug_light: vec3<f32>;
var<private> debug_mask: vec3<f32>;
var<private> debug_blend: vec3<f32>;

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

fn exposed(light: vec3<f32>) -> vec3<f32> {
    if EXPOSURE < 0.0 {
        return pow(max(light, vec3<f32>(0.0)), vec3<f32>(2.2));
    }
    return light * EXPOSURE;
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

// The filtered texel at `uv`, its level chosen from the gradient where the
// images carry levels; the level the linear filter names otherwise.
fn sample_image(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    if MIPS {
        return textureSampleGrad(image, image_sampler, uv, gx, gy);
    }
    return textureSampleLevel(image, image_sampler, uv, 0.0);
}
//{{end}}

struct Corner {
    @location(0) position: vec3<f32>,
    // The texel pair as the face's normalisation leaves it before the clip:
    // divided by the dimension less one, or for a rebased face `u` divided
    // by the width and `v` as authored.
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) centre: vec3<f32>,
    // x: the face's flat light term; y: its image's height, which a rebased
    // `v` is divided by.
    @location(4) light_height: vec2<f32>,
    @location(5) face: u32,
    @location(6) word: u32,
    // The fan triangle this corner begins: its plane's normal and how its
    // texels change across it, in the chunk's coordinates. Nothing on the
    // corners that begin none.
    @location(7) plane: vec3<f32>,
    @location(8) map_u: vec3<f32>,
    @location(9) map_v: vec3<f32>,
    // The face's rank among the non-affine faces, which a draw's fan slots
    // are counted from.
    @location(10) fan: u32,
}

// **A triangle's flat varyings are its first corner's**, and each fan
// triangle is drawn `k, k + 1, 0`, so they are the values corner `k` wrote
// for its own triangle.
struct Varyings {
    @builtin(position) clip: vec4<f32>,
    // xyz: the fragment about the eye, which the mist's layer of fog reads
    // (ADR 0207); w: the view depth, interpolated with the perspective,
    // which gives the fragment's own: what the device's fog law reads.
    @location(0) about: vec4<f32>,
    // The three intensities in 8.8, as the stage hands a textured face.
    @location(1) @interpolate(flat, first) intensity: vec3<u32>,
    // A flat face's colour, the albedo times its light, truncated.
    @location(2) @interpolate(flat, first) colour: vec3<f32>,
    // The vertex word: textured, the sky channel, rebased.
    @location(3) @interpolate(flat, first) word: u32,
    // The triangle's plane about the eye: its normal and the first corner.
    @location(4) @interpolate(flat, first) plane: vec3<f32>,
    @location(5) @interpolate(flat, first) at: vec3<f32>,
    // The first corner's texels, and how they change across the triangle
    // about the eye.
    @location(6) @interpolate(flat, first) uv: vec2<f32>,
    @location(7) @interpolate(flat, first) map_u: vec3<f32>,
    @location(8) @interpolate(flat, first) map_v: vec3<f32>,
    // A rebased face's minimum `v` over its clipped polygon, and its
    // image's height.
    @location(9) @interpolate(flat, first) rebase: vec2<f32>,
    // The face word, the draw it is placed by, and where the stage's own
    // fan decides its texels (a non-affine face a plane cuts) its fan's
    // slot plus one; zero elsewhere.
    @location(10) @interpolate(flat, first) ids: vec3<u32>,
//{{enhanced}}
    // The face's normal turned with its placement, and its centre about the
    // eye: what a material's light at each fragment reads.
    @location(11) @interpolate(flat, first) normal: vec3<f32>,
    @location(12) @interpolate(flat, first) centre: vec3<f32>,
    @location(13) smooth_normal: vec3<f32>,
    @location(14) @interpolate(flat, first) smooth_sheet: f32,
    // The face's fixed light before the point lights, clamp and damage: what
    // an ordinary draw's fragment adds its lights to (Q9).
    @location(15) @interpolate(flat, first) base: vec3<f32>,
//{{end}}
}

//[[falloff]]
// **A point light's falloff** at `d` from it (2026-10-12, the owner's Q8):
// `(1 - (d / r)^2)^2`, none past `r` (`raster::falloff_weight`); the packed
// radius `w` is negative (`raster::PointLight::packed_radius`). Built into
// the shader only with `MERCS_LIGHT_FALLOFF=on` ([`select_law`]): the
// original's box is the shader as it was.
fn light_reach(d: vec3<f32>, w: f32) -> f32 {
    let q = dot(d, d) / (w * w);
    if q >= 1.0 {
        return 0.0;
    }
    let k = 1.0 - q;
    return k * k;
}
//[[end]]
// **A point light on a mesh it reaches** (N04): the original's dynamic
// pass (`0x1002F359`) lights every vertex of a mesh whose any vertex lies
// in the light's box, by the cosine to the light where it is positive, with
// no box of its own and no falloff. `n` faces the eye; `p` is about it.
fn gated_light(gate: vec4<u32>, i: u32, n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    if ((gate.x >> i) & 1u) == 0u {
        return vec3<f32>(0.0);
    }
    let d = frame.lights[2u * i].xyz - p;
//[[falloff]]
    if (PROBE & 131072u) != 0u {
        let reach = light_reach(d, frame.lights[2u * i].w);
        if reach <= 0.0 {
            return vec3<f32>(0.0);
        }
        let length_d = length(d);
        if length_d <= EPSILON {
            return vec3<f32>(0.0);
        }
        return frame.lights[2u * i + 1u].xyz * max(dot(n, d) / length_d, 0.0) * reach;
    }
//[[end]]
    let length_d = length(d);
    if length_d <= EPSILON {
        return vec3<f32>(0.0);
    }
//[[box]]
    return frame.lights[2u * i + 1u].xyz * max(dot(n, d) / length_d, 0.0);
//[[falloff]]
    // The mesh's gate stays a cull (its box holds the sphere).
    return frame.lights[2u * i + 1u].xyz * max(dot(n, d) / length_d, 0.0) * light_reach(d, frame.lights[2u * i].w);
//[[end]]
}

// **A gated draw's point lights summed with the blast's cube read once**
// (lane glow-cheap, ADR 0171; `GLOW_TIGHT`, and the probe's bit 8388608
// for the cube alone): `blast_lit` is 1 for every light but those within 8
// units of the cube's centre, and the same factor for each of those, so
// their sum takes it once rather than every light testing for it. `tight`
// takes each light's falloff and cosine by `1 / r²` (the colour row's `w`,
// packed on the CPU) and one inverse square root, without a branch: the
// same terms as `gated_light`'s to a rounding (a falloff light only).
fn gated_glow(gate: vec4<u32>, lights: u32, n: vec3<f32>, p: vec3<f32>, tight: bool) -> vec3<f32> {
    var rest = vec3<f32>(0.0);
    var near = vec3<f32>(0.0);
    let centre = frame.shadow.blast_centre;
    for (var i = 0u; i < lights; i++) {
        if ((gate.x >> i) & 1u) == 0u {
            continue;
        }
        let light = frame.lights[2u * i];
        var added: vec3<f32>;
        if tight {
            let colour = frame.lights[2u * i + 1u];
            let d = light.xyz - p;
            let dd = dot(d, d);
            let k = max(1.0 - dd * colour.w, 0.0);
            added = colour.xyz * (max(dot(n, d), 0.0) * inverseSqrt(max(dd, EPSILON)) * k * k);
        } else {
            added = gated_light(gate, i, n, p);
        }
        let apart = light.xyz - centre.xyz;
        if centre.w >= 0.5 && dot(apart, apart) <= 64.0 {
            near += added;
        } else {
            rest += added;
        }
    }
    if any(near != vec3<f32>(0.0)) {
        rest += near * blast_lit(frame.shadow, centre.xyz, p, n);
    }
    return rest;
}

// **The floor keeps the stage's own light** on an ordinary draw's gate
// (Q9): the original lights its ground by a law of its own, which no
// dynamic light enters, so the floor's one quad is not a mesh a light
// reaches whole; it takes the stage's per-face term as before.
fn floor_kept(gate: vec4<u32>, word: u32) -> bool {
    return gate.z != 0u && (word & FLOOR) != 0u;
}

fn placed(draw: Draw, p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(draw.rows[0].xyz, p) + draw.rows[0].w,
        dot(draw.rows[1].xyz, p) + draw.rows[1].w,
        dot(draw.rows[2].xyz, p) + draw.rows[2].w,
    );
}

fn turned(draw: Draw, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(draw.rows[0].xyz, v), dot(draw.rows[1].xyz, v), dot(draw.rows[2].xyz, v));
}

// Corner `index` of the vertex buffer, as it was uploaded.
fn corner_position(index: u32) -> vec3<f32> {
    let at = index * WORDS;
    return vec3<f32>(corners[at], corners[at + 1u], corners[at + 2u]);
}

// `DamageAppearance::applied`, a channel at a time.
fn damaged(c: vec3<f32>, level: u32) -> vec3<f32> {
    if level == 0u {
        return c;
    }
    let l = f32(level);
    if frame.terms.y > 1.5 {
        return c + l * (vec3<f32>(1.0) - c) / 15.0;
    }
    if frame.terms.y > 0.5 {
        return c * (16.0 - l) / 16.0;
    }
    return vec3<f32>(0.0);
}

// A sheet draw stores endpoint position/UV in the otherwise triangle-map
// fields. The vertex stride stays 100 bytes; no second full mesh buffer.
fn sheet_position(index: u32, fraction: f32) -> vec3<f32> {
    let at = index * WORDS;
    let endpoint = vec3<f32>(corners[at+15u], corners[at+16u], corners[at+17u]);
    if fraction <= 0.0 { return corner_position(index); }
    if fraction >= 1.0 { return endpoint; }
    return mix(corner_position(index), endpoint, fraction);
}
fn sheet_uv(index: u32, fraction: f32) -> vec2<f32> {
    let at = index * WORDS;
    let source_uv = vec2<f32>(corners[at+3u], corners[at+4u]);
    let endpoint_uv = vec2<f32>(corners[at+18u], corners[at+19u]);
    if fraction <= 0.0 { return source_uv; }
    if fraction >= 1.0 { return endpoint_uv; }
    return mix(source_uv, endpoint_uv, fraction);
}
fn draw_position(index: u32, morph: f32) -> vec3<f32> {
    if morph >= 1.0 { return sheet_position(index, clamp(morph-1.0, 0.0, 1.0)); }
    return corner_position(index);
}

// **A face's corner into a cascade of the shadow map** (N18,
// `shadow_map.rs`): placed by its draw, a sheet's morph followed, and
// nothing else; the frame's matrix is the cascade's light camera.
@vertex
fn vs_shadow(
    corner: Corner,
    @builtin(instance_index) instance: u32,
    @builtin(vertex_index) vertex: u32,
) -> @builtin(position) vec4<f32> {
    let draw = draws[instance];
    var position = corner.position;
    if draw.flags.w >= 1.0 {
        position = sheet_position(vertex, clamp(draw.flags.w - 1.0, 0.0, 1.0));
    }
    return frame.view_projection * vec4<f32>(placed(draw, position), 1.0);
}

@vertex
fn vs_main(
    corner: Corner,
    @builtin(instance_index) instance: u32,
    @builtin(vertex_index) vertex: u32,
) -> Varyings {
    var out: Varyings;
    let draw = draws[instance];
    let first = corner.face & FIRST_MASK;
    let count = (corner.face >> CORNER_SHIFT) & 7u;
    let morphing = draw.flags.w >= 1.0;
    let fraction = clamp(draw.flags.w-1.0, 0.0, 1.0);
    var position = corner.position;
    var normal = turned(draw, corner.normal);
    var centre = placed(draw, corner.centre);
    var morph_plane = corner.plane;
    var morph_u = corner.map_u;
    var morph_v = corner.map_v;
    var morph_uv = corner.uv;
    if morphing {
        position = sheet_position(vertex, fraction);
        let a = sheet_position(first, fraction);
        let b = sheet_position(first+1u, fraction);
        let c = sheet_position(first+2u, fraction);
        let e1 = b-a;
        let e2 = c-a;
        let n = cross(e1,e2);
        let area2 = dot(n,n);
        if area2 < 1.0e-16 {
            out.clip = vec4<f32>(0.0,0.0,2.0,1.0);
            return out;
        }
        morph_plane = normalize(n);
        normal = turned(draw, morph_plane);
        centre = placed(draw, (a+b+c)/3.0);
        let ua = sheet_uv(first, fraction);
        let ub = sheet_uv(first+1u, fraction);
        let uc = sheet_uv(first+2u, fraction);
        let row_s = cross(e2,n)/area2;
        let row_t = cross(n,e1)/area2;
        morph_u = (ub.x-ua.x)*row_s+(uc.x-ua.x)*row_t;
        morph_v = (ub.y-ua.y)*row_s+(uc.y-ua.y)*row_t;
        morph_uv = sheet_uv(vertex, fraction);
    }
    let at = placed(draw, position);
    // **The back-face test, against the face's normal and its first
    // corner**, before anything is projected.
    let behind = frame.fog_colour.w > 0.5
        && dot(normal, placed(draw, draw_position(first, draw.flags.w))) >= 0.0;
    // **The far test on every corner**, as the stage makes it: a face is
    // dropped when each of its corners lies deeper than the far distance.
    // And **the near plane's crossings**, for a rebased face: the stage
    // rebases `v` on its minimum over the polygon the near clip leaves, the
    // corners in front of the plane and the points where an edge crosses
    // it, interpolated as the clipper interpolates.
    // And **whether any plane of the clip cuts it**: a corner not strictly
    // inside the near plane or one of the frame's sides.
    let rebased = (corner.word & REBASED) != 0u;
    var beyond = true;
    var minimum = 1.0e9;
    var cut = false;
    // **The face's corners read only where their answers can matter** (the
    // M2's frame, 2026-10-28: the loop was about 4.7 ms of a 38 ms frame's
    // vertex work, every corner of every face read by each of its corners).
    // This corner is one of them, its depth taken as the loop takes it: at
    // or within the far distance, the face is not beyond; the cut is read
    // only for a non-affine face and the minimum only for a rebased one. So
    // a face that is neither, this corner short of the far distance, skips
    // the loop with the very answers it would have given: the frames the
    // same to the byte, about 1.8 ms of that frame saved.
    let own = frame.view_projection * vec4<f32>(placed(draw, draw_position(vertex, draw.flags.w)), 1.0);
    let corners_matter = rebased || (corner.face & NON_AFFINE) != 0u || own.w > frame.fog.w;
    if !corners_matter {
        beyond = false;
    }
    for (var k = 0u; corners_matter && k < count; k++) {
        let p = placed(draw, draw_position(first + k, draw.flags.w));
        let c = frame.view_projection * vec4<f32>(p, 1.0);
        let w = c.w;
        beyond = beyond && w > frame.fog.w;
        let inside = dot(frame.near.xyz, p) + frame.near.w > 0.0
            && c.x + w > 0.0 && w - c.x > 0.0 && c.y + w > 0.0 && w - c.y > 0.0;
        cut = cut || !inside;
        if rebased {
            let n = select(k + 1u, 0u, k + 1u == count);
            let q = placed(draw, draw_position(first + n, draw.flags.w));
            let d_current = dot(frame.near.xyz, p) + frame.near.w;
            let d_next = dot(frame.near.xyz, q) + frame.near.w;
            let v_current = corners[(first + k) * WORDS + V_WORD];
            let v_next = corners[(first + n) * WORDS + V_WORD];
            if d_current > 0.0 && v_current < minimum {
                minimum = v_current;
            }
            if (d_current > 0.0) != (d_next > 0.0) {
                let t = d_current / (d_current - d_next);
                let v = v_current + (v_next - v_current) * t;
                if v < minimum {
                    minimum = v;
                }
            }
        }
    }
    if behind || beyond {
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.about = vec4<f32>(at, out.clip.w);
    // **The texels of the triangle this corner begins**, about the eye: its
    // own pair as the face's normalisation leaves it before the clip (the
    // frame's, for the floor), and their change across the plane turned
    // with the placement. The fragment stage finishes them.
    var uv = morph_uv;
    var map_u = morph_u;
    var map_v = morph_v;
    if (corner.word & FLOOR) != 0u {
        let slot = min(vertex - first, 3u);
        let row = frame.floor_texels[slot / 2u];
        uv = select(row.xy, row.zw, (slot % 2u) == 1u);
        map_u = frame.floor_map[0].xyz;
        map_v = frame.floor_map[1].xyz;
    }
    out.word = corner.word;
    out.plane = turned(draw, morph_plane);
    out.at = at;
    out.uv = uv;
    out.map_u = turned(draw, map_u);
    out.map_v = turned(draw, map_v);
    out.rebase = vec2<f32>(minimum, corner.light_height.y);
    let slot = u32(draw.flags.y) + corner.fan - u32(draw.flags.z);
    out.ids = vec3<u32>(
        corner.face,
        instance,
        select(0u, slot + 1u, cut && (corner.face & NON_AFFINE) != 0u),
    );
    // **The light, the stage's expression**: the uploaded flat term, or
    // the same term from the turned normal for a face a carry has turned,
    // plus every point light at the face's centre, clamped, then the
    // damage appearance.
    let unit = normalize(normal);
    var base = vec3<f32>(corner.light_height.x);
    if frame.terms.z < 0.5 || draw.flags.x > 0.5 || morphing {
        let lambert = abs(-dot(unit, frame.light.xyz));
        base = vec3<f32>(frame.light.w + (1.0 - frame.light.w) * lambert * frame.terms.x);
    }
    if frame.authored[0].w > 0.5 {
        base = authored_fixed(unit, centre, 1.0);
        if (corner.word & FLOOR) != 0u { base = authored_ground(); }
    }
    var dynamic = vec3<f32>(0.0);
    let lights = min(u32(frame.terms.w), MAX_LIGHTS);
    for (var i = 0u; i < lights; i++) {
        if draw.gate.y != 0u && !floor_kept(draw.gate, corner.word) {
            // An ordinary draw's lights are its fragments' (Q9).
            if draw.gate.z == 0u {
                dynamic += gated_light(draw.gate, i, select(unit, -unit, dot(unit, centre) > 0.0), centre);
            }
            continue;
        }
        let light = frame.lights[2u * i];
        let d = light.xyz - centre;
//[[box]]
        if any(abs(d) > vec3<f32>(light.w)) {
            continue;
        }
//[[falloff]]
        let reach = light_reach(d, light.w);
        if reach <= 0.0 {
            continue;
        }
//[[end]]
        let length_d = length(d);
        if length_d <= EPSILON {
            continue;
        }
        // One-sided, as both builds light (Q10): the face's own normal.
        let cosine = max(dot(unit, d) / length_d, 0.0);
//[[box]]
        dynamic += frame.lights[2u * i + 1u].xyz * cosine;
//[[falloff]]
        dynamic += frame.lights[2u * i + 1u].xyz * cosine * reach;
//[[end]]
    }
    let level = (corner.word >> DAMAGE_SHIFT) & 0xFu;
    let light = damaged(clamp(vec3<f32>(base) + dynamic, vec3<f32>(0.0), vec3<f32>(1.0)), level);
    let full = f32(1u << MODULATION_SHIFT);
    out.intensity = vec3<u32>(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)) * full);
    let albedo = vec3<f32>(
        f32(corner.word & 0xFFu),
        f32((corner.word >> 8u) & 0xFFu),
        f32((corner.word >> 16u) & 0xFFu),
    );
    out.colour = floor(albedo * light) / 255.0;
//{{enhanced}}
    out.normal = unit;
    out.centre = centre;
    out.base = base;
    out.smooth_normal = unit;
    out.smooth_sheet = 0.0;
    // **A face whose corners carry their steepness** (T6), marked 2: its
    // steep band blends toward its edges' (`face_steepness`); the light
    // keeps the face's own normal.
    if vertex < arrayLength(&steepness) && steepness[vertex] >= 0.0 {
        out.smooth_sheet = 2.0;
    }
    if morphing && corner.map_u.z > 0.5 {
        var sheet_normal = corner.normal;
        if fraction >= 1.0 { sheet_normal = corner.map_v; }
        else if fraction > 0.0 { sheet_normal = mix(corner.normal, corner.map_v, fraction); }
        out.smooth_normal = normalize(turned(draw, sheet_normal));
        out.smooth_sheet = 1.0;
    }
    // Under linear light a flat face's albedo is decoded before the light
    // multiplies it; the fragment stage fogs and encodes it.
    if LINEAR_LIGHT {
        out.colour = srgb_decode(albedo / 255.0) * light;
        if EXPOSURE != 0.0 {
            out.colour = srgb_decode(albedo / 255.0) * exposed(light);
        }
    }
//{{end}}
    return out;
}

// **The fragment's texels on its own triangle**: its pixel's ray from the
// eye met with the triangle's plane, read off the triangle's map, and the
// rebasing on the clipped polygon. See `triangle_map` in `world.rs`.
fn planar_texels(in: Varyings) -> vec2<f32> {
    let ndc = vec2<f32>(
        (in.clip.x - frame.viewport.x) / frame.viewport.z * 2.0 - 1.0,
        1.0 - (in.clip.y - frame.viewport.y) / frame.viewport.w * 2.0,
    );
    let far = frame.ray * vec4<f32>(ndc, 1.0, 1.0);
    let direction = far.xyz / far.w;
    let across = dot(in.plane, direction);
    var t = 0.0;
    if across != 0.0 {
        t = dot(in.plane, in.at) / across;
    }
    let offset = direction * t - in.at;
    var uv = in.uv + vec2<f32>(dot(in.map_u, offset), dot(in.map_v, offset));
    if (in.word & REBASED) != 0u {
        uv.y = (uv.y - in.rebase.x) / in.rebase.y;
    }
    return uv;
}

// **The fragment's texels as the stage's fan gives them**, for a face whose
// texels are not one affine map and which a plane cuts, and for the floor,
// which the planes always cut and whose texels far out are large enough
// that only the stage's own arithmetic picks the stage's texel. The clip
// and the fan are `world_fan.wgsl`'s, made once for the face this frame;
// here the fan triangle under the fragment is found and interpolated as the
// device interpolates a submission, `uv / w` and `1 / w` linear on the
// screen.
fn fanned_texels(in: Varyings) -> vec2<f32> {
    let slot = in.ids.z - 1u;
    let n = fans[slot].count;
    if n < 3u {
        return planar_texels(in);
    }
    let f = in.clip.xy - frame.viewport.xy;
    let s0 = fans[slot].at[0].xyz;
    let t0 = fans[slot].uv[0];
    for (var i = 1u; i + 1u < n; i++) {
        let s1 = fans[slot].at[i].xyz;
        let s2 = fans[slot].at[i + 1u].xyz;
        let d = (s1.y - s2.y) * (s0.x - s2.x) + (s2.x - s1.x) * (s0.y - s2.y);
        if d == 0.0 {
            continue;
        }
        let l0 = ((s1.y - s2.y) * (f.x - s2.x) + (s2.x - s1.x) * (f.y - s2.y)) / d;
        let l1 = ((s2.y - s0.y) * (f.x - s2.x) + (s0.x - s2.x) * (f.y - s2.y)) / d;
        let l2 = 1.0 - l0 - l1;
        if min(l0, min(l1, l2)) >= -1.0e-4 {
            let reciprocal = l0 * s0.z + l1 * s1.z + l2 * s2.z;
            let over = l0 * t0 * s0.z + l1 * fans[slot].uv[i] * s1.z
                + l2 * fans[slot].uv[i + 1u] * s2.z;
            return over / reciprocal;
        }
    }
    return planar_texels(in);
}

// **The fragment's texels**: on its own triangle, or the stage's fan's
// where that differs, then the pass's sky animation.
fn texels(in: Varyings) -> vec2<f32> {
    var uv: vec2<f32>;
    if in.ids.z != 0u {
        uv = fanned_texels(in);
    } else {
        uv = planar_texels(in);
    }
    if (in.word & SKY) != 0u {
        // `animate_sky`: the scroll, then the turn about the image's middle.
        let du = uv.x + frame.sky.x - SKY_ROTATION_CENTRE;
        let dv = uv.y + frame.sky.y - SKY_ROTATION_CENTRE;
        uv = vec2<f32>(
            frame.sky.z * du - frame.sky.w * dv + SKY_ROTATION_CENTRE,
            frame.sky.z * dv + frame.sky.w * du + SKY_ROTATION_CENTRE,
        );
    }
    return uv;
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
    return vec4<f32>(vec3<f32>(lit) / 255.0, f32(texel.a) / 255.0);
}
//{{linear}}
// The device's filtered fetch, to the letter.
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let texel = textureSampleLevel(image, image_sampler, uv, 0.0);
    let full = f32(1u << MODULATION_SHIFT);
    return vec4<f32>(texel.rgb * vec3<f32>(intensity) / full, texel.a);
}
//{{enhanced}}
// The linear filter's fetch, for the common `shade`, which this variant
// compiles and does not draw with (`shade_enhanced` does).
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let texel = textureSampleLevel(image, image_sampler, uv, 0.0);
    let full = f32(1u << MODULATION_SHIFT);
    return vec4<f32>(texel.rgb * vec3<f32>(intensity) / full, texel.a);
}
//{{end}}

// **The fog's visibility at a view depth**, `t = 1 - min(depth / distance, 1)`
// as the device's law reads it, then the Enhanced ramp (N11,
// `mercs_render::raster::FogCurve`): `fog.z` is 1 plus the curve's index (0
// the original's line, 1 a smoothstep, 2 an ease-out), and under the line
// `t` is returned as computed, so a linear pass draws as before.
fn fog_visibility(depth: f32) -> f32 {
    let t = clamp(1.0 - min(depth / frame.fog.x, 1.0), 0.0, 1.0);
    let curve = frame.fog.z - 1.0;
    if curve < 0.5 {
        return t;
    }
    let x = 1.0 - t;
    if curve < 1.5 {
        return 1.0 - x * x * (3.0 - 2.0 * x);
    }
    return 1.0 - x * (2.0 - x);
}

// The colour a fragment composes, before the blend state applies it, as the
// device's `shade`: the fetch, the keyed texel that is not drawn, the fog
// before the alpha.
fn shade(in: Varyings) -> vec4<f32> {
    var colour: vec4<f32>;
    if (in.word & TEXTURED) != 0u {
        colour = fetch(texels(in), in.intensity);
        if KEYED && colour.a == 0.0 {
            discard;
        }
        if !KEYED {
            colour.a = 1.0;
        }
    } else {
        colour = vec4<f32>(in.colour, 1.0);
    }
    // **The device's fog**: per fragment from its own depth where the law
    // has a distance, else the vertex byte's constant.
    if frame.fog.z > 0.5 {
        var fraction: f32;
        if frame.fog.x > 0.0 {
            fraction = clamp(1.0 - fog_visibility(in.about.w) * frame.fog.y, 0.0, 1.0);
        } else {
            let byte = floor(clamp(frame.fog.y * 255.0, 0.0, 255.0));
            fraction = (255.0 - byte) / 255.0;
        }
        colour = vec4<f32>(mix(colour.rgb, frame.fog_colour.rgb, fraction), colour.a);
        // The mist's layer of fog (ADR 0207), nearer the eye than the depth
        // fog's colour, toward its own.
        let share = fog_layer_share(frame.fog_layer, in.about.xyz);
        if share > 0.0 {
            let mist = fog_layer_mist(frame.fog_layer, in.about.xyz);
            colour = vec4<f32>(mix(colour.rgb, mist, share), colour.a);
        }
    }
    return colour;
}

//{{enhanced}}
// The fragment's place about the eye: its pixel's ray met with its
// triangle's plane, as `planar_texels` finds it.
fn fragment_at(in: Varyings) -> vec3<f32> {
    let ndc = vec2<f32>(
        (in.clip.x - frame.viewport.x) / frame.viewport.z * 2.0 - 1.0,
        1.0 - (in.clip.y - frame.viewport.y) / frame.viewport.w * 2.0,
    );
    let far = frame.ray * vec4<f32>(ndc, 1.0, 1.0);
    let direction = far.xyz / far.w;
    let across = dot(in.plane, direction);
    var t = 0.0;
    if across != 0.0 {
        t = dot(in.plane, in.at) / across;
    }
    return direction * t;
}

// The sun's highlight off a material: GGX from its roughness and metal under
// the directional share of the light, as the remade Mechs take it
// (`remade.wgsl`'s `highlight`). Linear.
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

// **A textured face's colour from its image's material**: the stage's light
// law evaluated at this fragment with the material's normal (in the frame
// the face's texel map gives, `u` across and `v` down the image) and its
// occlusion on the ambient, the albedo modulated by it as a texel is, then
// the highlight and the emission added in linear light. Its alpha is the
// albedo's.
// T3f: a broad dielectric environment response, not a scene reflection map.
// Glass coverage comes only from explicitly named recipe regions.
// Exact five occupied tiles in every 4x4 block. The odd multiplier and
// xor are a permutation of 0..15, seeded per recipe and block; no clock,
// camera position, pixel coordinate, transcendental hash or cache input.
fn window_rank(uv: vec2<f32>) -> u32 {
    let tile = vec2<i32>(floor(uv));
    let block = vec2<i32>(floor(vec2<f32>(tile) / 4.0));
    var h = bitcast<u32>(block.x) * 0x9e3779b9u ^ bitcast<u32>(block.y) * 0x85ebca6bu ^ u32(material.glow.w);
    h ^= h >> 16u; h *= 0x7feb352du; h ^= h >> 15u;
    h *= 0x846ca68bu; h ^= h >> 16u;
    let local = (bitcast<u32>(tile.x) & 3u) + 4u * (bitcast<u32>(tile.y) & 3u);
    return ((local * ((h >> 4u) | 1u)) ^ h) & 15u;
}

// **The lit window's colour** (N11, the owner's B5): with `glow.z` at 2,
// each lit tile takes one of three by its rank in its 4x4 block, the same
// permutation that lit it, so a block's five lit tiles are always two warm
// yellow, two harsh white and one light cyan; with `glow.z` at 1, T3f's one
// warm colour. From the authored UV tile, the recipe seed and nothing else:
// no clock, camera, pixel, mip level or cache input. Display (sRGB) values.
var<private> window_rank_lit: u32;
fn window_tint() -> vec3<f32> {
    if material.glow.z < 1.5 {
        return vec3<f32>(0.82, 0.62, 0.34);
    }
    if window_rank_lit < 2u {
        return vec3<f32>(0.90, 0.66, 0.28);
    }
    if window_rank_lit < 4u {
        return vec3<f32>(0.93, 0.94, 0.96);
    }
    return vec3<f32>(0.62, 0.90, 0.96);
}

fn window_response(lit: vec3<f32>, p: vec3<f32>, normal: vec3<f32>, glass: f32, selected: f32, roughness: f32) -> vec3<f32> {
    if material.glow.z <= 0.0 || glass <= 0.0 { return lit; }
    var working_colour = lit;
    if !LINEAR_LIGHT { working_colour = srgb_decode(working_colour); }
    let view = normalize(-p);
    let reflected = reflect(-view, normal);
    let hemisphere = 0.25 + 0.75 * smoothstep(-0.2, 0.8, reflected.y);
    var environment = vec3<f32>(frame.light.w + 0.35 * (1.0 - frame.light.w) * frame.terms.x);
    var night = false;
    if frame.authored[0].w > 0.5 {
        let energy = frame.authored[0].rgb + frame.authored[2].rgb + frame.authored[4].rgb;
        night = max(max(energy.r, energy.g), energy.b) < 0.5;
        environment = frame.authored[0].rgb + 0.35 * (frame.authored[2].rgb + frame.authored[4].rgb);
    }
    environment = clamp(environment * hemisphere, vec3<f32>(0.0), vec3<f32>(1.0));
    let nv = clamp(dot(normal, view), 0.0, 1.0);
    let fresnel = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
    let reflected_share = clamp(glass * fresnel * (1.0 - roughness), 0.0, 0.75);
    working_colour = mix(working_colour, environment, reflected_share);
    var colour = working_colour;
    if !LINEAR_LIGHT { colour = srgb_encode(colour); }
    if night {
        var warm = window_tint();
        if LINEAR_LIGHT { warm = srgb_decode(warm); }
        let level = clamp(glass * selected * material.glow.x, 0.0, 1.0);
        let added = max(warm * level - colour, vec3<f32>(0.0));
        colour += added;
        emitted += added;
    }
    return colour;
}

// A remade sheet's fragment, lit by its smooth normal (`smooth_sheet` 1);
// 2 marks a face whose corners carry their steepness (T6).
fn is_sheet(in: Varyings) -> bool {
    return in.smooth_sheet > 0.5 && in.smooth_sheet < 1.5;
}

// **A face's steepness at `p`, blended toward its edges'** (T6,
// `slope_seams.rs`): its own `|n_y|`, and within [`SEAM_WIDTH`] of an edge
// of its polygon a share growing to all of the edge's, the mean of the two
// corners' steepness, which the faces either side share; near a corner the
// edges in reach are averaged. So the steep material changes over
// [`SEAM_WIDTH`] each side of an edge, not at it.
fn face_steepness(in: Varyings, p: vec3<f32>) -> f32 {
    let own = abs(normalize(in.normal).y);
    let first = in.ids.x & FIRST_MASK;
    let count = (in.ids.x >> CORNER_SHIFT) & 7u;
    let draw = draws[in.ids.y];
    var sum = 0.0;
    var reach = 0.0;
    var a = placed(draw, draw_position(first, draw.flags.w));
    var at_a = steepness[first];
    for (var k = 0u; k < count; k++) {
        let next = select(k + 1u, 0u, k + 1u == count);
        let b = placed(draw, draw_position(first + next, draw.flags.w));
        let at_b = steepness[first + next];
        let e = b - a;
        let t = clamp(dot(p - a, e) / max(dot(e, e), 1.0e-6), 0.0, 1.0);
        let r = max(1.0 - length(p - (a + e * t)) / SEAM_WIDTH, 0.0);
        if r > 0.0 && at_a >= 0.0 && at_b >= 0.0 {
            sum += r * (0.5 * (at_a + at_b) - own);
            reach += r;
        }
        a = b;
        at_a = at_b;
    }
    return clamp(own + sum / max(reach, 1.0), 0.0, 1.0);
}

// **The normal the steep band reads** (T6): a sheet's smooth normal; a
// face whose corners carry their steepness, a unit vector of its blended
// `y`; else the face's own.
fn steep_normal(in: Varyings) -> vec3<f32> {
    if in.smooth_sheet > 1.5 {
        let up = face_steepness(in, fragment_at(in));
        return vec3<f32>(sqrt(max(1.0 - up * up, 0.0)), up, 0.0);
    }
    return normalize(select(in.normal, in.smooth_normal, in.smooth_sheet > 0.5));
}

fn with_material(in: Varyings, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, px: vec3<f32>, py: vec3<f32>) -> vec4<f32> {
    let p = fragment_at(in);
    let paired = material.slope.w > 0.5 && (in.word & SKY) == 0u;
    let base_uv = select(uv, (p.xz + frame.slope_origin.xz) * frame.slope_origin.w, paired);
    let base_x = select(gx, px.xz * frame.slope_origin.w, paired);
    let base_y = select(gy, py.xz * frame.slope_origin.w, paired);
    // **M8's variety on a remade sheet** (M9, `resident_world/
    // sheet_variety.rs`): selected by the draw (a remade terrain sheet's run,
    // `gate.w` 1), never by the image, which structures and the archive's
    // faces share; in place of the paired layer's one sample where the steep
    // rock leaves any of it, its height and shape from the sheets' own field,
    // its patches, cells and drift the relief ground's in world `x` and `z`.
    let sheet_word = draws[in.ids.y].gate.w;
    // **The steep band's normal only where it is read** (lane city960, ADR
    // 0161): `covered` and `weight` reach the colour only on a paired
    // material, so an unpaired one does not walk its face's corners for it.
    var chosen_by = vec3<f32>(0.0, 1.0, 0.0);
    if paired && (PROBE & 256u) == 0u {
        chosen_by = steep_normal(in);
    }
    let covered = slope_weight(chosen_by);
    let varied = paired && sheet_word == 1u && material.variety.x > 0.5 && covered < 1.0 && (PROBE & 256u) == 0u;
    var albedo: vec4<f32>;
    var normal_texel: vec4<f32>;
    var orm_texel: vec4<f32>;
    var variety_rock = 0.0;
    var samples = 1.0;
    if varied {
        let v = variety_layers_with(sheet_field(frame.blend_origin.xy + p.xz / BLEND_DOMAIN), p, px, py, base_uv, base_x, base_y);
        albedo = vec4<f32>(v.albedo, 1.0);
        normal_texel = vec4<f32>(v.normal * 0.5 + vec3<f32>(0.5), 1.0);
        orm_texel = vec4<f32>(v.orm, 1.0);
        variety_rock = v.rock;
        debug_blend = v.debug;
        samples += v.samples;
    } else {
        albedo = textureSampleGrad(material_albedo, material_sampler, base_uv, base_x, base_y);
        if (PROBE & 32768u) == 0u {
            normal_texel = textureSampleGrad(material_normal, material_sampler, base_uv, base_x, base_y);
            orm_texel = textureSampleGrad(material_orm, material_sampler, base_uv, base_x, base_y);
        } else {
            normal_texel = vec4<f32>(0.5, 0.5, 1.0, 1.0);
            orm_texel = vec4<f32>(1.0, 0.6, 0.0, 1.0);
        }
        samples += 3.0;
    }
    if (PROBE & 8192u) != 0u {
        return vec4<f32>(albedo.rgb * (normal_texel.b + orm_texel.r), albedo.a);
    }
    var encoded = normal_texel.xyz * 2.0 - vec3<f32>(1.0);
    // 255 wall, 128 unlit glass, 0 selected glass. Filtering wall and
    // unlit glass cannot synthesize a selected pane. At wall/selected
    // boundaries emission coverage is conservative, not an independent mask.
    let glass = select(0.0, clamp((1.0 - normal_texel.a) * (255.0 / 127.0), 0.0, 1.0), material.glow.z > 0.5);
    var selected_window = clamp(1.0 - normal_texel.a * (255.0 / 128.0), 0.0, 1.0);
    if material.glow.z > 0.5 && (PROBE & 16u) == 0u {
        var occupancy_uv = uv;
        if (in.word & REBASED) != 0u {
            occupancy_uv.y += in.rebase.x / in.rebase.y;
        }
        window_rank_lit = window_rank(occupancy_uv);
        selected_window *= select(0.0, 1.0, window_rank_lit < 5u);
    }
    var orm = orm_texel.rgb;
    var glow = vec3<f32>(0.0);
    if (PROBE & 64u) == 0u {
        glow = textureSampleGrad(material_emission, material_sampler, base_uv, base_x, base_y).rgb;
    }
    // **A second shallow material** (N12): into the paired layer, before the
    // steep rock, one weight for its albedo, normal and roughness; not where
    // the rock covers the layer.
    if !varied && paired && material.blend.x > 0.5 && covered < 1.0 {
        let layered = blend_layers(p, px, py, albedo.rgb, encoded, orm);
        albedo = vec4<f32>(layered.albedo, albedo.a);
        encoded = layered.normal;
        orm = layered.orm;
        debug_blend = layered.debug;
    }
    let geometric = select(in.normal, in.smooth_normal, is_sheet(in));
    var n = normalize(geometric);
    var turned_to_eye = 0.0;
    if dot(n, p) > 0.0 {
        n = -n;
        turned_to_eye = 1.0;
    }
    var bumped = n;
    let direction_u = select(in.map_u, vec3<f32>(1.0, 0.0, 0.0), paired);
    let direction_v = select(in.map_v, vec3<f32>(0.0, 0.0, 1.0), paired);
    let across = direction_u - n * dot(n, direction_u);
    let down = direction_v - n * dot(n, direction_v);
    if dot(across, across) > 0.0 && dot(down, down) > 0.0 && (PROBE & 512u) == 0u {
        bumped = normalize(normalize(across) * encoded.x - normalize(down) * encoded.y + n * encoded.z);
    }
    var weight = select(0.0, slope_weight(chosen_by), paired);
    // M9: the shape's ridge rock joins the slope's, as on the relief ground.
    if varied {
        weight = max(weight, variety_rock);
    }
    // The blend's channel shows what the steep rock leaves of it.
    debug_blend *= 1.0 - weight;
    if weight > 0.0 {
        samples += 9.0;
        let surface = slope_surface(p, n, px, py);
        albedo = vec4<f32>(mix(albedo.rgb, surface.albedo, weight), albedo.a);
        orm = mix(orm, surface.orm, weight);
        orm_texel = vec4<f32>(orm, mix(orm_texel.a, 1.0, weight));
        bumped = normalize(mix(bumped, surface.normal, weight));
        glow *= 1.0 - weight;
    }
    let ambient = frame.light.w;
    let lambert = abs(dot(bumped, frame.light.xyz));
    var base = vec3<f32>(ambient * orm.r + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 && (PROBE & 1024u) == 0u {
        base = authored_fixed(bumped, in.centre, orm.r);
    }
    // N18: the key light's share taken away where the map hides it; never
    // reached unless this view's shadows are on and the fragment is in one.
    if shadow_lit < 1.0 {
        base = max(base - key_share(bumped) * (1.0 - shadow_lit), vec3<f32>(0.0));
    }
    var dynamic = vec3<f32>(0.0);
    var lights = min(u32(frame.terms.w), MAX_LIGHTS);
    if !POINT_LIGHTS || (PROBE & 2u) != 0u {
        lights = 0u;
    }
    let gate = draws[in.ids.y].gate;
    if (PROBE & 4194304u) != 0u {
        lights = (lights + 1u) / 2u;
    }
    if (GLOW_TIGHT || (PROBE & 8388608u) != 0u) && gate.y != 0u && !floor_kept(gate, in.word) {
        dynamic = gated_glow(gate, lights, bumped, p, GLOW_TIGHT);
        lights = 0u;
    }
    if (PROBE & 524288u) != 0u && gate.y != 0u && !floor_kept(gate, in.word) {
        var left = gate.x & select((1u << lights) - 1u, 0xFFFFFFFFu, lights >= 32u);
        while left != 0u {
            let i = firstTrailingBit(left);
            left &= left - 1u;
            let added = gated_light(gate, i, bumped, p);
            if any(added != vec3<f32>(0.0)) {
                dynamic += added * blast_lit(frame.shadow, frame.lights[2u * i].xyz, p, bumped);
            }
        }
        lights = 0u;
    }
    for (var i = 0u; i < lights; i++) {
        if gate.y != 0u && !floor_kept(gate, in.word) {
            if (PROBE & 262144u) != 0u {
                let added = gated_light(gate, i, bumped, p);
                if any(added != vec3<f32>(0.0)) {
                    dynamic += added * blast_lit(frame.shadow, frame.lights[2u * i].xyz, p, bumped);
                }
                continue;
            }
            if (PROBE & 65536u) != 0u {
                dynamic += gated_light(gate, i, bumped, p);
                continue;
            }
            dynamic += gated_light(gate, i, bumped, p) * blast_lit(frame.shadow, frame.lights[2u * i].xyz, p, bumped);
            continue;
        }
        let light = frame.lights[2u * i];
//[[box]]
        let d = light.xyz - in.centre;
        if any(abs(d) > vec3<f32>(light.w)) {
            continue;
        }
        let length_d = length(d);
        if length_d <= EPSILON {
            continue;
        }
        // One-sided (Q10), by the normal turned to the eye.
        dynamic += frame.lights[2u * i + 1u].xyz * max(dot(bumped, d) / length_d, 0.0);
//[[falloff]]
        // At the fragment rather than the face's centre.
        let d = light.xyz - p;
        let reach = light_reach(d, light.w);
        let length_d = length(d);
        if reach <= 0.0 || length_d <= EPSILON {
            continue;
        }
        dynamic += frame.lights[2u * i + 1u].xyz * max(dot(bumped, d) / length_d, 0.0) * reach
            * blast_lit(frame.shadow, light.xyz, p, bumped);
//[[end]]
    }
    dynamic += searchlight(frame.shadow, p, bumped);
    // **The street lamps** on a wall (the city uplift); none on what faces
    // up, which the lamps' pools light.
    if (PROBE & 4u) == 0u {
        dynamic += lamp_light(bumped, p) * (1.0 - smoothstep(0.5, 0.8, normalize(in.normal).y));
    }
    let level = (in.word >> DAMAGE_SHIFT) & 0xFu;
    let light = damaged(clamp(vec3<f32>(base) + dynamic, vec3<f32>(0.0), vec3<f32>(1.0)), level);
    debug_albedo = albedo.rgb;
    debug_normal = n;
    debug_bumped = bumped;
    debug_light = light;
    debug_mask = vec3<f32>(weight, select(0.0, 1.0, is_sheet(in)), turned_to_eye);
    // M8's views on a remade sheet's draw (M9, `MERCS_TERRAIN_VARIETY_DEBUG`):
    // 1 the parts' weights, 3 the texture samples taken (thirty-seconds in
    // red, green where the variety drew, blue 1 for a sheet), 4 the sheets
    // in one colour (a mask). The relief ground's mask (2) leaves them.
    if sheet_word != 0u {
        switch u32(material.variety_terms.w + 0.5) {
            case 1u: { variety_debug = vec4<f32>(debug_blend, 1.0); }
            case 3u: { variety_debug = vec4<f32>(samples / 32.0, select(0.0, 1.0, varied), 1.0, 1.0); }
            case 4u: { variety_debug = vec4<f32>(0.0, 1.0, 1.0, 1.0); }
            default: { variety_debug = vec4<f32>(0.0); }
        }
    }
    // Linear light's exposure (T5) on the scene's light, where it is asked.
    var shade = light;
    if LINEAR_LIGHT && EXPOSURE != 0.0 {
        shade = exposed(light);
    }
    // **What glows** (T3e): a texel the recipe lights is drawn at least at
    // its level of the albedo, whatever the scene's light, as the original's
    // 8-bit light ramps leave their fixed entries (ADR 0047 decision 12).
    let held = max(shade, vec3<f32>(clamp((1.0 - orm_texel.a) * material.glow.x, 0.0, 1.0)));
    emitted = albedo.rgb * (held - shade);
    var lit = albedo.rgb * held;
    // Under linear light the maps' colours arrive decoded (their sRGB
    // bindings); otherwise they are the stored bytes, decoded here for the
    // linear terms.
    var linear_albedo = albedo.rgb;
    var emission = glow;
    if !LINEAR_LIGHT && (PROBE & 128u) == 0u {
        linear_albedo = srgb_decode(albedo.rgb);
        emission = srgb_decode(glow);
    }
    var shine = vec3<f32>(0.0);
    if (PROBE & 8u) == 0u {
        shine = highlight(bumped, p, linear_albedo, orm);
    }
    if shadow_lit < 1.0 {
        shine *= shadow_lit;
    }
    let extra = shine * material.flags.y + emission * material.flags.z;
    if LINEAR_LIGHT || (PROBE & 128u) != 0u {
        lit = lit + extra;
    } else {
        lit = srgb_encode(srgb_decode(lit) + extra);
    }
    // P9: ice's slight sheen, on its shallow layer (none on any other).
    if (PROBE & 2048u) == 0u {
        lit = ice_sheen(lit, p, bumped, orm, 1.0 - weight);
    }
    if (PROBE & 16u) == 0u {
        lit = window_response(lit, p, bumped, glass, selected_window, orm.g);
    }
    return vec4<f32>(lit, albedo.a);
}

// **`shade` under the Enhanced look**: the same laws, with the texels'
// gradient taken here, ahead of any branch or discard, so the reduced levels
// can be chosen; an image's material where it has one; and under linear
// light the texel (decoded by its sRGB binding), a flat face's colour (lit
// in linear light by the vertex stage) and the fog in linear light, the
// result encoded at the end.
// Smooth remade sheets with original albedo retain the same SceneLight and
// point-light laws. Original faces keep their exact uploaded flat intensity.
fn smooth_sheet_light(in: Varyings) -> vec3<f32> {
    let n = normalize(in.smooth_normal);
    var base = vec3<f32>(frame.light.w + (1.0 - frame.light.w) * abs(dot(n, frame.light.xyz)) * frame.terms.x);
    if frame.authored[0].w > 0.5 { base = authored_fixed(n, in.centre, 1.0); }
    if shadow_lit < 1.0 {
        base = max(base - key_share(n) * (1.0 - shadow_lit), vec3<f32>(0.0));
    }
    var dynamic = vec3<f32>(0.0);
    let gate = draws[in.ids.y].gate;
    let p = fragment_at(in);
    let toward = select(n, -n, dot(n, p) > 0.0);
    var lights = min(u32(frame.terms.w), MAX_LIGHTS);
    if !POINT_LIGHTS {
        lights = 0u;
    }
    for (var i = 0u; i < lights; i++) {
        if gate.y != 0u {
            dynamic += gated_light(gate, i, toward, p) * blast_lit(frame.shadow, frame.lights[2u * i].xyz, p, toward);
            continue;
        }
        let source = frame.lights[2u * i];
//[[box]]
        let d = source.xyz - in.centre;
        let length_d = length(d);
        if all(abs(d) <= vec3<f32>(source.w)) && length_d > EPSILON {
            // One-sided (Q10), by the normal turned to the eye.
            dynamic += frame.lights[2u * i + 1u].xyz * max(dot(toward, d) / length_d, 0.0);
        }
//[[falloff]]
        // At the fragment.
        let d = source.xyz - p;
        let reach = light_reach(d, source.w);
        let length_d = length(d);
        if reach > 0.0 && length_d > EPSILON {
            dynamic += frame.lights[2u * i + 1u].xyz * max(dot(toward, d) / length_d, 0.0) * reach
                * blast_lit(frame.shadow, source.xyz, p, toward);
        }
//[[end]]
    }
    dynamic += searchlight(frame.shadow, p, toward);
    return damaged(clamp(base + dynamic, vec3<f32>(0.0), vec3<f32>(1.0)), (in.word >> DAMAGE_SHIFT) & 0xFu);
}

// **What the shadow leaves of a face lit at its vertices** (N18): its light,
// the key's share of it (the floor's by the ground's law), as a factor on
// the colour that light made.
fn vertex_shadowed(in: Varyings) -> vec3<f32> {
    return shadowed_light(in, vec3<f32>(in.intensity) / f32(1u << MODULATION_SHIFT));
}

// `vertex_shadowed` for the light `light` the face is drawn by.
fn shadowed_light(in: Varyings, light: vec3<f32>) -> vec3<f32> {
    var key = key_share(in.normal);
    if (in.word & FLOOR) != 0u && frame.authored[0].w > 0.5 {
        key = frame.authored[2].rgb * select(abs(frame.authored[1].y), 0.0, frame.authored[1].w > 0.5);
    }
    return shadow_ratio(light, key, shadow_lit);
}

// **The point lights by the fragment on an ordinary draw** (wave 5, D5, the
// owner's Q9): where the gate marks an ordinary draw (`z`), a face its
// vertex stage lit (a flat face, or an image with no material) takes the
// marked lights here, by the positive cosine to its normal turned to the
// eye, at the fragment's own place, so a long face no longer lights or goes
// out whole; its fixed light `base` is the vertex stage's, clamped and
// damaged as there. `w` is 0 where no light adds anything, and the face
// keeps the vertex stage's light to the bit.
fn ordinary_light(in: Varyings) -> vec4<f32> {
    let gate = draws[in.ids.y].gate;
    let unmarked = !POINT_LIGHTS || gate.z == 0u || gate.x == 0u || floor_kept(gate, in.word);
    let beam = SEARCHLIGHT && frame.shadow.blast_light.x < -2.0 && (in.word & SKY) == 0u && !is_sheet(in);
    if unmarked && !beam {
        return vec4<f32>(0.0);
    }
    let p = fragment_at(in);
    let n = normalize(in.normal);
    let toward = select(n, -n, dot(n, p) > 0.0);
    var dynamic = vec3<f32>(0.0);
    if beam {
        dynamic = searchlight(frame.shadow, p, toward);
        if unmarked {
            let intensity = vec3<f32>(in.intensity) / f32(1u << MODULATION_SHIFT);
            return vec4<f32>(min(intensity + dynamic, vec3<f32>(1.0)), select(0.0, 1.0, any(dynamic > vec3<f32>(0.0))));
        }
    }
    for (var i = 0u; i < min(u32(frame.terms.w), MAX_LIGHTS); i++) {
        // The strongest blast's light, where its cube hides the fragment.
        dynamic += gated_light(gate, i, toward, p) * blast_lit(frame.shadow, frame.lights[2u * i].xyz, p, toward);
    }
    if all(dynamic == vec3<f32>(0.0)) {
        return vec4<f32>(0.0);
    }
    let level = (in.word >> DAMAGE_SHIFT) & 0xFu;
    return vec4<f32>(damaged(clamp(in.base + dynamic, vec3<f32>(0.0), vec3<f32>(1.0)), level), 1.0);
}

// A flat face's colour under `light`, as the vertex stage makes it.
fn flat_lit(word: u32, light: vec3<f32>) -> vec3<f32> {
    let albedo = vec3<f32>(f32(word & 0xFFu), f32((word >> 8u) & 0xFFu), f32((word >> 16u) & 0xFFu));
    if LINEAR_LIGHT {
        if EXPOSURE != 0.0 {
            return srgb_decode(albedo / 255.0) * exposed(light);
        }
        return srgb_decode(albedo / 255.0) * light;
    }
    return floor(albedo * light) / 255.0;
}

// **The horizon's fragment** (`HORIZON`): past the fog's end every face's
// colour is the fog's (`FOG_EXIT`), so the original's face shows that, and
// nearer it nothing, the remade cells there drawing what is seen.
fn horizon_fog(in: Varyings) -> vec4<f32> {
    if frame.fog.z < 0.5 || frame.fog.x <= 0.0 || in.about.w < frame.fog.x {
        discard;
    }
    if LINEAR_LIGHT {
        return vec4<f32>(srgb_encode(srgb_decode(frame.fog_colour.rgb)), 1.0);
    }
    return vec4<f32>(frame.fog_colour.rgb, 1.0);
}

// **The craters on a world face** (ADR 0125, `craters.wgsl`): a terrain
// sheet's, a road's or any face that faces up more than 60 degrees from
// the wall, where a crater pressed into ground at its height reaches. No
// parallax here (the relief ground's `cratered` has one): the face's light
// bent by the bowl's slope, as the relief ground's image look takes it
// (the bent normal's term over the face's own), then the scorch and the
// cavity. `colour` as the face was lit, before the fog. Since 2026-11-04
// the churned dirt in the bowl over the face's own colour
// (`crater_dirt_over`, its light the lit colour's over the face's albedo),
// where a pixel covers `footprint` world units.
fn cratered_face(in: Varyings, colour: vec3<f32>, footprint: f32) -> vec3<f32> {
    let n = normalize(select(in.normal, in.smooth_normal, in.smooth_sheet > 0.5));
    if n.y < 0.5 {
        return colour;
    }
    let p = fragment_at(in);
    // The parallax (since 2026-11-04): the view's ray carried on into the
    // bowl, whose field (its dirt, its slope, its scorch) is read there;
    // the face's own texels stay (the dirt covers the bowl).
    let field = crater_hit_at(p.xz - frame.craters.xy, p, CRATER_CELL, frame.craters.z + p.y, true, CRATER_PRINTS_NONE).field;
    if !field.near {
        return colour;
    }
    let slope = vec3<f32>(field.bent.x, 0.0, field.bent.y);
    let bent = normalize(n / n.y - slope);
    let ambient = frame.light.w;
    let plain = ambient + (1.0 - ambient) * abs(dot(n, frame.light.xyz)) * frame.terms.x;
    let pressed = ambient + (1.0 - ambient) * abs(dot(bent, frame.light.xyz)) * frame.terms.x;
    var out = crater_dirt_over(colour, debug_albedo, field, footprint, LINEAR_LIGHT);
    out *= clamp(pressed / max(plain, 0.05), 0.5, 1.5);
    let soot = select(srgb_encode(CRATER_SOOT), CRATER_SOOT, LINEAR_LIGHT);
    out = mix(out, out * soot, field.scorch * (1.0 - crater_dirt_soot(debug_albedo, LINEAR_LIGHT) * field.dirt)) * (1.0 - field.cavity);
    return out;
}

fn shade_enhanced(in: Varyings) -> vec4<f32> {
    emitted = vec3<f32>(0.0);
    debug_albedo = in.colour;
    debug_normal = in.normal;
    debug_bumped = in.normal;
    debug_light = vec3<f32>(in.intensity) / f32(1u << MODULATION_SHIFT);
    debug_mask = vec3<f32>(0.0);
    debug_blend = vec3<f32>(0.0);
    if (PROBE & 16384u) != 0u {
        return vec4<f32>(in.colour * 0.5 + vec3<f32>(0.25), 1.0);
    }
    let uv = texels(in);
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    let px = dpdx(fragment_at(in));
    let py = dpdy(fragment_at(in));
    // **Wholly in the fog** (`FOG_EXIT`): past `frame.fog.x` the fog's
    // visibility is 0 under every curve, its fraction 1, and the colour the
    // fog leaves is the fog's plus what glows through it; nothing glows
    // through where the face has no material, its material no glow, or its
    // fog covers its glow. So such a face of an opaque pipeline is the fog,
    // however its material would have lit it: the remade sheets' far levels,
    // hundreds of thousands of triangles on `sig2scn1`, shaded in full for
    // the fog to take all of it.
    if FOG_EXIT && !KEYED && SHADING_DEBUG == 0u && frame.fog.z > 0.5 && frame.fog.x > 0.0
        && in.about.w >= frame.fog.x && draws[in.ids.y].gate.w != 2u
        && ((in.word & TEXTURED) == 0u || material.flags.x <= 0.5 || material.glow.x <= 0.0
            || material.glow.y >= 1.0) {
        if LINEAR_LIGHT {
            return vec4<f32>(srgb_encode(srgb_decode(frame.fog_colour.rgb)), 1.0);
        }
        return vec4<f32>(frame.fog_colour.rgb, 1.0);
    }
    // **The key light's visibility here** (N18), which the light laws below
    // take the key's share away by; left at 1, and the map not read, where
    // this view has no shadows and on the animated sky channel.
    if frame.shadow.params.x > 0.5 && (in.word & SKY) == 0u && (PROBE & 1u) == 0u {
        shadow_lit = shadow_visibility(frame.shadow, fragment_at(in), in.normal);
    }
    var colour: vec4<f32>;
    var textured = (in.word & TEXTURED) != 0u;
    var materialled = material.flags.x > 0.5;
    if FACES != 0u {
        textured = FACES != 3u;
        materialled = FACES == 1u;
    }
    if textured {
        if materialled {
            variety_debug = vec4<f32>(0.0);
            colour = with_material(in, uv, gx, gy, px, py);
            // M9: a remade sheet in one of M8's debug views.
            if variety_debug.w > 0.5 {
                return vec4<f32>(variety_debug.rgb, 1.0);
            }
        } else {
            let texel = sample_image(uv, gx, gy);
            let full = f32(1u << MODULATION_SHIFT);
            colour = vec4<f32>(texel.rgb * vec3<f32>(in.intensity) / full, texel.a);
            debug_albedo = texel.rgb;
            if LINEAR_LIGHT && EXPOSURE != 0.0 {
                colour = vec4<f32>(texel.rgb * exposed(vec3<f32>(in.intensity) / full), texel.a);
            }
            // An ordinary draw's lights by the fragment (Q9), held to the
            // stage's 8.8 steps.
            let lit = ordinary_light(in);
            var intensity = vec3<f32>(in.intensity) / full;
            if lit.w > 0.5 {
                let steps = floor(lit.rgb * full);
                intensity = steps / full;
                debug_light = intensity;
                colour = vec4<f32>(texel.rgb * steps / full, texel.a);
                if LINEAR_LIGHT && EXPOSURE != 0.0 {
                    colour = vec4<f32>(texel.rgb * exposed(intensity), texel.a);
                }
            }
            if is_sheet(in) {
                var light = smooth_sheet_light(in);
                debug_normal = normalize(in.smooth_normal);
                debug_bumped = debug_normal;
                debug_light = light;
                debug_mask = vec3<f32>(0.0, 1.0, 0.0);
                if LINEAR_LIGHT && EXPOSURE != 0.0 { light = exposed(light); }
                colour = vec4<f32>(texel.rgb * light, texel.a);
            } else if shadow_lit < 1.0 {
                colour = vec4<f32>(colour.rgb * shadowed_light(in, intensity), colour.a);
            }
        }
        if KEYED && colour.a == 0.0 {
            discard;
        }
        if !KEYED {
            colour.a = 1.0;
        }
    } else {
        colour = vec4<f32>(in.colour, 1.0);
        var light = vec3<f32>(in.intensity) / f32(1u << MODULATION_SHIFT);
        // An ordinary draw's lights by the fragment (Q9).
        let lit = ordinary_light(in);
        if lit.w > 0.5 {
            light = lit.rgb;
            debug_light = light;
            colour = vec4<f32>(flat_lit(in.word, light), 1.0);
        }
        if shadow_lit < 1.0 {
            colour = vec4<f32>(colour.rgb * shadowed_light(in, light), 1.0);
        }
    }
    // The craters on a face that faces up (ADR 0125), before the fog.
    if frame.craters.w > 0.5 && (in.word & SKY) == 0u && (PROBE & 1048608u) == 0u {
        colour = vec4<f32>(cratered_face(in, colour.rgb, max(length(px), length(py))), colour.a);
    }
    // The holes blown in a building's face (ADR 0125), before the fog.
    if frame.holes.w > 0.5 && (in.word & SKY) == 0u && (PROBE & 2097184u) == 0u {
        colour = vec4<f32>(holed_face(in, colour.rgb), colour.a);
    }
    if SHADING_DEBUG != 0u && (in.word & SKY) == 0u {
        return vec4<f32>(debug_channel(normalize(in.normal)), colour.a);
    }
    if frame.fog.z > 0.5 && (PROBE & 4096u) == 0u {
        var fraction: f32;
        if frame.fog.x > 0.0 {
            fraction = clamp(1.0 - fog_visibility(in.about.w) * frame.fog.y, 0.0, 1.0);
        } else {
            let byte = floor(clamp(frame.fog.y * 255.0, 0.0, 255.0));
            fraction = (255.0 - byte) / 255.0;
        }
        var fog = frame.fog_colour.rgb;
        if LINEAR_LIGHT {
            fog = srgb_decode(fog);
        }
        // What glows shows through the fog when the material says so.
        let through = emitted * (1.0 - material.glow.y);
        var fogged = mix(max(colour.rgb - through, vec3<f32>(0.0)), fog, fraction);
        // The mist's layer of fog (ADR 0207), nearer the eye than the depth
        // fog's colour, toward its own.
        let share = fog_layer_share(frame.fog_layer, in.about.xyz);
        if share > 0.0 {
            var mist = fog_layer_mist(frame.fog_layer, in.about.xyz);
            if LINEAR_LIGHT {
                mist = fog_layer_mist_linear(frame.fog_layer, in.about.xyz);
            }
            fogged = mix(fogged, mist, share);
        }
        colour = vec4<f32>(fogged + through, colour.a);
    }
    if LINEAR_LIGHT {
        colour = vec4<f32>(srgb_encode(colour.rgb), colour.a);
    }
    return colour;
}

// **A keyed face cast into the shadow map** (N18) where its texel is drawn:
// the pixel's ray (parallel, the light camera being orthographic) met with
// the triangle's plane, read off its map as `planar_texels` reads it, and a
// texel with no alpha casts nothing, as it draws nothing.
@fragment
fn fs_shadow_keyed(in: Varyings) {
    let ndc = vec2<f32>(
        (in.clip.x - frame.viewport.x) / frame.viewport.z * 2.0 - 1.0,
        1.0 - (in.clip.y - frame.viewport.y) / frame.viewport.w * 2.0,
    );
    let near = frame.ray * vec4<f32>(ndc, -1.0, 1.0);
    let far = frame.ray * vec4<f32>(ndc, 1.0, 1.0);
    let origin = near.xyz / near.w;
    let along = far.xyz / far.w - origin;
    let across = dot(in.plane, along);
    var t = 0.0;
    if across != 0.0 {
        t = dot(in.plane, in.at - origin) / across;
    }
    let offset = origin + along * t - in.at;
    var uv = in.uv + vec2<f32>(dot(in.map_u, offset), dot(in.map_v, offset));
    if (in.word & REBASED) != 0u {
        uv.y = (uv.y - in.rebase.x) / in.rebase.y;
    }
    if (in.word & TEXTURED) != 0u {
        // A face drawn in a remade material casts by that material's alpha,
        // as `with_material` draws it (P10: a redrawn decal's own cut-out);
        // a world-mapped (paired) one, and every other, by its image's.
        // The material's compressed alpha is cut at half, as its keyed edge
        // is drawn: a clear block's encoding leaves a few levels in it.
        var clear = textureSampleLevel(image, image_sampler, uv, 0.0).a == 0.0;
        if material.flags.x > 0.5 && material.slope.w <= 0.5 {
            clear = textureSampleLevel(material_albedo, material_sampler, uv, 0.0).a < 0.5;
        }
        if clear {
            discard;
        }
    }
}

//{{end}}
@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
//{{nearest}}
    return shade(in);
//{{linear}}
    return shade(in);
//{{enhanced}}
    if HORIZON {
        return horizon_fog(in);
    }
    return shade_enhanced(in);
//{{end}}
}

struct OffsetOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// **The floor's depth offset**, the device's `fs_offset` to the letter: the
// depth written as `depth + steps × (one step + the larger screen
// gradient)`, the gradient taken before `shade` can discard.
@fragment
fn fs_offset(in: Varyings) -> OffsetOutput {
    let gradient = max(abs(dpdx(in.clip.z)), abs(dpdy(in.clip.z)));
    var out: OffsetOutput;
//{{nearest}}
    out.colour = shade(in);
//{{linear}}
    out.colour = shade(in);
//{{enhanced}}
    out.colour = shade_enhanced(in);
//{{end}}
    out.depth = clamp(in.clip.z + OFFSET_STEPS * (DEVICE_DEPTH_STEP + gradient), 0.0, 1.0);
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

// **The key light's share of a face's fixed light** (N18): what
// `authored_fixed` (or the stand-in's law) gave it from the key, the first
// authored light, which the shadow map hides.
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

// **The world's opaque faces' depth drawn first** (lane city-gpu,
// `MERCS_WORLD_PREPASS`, `world.rs`): `vs_main`'s corners, no colour, so the
// shaded faces after it run their fragment shader on the nearest alone.
@fragment
fn fs_prepass() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
