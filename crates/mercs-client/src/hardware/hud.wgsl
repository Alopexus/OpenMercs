// The recovered HUD on the device: one instanced draw of the canvas's
// primitives, in painter's order, straight into the frame. See
// `hardware/hud.rs` and `docs/PLAN_GPU_HUD.md`.
//
// **Integer arithmetic and texel fetches only.** The magnified sampling rule
// is a float expression (`mercs_render::hud_canvas::sample`), and Metal
// compiles WGSL with fast-math on, so a division here could round a boundary
// pixel differently from the CPU. The CPU evaluates the rule instead and
// uploads it as a table: row per art scale, column per pixel offset.

const KIND_SPAN: u32 = 0u;
const KIND_MAGNIFIED: u32 = 1u;
const KIND_STRETCHED: u32 = 2u;
const TRANSPARENT: u32 = 256u;
const NO_TINT: u32 = 256u;

struct Frame {
    size: vec2<f32>,
    table_width: i32,
    padding: i32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
// Palette index per texel, `TRANSPARENT` where the art has none.
@group(0) @binding(1) var atlas: texture_2d<u32>;
// The 256 colours, opaque, as `Rgba8Unorm`.
@group(0) @binding(2) var palette: texture_2d<f32>;
// `sample(offset, scale)` before its clamp: row per scale, column per offset.
@group(0) @binding(3) var samples: texture_2d<u32>;

struct Instance {
    // What is drawn: the destination clipped to the clip and the frame.
    @location(0) quad: vec4<i32>,
    // The unclipped destination, which stretched sampling measures from.
    @location(1) dest: vec4<i32>,
    // The art's rectangle in the atlas.
    @location(2) source: vec4<u32>,
    // The frame pixel the art's own (0, 0) lands on, for magnified sampling.
    @location(3) origin: vec2<i32>,
    // Kind, tint, sample table row.
    @location(4) mode: vec4<u32>,
}

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) dest: vec4<i32>,
    @location(1) @interpolate(flat) source: vec4<u32>,
    @location(2) @interpolate(flat) origin: vec2<i32>,
    @location(3) @interpolate(flat) mode: vec4<u32>,
}

@vertex
fn vs_hud(@builtin(vertex_index) index: u32, instance: Instance) -> Varying {
    var corners = array<vec2<i32>, 6>(
        vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1),
        vec2<i32>(1, 0), vec2<i32>(1, 1), vec2<i32>(0, 1),
    );
    let pixel = instance.quad.xy + corners[index] * instance.quad.zw;
    let ndc = vec2<f32>(pixel) / frame.size * 2.0 - 1.0;
    var out: Varying;
    out.position = vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
    out.dest = instance.dest;
    out.source = instance.source;
    out.origin = instance.origin;
    out.mode = instance.mode;
    return out;
}

// `sample` for one axis: 0 for any negative offset, as the CPU's truncation
// and clamp give, and the table's last column for offsets past it, which the
// recorder sizes so that column already clamps.
fn magnified(offset: i32, row: u32) -> i32 {
    if offset < 0 {
        return 0;
    }
    let column = min(offset, frame.table_width - 1);
    return i32(textureLoad(samples, vec2<i32>(column, i32(row)), 0).r);
}

@fragment
fn fs_hud(in: Varying) -> @location(0) vec4<f32> {
    let kind = in.mode.x;
    let tint = in.mode.y;
    var index = tint;
    if kind != KIND_SPAN {
        let pixel = vec2<i32>(floor(in.position.xy));
        let size = vec2<i32>(in.source.zw);
        var at: vec2<i32>;
        if kind == KIND_MAGNIFIED {
            let offset = pixel - in.origin;
            at = vec2<i32>(magnified(offset.x, in.mode.z), magnified(offset.y, in.mode.z));
        } else {
            let offset = pixel - in.dest.xy;
            at = (offset * size) / in.dest.zw;
        }
        at = clamp(at, vec2<i32>(0, 0), size - vec2<i32>(1, 1));
        let texel = textureLoad(atlas, vec2<i32>(in.source.xy) + at, 0).r;
        if texel == TRANSPARENT {
            discard;
        }
        index = select(texel, tint, tint != NO_TINT);
    }
    return textureLoad(palette, vec2<i32>(i32(index), 0), 0);
}
