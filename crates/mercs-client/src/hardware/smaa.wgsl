// SMAA: Enhanced Subpixel Morphological Antialiasing, 1x, as the scene's
// anti-aliasing (ADR 0187). Three full-screen passes over the finished
// scene: the edges between unlike neighbours, how much of each edge pixel
// the line through it covers (from the reference's two lookup tables), and
// the blend of each pixel with the neighbour across its edge. A port to
// WGSL of `SMAAColorEdgeDetectionPS`, `SMAABlendingWeightCalculationPS` and
// `SMAANeighborhoodBlendingPS` from `SMAA.hlsl`, at its HIGH preset, their
// arithmetic kept line for line, under its licence:
//
// Copyright (C) 2013 Jorge Jimenez (jorge@iryoku.com)
// Copyright (C) 2013 Jose I. Echevarria (joseignacioechevarria@gmail.com)
// Copyright (C) 2013 Belen Masia (bmasia@unizar.es)
// Copyright (C) 2013 Fernando Navarro (fernandn@microsoft.com)
// Copyright (C) 2013 Diego Gutierrez (diegog@unizar.es)
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// this software and associated documentation files (the "Software"), to deal in
// the Software without restriction, including without limitation the rights to
// use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
// the Software, and to permit persons to whom the Software is furnished to do so,
// subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software. As clarification, there
// is no requirement that the copyright notice and permission be included in
// binary distributions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.
//
// Where this departs from the reference: the offsets its vertex shaders
// hand on are worked out in the fragment stage from the pixel's own
// coordinate (the same values); no predication, no reprojection, no
// stencil; the third pass blends the frame's stored values as they are.

// The HIGH preset.
const THRESHOLD: f32 = 0.1;
const MAX_SEARCH_STEPS: i32 = 16;
const MAX_SEARCH_STEPS_DIAG: i32 = 8;
const CORNER_ROUNDING: f32 = 25.0;
const LOCAL_CONTRAST_ADAPTATION_FACTOR: f32 = 2.0;

// The tables' shapes.
const AREATEX_MAX_DISTANCE: f32 = 16.0;
const AREATEX_MAX_DISTANCE_DIAG: f32 = 20.0;
const AREATEX_PIXEL_SIZE: vec2<f32> = vec2<f32>(1.0 / 160.0, 1.0 / 560.0);
const AREATEX_SUBTEX_SIZE: f32 = 1.0 / 7.0;
const SEARCHTEX_SIZE: vec2<f32> = vec2<f32>(66.0, 33.0);
const SEARCHTEX_PACKED_SIZE: vec2<f32> = vec2<f32>(64.0, 16.0);
const CORNER_ROUNDING_NORM: f32 = CORNER_ROUNDING / 100.0;

struct Smaa {
    // `SMAA_RT_METRICS`: a texel's size, then the scene's size.
    rt: vec4<f32>,
}

// The pass's first texture: the scene's colour (edges, blend), or the
// edges (weights).
@group(0) @binding(0) var first: texture_2d<f32>;
// Its second: the area table (weights), or the weights (blend).
@group(0) @binding(1) var second: texture_2d<f32>;
// Its third: the search table (weights).
@group(0) @binding(2) var third: texture_2d<f32>;
// Linear, clamped.
@group(0) @binding(3) var filtered: sampler;
@group(0) @binding(4) var<uniform> smaa: Smaa;

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
}

// One triangle over the whole scene: (-1, -1), (3, -1), (-1, 3).
@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Fullscreen {
    var out: Fullscreen;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// ---------------------------------------------------------------------------
// The first pass: colour edge detection.

fn colour_at(at: vec2<i32>, most: vec2<i32>) -> vec3<f32> {
    return textureLoad(first, clamp(at, vec2<i32>(0), most), 0).rgb;
}

fn most_delta(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let t = abs(a - b);
    return max(max(t.r, t.g), t.b);
}

@fragment
fn fs_edges(in: Fullscreen) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.clip.xy);
    let most = vec2<i32>(textureDimensions(first)) - vec2<i32>(1);
    let threshold = vec2<f32>(THRESHOLD);
    // Calculate colour deltas.
    let c = colour_at(p, most);
    let c_left = colour_at(p + vec2<i32>(-1, 0), most);
    let c_top = colour_at(p + vec2<i32>(0, -1), most);
    var delta = vec4<f32>(most_delta(c, c_left), most_delta(c, c_top), 0.0, 0.0);
    // The usual threshold.
    var edges = step(threshold, delta.xy);
    // Then discard if there is no edge.
    if (dot(edges, vec2<f32>(1.0)) == 0.0) {
        discard;
    }
    // Right and bottom deltas.
    let c_right = colour_at(p + vec2<i32>(1, 0), most);
    let c_bottom = colour_at(p + vec2<i32>(0, 1), most);
    delta.z = most_delta(c, c_right);
    delta.w = most_delta(c, c_bottom);
    // The maximum delta in the direct neighbourhood.
    var max_delta = max(delta.xy, delta.zw);
    // Left-left and top-top deltas.
    let c_leftleft = colour_at(p + vec2<i32>(-2, 0), most);
    let c_toptop = colour_at(p + vec2<i32>(0, -2), most);
    delta.z = most_delta(c, c_leftleft);
    delta.w = most_delta(c, c_toptop);
    // The final maximum delta.
    max_delta = max(max_delta, delta.zw);
    let final_delta = max(max_delta.x, max_delta.y);
    // Local contrast adaptation.
    edges *= step(vec2<f32>(final_delta), LOCAL_CONTRAST_ADAPTATION_FACTOR * delta.xy);
    return vec4<f32>(edges, 0.0, 0.0);
}

// ---------------------------------------------------------------------------
// The second pass: blending weight calculation. `first` is the edges.

fn edges_at(coord: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(first, filtered, coord, 0.0);
}

// Two binary values from a bilinear-filtered access.
fn decode_diag2(e: vec2<f32>) -> vec2<f32> {
    return round(vec2<f32>(e.r * abs(5.0 * e.r - 5.0 * 0.75), e.g));
}

fn decode_diag4(e: vec4<f32>) -> vec4<f32> {
    let rb = e.rb * abs(5.0 * e.rb - 5.0 * 0.75);
    return round(vec4<f32>(rb.x, e.g, rb.y, e.a));
}

// A diagonal search's answer: `coord.zw` (the steps taken and the last
// weight) and the last edges read.
struct Diag {
    d: vec2<f32>,
    e: vec2<f32>,
}

fn search_diag1(texcoord: vec2<f32>, dir: vec2<f32>) -> Diag {
    var coord = vec4<f32>(texcoord, -1.0, 1.0);
    let t = vec3<f32>(smaa.rt.xy, 1.0);
    var e = vec2<f32>(0.0);
    while (coord.z < f32(MAX_SEARCH_STEPS_DIAG - 1) && coord.w > 0.9) {
        let next = t * vec3<f32>(dir, 1.0) + coord.xyz;
        e = edges_at(next.xy).rg;
        coord = vec4<f32>(next, dot(e, vec2<f32>(0.5)));
    }
    return Diag(coord.zw, e);
}

fn search_diag2(texcoord: vec2<f32>, dir: vec2<f32>) -> Diag {
    var coord = vec4<f32>(texcoord, -1.0, 1.0);
    coord.x += 0.25 * smaa.rt.x;
    let t = vec3<f32>(smaa.rt.xy, 1.0);
    var e = vec2<f32>(0.0);
    while (coord.z < f32(MAX_SEARCH_STEPS_DIAG - 1) && coord.w > 0.9) {
        let next = t * vec3<f32>(dir, 1.0) + coord.xyz;
        // Both edges at once, by bilinear filtering.
        e = decode_diag2(edges_at(next.xy).rg);
        coord = vec4<f32>(next, dot(e, vec2<f32>(0.5)));
    }
    return Diag(coord.zw, e);
}

// The area for a diagonal distance and crossing edges `e`.
fn area_diag(dist: vec2<f32>, e: vec2<f32>) -> vec2<f32> {
    var texcoord = vec2<f32>(AREATEX_MAX_DISTANCE_DIAG) * e + dist;
    // Scale and bias to texel space.
    texcoord = AREATEX_PIXEL_SIZE * texcoord + 0.5 * AREATEX_PIXEL_SIZE;
    // Diagonal areas are on the second half of the table.
    texcoord.x += 0.5;
    return textureSampleLevel(second, filtered, texcoord, 0.0).rg;
}

// The diagonal patterns through a pixel with a north edge, and their
// weights.
fn diag_weights(texcoord: vec2<f32>, e: vec2<f32>) -> vec2<f32> {
    var weights = vec2<f32>(0.0);
    // Search for the line ends.
    var d = vec4<f32>(0.0);
    var end = vec2<f32>(0.0);
    if (e.r > 0.0) {
        let found = search_diag1(texcoord, vec2<f32>(-1.0, 1.0));
        end = found.e;
        d.x = found.d.x + f32(end.y > 0.9);
        d.z = found.d.y;
    }
    let other = search_diag1(texcoord, vec2<f32>(1.0, -1.0));
    end = other.e;
    d.y = other.d.x;
    d.w = other.d.y;
    if (d.x + d.y > 2.0) {
        // Fetch the crossing edges.
        let coords = vec4<f32>(-d.x + 0.25, d.x, d.y, -d.y - 0.25) * smaa.rt.xyxy + texcoord.xyxy;
        var c = vec4<f32>(
            textureSampleLevel(first, filtered, coords.xy, 0.0, vec2<i32>(-1, 0)).rg,
            textureSampleLevel(first, filtered, coords.zw, 0.0, vec2<i32>(1, 0)).rg,
        );
        c = decode_diag4(c).yxwz;
        // Merge the crossing edges at each side into one value.
        var cc = vec2<f32>(2.0) * c.xz + c.yw;
        // Remove the crossing edge where the line's end was not found.
        cc = select(cc, vec2<f32>(0.0), d.zw >= vec2<f32>(0.9));
        // The areas for this line.
        weights += area_diag(d.xy, cc);
    }
    // Search for the line ends.
    let third_search = search_diag2(texcoord, vec2<f32>(-1.0, -1.0));
    end = third_search.e;
    d.x = third_search.d.x;
    d.z = third_search.d.y;
    if (textureSampleLevel(first, filtered, texcoord, 0.0, vec2<i32>(1, 0)).r > 0.0) {
        let fourth = search_diag2(texcoord, vec2<f32>(1.0, 1.0));
        end = fourth.e;
        d.y = fourth.d.x + f32(end.y > 0.9);
        d.w = fourth.d.y;
    } else {
        d.y = 0.0;
        d.w = 0.0;
    }
    if (d.x + d.y > 2.0) {
        // Fetch the crossing edges.
        let coords = vec4<f32>(-d.x, -d.x, d.y, d.y) * smaa.rt.xyxy + texcoord.xyxy;
        let c = vec4<f32>(
            textureSampleLevel(first, filtered, coords.xy, 0.0, vec2<i32>(-1, 0)).g,
            textureSampleLevel(first, filtered, coords.xy, 0.0, vec2<i32>(0, -1)).r,
            textureSampleLevel(first, filtered, coords.zw, 0.0, vec2<i32>(1, 0)).gr,
        );
        var cc = vec2<f32>(2.0) * c.xz + c.yw;
        // Remove the crossing edge where the line's end was not found.
        cc = select(cc, vec2<f32>(0.0), d.zw >= vec2<f32>(0.9));
        // The areas for this line.
        weights += area_diag(d.xy, cc).gr;
    }
    return weights;
}

// How much length the last step of a search adds: 0, 1 or 2, by which
// edges and crossing edges are active.
fn search_length(e: vec2<f32>, offset: f32) -> f32 {
    // The table is flipped vertically, its left and right cases each half
    // of its width.
    var scale = SEARCHTEX_SIZE * vec2<f32>(0.5, -1.0);
    var bias = SEARCHTEX_SIZE * vec2<f32>(offset, 1.0);
    // Scale and bias to reach texel centres.
    scale += vec2<f32>(-1.0, 1.0);
    bias += vec2<f32>(0.5, -0.5);
    // From pixel coordinates to texture coordinates (the table is cropped).
    scale *= 1.0 / SEARCHTEX_PACKED_SIZE;
    bias *= 1.0 / SEARCHTEX_PACKED_SIZE;
    return textureSampleLevel(third, filtered, scale * e + bias, 0.0).r;
}

fn search_x_left(start: vec2<f32>, end: f32) -> f32 {
    var texcoord = start;
    var e = vec2<f32>(0.0, 1.0);
    // An edge not activated, or a crossing edge that breaks the line, ends
    // the search.
    while (texcoord.x > end && e.g > 0.8281 && e.r == 0.0) {
        e = edges_at(texcoord).rg;
        texcoord = -vec2<f32>(2.0, 0.0) * smaa.rt.xy + texcoord;
    }
    let offset = -(255.0 / 127.0) * search_length(e, 0.0) + 3.25;
    return smaa.rt.x * offset + texcoord.x;
}

fn search_x_right(start: vec2<f32>, end: f32) -> f32 {
    var texcoord = start;
    var e = vec2<f32>(0.0, 1.0);
    while (texcoord.x < end && e.g > 0.8281 && e.r == 0.0) {
        e = edges_at(texcoord).rg;
        texcoord = vec2<f32>(2.0, 0.0) * smaa.rt.xy + texcoord;
    }
    let offset = -(255.0 / 127.0) * search_length(e, 0.5) + 3.25;
    return -smaa.rt.x * offset + texcoord.x;
}

fn search_y_up(start: vec2<f32>, end: f32) -> f32 {
    var texcoord = start;
    var e = vec2<f32>(1.0, 0.0);
    while (texcoord.y > end && e.r > 0.8281 && e.g == 0.0) {
        e = edges_at(texcoord).rg;
        texcoord = -vec2<f32>(0.0, 2.0) * smaa.rt.xy + texcoord;
    }
    let offset = -(255.0 / 127.0) * search_length(e.gr, 0.0) + 3.25;
    return smaa.rt.y * offset + texcoord.y;
}

fn search_y_down(start: vec2<f32>, end: f32) -> f32 {
    var texcoord = start;
    var e = vec2<f32>(1.0, 0.0);
    while (texcoord.y < end && e.r > 0.8281 && e.g == 0.0) {
        e = edges_at(texcoord).rg;
        texcoord = vec2<f32>(0.0, 2.0) * smaa.rt.xy + texcoord;
    }
    let offset = -(255.0 / 127.0) * search_length(e.gr, 0.5) + 3.25;
    return -smaa.rt.y * offset + texcoord.y;
}

// The areas at each side of an edge, by the distances to its ends and the
// crossing edges there.
fn area(dist: vec2<f32>, e1: f32, e2: f32) -> vec2<f32> {
    // Rounding prevents the bilinear filter's precision errors.
    var texcoord = vec2<f32>(AREATEX_MAX_DISTANCE) * round(4.0 * vec2<f32>(e1, e2)) + dist;
    // Scale and bias to texel space.
    texcoord = AREATEX_PIXEL_SIZE * texcoord + 0.5 * AREATEX_PIXEL_SIZE;
    return textureSampleLevel(second, filtered, texcoord, 0.0).rg;
}

fn horizontal_corner(weights: vec2<f32>, texcoord: vec4<f32>, d: vec2<f32>) -> vec2<f32> {
    let left_right = step(d.xy, d.yx);
    var rounding = (1.0 - CORNER_ROUNDING_NORM) * left_right;
    // Less blending for pixels in the middle of a line.
    rounding /= left_right.x + left_right.y;
    var factor = vec2<f32>(1.0);
    factor.x -= rounding.x * textureSampleLevel(first, filtered, texcoord.xy, 0.0, vec2<i32>(0, 1)).r;
    factor.x -= rounding.y * textureSampleLevel(first, filtered, texcoord.zw, 0.0, vec2<i32>(1, 1)).r;
    factor.y -= rounding.x * textureSampleLevel(first, filtered, texcoord.xy, 0.0, vec2<i32>(0, -2)).r;
    factor.y -= rounding.y * textureSampleLevel(first, filtered, texcoord.zw, 0.0, vec2<i32>(1, -2)).r;
    return weights * clamp(factor, vec2<f32>(0.0), vec2<f32>(1.0));
}

fn vertical_corner(weights: vec2<f32>, texcoord: vec4<f32>, d: vec2<f32>) -> vec2<f32> {
    let left_right = step(d.xy, d.yx);
    var rounding = (1.0 - CORNER_ROUNDING_NORM) * left_right;
    rounding /= left_right.x + left_right.y;
    var factor = vec2<f32>(1.0);
    factor.x -= rounding.x * textureSampleLevel(first, filtered, texcoord.xy, 0.0, vec2<i32>(1, 0)).g;
    factor.x -= rounding.y * textureSampleLevel(first, filtered, texcoord.zw, 0.0, vec2<i32>(1, 1)).g;
    factor.y -= rounding.x * textureSampleLevel(first, filtered, texcoord.xy, 0.0, vec2<i32>(-2, 0)).g;
    factor.y -= rounding.y * textureSampleLevel(first, filtered, texcoord.zw, 0.0, vec2<i32>(-2, 1)).g;
    return weights * clamp(factor, vec2<f32>(0.0), vec2<f32>(1.0));
}

@fragment
fn fs_weights(in: Fullscreen) -> @location(0) vec4<f32> {
    let texcoord = in.clip.xy * smaa.rt.xy;
    let pixcoord = in.clip.xy;
    // The searches' offsets and their ends (`SMAABlendingWeightCalculationVS`).
    let offset0 = smaa.rt.xyxy * vec4<f32>(-0.25, -0.125, 1.25, -0.125) + texcoord.xyxy;
    let offset1 = smaa.rt.xyxy * vec4<f32>(-0.125, -0.25, -0.125, 1.25) + texcoord.xyxy;
    let offset2 = smaa.rt.xxyy * vec4<f32>(-2.0, 2.0, -2.0, 2.0) * f32(MAX_SEARCH_STEPS)
        + vec4<f32>(offset0.xz, offset1.yw);

    var weights = vec4<f32>(0.0);
    var e = edges_at(texcoord).rg;

    // An edge at north.
    if (e.g > 0.0) {
        // Diagonals have both north and west edges, so searching for them
        // at one of the boundaries is enough.
        let diagonal = diag_weights(texcoord, e);
        weights = vec4<f32>(diagonal, weights.ba);
        // Diagonals have priority: one found skips the horizontal and
        // vertical processing.
        if (weights.r == -weights.g) {
            // The distance to the left.
            var coords = vec3<f32>(0.0);
            coords.x = search_x_left(offset0.xy, offset2.x);
            coords.y = offset1.y;
            var d = vec2<f32>(coords.x, 0.0);
            // The left crossing edges, two at a time by bilinear filtering.
            let e1 = edges_at(coords.xy).r;
            // The distance to the right.
            coords.z = search_x_right(offset0.zw, offset2.y);
            d.y = coords.z;
            // The distances in pixels.
            d = abs(round(smaa.rt.zz * d - pixcoord.xx));
            // The area table is compressed quadratically.
            let sqrt_d = sqrt(d);
            // The right crossing edges.
            let e2 = textureSampleLevel(first, filtered, coords.zy, 0.0, vec2<i32>(1, 0)).r;
            // The area for this pattern.
            var horizontal = area(sqrt_d, e1, e2);
            // Fix corners.
            coords.y = texcoord.y;
            horizontal = horizontal_corner(horizontal, coords.xyzy, d);
            weights = vec4<f32>(horizontal, weights.ba);
        } else {
            // Skip vertical processing.
            e.r = 0.0;
        }
    }

    // An edge at west.
    if (e.r > 0.0) {
        // The distance to the top.
        var coords = vec3<f32>(0.0);
        coords.y = search_y_up(offset1.xy, offset2.z);
        coords.x = offset0.x;
        var d = vec2<f32>(coords.y, 0.0);
        // The top crossing edges.
        let e1 = edges_at(coords.xy).g;
        // The distance to the bottom.
        coords.z = search_y_down(offset1.zw, offset2.w);
        d.y = coords.z;
        // The distances in pixels.
        d = abs(round(smaa.rt.ww * d - pixcoord.yy));
        let sqrt_d = sqrt(d);
        // The bottom crossing edges.
        let e2 = textureSampleLevel(first, filtered, coords.xz, 0.0, vec2<i32>(0, 1)).g;
        // The area for this direction.
        var vertical = area(sqrt_d, e1, e2);
        // Fix corners.
        coords.x = texcoord.x;
        vertical = vertical_corner(vertical, coords.xyxz, d);
        weights = vec4<f32>(weights.rg, vertical);
    }
    return weights;
}

// ---------------------------------------------------------------------------
// The third pass: neighbourhood blending. `first` is the scene's colour,
// `second` the weights.

@fragment
fn fs_blend(in: Fullscreen) -> @location(0) vec4<f32> {
    let texcoord = in.clip.xy * smaa.rt.xy;
    let offset = smaa.rt.xyxy * vec4<f32>(1.0, 0.0, 0.0, 1.0) + texcoord.xyxy;
    // The blending weights for this pixel.
    let here = textureSampleLevel(second, filtered, texcoord, 0.0);
    let a = vec4<f32>(
        textureSampleLevel(second, filtered, offset.xy, 0.0).a, // right
        textureSampleLevel(second, filtered, offset.zw, 0.0).g, // top
        here.z, // left
        here.x, // bottom
    );
    // No weight above nothing: the pixel as it is.
    if (dot(a, vec4<f32>(1.0)) < 1e-5) {
        return textureSampleLevel(first, filtered, texcoord, 0.0);
    }
    // max(horizontal) > max(vertical)
    let h = max(a.x, a.z) > max(a.y, a.w);
    // The blending offsets.
    let blending_offset = select(vec4<f32>(0.0, a.y, 0.0, a.w), vec4<f32>(a.x, 0.0, a.z, 0.0), h);
    var blending_weight = select(a.yw, a.xz, h);
    blending_weight /= dot(blending_weight, vec2<f32>(1.0));
    // The texture coordinates.
    let blending_coord = blending_offset * vec4<f32>(smaa.rt.xy, -smaa.rt.xy) + texcoord.xyxy;
    // Bilinear filtering mixes this pixel with the chosen neighbour.
    var colour = blending_weight.x * textureSampleLevel(first, filtered, blending_coord.xy, 0.0);
    colour += blending_weight.y * textureSampleLevel(first, filtered, blending_coord.zw, 0.0);
    // Keep the surface identity at the depth sample. Interpolating it
    // between a leaf and soil would manufacture a strip of water.
    if colour.a < 1.0 {
        colour.a = textureLoad(first, vec2<i32>(in.clip.xy), 0).a;
    }
    return colour;
}
