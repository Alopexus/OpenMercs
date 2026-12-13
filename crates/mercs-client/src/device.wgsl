// The hardware device's shader: the nine device-side laws of the GPU plan's
// section 1.4, written a second time in WGSL. The first copy is the software
// device's fragment loop in `mercs_render::software`; the two are held equal
// by the constants below, which the client substitutes from `mercs_render`'s
// own definitions before compiling, and by the comparison harness. **No
// numeric literal here names a recovered quantity**; each hole is filled in.

// One step of the original's 65,535-step depth buffer:
// `mercs_render::raster::DEVICE_DEPTH_STEP`.
const DEVICE_DEPTH_STEP: f32 = {{DEVICE_DEPTH_STEP}};
// The modulation `(texel * intensity) >> 8`, with `DeviceVertex::FULL`
// leaving a texel alone: the shift is `log2(FULL)`.
const MODULATION_SHIFT: u32 = {{MODULATION_SHIFT}};

// Per pipeline, fixed at creation: what the fragment takes its colour from
// (the four modes the stage issues), whether the depth offset is scaled by
// the depth's screen gradient (a face) or flat (a shadow), and the offset in
// device steps.
const KIND_TEXTURED_OPAQUE: u32 = 0u;
const KIND_TEXTURED_KEYED: u32 = 1u;
const KIND_FLAT: u32 = 2u;
const KIND_FLAT_BLENDED: u32 = 3u;
// The two textured kinds again, with the light **interpolated across the
// primitive** instead of taken from its provoking vertex: the shell's
// authored Mech bay, and nothing a mission draws. See
// `mercs_render::device::VertexShading` and `mercs_render::raster::SmoothFace`.
// The vertex record is the same 36 bytes and carries the same three
// intensities; only the interpolation differs.
const KIND_TEXTURED_OPAQUE_SMOOTH: u32 = 4u;
const KIND_TEXTURED_KEYED_SMOOTH: u32 = 5u;
override KIND: u32 = 2u;

// **The kind's properties, each named rather than deduced from its order.**
// Every one of these was an inequality over the constants above until the
// smooth kinds were added past the end of the range and three of the four
// inequalities quietly stopped meaning what they said. A predicate that
// enumerates its cases goes stale in silence; one that is named at least
// fails to compile when a case is added without a home.
fn kind_is_textured() -> bool {
    return KIND == KIND_TEXTURED_OPAQUE
        || KIND == KIND_TEXTURED_KEYED
        || KIND == KIND_TEXTURED_OPAQUE_SMOOTH
        || KIND == KIND_TEXTURED_KEYED_SMOOTH;
}

// A texel with no alpha at all is not drawn.
fn kind_keys() -> bool {
    return KIND == KIND_TEXTURED_KEYED || KIND == KIND_TEXTURED_KEYED_SMOOTH;
}

// The fragment's alpha is forced to full: an opaque mode covers.
fn kind_covers() -> bool {
    return KIND == KIND_TEXTURED_OPAQUE || KIND == KIND_TEXTURED_OPAQUE_SMOOTH;
}

// The light varies across the primitive.
fn kind_interpolates_light() -> bool {
    return KIND == KIND_TEXTURED_OPAQUE_SMOOTH || KIND == KIND_TEXTURED_KEYED_SMOOTH;
}

// Everything but a shadow, a glow and a particle, which the software device
// does not fog either.
fn kind_is_fogged() -> bool {
    return KIND != KIND_FLAT_BLENDED;
}
override SLOPE_SCALED: bool = true;
override OFFSET_STEPS: f32 = 0.0;
// **A keyed kind's least drawn alpha** (ADR 0150): 0 draws every texel not
// wholly clear; a rotor disc's depth-only draw raises it so that only its
// near-opaque blades leave the depth.
override ALPHA_FLOOR: f32 = 0.0;

// Per viewport: its size in pixels, the depth range its depths map into,
// the colour the fog blends towards, and the fog's depth law.
struct ViewportUniforms {
    size: vec2<f32>,
    depth_range: vec2<f32>,
    fog_colour: vec4<f32>,
    // The distance at which the fog is complete and the altitude scale on
    // the visibility term. `x <= 0` leaves the vertex's own fog byte in
    // charge, which is what a pass with no law gets. z: the ramp (N11).
    fog_depth: vec4<f32>,
    // **Modern shadows on the stage's faces** (N18, `shadow_map.rs`): three
    // rows taking a fragment's `(x w, y w, w)` back to its place about the
    // view's eye; x of the flags 1 when the faces receive; and the view's
    // shadow terms (`shadow_receive.wgsl`, appended).
    stage_rows: array<vec4<f32>, 3>,
    stage_flags: vec4<f32>,
    shadow: ShadowTerms,
}

@group(0) @binding(0) var<uniform> viewport: ViewportUniforms;
// The submission's image. **Two variants, one kept at bring-up** — the
// marker lines below name them and `hardware::shader_source` strips the
// other: as bytes, fetched by texel, so the modulation is the integer shift
// the law says and not a rounding of it — the recovered nearest fetch, the
// default; or, under `MERCS_TEXTURE_FILTER=linear`, as a filterable texture
// with a sampler that wraps and filters, the Enhanced lever of the plan's
// section 13, with the modulation in float.
//{{nearest}}
@group(1) @binding(0) var image: texture_2d<u32>;
//{{linear}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
//{{enhanced}}
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
// **The Enhanced look's third variant** (task F4, `hardware/image_look.rs`):
// the linear filter's bindings, with the images' reduced levels sampled by
// the fragment's own gradient (`MERCS_TEXTURE_MIPS`), and the light, the
// fog and the filter in linear light (`MERCS_LIGHT_SPACE=linear`, the
// images then bound as sRGB so the sampler decodes them). With both off this
// variant is not compiled at all.
const MIPS: bool = {{MIPS}};
const LINEAR_LIGHT: bool = {{LINEAR_LIGHT}};
// **The light's exposure under linear light** (`MERCS_LIGHT_EXPOSURE`, task
// T5): 0, the default, leaves the light as it is; -1 reads the light's term
// as the gamma-space value the original's 8.8 modulation is and decodes it
// (a 2.2 power), so a texel lit by it draws near where it does in gamma
// space (mid-grey at the default light 73 for 75); a positive number is a
// gain on the light.
const EXPOSURE: f32 = {{EXPOSURE}};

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

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    // The depth after the viewport's range, interpolated linearly in screen
    // space as the software loop steps it.
    @location(0) depth: f32,
    @location(1) reciprocal_w: f32,
    // The texel pair premultiplied by the reciprocal W: the device's half
    // of the perspective correction.
    @location(2) uv_over_w: vec2<f32>,
    // The share of the fog colour, `(255 - fog) / 255`.
    @location(3) fog: f32,
    // The three intensities in 8.8; one per face, so flat.
    @location(4) @interpolate(flat) intensity: vec3<u32>,
    // **The same three intensities, interpolated.** Read only by a kind that
    // `kind_interpolates_light` admits, and written by every vertex either
    // way, so the two varyings are one quantity seen two ways rather than two
    // quantities that could disagree.
    //
    // No qualifier is needed to make this affine in screen space: `vs_main`
    // emits a clip `w` of one, so perspective interpolation degenerates to
    // linear for every varying here. That is what makes this agree with the
    // software device, whose span loop steps the light on the screen-space
    // plane beside the depth.
    @location(6) light: vec3<f32>,
    // The vertex colour with its alpha interpolated: Gouraud alpha across
    // a glow, and one colour across everything else.
    @location(5) colour: vec4<f32>,
    // The normalised device position, which a receiving face is found in
    // the world by (N18); linear on the screen, as every varying here.
    @location(7) ndc: vec2<f32>,
}

// `DeviceVertex` as bytes, 36 of them: x, y, depth and the reciprocal W as
// floats; then three words holding the three intensities, the four colour
// bytes and the fog byte; then u and v. The unpacking is the layout test in
// `hardware.rs`.
@vertex
fn vs_main(
    @location(0) position: vec4<f32>,
    @location(1) words: vec3<u32>,
    @location(2) uv: vec2<f32>,
) -> Varyings {
    var out: Varyings;
    // Viewport pixels, with the pixel centre at a half, to clip space; the
    // `w` of one keeps every varying linear in screen space.
    let x = position.x / viewport.size.x * 2.0 - 1.0;
    let y = 1.0 - position.y / viewport.size.y * 2.0;
    let depth = viewport.depth_range.x + position.z * (viewport.depth_range.y - viewport.depth_range.x);
    out.clip = vec4<f32>(x, y, clamp(depth, 0.0, 1.0), 1.0);
    out.ndc = vec2<f32>(x, y);
    out.depth = depth;
    out.reciprocal_w = position.w;
    out.uv_over_w = uv * position.w;
    let i0 = words.x & 0xFFFFu;
    let i1 = words.x >> 16u;
    let i2 = words.y & 0xFFFFu;
    let c0 = (words.y >> 16u) & 0xFFu;
    let c1 = words.y >> 24u;
    let c2 = words.z & 0xFFu;
    let c3 = (words.z >> 8u) & 0xFFu;
    let fog = (words.z >> 16u) & 0xFFu;
    out.fog = f32(255u - fog) / 255.0;
    out.intensity = vec3<u32>(i0, i1, i2);
    out.light = vec3<f32>(f32(i0), f32(i1), f32(i2));
    out.colour = vec4<f32>(f32(c0), f32(c1), f32(c2), f32(c3)) / 255.0;
    return out;
}

//{{nearest}}
// The texel under a point, lit: wrap addressing, a floor texel centre
// (`rem_euclid` on the truncating `%`), and the modulation as the integer
// shift. The alpha is the texel's own byte.
fn fetch(uv: vec2<f32>, intensity: vec3<u32>) -> vec4<f32> {
    let extent = vec2<i32>(textureDimensions(image));
    let scaled = vec2<i32>(floor(uv * vec2<f32>(extent)));
    let at = ((scaled % extent) + extent) % extent;
    let texel = textureLoad(image, at, 0);
    let lit = (texel.rgb * intensity) >> vec3<u32>(MODULATION_SHIFT);
    return vec4<f32>(vec3<f32>(lit) / 255.0, f32(texel.a) / 255.0);
}
//{{linear}}
// The filtered texel under a point: the sampler wraps and blends the four
// texels about it, alpha included — what a device does across a colour key
// was never read, so a keyed image is filtered like any other and the rim
// is the owner's to judge — and the modulation runs in float,
// `texel * intensity / FULL`. The level is named so the fetch needs no
// derivative and can sit after a discard.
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
// as the byte's law reads it, then the Enhanced ramp (N11,
// `mercs_render::raster::FogCurve`) by its index in `fog_depth.z` (0 the
// original's line, 1 a smoothstep, 2 an ease-out). Under the line `t` is
// returned as computed, so a linear pass draws as before.
fn fog_visibility(depth: f32) -> f32 {
    let t = clamp(1.0 - min(depth / viewport.fog_depth.x, 1.0), 0.0, 1.0);
    let curve = viewport.fog_depth.z;
    if curve < 0.5 {
        return t;
    }
    let x = 1.0 - t;
    if curve < 1.5 {
        return 1.0 - x * x * (3.0 - 2.0 * x);
    }
    return 1.0 - x * (2.0 - x);
}

// The colour a fragment composes, before the blend state applies it: the
// fetch, the fog before the alpha, and the keyed texel that is not drawn at
// all.
fn shade(in: Varyings) -> vec4<f32> {
    var colour: vec4<f32>;
    if kind_is_textured() {
        let uv = in.uv_over_w / in.reciprocal_w;
        // **This fragment's own light, or the primitive's.** The rounding
        // back to the 8.8 word is what makes a smooth kind draw a primitive
        // whose corners carry one light exactly as the flat kind draws it,
        // and it is the same rounding the software device's span does.
        var light = in.intensity;
        if kind_interpolates_light() {
            // Clamped at the intensity that leaves a texel alone, which is
            // what the light was clamped to before it was ever interpolated
            // and what both endpoints of any interpolation therefore hold.
            let full = f32(1u << MODULATION_SHIFT);
            light = vec3<u32>(clamp(round(in.light), vec3<f32>(0.0), vec3<f32>(full)));
        }
        colour = fetch(uv, light);
        if kind_keys() && (colour.a == 0.0 || colour.a < ALPHA_FLOOR) {
            discard;
        }
        if kind_covers() {
            colour.a = 1.0;
        }
    } else {
        colour = in.colour;
    }
    // The fog blend towards the fog colour, before the alpha blend; a
    // flat-blended fragment (a shadow, a glow, a particle) is not fogged, as
    // the software device does not fog it.
    //
    // **Evaluated here, from this fragment's own depth**, rather than
    // interpolated from the vertices' fog bytes. A byte is a *clamped*
    // quantity and interpolating clamped corners loses the whole curve across
    // any polygon that spans the fog distance — which the floor does every
    // frame, its quad being 640,000 units about the camera. The original has
    // no such trouble because its device fogs per pixel: the plugin enables
    // fog only where the raster capabilities carry `D3DPRASTERCAPS_WFOG`.
    // The vertex byte is still what a pass with no law gets.
    if kind_is_fogged() {
        var fraction = in.fog;
        if viewport.fog_depth.x > 0.0 {
            let depth = 1.0 / in.reciprocal_w;
            fraction = clamp(1.0 - fog_visibility(depth) * viewport.fog_depth.y, 0.0, 1.0);
        }
        colour = vec4<f32>(mix(colour.rgb, viewport.fog_colour.rgb, fraction), colour.a);
    }
    return colour;
}

//{{enhanced}}
// **`shade` under the Enhanced look**: the same laws, with the texel's
// gradient taken here, ahead of any branch or discard, so the reduced levels
// can be chosen; and under linear light the texel (decoded by its sRGB
// binding), the light, the fog and a flat colour all in linear light, the
// result encoded at the end. A flat kind's colour arrives lit by the stage,
// so linear light only decodes and encodes it again around the fog.
// **A stage face's place about the view's eye** (N18): its pixel's
// normalised device position and its view depth, through the view's inverse.
fn stage_place(in: Varyings) -> vec3<f32> {
    let w = 1.0 / in.reciprocal_w;
    let v = vec3<f32>(in.ndc * w, w);
    return vec3<f32>(
        dot(viewport.stage_rows[0].xyz, v),
        dot(viewport.stage_rows[1].xyz, v),
        dot(viewport.stage_rows[2].xyz, v),
    );
}

// **What the key light's shadow leaves of a stage face's light** (N18): the
// face's fixed light found again from its normal (its place's gradients,
// turned to the eye), the key's share of it taken away where the map hides
// the key, as a factor on the colour the stage lit.
fn stage_shadowed(p: vec3<f32>, px: vec3<f32>, py: vec3<f32>) -> vec3<f32> {
    var n = cross(px, py);
    if dot(n, n) <= 0.0 {
        return vec3<f32>(1.0);
    }
    n = normalize(n);
    if dot(n, p) > 0.0 {
        n = -n;
    }
    let visible = shadow_visibility(viewport.shadow, p, n);
    if visible >= 1.0 {
        return vec3<f32>(1.0);
    }
    let s = viewport.shadow;
    return shadow_ratio(shadow_fixed_light(s, n), shadow_key_term(s, n), visible);
}

fn shade_enhanced(in: Varyings) -> vec4<f32> {
    let uv = in.uv_over_w / in.reciprocal_w;
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    // N18: the face's place and its gradients, ahead of any discard.
    let place = stage_place(in);
    let place_x = dpdx(place);
    let place_y = dpdy(place);
    let full = f32(1u << MODULATION_SHIFT);
    var colour: vec4<f32>;
    if kind_is_textured() {
        var light = in.intensity;
        if kind_interpolates_light() {
            light = vec3<u32>(clamp(round(in.light), vec3<f32>(0.0), vec3<f32>(full)));
        }
        let texel = sample_image(uv, gx, gy);
        colour = vec4<f32>(texel.rgb * vec3<f32>(light) / full, texel.a);
        if LINEAR_LIGHT && EXPOSURE != 0.0 {
            colour = vec4<f32>(texel.rgb * exposed(vec3<f32>(light) / full), texel.a);
        }
        if kind_keys() && (colour.a == 0.0 || colour.a < ALPHA_FLOOR) {
            discard;
        }
        if kind_covers() {
            colour.a = 1.0;
        }
    } else {
        colour = in.colour;
        if LINEAR_LIGHT {
            colour = vec4<f32>(srgb_decode(colour.rgb), colour.a);
        }
    }
    // **Modern shadows** (N18) on a lit face of the world's, where the view
    // says its faces receive: never a shadow, a glow or a particle.
    if viewport.stage_flags.x > 0.5 && KIND != KIND_FLAT_BLENDED {
        colour = vec4<f32>(colour.rgb * stage_shadowed(place, place_x, place_y), colour.a);
    }
    if kind_is_fogged() {
        var fraction = in.fog;
        if viewport.fog_depth.x > 0.0 {
            let depth = 1.0 / in.reciprocal_w;
            fraction = clamp(1.0 - fog_visibility(depth) * viewport.fog_depth.y, 0.0, 1.0);
        }
        var fog = viewport.fog_colour.rgb;
        if LINEAR_LIGHT {
            fog = srgb_decode(fog);
        }
        colour = vec4<f32>(mix(colour.rgb, fog, fraction), colour.a);
    }
    if LINEAR_LIGHT {
        colour = vec4<f32>(srgb_encode(colour.rgb), colour.a);
    }
    return colour;
}

//{{end}}
@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
//{{nearest}}
    return shade(in);
//{{linear}}
    return shade(in);
//{{enhanced}}
    return shade_enhanced(in);
//{{end}}
}

struct OffsetOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// The submissions that carry a depth offset: the depth is written from here
// as `depth + steps × (one step + the larger screen gradient)`, which is the
// software loop's arithmetic to the letter, and flat for a shadow. The
// gradient is taken before `shade` can discard, in uniform control flow.
@fragment
fn fs_offset(in: Varyings) -> OffsetOutput {
    var gradient = 0.0;
    if SLOPE_SCALED {
        gradient = max(abs(dpdx(in.depth)), abs(dpdy(in.depth)));
    }
    var out: OffsetOutput;
//{{nearest}}
    out.colour = shade(in);
//{{linear}}
    out.colour = shade(in);
//{{enhanced}}
    out.colour = shade_enhanced(in);
//{{end}}
    out.depth = clamp(in.depth + OFFSET_STEPS * (DEVICE_DEPTH_STEP + gradient), 0.0, 1.0);
    return out;
}
