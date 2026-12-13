// **The sheen** (ADR 0262, Enhanced, `MERCS_SHEEN`, off by default): the
// bloom's lights reflected on wet ground and on water. No ray march: the
// bloom's two blurred levels (lights, glows, fire, weapon bolts, the sun's
// glint: ADR 0230), sampled where the pixel's mirror ray, projected a fixed
// reach out, lands on the screen, stretched up the screen in four jittered
// taps (a vertical streak), weighed by Fresnel's law for flat ground, by how
// wet the pixel is and by its distance; added to the bloom's own glow before
// its screen blend, so the reflection is of lights and glows and nothing
// else. The port of Phaethon's "sheen" (its cheap path), not of its march.
//
// Two passes, both inside the bloom's submission (`sheen.rs`):
//
// - `layer`, at a quarter of the scene's size, into the quarter level's
//   second texture (free once the quarter's blur is done; no new target):
//   the reflected glow, its weights, and in alpha the water's share there.
// - `composite`, the bloom's composite with the layer laid in: the layer
//   kept only where the pixel's own surface (its normal from the depth, at
//   the scene's size) faces up, or is under water and not steep, and is not
//   the cockpit's. It leaves the frame's alpha at one.
//
// **Smooth in motion** (sheen2, ADR 0262's amendment, the owner's
// checklist 8: "jagged level step changes"): by default the gate by the
// surface's normal is drawn into the layer at its quarter size, softly
// (`facing`), where the flown composite cut it a pixel at a time on grass,
// leaves and relief, a cut that changed every frame; the streak is eight
// taps at half the step with no jitter (the jitter's grain at the quarter
// size), and the composite reads the layer in a tent of four reads. The
// flown form stays a tune (`form`, `MERCS_SHEEN_TUNE=flown`).
//
// **How wet is known.** Water: the water's pipeline, under the sheen alone,
// leaves the frame's alpha at one less the water's cover (`water.rs`), and
// the layer reads it back (`extra` is the frame there). Rain: the scene's
// fall (`wet.y`). Shores: the water's share a few metres either way along
// the ground (`wet.z`, units), read at four points projected round the
// pixel.

struct Sheen {
    // The view's projection about the eye into the scene's clip space
    // (depth 0..1), and its inverse.
    clip: mat4x4<f32>,
    unclip: mat4x4<f32>,
    // The view's rectangle in the scene, uv: x, y, width, height.
    rect: vec4<f32>,
    // x the strength key, y the mirror's reach (units), z a streak tap's
    // step (uv), w the far fade's end (units).
    terms: vec4<f32>,
    // x 1 for water, 2 with the plant mask, y the ground's wetness in rain (0 dry),
    // z the shore's reach (units, 0 none), w the cockpit's depth.
    wet: vec4<f32>,
    // x the bloom's strength this frame; y a diagnostic view (0 none, 1
    // the layer and the gate, 2 the layer's weights); z the mirror's
    // reaches (2 the reach and a quarter of it, 1 the reach alone); w 1
    // where the streak's taps past the first read the wide level alone.
    more: vec4<f32>,
    // The streak's form (2026-12-10, sheen2): x 1 where its start is
    // jittered by the pixel, 0 not; y its taps (4, or 8 at half the step);
    // z 1 where the composite reads the layer in four taps (a tent), 0 in
    // one; w 1 where the composite gates by the surface's normal.
    form: vec4<f32>,
    // The layer fitted to the screen's pixels (2026-12-11, sheen3; under
    // the gate in the layer alone): x 1 where the composite takes the
    // layer's texels by the height of the surface each was drawn from (2
    // over three by three of them), 0 as flown; y 1 where a layer's texel
    // is drawn from the farthest of four of its pixels, 0 its middle one;
    // z 1 where the layer is drawn at the scene's whole size (a
    // diagnostic); w the height that still counts as this pixel's surface
    // (units, to 50 m off; three times it gone; more farther off).
    fit: vec4<f32>,
};

@group(0) @binding(0) var glow: texture_2d<f32>;
@group(0) @binding(1) var wide: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> sheen: Sheen;
// `layer`: the scene's frame (its alpha the water's mark); `composite`: the
// layer.
@group(0) @binding(5) var extra: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn fullscreen(@builtin(vertex_index) id: u32) -> Out {
    let uv = vec2(f32((id << 1u) & 2u), f32(id & 2u));
    var out: Out;
    out.position = vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

// The scene's uv to the view's clip x and y.
fn ndc_of(uv: vec2<f32>) -> vec2<f32> {
    let v = (uv - sheen.rect.xy) / max(sheen.rect.zw, vec2(1e-6));
    return vec2(v.x * 2.0 - 1.0, 1.0 - v.y * 2.0);
}

// A clip position to the scene's uv.
fn uv_of(clip: vec4<f32>) -> vec2<f32> {
    let n = clip.xy / max(clip.w, 1e-4);
    return sheen.rect.xy + vec2(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5) * sheen.rect.zw;
}

// The point about the eye (world axes, units) under `uv` at depth `d`.
fn about_eye(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let h = sheen.unclip * vec4(ndc_of(uv), d, 1.0);
    return h.xyz / h.w;
}

// The bloom's glow at `uv`: its two levels' mean, fading to nothing at the
// screen's top and sides, where a screen-space sheen has nothing to mirror.
fn glow_at(uv: vec2<f32>) -> vec3<f32> {
    let inside = smoothstep(0.0, 0.04, uv.y) * smoothstep(0.0, 0.03, uv.x)
        * smoothstep(0.0, 0.03, 1.0 - uv.x);
    let c = textureSampleLevel(glow, linear_sampler, uv, 0.0).rgb
        + textureSampleLevel(wide, linear_sampler, uv, 0.0).rgb;
    return c * 0.5 * inside;
}

// The water's share at `uv` (the frame's alpha under the sheen's water).
fn water_at(uv: vec2<f32>) -> f32 {
    if sheen.wet.x > 1.5 {
        let size = textureDimensions(extra);
        let at = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2(0), vec2<i32>(size) - vec2(1));
        let a = textureLoad(extra, at, 0).a;
        return select(0.0, 2.0 * (1.0 - a), a >= 0.5);
    }
    return 1.0 - textureSampleLevel(extra, linear_sampler, uv, 0.0).a;
}

// The water's share `r` units along the ground from `p`, the most of four.
fn shore_at(p: vec3<f32>, r: f32) -> f32 {
    let a = water_at(uv_of(sheen.clip * vec4(p + vec3(r, 0.0, 0.0), 1.0)));
    let b = water_at(uv_of(sheen.clip * vec4(p - vec3(r, 0.0, 0.0), 1.0)));
    let c = water_at(uv_of(sheen.clip * vec4(p + vec3(0.0, 0.0, r), 1.0)));
    let d = water_at(uv_of(sheen.clip * vec4(p - vec3(0.0, 0.0, r), 1.0)));
    return max(max(a, b), max(c, d));
}

// **The layer** at a quarter of the scene's size: rgb the reflected glow,
// weighed; alpha the water's share here.
@fragment fn layer(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    var at = vec2<i32>(clamp(in.uv * size, vec2(0.0), size - vec2(1.0)));
    var d = textureLoad(depth, at, 0);
    var uv = in.uv;
    // Fitted (sheen3): the alpha carries the height about the eye of the
    // surface the texel was drawn from, for the composite to take it only
    // on that surface; none (the sky, the cockpit) a height no pixel has.
    let fitted = sheen.form.w > 1.5 && sheen.fit.x > 0.5;
    if fitted && sheen.fit.y > 0.5 && sheen.fit.z < 0.5 {
        // The farthest of four of the texel's pixels, two apart, that is
        // neither the sky nor the cockpit: the ground behind a tree's
        // leaves wherever the leaves leave a gap, so the layer does not
        // blink as the leaves cross its one pixel.
        let most = vec2<i32>(size) - vec2(1);
        var best = -1.0;
        var best_at = at;
        for (var i = 0; i < 4; i += 1) {
            let o = vec2(select(-1, 1, (i & 1) == 1), select(-1, 1, i >= 2));
            let c = clamp(at + o, vec2(0), most);
            let e = textureLoad(depth, c, 0);
            if e >= sheen.wet.w && e < 1.0 && e > best {
                best = e;
                best_at = c;
            }
        }
        if best >= 0.0 {
            at = best_at;
            d = best;
            uv = (vec2<f32>(at) + vec2(0.5)) / size;
        }
    }
    if d < sheen.wet.w || d >= 1.0 {
        return vec4(0.0, 0.0, 0.0, select(0.0, NO_SURFACE, fitted));
    }
    let p = about_eye(uv, d);
    let dist = length(p);
    let fade = 1.0 - smoothstep(sheen.terms.w * 0.6, sheen.terms.w, dist);
    let v = p / max(dist, 1e-3);
    // Fresnel's law for flat ground: strong at a glance, weak looking down.
    let cosi = clamp(-v.y, 0.0, 1.0);
    let fresnel = 0.2 + 0.8 * pow(1.0 - cosi, 4.0);
    var water = 0.0;
    if sheen.wet.x > 0.5 {
        water = water_at(in.uv);
    }
    var shore = 0.0;
    if sheen.wet.z > 0.0 {
        shore = shore_at(p, sheen.wet.z);
    }
    var weight = max(max(water, sheen.wet.y), shore) * fresnel * fade;
    if sheen.form.w > 1.5 && weight >= 0.002 {
        weight *= facing(at, d, size, water);
    }
    if sheen.more.y > 1.5 {
        return vec4(weight, fade, select(0.0, 1.0, v.y < 0.0), water);
    }
    let mark = select(water, p.y, fitted);
    if weight < 0.002 || v.y >= 0.0 {
        return vec4(0.0, 0.0, 0.0, mark);
    }
    // The mirror ray, a reach out and a quarter of it, each on the screen
    // and streaked; the brighter of the two, so a light near the water
    // (a beam over a river) reflects as well as a lamp across the street.
    var j = 0.5;
    if sheen.form.x > 0.5 {
        j = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));
    }
    let r = vec3(v.x, -v.y, v.z);
    var c = streak(p + r * sheen.terms.y, j);
    if sheen.more.z > 1.5 {
        c = max(c, streak(p + r * (sheen.terms.y * 0.25), j));
    }
    return vec4(c * (weight * sheen.terms.x / 2.13), mark);
}

// The layer's alpha where it was drawn from no surface, fitted: a height
// about the eye (units) no pixel's surface has.
const NO_SURFACE: f32 = 60000.0;

// **The layer fitted to this pixel** (sheen3, the owner's checklist 9: "if
// a tree is present over an area that sheen would otherwise be displaying
// upon, it seems to be a bit muddied up ... an odd pixelated shimmer"):
// the layer's texels about `uv` (two by two, bilinear; or three by three in
// a tent), each kept as far as the surface it was drawn from lies at this
// pixel's height `h` about the eye (units; within `fit.w`, gone by three
// times it, more past 50 m), the kept ones' mean. A leaf in front of
// the wet street takes none of the street's texels, the street between the
// leaves takes the street's alone: the reflection ends at the leaf's edge,
// at the screen's size, where the layer at its quarter size cut it in
// blocks of four by four pixels that changed as the leaves moved.
fn fitted_layer(uv: vec2<f32>, h: f32, dist: f32) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(extra));
    let f = uv * vec2<f32>(dims) - vec2(0.5);
    let tol = sheen.fit.w * max(1.0, dist / 5000.0);
    var sum = vec3(0.0);
    var kept = 0.0;
    if sheen.fit.x > 1.5 {
        let c0 = vec2<i32>(floor(f + vec2(0.5)));
        for (var i = 0; i < 9; i += 1) {
            let c = c0 + vec2(i % 3 - 1, i / 3 - 1);
            let e = abs(vec2<f32>(c) - f);
            let tent = max(1.5 - e.x, 0.0) * max(1.5 - e.y, 0.0);
            let v = textureLoad(extra, clamp(c, vec2(0), dims - vec2(1)), 0);
            let k = tent * (1.0 - smoothstep(tol, tol * 3.0, abs(v.a - h)));
            sum += v.rgb * k;
            kept += k;
        }
    } else {
        let b = vec2<i32>(floor(f));
        let t = f - floor(f);
        for (var i = 0; i < 4; i += 1) {
            let o = vec2(i & 1, i >> 1u);
            let w = mix(1.0 - t, t, vec2<f32>(o));
            let v = textureLoad(extra, clamp(b + o, vec2(0), dims - vec2(1)), 0);
            let k = w.x * w.y * (1.0 - smoothstep(tol, tol * 3.0, abs(v.a - h)));
            sum += v.rgb * k;
            kept += k;
        }
    }
    if kept < 1e-4 {
        return vec3(0.0);
    }
    return sum / kept;
}

// **How much the surface at the depth's texel `at` faces up** (sheen2's
// gate, drawn into the layer): its normal from the depth two texels either
// way on each axis (the span of a quarter texel), each axis taking the
// nearer of its two sides so an edge in front or behind does not bend it,
// turned to the eye; up-facing ground taken softly (n.y from 0.6 to 0.95),
// water down to 0.3. A pixel's grain of grass or leaves no longer cuts the
// reflection pixel by pixel, and the layer's bilinear read smooths what is
// left.
fn facing(at: vec2<i32>, d: f32, size: vec2<f32>, water: f32) -> f32 {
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
    return max(smoothstep(0.6, 0.95, n.y), water * smoothstep(0.3, 0.6, n.y));
}

// **The streak at a point** about the eye: four taps up the screen from
// where it lands, decaying, their start jittered a step by the pixel
// (interleaved gradient noise, `j`) so the streak does not band; nothing
// for a point behind the eye.
fn streak(q: vec3<f32>, j: f32) -> vec3<f32> {
    let mirrored = sheen.clip * vec4(q, 1.0);
    if mirrored.w <= 0.0 {
        return vec3(0.0);
    }
    let s = uv_of(mirrored);
    let step = sheen.terms.z;
    if sheen.form.y > 6.0 || sheen.more.w > 0.5 {
        return streak_formed(s, step, j);
    }
    var c = glow_at(s - vec2(0.0, step * j));
    c += glow_at(s - vec2(0.0, step * (1.0 + j))) * 0.6;
    c += glow_at(s - vec2(0.0, step * (2.0 + j))) * 0.35;
    c += glow_at(s - vec2(0.0, step * (3.0 + j))) * 0.18;
    return c;
}

// The wide level alone, faded at the screen's edges as `glow_at`.
fn wide_at(uv: vec2<f32>) -> vec3<f32> {
    let inside = smoothstep(0.0, 0.04, uv.y) * smoothstep(0.0, 0.03, uv.x)
        * smoothstep(0.0, 0.03, 1.0 - uv.x);
    return textureSampleLevel(wide, linear_sampler, uv, 0.0).rgb * inside;
}

// **The streak in another form** (sheen2): eight taps at half the step,
// or four, the taps past the first from the wide level alone where asked;
// decaying as the four do (a share 0.57 a whole step), their sum the
// four's (2.13), so the streak's length and light are the flown one's.
fn streak_formed(s: vec2<f32>, step: f32, j: f32) -> vec3<f32> {
    var n = 4;
    var at = step;
    var fall = 0.57;
    if sheen.form.y > 6.0 {
        n = 8;
        at = step * 0.5;
        fall = 0.755;
    }
    var c = glow_at(s - vec2(0.0, at * j));
    var w = 1.0;
    var sum = 1.0;
    for (var i = 1; i < n; i += 1) {
        w *= fall;
        sum += w;
        let uv = s - vec2(0.0, at * (f32(i) + j));
        if sheen.more.w > 0.5 {
            c += wide_at(uv) * w;
        } else {
            c += glow_at(uv) * w;
        }
    }
    return c * (2.13 / sum);
}

// **The bloom's composite with the sheen laid in**: as `bloom.wgsl`'s
// `composite` (the two levels, half each, by the strength, under the
// pipeline's screen blend), plus the layer where this pixel's surface faces
// up (or lies under water and is not steep) and is not the cockpit's. The
// frame's alpha is set back to one.
@fragment fn composite(in: Out) -> @location(0) vec4<f32> {
    let near = textureSampleLevel(glow, linear_sampler, in.uv, 0.0).rgb;
    let far = textureSampleLevel(wide, linear_sampler, in.uv, 0.0).rgb;
    var laid = textureSampleLevel(extra, linear_sampler, in.uv, 0.0);
    let fitted = sheen.form.w > 1.5 && sheen.fit.x > 0.5;
    if sheen.form.z > 0.5 && !fitted && max(max(laid.r, laid.g), laid.b) > 0.0 {
        // A tent over three by three of the layer's texels: four bilinear
        // reads a texel apart on each axis about the pixel, only where the
        // one read holds light (on every pixel the four cost the GTX 960
        // 0.11 ms at 1080p).
        let t = vec2(1.0) / vec2<f32>(textureDimensions(extra));
        laid = (textureSampleLevel(extra, linear_sampler, in.uv + vec2(-t.x, -t.y) * 0.5, 0.0)
            + textureSampleLevel(extra, linear_sampler, in.uv + vec2(t.x, -t.y) * 0.5, 0.0)
            + textureSampleLevel(extra, linear_sampler, in.uv + vec2(-t.x, t.y) * 0.5, 0.0)
            + textureSampleLevel(extra, linear_sampler, in.uv + vec2(t.x, t.y) * 0.5, 0.0)) * 0.25;
    }
    // The gate, only where the layer holds light (most pixels do not): the
    // surface's normal from three of the depth's texels, turned to the eye.
    var keep = 0.0;
    if sheen.form.w > 1.5 {
        // The gate drawn into the layer at its own size (`facing`): here
        // only the cockpit and the sky refused, by one load of the depth.
        if max(max(laid.r, laid.g), laid.b) > 0.0 || sheen.more.y > 0.5 {
            let most = vec2<i32>(textureDimensions(depth)) - vec2(1);
            let at = clamp(vec2<i32>(floor(in.position.xy)), vec2(0), most);
            let d = textureLoad(depth, at, 0);
            keep = select(0.0, 1.0, d >= sheen.wet.w && d < 1.0);
            if fitted && keep > 0.0 {
                // The layer's texels taken by this pixel's own surface.
                let p = about_eye((vec2<f32>(at) + vec2(0.5)) / vec2<f32>(most + vec2(1)), d);
                laid = vec4(fitted_layer(in.uv, p.y, length(p)), 1.0);
            }
        }
    } else if max(max(laid.r, laid.g), laid.b) > 0.0 || sheen.more.y > 0.5 {
        let size = vec2<f32>(textureDimensions(depth));
        let most = vec2<i32>(size) - vec2(1);
        let at = clamp(vec2<i32>(floor(in.position.xy)), vec2(0), most - vec2(1));
        let d = textureLoad(depth, at, 0);
        let dx = textureLoad(depth, at + vec2(1, 0), 0);
        let dy = textureLoad(depth, at + vec2(0, 1), 0);
        if d >= sheen.wet.w && d < 1.0 && dx < 1.0 && dy < 1.0 {
            let texel = vec2(1.0) / size;
            let uv = (vec2<f32>(at) + vec2(0.5)) * texel;
            let p = about_eye(uv, d);
            let crossed = cross(about_eye(uv + vec2(texel.x, 0.0), dx) - p, about_eye(uv + vec2(0.0, texel.y), dy) - p);
            let span = length(crossed);
            if span > 0.0 && span < 1e30 {
                var n = crossed / span;
                if dot(n, p) > 0.0 {
                    n = -n;
                }
                keep = max(smoothstep(0.75, 0.92, n.y), laid.a * smoothstep(0.3, 0.6, n.y));
                if sheen.form.w < 0.5 {
                    keep = 1.0;
                }
            }
        }
    }
    if sheen.more.y > 0.5 {
        return vec4(min(laid.rgb * 20.0, vec3(1.0)) * vec3(1.0, 0.0, 0.0) + vec3(0.0, keep, laid.a), 1.0);
    }
    let glow_total = (near + far) * 0.5 + laid.rgb * keep;
    return vec4(clamp(glow_total * sheen.more.x, vec3(0.0), vec3(1.0)), 1.0);
}
