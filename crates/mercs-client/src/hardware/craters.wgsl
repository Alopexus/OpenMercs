// **The craters pressed into the drawn ground** (ADR 0125,
// `hardware/craters.rs`): visual only. Each a shallow bowl, `-depth (1 -
// r^2)^2` at `r` radii from its centre, with a slightly raised rim about
// `r = 1`, and a scorch reaching out in rays; overlapping bowls add, and
// the ground is never pressed deeper than `CRATER_DEEPEST`.
//
// The words: the records first (centre `x`, `z` from the grid's origin,
// radius, depth, as `f32` bits; the seed; the scorch's strength, the
// light's bend, the cavity's shade, the ground's height, world `y`, and
// the dirt's share in the bowl),
// the grid's headers from `CRATER_HEADERS` (first list word `<< 8`, count
// in the low byte), then the lists (record numbers).
@group(0) @binding(5) var<storage, read> crater_words: array<u32>;
const CRATER_HEADERS: u32 = {{CRATER_HEADERS}};
const CRATER_RECORD: u32 = {{CRATER_RECORD}};
// A cell's side (world units), which the world's faces read.
const CRATER_CELL: f32 = {{CRATER_CELL}};
const CRATER_GRID: i32 = {{CRATER_GRID}};
const CRATER_REACH: f32 = {{CRATER_REACH}};
const CRATER_DEEPEST: f32 = {{CRATER_DEEPEST}};
// The rim's height as a share of the depth, and its width in radii.
const CRATER_RIM: f32 = 0.28;
const CRATER_RIM_WIDTH: f32 = 0.3;
// The scorch's soot, sRGB.
const CRATER_SOOT: vec3<f32> = vec3<f32>(0.2, 0.17, 0.14);
// **The footprints** (ADR 0200): a record whose depth's word carries
// `CRATER_PRINT` is a sole pressed in, its mask's slot in its seed word's
// high half and its way along the ground in the scorch's word. The masks
// from `CRATER_MASKS`, `CRATER_MASK_WORDS` each: the half length and half
// width (world units), two unread, then `CRATER_MASK_SIDE`² profile bytes
// four to a word, the rows from the heel, each byte the print's share of
// its depth, `b / 255 (1 + CRATER_PRINT_RIM) - CRATER_PRINT_RIM`: pressed
// in the sole, pushed up a little about it.
const CRATER_PRINT: u32 = {{CRATER_PRINT}};
const CRATER_MASKS: u32 = {{CRATER_MASKS}};
const CRATER_MASK_WORDS: u32 = {{CRATER_MASK_WORDS}};
const CRATER_MASK_SIDE: i32 = {{CRATER_MASK_SIDE}};
const CRATER_PRINT_RIM: f32 = {{CRATER_PRINT_RIM}};
// **A scrape** (ADR 0200's *Scrapes*): a footprint whose dirt's word holds
// a drag, half the way its sole was dragged each side of its middle in the
// sole's axes `[across, along]`, two signed shares of this (world units).
const CRATER_SCRAPE_MOST: f32 = {{CRATER_SCRAPE_MOST}};
// The steps a scrape's sole is read in along its drag, over its length.
const CRATER_SCRAPE_STEPS: i32 = {{CRATER_SCRAPE_STEPS}};
// No footprint reaches (below any print's least, its ridge's top).
const CRATER_PRINT_NONE: f32 = -1.0e9;
// **The footprints past the craters' bake** (ADR 0200's "Cost",
// `MERCS_FOOTPRINTS_FAR`), where the relief ground walks the records: 0
// none drawn, 1 drawn at the look alone (no parallax: the parallax's steps
// read no print's height, `CRATER_PRINTS_NEAR`), 2 walked at every step
// as the craters are (`CRATER_PRINTS_FULL`). The bake draws them whole.
const CRATER_FAR_PRINTS: u32 = {{CRATER_FAR_PRINTS}};
const CRATER_PRINTS_NONE: u32 = 0u;
const CRATER_PRINTS_NEAR: u32 = 1u;
const CRATER_PRINTS_FULL: u32 = 2u;

// One texel of a mask as the print's share of its depth; the bare ground
// outside it.
fn crater_mask_texel(base: u32, i: i32, j: i32) -> f32 {
    if i < 0 || j < 0 || i >= CRATER_MASK_SIDE || j >= CRATER_MASK_SIDE {
        return 0.0;
    }
    let n = u32(j * CRATER_MASK_SIDE + i);
    let b = (crater_words[base + 4u + (n >> 2u)] >> ((n & 3u) * 8u)) & 255u;
    return f32(b) * ((1.0 + CRATER_PRINT_RIM) / 255.0) - CRATER_PRINT_RIM;
}

// One reading of a sole's mask at `at` (world units in the sole's axes
// `[across, along]` from its middle): `x` the print's share of its depth
// there (filtered between the texels), `yz` that share's slope in those
// axes, a world unit.
fn crater_mask_read(base: u32, at: vec2<f32>, rate: vec2<f32>) -> vec3<f32> {
    let t = at * rate + f32(CRATER_MASK_SIDE) * 0.5 - 0.5;
    let cell = floor(t);
    let f = t - cell;
    let i = i32(cell.x);
    let j = i32(cell.y);
    let a = crater_mask_texel(base, i, j);
    let b = crater_mask_texel(base, i + 1, j);
    let c = crater_mask_texel(base, i, j + 1);
    let e = crater_mask_texel(base, i + 1, j + 1);
    let share = mix(mix(a, b, f.x), mix(c, e, f.x), f.y);
    let per_texel = vec2<f32>(mix(b - a, e - c, f.y), mix(c - a, e - b, f.x));
    return vec3<f32>(share, per_texel * rate);
}

// **A footprint at `d`** from its mask's middle: `x` its share of the
// depth there, `yz` that share's slope along the ground, `[d/dx, d/dz]` a
// world unit. **A scrape's** sole is swept along its drag: the sole read
// at `CRATER_SCRAPE_STEPS + 1` places along the drag over its length that
// way, each where the sole stood with the point under it (none past the
// drag's ends, so they keep the sole's shape), from the middle out; the
// deepest press of them, or where none presses, the highest ridge (the
// soil pushed aside along the scrape); its slope along the drag gone where
// the sole slid past. A place off the mask is not read, and the reading
// stops at a whole press.
fn crater_print_at(record: u32, d: vec2<f32>) -> vec3<f32> {
    let base = CRATER_MASKS + (crater_words[record + 4u] >> 16u) * CRATER_MASK_WORDS;
    let half = max(vec2<f32>(bitcast<f32>(crater_words[base]), bitcast<f32>(crater_words[base + 1u])), vec2<f32>(1.0));
    let along = unpack2x16snorm(crater_words[record + 5u]);
    let across = vec2<f32>(along.y, -along.x);
    // Texels a world unit, across (the columns) and along (the rows).
    let rate = f32(CRATER_MASK_SIDE) * 0.5 / vec2<f32>(half.y, half.x);
    let on_sole = vec2<f32>(dot(d, across), dot(d, along));
    let drag = unpack2x16snorm(crater_words[record + 9u]) * CRATER_SCRAPE_MOST;
    let dragged = dot(drag, drag);
    var best = vec3<f32>(0.0);
    if dragged > 1.0 {
        let reach = sqrt(dragged);
        let way = drag / reach;
        // The sole's length along the drag (its box's), where along the
        // drag the point is, and the mask's box and a texel.
        let length = 2.0 * (abs(way.x) * half.y + abs(way.y) * half.x);
        let s = dot(on_sole, way);
        let held = vec2<f32>(half.y, half.x) + 1.0 / rate;
        var press = vec3<f32>(0.0);
        var ridge = vec3<f32>(0.0);
        var press_slid = false;
        var ridge_slid = false;
        for (var n = 0; n <= CRATER_SCRAPE_STEPS; n++) {
            // 0, +1, -1, +2, -2, ...
            let k = select(-((n + 1) / 2), (n + 1) / 2, (n & 1) == 1);
            let free = s + f32(k) / f32(CRATER_SCRAPE_STEPS) * length;
            let u = clamp(free, -reach, reach);
            let at = on_sole - way * u;
            if any(abs(at) >= held) {
                continue;
            }
            let read = crater_mask_read(base, at, rate);
            if read.x > press.x {
                press = read;
                press_slid = u == free;
            }
            if read.x < ridge.x {
                ridge = read;
                ridge_slid = u == free;
            }
            if press.x >= 1.0 {
                break;
            }
        }
        best = press;
        var slid = press_slid;
        if press.x <= 0.0 {
            best = ridge;
            slid = ridge_slid;
        }
        if slid {
            best = vec3<f32>(best.x, best.yz - way * dot(best.yz, way));
        }
    } else {
        best = crater_mask_read(base, on_sole, rate);
    }
    return vec3<f32>(best.x, across * best.y + along * best.z);
}

struct CraterField {
    // The height the ground is pressed to here (world units, below zero
    // in a bowl), and its slope, `[dh/dx, dh/dz]`.
    height: f32,
    slope: vec2<f32>,
    // The slope the light is bent by: the bowl's, each crater's by its
    // bend.
    bent: vec2<f32>,
    // The scorch's share and the cavity's shade, 0 to 1; and whether any
    // crater reaches here.
    scorch: f32,
    cavity: f32,
    near: bool,
    // The churned dirt's share here, 0 to 1 (`crater_dirt_over`), and the
    // place from the centre and the seed of the crater it is most of.
    dirt: f32,
    dirt_at: vec2<f32>,
    dirt_seed: u32,
}

// **The craters' field at `q`**, a point from the grid's origin, its cells
// `cell` units square; the scorch only `with_scorch` (its angle and its
// waves are the dearest part, and only the last of the parallax's steps
// is shaded). With `gated`, a crater whose ground lies further above or
// below `y` (world) than its reach is passed over: a world face (a terrain
// sheet, a road) at another height than the hit, a roof over it. A
// footprint only `with_prints`.
fn crater_field_at(q: vec2<f32>, cell: f32, with_scorch: bool, y: f32, gated: bool, with_prints: bool) -> CraterField {
    var field = CraterField(0.0, vec2<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, false, 0.0, vec2<f32>(0.0), 0u);
    // The footprints here (ADR 0200): the deepest press of those that
    // reach (a sole pressed over another presses no deeper, and flattens
    // the soil the other pushed up), its slope and bent slope.
    var print_h = CRATER_PRINT_NONE;
    var print_slope = vec2<f32>(0.0);
    var print_bent = vec2<f32>(0.0);
    let at = vec2<i32>(floor(q / cell));
    if at.x < 0 || at.y < 0 || at.x >= CRATER_GRID || at.y >= CRATER_GRID {
        return field;
    }
    let header = crater_words[CRATER_HEADERS + u32(at.y * CRATER_GRID + at.x)];
    let count = header & 255u;
    let first = header >> 8u;
    for (var k = 0u; k < count; k++) {
        let record = crater_words[first + k] * CRATER_RECORD;
        let centre = vec2<f32>(bitcast<f32>(crater_words[record]), bitcast<f32>(crater_words[record + 1u]));
        let radius = bitcast<f32>(crater_words[record + 2u]);
        let depth = bitcast<f32>(crater_words[record + 3u]);
        let d = q - centre;
        let d2 = dot(d, d);
        let reach = radius * CRATER_REACH;
        if d2 >= reach * reach {
            continue;
        }
        if gated && abs(y - bitcast<f32>(crater_words[record + 8u])) > reach + 100.0 {
            continue;
        }
        let depth_word = crater_words[record + 3u];
        if !with_prints && (depth_word & CRATER_PRINT) != 0u {
            continue;
        }
        field.near = true;
        // A footprint: its sole's share of its depth, pressed in and lit
        // by its slope, darkened by its cavity's shade where pressed.
        if (depth_word & CRATER_PRINT) != 0u {
            let pressed = bitcast<f32>(depth_word & ~CRATER_PRINT);
            let print = crater_print_at(record, d);
            if pressed * print.x > print_h {
                print_h = pressed * print.x;
                print_slope = print.yz * pressed;
                print_bent = print.yz * (pressed * bitcast<f32>(crater_words[record + 6u]));
            }
            field.cavity = max(field.cavity, max(print.x, 0.0) * bitcast<f32>(crater_words[record + 7u]));
            continue;
        }
        let distance = sqrt(d2);
        let r = distance / radius;
        let away = select(vec2<f32>(0.0), d / distance, distance > 0.001);
        // The bowl, and its slope along `r`.
        var h = 0.0;
        var dh = 0.0;
        if r < 1.0 {
            let s = 1.0 - r * r;
            h = -depth * s * s;
            dh = 4.0 * depth * r * s;
        }
        // The rim, a ridge about `r = 1`.
        let e = (r - 1.0) / CRATER_RIM_WIDTH;
        let rim = CRATER_RIM * depth * exp(-e * e);
        h += rim;
        dh += rim * (-2.0 * e / CRATER_RIM_WIDTH);
        field.height += h;
        field.slope += away * (dh / radius);
        field.bent += away * (dh / radius) * bitcast<f32>(crater_words[record + 6u]);
        // The cavity: deepest at the centre, none at the rim.
        if r < 1.0 {
            let s = 1.0 - r * r;
            field.cavity = max(field.cavity, s * s * bitcast<f32>(crater_words[record + 7u]));
        }
        // The scorch: at its strength in the bowl, reaching out in rays to
        // between three quarters of a radius and `CRATER_REACH`, by the
        // angle about the centre and the crater's seed, and broken into
        // lumps about a metre across.
        if !with_scorch {
            continue;
        }
        let seed = crater_words[record + 4u];
        let strength = bitcast<f32>(crater_words[record + 5u]);
        let phase = f32(seed & 1023u) * 0.0061359;
        let angle = atan2(d.y, d.x);
        let rays = 0.5 + 0.3 * sin(angle * 7.0 + phase) + 0.2 * sin(angle * 13.0 + phase * 2.7);
        let edge = mix(0.75, CRATER_REACH, clamp(rays, 0.0, 1.0));
        let lumps = 0.5 + 0.5 * sin(d.x * 0.055 + phase) * sin(d.y * 0.047 - phase * 1.3);
        let reached = 1.0 - smoothstep(edge * 0.55, edge, r);
        field.scorch = max(field.scorch, reached * mix(0.7, 1.0, lumps) * strength);
        // **The dirt**: whole in the bowl, its edge ragged about the rim
        // (0.85 to 1.15 radii by noise round the circle), and clods thrown
        // out beyond it to one and a half radii.
        // None past one and a half radii (the clods' farthest; the bowl's
        // ragged edge ends by 1.31), so the three noises are skipped there
        // (ADR 0125's "Cost").
        let share = bitcast<f32>(crater_words[record + 9u]);
        if share > 0.0 && r < 1.5 {
            let ragged = crater_noise(away * 2.2 + vec2<f32>(5.0, 9.0), seed);
            let rim_at = 0.85 + 0.3 * ragged;
            let broken = r + 0.2 * (crater_noise(d / 35.0, seed ^ 0x6a09u) - 0.5);
            var dirt = 1.0 - smoothstep(rim_at - 0.2, rim_at + 0.06, broken);
            let clods = smoothstep(0.62, 0.74, crater_noise(d / 45.0, seed ^ 0x3c6eu));
            dirt = max(dirt, 0.9 * clods * (1.0 - smoothstep(rim_at, 1.5, r))) * share;
            if dirt > field.dirt {
                field.dirt = dirt;
                field.dirt_at = d;
                field.dirt_seed = seed;
            }
        }
    }
    if print_h > CRATER_PRINT_NONE {
        field.height -= print_h;
        field.slope -= print_slope;
        field.bent -= print_bent;
    }
    if field.height < -CRATER_DEEPEST {
        field.height = -CRATER_DEEPEST;
        field.slope = vec2<f32>(0.0);
        field.bent = vec2<f32>(0.0);
    }
    return field;
}

// **The churned dirt in a crater's bowl** (ADR 0125, 2026-11-04: the
// owner's "a dirt texture where the crater is formed rather than an
// indent of the existing texture"): procedural, so the relief ground and
// the world's faces draw it alike, with no image bound. Thrown-up earth
// in clumps of three sizes (about 60, 20 and 7 cm, the smallest faded
// where a pixel covers more than it), the hollows between them damp and
// shaded, the tops drier, under a broad mottle, with the odd stone. Its
// colours, sRGB: damp soil, dry crumbs and a stone's grey.
const CRATER_DIRT_DARK: vec3<f32> = vec3<f32>(0.31, 0.225, 0.15);
const CRATER_DIRT_DRY: vec3<f32> = vec3<f32>(0.64, 0.51, 0.36);
const CRATER_DIRT_STONE: vec3<f32> = vec3<f32>(0.56, 0.54, 0.50);
// The share of the struck ground's own albedo in the dirt's (sand's
// dirt sandier): a tenth, so the dirt stands apart from a dark road's
// asphalt (a quarter left it the asphalt's grey, 2026-11-04).
const CRATER_DIRT_TINT: f32 = 0.1;
// A stone's cell, world units (one in about twenty holds one).
const CRATER_STONE_CELL: f32 = 22.0;
// How much of the scorch the thrown-up dirt covers where it lies whole.
const CRATER_DIRT_SOOT: f32 = 0.75;
// **The dirt set apart from a grey ground** (2026-11-04): on `bet1`'s
// asphalt (a grey of 0.36) the dirt's mean luminance (about 0.38) was the
// road's, and in the buildings' shade a crater read as nothing. Where the
// struck ground is grey (its chroma under `CRATER_DIRT_GREY`) and no
// lighter than the dirt, the dirt is lifted to `CRATER_DIRT_APART` times
// the ground's luminance: pale dust and sub-base on a dark road. A ground
// lighter than the dirt (the tiles) keeps it darker, as it was; a
// coloured one (grass, sand) sets it apart by its hue. In the shade
// (`CRATER_DIRT_SHADE`, the lit colour over the albedo, sRGB) the lift is
// `.y`, in the sun `.x`: in the shade only the ambient lights the bowl and
// its bent light, scorch and cavity leave the dirt the road's own grey,
// so there the dirt goes paler and covers the scorch wholly.
const CRATER_DIRT_MEAN: f32 = 0.38;
const CRATER_DIRT_APART: vec2<f32> = vec2<f32>(1.8, 2.4);
const CRATER_DIRT_SHADE: vec2<f32> = vec2<f32>(0.3, 0.8);
const CRATER_DIRT_GREY: vec2<f32> = vec2<f32>(0.03, 0.08);

// An integer hash of a lattice point and a seed, 0 to 1 (memory
// `shader-hash-integer`: the bits, not a sine).
fn crater_hash(c: vec2<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h & 0xffffffu) / 16777215.0;
}

// Value noise at `p`, 0 to 1, smooth between lattice points.
fn crater_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = crater_hash(i, seed);
    let b = crater_hash(i + vec2<i32>(1, 0), seed);
    let c = crater_hash(i + vec2<i32>(0, 1), seed);
    let d = crater_hash(i + vec2<i32>(1, 1), seed);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

struct CraterDirt {
    // The dirt's albedo, sRGB, and the share of the light its clods leave
    // (their cracks and undersides darker).
    albedo: vec3<f32>,
    shade: f32,
}

// **The dirt at `local`** (world units from its crater's centre), the
// crater's `seed`, where a pixel covers `footprint` world units.
fn crater_dirt(local: vec2<f32>, seed: u32, footprint: f32) -> CraterDirt {
    let fine = 1.0 - smoothstep(3.0, 10.0, footprint);
    let clumps = crater_noise(local / 60.0, seed ^ 0x2545u);
    let clods = crater_noise(local / 20.0 + vec2<f32>(3.7, 1.3), seed ^ 0x9e37u);
    // The finest noise only where it shows (ADR 0125's "Cost").
    var crumbs = 0.5;
    if fine > 0.0 {
        crumbs = mix(0.5, crater_noise(local / 7.0 + vec2<f32>(9.1, 4.2), seed ^ 0x51edu), fine);
    }
    let mottle = crater_noise(local / 150.0, seed ^ 0x7f4au);
    // The churned surface's height, 0 to 1: its tops dry and lit, its
    // hollows damp and in shade.
    let height = 0.45 * clumps + 0.35 * clods + 0.2 * crumbs;
    let dry = smoothstep(0.3, 0.75, height + 0.35 * (mottle - 0.5));
    var albedo = mix(CRATER_DIRT_DARK, CRATER_DIRT_DRY, dry);
    // The odd stone: a jittered disc in a cell of twenty or so, lost once
    // a pixel covers it (and not looked for then).
    var stone = 0.0;
    if footprint < 12.0 {
        let cell = vec2<i32>(floor(local / CRATER_STONE_CELL));
        let pick = crater_hash(cell, seed ^ 0x3b1fu);
        if pick > 0.95 {
            let middle = (vec2<f32>(cell) + vec2<f32>(0.3) + 0.4 * vec2<f32>(crater_hash(cell, seed ^ 0x11u), crater_hash(cell, seed ^ 0x22u))) * CRATER_STONE_CELL;
            let across = length(local - middle) / (CRATER_STONE_CELL * (0.12 + 0.12 * pick));
            stone = (1.0 - smoothstep(0.7, 1.0, across)) * (1.0 - smoothstep(4.0, 12.0, footprint));
        }
    }
    albedo = mix(albedo, CRATER_DIRT_STONE * (0.85 + 0.3 * crumbs), stone);
    let shade = mix(0.65, 1.05, smoothstep(0.25, 0.7, height)) * mix(1.0, 1.1, stone);
    return CraterDirt(albedo, shade);
}

// **The dirt laid over a lit colour**: `colour` the ground's as it was
// lit, `albedo` its albedo in the same space (the light is their
// luminances' ratio), `linear` whether they are in linear light, `share`
// the dirt's share here (`CraterField::dirt`).
fn crater_dirt_over(colour: vec3<f32>, albedo: vec3<f32>, field: CraterField, footprint: f32, linear: bool) -> vec3<f32> {
    if field.dirt <= 0.0 {
        return colour;
    }
    let dirt = crater_dirt(field.dirt_at, field.dirt_seed, footprint);
    let grey = vec3<f32>(0.3, 0.59, 0.11);
    var ground = albedo;
    if linear {
        ground = crater_encode(albedo);
    }
    var own = mix(dirt.albedo, ground, CRATER_DIRT_TINT);
    let light = clamp(dot(colour, grey) / max(dot(albedo, grey), 0.02), 0.0, 4.0);
    // Set apart from a grey ground no lighter than the dirt, the more in
    // the shade.
    let apart = CRATER_DIRT_MEAN / max(dot(ground, grey), 0.02);
    let seen = select(light, pow(light, 1.0 / 2.4), linear);
    let wanted = mix(CRATER_DIRT_APART.y, CRATER_DIRT_APART.x, smoothstep(CRATER_DIRT_SHADE.x, CRATER_DIRT_SHADE.y, seen));
    own = min(own * mix(1.0, max(wanted / apart, 1.0), crater_dirt_lift(albedo, linear)), vec3<f32>(0.92));
    if linear {
        own = crater_decode(own);
    }
    return mix(colour, own * (light * dirt.shade), field.dirt);
}

// **How far the dirt is lifted off a grey ground** (`CRATER_DIRT_APART`),
// 0 to 1, `albedo` the ground's (linear if `linear`): its callers' scorch
// is wholly covered where it is.
fn crater_dirt_lift(albedo: vec3<f32>, linear: bool) -> f32 {
    var ground = albedo;
    if linear {
        ground = crater_encode(albedo);
    }
    let apart = CRATER_DIRT_MEAN / max(dot(ground, vec3<f32>(0.3, 0.59, 0.11)), 0.02);
    let chroma = max(max(ground.r, ground.g), ground.b) - min(min(ground.r, ground.g), ground.b);
    return (1.0 - smoothstep(CRATER_DIRT_GREY.x, CRATER_DIRT_GREY.y, chroma)) * smoothstep(0.8, 1.05, apart);
}

// The share of the scorch the dirt covers where it lies whole, over a
// ground of `albedo`.
fn crater_dirt_soot(albedo: vec3<f32>, linear: bool) -> f32 {
    return mix(CRATER_DIRT_SOOT, 1.0, crater_dirt_lift(albedo, linear));
}

// The field at `q` on the relief ground, whatever the height.
fn crater_field(q: vec2<f32>, cell: f32, with_scorch: bool) -> CraterField {
    return crater_field_at(q, cell, with_scorch, 0.0, false, true);
}

// **Where a view's ray meets the pressed ground**: from `q` on the drawn
// ground, the ray along `view` (the eye to the fragment) carried on until
// it is as far below the drawn ground as the craters press it, by three
// steps of the fixed point; the offset along the ground, `[x, z]`, and the
// field there. The drawn ground's own slope is not counted.
struct CraterHit {
    offset: vec2<f32>,
    field: CraterField,
}

fn crater_hit(q: vec2<f32>, view: vec3<f32>, cell: f32) -> CraterHit {
    return crater_hit_at(q, view, cell, 0.0, false, CRATER_FAR_PRINTS);
}

// The same on a world face at height `y` (world), `gated` as
// `crater_field_at` is: since 2026-11-04 the world's faces take the
// parallax too, so a bowl's dirt and shading lie where the ray meets it.
// The footprints as `prints` says (`CRATER_FAR_PRINTS`'s values).
fn crater_hit_at(q: vec2<f32>, view: vec3<f32>, cell: f32, y: f32, gated: bool, prints: u32) -> CraterHit {
    // The first look and the steps but the last read the height alone
    // (ADR 0125's "Cost"): the same sum as the field's, in the same order.
    var pressed = crater_height_at(q, cell, y, gated, prints);
    var offset = vec2<f32>(0.0);
    if pressed.y < 0.5 {
        let none = CraterField(0.0, vec2<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, false, 0.0, vec2<f32>(0.0), 0u);
        return CraterHit(offset, none);
    }
    // Along the ground per unit of height below it: never past six, a
    // grazing look.
    let down = min(view.y, -0.001);
    var run = view.xz / down;
    let most = 6.0;
    let l = length(run);
    if l > most {
        run *= most / l;
    }
    for (var i = 0; i < 2; i++) {
        offset = run * pressed.x;
        pressed = crater_height_at(q + offset, cell, y, gated, prints);
    }
    offset = run * pressed.x;
    return CraterHit(offset, crater_field_at(q + offset, cell, true, y, gated, prints != CRATER_PRINTS_NONE));
}

// **The craters' height alone at `q`** (`crater_field_at`'s `height`, held
// to `CRATER_DEEPEST` as it is), and 1 if any crater reaches here: what
// the parallax's steps read. A footprint as `prints` says: none, reaching
// here but no height (`CRATER_PRINTS_NEAR`), or whole.
fn crater_height_at(q: vec2<f32>, cell: f32, y: f32, gated: bool, prints: u32) -> vec2<f32> {
    let at = vec2<i32>(floor(q / cell));
    if at.x < 0 || at.y < 0 || at.x >= CRATER_GRID || at.y >= CRATER_GRID {
        return vec2<f32>(0.0);
    }
    let header = crater_words[CRATER_HEADERS + u32(at.y * CRATER_GRID + at.x)];
    let count = header & 255u;
    let first = header >> 8u;
    var height = 0.0;
    var near = 0.0;
    var print_h = CRATER_PRINT_NONE;
    for (var k = 0u; k < count; k++) {
        let record = crater_words[first + k] * CRATER_RECORD;
        let centre = vec2<f32>(bitcast<f32>(crater_words[record]), bitcast<f32>(crater_words[record + 1u]));
        let radius = bitcast<f32>(crater_words[record + 2u]);
        let d = q - centre;
        let d2 = dot(d, d);
        let reach = radius * CRATER_REACH;
        if d2 >= reach * reach {
            continue;
        }
        if gated && abs(y - bitcast<f32>(crater_words[record + 8u])) > reach + 100.0 {
            continue;
        }
        let depth_word = crater_words[record + 3u];
        if (depth_word & CRATER_PRINT) != 0u {
            if prints == CRATER_PRINTS_NONE {
                continue;
            }
            near = 1.0;
            if prints == CRATER_PRINTS_FULL {
                print_h = max(print_h, bitcast<f32>(depth_word & ~CRATER_PRINT) * crater_print_at(record, d).x);
            }
            continue;
        }
        near = 1.0;
        let depth = bitcast<f32>(depth_word);
        let r = sqrt(d2) / radius;
        var h = 0.0;
        if r < 1.0 {
            let s = 1.0 - r * r;
            h = -depth * s * s;
        }
        let e = (r - 1.0) / CRATER_RIM_WIDTH;
        h += CRATER_RIM * depth * exp(-e * e);
        height += h;
    }
    if print_h > CRATER_PRINT_NONE {
        height -= print_h;
    }
    return vec2<f32>(max(height, -CRATER_DEEPEST), near);
}

// sRGB's curves, as the shaders that include this block have them (the
// ground's plain variants do not).
fn crater_decode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn crater_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}
