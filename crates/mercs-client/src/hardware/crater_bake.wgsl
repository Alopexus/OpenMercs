// **The craters' field baked into a window about the eye** (ADR 0125's
// "Cost", `hardware/crater_bake.rs`): each texel the field
// `crater_field_at` gives at its place, drawn when the craters or the
// window change, so the relief ground reads a few texels instead of walking
// the craters four times a fragment. The window is `CRATER_BAKE_WINDOW`
// world units square, its texels `CRATER_BAKE_TEXEL` across, held as a
// torus: a texel's place is the one in the window it stands for, so a
// window moved by a cell redraws only the strips it gained.
//
// Target `a`: the height, the bent slope (`[x, z]`) and the cavity's
// shade; `b`: the scorch's share and the dirt's; `c`, read unfiltered: the
// seed of the crater the dirt is most of and the texel's place from its
// centre (`crater_bake_place`), none 0.

{{CRATERS}}

const CRATER_BAKE_WINDOW: f32 = {{CRATER_BAKE_WINDOW}};
const CRATER_BAKE_TEXEL: f32 = {{CRATER_BAKE_TEXEL}};

struct Bake {
    // xy the window's base less the words' origin; zw its turn, the base
    // modulo the window (world units).
    window: vec4<f32>,
}

@group(0) @binding(0) var<uniform> bake: Bake;

@vertex
fn vs_bake(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

struct Baked {
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    @location(2) c: vec4<u32>,
}

// The place from a crater's centre in 16 bits each way, 1/32 of a world
// unit, never 0 (none).
fn crater_bake_place(d: vec2<f32>) -> u32 {
    let p = vec2<u32>(clamp(d * 32.0 + 32768.0, vec2<f32>(1.0), vec2<f32>(65535.0)));
    return p.x | (p.y << 16u);
}

@fragment
fn fs_bake(@builtin(position) at: vec4<f32>) -> Baked {
    var u = at.xy * CRATER_BAKE_TEXEL - bake.window.zw;
    u -= CRATER_BAKE_WINDOW * floor(u / CRATER_BAKE_WINDOW);
    let q = bake.window.xy + u;
    let field = crater_field_at(q, CRATER_CELL, true, 0.0, false, true);
    var out: Baked;
    out.a = vec4<f32>(field.height, field.bent, field.cavity);
    out.b = vec4<f32>(field.scorch, field.dirt, 0.0, 0.0);
    out.c = vec4<u32>(0u);
    if field.dirt > 0.0 {
        out.c = vec4<u32>(field.dirt_seed, crater_bake_place(field.dirt_at), 0u, 0u);
    }
    return out;
}
