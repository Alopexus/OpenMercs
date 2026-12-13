// The tail of the frame on the hardware device: the four full-screen passes
// after the world's boundary. The palette flash reads each pixel back to its
// read-back cell and looks the display colour up, as
// `mercs_render::palette::PaletteRemap::apply` does; the analytic fade
// blends every pixel towards one constant, as `Transition::apply` does; the
// HUD's layer is composited premultiplied, as `Overlay::blend` left it; and
// the finished frame is copied to the window's surface. The cell's width in
// bits is substituted from `PaletteRemap`'s own definition.

const READ_BACK_BITS: u32 = {{READ_BACK_BITS}};

// The frame, or the HUD's layer.
@group(0) @binding(0) var source: texture_2d<f32>;
// The display colour of every read-back cell, `1 << READ_BACK_BITS` wide.
@group(0) @binding(1) var lookup: texture_2d<f32>;

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
}

// One triangle over the whole frame: (-1, -1), (3, -1), (-1, 3).
@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Fullscreen {
    var out: Fullscreen;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

fn pixel(in: Fullscreen) -> vec2<i32> {
    return vec2<i32>(in.clip.xy);
}

// The frame to the surface, texel for texel.
@fragment
fn fs_blit(in: Fullscreen) -> @location(0) vec4<f32> {
    return textureLoad(source, pixel(in), 0);
}

// The layer over the frame; the pipeline's blend is premultiplied
// source-over, so the texel is handed on as it is.
@fragment
fn fs_overlay(in: Fullscreen) -> @location(0) vec4<f32> {
    return textureLoad(source, pixel(in), 0);
}

// **Between the cells** (ADR 0197): the light view's smoothed table is a
// smooth function of the colour and marks itself with a clear alpha, so it
// is read between its cells, the eight round the colour blended by where
// the colour falls among their centres; one cell's colour would cut a
// night's soft gradients into 5-bit steps (the owner, checklist 19: "the
// strange banding effect around the fog spheres ... is still present").
fn between_cells(colour: vec3<f32>) -> vec3<f32> {
    let width = 1u << READ_BACK_BITS;
    let step = f32(1u << (8u - READ_BACK_BITS));
    let byte = clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
    let at = clamp((byte - vec3<f32>(step * 0.5)) / step, vec3<f32>(0.0), vec3<f32>(f32(width - 1u)));
    let lo = vec3<u32>(floor(at));
    let hi = min(lo + vec3<u32>(1u), vec3<u32>(width - 1u));
    let t = at - floor(at);
    var sum = vec3<f32>(0.0);
    for (var corner = 0u; corner < 8u; corner = corner + 1u) {
        let pick = vec3<bool>((corner & 4u) != 0u, (corner & 2u) != 0u, (corner & 1u) != 0u);
        let c = select(lo, hi, pick);
        let w = select(vec3<f32>(1.0) - t, t, pick);
        let cell = (c.r << (READ_BACK_BITS * 2u)) | (c.g << READ_BACK_BITS) | c.b;
        sum = sum + w.x * w.y * w.z * textureLoad(lookup, vec2<i32>(i32(cell % width), i32(cell / width)), 0).rgb;
    }
    return sum;
}

// The flash: the pixel's top bits of each channel key its cell, and the cell
// holds the display colour the nearest base entry maps to.
@fragment
fn fs_remap(in: Fullscreen) -> @location(0) vec4<f32> {
    let colour = textureLoad(source, pixel(in), 0);
    let bytes = vec3<u32>(round(colour.rgb * 255.0));
    let shift = 8u - READ_BACK_BITS;
    let cell = ((bytes.r >> shift) << (READ_BACK_BITS * 2u))
        | ((bytes.g >> shift) << READ_BACK_BITS)
        | (bytes.b >> shift);
    let width = 1u << READ_BACK_BITS;
    let entry = textureLoad(lookup, vec2<i32>(i32(cell % width), i32(cell / width)), 0);
    if (entry.a < 0.5) {
        return vec4<f32>(between_cells(colour.rgb), colour.a);
    }
    return vec4<f32>(entry.rgb, colour.a);
}

// **A coloured edge** (`mercs_render::palette::Vignette`): the lookup's one
// texel carries the colour and the strength at the corners; each pixel
// blends towards it by its distance from the middle, a share of the way to
// a corner, eased in past INNER and squared, as `Vignette::weight` does.
const VIGNETTE_INNER: f32 = 0.55;

@fragment
fn fs_vignette(in: Fullscreen) -> @location(0) vec4<f32> {
    let colour = textureLoad(source, pixel(in), 0);
    let edge = textureLoad(lookup, vec2<i32>(0, 0), 0);
    let size = vec2<f32>(textureDimensions(source));
    let uv = (in.clip.xy / size - vec2<f32>(0.5)) * 2.0;
    let d = sqrt(dot(uv, uv) * 0.5);
    let t = clamp((d - VIGNETTE_INNER) / (1.0 - VIGNETTE_INNER), 0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    let k = edge.a * s * s;
    return vec4<f32>(mix(colour.rgb, edge.rgb, k), colour.a);
}

// The fade towards a constant: the lookup's one texel carries the constant
// in its colour and the weight in its alpha, and every pixel blends the
// same way, `constant * w + colour * (1 - w)`.
@fragment
fn fs_fade(in: Fullscreen) -> @location(0) vec4<f32> {
    let colour = textureLoad(source, pixel(in), 0);
    let fade = textureLoad(lookup, vec2<i32>(0, 0), 0);
    return vec4<f32>(mix(colour.rgb, fade.rgb, fade.a), colour.a);
}
