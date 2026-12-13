// **A cockpit interior** (ADR 0044, step 4): the kit's review recipe
// (`tools/remake/cockpit_kit.py`'s `worn`, `cockpit_bake.py`'s preview)
// painted per fragment, lit by the mission's law. See `interior.rs`.

struct Frame {
    // The projection times the view's rotation, into the cockpit pass's
    // slice of the depth range.
    view_projection: mat4x4<f32>,
    // Three rows a part, `[linear | translation]` about the eye: the
    // interior, the throttle's lever, the stick's grip, the glass.
    parts: array<vec4<f32>, 12>,
    // The sun's direction of travel, and the mission's ambient.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: the directional share; y: the highlight; z, w: how much of the
    // ambient reaches where the sky is shut and where it is open.
    law: vec4<f32>,
    // What the glass reflects, linear; the sky's w: how bright it is
    // outside (`interior.rs`, `outside_level`), which the daylight goes by;
    // the ground's w: 1 where the sun is shadowed by its tile 0.
    sky: vec4<f32>,
    ground: vec4<f32>,
    // x: the point lights' count; y: the share of them the interior takes;
    // z: the share of one the pilot sees that bounces through it all; w: 1
    // draws their reach in place of the surface (`shadow_view`).
    dynamic: vec4<f32>,
    // Each shadow tile's projection from about the eye (`interior.rs`,
    // `shadow_projection`).
    shadows: array<mat4x4<f32>, 4>,
    // Two rows a point light: where it is about the eye and its box's
    // half-side, then its colour and its shadow tile.
    lights: array<vec4<f32>, 64>,
    // x: the interior's own lights' count; y: the share of their light it
    // takes, z: of the layout's own lights'; w: how strongly its lit faces
    // glow round them.
    inside: vec4<f32>,
    // Three rows a light of its own (`interior.rs`, `Practical`), in the
    // frame's axes: where and its area, which way it faces and its reach
    // squared, its flux and whether it is the layout's own.
    practicals: array<vec4<f32>, 144>,
    // **Each instrument channel's light** (`interior.rs`, the plan's step
    // 5), 0 a face on none: xyz the colour it is lit in (x below zero its
    // authored one), w its level.
    channels: array<vec4<f32>, 128>,
    // **The displays' scanlines** (`InteriorScanlines`, E6): x the clock,
    // seconds; y how dark a line is; z the roll's period, seconds; w how
    // much its band brightens.
    scanlines: vec4<f32>,
    // Each display's rectangle of the screen atlas, u0 v0 u1 v1, an empty
    // slot all zero; and its state (`InteriorScreenEffect`): x the noise,
    // y the tear's offset, a share of the width, z where the tear is, w how
    // much of the picture shows.
    screen_rects: array<vec4<f32>, 8>,
    screen_effects: array<vec4<f32>, 8>,
    // x: how much of each display's signal is lost (`signal_lost`).
    screen_signals: array<vec4<f32>, 8>,
    // **The sparks and the smoke** (`InteriorDamage`): x the clock, seconds;
    // y the burst's age, seconds; z its strength; w its seed. Then x the
    // smoke's thickness.
    damage: array<vec4<f32>, 2>,
    // **The lights each cell of the interior can take** (ADR 0149,
    // `interior.rs`, `Cells`): x and y the practicals (a bit each, the
    // first 32 in x), z the mission's point lights; a fragment's loops go
    // over its cell's alone, every light left out one that adds nothing
    // there.
    cells: array<vec4<u32>, 64>,
    // **The world's shadow terms** (G7): the view's (`shadow_terms.wgsl`,
    // appended with `shadow_receive.wgsl`), a count of none where no map is
    // read; the ambient's w the lift (`world_key_seen`), none to leave the
    // interior to its own sun tiles.
    world_shadow: ShadowTerms,
};

struct Surfaces {
    // Three rows a surface: its paint and roughness, the bare metal under
    // it and the paint's metallic, its wear, its grime and its finish's
    // roughness (0 the kit's) and kind (0 metal, 1 plastic, 2 cloth).
    s: array<vec4<f32>, 72>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> surfaces: Surfaces;
@group(0) @binding(2) var maps: sampler;
@group(0) @binding(3) var occlusion_map: texture_2d<f32>;
@group(0) @binding(4) var decal_map: texture_2d<f32>;
@group(0) @binding(5) var tile_map: texture_depth_2d;
@group(0) @binding(6) var tile_compare: sampler_comparison;
// The screens and the driven lamps' legends as the game draws them, the
// decals' own placeholders where it has not.
@group(0) @binding(7) var screen_map: texture_2d<f32>;
// **The paint's mottle, baked** (ADR 0149, `interior_paint.wgsl`): in the
// occlusion atlas's layout, read at its finest level.
@group(0) @binding(8) var paint_map: texture_2d<f32>;

// Whether `fs_main` reads the mottle from `paint_map` or takes its noise
// (`interior.rs`, `PAINT`).
override PAINT_BAKED: bool = true;
// Whether `lit_by` reads a shadow tile by four gathers or nine filtered
// taps (`interior.rs`, `SHADOW_TAPS`).
override TILE_GATHER: bool = true;
// Which glass `fs_glass` shades (`interior.rs`, `GLASS_LEVER`, a diagnostic):
// bit 1 the canopy, bit 2 the display covers; both, the look.
override GLASS_KEEP: u32 = 3u;
// Whether a display cover takes its lights by `cover_glints` (`interior.rs`,
// `COVER_LIGHTS`) or by `light_at`, as before.
override COVER_GLINTS: bool = false;
// The least glint a cover reads a shadow for: under a sixth of a level of
// the frame at its darkest.
const GLINT_LEAST: f32 = 0.00005;

const EDGE: u32 = 256u;
const PART_SHIFT: u32 = 9u;
const CHANNEL_SHIFT: u32 = 16u;
const SURFACES: u32 = 24u;
const MAX_LIGHTS: u32 = 32u;
const MAX_PRACTICALS: u32 = 48u;
// The share of a shortened light's squared reach it fades out over
// (`interior.rs`, `LIGHT_REACH`).
const PRACTICAL_FADE: f32 = 0.4;
const MAX_CHANNELS: u32 = 128u;
const MAX_CELLS: u32 = 64u;
const COVER: u32 = 4096u;
// The kit's review sun (`cockpit_kit.py`, energy 3): the irradiance the
// law's full intensity stands for, so a lamp's strength means what it
// meant in the kit's renders.
const SUN_IRRADIANCE: f32 = 3.0;
// What the cockpit's own dim metal mirrors back, linear, as bright as it is
// outside (at least a little, so its lamps' metal still reads at night).
const INSIDE_MIRROR: f32 = 0.02;
// A display cover: polished, and nearly clear head on.
const COVER_ROUGH: f32 = 0.08;
const COVER_ALPHA: f32 = 0.02;
// The glow: its brightest, added at the face's edge (a share of full), and
// the veil over the face itself against that.
const GLOW_HALO: f32 = 0.3;
const GLOW_VEIL: f32 = 0.15;
// The shadow atlas's tiles a side, and one tile's texels a side.
const SHADOW_TILES: f32 = 2.0;
const SHADOW_TEXELS: f32 = 1024.0;
// How far a fragment is moved along its normal before it is tested, and
// how much nearer the light it must still be than what the tile holds:
// about a texel (0.41 units) against acne on the face itself.
const SHADOW_OFFSET: f32 = 0.5;
const SHADOW_BIAS: f32 = 0.0008;
// The lit kinds, after the kit's thirteen paints.
const GLOW: u32 = 13u;
const DECAL: u32 = 14u;
const PRINT: u32 = 15u;
const SCREEN: u32 = 16u;
// `cockpit_bake.py`'s: a chamfer's wear against the review's, and the
// grime's colour.
const EDGE_WEAR: f32 = 0.7;
const GRIME: vec3<f32> = vec3<f32>(0.012, 0.011, 0.009);
// The dark face behind a lens or a screen.
const LENS: vec3<f32> = vec3<f32>(0.005, 0.006, 0.006);
// **The displays' scanlines and damage** (E6): the slots, every how many
// rows a line falls, the roll band's half-height as a share of the display,
// the tear band's, how many times a second the noise changes, how much it
// moves a row's brightness and how bright its specks are.
const MAX_SCREEN_EFFECTS: u32 = 8u;
const SCANLINE_PERIOD: u32 = 3u;
const ROLL_BAND: f32 = 0.12;
const TEAR_HALF: f32 = 0.06;
const NOISE_RATE: f32 = 30.0;
const NOISE_LINE: f32 = 1.0;
const NOISE_SPECK: f32 = 0.3;
// The specks' share at a full blow (it grows as the noise squared): one
// texel in thirty-three, down from one in seven (the owner, 2026-10-02).
const NOISE_SPECKS: f32 = 0.03;
// How far the whole display dips at most, frame to frame.
const NOISE_DIP: f32 = 0.35;
// **A blow's jolt** (`shaken_picture`): rows a block, the largest pull a
// share of the width (at the noise's peak, the draw cubed), and the
// colours' split against the lost signal's.
const HIT_SHIFT_ROWS: f32 = 6.0;
const HIT_SHIFT: f32 = 0.05;
const HIT_SPLIT: f32 = 0.8;
const NOISE_DEPTH: f32 = 0.95;
// **A lost signal** (`signal_lost`): the snow's grain in display texels, its
// tint and level, a streak's; the picture's share left at a wholly lost
// signal; the colours' split and the sync's jitter and wave, shares of the
// width; where the roll begins and how many displays a second it rolls; and
// how much of a blow's disturbance a wholly lost signal brings.
// **Revised at the owner's look, 2026-10-02**, "more like" the hit reaction
// "with a lot less of the white static": the snow from 0.85 to a dim grain
// of 0.22, the streaks from 0.6 to 0.3, the picture left from 0.22 to 0.5,
// the jolt from 0.03 to 0.06, and the hit's terms shared (`LOST_SHAKE`).
const SNOW_GRAIN: f32 = 2.0;
const SNOW_TINT: vec3<f32> = vec3<f32>(0.72, 0.95, 0.8);
const SNOW_LEVEL: f32 = 0.22;
const SNOW_CURVE: f32 = 1.6;
const STREAK_LEVEL: f32 = 0.3;
const GHOST: f32 = 0.5;
const CHROMA_SPLIT: f32 = 0.008;
const SYNC_JITTER: f32 = 0.06;
const SYNC_WAVE: f32 = 0.004;
const LOST_SHAKE: f32 = 0.85;
const ROLL_FROM: f32 = 0.6;
const ROLL_SPEED: f32 = 0.45;

struct Corner {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) decal: vec2<f32>,
    @location(4) glow: vec4<f32>,
    @location(5) word: u32,
    // Its cell (`interior.rs`, `Cells`).
    @location(6) cell: u32,
};

struct Varyings {
    // Invariant: the depth pass (`fs_depth`) and the shaded one must place
    // every corner at the same depth to the bit, or an equal test fails.
    @builtin(position) @invariant clip: vec4<f32>,
    // About the eye, in the world's axes.
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // The model's own, in Blender's axes, where the kit's noise was laid.
    @location(2) rest: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) decal: vec2<f32>,
    @location(5) glow: vec4<f32>,
    @location(6) @interpolate(flat) word: u32,
    // Every corner's cell's box holds each face it is a corner of, so
    // whichever corner a face takes it from holds the fragment.
    @location(7) @interpolate(flat) cell: u32,
};

// A corner placed about the eye by its part's rows.
fn placed(corner: Corner) -> vec3<f32> {
    let part = (corner.word >> PART_SHIFT) & 3u;
    let p = vec4<f32>(corner.position, 1.0);
    return vec3<f32>(dot(frame.parts[part * 3u], p), dot(frame.parts[part * 3u + 1u], p), dot(frame.parts[part * 3u + 2u], p));
}

// **The shadow caster**: the opaque parts into the tile the instance names.
@vertex
fn vs_shadow(corner: Corner, @builtin(instance_index) tile: u32) -> @builtin(position) vec4<f32> {
    return frame.shadows[min(tile, 3u)] * vec4<f32>(placed(corner), 1.0);
}

// **The shadow caster from the welded stream** (`MERCS_COCKPIT_CASTER`,
// `interior.rs`'s `caster_mesh`): a corner is its place and its part alone,
// and this is `placed`'s arithmetic on the two.
struct CasterCorner {
    @location(0) position: vec3<f32>,
    @location(5) word: u32,
};

@vertex
fn vs_caster(corner: CasterCorner, @builtin(instance_index) tile: u32) -> @builtin(position) vec4<f32> {
    let part = (corner.word >> PART_SHIFT) & 3u;
    let p = vec4<f32>(corner.position, 1.0);
    let at = vec3<f32>(dot(frame.parts[part * 3u], p), dot(frame.parts[part * 3u + 1u], p), dot(frame.parts[part * 3u + 2u], p));
    return frame.shadows[min(tile, 3u)] * vec4<f32>(at, 1.0);
}

@vertex
fn vs_main(corner: Corner) -> Varyings {
    let part = (corner.word >> PART_SHIFT) & 3u;
    let r0 = frame.parts[part * 3u];
    let r1 = frame.parts[part * 3u + 1u];
    let r2 = frame.parts[part * 3u + 2u];
    let at = placed(corner);
    var out: Varyings;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.position = at;
    out.normal = vec3<f32>(dot(r0.xyz, corner.normal), dot(r1.xyz, corner.normal), dot(r2.xyz, corner.normal));
    out.rest = vec3<f32>(corner.position.x, -corner.position.z, corner.position.y);
    out.uv = corner.uv;
    out.decal = corner.decal;
    out.glow = corner.glow;
    out.word = corner.word;
    out.cell = corner.cell;
    return out;
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn ramp(x: f32, from_min: f32, from_max: f32) -> f32 {
    return clamp((x - from_min) / (from_max - from_min), 0.0, 1.0);
}

// A turn about x, y and z in that order, as Blender's mapping takes it.
fn turned(p: vec3<f32>, a: vec3<f32>) -> vec3<f32> {
    let sx = sin(a.x);
    let cx = cos(a.x);
    let sy = sin(a.y);
    let cy = cos(a.y);
    let sz = sin(a.z);
    let cz = cos(a.z);
    let px = vec3<f32>(p.x, p.y * cx - p.z * sx, p.y * sx + p.z * cx);
    let py = vec3<f32>(px.x * cy + px.z * sy, px.y, -px.x * sy + px.z * cy);
    return vec3<f32>(py.x * cz - py.y * sz, py.x * sz + py.y * cz, py.z);
}

// **GGX**, `remade.wgsl`'s highlight: the specular reflectance toward the
// eye of light arriving along `l`, times its cosine.
fn ggx(n: vec3<f32>, view: vec3<f32>, l: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let h = normalize(view + l);
    let nv = max(dot(n, view), 0.001);
    let nl = max(dot(n, l), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(view, h), 0.0);
    let roughness = clamp(rough, 0.08, 1.0);
    let a2 = pow(roughness, 4.0);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265 * denominator * denominator, 0.000001);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let geometry = (nv / (nv * (1.0 - k) + k)) * (nl / max(nl * (1.0 - k) + k, 0.00001));
    return fresnel * distribution * geometry / max(4.0 * nv * max(nl, 0.001), 0.001) * nl;
}

// What a surface is under its light: its colour, the reflectance of its
// finish at normal incidence, its roughness, and how much of the light it
// mirrors at all (none for cloth).
struct Material {
    base: vec3<f32>,
    f0: vec3<f32>,
    rough: f32,
    shine: f32,
};

// The light on a fragment: `diffuse` the intensity the paint's bytes are
// multiplied by, as the mission's law has it; `specular` linear radiance
// added over it.
struct Lit {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
};

// **The light on a fragment.** The mission's law (`raster::intensity_channels`,
// `remade.wgsl`'s `intensity`): the ambient taken down by the near occlusion
// and shared out by how much of the sky the texel sees, and the sun only as
// far as it sees the sky (or, shadowed, where its tile says it reaches),
// clamped at the terminator; both as bright as it is outside
// (`frame.sky.w`). Then each point light by its box and cosine
// (`raster::PointLight::term`), coloured, **where its shadow tile says the
// light reaches the point** through the canopy, and where the pilot sees
// it, a share of it over everything, as its bounce. Then **the interior's
// own lights** (`interior.rs`, `Practical`): each a flat emitter, its flux
// over the distance squared softened by its size, by the cosine it leaves
// at and the one it arrives at, and taken down by the near occlusion, in
// the law's units, where the kit's review sun (SUN_IRRADIANCE) is one.
// Neither kind of light is scaled by the outside, so at night they light it
// from dark. Each light's GGX highlight goes into `specular`.
fn light_at(n: vec3<f32>, p: vec3<f32>, near: f32, sky: f32, m: Material, cell: u32) -> Lit {
    let view = normalize(-p);
    let ambient = frame.light.w;
    let share = mix(frame.law.z, frame.law.w, sky);
    let lambert = max(dot(-n, frame.light.xyz), 0.0);
    // **The sun where its tile says it reaches**, through the canopy past
    // the frame and the pieces as the Mech stands to it now; else by the
    // sky the texel sees, baked and fixed to the Mech.
    var sun = sky;
    if frame.ground.w > 0.5 {
        sun = select(0.0, lit_by(0u, p + n * SHADOW_OFFSET), lambert > 0.0);
    }
    var fixed = vec3<f32>((ambient * near * share + (1.0 - ambient) * lambert * frame.law.x * sun) * frame.sky.w);
    if frame.authored[0].w > 0.5 {
        fixed = frame.authored[0].rgb * near * share + (authored_fixed(n, p, 0.0) * sun);
    }
    var out: Lit;
    out.specular = ggx(n, view, -frame.light.xyz, m.f0, m.rough) * (1.0 - ambient) * frame.law.x * frame.law.y * sun * frame.sky.w;
    if frame.authored[0].w > 0.5 {
        out.specular = ggx(n, view, -frame.light.xyz, m.f0, m.rough) * frame.authored[2].rgb * frame.law.y * sun;
    }
    // **And where the world's shadow lets it in** (G7): the key light's
    // share taken away by what of it the world's map hides, as the world's
    // receivers take it (its ambient, its fill, every point light and its
    // own lamps kept). One where no map is read or the key is wholly seen,
    // and the interior is drawn as before, to the bit.
    var key = vec3<f32>((1.0 - ambient) * lambert * frame.law.x * sun * frame.sky.w);
    if frame.authored[0].w > 0.5 {
        key = frame.authored[2].rgb * max(dot(n, -frame.authored[1].xyz), 0.0) * sun;
    }
    // **The map read only where the key light lands** (the M2's frame,
    // 2026-10-28): a face turned from it, or in the interior's own sun
    // shadow, has no key and no highlight for the world to take away, so
    // its pixel is the same unread; the read cost about 4 ms a frame there.
    if any(key > vec3<f32>(0.0)) || any(out.specular > vec3<f32>(0.0)) {
        let world = world_key_seen(p);
        if world < 1.0 {
            fixed = max(fixed - key * (1.0 - world), vec3<f32>(0.0));
            out.specular *= world;
        }
    }
    var dynamic = vec3<f32>(0.0);
    var glints = vec3<f32>(0.0);
    // **Each shadow tile looked up once** (2026-10-12): lights within a few
    // degrees share a tile (`interior.rs`, `SHADOW_SLOTS`), and `lit_by`
    // answers the same for the same tile at the same point, so a fragment
    // keeps each tile's answer for the lights after it rather than taking
    // nine compare taps again; negative is not yet asked. The same values in
    // the same order, so every pixel is as it was.
    var seen_by = array<f32, 4>(-1.0, -1.0, -1.0, -1.0);
    // **Only the lights the fragment's cell can take** (ADR 0149), in their
    // order: a light the CPU left out of the cell's bits is out of reach of
    // its every point, so it added nothing, and the sums are as they were.
    let lights_of = frame.cells[min(cell, MAX_CELLS - 1u)];
    let count = min(u32(frame.dynamic.x), MAX_LIGHTS);
    for (var left = lights_of.z; left != 0u; left &= left - 1u) {
        let i = firstTrailingBit(left);
        if i >= count {
            break;
        }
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
        let colour = frame.lights[i * 2u + 1u];
        let tile = u32(colour.w);
        let l = d / reach;
        let cosine = max(dot(n, l), 0.0);
        if cosine > 0.0 {
            let t = min(tile, 3u);
            if seen_by[t] < 0.0 {
                seen_by[t] = lit_by(t, p + n * SHADOW_OFFSET);
            }
            let seen = seen_by[t];
            if place.w < 0.0 {
                dynamic += colour.rgb * cosine * seen * weight;
                glints += colour.rgb * ggx(n, view, l, m.f0, m.rough) * seen * weight;
            } else {
                dynamic += colour.rgb * cosine * seen;
                glints += colour.rgb * ggx(n, view, l, m.f0, m.rough) * seen;
            }
        }
        if frame.dynamic.z > 0.0 {
            dynamic += colour.rgb * frame.dynamic.z * near * lit_by(tile, vec3<f32>(0.0));
        }
    }
    dynamic *= frame.dynamic.y;
    glints *= frame.dynamic.y;
    let own = min(u32(frame.inside.x), MAX_PRACTICALS);
    var inside = vec3<f32>(0.0);
    var inside_glints = vec3<f32>(0.0);
    for (var word = 0u; word < 2u; word += 1u) {
        for (var left = select(lights_of.x, lights_of.y, word == 1u); left != 0u; left &= left - 1u) {
            let i = word * 32u + firstTrailingBit(left);
            if i >= own {
                break;
            }
            let place = frame.practicals[i * 3u];
            let facing = frame.practicals[i * 3u + 1u].xyz;
            // A lit face's light by the interior's share; the layout's own (w
            // one) as authored.
            let flux = frame.practicals[i * 3u + 2u].rgb * select(frame.inside.y, frame.inside.z, frame.practicals[i * 3u + 2u].w > 0.5);
            let d = place.xyz - p;
            let reach2 = dot(d, d);
            // Past its reach (squared, `interior.rs`) it adds nothing worth a
            // level: skipped, which is most lights for most of the interior.
            // A negative reach is a shortened one (`LIGHT_REACH`, ADR 0190),
            // faded out below.
            let limit = frame.practicals[i * 3u + 1u].w;
            if reach2 > abs(limit) {
                continue;
            }
            let l = d * inverseSqrt(max(reach2, 0.0001));
            let leaving = max(dot(facing, -l), 0.0);
            let arriving = max(dot(n, l), 0.0);
            if leaving <= 0.0 || arriving <= 0.0 {
                continue;
            }
            var irradiance = flux * leaving / (reach2 + place.w / 3.14159265) / SUN_IRRADIANCE;
            if limit < 0.0 {
                // A shortened light stops above a level of the paint, so it
                // goes out over the last of its reach and leaves no edge.
                irradiance *= clamp((1.0 + reach2 / limit) / PRACTICAL_FADE, 0.0, 1.0);
            }
            inside += irradiance * arriving;
            inside_glints += irradiance * ggx(n, view, l, m.f0, m.rough);
        }
    }
    inside *= near;
    out.diffuse = clamp(vec3<f32>(fixed) + dynamic + inside, vec3<f32>(0.0), vec3<f32>(1.0));
    out.specular = (out.specular + (glints + inside_glints) * frame.law.y) * m.shine;
    return out;
}

// **A display cover's lights** (`COVER_GLINTS`): `light_at`'s highlights, in
// its order, for a face that shows nothing else of its light. A cover is
// polished, so a light's glint is a narrow lobe about its mirrored ray and
// next to nothing elsewhere; a glint under `GLINT_LEAST` is left out before
// its shadow is read (the sun's tile and the world's map, a point light's
// tile), and the reads are what a cover's light costs. The diffuse sums,
// which a cover never showed, are not made.
fn cover_glints(n: vec3<f32>, p: vec3<f32>, m: Material, cell: u32) -> vec3<f32> {
    let view = normalize(-p);
    var specular = vec3<f32>(0.0);
    // The sun: a cover sees no sky of its own, so only where its tile says.
    if frame.ground.w > 0.5 && dot(-n, frame.light.xyz) > 0.0 {
        var glint = ggx(n, view, -frame.light.xyz, m.f0, m.rough) * (1.0 - frame.light.w) * frame.law.x * frame.law.y * frame.sky.w;
        if frame.authored[0].w > 0.5 {
            glint = ggx(n, view, -frame.light.xyz, m.f0, m.rough) * frame.authored[2].rgb * frame.law.y;
        }
        if max(max(glint.r, glint.g), glint.b) > GLINT_LEAST {
            specular = glint * lit_by(0u, p + n * SHADOW_OFFSET);
            if any(specular > vec3<f32>(0.0)) {
                let world = world_key_seen(p);
                if world < 1.0 {
                    specular *= world;
                }
            }
        }
    }
    // The mission's lights the cover's cell can take, each tile asked once.
    var glints = vec3<f32>(0.0);
    var seen_by = array<f32, 4>(-1.0, -1.0, -1.0, -1.0);
    let lights_of = frame.cells[min(cell, MAX_CELLS - 1u)];
    let count = min(u32(frame.dynamic.x), MAX_LIGHTS);
    let least = GLINT_LEAST / max(frame.dynamic.y * frame.law.y, 0.000001);
    for (var left = lights_of.z; left != 0u; left &= left - 1u) {
        let i = firstTrailingBit(left);
        if i >= count {
            break;
        }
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
        let l = d / reach;
        if dot(n, l) <= 0.0 {
            continue;
        }
        let colour = frame.lights[i * 2u + 1u];
        var glint = colour.rgb * ggx(n, view, l, m.f0, m.rough);
        if place.w < 0.0 {
            glint *= weight;
        }
        if max(max(glint.r, glint.g), glint.b) <= least {
            continue;
        }
        let t = min(u32(colour.w), 3u);
        if seen_by[t] < 0.0 {
            seen_by[t] = lit_by(t, p + n * SHADOW_OFFSET);
        }
        glints += glint * seen_by[t];
    }
    // The interior's own lights, where the covers keep them
    // (`interior.rs`, `COVER_LAMPS`): no shadow is read for them.
    let own = min(u32(frame.inside.x), MAX_PRACTICALS);
    var lamps = vec3<f32>(0.0);
    for (var word = 0u; word < 2u; word += 1u) {
        for (var left = select(lights_of.x, lights_of.y, word == 1u); left != 0u; left &= left - 1u) {
            let i = word * 32u + firstTrailingBit(left);
            if i >= own {
                break;
            }
            let place = frame.practicals[i * 3u];
            let facing = frame.practicals[i * 3u + 1u].xyz;
            let flux = frame.practicals[i * 3u + 2u].rgb * select(frame.inside.y, frame.inside.z, frame.practicals[i * 3u + 2u].w > 0.5);
            let d = place.xyz - p;
            let reach2 = dot(d, d);
            let limit = frame.practicals[i * 3u + 1u].w;
            if reach2 > abs(limit) {
                continue;
            }
            let l = d * inverseSqrt(max(reach2, 0.0001));
            let leaving = max(dot(facing, -l), 0.0);
            if leaving <= 0.0 || dot(n, l) <= 0.0 {
                continue;
            }
            var irradiance = flux * leaving / (reach2 + place.w / 3.14159265) / SUN_IRRADIANCE;
            if limit < 0.0 {
                irradiance *= clamp((1.0 + reach2 / limit) / PRACTICAL_FADE, 0.0, 1.0);
            }
            lamps += irradiance * ggx(n, view, l, m.f0, m.rough);
        }
    }
    return (specular + (glints * frame.dynamic.y + lamps) * frame.law.y) * m.shine;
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

// **How much of the key light the world's shadow lets reach `p`** (G7),
// about the eye: the world's map (N18) read as its receivers read it, at
// `p` moved towards the light by the frame's lift. A move along the light
// keeps the map's texel and changes only the depth compared, so the edge of
// a building's shadow crosses the interior where it falls on the world; and
// the lift reaches past the player's own body, which casts into the map
// and stands round the interior, so only what stands farther towards the
// light can shadow it. The interior's own sun tiles still shadow it within
// (`lit_by`, tile 0). One where no map is read or there is no lift.
fn world_key_seen(p: vec3<f32>) -> f32 {
    let lift = frame.world_shadow.ambient.w;
    if frame.world_shadow.params.x < 0.5 || lift <= 0.0 {
        return 1.0;
    }
    let toward = -frame.world_shadow.key.xyz;
    let seen = shadow_visibility(frame.world_shadow, p + toward * lift, toward);
    // The tent's weights sum to one only to a rounding: seen whole is one.
    return select(seen, 1.0, seen > 0.999);
}

// **How much of a point a shadow tile's light reaches**: one in its light,
// none behind what the tile holds nearer the light, three texels by three
// between; one outside the tile's box.
fn lit_by(tile: u32, p: vec3<f32>) -> f32 {
    let t = min(tile, 3u);
    let q = frame.shadows[t] * vec4<f32>(p, 1.0);
    if any(abs(q.xy) > vec2<f32>(1.0)) || q.z < 0.0 || q.z > 1.0 {
        return 1.0;
    }
    let texel = 1.0 / (SHADOW_TILES * SHADOW_TEXELS);
    let corner = vec2<f32>(f32(t % 2u), f32(t / 2u)) / SHADOW_TILES;
    let local = vec2<f32>(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y) / SHADOW_TILES;
    // Kept off the tile's edge, so a tap never reads its neighbour.
    let edge = vec2<f32>(1.5 * texel);
    let uv = clamp(corner + local, corner + edge, corner + vec2<f32>(1.0 / SHADOW_TILES) - edge);
    if TILE_GATHER {
        // **The nine taps as four gathers** (ADR 0149): the nine bilinear
        // taps a texel apart read a 4 by 4 block of texels, weighted
        // (1 - f, 1, 1, f) along each side, f where `uv` falls between
        // texels; four gathers of 2 by 2 compare the same texels, and the
        // weights are taken here rather than by the sampler's own steps
        // (a level at most on the 3090). 0.43 ms of the 960's city.
        let st = uv * (SHADOW_TILES * SHADOW_TEXELS) - 0.5;
        let base = floor(st);
        let f = st - base;
        let depth = q.z - SHADOW_BIAS;
        let a = textureGatherCompare(tile_map, tile_compare, base * texel, depth);
        let b = textureGatherCompare(tile_map, tile_compare, (base + vec2<f32>(2.0, 0.0)) * texel, depth);
        let c = textureGatherCompare(tile_map, tile_compare, (base + vec2<f32>(0.0, 2.0)) * texel, depth);
        let d = textureGatherCompare(tile_map, tile_compare, (base + vec2<f32>(2.0, 2.0)) * texel, depth);
        // A gather's x is its texel (i0, j1), y (i1, j1), z (i1, j0), w (i0, j0).
        let wx = vec4<f32>(1.0 - f.x, 1.0, 1.0, f.x);
        let wy = vec4<f32>(1.0 - f.y, 1.0, 1.0, f.y);
        let top = wy.x * (wx.x * a.w + wx.y * a.z + wx.z * b.w + wx.w * b.z)
            + wy.y * (wx.x * a.x + wx.y * a.y + wx.z * b.x + wx.w * b.y);
        let bottom = wy.z * (wx.x * c.w + wx.y * c.z + wx.z * d.w + wx.w * d.z)
            + wy.w * (wx.x * c.x + wx.y * c.y + wx.z * d.x + wx.w * d.y);
        return (top + bottom) / 9.0;
    }
    var sum = 0.0;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            sum += textureSampleCompareLevel(tile_map, tile_compare, uv + vec2<f32>(f32(x), f32(y)) * texel, q.z - SHADOW_BIAS);
        }
    }
    return sum / 9.0;
}

// **What a surface mirrors**, cheaply: along the reflected ray, the
// outside's sky or ground (as bright as it is outside) as far as the texel
// sees the sky, else the cockpit's own dim metal; blurred toward that dim
// by roughness, and weighted by the finish's Fresnel at the view.
fn mirrored(n: vec3<f32>, p: vec3<f32>, sky: f32, m: Material) -> vec3<f32> {
    let view = normalize(-p);
    let r = reflect(-view, n);
    let outside = mix(frame.ground.rgb, frame.sky.rgb, smoothstep(-0.1, 0.3, r.y)) * frame.sky.w;
    let inside = vec3<f32>(INSIDE_MIRROR) * max(frame.sky.w, 0.15);
    let seen = mix(inside, outside, sky);
    let nv = max(dot(n, view), 0.0);
    let glossy = 1.0 - clamp(m.rough, 0.0, 1.0);
    let fresnel = m.f0 + (max(vec3<f32>(glossy), m.f0) - m.f0) * pow(1.0 - nv, 5.0);
    return seen * fresnel * glossy * glossy * m.shine;
}

// A glow held to the frame's range with its hue: the brightest channel
// brought to one, not each clipped, so a strong green lamp stays green.
fn held(e: vec3<f32>) -> vec3<f32> {
    return e / max(max(max(e.r, e.g), e.b), 1.0);
}

// **A lit colour powered by its channel** (`interior.rs`, `powered`): at
// its level, in its own colour or recoloured: its colour's saturated part
// (its brightest component less its least) in the channel's, its white
// kept, so a legend's pale text stays text on the lens's new field.
fn powered(e: vec3<f32>, word: u32) -> vec3<f32> {
    let c = frame.channels[min(word >> CHANNEL_SHIFT, MAX_CHANNELS - 1u)];
    let least = min(min(e.r, e.g), e.b);
    let own = select(c.rgb * (max(max(e.r, e.g), e.b) - least) + vec3<f32>(least), e, c.x < 0.0);
    return own * c.w;
}

// A number from 0 to 1 for three counters, the same for the same three.
fn hash(v: vec3<u32>) -> f32 {
    var h = v.x * 1664525u + v.y * 22695477u + v.z * 2891336453u + 1013904223u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

// How much of `[0, x]` the lines cover, counted in line periods: the first
// row of every period is a line.
fn scanline_integral(x: f32) -> f32 {
    let line = 1.0 / f32(SCANLINE_PERIOD);
    return floor(x) * line + min(fract(x), line);
}

// **A display that has lost its signal** (E6; sensor damage's blank, this
// project's own look in place of the original's stretched `SNOWCLR`, the
// owner's, 2026-10-02): the page a ghost under snow, losing sync.
//
// - **Sync**: each block of rows pulled sideways by a jitter that changes
//   with the noise's clock, over a slow wave; past `ROLL_FROM` the picture
//   rolls vertically, a dark blanking bar at its seam.
// - **The ghost**: the page read three times, its red and blue pulled
//   apart from its green, at `GHOST` of its strength when the signal is
//   wholly lost, desaturated toward its own brightness.
// - **The snow**: a grain every `SNOW_GRAIN` of the display's texels, new
//   every tick of the noise's clock, mostly dark (the draw squared), in the
//   phosphor's tint; through slow interference bands, with now and then a
//   bright streak across a row.
//
// Every term grows with `lost`, so a display flickering in and out of a
// blink passes through the half-lost picture rather than cutting.
fn signal_lost(
    r: vec4<f32>,
    size: vec2<f32>,
    at: vec2<f32>,
    texels: vec2<f32>,
    lost: f32,
    tick: u32,
    slot: u32,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
) -> vec3<f32> {
    let t = frame.scanlines.x;
    var local = at;
    // The roll, then the seam's blanking bar.
    let rolling = clamp((lost - ROLL_FROM) / (1.0 - ROLL_FROM), 0.0, 1.0);
    local.y = fract(local.y + rolling * fract(t * ROLL_SPEED + f32(slot) * 0.29));
    let seam = min(local.y, 1.0 - local.y);
    let blanking = mix(1.0, smoothstep(0.0, 0.035, seam), rolling);
    // The rows pulled sideways.
    let grain_row = u32(local.y * texels.y / SNOW_GRAIN);
    let pull = hash(vec3<u32>(grain_row / 6u, tick / 2u, slot + 11u)) - 0.5;
    local.x = fract(local.x + lost * (SYNC_JITTER * pull * pull * pull * 8.0
        + SYNC_WAVE * sin(local.y * 37.0 + t * 9.0)));
    // The ghost, its colours pulled apart.
    let split = vec2<f32>(CHROMA_SPLIT * lost, 0.0);
    let red = textureSampleGrad(screen_map, maps, r.xy + vec2<f32>(fract(local.x + split.x), local.y) * size, ddx, ddy).r;
    let green = textureSampleGrad(screen_map, maps, r.xy + local * size, ddx, ddy).g;
    let blue = textureSampleGrad(screen_map, maps, r.xy + vec2<f32>(fract(local.x - split.x), local.y) * size, ddx, ddy).b;
    var page = vec3<f32>(red, green, blue);
    let grey = dot(page, vec3<f32>(0.3, 0.59, 0.11));
    page = mix(page, vec3<f32>(grey), 0.5 * lost) * mix(1.0, GHOST, lost);
    // The snow, through the interference.
    let grain = vec2<u32>(local * texels / SNOW_GRAIN);
    let n = hash(vec3<u32>(grain.x, grain.y, tick * 8u + slot));
    let bands = 0.75 + 0.25 * sin((local.y * 3.0 - t * 0.9) * 6.2832)
        + 0.12 * sin((local.y * 17.0 + t * 5.3) * 6.2832);
    let streak = step(0.993, hash(vec3<u32>(grain_row, tick, slot + 7u)));
    // The snow comes in later than the sync goes, so a flutter shows the
    // page breaking up before it shows the snow.
    let snowing = pow(lost, SNOW_CURVE);
    let snow = SNOW_TINT * snowing * (SNOW_LEVEL * n * n * bands + STREAK_LEVEL * streak);
    return (page + snow) * blanking;
}

// **A display's picture with its scanlines and state** (E6;
// `cockpit_instruments.rs`, `scanline_look`): the screen atlas read at
// `uv` (its gradients taken where the flow is uniform), and if `uv` lies
// in a display's rectangle, the display's tear moving its band sideways,
// wrapping within the display; every third of its own rows darkened, the
// lines filtered over each pixel, so they do not alias; the
// band rolling down it, each display at its own phase; the noise deepening
// the lines and jittering each row's brightness with sparse specks; and
// the picture scaled by how much of it shows.
fn display(at: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>) -> vec3<f32> {
    var slot = MAX_SCREEN_EFFECTS;
    for (var i = 0u; i < MAX_SCREEN_EFFECTS; i += 1u) {
        let r = frame.screen_rects[i];
        if all(at >= r.xy) && all(at < r.zw) {
            slot = i;
            break;
        }
    }
    if slot == MAX_SCREEN_EFFECTS {
        return textureSampleGrad(screen_map, maps, at, ddx, ddy).rgb;
    }
    let r = frame.screen_rects[slot];
    let fx = frame.screen_effects[slot];
    let s = frame.scanlines;
    let size = r.zw - r.xy;
    var local = (at - r.xy) / size;
    if fx.y != 0.0 && abs(local.y - fx.z) < TEAR_HALF {
        local.x = fract(local.x + fx.y);
    }
    let atlas = vec2<f32>(textureDimensions(screen_map, 0));
    let texels = atlas * size;
    let lost = clamp(frame.screen_signals[slot].x, 0.0, 1.0);
    let tick = u32(s.x * NOISE_RATE);
    let noise = clamp(fx.x, 0.0, 1.0);
    var c: vec3<f32>;
    if lost > 0.0 {
        c = signal_lost(r, size, local, texels, lost, tick, slot, ddx, ddy);
    } else if noise > 0.0 {
        c = shaken_picture(r, size, local, texels, noise, tick, slot, ddx, ddy);
    } else {
        c = textureSampleGrad(screen_map, maps, r.xy + local * size, ddx, ddy).rgb;
    }
    let row = u32(local.y * texels.y);
    // The lines box-filtered over the pixel's footprint: the share of it a
    // line covers, from the pattern's running integral, so a line wider
    // than a pixel is crisp and one narrower settles to the mean.
    let period = f32(SCANLINE_PERIOD);
    let lines = local.y * texels.y / period;
    let footprint = max(max(abs(ddx.y), abs(ddy.y)) * atlas.y / period, 1e-4);
    let covered = (scanline_integral(lines + 0.5 * footprint)
        - scanline_integral(lines - 0.5 * footprint)) / footprint;
    // **How disturbed the display is**: a blow's noise, or a lost signal's
    // share of it (the owner, 2026-10-02: failing sensors "a bit more like"
    // a hit), whichever is the more.
    let disturbed = max(noise, lost * LOST_SHAKE);
    // The disturbance closes the gap to a line of black: room to deepen at
    // the owner's 0.7 as at any depth.
    let depth = mix(s.y, NOISE_DEPTH, disturbed);
    c *= 1.0 - depth * clamp(covered, 0.0, 1.0);
    if s.z > 0.0 {
        let phase = fract(s.x / s.z + f32(slot) * 0.37);
        let centre = phase * (1.0 + 2.0 * ROLL_BAND) - ROLL_BAND;
        c *= 1.0 + s.w * max(1.0 - abs(local.y - centre) / ROLL_BAND, 0.0);
    }
    if disturbed > 0.0 {
        let jitter = hash(vec3<u32>(row, tick, slot)) - 0.5;
        let speck = hash(vec3<u32>(u32(local.x * texels.x), row, tick));
        c *= max(1.0 + disturbed * NOISE_LINE * jitter, 0.0);
        // The whole display dips frame to frame, as its supply sags.
        c *= 1.0 - disturbed * NOISE_DIP * hash(vec3<u32>(tick, slot, 5u));
        // Specks as the lost signal's snow, tinted alike, a few and only
        // when heavily disturbed (the owner: "significantly less of the
        // specks").
        c += SNOW_TINT
            * (disturbed * NOISE_SPECK * step(1.0 - NOISE_SPECKS * disturbed * disturbed, speck));
    }
    return c * clamp(fx.w, 0.0, 1.0);
}

// **A display shaken by a blow** (E6, stage 3): the picture's sync
// jolted — blocks of rows pulled sideways, the larger pulls rarer (the
// draw cubed) — and its colours pulled apart, both with the noise, read
// the way `signal_lost` reads it. The lines, the row jitter, the dip and
// the specks follow in `display`.
fn shaken_picture(
    r: vec4<f32>,
    size: vec2<f32>,
    at: vec2<f32>,
    texels: vec2<f32>,
    noise: f32,
    tick: u32,
    slot: u32,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
) -> vec3<f32> {
    var local = at;
    let block = u32(local.y * texels.y / HIT_SHIFT_ROWS);
    let pull = hash(vec3<u32>(block, tick, slot + 23u)) - 0.5;
    local.x = fract(local.x + noise * HIT_SHIFT * pull * pull * pull * 8.0);
    let split = CHROMA_SPLIT * HIT_SPLIT * noise;
    let red = textureSampleGrad(screen_map, maps, r.xy + vec2<f32>(fract(local.x + split), local.y) * size, ddx, ddy).r;
    let green = textureSampleGrad(screen_map, maps, r.xy + local * size, ddx, ddy).g;
    let blue = textureSampleGrad(screen_map, maps, r.xy + vec2<f32>(fract(local.x - split), local.y) * size, ddx, ddy).b;
    return vec3<f32>(red, green, blue);
}

// A face seen from its back is lit as its front: the tub looks in, a piece
// out, and the pass does not cull.
fn facing_eye(normal: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    return select(n, -n, dot(n, -p) < 0.0);
}

// **The point lights' reach**, for checking the shadows: each light's
// cosine where it reaches (white), where a face turned to it is shadowed
// (red); black where every face is turned away.
fn shadow_view(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    var lit = 0.0;
    var blocked = 0.0;
    let count = min(u32(frame.dynamic.x), MAX_LIGHTS);
    for (var i = 0u; i < count; i += 1u) {
        let d = frame.lights[i * 2u].xyz - p;
        let cosine = max(dot(n, normalize(d)), 0.0);
        if cosine > 0.0 && frame.dynamic.w > 1.5 {
            lit += cosine;
        } else if cosine > 0.0 {
            let seen = lit_by(u32(frame.lights[i * 2u + 1u].w), p + n * SHADOW_OFFSET);
            lit += cosine * seen;
            blocked += cosine * (1.0 - seen);
        }
    }
    return clamp(vec3<f32>(lit + blocked, lit, lit), vec3<f32>(0.0), vec3<f32>(1.0));
}

// **The shader's work at a fragment** (K7, `MERCS_COCKPIT_LIGHT_VIEW=work`),
// for counting, never for flight: red the practical lights `light_at`
// carries through to the irradiance (16 levels a light, past the reach and
// the two cosines), green the mission's point lights whose box reaches it
// (16 levels a light), blue the path the paint takes (32 the printed decal,
// 64 a painted face, 128 a painted chamfer with its chips, 192 a lamp's
// lens, 255 a legend or a display).
fn work_view(n: vec3<f32>, p: vec3<f32>, surface: u32, word: u32) -> vec4<f32> {
    var full = 0u;
    let own = min(u32(frame.inside.x), MAX_PRACTICALS);
    for (var i = 0u; i < own; i += 1u) {
        let place = frame.practicals[i * 3u];
        let facing = frame.practicals[i * 3u + 1u].xyz;
        let d = place.xyz - p;
        let reach2 = dot(d, d);
        if reach2 > frame.practicals[i * 3u + 1u].w {
            continue;
        }
        let l = d * inverseSqrt(max(reach2, 0.0001));
        if max(dot(facing, -l), 0.0) <= 0.0 || max(dot(n, l), 0.0) <= 0.0 {
            continue;
        }
        full += 1u;
    }
    var reached = 0u;
    let count = min(u32(frame.dynamic.x), MAX_LIGHTS);
    for (var i = 0u; i < count; i += 1u) {
        let place = frame.lights[i * 2u];
        if light_reach(place.xyz - p, place.w) > 0.0 {
            reached += 1u;
        }
    }
    var path = 64.0;
    if surface == GLOW {
        path = 192.0;
    } else if surface == DECAL || surface == SCREEN {
        path = 255.0;
    } else if surface == PRINT {
        path = 32.0;
    } else if (word & EDGE) != 0u {
        path = 128.0;
    }
    return vec4<f32>(f32(min(full, 15u) * 16u) / 255.0, f32(min(reached, 15u) * 16u) / 255.0, path / 255.0, 1.0);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let surface = min(in.word & 0xFFu, SURFACES - 1u);
    let n = facing_eye(in.normal, in.position);
    // The screen atlas's gradients, while every fragment is still here.
    let decal_dx = dpdx(in.decal);
    let decal_dy = dpdy(in.decal);
    if frame.dynamic.w > 4.5 {
        return work_view(n, in.position, surface, in.word);
    }
    if frame.dynamic.w > 3.5 {
        // The sun's reach in its tile 0, as `shadow_view` draws a light's.
        let cosine = max(dot(n, -frame.light.xyz), 0.0);
        let seen = select(0.0, lit_by(0u, in.position + n * SHADOW_OFFSET), cosine > 0.0);
        return vec4<f32>(cosine, cosine * seen, cosine * seen, 1.0);
    }
    if frame.dynamic.w > 2.5 {
        // Where the first light's tile is read: the atlas's u, v and the
        // fragment's own depth in it.
        let t = u32(frame.lights[1].w);
        let q = frame.shadows[min(t, 3u)] * vec4<f32>(in.position + n * SHADOW_OFFSET, 1.0);
        let corner = vec2<f32>(f32(t % 2u), f32(t / 2u)) / SHADOW_TILES;
        let uv = corner + vec2<f32>(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y) / SHADOW_TILES;
        return vec4<f32>(uv, q.z, 1.0);
    }
    if frame.dynamic.w > 0.5 {
        return vec4<f32>(shadow_view(n, in.position), 1.0);
    }
    let occlusion = textureSample(occlusion_map, maps, in.uv);
    let near = occlusion.r;
    let sky = occlusion.g;
    var m: Material;
    m.rough = 0.3;
    m.shine = 1.0;
    var metallic = 0.0;
    var glow = vec3<f32>(0.0);
    if surface == GLOW {
        m.base = LENS;
        glow = held(powered(in.glow.rgb, in.word));
    } else if surface == DECAL || surface == SCREEN {
        // A lens's legend and a screen alike, as the game has drawn them
        // (the screen atlas, the decals where it has not); a display with
        // its scanlines and state.
        m.base = LENS;
        glow = held(powered(display(in.decal, decal_dx, decal_dy) * in.glow.r, in.word));
    } else if surface == PRINT {
        m.base = textureSample(decal_map, maps, in.decal).rgb;
        m.rough = 0.55;
        metallic = 0.3;
    } else {
        // **The kit's paint, worn by its own shape** (`cockpit_kit.worn`).
        let paint = surfaces.s[surface * 3u];
        let metal = surfaces.s[surface * 3u + 1u];
        let wear = surfaces.s[surface * 3u + 2u];
        let p = in.rest;
        // The chips wear only a chamfer, so their noise (five of the paint's
        // eleven octaves, its costliest part) is taken only there: off one,
        // `edge` is nought and so is the wear, whatever the noise.
        var worn = 0.0;
        if (in.word & EDGE) != 0u {
            let chip = ramp(fbm(p * 0.9, 5), 0.5, 0.65);
            worn = clamp(chip * wear.x * EDGE_WEAR, 0.0, 1.0);
        }
        let scratch = ramp(fbm(turned(p * vec3<f32>(0.4, 7.0, 0.4), vec3<f32>(0.3, 0.9, 0.2)) * 1.6, 2), 0.72, 0.78) * 0.35 * wear.x;
        let bare = max(worn, scratch);
        let grime = ramp(1.0 - near, 0.0, 0.7) * wear.y;
        // A clean finish (the Clan family's: no wear, no grime) is its colour
        // alone, not mottled.
        let clean = wear.x == 0.0 && wear.y == 0.0;
        // **The mottle from its bake** (ADR 0149): the bake holds the
        // noise at four texels to its finest octave's period, so it
        // differs from the noise only between its texels.
        var mottle = 0.0;
        if PAINT_BAKED {
            mottle = textureSampleLevel(paint_map, maps, in.uv, 0.0).r;
        } else {
            mottle = fbm(p * MOTTLE_SCALE, MOTTLE_OCTAVES);
        }
        let mottled = select(mix(paint.rgb * 0.78, min(paint.rgb * 1.2, vec3<f32>(1.0)), mottle), paint.rgb, clean);
        m.base = mix(mix(mottled, metal.rgb, bare), GRIME, grime);
        m.rough = clamp(mix(paint.a, 0.3, bare) + grime, 0.0, 1.0);
        metallic = mix(metal.a, 1.0, bare);
        // **Its finish** (`remake_cockpit::FINISHES`): plastic takes its own
        // roughness, grime dulling it, and mirrors as a dielectric; cloth
        // mirrors nothing.
        if wear.w > 1.5 {
            m.shine = 0.0;
        } else if wear.w > 0.5 {
            m.rough = clamp(select(m.rough, wear.z, wear.z > 0.0) + 0.5 * grime, 0.0, 1.0);
            metallic = 0.0;
        }
    }
    m.f0 = mix(vec3<f32>(0.04), m.base, clamp(metallic, 0.0, 1.0));
    // The paint's bytes times the light, as every face of the mission is
    // drawn; its highlights and what it mirrors in linear on top; the glow
    // after all.
    let lit = light_at(n, in.position, near, sky, m, in.cell);
    var colour = srgb_encode(m.base) * lit.diffuse;
    colour = srgb_encode(srgb_decode(colour) + lit.specular + mirrored(n, in.position, sky, m));
    colour = srgb_encode(min(srgb_decode(colour) + glow, vec3<f32>(1.0)));
    return vec4<f32>(colour, 1.0);
}

// **The depth alone** (`interior.rs`, `Interior::prepass`): the opaque parts
// drawn first with no colour, so `fs_main` then passes its depth test only
// on the nearest face and shades each pixel once. The same pixels win as
// without it: under `LessEqual` the last face drawn at the nearest depth.
@fragment
fn fs_depth() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

// **The glass from inside.** The canopy: see-through, with a faint
// reflection of the mission's sky above the horizon and its ground below,
// stronger at a grazing angle. **A display's cover** (`COVER`): clearer
// still head on, mirroring the dim cockpit and every light's glint off a
// polished face, so a screen reads as under glass.
@fragment
fn fs_glass(in: Varyings) -> @location(0) vec4<f32> {
    // The work view (K7) shows the faces' own work, nothing over it.
    if frame.dynamic.w > 4.5 {
        return vec4<f32>(0.0);
    }
    // `MERCS_COCKPIT_GLASS` (a diagnostic): a kind left out shades nothing.
    if (GLASS_KEEP & select(1u, 2u, (in.word & COVER) != 0u)) == 0u {
        discard;
    }
    let n = facing_eye(in.normal, in.position);
    let view = normalize(-in.position);
    let cosine = max(dot(n, view), 0.0);
    let fresnel = 0.04 + 0.96 * pow(1.0 - cosine, 5.0);
    if (in.word & COVER) != 0u {
        var m: Material;
        m.base = vec3<f32>(0.0);
        m.f0 = vec3<f32>(0.04);
        m.rough = COVER_ROUGH;
        m.shine = 1.0;
        var glints: vec3<f32>;
        if COVER_GLINTS {
            glints = cover_glints(n, in.position, m, in.cell);
        } else {
            glints = light_at(n, in.position, 1.0, 0.0, m, in.cell).specular;
        }
        let mirror = vec3<f32>(INSIDE_MIRROR) * max(frame.sky.w, 0.15) * fresnel;
        let reflected = glints + mirror;
        let alpha = clamp(COVER_ALPHA + 0.5 * fresnel + max(max(reflected.r, reflected.g), reflected.b), 0.0, 0.9);
        return vec4<f32>(srgb_encode(reflected / alpha), alpha);
    }
    let r = reflect(-view, n);
    let reflected = mix(frame.ground.rgb, frame.sky.rgb, smoothstep(-0.1, 0.2, r.y)) * 0.6;
    let alpha = clamp(0.04 + 0.5 * fresnel, 0.0, 0.6);
    return vec4<f32>(srgb_encode(reflected), alpha);
}

// **The glow** (`interior.rs`, `GlowCard`): a card in a lit face's plane,
// just in front of it. Over the face a veil rising toward its edge, past
// the edge a halo falling away over the card's margin, in the face's hue at
// the interior's glow strength (`frame.inside.w`); added over the interior
// and its glass.
struct GlowCorner {
    @location(0) position: vec3<f32>,
    @location(1) local: vec2<f32>,
    @location(2) half_side: vec2<f32>,
    @location(3) radiance: vec3<f32>,
    @location(4) margin: f32,
    @location(5) channel: u32,
    // A display's card: its screen's middle in the screen atlas; below zero
    // a lamp's or a legend's.
    @location(6) screen: vec2<f32>,
};

// **How much light a display gives this frame** (`interior.rs`,
// `GlowCard::screen`), for its card: the share of the picture shown (a
// drop-out), the lost signal's ghost (`signal_lost`, its snow a few
// hundredths beside it), and the supply's dip a tick at a time, the same
// draw `display` takes, so the card flickers with its display. One where
// the place lies in no display.
fn display_light(at: vec2<f32>) -> f32 {
    if at.x < 0.0 {
        return 1.0;
    }
    for (var slot = 0u; slot < MAX_SCREEN_EFFECTS; slot += 1u) {
        let r = frame.screen_rects[slot];
        if all(at >= r.xy) && all(at < r.zw) {
            let fx = frame.screen_effects[slot];
            let lost = clamp(frame.screen_signals[slot].x, 0.0, 1.0);
            let disturbed = max(clamp(fx.x, 0.0, 1.0), lost * LOST_SHAKE);
            let tick = u32(frame.scanlines.x * NOISE_RATE);
            let dip = 1.0 - disturbed * NOISE_DIP * hash(vec3<u32>(tick, slot, 5u));
            return clamp(fx.w, 0.0, 1.0) * mix(1.0, GHOST, lost) * dip;
        }
    }
    return 1.0;
}

struct GlowVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half_side: vec2<f32>,
    @location(2) radiance: vec3<f32>,
    @location(3) margin: f32,
};

@vertex
fn vs_glow(corner: GlowCorner) -> GlowVaryings {
    let p = vec4<f32>(corner.position, 1.0);
    let at = vec3<f32>(dot(frame.parts[0], p), dot(frame.parts[1], p), dot(frame.parts[2], p));
    var out: GlowVaryings;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.local = corner.local;
    out.half_side = corner.half_side;
    // Powered by its piece's channel, as its faces are, and a display's by
    // how much light its picture gives.
    out.radiance = powered(corner.radiance, corner.channel << CHANNEL_SHIFT)
        * display_light(corner.screen);
    out.margin = corner.margin;
    return out;
}

@fragment
fn fs_glow(in: GlowVaryings) -> @location(0) vec4<f32> {
    if frame.dynamic.w > 4.5 {
        return vec4<f32>(0.0);
    }
    let q = abs(in.local) - in.half_side;
    let outside = length(max(q, vec2<f32>(0.0)));
    let inside = min(max(q.x, q.y), 0.0);
    let veil = mix(GLOW_VEIL, 1.0, smoothstep(-in.margin, 0.0, inside));
    let halo = select(veil, exp(-2.5 * outside / in.margin), outside > 0.0);
    return vec4<f32>(held(in.radiance * frame.inside.w) * halo * GLOW_HALO, 0.0);
}

// **The cockpit's sparks and smoke** (`interior.rs`, `spark_anchors`; the
// owner's, 2026-10-02, the original has neither): stateless, each particle
// placed by the frame's clocks and its own seeds. A burst of sparks off some
// of the consoles when a blow lands hard enough (`damage[0]`), more consoles
// and more sparks the harder; thin smoke curling up off a few of them while
// the Mech is near a wreck (`damage[1].x`). In the frame's axes, which are
// the world's about the eye, so the sparks fall; in the model's units,
// centimetres.
const SPARK_PARTICLES: u32 = 22u;
const SPARK_COUNT: u32 = 16u;
// A spark's speed off its console, units a second; its fall; how long it
// lives; its half-width; the streak it draws, seconds of its motion; and
// its delay at most after the blow.
const SPARK_SPEED: vec2<f32> = vec2<f32>(90.0, 260.0);
const SPARK_FALL: f32 = 980.0;
const SPARK_LIFE: vec2<f32> = vec2<f32>(0.25, 0.7);
const SPARK_SIZE: f32 = 0.3;
const SPARK_STREAK: f32 = 0.035;
const SPARK_DELAY: f32 = 0.06;
// The smoke's puffs: their period, seconds; their rise and spread over it;
// their size from and to; how much one covers at its thickest.
const SMOKE_PERIOD: vec2<f32> = vec2<f32>(3.0, 4.5);
const SMOKE_RISE: f32 = 40.0;
const SMOKE_SPREAD: f32 = 15.0;
const SMOKE_SIZE: vec2<f32> = vec2<f32>(2.5, 11.0);
const SMOKE_COVER: f32 = 0.5;
// Its colour, linear: a pale grey, which shows against the dark panels as
// well as dimming the canopy's bright world.
const SMOKE_GREY: vec3<f32> = vec3<f32>(0.14, 0.135, 0.13);
// Every this many consoles smokes, by its place among them.
const SMOKE_CONSOLES: u32 = 3u;

struct SparkAnchor {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) seed: f32,
}

struct SparkVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    // Premultiplied: a spark adds its light with no cover, the smoke covers.
    @location(1) colour: vec4<f32>,
}

// An integer hash of the float's bits, the same on every GPU, which a
// `sin` of a large argument is not.
fn spark_hash(x: f32) -> f32 {
    var h = bitcast<u32>(x);
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

@vertex
fn vs_spark(@builtin(vertex_index) index: u32, anchor: SparkAnchor) -> SparkVaryings {
    var out: SparkVaryings;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.corner = vec2<f32>(0.0);
    out.colour = vec4<f32>(0.0);
    let which = index / 6u;
    let p = vec4<f32>(anchor.position, 1.0);
    let base = vec3<f32>(dot(frame.parts[0], p), dot(frame.parts[1], p), dot(frame.parts[2], p));
    let normal = normalize(vec3<f32>(
        dot(frame.parts[0].xyz, anchor.normal),
        dot(frame.parts[1].xyz, anchor.normal),
        dot(frame.parts[2].xyz, anchor.normal),
    ));
    let seed = anchor.seed * 13.0 + f32(which) * 1.618;
    let burst = frame.damage[0];
    var place = base;
    var size = 0.0;
    var colour = vec4<f32>(0.0);
    // A spark's motion now, which its streak is drawn back along.
    var motion = vec3<f32>(0.0);
    if which < SPARK_COUNT {
        // This console throws in this burst by the burst's strength, and
        // this spark is among the burst's share of its sparks.
        let throws = spark_hash(anchor.seed * 7.1 + burst.w) < 0.25 + 0.75 * burst.z;
        if burst.z <= 0.0 || !throws || f32(which) >= ceil(burst.z * f32(SPARK_COUNT)) {
            return out;
        }
        let s = seed + burst.w * 3.7;
        let life = mix(SPARK_LIFE.x, SPARK_LIFE.y, spark_hash(s + 2.0));
        let t = burst.y - SPARK_DELAY * spark_hash(s + 5.0);
        if t < 0.0 || t >= life {
            return out;
        }
        let spread = vec3<f32>(spark_hash(s + 1.0), spark_hash(s + 3.0), spark_hash(s + 4.0)) - vec3<f32>(0.5);
        let speed = mix(SPARK_SPEED.x, SPARK_SPEED.y, spark_hash(s + 6.0));
        let velocity = normalize(normal + spread * 1.6) * speed;
        place = base + velocity * t - vec3<f32>(0.0, 0.5 * SPARK_FALL * t * t, 0.0);
        motion = velocity - vec3<f32>(0.0, SPARK_FALL * t, 0.0);
        size = SPARK_SIZE;
        let fade = 1.0 - t / life;
        colour = vec4<f32>(vec3<f32>(3.0, 1.9, 0.7) * fade * fade, 0.0);
    } else {
        let smoke = frame.damage[1].x;
        if smoke <= 0.0 || u32(anchor.seed) % SMOKE_CONSOLES != 0u {
            return out;
        }
        let period = mix(SMOKE_PERIOD.x, SMOKE_PERIOD.y, spark_hash(seed));
        let t = fract(burst.x / period + spark_hash(seed + 1.0));
        let drift = vec3<f32>(spark_hash(seed + 2.0) - 0.5, 0.0, spark_hash(seed + 3.0) - 0.5) * SMOKE_SPREAD * t;
        place = base + normal * 2.0 + vec3<f32>(0.0, SMOKE_RISE * t, 0.0) + drift;
        size = mix(SMOKE_SIZE.x, SMOKE_SIZE.y, t);
        let cover = SMOKE_COVER * min(smoke, 2.0) * sin(3.14159265 * t) * (1.0 - 0.4 * t);
        colour = vec4<f32>(SMOKE_GREY * cover, cover);
    }
    // A billboard sized in clip space, as `remade.wgsl`'s effects are.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[index % 6u];
    let m = frame.view_projection;
    let focal = vec2<f32>(length(vec3<f32>(m[0][0], m[1][0], m[2][0])), length(vec3<f32>(m[0][1], m[1][1], m[2][1])));
    var clip = m * vec4<f32>(place, 1.0);
    if which < SPARK_COUNT {
        // **A spark is a streak**, from where it was a moment ago to where
        // it is, its width across it on the screen.
        let back = m * vec4<f32>(place - motion * SPARK_STREAK, 1.0);
        if clip.w <= 0.0 || back.w <= 0.0 {
            return out;
        }
        var along = clip.xy / clip.w - back.xy / back.w;
        if length(along) < 0.00001 {
            along = vec2<f32>(1.0, 0.0);
        }
        let across = normalize(vec2<f32>(-along.y, along.x));
        let end = select(back, clip, corner.x > 0.0);
        let at = end.xy / end.w + across * corner.y * size * focal.y / end.w;
        clip = vec4<f32>(at * end.w, end.z, end.w);
        // Round across, full along.
        out.corner = vec2<f32>(0.0, corner.y);
    } else {
        clip = vec4<f32>(clip.xy + corner * size * focal, clip.zw);
        out.corner = corner;
    }
    out.clip = clip;
    out.colour = colour;
    return out;
}

@fragment
fn fs_spark(in: SparkVaryings) -> @location(0) vec4<f32> {
    let soft = 1.0 - smoothstep(0.2, 1.0, length(in.corner));
    let a = soft * soft;
    return vec4<f32>(held(in.colour.rgb) * a, in.colour.a * a);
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
