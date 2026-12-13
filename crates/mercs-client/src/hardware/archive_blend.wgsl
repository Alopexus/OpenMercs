
// **The blend: the projected paint with the archive Mech's own material laid
// in** (ADR 0265's amendment, `crate::archive_paint`; behind
// MERCS_ARCHIVE_PAINT=blend, appended after `archive_paint.wgsl` with the
// tune's `AB_TUNE` only under that word). The package (`archive_paint::package`
// with `blend`) carries each corner's archive texels in `uv`, its face's index
// in its normal's length (one more than the index), the archive's pictures in
// an atlas in the `camo` slot, each face's place in that atlas in the
// `number` slot and its class's mean colour and its own in the `insignia`
// slot (two texels a face each), its plate value and whether it has a
// picture in the paint strip's `b` and `a`.
//
// AB_TUNE: 0 `multiply` (his word: the archive's value, relative to its
// class's mean, multiplied into the paint's albedo); 1 `fine` (relative to
// the face's own picture's mean: only the detail inside a picture, none of
// the tone between the archive's pictures); 2 `surface` (the multiply, and
// the same value into the occlusion and the roughness: a dark line rougher
// and shadowed, a bright edge smoother).

struct BlendVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) depth: f32,
    @location(4) rest_y: f32,
    @location(5) @interpolate(flat) glass: u32,
    @location(6) @interpolate(flat) section: u32,
    @location(7) hull: vec3<f32>,
    @location(8) @interpolate(flat) face: u32,
}

// `vs_main`'s arithmetic, and the face's index from the normal's length.
@vertex
fn vs_archive_blend(v: Vertex) -> BlendVaryings {
    let at = (v.part & PART_MASK) * 3u;
    let r0 = draw.parts[at];
    let r1 = draw.parts[at + 1u];
    let r2 = draw.parts[at + 2u];
    let p = vec3<f32>(
        dot(r0.xyz, v.position) + r0.w,
        dot(r1.xyz, v.position) + r1.w,
        dot(r2.xyz, v.position) + r2.w,
    );
    var out: BlendVaryings;
    out.clip = frame.view_projection * vec4<f32>(p, 1.0);
    out.position = p;
    out.normal = vec3<f32>(dot(r0.xyz, v.normal), dot(r1.xyz, v.normal), dot(r2.xyz, v.normal));
    out.uv = v.uv;
    out.depth = out.clip.w;
    out.rest_y = v.position.y;
    out.glass = select(0u, 1u, (v.part & GLASS_BIT) != 0u);
    out.section = (v.part >> SECTION_SHIFT) & 0xFFu;
    out.hull = vec3<f32>(
        -v.position.x - draw.hull.x,
        v.position.z - draw.hull.y,
        v.position.y - draw.hull.z,
    ) * 0.01;
    out.face = u32(max(round(length(v.normal)) - 1.0, 0.0));
    return out;
}

fn ab_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn ab_u16(lo: f32, hi: f32) -> f32 {
    return round(lo * 255.0) + 256.0 * round(hi * 255.0);
}

// A place in a picture of `size` texels at `origin` of the atlas's `level`,
// wrapped inside the picture.
fn ab_load(origin: vec2<f32>, size: vec2<f32>, t: vec2<f32>, level: i32) -> vec4<f32> {
    let w = t - size * floor(t / size);
    return textureLoad(camo_map, vec2<i32>(origin + min(w, size - vec2<f32>(1.0))), level);
}

// **The archive's picture at the fragment**, linear, with its key (1 on an
// opaque picture): bilinear inside the picture (wrapped as the archive tiles
// it) at a level its footprint picks.
fn ab_picture(rect: vec4<f32>, uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let most = floor(log2(max(min(min(rect.z, rect.w), 16.0), 1.0)));
    let level = clamp(floor(log2(max(footprint, 1.0))), 0.0, most);
    let scale = exp2(level);
    let origin = rect.xy / scale;
    let size = max(floor(rect.zw / scale), vec2<f32>(1.0));
    let p = fract(uv) * size - vec2<f32>(0.5);
    let i = floor(p);
    let f = p - i;
    let l = i32(level);
    let a = ab_load(origin, size, i, l);
    let b = ab_load(origin, size, i + vec2<f32>(1.0, 0.0), l);
    let c = ab_load(origin, size, i + vec2<f32>(0.0, 1.0), l);
    let d = ab_load(origin, size, i + vec2<f32>(1.0, 1.0), l);
    let texel = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    return vec4<f32>(srgb_decode(texel.rgb), texel.a);
}

// **A decal's ink**, linear and straight, with its cover: the draw's
// insignia where the draw has one (what the remade Mechs of the lance wear
// on their plates), the decal's own picture otherwise.
fn ab_ink(own: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    if draw.marks.w > 0.5 {
        let ink = textureSampleLevel(insignia, maps, fract(uv), 0.0);
        if ink.a > 0.0 {
            return vec4<f32>(ink.rgb / ink.a, ink.a);
        }
        return vec4<f32>(0.0);
    }
    return own;
}

// **The camouflage's fields, baked** (ADR 0265's second amendment,
// `archive_paint::bake_fields`): the stripes and the two blotches as
// `ap_fields` gives them, made once at load into a rectangle a face in the
// atlas below the pictures, the face projected along its normal's largest
// axis; read here bilinearly at level 0 from the fragment's `q` (the rest
// pose in Mech heights, as `ap_fields` took it). The `number` strip's second
// band holds the rectangle's place and size, its third its origin in the
// face's two axes (4096ths of a height, biased by 32768), the texels a
// height (16ths) and the axis.
fn ab_baked(index: i32, q: vec3<f32>, plate: f32) -> vec4<f32> {
    let rows = i32(textureDimensions(number_map).y) / 3;
    let x = (index % AP_ROW) * 2;
    let y = index / AP_ROW;
    let a = textureLoad(number_map, vec2<i32>(x, rows + y), 0);
    let b = textureLoad(number_map, vec2<i32>(x + 1, rows + y), 0);
    let c = textureLoad(number_map, vec2<i32>(x, rows * 2 + y), 0);
    let d = textureLoad(number_map, vec2<i32>(x + 1, rows * 2 + y), 0);
    let origin = vec2<f32>(ab_u16(a.r, a.g), ab_u16(a.b, a.a));
    let size = vec2<f32>(ab_u16(b.r, b.g), ab_u16(b.b, b.a));
    let q0 = (vec2<f32>(ab_u16(c.r, c.g), ab_u16(c.b, c.a)) - 32768.0) / 4096.0;
    let scale = ab_u16(d.r, d.g) / 16.0;
    let axis = u32(round(d.b * 255.0));
    var plane = q.xy;
    if axis == 0u {
        plane = q.yz;
    } else if axis == 1u {
        plane = q.xz;
    }
    let p = (plane - q0) * scale + 1.0;
    let i = clamp(floor(p), vec2<f32>(0.0), max(size - 2.0, vec2<f32>(0.0)));
    let f = clamp(p - i, vec2<f32>(0.0), vec2<f32>(1.0));
    let at = vec2<i32>(origin + i);
    let t00 = textureLoad(camo_map, at, 0).rgb;
    let t10 = textureLoad(camo_map, at + vec2<i32>(1, 0), 0).rgb;
    let t01 = textureLoad(camo_map, at + vec2<i32>(0, 1), 0).rgb;
    let t11 = textureLoad(camo_map, at + vec2<i32>(1, 1), 0).rgb;
    let v = mix(mix(t00, t10, f.x), mix(t01, t11, f.x), f.y);
    return vec4<f32>(plate, v);
}

@fragment
fn fs_archive_blend(in: BlendVaryings) -> @location(0) vec4<f32> {
    let index = i32(in.face);
    let at = vec2<i32>(index % AP_ROW, index / AP_ROW);
    let pair = vec2<i32>((index % AP_ROW) * 2, index / AP_ROW);
    var albedo = textureLoad(albedo_map, at, 0).rgb;
    let orm = textureLoad(orm_map, at, 0).rgb;
    let strip = textureLoad(paint_map, at, 0);
    let mask = strip.r;
    let r0 = textureLoad(number_map, pair, 0);
    let r1 = textureLoad(number_map, pair + vec2<i32>(1, 0), 0);
    let rect = vec4<f32>(ab_u16(r0.r, r0.g), ab_u16(r0.b, r0.a), ab_u16(r1.r, r1.g), ab_u16(r1.b, r1.a));
    let class_mean = srgb_decode(textureLoad(insignia_map, pair, 0).rgb);
    let face_mean = srgb_decode(textureLoad(insignia_map, pair + vec2<i32>(1, 0), 0).rgb);
    // The footprint of a screen pixel in the picture's texels, in uniform
    // control flow.
    let st = in.uv * max(rect.zw, vec2<f32>(1.0));
    let footprint = max(length(dpdx(st)), length(dpdy(st)));
    var picture = vec4<f32>(face_mean, 1.0);
    if strip.a > 0.5 {
        picture = ab_picture(rect, in.uv, footprint);
    }
    let own = picture.rgb;
    let decal = round(strip.g * 255.0) == 4.0;
    var n = normalize(in.normal);
    if dot(n, in.position) > 0.0 {
        n = -n;
    }
    if frame.shadow.params.x > 0.5 {
        shadow_lit = shadow_visibility(frame.shadow, in.position, n);
    }
    let fields = ab_baked(index, in.hull * 100.0 / max(draw.fit.w, 1.0), strip.b);
    let damage = damage_at(in.section, in.hull);
    var surface = orm;
    var colour: vec3<f32>;
    if in.glass != 0u {
        colour = srgb_encode(glass(n, in.position, in.rest_y));
    } else {
        if mask > 0.5 {
            // The paint: the archive's value relative to its class's mean
            // (or, `fine`, its own picture's), multiplied into the albedo.
            let reference = select(class_mean, face_mean, AB_TUNE == 1u);
            let ratio = clamp(ab_luma(own) / max(ab_luma(reference), 0.002), 0.0, 2.5);
            albedo = albedo * ratio;
            if AB_TUNE == 2u {
                surface = vec3<f32>(
                    orm.r * clamp(ratio, 0.4, 1.0),
                    clamp(orm.g + (1.0 - ratio) * 0.35, 0.08, 1.0),
                    orm.b,
                );
            }
        } else {
            // Not paint: the archive's own picture, as it draws it.
            albedo = own;
            if AB_TUNE == 2u {
                let ratio = clamp(ab_luma(own) / max(ab_luma(class_mean), 0.002), 0.0, 2.5);
                surface = vec3<f32>(orm.r * clamp(ratio, 0.4, 1.0), orm.g, orm.b);
            }
        }
        var dressed = livery(albedo, mask, fields, vec4<f32>(0.0), vec4<f32>(0.0));
        if decal {
            // A keyed picture is a layer: the plate under it is the paint.
            let ink = ab_ink(picture, in.uv);
            let under = livery(vec3<f32>(PAINT), 1.0, fields, vec4<f32>(0.0), vec4<f32>(0.0));
            dressed = mix(under, ink.rgb, ink.a);
        }
        dressed = mix(dressed, insides(in.hull), damage.hole);
        dressed = mix(dressed, STEEL, damage.rim);
        surface = mix(surface, vec3<f32>(surface.r, 0.3, 1.0), damage.rim);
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
