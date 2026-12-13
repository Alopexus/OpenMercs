// **The baked lights grown past each island's edge** (`interior.rs`,
// `LightBake`; `interior_paint.wgsl`'s `fs_grow` for three maps): a texel
// no face wrote takes its nearest written texel's light, shine and way
// within LIGHT_GROW texels, so the shaded pass's bilinear read never takes
// an unwritten one.
//
// Which texel is nearest depends on the atlas's layout alone, so it is
// found once (`fs_nearest`, into a map of places) and every bake after the
// first only copies by it (`fs_grow`): a bake in flight costs the walk at
// each texel and four loads a texel, not a search.

const LIGHT_GROW: i32 = 3;
// The place that says no written texel lies near.
const NONE: u32 = 65535u;

@group(0) @binding(0) var light_drawn: texture_2d<f32>;
@group(0) @binding(1) var shine_drawn: texture_2d<f32>;
@group(0) @binding(2) var way_drawn: texture_2d<f32>;
@group(0) @binding(3) var nearest_map: texture_2d<u32>;

// A triangle over the whole target.
@vertex
fn vs_grow(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

// **Each texel's nearest written texel** (the nearer by distance, the first
// in row order between equals; its own place where a face wrote it; NONE
// with none so near), from the first bake's cover.
@fragment
fn fs_nearest(@builtin(position) at: vec4<f32>) -> @location(0) vec4<u32> {
    let size = vec2<i32>(textureDimensions(light_drawn));
    let here = vec2<i32>(at.xy);
    if textureLoad(light_drawn, here, 0).a > 0.5 {
        return vec4<u32>(vec2<u32>(here), 0u, 0u);
    }
    var best = 1e9;
    var found = vec2<u32>(NONE);
    for (var dy = -LIGHT_GROW; dy <= LIGHT_GROW; dy += 1) {
        for (var dx = -LIGHT_GROW; dx <= LIGHT_GROW; dx += 1) {
            let q = here + vec2<i32>(dx, dy);
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let d = f32(dx * dx + dy * dy);
            if d < best && textureLoad(light_drawn, q, 0).a > 0.5 {
                best = d;
                found = vec2<u32>(q);
            }
        }
    }
    return vec4<u32>(found, 0u, 0u);
}

struct Grown {
    @location(0) light: vec4<f32>,
    @location(1) shine: vec4<f32>,
    @location(2) way: vec4<f32>,
};

@fragment
fn fs_grow(@builtin(position) at: vec4<f32>) -> Grown {
    let place = textureLoad(nearest_map, vec2<i32>(at.xy), 0).xy;
    var out: Grown;
    out.light = vec4<f32>(0.0);
    out.shine = vec4<f32>(0.0);
    out.way = vec4<f32>(0.5, 0.5, 0.5, 0.0);
    if place.x != NONE {
        out.light = textureLoad(light_drawn, vec2<i32>(place), 0);
        out.shine = textureLoad(shine_drawn, vec2<i32>(place), 0);
        out.way = textureLoad(way_drawn, vec2<i32>(place), 0);
    }
    return out;
}
