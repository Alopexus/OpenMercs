// **The fog band at the horizon** (N17, `MERCS_HORIZON_FOG`; `sky_band.rs`):
// under Enhanced, over the original's dome and the remade sky, the world's
// fog colour seen through the layer the modern sky draws it through. One
// triangle over the viewport at the depth of the world's fog distance,
// tested against what the frame holds and writing no depth: it lands only
// on what lies at or beyond that distance (the dome, the remade sky, the
// clear fill, and world faces already the fog's own colour), never on the
// nearer world. Its alpha is the fog's share along the fragment's direction,
// and the blend mixes the fog's colour in by it.

struct Band {
    // Clip space to a point about the eye.
    inverse: mat4x4<f32>,
    // rgb: the fog colour, sRGB as the world blends it; w: the layer's
    // height over the fog distance.
    fog: vec4<f32>,
    // x: the depth the triangle is drawn at; y: the world's fog ramp (0 the
    // line, 1 a smoothstep, 2 an ease-out).
    terms: vec4<f32>,
}

@group(0) @binding(0) var<uniform> band: Band;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let x = f32(i32(vertex & 1u) * 4 - 1);
    let y = f32(i32(vertex >> 1u) * 4 - 1);
    var out: Varyings;
    out.clip = vec4<f32>(x, y, band.terms.x, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
}

fn direction(ndc: vec2<f32>) -> vec3<f32> {
    let p = band.inverse * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(p.xyz / p.w);
}

// The modern sky's `fogged()` (sky_modern.wgsl), to the letter: a ray at
// elevation `e` crosses `k / sin e` of the fog distance inside the layer,
// taken by the world's own ramp.
fn fogged(d: vec3<f32>) -> f32 {
    if band.fog.w <= 0.0 {
        return 0.0;
    }
    let x = clamp(band.fog.w / max(d.y, 1.0e-4), 0.0, 1.0);
    if band.terms.y < 0.5 {
        return x;
    }
    if band.terms.y < 1.5 {
        return x * x * (3.0 - 2.0 * x);
    }
    return x * (2.0 - x);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    let d = direction(in.ndc);
    return vec4<f32>(band.fog.rgb, fogged(d));
}
