// **The relief ground's material by height, shape and patch, without
// visible tiling** (task M8, wave 5; `resident_world/terrain_variety.rs`).
// Enhanced only: the relief ground's paired shallow layer, where the
// material block's `variety.x` is on. Read with `slope_materials.wgsl`
// (its value noise and hash, the blend's second material A/B slots 9 and
// 10 and the storage field at 11), in `terrain_ground.wgsl`, and since M9 in
// `world.wgsl` on a remade sheet's draw alone, from the sheets' own field.
//
// - **Variants per patch**: the ground is cut into cells (`variety_terms.x`
//   metres, on a lattice turned 36.9° and warped so no join runs straight);
//   each cell draws its material turned by its own angle, mirrored or not,
//   and offset, from an integer hash of the cell (the same for every player
//   and frame); a rippled ground keeps its wind (offset only). The joins
//   blend over a band each side, led by the layers' heights so a join reads
//   as one material lying over the other.
// - **Broad patches**: a value noise of 230 m and 90 m puts the family's
//   variant (slot B, `mercs-texgen`'s `variants`) across flat ground.
// - **Height**: the field's relative height (green; the ground less its
//   mean over about 200 m): valley floors take the variant, high ground a
//   paler, drier tone.
// - **Shape**: the field's curvature (blue; convex ridges up): rock on
//   ridgelines, the variant and a darker tone in troughs.
// - **Macro variation**: brightness and saturation drift over 110 m and
//   420 m, and the roughness with them.
// Height and shape fade out where the relief's masks hold the ground flat
// (the field's alpha), so the ground round structures and roads keeps the
// plain material. No texture is added; what the parts cost is counted in
// `MERCS_TERRAIN_VARIETY_DEBUG=samples`.

struct Variety {
    albedo: vec3<f32>,
    // Tangent space, -1 to 1, in the paired layer's frame, not normalised.
    normal: vec3<f32>,
    orm: vec3<f32>,
    // The steep rock's weight the shape and height ask for.
    rock: f32,
    // Red: the rock share; green: the variant's share; blue: the cell.
    debug: vec3<f32>,
    // Texture samples taken (the cost instrument).
    samples: f32,
}

// The debug view a fragment draws (`variety_terms.w`), 0 for none.
var<private> variety_debug: vec4<f32>;

const VARIETY_TAU: f32 = 6.28318531;
// The lattice's turn, 3-4-5 (36.9°), as N12's turned layer.
const VARIETY_TURN: mat2x2<f32> = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
// Each side of a join, as a share of the cell.
const VARIETY_BAND: f32 = 0.14;

// **How the variants' cells are drawn** (`terrain_variety.rs`'s
// `PATH_LEVER`; ADR 0146, round five's ground-variety lane for the GTX
// 960): 0 is the path as M8 drew it, kept as the control; bit 1 sums each
// cell's taps as they are taken (`variety_sum`), with no array of taps
// kept; bit 2 takes no layer the blend between them cannot show; bit 4
// (round six's ground-var2 lane) takes the relief ground's emission map only
// where its material or its steep rock emits (`terrain_ground.wgsl`). All
// are exact; the default is the first two (bit 4 saved nothing on the
// GTX 960 once the noise layers were packed).
const VARIETY_PATH: u32 = {{VARIETY_PATH}};
const VARIETY_SUM: u32 = 1u;
const VARIETY_LAYERS: u32 = 2u;
const VARIETY_EMISSION: u32 = 4u;

fn variety_has(bit: u32) -> bool {
    return (VARIETY_PATH & bit) != 0u;
}

// **An instrument for timing the variety's parts** (`variety_path.rs`'s
// `PROBE_LEVER`, round six's ground-var2 lane): each bit knocks one part
// out, the look changing with it; 0, the default, draws everything. 1 one
// cell; 2 no paired ORM; 4 no paired normal; 8 no height lead; 16 no turn;
// 32 the field's nearest texel; 64 no noise but layer 0; 128 no variant
// layer; 256 no variety rock; 512 no paired albedo; 1024 no emission
// sample; 2048 no variant surface; 4096 the paired normal fetched, its
// value unused; 8192 the lead of 4 as two squares; 16384 no cells' warp
// fetch (item 17's layout; the warp none); 32768 no fine breakup fetch; 65536 no macro
// variation fetch (none); 131072 no layer 0 fetch (the patches none, and
// with the layers packed the warp).
const VARIETY_PROBE: u32 = {{VARIETY_PROBE}};
fn variety_probe(bit: u32) -> bool {
    return (VARIETY_PROBE & bit) != 0u;
}

fn variety_texel(i: i32, j: i32) -> vec4<f32> {
    let last = i32(BLEND_SIDE) - 1;
    let at = u32(clamp(j, 0, last)) * BLEND_SIDE + u32(clamp(i, 0, last));
    return unpack4x8unorm(blend_mask[at]);
}

// The field at `uv` (the blend's mask coordinates), filtered between texel
// centres, held at its edges: red unused, green the relative height, blue
// the curvature (each 0.5 for none), alpha the relief's mask.
fn variety_field(uv: vec2<f32>) -> vec4<f32> {
    let t = clamp(uv, vec2<f32>(-1.0), vec2<f32>(2.0)) * f32(BLEND_SIDE) - vec2<f32>(0.5);
    let f = floor(t);
    let s = t - f;
    let i = vec2<i32>(f);
    if variety_probe(32u) {
        return variety_texel(i.x, i.y);
    }
    let top = mix(variety_texel(i.x, i.y), variety_texel(i.x + 1, i.y), s.x);
    let bottom = mix(variety_texel(i.x, i.y + 1), variety_texel(i.x + 1, i.y + 1), s.x);
    return mix(top, bottom, s.y);
}

// **The remade sheets' field** (M9, `resident_world/sheet_variety.rs`): the
// sheets' own surface in the relief field's frame and texel, laid behind
// the relief's field in the same binding (texels `BLEND_SIDE²` on), its
// channels the relief field's (green the relative height, blue the
// curvature, alpha the sheets' open ground). Read on a remade sheet's draw
// in `world.wgsl` only.
fn sheet_texel(i: i32, j: i32) -> vec4<f32> {
    let last = i32(BLEND_SIDE) - 1;
    let at = BLEND_SIDE * BLEND_SIDE + u32(clamp(j, 0, last)) * BLEND_SIDE + u32(clamp(i, 0, last));
    return unpack4x8unorm(blend_mask[at]);
}

fn sheet_field(uv: vec2<f32>) -> vec4<f32> {
    let t = clamp(uv, vec2<f32>(-1.0), vec2<f32>(2.0)) * f32(BLEND_SIDE) - vec2<f32>(0.5);
    let f = floor(t);
    let s = t - f;
    let i = vec2<i32>(f);
    let top = mix(sheet_texel(i.x, i.y), sheet_texel(i.x + 1, i.y), s.x);
    let bottom = mix(sheet_texel(i.x, i.y + 1), sheet_texel(i.x + 1, i.y + 1), s.x);
    return mix(top, bottom, s.y);
}

// A cell's 32 bits: the same on every device.
fn variety_cell_bits(c: vec2<i32>, salt: u32) -> u32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return h ^ (h >> 16u);
}

// **A cell's look**: its turn (and mirror) as the matrix from the ground's
// frame into the image's, and its offset in the image.
struct VarietyCell {
    turn: mat2x2<f32>,
    mirror: f32,
    offset: vec2<f32>,
}

fn variety_cell(c: vec2<i32>, salt: u32) -> VarietyCell {
    let h = variety_cell_bits(c, salt);
    let turn = f32(h & 0xffffu) / 65536.0;
    // A wind-aligned material (`variety.x` 2: ripples) keeps its direction:
    // turned by at most 4 degrees, never mirrored, only offset.
    let aligned = material.variety.x > 1.5;
    let angle = select(turn * VARIETY_TAU, (turn - 0.5) * 0.14, aligned);
    var out: VarietyCell;
    out.turn = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
    if variety_probe(16u) {
        out.turn = mat2x2<f32>(1.0, 0.0, 0.0, 1.0);
    }
    out.mirror = select(1.0, -1.0, ((h >> 16u) & 1u) == 1u && !aligned);
    out.offset = vec2<f32>(f32((h >> 17u) & 0x7fu) / 128.0, f32(h >> 24u) / 256.0);
    return out;
}

// One sample of the paired layer's three maps in a cell's look at `q`
// (repeats from the cell's anchor) with gradients `gx`, `gy` (repeats a
// pixel): the albedo, the normal turned back into the ground's frame, the
// ORM.
struct VarietyTap {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    orm: vec3<f32>,
}

fn variety_frame(cell: VarietyCell, v: vec2<f32>) -> vec2<f32> {
    return cell.turn * vec2<f32>(v.x * cell.mirror, v.y);
}

fn variety_back(cell: VarietyCell, n: vec2<f32>) -> vec2<f32> {
    // The image's tangent normal into the ground's: for the image read at
    // `turn * mirror * q`, the bump is `mirror * turn * n` (the derivation
    // is in the module's account, `terrain_variety.rs`; N12's turned layer
    // is the case with no mirror).
    let r = cell.turn * n;
    return vec2<f32>(r.x * cell.mirror, r.y);
}

fn variety_tap_a(cell: VarietyCell, q: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> VarietyTap {
    let uv = variety_frame(cell, q) + cell.offset;
    let dx = variety_frame(cell, gx);
    let dy = variety_frame(cell, gy);
    var out: VarietyTap;
    out.albedo = vec3<f32>(0.4, 0.35, 0.3);
    if !variety_probe(512u) {
        out.albedo = textureSampleGrad(material_albedo, material_sampler, uv, dx, dy).rgb;
    }
    out.normal = vec3<f32>(0.0, 0.0, 1.0);
    if !variety_probe(4u) {
        let n = textureSampleGrad(material_normal, material_sampler, uv, dx, dy).xyz * 2.0 - vec3<f32>(1.0);
        out.normal = vec3<f32>(variety_back(cell, n.xy), n.z);
        if variety_probe(4096u) {
            out.normal = vec3<f32>(0.0, 0.0, 1.0) + 1e-20 * n;
        }
    }
    out.orm = vec3<f32>(1.0, 0.6, 0.0);
    if !variety_probe(2u) {
        out.orm = textureSampleGrad(material_orm, material_sampler, uv, dx, dy).rgb;
    }
    return out;
}

fn variety_tap_b(cell: VarietyCell, q: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> VarietyTap {
    let uv = variety_frame(cell, q) + cell.offset;
    let dx = variety_frame(cell, gx);
    let dy = variety_frame(cell, gy);
    var out: VarietyTap;
    out.albedo = textureSampleGrad(blend_albedo, material_sampler, uv, dx, dy).rgb;
    var s = vec4<f32>(0.5, 0.5, 0.6, 1.0);
    if !variety_probe(2048u) {
        s = textureSampleGrad(blend_surface, material_sampler, uv, dx, dy);
    }
    let nxy = s.xy * 2.0 - vec2<f32>(1.0);
    out.normal = vec3<f32>(variety_back(cell, nxy), sqrt(max(1.0 - dot(nxy, nxy), 0.0)));
    out.orm = vec3<f32>(s.w, s.z, 0.0);
    return out;
}

// **The lattice about a point** for the summed path: the point's cell, the
// neighbours' direction across the nearer join on each axis and each axis's
// own share, `variety_cells`' terms to the bit with no arrays to index (a
// shader's private array indexed in a loop may be kept in memory, not in
// registers: the GTX 960 paid 2.5 ms of the city's 8.5 for it).
struct VarietyLattice {
    base: vec2<i32>,
    toward: vec2<i32>,
    own: vec2<f32>,
}

fn variety_lattice(metres: vec2<f32>, size: f32, warp_noise: vec2<f32>) -> VarietyLattice {
    let warp = warp_noise - vec2<f32>(0.5);
    let g = VARIETY_TURN * (metres / size) + 0.6 * warp;
    let c = floor(g);
    let f = g - c;
    let to_join = min(f, vec2<f32>(1.0) - f);
    var out: VarietyLattice;
    out.own = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), clamp(vec2<f32>(0.5) + to_join / (2.0 * VARIETY_BAND), vec2<f32>(0.0), vec2<f32>(1.0)));
    out.toward = vec2<i32>(select(1, -1, f.x < 0.5), select(1, -1, f.y < 0.5));
    out.base = vec2<i32>(c);
    return out;
}

// Cell `k` (0 the point's own; bit 0 across the `x` join, bit 1 across the
// `y`), as `variety_cells` numbers them, and its share.
fn variety_lattice_cell(l: VarietyLattice, k: u32) -> vec2<i32> {
    return l.base + vec2<i32>(select(0, l.toward.x, (k & 1u) != 0u), select(0, l.toward.y, (k & 2u) != 0u));
}

fn variety_lattice_share(l: VarietyLattice, k: u32) -> f32 {
    let sx = select(l.own.x, 1.0 - l.own.x, (k & 1u) != 0u);
    let sy = select(l.own.y, 1.0 - l.own.y, (k & 2u) != 0u);
    return sx * sy;
}

// **One layer over the cells a pixel needs** (`layer_b` the variant's maps,
// else the paired layer's), led by the layers' heights: `variety_lead`'s
// weights, summed as each cell's taps are taken and divided by their total
// at the end, so no cell's taps are kept. The same as the full path's sum
// but for the order of its rounding (within a level in the stills).
struct VarietySum {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    orm: vec3<f32>,
    samples: f32,
}

fn variety_sum(l: VarietyLattice, metres: vec2<f32>, size: f32, per_metre: f32, gx: vec2<f32>, gy: vec2<f32>, layer_b: bool, edge: f32) -> VarietySum {
    let lead = 8.0 * edge;
    var out: VarietySum;
    out.albedo = vec3<f32>(0.0);
    out.normal = vec3<f32>(0.0);
    out.orm = vec3<f32>(0.0);
    out.samples = 0.0;
    var total = 0.0;
    for (var k = 0u; k < 4u; k += 1u) {
        var share = variety_lattice_share(l, k);
        if variety_probe(1u) {
            share = select(0.0, 1.0, k == 0u);
        }
        if share > 0.001 {
            let cell = variety_lattice_cell(l, k);
            let anchor = transpose(VARIETY_TURN) * ((vec2<f32>(cell) + vec2<f32>(0.5)) * size);
            let q = (metres - anchor) * per_metre;
            var tap: VarietyTap;
            if layer_b {
                tap = variety_tap_b(variety_cell(cell, 28u), q, gx, gy);
                out.samples += 2.0;
            } else {
                tap = variety_tap_a(variety_cell(cell, 27u), q, gx, gy);
                out.samples += 3.0;
            }
            var w = share;
            if variety_probe(8192u) && lead == 4.0 {
                let x = blend_height(tap.albedo, tap.orm.r) + 0.05;
                let x2 = x * x;
                w = share * (x2 * x2);
            } else if !variety_probe(8u) {
                w = share * pow(blend_height(tap.albedo, tap.orm.r) + 0.05, lead);
            }
            out.albedo += tap.albedo * w;
            out.normal += tap.normal * w;
            out.orm += tap.orm * w;
            total += w;
        }
    }
    if total > 0.0 {
        out.albedo /= total;
        out.normal /= total;
        out.orm /= total;
    }
    return out;
}

// **The four cells about a point and their shares**: the lattice
// coordinate's cell, its neighbours across the nearer join on each axis,
// and the product of each axis's share, which is 1 inside a cell, a half
// on a join and continuous everywhere.
struct VarietyCells {
    cell: array<vec2<i32>, 4>,
    share: vec4<f32>,
    // Each cell's anchor in metres from the field's corner.
    anchor: array<vec2<f32>, 4>,
}

// `warp_noise`: the two warp noises at `2.3 * size`, as `variety_warp`
// gives them.
fn variety_cells(metres: vec2<f32>, size: f32, warp_noise: vec2<f32>) -> VarietyCells {
    let warp = warp_noise - vec2<f32>(0.5);
    let g = VARIETY_TURN * (metres / size) + 0.6 * warp;
    let c = floor(g);
    let f = g - c;
    let to_join = min(f, vec2<f32>(1.0) - f);
    let own = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), clamp(vec2<f32>(0.5) + to_join / (2.0 * VARIETY_BAND), vec2<f32>(0.0), vec2<f32>(1.0)));
    let toward = vec2<i32>(select(1, -1, f.x < 0.5), select(1, -1, f.y < 0.5));
    let base = vec2<i32>(c);
    var out: VarietyCells;
    out.cell[0] = base;
    out.cell[1] = base + vec2<i32>(toward.x, 0);
    out.cell[2] = base + vec2<i32>(0, toward.y);
    out.cell[3] = base + toward;
    out.share = vec4<f32>(own.x * own.y, (1.0 - own.x) * own.y, own.x * (1.0 - own.y), (1.0 - own.x) * (1.0 - own.y));
    for (var k = 0u; k < 4u; k += 1u) {
        // The cell's centre without the warp: one point for every
        // fragment of the cell, so its image does not move inside it.
        out.anchor[k] = transpose(VARIETY_TURN) * ((vec2<f32>(out.cell[k]) + vec2<f32>(0.5)) * size);
    }
    return out;
}

// **The cells' two warp noises** at `metres`: from the bake where it
// answers and was made for this `size` (`ground_noise.rs`), else evaluated;
// with the layers packed (`GROUND_NOISE_PACKED`) they are layer 0's red and
// green, `layer0` (fetched already for the patches).
fn variety_warp(metres: vec2<f32>, size: f32, baked: bool, uv: vec2<f32>, layer0: vec4<f32>) -> vec2<f32> {
    if baked && size == GROUND_NOISE_CELL {
        if GROUND_NOISE_PACKED {
            return layer0.xy;
        }
        if variety_probe(16384u) {
            return vec2<f32>(0.5);
        }
        return noise_layer(uv, 2).xy;
    }
    return vec2<f32>(
        blend_noise(metres / (2.3 * size), 21u),
        blend_noise(metres / (2.3 * size), 22u),
    );
}

// A layer's sharpened shares: each cell's share times its height to the
// power the edge asks, renormalised; a share of 0 stays 0, so the blend is
// continuous at a band's edge.
fn variety_lead(share: vec4<f32>, heights: vec4<f32>, edge: f32) -> vec4<f32> {
    let k = 8.0 * edge;
    let led = share * pow(heights + vec4<f32>(0.05), vec4<f32>(k));
    let total = dot(led, vec4<f32>(1.0));
    if total <= 0.0 {
        return share;
    }
    return led / total;
}

// **The ground's layer at `p`** (eye-relative), with `base_uv` the paired
// layer's own coordinate (used where the variants are off) and `px`, `py`
// its position's gradients.
fn variety_layers(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, base_uv: vec2<f32>, base_x: vec2<f32>, base_y: vec2<f32>) -> Variety {
    return variety_layers_with(variety_field(frame.blend_origin.xy + p.xz / BLEND_DOMAIN), p, px, py, base_uv, base_x, base_y);
}

// **The layer from a given field** (`field`, the relief's or the remade
// sheets' at `p`): everything else is the same function of world `x` and
// `z`, so the two surfaces' patterns meet at their seam.
fn variety_layers_with(field: vec4<f32>, p: vec3<f32>, px: vec3<f32>, py: vec3<f32>, base_uv: vec2<f32>, base_x: vec2<f32>, base_y: vec2<f32>) -> Variety {
    let uv = frame.blend_origin.xy + p.xz / BLEND_DOMAIN;
    let metres = uv * (BLEND_DOMAIN * 0.01);
    let height_k = material.variety.y;
    let shape_k = material.variety.z;
    let patch_k = material.variety.w;
    let size = material.variety_terms.x;
    let macro_k = material.variety_terms.y;
    let edge = material.variety_terms.z;
    // Repeats per metre, and the gradients in repeats a pixel.
    let per_metre = 100.0 * frame.slope_origin.w;
    let gx = px.xz * frame.slope_origin.w;
    let gy = py.xz * frame.slope_origin.w;
    var out: Variety;
    out.samples = 0.0;

    // The field: relative height, curvature, the mask.
    let free = field.a;
    let rel = field.g * 2.0 - 1.0;
    let curv = field.b * 2.0 - 1.0;
    let ridge = smoothstep(0.35, 0.9, curv) * free;
    let trough = smoothstep(0.35, 0.9, -curv) * free;
    let high = smoothstep(0.2, 1.0, rel) * free;
    let low = smoothstep(0.2, 1.0, -rel) * free;
    // The noises from the bake where it answers (`ground_noise.rs`). With
    // the layers packed (`GROUND_NOISE_PACKED`, ADR 0146's amendment) the
    // mark is the macro variation's layer 1 and the cells' warp comes with
    // the patches in layer 0: two layers' texels where item 17's layout
    // took three, the same bytes to the bit.
    var baked = true;
    if !variety_probe(64u) {
        if GROUND_NOISE_PACKED {
            baked = noise_marked(uv, 1).w > 0.5;
        } else {
            baked = noise_baked(uv);
        }
    }
    var noise_l0 = vec4<f32>(0.5);
    var breakup: f32;
    if variety_probe(64u) {
        noise_l0 = noise_layer(uv, 0);
        breakup = 0.0;
    } else if baked {
        if !variety_probe(131072u) {
            noise_l0 = noise_layer(uv, 0);
        }
        breakup = 0.0;
        if !variety_probe(32768u) {
            breakup = noise_breakup(uv) - 0.5;
        }
    } else {
        breakup = blend_noise(metres / 13.0, 23u) - 0.5;
    }
    // Rock where the ridgeline is sharpest, broken into outcrops, never all
    // of the ground. (High ground takes a tone, not rock: rock on every
    // crest above its surroundings covered a tenth of the open ground in
    // broad sheets, M8's first iteration.)
    out.rock = clamp(0.75 * smoothstep(0.45, 0.95, ridge + 0.5 * breakup) * shape_k, 0.0, 1.0);
    if variety_probe(256u) {
        out.rock = 0.0;
    }

    // Where the family's variant lies: patches, troughs, valley floors.
    var pf: f32;
    if baked {
        pf = 0.65 * noise_l0.w + 0.35 * noise_l0.z;
    } else {
        pf = 0.65 * blend_noise(metres / 230.0, 24u) + 0.35 * blend_noise(metres / 90.0, 25u);
    }
    let patches = smoothstep(0.44, 0.56, pf + 0.15 * breakup) * patch_k;
    let in_trough = smoothstep(0.2, 0.7, trough) * shape_k;
    let in_valley = smoothstep(0.15, 0.7, low) * height_k;
    let wb = clamp(max(patches, max(in_trough, in_valley)), 0.0, 1.0);

    var a_albedo: vec3<f32>;
    var a_normal: vec3<f32>;
    var a_orm: vec3<f32>;
    var b_albedo = vec3<f32>(0.0);
    var b_normal = vec3<f32>(0.0, 0.0, 1.0);
    var b_orm = vec3<f32>(1.0, 1.0, 0.0);
    var cell_debug = 0.0;
    if size > 0.0 && VARIETY_PATH != 0u {
        // **The summed path** (ADR 0146): the full path's look within a
        // level, the taps summed as they are taken.
        var warp_noise = vec2<f32>(0.5);
        if !variety_probe(64u) {
            warp_noise = variety_warp(metres, size, baked, uv, noise_l0);
        }
        let lattice = variety_lattice(metres, size, warp_noise);
        cell_debug = f32(variety_cell_bits(lattice.base, 26u) & 0xffu) / 255.0;
        // **No layer the blend cannot show** (`VARIETY_LAYERS`): the blend
        // below (`blend_edge`) is 0 for any heights at `wb <= 0.2 edge` and 1
        // at `wb >= 1 - 0.2 edge` (the heights' lead is at most `edge / 4`
        // either way), and `mix` at 0 or 1 is the one layer to the bit, so
        // the layer left out was never seen; a margin of 0.001 keeps it so.
        // Inside a patch of the variant the paired layer is not taken.
        var need_a = true;
        var need_b = wb > 0.001;
        if variety_has(VARIETY_LAYERS) {
            need_a = wb < 1.0 - 0.2 * edge + 0.001;
            need_b = need_b && wb > 0.2 * edge - 0.001;
        }
        if variety_probe(128u) {
            need_b = false;
            need_a = true;
        }
        if need_a {
            let a = variety_sum(lattice, metres, size, per_metre, gx, gy, false, edge);
            a_albedo = a.albedo;
            a_normal = a.normal;
            a_orm = a.orm;
            out.samples += a.samples;
        }
        if need_b {
            let b = variety_sum(lattice, metres, size, per_metre, gx, gy, true, edge);
            b_albedo = b.albedo;
            b_normal = b.normal;
            b_orm = b.orm;
            out.samples += b.samples;
        }
    } else if size > 0.0 {
        let cells = variety_cells(metres, size, variety_warp(metres, size, baked, uv, noise_l0));
        cell_debug = f32(variety_cell_bits(cells.cell[0], 26u) & 0xffu) / 255.0;
        var taps: array<VarietyTap, 4>;
        var heights = vec4<f32>(0.0);
        for (var k = 0u; k < 4u; k += 1u) {
            if cells.share[k] > 0.001 {
                let q = (metres - cells.anchor[k]) * per_metre;
                taps[k] = variety_tap_a(variety_cell(cells.cell[k], 27u), q, gx, gy);
                heights[k] = blend_height(taps[k].albedo, taps[k].orm.r);
                out.samples += 3.0;
            }
        }
        let w = variety_lead(cells.share, heights, edge);
        a_albedo = vec3<f32>(0.0);
        a_normal = vec3<f32>(0.0);
        a_orm = vec3<f32>(0.0);
        for (var k = 0u; k < 4u; k += 1u) {
            if cells.share[k] > 0.001 {
                a_albedo += taps[k].albedo * w[k];
                a_normal += taps[k].normal * w[k];
                a_orm += taps[k].orm * w[k];
            }
        }
        if wb > 0.001 {
            var b_heights = vec4<f32>(0.0);
            for (var k = 0u; k < 4u; k += 1u) {
                if cells.share[k] > 0.001 {
                    let q = (metres - cells.anchor[k]) * per_metre;
                    taps[k] = variety_tap_b(variety_cell(cells.cell[k], 28u), q, gx, gy);
                    b_heights[k] = blend_height(taps[k].albedo, taps[k].orm.r);
                    out.samples += 2.0;
                }
            }
            let wbk = variety_lead(cells.share, b_heights, edge);
            b_normal = vec3<f32>(0.0);
            b_orm = vec3<f32>(0.0);
            for (var k = 0u; k < 4u; k += 1u) {
                if cells.share[k] > 0.001 {
                    b_albedo += taps[k].albedo * wbk[k];
                    b_normal += taps[k].normal * wbk[k];
                    b_orm += taps[k].orm * wbk[k];
                }
            }
        }
    } else {
        // **Variants off**: the paired layer as it is drawn today, and the
        // variant at the same repeat, shifted so the two do not line up.
        a_albedo = textureSampleGrad(material_albedo, material_sampler, base_uv, base_x, base_y).rgb;
        a_normal = textureSampleGrad(material_normal, material_sampler, base_uv, base_x, base_y).xyz * 2.0 - vec3<f32>(1.0);
        a_orm = textureSampleGrad(material_orm, material_sampler, base_uv, base_x, base_y).rgb;
        out.samples += 3.0;
        if wb > 0.001 {
            let shifted = base_uv + vec2<f32>(0.37, 0.61);
            b_albedo = textureSampleGrad(blend_albedo, material_sampler, shifted, base_x, base_y).rgb;
            let s = textureSampleGrad(blend_surface, material_sampler, shifted, base_x, base_y);
            let nxy = s.xy * 2.0 - vec2<f32>(1.0);
            b_normal = vec3<f32>(nxy, sqrt(max(1.0 - dot(nxy, nxy), 0.0)));
            b_orm = vec3<f32>(s.w, s.z, 0.0);
            out.samples += 2.0;
        }
    }
    var albedo = a_albedo;
    var normal = a_normal;
    var orm = a_orm;
    var t = 0.0;
    if wb > 0.001 {
        t = blend_edge(wb, blend_height(a_albedo, a_orm.r), blend_height(b_albedo, b_orm.r), edge);
        albedo = mix(a_albedo, b_albedo, t);
        normal = mix(a_normal, b_normal, t);
        orm = mix(a_orm, b_orm, t);
    }
    // Tone: high ground paler and drier, troughs darker.
    albedo *= (1.0 + 0.10 * height_k * high) * (1.0 - 0.12 * shape_k * trough);
    // **The macro variation**: brightness over 110 m and 420 m, the
    // saturation over 260 m, the roughness with the brightness.
    if macro_k > 0.0 {
        var v: f32;
        var c: f32;
        if variety_probe(64u) {
            v = 0.5;
            c = 0.5;
        } else if baked {
            // Fetched again here, though with the layers packed the mark's
            // fetch above was this texel: held from there across the cells'
            // loops it cost the GTX 960 0.33 ms of the city's ground (the
            // registers), fetched again 0.14 ms less than item 17's layout.
            var l1 = vec4<f32>(0.5);
            if !variety_probe(65536u) {
                l1 = noise_layer(uv, 1);
            }
            v = 0.6 * l1.x + 0.4 * l1.y;
            c = l1.z;
        } else {
            v = 0.6 * blend_noise(metres / 110.0, 29u) + 0.4 * blend_noise(metres / 420.0, 30u);
            c = blend_noise(metres / 260.0, 31u);
        }
        albedo *= 1.0 + (v - 0.5) * 0.36 * macro_k;
        let luma = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        albedo = mix(vec3<f32>(luma), albedo, 1.0 + (c - 0.5) * 0.5 * macro_k);
        orm.g = clamp(orm.g + (v - 0.5) * 0.2 * macro_k, 0.0, 1.0);
    }
    out.albedo = clamp(albedo, vec3<f32>(0.0), vec3<f32>(1.0));
    out.normal = normal;
    out.orm = orm;
    out.debug = vec3<f32>(out.rock, t, cell_debug);
    return out;
}
