// **The layer kept to the ground** (sheen4, 2026-12-11, ADR 0262's third
// amendment; `MERCS_SHEEN_TUNE=fit=3`, a tune he looks at): appended to
// `sheen.wgsl` as a second module, so the flown entries (`layer`,
// `composite`) are compiled from `sheen.wgsl` alone and their frames do not
// move. It draws the layer as `layer` does fitted (`fit=1`), and refuses a
// texel drawn from a surface that is not wet ground.
//
// The owner's checklist 10 (`fit=1`): "odd illuminated squares on the
// screen that shift around over trees when a light is in the scene". Seen
// (`full=1`, the layer at the whole size): the gate by the surface's normal
// passes some of a tree's leaves, which face up, so each texel drawn from such
// a leaf holds the lamp's streak, and the fitted composite lays it on the leaf
// pixels at its height about: squares of a texel's size, moving with the
// leaves. A leaf, a car's roof, a sign's top face up as the street does, but
// end within a hand's breadth: past their edge the eye sees the ground far
// below them. So the surface is probed along itself eight ways (a reach out
// across the view and along it, and at 0.4 of it on the diagonals), and
// where any probe it is not hidden from sees a point below the surface by
// more than 10 cm (or the sky), the texel is not wet ground: it is refused
// outright, its mark the height no pixel has, so the composite neither lights
// a leaf with it nor darkens the street beside a car's foot with its nothing.
// `composite_kept` gathers the fitted texels as `composite` does, by a floor
// (a lone texel kept gives its light in proportion, not whole), and refuses a
// pixel whose own surface faces sideways (a car's side by the street, a
// trunk), from the depth a pixel either way, the nearer side on each axis.

// The probes' reach along the surface (units: 75 cm).
const KEPT_PROBE: f32 = 75.0;

@group(0) @binding(6) var scene: texture_2d<f32>;
// Under this share of the gate a texel is refused outright.
const KEPT_REFUSED: f32 = 0.05;
// How far below the surface a probe's point counts as seen through (units:
// 10 cm; gone by three times it).
const KEPT_DEEP: f32 = 10.0;

// **How much the surface at the depth's texel `at` is wet ground**: `facing`'s
// gate (the normal from the depth two texels either way, the nearer side on
// each axis, up-facing ground from n.y 0.6 to 0.95, water down to 0.3), times
// how far the surface goes on: one less the deepest any of eight probes along
// it sees below it (from 10 cm to 30, more past 50 m off; the sky seen is as
// deep as can be; a probe hidden by something in front of it, the cockpit or
// off the screen says nothing).
fn ground_at(at: vec2<i32>, d: f32, size: vec2<f32>, water: f32) -> f32 {
    let most = vec2<i32>(size) - vec2(1);
    let texel = vec2(1.0) / size;
    let o = clamp(at, vec2(2), most - vec2(2));
    let p = about_eye((vec2<f32>(o) + vec2(0.5)) * texel, d);
    let xa = about_eye((vec2<f32>(o + vec2(2, 0)) + vec2(0.5)) * texel, textureLoad(depth, o + vec2(2, 0), 0)) - p;
    let xb = p - about_eye((vec2<f32>(o - vec2(2, 0)) + vec2(0.5)) * texel, textureLoad(depth, o - vec2(2, 0), 0));
    let ya = about_eye((vec2<f32>(o + vec2(0, 2)) + vec2(0.5)) * texel, textureLoad(depth, o + vec2(0, 2), 0)) - p;
    let yb = p - about_eye((vec2<f32>(o - vec2(0, 2)) + vec2(0.5)) * texel, textureLoad(depth, o - vec2(0, 2), 0));
    let ex = select(xb, xa, dot(xa, xa) < dot(xb, xb));
    let ey = select(yb, ya, dot(ya, ya) < dot(yb, yb));
    let crossed = cross(ex, ey);
    let span = length(crossed);
    if !(span > 0.0 && span < 1e30) {
        return 0.0;
    }
    var n = crossed / span;
    if dot(n, p) > 0.0 {
        n = -n;
    }
    let up = max(smoothstep(0.6, 0.95, n.y), water * smoothstep(0.3, 0.6, n.y));
    if up <= 0.0 {
        return 0.0;
    }
    let dist = length(p);
    // A probe's point seen below the surface by `deep` counts as seen
    // through: 10 cm (gone by 30), more past 50 m off.
    let deep = KEPT_DEEP * max(1.0, dist / 5000.0);
    // Two ways along the surface: across the view, and along it.
    let across = cross(n, p);
    let wide = length(across);
    if !(wide > 0.0 && wide < 1e30) {
        return up;
    }
    let a = across / wide;
    let b = cross(a, n);
    var below = 0.0;
    for (var i = 0; i < 8; i += 1) {
        // Four a reach out across and along; four at 0.4 of it on the
        // diagonals.
        var dir = a;
        if i == 1 {
            dir = -a;
        } else if i == 2 {
            dir = b;
        } else if i == 3 {
            dir = -b;
        } else if i >= 4 {
            let sx = select(-1.0, 1.0, (i & 1) == 1);
            let sy = select(-1.0, 1.0, i >= 6);
            dir = (a * sx + b * sy) * (0.4 * 0.7071);
        }
        let q = p + dir * KEPT_PROBE;
        let c = sheen.clip * vec4(q, 1.0);
        if c.w <= 0.0 {
            continue;
        }
        let uv = uv_of(c);
        if uv.x < 0.0 || uv.y < 0.0 || uv.x >= 1.0 || uv.y >= 1.0 {
            continue;
        }
        let px = clamp(vec2<i32>(uv * size), vec2(0), most);
        let e = textureLoad(depth, px, 0);
        if e < sheen.wet.w {
            continue;
        }
        var drop = 1e6;
        if e < 1.0 {
            let seen = about_eye((vec2<f32>(px) + vec2(0.5)) * texel, e);
            // Something in front of the probe's point hides it: unknown.
            if length(seen) < length(q) - deep {
                continue;
            }
            drop = -dot(seen - p, n);
        }
        below = max(below, drop);
    }
    return up * (1.0 - smoothstep(deep, deep * 3.0, below));
}

// **The layer kept to the ground**: `layer` fitted (its alpha the height
// about the eye of the surface the texel was drawn from, the farthest of
// four of its pixels where `pick`), with `ground_at` for `facing`, and a
// texel it refuses marked as drawn from no surface.
@fragment fn layer_kept(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    var at = vec2<i32>(clamp(in.uv * size, vec2(0.0), size - vec2(1.0)));
    var d = textureLoad(depth, at, 0);
    var uv = in.uv;
    let masked = sheen.wet.x > 1.5;
    var exposed = 1.0;
    if sheen.fit.y > 0.5 && sheen.fit.z < 0.5 {
        let most = vec2<i32>(size) - vec2(1);
        var best = -1.0;
        var best_at = at;
        var open_share = 0.0;
        for (var i = 0; i < 4; i += 1) {
            let o = vec2(select(-1, 1, (i & 1) == 1), select(-1, 1, i >= 2));
            let c = clamp(at + o, vec2(0), most);
            if masked && textureLoad(extra, c, 0).a < 0.5 {
                continue;
            }
            open_share += 0.25;
            let e = textureLoad(depth, c, 0);
            if e >= sheen.wet.w && e < 1.0 && e > best {
                best = e;
                best_at = c;
            }
        }
        // A bright reflection through one tiny gap in a moving canopy
        // otherwise looks like a square that flickers as the leaves sway.
        exposed = open_share * open_share;
        if best >= 0.0 {
            at = best_at;
            d = best;
            uv = (vec2<f32>(at) + vec2(0.5)) / size;
        }
    }
    if d < sheen.wet.w || d >= 1.0 || (masked && textureLoad(extra, at, 0).a < 0.5) {
        return vec4(0.0, 0.0, 0.0, NO_SURFACE);
    }
    let p = about_eye(uv, d);
    let dist = length(p);
    let fade = 1.0 - smoothstep(sheen.terms.w * 0.6, sheen.terms.w, dist);
    let v = p / max(dist, 1e-3);
    let cosi = clamp(-v.y, 0.0, 1.0);
    let fresnel = 0.2 + 0.8 * pow(1.0 - cosi, 4.0);
    var water = 0.0;
    if sheen.wet.x > 0.5 {
        water = water_at(select(in.uv, uv, masked));
    }
    var shore = 0.0;
    if sheen.wet.z > 0.0 {
        shore = shore_at(p, sheen.wet.z);
    }
    var weight = max(max(water, sheen.wet.y), shore) * fresnel * fade;
    if weight >= 0.002 {
        let g = ground_at(at, d, size, water);
        if g < KEPT_REFUSED && sheen.more.y < 1.5 {
            return vec4(0.0, 0.0, 0.0, NO_SURFACE);
        }
        weight *= g;
    }
    if sheen.more.y > 1.5 {
        return vec4(weight, fade, select(0.0, 1.0, v.y < 0.0), water);
    }
    if weight < 0.002 || v.y >= 0.0 {
        return vec4(0.0, 0.0, 0.0, p.y);
    }
    var j = 0.5;
    if sheen.form.x > 0.5 {
        j = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));
    }
    let r = vec3(v.x, -v.y, v.z);
    var c = streak(p + r * sheen.terms.y, j);
    if sheen.more.z > 1.5 {
        c = max(c, streak(p + r * (sheen.terms.y * 0.25), j));
    }
    return vec4(c * (weight * sheen.terms.x / 2.13) * exposed, p.y);
}

// **The fitted texels gathered for this pixel**: as `fitted_layer`'s two by
// two (each kept as far as the surface it was drawn from lies at this pixel's
// height `h`), but their sum over at least half a texel's weight, so a lone
// texel kept at a leaf's or a car's edge gives its light in proportion to its
// weight here, and a texel refused (drawn from no surface) counts for
// nothing either way.
fn kept_gather(uv: vec2<f32>, h: f32, dist: f32) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(extra));
    let f = uv * vec2<f32>(dims) - vec2(0.5);
    let tol = sheen.fit.w * max(1.0, dist / 5000.0);
    let b = vec2<i32>(floor(f));
    let t = f - floor(f);
    var sum = vec3(0.0);
    var kept = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let o = vec2(i & 1, i >> 1u);
        let w = mix(1.0 - t, t, vec2<f32>(o));
        let v = textureLoad(extra, clamp(b + o, vec2(0), dims - vec2(1)), 0);
        let k = w.x * w.y * (1.0 - smoothstep(tol, tol * 3.0, abs(v.a - h)));
        sum += v.rgb * k;
        kept += k;
    }
    return sum / max(kept, 0.5);
}

// **How much this pixel's own surface faces up** at the depth's texel `at`:
// its normal from the depth a texel either way, the nearer side on each axis,
// turned to the eye; a surface that faces sideways refused (n.y from 0.2 to
// 0.5), so a car's side or a trunk at the street's height takes none of the
// street's light. One where the depth says nothing.
fn upright_at(at: vec2<i32>, d: f32) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let most = vec2<i32>(size) - vec2(1);
    let texel = vec2(1.0) / size;
    let o = clamp(at, vec2(1), most - vec2(1));
    let p = about_eye((vec2<f32>(o) + vec2(0.5)) * texel, d);
    let xa = about_eye((vec2<f32>(o + vec2(1, 0)) + vec2(0.5)) * texel, textureLoad(depth, o + vec2(1, 0), 0)) - p;
    let xb = p - about_eye((vec2<f32>(o - vec2(1, 0)) + vec2(0.5)) * texel, textureLoad(depth, o - vec2(1, 0), 0));
    let ya = about_eye((vec2<f32>(o + vec2(0, 1)) + vec2(0.5)) * texel, textureLoad(depth, o + vec2(0, 1), 0)) - p;
    let yb = p - about_eye((vec2<f32>(o - vec2(0, 1)) + vec2(0.5)) * texel, textureLoad(depth, o - vec2(0, 1), 0));
    let ex = select(xb, xa, dot(xa, xa) < dot(xb, xb));
    let ey = select(yb, ya, dot(ya, ya) < dot(yb, yb));
    let crossed = cross(ex, ey);
    let span = length(crossed);
    if !(span > 0.0 && span < 1e30) {
        return 1.0;
    }
    var n = crossed / span;
    if dot(n, p) > 0.0 {
        n = -n;
    }
    return smoothstep(0.2, 0.5, n.y);
}

// **The bloom's composite with the layer kept to the ground**: as
// `composite` fitted (the two levels, half each, by the strength, under the
// screen blend; the cockpit and the sky take none), the layer's texels by
// `kept_gather`, and the pixel refused where its own surface faces sideways.
// The diagnostic views are `composite`'s alone.
fn filtered_light(in: Out, allowed: bool) -> vec4<f32> {
    let near = textureSampleLevel(glow, linear_sampler, in.uv, 0.0).rgb;
    let far = textureSampleLevel(wide, linear_sampler, in.uv, 0.0).rgb;
    let laid = textureSampleLevel(extra, linear_sampler, in.uv, 0.0).rgb;
    var lit = vec3(0.0);
    if allowed && max(max(laid.r, laid.g), laid.b) > 0.0 {
        let most = vec2<i32>(textureDimensions(depth)) - vec2(1);
        let at = clamp(vec2<i32>(floor(in.position.xy)), vec2(0), most);
        let d = textureLoad(depth, at, 0);
        if d >= sheen.wet.w && d < 1.0 {
            let p = about_eye((vec2<f32>(at) + vec2(0.5)) / vec2<f32>(most + vec2(1)), d);
            lit = kept_gather(in.uv, p.y, length(p));
            if max(max(lit.r, lit.g), lit.b) > 0.0 {
                lit *= upright_at(at, d);
            }
        }
    }
    let glow_total = (near + far) * 0.5 + lit;
    return vec4(clamp(glow_total * sheen.more.x, vec3(0.0), vec3(1.0)), 1.0);
}

@fragment fn composite_kept(in: Out) -> @location(0) vec4<f32> {
    return filtered_light(in, true);
}

// Match the bloom screen blend, but apply the reflected component only
// where the visible sample was not a plant. The real flash stays intact.
@fragment fn composite_masked(in: Out) -> @location(0) vec4<f32> {
    let base = textureLoad(scene, vec2<i32>(in.position.xy), 0);
    let light = filtered_light(in, base.a >= 0.5);
    return vec4(base.rgb + (vec3(1.0) - base.rgb) * light.rgb, 1.0);
}
