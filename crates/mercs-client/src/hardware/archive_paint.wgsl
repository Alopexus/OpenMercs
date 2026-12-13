
// **The remade paint and metal on an archive Mech, by projection** (ADR
// 0265, `crate::archive_paint`; a trial behind MERCS_ARCHIVE_PAINT=projection,
// appended to the remade shader's text only when the lever asks). The
// fragment calls the remade shader's own functions; what a remade Mech reads
// from its maps this takes from a strip of texels a face (`uv.x` its texel,
// `uv.y` its plate value) and from the camouflage's fields evaluated at the
// fragment's place in the rest pose.

// `material.py`'s camouflage fields, as shares of the Mech's height.
const AP_STRIPE_PERIOD: f32 = 0.07;
const AP_STRIPE_DIRECTION: vec3<f32> = vec3<f32>(0.35, 0.15, 1.0);
const AP_STRIPE_WARP: f32 = 1.2;
const AP_BLOTCH_SIZE: f32 = 0.11;
// The strip's width (`archive_paint::ROW`).
const AP_ROW: i32 = 256;
// What takes this value noise's spread to Blender's noise's: the remade
// atlases' blotch fields hold a deviation of 0.076 about a half, this noise
// 0.109 at four octaves and 0.121 at three.
const AP_SPREAD_FOUR: f32 = 0.70;
const AP_SPREAD_THREE: f32 = 0.66;

// An integer hash of a lattice point (the memory note's lesson: a sine's
// hash differs by GPU far from zero).
fn ap_hash(c: vec3<i32>) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (bitcast<u32>(c.z) * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

fn ap_noise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(ap_hash(i), ap_hash(i + vec3(1, 0, 0)), u.x),
                mix(ap_hash(i + vec3(0, 1, 0)), ap_hash(i + vec3(1, 1, 0)), u.x), u.y);
    let b = mix(mix(ap_hash(i + vec3(0, 0, 1)), ap_hash(i + vec3(1, 0, 1)), u.x),
                mix(ap_hash(i + vec3(0, 1, 1)), ap_hash(i + vec3(1, 1, 1)), u.x), u.y);
    return mix(a, b, u.z);
}

// Blender's noise of `detail` + 1 octaves, its spread brought to Blender's;
// `seed` stands for its fourth coordinate.
fn ap_field(p: vec3<f32>, octaves: u32, roughness: f32, spread: f32, seed: f32) -> f32 {
    var sum = 0.0;
    var total = 0.0;
    var amplitude = 1.0;
    var q = p + vec3<f32>(seed * 1.7, seed * 3.1, seed * 0.9);
    for (var i = 0u; i < octaves; i += 1u) {
        sum += amplitude * ap_noise(q);
        total += amplitude;
        amplitude *= roughness;
        q *= 2.0;
    }
    return 0.5 + (sum / total - 0.5) * spread;
}

// **The four fields at a place in the rest pose**, `q` in Mech heights in
// the bay's axes (`z` up), as `material.py` bakes them: the plate's (the
// face's own), the stripes, the two blotches.
fn ap_fields(q: vec3<f32>, plate: f32) -> vec4<f32> {
    let along = dot(q, AP_STRIPE_DIRECTION) / AP_STRIPE_PERIOD;
    let wander = (ap_field(q * 5.0, 3u, 0.5, AP_SPREAD_THREE, 13.0) - 0.5) * AP_STRIPE_WARP * 2.0;
    let wave = sin((along + wander) * 6.28318531);
    let ends = ramp(ap_field(q * 9.0, 3u, 0.5, AP_SPREAD_THREE, 17.0), 0.22, 0.45);
    let stripe = (0.5 + 0.5 * wave) * ends;
    let blotch_a = ap_field(q / AP_BLOTCH_SIZE, 4u, 0.55, AP_SPREAD_FOUR, 19.0);
    let blotch_b = ap_field(q / AP_BLOTCH_SIZE, 4u, 0.55, AP_SPREAD_FOUR, 23.0);
    return vec4<f32>(plate, stripe, blotch_a, blotch_b);
}

@fragment
fn fs_archive(in: Varyings) -> @location(0) vec4<f32> {
    let index = i32(in.uv.x + 0.5);
    let at = vec2<i32>(index % AP_ROW, index / AP_ROW);
    let albedo = textureLoad(albedo_map, at, 0).rgb;
    let orm = textureLoad(orm_map, at, 0).rgb;
    let mask = textureLoad(paint_map, at, 0).r;
    // A face's own normal, turned to the eye: the archive's faces are flat
    // and one-sided by their winding, which this does not rely on.
    var n = normalize(in.normal);
    if dot(n, in.position) > 0.0 {
        n = -n;
    }
    if frame.shadow.params.x > 0.5 {
        shadow_lit = shadow_visibility(frame.shadow, in.position, n);
    }
    let fields = ap_fields(in.hull * 100.0 / max(draw.fit.w, 1.0), in.uv.y);
    let damage = damage_at(in.section, in.hull);
    var colour: vec3<f32>;
    if in.glass != 0u {
        colour = srgb_encode(glass(n, in.position, in.rest_y));
    } else {
        // No number and no insignia: their slots' `b` is 0.
        var dressed = livery(albedo, mask, fields, vec4<f32>(0.0), vec4<f32>(0.0));
        dressed = mix(dressed, insides(in.hull), damage.hole);
        dressed = mix(dressed, STEEL, damage.rim);
        let surface = mix(orm, vec3<f32>(orm.r, 0.3, 1.0), damage.rim);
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
    let worn_colour = mix(battle_worn(lit, in.section, in.hull), lit * 0.75, damage.hole + damage.rim);
    colour = srgb_encode(worn_colour + embers(damage, in.hull));
    return vec4<f32>(fogged(colour, in.depth, in.position), 1.0);
}
