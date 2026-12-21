
// **The foliage** (ADR 0209; `foliage.rs`): a grassland's low cover, drawn
// a cell at a time from plants held on the device. Appended to
// `instanced.wgsl` and its shadow and lamp terms for the foliage's own
// pipelines, so it reads the dressing's frame block (camera, light, fog,
// wind, blasts, shadow map) and its material group (the foliage atlas).
//
// A plant is one kind's mesh, read corner by corner from `foliage_mesh`
// (`vertex_index` within the kind's stride), turned, widened and scaled to
// its height. It is whole while it stands more than a few pixels tall on
// the screen and sinks into the ground below that, where the ground's own
// cover colour (`terrain_ground.wgsl`'s `foliage_ground`) was under it all
// along. Lit by the vertex as the ground at its foot is, darker toward its
// root; the key light's shadow is one comparison a vertex, read at the
// plant's middle (under the foliage's lever the dressing's group shows the
// map to the vertex stage too), so a Mech's or a tree's shadow falls across
// a plant whole and a fragment reads only the atlas. On the GTX 960 the
// comparison by the fragment cost the plants' shadows 0.4 ms a frame.

struct FoliageCell {
    // xyz: the cell's origin about the eye; w: 0 the fine level, 1 the coarse.
    origin: vec4<f32>,
    // x: half the viewport's height, pixels; y, z: the height on screen a
    // plant is nothing at and whole at; w: the level's corners a kind.
    size: vec4<f32>,
    // xy: where the fine level morphs onto the coarse; zw: where the cell's
    // plants ease out from and are gone by (world units from the eye).
    reach: vec4<f32>,
    // rgb: the ground's colour under the cover; w: the root's share of a
    // plant's height.
    ground: vec4<f32>,
    // x: the shadow's strength; y: the level's first corner in
    // `foliage_mesh`; z: a tip's sway over its plant's height; w: the
    // cell's origin's x in the wear's window (world units).
    shadow: vec4<f32>,
    // xy: a plant's distance over its height it begins to sink at and is
    // gone by, whatever its size on the screen; z: the share of their size
    // the cell's plants are drawn at (a cell that came late grows in); w:
    // the cell's origin's z in the wear's window.
    fade: vec4<f32>,
    // What the cover has been through (ADR 0209 sections 10 to 12). x: the
    // clock the window's stamps are read against, seconds; y, z: the
    // seconds a trodden plant springs back over and a burning one burns
    // down over; w: how far from the eye the window is read (0: not at
    // all).
    wear: vec4<f32>,
}

@group(2) @binding(0) var<uniform> foliage_cell: FoliageCell;
// Three rows a corner: its place in a mesh one unit tall and its sway
// weight; the coarser level's; its coordinates and the coarser level's.
@group(2) @binding(1) var<storage, read> foliage_mesh: array<vec4<f32>>;
// **The wear's window** (`mercs_dressing::wear`): a torus of the ground
// about the eye, a texel half a metre, two stamps each, read at a plant's
// foot and never filtered. x: when it was last trodden; y: when it caught
// fire, or with `FOLIAGE_WEAR_CLEARED` set when it was cleared; steps of
// `FOLIAGE_WEAR_STEP` seconds from 1, and 0 is never. Times, not amounts:
// the pose is made here from the clock, so nothing is written while a
// plant springs back or burns.
@group(2) @binding(2) var foliage_wear: texture_2d<u32>;
const FOLIAGE_WEAR_SIDE: i32 = {{FOLIAGE_WEAR_SIDE}};
const FOLIAGE_WEAR_TEXEL: f32 = {{FOLIAGE_WEAR_TEXEL}};
const FOLIAGE_WEAR_STEP: f32 = {{FOLIAGE_WEAR_STEP}};
const FOLIAGE_WEAR_CLEARED: u32 = {{FOLIAGE_WEAR_CLEARED}};
// A burning plant's ember, added over its light, and what is left of a
// charred leaf's colour.
const FOLIAGE_EMBER: vec3<f32> = vec3<f32>(1.5, 0.42, 0.05);
const FOLIAGE_CHAR: f32 = 0.1;
// The share of its height a trodden plant loses (`wear::Look::flat`).
const FOLIAGE_TREAD_FLAT: f32 = {{FOLIAGE_TREAD_FLAT}};

struct FoliagePlant {
    @location(0) at: vec3<f32>,
    @location(1) height: f32,
    // Its turn (256ths of a circle), its kind's slot, its sway's phase
    // (256ths), its width over its height (32nds).
    @location(2) pack: vec4<u32>,
    // The ground's normal's x and z under it; how far its own +y turns
    // toward that normal and how far its foot's plane is laid on the
    // ground's, 0 to 1 (`MERCS_FOLIAGE_LEAN`).
    @location(3) slope: vec4<f32>,
    @location(4) tint: vec4<f32>,
}

struct FoliageVaryings {
    {{FOLIAGE_INVARIANT}}@builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) light: vec3<f32>,
    @location(2) tint: vec3<f32>,
    // The share of the way up the plant.
    @location(3) root: f32,
    // The fog: the colour's share kept and what is added to it.
    @location(4) keep: f32,
    @location(5) add: vec3<f32>,
    // How dry the plant is, 0 green to 1 tan (the ground's moisture).
    @location(6) @interpolate(flat) dry: f32,
    // How far through its burn the plant is, 0 not alight to 1 burnt down.
    @location(7) @interpolate(flat) burn: f32,
}

// A dry plant's colour over its own brightness, and the most of it a
// wholly dry plant takes.
const FOLIAGE_LEAF_DRY: vec3<f32> = vec3<f32>({{FOLIAGE_LEAF_DRY}});
const FOLIAGE_LEAF_MOST: f32 = 0.85;

// **A plant gone, known before its corners are placed** (`foliage.rs`'s
// `MERCS_FOLIAGE_EARLY`). `foliage_place`'s size from the plant's height on
// the screen and its distance, the same steps: the wear only multiplies it
// further, so where this is nothing the plant collapses to its foot (every
// corner the same point) and draws no pixel, and its shadow's strength is
// nothing.
const FOLIAGE_EARLY: bool = {{FOLIAGE_EARLY}};

// **A diagnostic, never a look** (`foliage.rs`'s `MERCS_FOLIAGE_PROBE`): bits
// that leave parts of a plant's work out, to find what the plants cost on a
// device: 1 the shadow comparison, 2 the fog, 4 the wind and the blasts, 8 the
// wear, 16 the lean, 32 the fragment's atlas and discard, 64 the discard alone
// (the atlas still read). 0 is the plants as drawn.
const FOLIAGE_PROBE: u32 = {{FOLIAGE_PROBE}};

fn foliage_size_seen(plant: FoliagePlant) -> f32 {
    let d = length(foliage_cell.origin.xyz + plant.at);
    let scale = length(vec3<f32>(frame.clip[0][1], frame.clip[1][1], frame.clip[2][1]));
    let pixels = plant.height * scale * foliage_cell.size.x / max(d, 1.0);
    var size = smoothstep(foliage_cell.size.y, foliage_cell.size.z, pixels);
    size *= 1.0 - smoothstep(foliage_cell.reach.z, foliage_cell.reach.w, d);
    size *= 1.0 - smoothstep(foliage_cell.fade.x, foliage_cell.fade.y, d / max(plant.height, 1.0));
    size *= foliage_cell.fade.z;
    return size;
}

// A corner left off the screen, for a plant gone: outside the clip volume.
const FOLIAGE_OFF_SCREEN: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);
{{FOLIAGE_PADDING_FN}}
// One plant's corner placed about the eye.
struct FoliagePlaced {
    at: vec3<f32>,
    // The plant's foot about the eye, and the ground's normal there.
    foot: vec3<f32>,
    up: vec3<f32>,
    uv: vec2<f32>,
    root: f32,
    // The share of its size it is drawn at, and its height on the screen.
    size: f32,
    pixels: f32,
    // How far through its burn it is, 0 to 1.
    burn: f32,
}

fn foliage_place(index: u32, plant: FoliagePlant) -> FoliagePlaced {
    let stride = u32(foliage_cell.size.w);
    let base = (u32(foliage_cell.shadow.y) + plant.pack.y * stride + index) * 3u;
    let here = foliage_mesh[base];
    let there = foliage_mesh[base + 1u];
    let coords = foliage_mesh[base + 2u];
    let foot = foliage_cell.origin.xyz + plant.at;
    let d = length(foot);
    var p = here.xyz;
    var weight = here.w;
    var uv = coords.xy;
    if foliage_cell.origin.w < 0.5 {
        // The fine level slid onto the coarse before the cells change.
        let m = smoothstep(foliage_cell.reach.x, foliage_cell.reach.y, d);
        p = mix(p, there.xyz, m);
        weight = mix(weight, there.w, m);
        uv = mix(uv, coords.zw, m);
    }
    // Its height on the screen: the projection's vertical scale times half
    // the viewport's height, over its distance.
    let scale = length(vec3<f32>(frame.clip[0][1], frame.clip[1][1], frame.clip[2][1]));
    let pixels = plant.height * scale * foliage_cell.size.x / max(d, 1.0);
    var size = smoothstep(foliage_cell.size.y, foliage_cell.size.z, pixels);
    size *= 1.0 - smoothstep(foliage_cell.reach.z, foliage_cell.reach.w, d);
    size *= 1.0 - smoothstep(foliage_cell.fade.x, foliage_cell.fade.y, d / max(plant.height, 1.0));
    size *= foliage_cell.fade.z;
    // **What the cover here has been through**: the stamps under the foot.
    // Trodden, it lies flat at once and rises over the spring's seconds;
    // cleared, it is gone; alight, it burns down over the burn's seconds.
    var press = 0.0;
    var burn = 0.0;
    if (FOLIAGE_PROBE & 8u) == 0u && foliage_cell.wear.w > 0.0 && d < foliage_cell.wear.w {
        let near = 1.0 - smoothstep(foliage_cell.wear.w * 0.88, foliage_cell.wear.w, d);
        let place = vec2<f32>(foliage_cell.shadow.w, foliage_cell.fade.w) + plant.at.xz;
        let side = vec2<i32>(FOLIAGE_WEAR_SIDE);
        let texel = (vec2<i32>(floor(place / FOLIAGE_WEAR_TEXEL)) % side + side) % side;
        let stamps = textureLoad(foliage_wear, texel, 0).rg;
        let now = foliage_cell.wear.x;
        if stamps.x != 0u {
            let age = now - (f32(stamps.x) - 1.0) * FOLIAGE_WEAR_STEP;
            if age >= 0.0 {
                let spring = foliage_cell.wear.y;
                press = smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(spring * 0.25, spring, age)) * near;
            }
        }
        if stamps.y != 0u {
            let age = now - (f32(stamps.y & (FOLIAGE_WEAR_CLEARED - 1u)) - 1.0) * FOLIAGE_WEAR_STEP;
            if age >= 0.0 {
                if (stamps.y & FOLIAGE_WEAR_CLEARED) != 0u {
                    size *= 1.0 - smoothstep(0.0, 0.25, age) * near;
                } else {
                    burn = clamp(age / max(foliage_cell.wear.z, 0.1), 0.0, 1.0) * near;
                    size *= 1.0 - smoothstep(0.55, 1.0, burn);
                }
            }
        }
    }
    let turn = f32(plant.pack.x) * (TAU / 256.0);
    let c = cos(turn);
    let s = sin(turn);
    let wide = f32(plant.pack.w) / 32.0;
    let tall = plant.height * size;
    // A trodden plant pressed down and splayed along its own turn: it keeps
    // `1 - FOLIAGE_TREAD_FLAT` of its height, and leans as far as it lost.
    var stood = vec3<f32>((p.x * c + p.z * s) * wide, p.y, (p.z * c - p.x * s) * wide);
    stood = vec3<f32>(
        stood.x * (1.0 + 0.5 * press) + s * p.y * FOLIAGE_TREAD_FLAT * press,
        stood.y * (1.0 - FOLIAGE_TREAD_FLAT * press),
        stood.z * (1.0 + 0.5 * press) + c * p.y * FOLIAGE_TREAD_FLAT * press,
    );
    // **The plant on its ground** (`MERCS_FOLIAGE_LEAN`;
    // `mercs_dressing::foliage::Lean::place` is these lines, tested there):
    // its foot's plane laid on the ground's `slope.w` of the way, by the
    // least turn that takes +y to the ground's normal, and its own +y turned
    // toward that normal `slope.z` of the way. A foot wholly on its ground
    // shows no root in the air downhill and buries none uphill, whatever
    // its axis's share. With both shares 0 the plant stands upright as it
    // did, to the bit: 1 and 0 multiply exactly.
    var across = plant.slope.xy;
    var slope = plant.slope;
    if (FOLIAGE_PROBE & 16u) != 0u {
        across = vec2<f32>(0.0);
        slope = vec4<f32>(0.0);
    }
    let b = across * slope.w;
    let k = 1.0 / (1.0 + sqrt(max(1.0 - dot(b, b), 0.0)));
    let a = across * slope.z;
    let axis = vec3<f32>(a.x, sqrt(max(1.0 - dot(a, a), 0.0)), a.y);
    let right = vec3<f32>(1.0 - k * b.x * b.x, -b.x, -k * b.x * b.y);
    let ahead = vec3<f32>(-k * b.x * b.y, -b.y, 1.0 - k * b.y * b.y);
    var at = foot + (right * stood.x + axis * stood.y + ahead * stood.z) * tall;
    // The sway and the blasts' push, as the dressing's copies take them.
    let amplitude = plant.height * foliage_cell.shadow.z * weight * (1.0 - press);
    if (FOLIAGE_PROBE & 4u) == 0u {
        let swing = sin(TAU * frame.wind.w * frame.wind.z + f32(plant.pack.z) * (TAU / 256.0));
        at += vec3<f32>(frame.wind.x, 0.0, frame.wind.y) * (amplitude * swing);
        at += blast_push(foot) * amplitude;
    }
    var out: FoliagePlaced;
    out.at = at;
    out.foot = foot;
    out.up =vec3<f32>(across.x, sqrt(max(1.0 - dot(across, across), 0.0)), across.y);
    out.uv = uv;
    out.root = clamp(p.y, 0.0, 1.0);
    out.size = size;
    out.pixels = pixels;
    out.burn = burn;
    return out;
}

// **The key light's visibility at `p`** (about the eye), one filtered
// comparison in the first cascade that holds it: a plant's whole.
fn foliage_lit(p: vec3<f32>) -> f32 {
    let count = min(u32(frame.shadow.params.x + 0.5), 4u);
    if count == 0u || length(p) >= frame.shadow.params.w {
        return 1.0;
    }
    for (var c = 0u; c < count; c++) {
        let q = (frame.shadow.cascades[c] * vec4<f32>(p, 1.0)).xyz;
        if max(abs(q.x), abs(q.y)) < 0.98 && q.z < 1.0 && q.z > 0.0 {
            let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
            return textureSampleCompareLevel(shadow_map, shadow_compare, uv, c, q.z);
        }
    }
    return 1.0;
}

// The fog at `at`, `depth` along the view: x the colour's share kept, then
// what is added, in the pass's light space.
fn foliage_fog(at: vec3<f32>, depth: f32) -> vec4<f32> {
    if frame.terms.y < 0.5 {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }
    var fraction: f32;
    if frame.terms.z > 0.0 {
        var t = clamp(1.0 - min(depth / frame.terms.z, 1.0), 0.0, 1.0);
        if frame.fog_colour.w > 0.5 { t = 1.0 - fog_ramp(1.0 - t, frame.fog_colour.w); }
        fraction = clamp(1.0 - t * frame.terms.w, 0.0, 1.0);
    } else {
        let byte = floor(clamp(frame.terms.w * 255.0, 0.0, 255.0));
        fraction = (255.0 - byte) / 255.0;
    }
    var fog_colour = frame.fog_colour.rgb;
    if LINEAR_LIGHT { fog_colour = srgb_decode(fog_colour); }
    var keep = 1.0 - fraction;
    var add = fog_colour * fraction;
    let share = fog_layer_share(frame.fog_layer, at);
    if share > 0.0 {
        var mist = fog_layer_mist(frame.fog_layer, at);
        if LINEAR_LIGHT { mist = fog_layer_mist_linear(frame.fog_layer, at); }
        keep *= 1.0 - share;
        add = add * (1.0 - share) + mist * share;
    }
    return vec4<f32>(keep, add);
}

@vertex
fn vs_foliage(@builtin(vertex_index) index: u32, plant: FoliagePlant) -> FoliageVaryings {
    var out: FoliageVaryings;
    {{FOLIAGE_PADDING_SKIP}}if FOLIAGE_EARLY && foliage_size_seen(plant) <= 0.0 {
        out.clip = FOLIAGE_OFF_SCREEN;
        return out;
    }
    let placed = foliage_place(index, plant);
    out.clip = frame.clip * vec4<f32>(placed.at, 1.0);
    out.uv = placed.uv;
    out.root = placed.root;
    let n = placed.up;
    let ambient = frame.light.w;
    let lambert = abs(dot(n, normalize(frame.light.xyz)));
    var fixed = vec3<f32>(ambient + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 {
        fixed = clamp(authored_fixed(n, placed.foot, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (FOLIAGE_PROBE & 1u) == 0u && frame.shadow.params.x > 0.5 {
        let lit = foliage_lit(placed.foot + n * (plant.height * 0.5));
        if lit < 1.0 {
            fixed = max(fixed - key_share(n) * (1.0 - lit), vec3<f32>(0.0));
        }
    }
    // **The searchlight** (ADR 0314), as the trees and rocks take it: at the
    // plant's middle, where its key light's shadow is read, by the ground's
    // normal its light is made by, so a plant in the pool is as bright as
    // the ground it stands on, darker toward its root.
    let middle = placed.foot + n * (plant.height * 0.5);
    fixed += searchlight(frame.shadow, middle, n);
    if LINEAR_LIGHT && EXPOSURE != 0.0 {
        if EXPOSURE < 0.0 { fixed = pow(max(fixed, vec3<f32>(0.0)), vec3<f32>(2.2)); }
        else { fixed *= EXPOSURE; }
    }
    // Darker toward the root, where the plant shades itself.
    out.light = fixed * mix(0.62, 1.15, placed.root);
    var tint = plant.tint.rgb;
    if LINEAR_LIGHT { tint = srgb_decode(tint); }
    out.tint = tint;
    out.dry = plant.tint.a;
    out.burn = placed.burn;
    var fog = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    if (FOLIAGE_PROBE & 2u) == 0u {
        fog = foliage_fog(placed.at, out.clip.w);
    }
    out.keep = fog.x;
    out.add = fog.yzw;
    return out;
}

@fragment
fn fs_foliage(in: FoliageVaryings) -> @location(0) vec4<f32> {
    var albedo = vec4<f32>(0.5, 0.6, 0.3, 1.0);
    if (FOLIAGE_PROBE & 32u) == 0u {
        albedo = textureSample(material_albedo, material_sampler, in.uv);
        if {{FOLIAGE_COLOUR_TESTS}}(FOLIAGE_PROBE & 64u) == 0u && albedo.a < 0.5 {
            discard;
        }
    }
    var ground = foliage_cell.ground.rgb;
    if LINEAR_LIGHT { ground = srgb_decode(ground); }
    // The root in the ground's colour, so no line shows where it stands.
    // Tan where the ground is dry: its own brightness in the dry colour.
    var leaf = albedo.rgb * in.tint;
    let tan = dot(leaf, vec3<f32>(0.299, 0.587, 0.114)) * FOLIAGE_LEAF_DRY;
    leaf = mix(leaf, tan, in.dry * FOLIAGE_LEAF_MOST);
    // Alight: an ember's band runs down the plant from its tips, the leaf
    // above it charred, the leaf below it still its own.
    var ember = 0.0;
    if in.burn > 0.0 {
        let front = 1.0 - in.burn * 1.7;
        leaf = mix(leaf, leaf * FOLIAGE_CHAR, smoothstep(front - 0.04, front + 0.16, in.root));
        let off = (in.root - front) / 0.07;
        ember = exp(-off * off) * (1.0 - smoothstep(0.7, 0.95, in.burn));
    }
    let base = mix(ground, leaf, smoothstep(0.0, max(foliage_cell.ground.w, 1.0e-3), in.root));
    var colour = (base * in.light + FOLIAGE_EMBER * ember) * in.keep + in.add;
    if LINEAR_LIGHT { colour = srgb_encode(colour); }
    // Only surviving blades replace the ground marker. Their shadows
    // multiply RGB alone and transparent holes still show wet soil.
    return vec4<f32>(colour, 1.0 - frame.ground[3].w);
}
{{FOLIAGE_DEPTH_PASS}}
// The share of a plant's reach its shadow is gone by (`dressing::foliage`'s
// `SHADOW_REACH`).
const SHADOW_REACH: f32 = 0.3;

struct FoliageShadowVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The share of the ground's colour the shadow leaves.
    @location(1) left: f32,
}

// **A plant's shadow: the plant laid on the ground** (ADR 0209 section 5).
// Each corner goes along the key light's way onto the ground's plane at the
// plant's foot, and the ground there is multiplied by what the key light's
// loss leaves. As strong as the plant is large on the screen, gone before
// the plant is; none where the plant itself stands in a shadow.
@vertex
fn vs_foliage_shadow(@builtin(vertex_index) index: u32, plant: FoliagePlant) -> FoliageShadowVaryings {
    {{FOLIAGE_PADDING_SHADOW}}if FOLIAGE_EARLY {
        // Its strength's two terms that need no placing: the plant's size,
        // and its distance over its height against the shadows' reach.
        let d = length(foliage_cell.origin.xyz + plant.at);
        let far = 1.0 - smoothstep(foliage_cell.fade.y * SHADOW_REACH * 0.6, foliage_cell.fade.y * SHADOW_REACH, d / max(plant.height, 1.0));
        if foliage_cell.shadow.x * far <= 0.0 || foliage_size_seen(plant) <= 0.0 {
            var gone: FoliageShadowVaryings;
            gone.clip = FOLIAGE_OFF_SCREEN;
            gone.left = 1.0;
            return gone;
        }
    }
    let placed = foliage_place(index, plant);
    var travel = normalize(frame.light.xyz);
    if frame.authored[0].w > 0.5 && frame.authored[1].w < 0.5 {
        travel = normalize(frame.authored[1].xyz);
    }
    if frame.shadow.key_colour.w > 0.5 {
        travel = normalize(frame.shadow.key.xyz);
    }
    let n = placed.up;
    // A low light's shadow held to about four times the plant's height.
    let along = min(dot(travel, n), -0.24);
    let t = dot(placed.foot - placed.at, n) / along;
    let d = length(placed.foot);
    let at = placed.at + travel * t + n * (2.0 + d * 0.0006);
    var out: FoliageShadowVaryings;
    out.clip = frame.clip * vec4<f32>(at, 1.0);
    out.uv = placed.uv;
    // Gone by `SHADOW_REACH` of the plant's reach, where the cells stop
    // drawing shadows, so none ends at a cell's edge.
    var strength = foliage_cell.shadow.x * placed.size
        * (1.0 - smoothstep(foliage_cell.fade.y * SHADOW_REACH * 0.6, foliage_cell.fade.y * SHADOW_REACH, d / max(plant.height, 1.0)));
    if frame.shadow.params.x > 0.5 {
        strength *= foliage_lit(placed.foot + n * (plant.height * 0.5));
    }
    strength *= foliage_fog(at, out.clip.w).x;
    out.left = 1.0 - strength;
    return out;
}

@fragment
fn fs_foliage_shadow(in: FoliageShadowVaryings) -> @location(0) vec4<f32> {
    let albedo = textureSample(material_albedo, material_sampler, in.uv);
    if albedo.a < 0.5 {
        discard;
    }
    return vec4<f32>(vec3<f32>(in.left), 1.0);
}
