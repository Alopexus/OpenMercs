// **The paint's slow noise, baked once a cockpit** (ADR 0149): the mottle,
// `fbm(rest * MOTTLE_SCALE, MOTTLE_OCTAVES)` in `interior.wgsl`'s
// `fs_main`, drawn into the occlusion atlas's layout (UV 0, which
// `atlas.unwrap` lays out one to one) by the opaque parts' own triangles,
// then grown past each island's edge so the shaded pass's bilinear read
// never takes an unwritten texel. Appended to `interior_noise.wgsl`, which
// the interior's shader takes too, so every lattice gradient is the one the
// procedural paint takes on the same device; only where it is read between
// texels differs. `vs_bake` and `fs_bake` use no binding; `fs_grow` reads
// the bake alone (`interior.rs`, `bake_paint`).

// How far past an island's edge the bake is grown, in its texels: the
// bilinear read reaches one, and a sliver's fragment a little more.
const PAINT_GROW: i32 = 3;

struct BakeCorner {
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct BakeVaryings {
    @builtin(position) clip: vec4<f32>,
    // The model's own, in Blender's axes, as `vs_main`'s `rest`.
    @location(0) rest: vec3<f32>,
};

@vertex
fn vs_bake(corner: BakeCorner) -> BakeVaryings {
    var out: BakeVaryings;
    out.clip = vec4<f32>(corner.uv.x * 2.0 - 1.0, 1.0 - corner.uv.y * 2.0, 0.0, 1.0);
    out.rest = vec3<f32>(corner.position.x, -corner.position.z, corner.position.y);
    return out;
}

// The mottle in red, green one where a face wrote it.
@fragment
fn fs_bake(in: BakeVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(fbm(in.rest * MOTTLE_SCALE, MOTTLE_OCTAVES), 1.0, 0.0, 1.0);
}

@group(0) @binding(0) var paint_baked: texture_2d<f32>;

// A triangle over the whole target.
@vertex
fn vs_grow(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

// **Past an island's edge** a texel takes its nearest written texel's
// mottle within PAINT_GROW texels (the nearer by distance, the first in
// row order between equals); a written texel keeps its own; one with none
// written so near stays nought, which no face reads.
@fragment
fn fs_grow(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(paint_baked));
    let here = vec2<i32>(at.xy);
    let own = textureLoad(paint_baked, here, 0);
    if own.g > 0.5 {
        return vec4<f32>(own.r, 0.0, 0.0, 1.0);
    }
    var best = 1e9;
    var value = 0.0;
    for (var dy = -PAINT_GROW; dy <= PAINT_GROW; dy += 1) {
        for (var dx = -PAINT_GROW; dx <= PAINT_GROW; dx += 1) {
            let q = here + vec2<i32>(dx, dy);
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let t = textureLoad(paint_baked, q, 0);
            let d = f32(dx * dx + dy * dy);
            if t.g > 0.5 && d < best {
                best = d;
                value = t.r;
            }
        }
    }
    return vec4<f32>(value, 0.0, 0.0, 1.0);
}
