
// **The plants' depth drawn first** (`foliage.rs`'s `MERCS_FOLIAGE_DEPTH`;
// the android lane's Mali work, 2026-11-28). Appended to `foliage.wgsl`
// only under the lever. The plants are drawn twice: first their depth
// alone, alpha-tested here (the atlas read and the `discard`, with no
// colour), then their colour against it with the depth test Equal and no
// depth write. A tiler shades the colour pass's fragments only where a
// plant won its pixel. Under the lever's `on` the colour pass keeps its
// alpha test; under `bare` it has none (`fs_foliage`'s `discard` dead
// behind `FOLIAGE_DEPTH_FIRST`), so a cut-away fragment at exactly the
// winner's depth paints too. The two passes place every corner the same
// way, to the bit, so both positions are `@invariant` while the lever is on
// (as the world's and the cockpit's depth passes).
const FOLIAGE_DEPTH_FIRST: bool = true;

struct FoliageDepthVaryings {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// `vs_foliage`'s placing, with nothing of its light, shadow or fog.
@vertex
fn vs_foliage_depth(@builtin(vertex_index) index: u32, plant: FoliagePlant) -> FoliageDepthVaryings {
    var out: FoliageDepthVaryings;
    {{FOLIAGE_PADDING_SKIP}}if FOLIAGE_EARLY && foliage_size_seen(plant) <= 0.0 {
        out.clip = FOLIAGE_OFF_SCREEN;
        return out;
    }
    let placed = foliage_place(index, plant);
    out.clip = frame.clip * vec4<f32>(placed.at, 1.0);
    out.uv = placed.uv;
    return out;
}

// `fs_foliage`'s alpha test, and no colour (the target's writes are off).
@fragment
fn fs_foliage_depth(in: FoliageDepthVaryings) -> @location(0) vec4<f32> {
    if (FOLIAGE_PROBE & 32u) == 0u {
        let albedo = textureSample(material_albedo, material_sampler, in.uv);
        if (FOLIAGE_PROBE & 64u) == 0u && albedo.a < 0.5 {
            discard;
        }
    }
    return vec4<f32>(0.0);
}
