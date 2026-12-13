// **sol1's billboard drawn from its strokes** (wave 5, P12; the owner's Q4
// of stage 9; `hardware/stage_strokes.rs`). Appended to the device's shader
// under the Enhanced look, whose own `sample_image` is renamed first, so
// `shade_enhanced` takes this one's texel and does everything else as it
// does for an image: the stage's light (or E7's full colour), the modern
// shadows, the fog, the key and the blend.
//
// The frame's texel at `uv`, read from round-ended strokes rather than an
// image: the lettering's union of the strokes this frame shows (each has
// the first and last frame it shows), its colour the frame's by column, its
// edge filtered by the pixel's own footprint across each stroke, so it is
// sharp at any distance and fades as a level would when a stroke is
// narrower than a pixel. With the halo on, the lettering's own glow beyond
// its edge, as bright as its column's red. The law is
// `stage_strokes::Drawing::sample`, which the tests hold this to.

struct StrokeFrame {
    // The frame drawn, the grid's side, the columns, flags (unused).
    frame: u32,
    grid: u32,
    columns: u32,
    flags: u32,
    // The halo: strength (0 off), reach (tiles), the grain's strength, 0.
    halo: vec4<f32>,
}

@group(1) @binding(2) var<uniform> stroke_frame: StrokeFrame;
// Two a stroke: (x0, y0, x1, y1) in tiles, (half width, first frame, last
// frame, 0).
@group(1) @binding(3) var<storage, read> strokes: array<vec4<f32>>;
// `grid * grid` cells, each `offset << 8 | count` into this same array,
// then the cells' lists of strokes.
@group(1) @binding(4) var<storage, read> stroke_cells: array<u32>;
// The frames' colours by column, RGBA8 (sRGB), `frame * columns + column`.
@group(1) @binding(5) var<storage, read> stroke_colours: array<u32>;

// An integer hash of a cell (`shader-hash-integer`: no sine).
fn stroke_hash(x: u32, y: u32) -> f32 {
    var h = x * 0x8da6b343u ^ y * 0xd8163841u;
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

// Value noise over `cells` cells across the tile, smoothed.
fn stroke_noise(p: vec2<f32>, cells: f32) -> f32 {
    let q = p * cells;
    let i = floor(q);
    let f = q - i;
    let s = f * f * (3.0 - 2.0 * f);
    let n = u32(cells);
    let x0 = u32(i.x) % n;
    let y0 = u32(i.y) % n;
    let x1 = (x0 + 1u) % n;
    let y1 = (y0 + 1u) % n;
    let a = mix(stroke_hash(x0, y0), stroke_hash(x1, y0), s.x);
    let b = mix(stroke_hash(x0, y1), stroke_hash(x1, y1), s.x);
    return mix(a, b, s.y);
}

fn sample_image(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    let p = uv - floor(uv);
    let frame = f32(stroke_frame.frame);
    let g = stroke_frame.grid;
    let cell = min(vec2<u32>(p * f32(g)), vec2<u32>(g - 1u));
    let entry = stroke_cells[cell.y * g + cell.x];
    let offset = entry >> 8u;
    let count = entry & 0xFFu;
    var cover = 0.0;
    var edge = 1.0e9;
    for (var k = 0u; k < count; k = k + 1u) {
        let id = stroke_cells[offset + k];
        let line = strokes[2u * id];
        let more = strokes[2u * id + 1u];
        if frame < more.y || frame > more.z {
            continue;
        }
        let a = line.xy;
        let ab = line.zw - a;
        let length2 = dot(ab, ab);
        var t = 0.0;
        if length2 > 0.0 {
            t = clamp(dot(p - a, ab) / length2, 0.0, 1.0);
        }
        let q = p - (a + t * ab);
        let d = length(q);
        var n = vec2<f32>(-ab.y, ab.x);
        if d > 1.0e-7 {
            n = q / d;
        } else if length2 > 0.0 {
            n = n / sqrt(length2);
        } else {
            n = vec2<f32>(1.0, 0.0);
        }
        // The pixel's width across the stroke, and the share of it the
        // stroke covers (a box filter of the band `[-half, half]`).
        let w = max(abs(dot(n, gx)) + abs(dot(n, gy)), 1.0e-7);
        let half = more.x;
        let c = max(min(d + 0.5 * w, half) - max(d - 0.5 * w, -half), 0.0) / w;
        cover = max(cover, clamp(c, 0.0, 1.0));
        edge = min(edge, d - half);
    }
    let column = min(u32(p.x * f32(stroke_frame.columns)), stroke_frame.columns - 1u);
    let packed = stroke_colours[stroke_frame.frame * stroke_frame.columns + column];
    var rgb = unpack4x8unorm(packed).rgb;
    // The paint's grain, a few percent of its light.
    let grain = (stroke_noise(p, 192.0) + 0.5 * stroke_noise(p, 384.0)) / 1.5;
    rgb = clamp(rgb * (1.0 + stroke_frame.halo.z * (grain - 0.5) * 2.0), vec3<f32>(0.0), vec3<f32>(1.0));
    var alpha = cover;
    let strength = stroke_frame.halo.x;
    if strength > 0.0 && cover < 1.0 && edge < 1.0e8 {
        // As bright as the column's red: the dark end of the fade glows
        // little.
        let bright = max(max(rgb.r, rgb.g), rgb.b);
        let fall = 1.0 - clamp(max(edge, 0.0) / stroke_frame.halo.y, 0.0, 1.0);
        let glow = clamp(strength * fall * fall * bright, 0.0, 1.0);
        let lit = rgb / max(bright, 1.0e-4);
        let a = cover + (1.0 - cover) * glow;
        if a > 0.0 {
            rgb = (rgb * cover + lit * (1.0 - cover) * glow) / a;
        }
        alpha = a;
    }
    if LINEAR_LIGHT {
        rgb = srgb_decode(rgb);
    }
    return vec4<f32>(rgb, alpha);
}
