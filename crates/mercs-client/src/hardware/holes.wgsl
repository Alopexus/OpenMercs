// **The holes blown in buildings' drawn faces** (ADR 0125's building
// holes, `hardware/holes.rs`): visual only. Each a ragged cavity sunk into
// the face it was blown in, seen through by the view's ray (an ellipsoid
// `radius` across the face and `depth` into it, its walls lit by the key
// light where the opening lets it in, darker the deeper), a broken rim of
// chipped material and cracks about it, and a scorch reaching out in rays.
//
// The words: the records first (centre `x`, `z` from the grid's origin and
// its world `y`, the face's unit normal, radius, depth, as `f32` bits; the
// seed; the scorch's strength), the grid's headers from `HOLE_HEADERS`
// (first list word `<< 8`, count in the low byte), then the lists (record
// numbers). The grid is the craters' (`craters.wgsl`), placed by
// `frame.holes`.
@group(0) @binding(6) var<storage, read> hole_words: array<u32>;
const HOLE_HEADERS: u32 = {{HOLE_HEADERS}};
const HOLE_RECORD: u32 = {{HOLE_RECORD}};
const HOLE_CELL: f32 = {{HOLE_CELL}};
const HOLE_GRID: i32 = {{HOLE_GRID}};
const HOLE_REACH: f32 = {{HOLE_REACH}};
// How far from a hole's plane a face may lie and still draw it (world
// units), and how nearly it must face the same way: the face it was blown
// in, not a wall round the corner or a Mech walking past.
const HOLE_PLANE: f32 = 30.0;
const HOLE_FACING: f32 = 0.8;
// The broken rim's outer edge, in the outline's radii, before its chips.
const HOLE_RIM: f32 = 1.12;
// The farthest the outline and its rim reach, in the hole's radii: the
// outline's 1.2 times the rim's 1.42.
const HOLE_OUTLINE: f32 = 1.72;
// The scorch's soot, sRGB, and the broken material: the face's own colour
// a quarter greyed and lighter, fresh broken brick or concrete under the
// weathered face (`HOLE_BROKEN` times as light, at most `HOLE_BROKEN_ADD`
// more).
const HOLE_SOOT: vec3<f32> = vec3<f32>(0.16, 0.14, 0.12);
const HOLE_BROKEN: f32 = 1.5;
const HOLE_BROKEN_ADD: f32 = 0.16;

// **The broken material's colour** under a face of `colour`.
fn hole_broken(colour: vec3<f32>) -> vec3<f32> {
    let grey = dot(colour, vec3<f32>(0.3, 0.59, 0.11));
    let tone = mix(colour, vec3<f32>(grey), 0.25);
    return min(tone * HOLE_BROKEN, tone + vec3<f32>(HOLE_BROKEN_ADD));
}

// An integer hash of a lattice point and a seed, 0 to 1 (memory
// `shader-hash-integer`: the bits, not a sine).
fn hole_hash(c: vec2<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h & 0xffffffu) / 16777215.0;
}

// Value noise at `p`, 0 to 1, smooth between lattice points.
fn hole_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hole_hash(i, seed);
    let b = hole_hash(i + vec2<i32>(1, 0), seed);
    let c = hole_hash(i + vec2<i32>(0, 1), seed);
    let d = hole_hash(i + vec2<i32>(1, 1), seed);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// **A hole's ragged outline** at the angle whose cosine and sine are
// `ring`: its radius there as a share of the hole's, about 0.75 to 1.2,
// lobed and chipped (noise on the circle, so it closes on itself).
fn hole_outline(ring: vec2<f32>, seed: u32) -> f32 {
    let lobes = hole_noise(ring * 1.6 + vec2<f32>(7.0, 3.0), seed);
    let chips = hole_noise(ring * 5.0 + vec2<f32>(11.0, 5.0), seed ^ 0x5bd1u);
    return 0.75 + 0.45 * (0.65 * lobes + 0.35 * chips);
}

// A face's tangent and bitangent about its unit normal `n`, `t` level.
fn hole_basis(n: vec3<f32>) -> mat2x3<f32> {
    var t = vec3<f32>(1.0, 0.0, 0.0);
    if abs(n.y) < 0.9 {
        t = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
    }
    return mat2x3<f32>(t, cross(n, t));
}

// **The holes on a world face**: `colour` as the face was lit, before the
// fog; the face's colour with any hole reaching here drawn. Inside one the
// cavity (and nothing the face glows: a lit window blown out is dark), on
// its rim the broken material and the cracks, about it the scorch.
fn holed_face(in: Varyings, colour: vec3<f32>) -> vec3<f32> {
    let p = fragment_at(in);
    let q = p.xz - frame.holes.xy;
    let at = vec2<i32>(floor(q / HOLE_CELL));
    if at.x < 0 || at.y < 0 || at.x >= HOLE_GRID || at.y >= HOLE_GRID {
        return colour;
    }
    let header = hole_words[HOLE_HEADERS + u32(at.y * HOLE_GRID + at.x)];
    let count = header & 255u;
    if count == 0u {
        return colour;
    }
    let first = header >> 8u;
    let n = normalize(in.normal);
    // The nearest hole's interior (its outline's share at the fragment
    // below 1), and the rim, cracks and scorch of every hole reaching here.
    var best = 1.0;
    var inside = 0u;
    var best_uv = vec2<f32>(0.0);
    var best_edge = 0.0;
    var rim = 0.0;
    var crack = 0.0;
    var scorch = 0.0;
    var near = false;
    for (var k = 0u; k < count; k++) {
        let record = hole_words[first + k] * HOLE_RECORD;
        let hn = vec3<f32>(
            bitcast<f32>(hole_words[record + 3u]),
            bitcast<f32>(hole_words[record + 4u]),
            bitcast<f32>(hole_words[record + 5u]),
        );
        if abs(dot(n, hn)) < HOLE_FACING {
            continue;
        }
        let centre = vec3<f32>(
            bitcast<f32>(hole_words[record]) + frame.holes.x,
            bitcast<f32>(hole_words[record + 2u]) - frame.holes.z,
            bitcast<f32>(hole_words[record + 1u]) + frame.holes.y,
        );
        let d = p - centre;
        let along = dot(d, hn);
        if abs(along) > HOLE_PLANE {
            continue;
        }
        let radius = bitcast<f32>(hole_words[record + 6u]);
        let lateral = d - hn * along;
        let distance = length(lateral);
        if distance >= radius * HOLE_REACH {
            continue;
        }
        near = true;
        let basis = hole_basis(hn);
        let uv = vec2<f32>(dot(lateral, basis[0]), dot(lateral, basis[1]));
        let seed = hole_words[record + 8u];
        let ring = select(vec2<f32>(1.0, 0.0), uv / distance, distance > 0.001);
        // The outline and its rim reach no further than `HOLE_OUTLINE`
        // radii: past it only the cracks and the scorch, measured by the
        // radius alone (the outline's noise is the dearest part).
        var r = distance / radius;
        if distance < radius * HOLE_OUTLINE {
            let edge = radius * hole_outline(ring, seed);
            r = distance / edge;
            if r < best {
                best = r;
                inside = record;
                best_uv = uv;
                best_edge = edge;
            }
        }
        if r >= 1.0 && distance < radius * HOLE_OUTLINE {
            // The rim: chips of the broken material out to about 1.3 of
            // the outline, its outer edge itself ragged.
            let outer = HOLE_RIM + 0.3 * hole_noise(ring * 3.0 + vec2<f32>(2.0, 9.0), seed ^ 0x2c9fu);
            let chip = hole_noise(uv / (radius * 0.12), seed ^ 0x7e11u);
            let near_edge = 1.0 - clamp((r - 1.0) / (outer - 1.0), 0.0, 1.0);
            rim = max(rim, step(r, outer) * smoothstep(0.52, 0.56, chip + 0.4 * near_edge));
        }
        // The cracks: seven thin dark lines out from the outline, a little
        // crooked, a few centimetres wide and narrowing, dying out by two
        // radii.
        let phase = f32(seed & 1023u) * 0.0061359;
        let angle = atan2(uv.y, uv.x);
        let crook = 0.35 * (hole_noise(vec2<f32>(distance / (radius * 0.25), 3.0), seed ^ 0x13u) - 0.5);
        let off = abs(sin(angle * 3.5 + phase + crook)) / 3.5 * distance;
        let fade = 1.0 - smoothstep(1.0, 2.0, r);
        let width = max(radius * 0.035 * fade, 0.5);
        crack = max(crack, (1.0 - smoothstep(0.4 * width, width, off)) * step(1.0, r) * fade);
        // The scorch: rays out to between 1.4 radii and the reach.
        let strength = bitcast<f32>(hole_words[record + 9u]);
        let rays = 0.5 + 0.3 * sin(angle * 7.0 + phase) + 0.2 * sin(angle * 13.0 + phase * 2.7);
        let reach = mix(1.4, HOLE_REACH, clamp(rays, 0.0, 1.0)) * radius;
        let lumps = hole_noise(uv / 60.0, seed ^ 0x99u);
        let reached = 1.0 - smoothstep(reach * 0.5, reach, distance);
        scorch = max(scorch, reached * mix(0.65, 1.0, lumps) * strength);
    }
    if !near {
        return colour;
    }
    let ambient = frame.light.w;
    let plain = max(ambient + (1.0 - ambient) * abs(dot(n, frame.light.xyz)) * frame.terms.x, 0.05);
    let soot = select(srgb_encode(HOLE_SOOT), HOLE_SOOT, LINEAR_LIGHT);
    if best < 1.0 {
        // **The cavity**, seen through: from the fragment on along the
        // view's ray into an ellipsoid the outline across and `depth` deep,
        // to the far wall it meets.
        let hn = vec3<f32>(
            bitcast<f32>(hole_words[inside + 3u]),
            bitcast<f32>(hole_words[inside + 4u]),
            bitcast<f32>(hole_words[inside + 5u]),
        );
        let depth = bitcast<f32>(hole_words[inside + 7u]);
        let seed = hole_words[inside + 8u];
        let basis = hole_basis(hn);
        // Into the face along -hn; the hole faces the eye.
        let into = select(-hn, hn, dot(hn, p) > 0.0);
        let way = normalize(p);
        let rd = vec3<f32>(dot(way, basis[0]), dot(way, basis[1]), dot(way, into));
        let base = max(colour - emitted, vec3<f32>(0.0));
        emitted = vec3<f32>(0.0);
        let r = best_edge;
        let scale = vec3<f32>(1.0 / r, 1.0 / r, 1.0 / depth);
        let o = vec3<f32>(best_uv, 0.0) * scale;
        let dd = max(rd, vec3<f32>(-1.0, -1.0, 0.05)) * scale;
        let a = dot(dd, dd);
        let b = 2.0 * dot(o, dd);
        let c = dot(o, o) - 1.0;
        let t = (-b + sqrt(max(b * b - 4.0 * a * c, 0.0))) / (2.0 * a);
        let hit = vec3<f32>(best_uv, 0.0) + max(rd, vec3<f32>(-1.0, -1.0, 0.05)) * t;
        // Its wall's normal, towards the opening, in the world.
        let grad = hit * scale * scale;
        let inner = -normalize(grad);
        let normal = basis[0] * inner.x + basis[1] * inner.y + into * inner.z;
        // The key light where the opening lets it in: from the far wall
        // towards the light, out through the face's plane within the
        // outline.
        let toward = -frame.light.xyz;
        let tl = vec3<f32>(dot(toward, basis[0]), dot(toward, basis[1]), dot(toward, into));
        var sun = 0.0;
        if tl.z < -0.02 {
            let out = hit.xy + tl.xy * (hit.z / -tl.z);
            sun = 1.0 - smoothstep(0.8 * r, r, length(out));
        }
        let lambert = max(dot(normal, toward), 0.0);
        let deep = clamp(hit.z / depth, 0.0, 1.0);
        // The face's own light at the lip, falling away into the dark
        // deeper in (what reaches round the opening), and the key light
        // where it comes in.
        let occlusion = mix(0.9, 0.04, pow(deep, 1.4));
        let sunlit = (1.0 - ambient) * lambert * sun * frame.terms.x * shadow_lit * mix(1.0, 0.5, deep) / plain;
        // Broken material, lumpy, sooted deeper in.
        let lumps = hole_noise(hit.xy / (r * 0.2) + vec2<f32>(hit.z / (depth * 0.3)), seed ^ 0x4d2u);
        let albedo = hole_broken(base) * mix(0.55, 1.1, lumps);
        var cavity = albedo * min(occlusion + sunlit, 1.4);
        cavity = mix(cavity, cavity * soot, 0.5 * smoothstep(0.2, 0.6, deep));
        return cavity;
    }
    // The rim's broken material, the cracks, then the scorch.
    var out = mix(colour, hole_broken(colour), rim * 0.85);
    out *= 1.0 - 0.75 * crack;
    out = mix(out, out * soot, scorch * (1.0 - 0.7 * rim));
    return out;
}
