// FSR: AMD FidelityFX Super Resolution 1.0 as the render scale's scale-up
// (ADR 0186). Two full-screen passes: EASU, the edge-adaptive scale-up from
// the scene's smaller frame to the frame's size, then RCAS, the sharpening
// of that. A port to WGSL of `FsrEasuF` and `FsrRcasF` from AMD's
// `ffx_fsr1.h` (v1.20210629), their arithmetic kept line for line, under
// its licence:
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files(the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and / or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions :
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.
//
// Where this departs from the header, and why:
// - RCAS's limiters divide by a ring's maximum and by four less four times
//   its minimum, either of which a flat black or a flat white ring makes
//   zero. The header leaves that to the target's `max` dropping the NaN;
//   here the side that cannot clip is left out by name (`rcas_lobe`).
// - RCAS's last reciprocal is exact where the header takes its medium
//   approximation, so a flat colour comes through unchanged.
// - No denoise term and no alpha pass-through: the frame's alpha is one.

struct Fsr {
    // `FsrEasuCon`'s four constants (`scene_scale::fsr_constants`).
    con0: vec4<f32>,
    con1: vec4<f32>,
    con2: vec4<f32>,
    con3: vec4<f32>,
    // x: RCAS's sharpness, `exp2(-stops)`: 1 the sharpest.
    rcas: vec4<f32>,
}

// EASU: the scene's frame. RCAS: EASU's output, the frame's size.
@group(0) @binding(0) var source: texture_2d<f32>;
// Clamped at the edges; EASU gathers through it.
@group(0) @binding(1) var filtered: sampler;
@group(0) @binding(2) var<uniform> fsr: Fsr;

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

// `ffx_a.h`'s approximations, bit for bit.
fn prx_lo_rcp(a: f32) -> f32 {
    return bitcast<f32>(0x7ef07ebbu - bitcast<u32>(a));
}

fn prx_lo_rsq(a: f32) -> f32 {
    return bitcast<f32>(0x5f347d74u - (bitcast<u32>(a) >> 1u));
}

// `FsrEasuTapF`: one tap's weight and colour into the sums.
struct Taps {
    colour: vec3<f32>,
    weight: f32,
}

fn easu_tap(
    sums: Taps,
    off: vec2<f32>,
    dir: vec2<f32>,
    len: vec2<f32>,
    lob: f32,
    clp: f32,
    c: vec3<f32>,
) -> Taps {
    // Rotate offset by direction.
    var v = vec2<f32>(
        off.x * dir.x + off.y * dir.y,
        off.x * (-dir.y) + off.y * dir.x,
    );
    // Anisotropy.
    v *= len;
    // Distance squared, limited to the window.
    let d2 = min(v.x * v.x + v.y * v.y, clp);
    // The approximation of lanczos2:
    //  (25/16 * (2/5 * x^2 - 1)^2 - (25/16 - 1)) * (lob * x^2 - 1)^2
    var wb = 2.0 / 5.0 * d2 - 1.0;
    var wa = lob * d2 - 1.0;
    wb *= wb;
    wa *= wa;
    wb = 25.0 / 16.0 * wb - (25.0 / 16.0 - 1.0);
    let w = wb * wa;
    return Taps(sums.colour + c * w, sums.weight + w);
}

// `FsrEasuSetF`: one of the four nearest texels' direction and length,
// weighted `w` (its bilinear weight).
//    a
//  b c d
//    e
struct Edge {
    dir: vec2<f32>,
    len: f32,
}

fn easu_set(edge: Edge, w: f32, la: f32, lb: f32, lc: f32, ld: f32, le: f32) -> Edge {
    var out = edge;
    let dc = ld - lc;
    let cb = lc - lb;
    var len_x = max(abs(dc), abs(cb));
    len_x = prx_lo_rcp(len_x);
    let dir_x = ld - lb;
    out.dir.x += dir_x * w;
    len_x = clamp(abs(dir_x) * len_x, 0.0, 1.0);
    len_x *= len_x;
    out.len += len_x * w;
    // The same for the y axis.
    let ec = le - lc;
    let ca = lc - la;
    var len_y = max(abs(ec), abs(ca));
    len_y = prx_lo_rcp(len_y);
    let dir_y = le - la;
    out.dir.y += dir_y * w;
    len_y = clamp(abs(dir_y) * len_y, 0.0, 1.0);
    len_y *= len_y;
    out.len += len_y * w;
    return out;
}

// `FsrEasuF`: the frame's pixel from the scene's twelve texels about it.
//    b c
//  e f g h
//  i j k l
//    n o
@fragment
fn fs_easu(in: Fullscreen) -> @location(0) vec4<f32> {
    let ip = floor(in.clip.xy);
    // The position of 'f'.
    var pp = ip * fsr.con0.xy + fsr.con0.zw;
    let fp = floor(pp);
    pp -= fp;
    // Four gathers a channel; a gather's order is
    //  w z
    //  x y
    let p0 = fp * fsr.con1.xy + fsr.con1.zw;
    let p1 = p0 + fsr.con2.xy;
    let p2 = p0 + fsr.con2.zw;
    let p3 = p0 + fsr.con3.xy;
    let bczz_r = textureGather(0, source, filtered, p0);
    let bczz_g = textureGather(1, source, filtered, p0);
    let bczz_b = textureGather(2, source, filtered, p0);
    let ijfe_r = textureGather(0, source, filtered, p1);
    let ijfe_g = textureGather(1, source, filtered, p1);
    let ijfe_b = textureGather(2, source, filtered, p1);
    let klhg_r = textureGather(0, source, filtered, p2);
    let klhg_g = textureGather(1, source, filtered, p2);
    let klhg_b = textureGather(2, source, filtered, p2);
    let zzon_r = textureGather(0, source, filtered, p3);
    let zzon_g = textureGather(1, source, filtered, p3);
    let zzon_b = textureGather(2, source, filtered, p3);
    // The simplest luma, times two.
    let bczz_l = bczz_b * 0.5 + (bczz_r * 0.5 + bczz_g);
    let ijfe_l = ijfe_b * 0.5 + (ijfe_r * 0.5 + ijfe_g);
    let klhg_l = klhg_b * 0.5 + (klhg_r * 0.5 + klhg_g);
    let zzon_l = zzon_b * 0.5 + (zzon_r * 0.5 + zzon_g);
    let b_l = bczz_l.x;
    let c_l = bczz_l.y;
    let i_l = ijfe_l.x;
    let j_l = ijfe_l.y;
    let f_l = ijfe_l.z;
    let e_l = ijfe_l.w;
    let k_l = klhg_l.x;
    let l_l = klhg_l.y;
    let h_l = klhg_l.z;
    let g_l = klhg_l.w;
    let o_l = zzon_l.z;
    let n_l = zzon_l.w;
    // Accumulate for bilinear interpolation.
    //  s t
    //  u v
    var edge = Edge(vec2<f32>(0.0), 0.0);
    edge = easu_set(edge, (1.0 - pp.x) * (1.0 - pp.y), b_l, e_l, f_l, g_l, j_l);
    edge = easu_set(edge, pp.x * (1.0 - pp.y), c_l, f_l, g_l, h_l, k_l);
    edge = easu_set(edge, (1.0 - pp.x) * pp.y, f_l, i_l, j_l, k_l, n_l);
    edge = easu_set(edge, pp.x * pp.y, g_l, j_l, k_l, l_l, o_l);
    // Normalize with approximation, and clean up close to zero.
    var dir = edge.dir;
    var len = edge.len;
    let dir2 = dir * dir;
    var dir_r = dir2.x + dir2.y;
    let zro = dir_r < 1.0 / 32768.0;
    dir_r = prx_lo_rsq(dir_r);
    dir_r = select(dir_r, 1.0, zro);
    dir.x = select(dir.x, 1.0, zro);
    dir *= vec2<f32>(dir_r);
    // From {0 to 2} to {0 to 1}, shaped with a square.
    len = len * 0.5;
    len *= len;
    // Stretch the kernel: 1 vertical or horizontal, sqrt(2) on a diagonal.
    let stretch = (dir.x * dir.x + dir.y * dir.y) * prx_lo_rcp(max(abs(dir.x), abs(dir.y)));
    // Anisotropic length after rotation.
    let len2 = vec2<f32>(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    // By the amount of edge, the window shifts from sqrt(2) to past 2.
    let lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
    // The distance squared's clipping point, the window's end.
    let clp = prx_lo_rcp(lob);
    // The four nearest, for the dering.
    let f_c = vec3<f32>(ijfe_r.z, ijfe_g.z, ijfe_b.z);
    let g_c = vec3<f32>(klhg_r.w, klhg_g.w, klhg_b.w);
    let j_c = vec3<f32>(ijfe_r.y, ijfe_g.y, ijfe_b.y);
    let k_c = vec3<f32>(klhg_r.x, klhg_g.x, klhg_b.x);
    let min4 = min(min(f_c, g_c), min(j_c, k_c));
    let max4 = max(max(f_c, g_c), max(j_c, k_c));
    // Accumulation.
    var sums = Taps(vec3<f32>(0.0), 0.0);
    sums = easu_tap(sums, vec2<f32>(0.0, -1.0) - pp, dir, len2, lob, clp, vec3<f32>(bczz_r.x, bczz_g.x, bczz_b.x)); // b
    sums = easu_tap(sums, vec2<f32>(1.0, -1.0) - pp, dir, len2, lob, clp, vec3<f32>(bczz_r.y, bczz_g.y, bczz_b.y)); // c
    sums = easu_tap(sums, vec2<f32>(-1.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.x, ijfe_g.x, ijfe_b.x)); // i
    sums = easu_tap(sums, vec2<f32>(0.0, 1.0) - pp, dir, len2, lob, clp, j_c); // j
    sums = easu_tap(sums, vec2<f32>(0.0, 0.0) - pp, dir, len2, lob, clp, f_c); // f
    sums = easu_tap(sums, vec2<f32>(-1.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.w, ijfe_g.w, ijfe_b.w)); // e
    sums = easu_tap(sums, vec2<f32>(1.0, 1.0) - pp, dir, len2, lob, clp, k_c); // k
    sums = easu_tap(sums, vec2<f32>(2.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.y, klhg_g.y, klhg_b.y)); // l
    sums = easu_tap(sums, vec2<f32>(2.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.z, klhg_g.z, klhg_b.z)); // h
    sums = easu_tap(sums, vec2<f32>(1.0, 0.0) - pp, dir, len2, lob, clp, g_c); // g
    sums = easu_tap(sums, vec2<f32>(1.0, 2.0) - pp, dir, len2, lob, clp, vec3<f32>(zzon_r.z, zzon_g.z, zzon_b.z)); // o
    sums = easu_tap(sums, vec2<f32>(0.0, 2.0) - pp, dir, len2, lob, clp, vec3<f32>(zzon_r.w, zzon_g.w, zzon_b.w)); // n
    // Normalize and dering.
    let pix = min(max4, max(min4, sums.colour / sums.weight));
    return vec4<f32>(pix, 1.0);
}

// The sharpening's limit, past which it looks unnatural.
const RCAS_LIMIT: f32 = 0.25 - 1.0 / 16.0;

// One channel's lobe: the most negative weight that clips neither below
// zero (`hit_min`) nor above one (`hit_max`). `mn` and `mx` are the ring's
// least and most, `e` the middle. A ring all zero cannot clip below, and
// one all one cannot clip above, so that side is left out.
fn rcas_lobe(mn: f32, mx: f32, e: f32) -> f32 {
    let below = mx > 0.0;
    let above = mn < 1.0;
    let hit_min = min(mn, e) / (4.0 * select(1.0, mx, below));
    let hit_max = (1.0 - max(mx, e)) / (4.0 * select(0.0, mn, above) - 4.0);
    if (!below) {
        return hit_max;
    }
    if (!above) {
        return -hit_min;
    }
    return max(-hit_min, hit_max);
}

fn rcas_load(at: vec2<i32>, most: vec2<i32>) -> vec3<f32> {
    return textureLoad(source, clamp(at, vec2<i32>(0), most), 0).rgb;
}

// `FsrRcasF`: the pixel sharpened against its cross.
//    b
//  d e f
//    h
@fragment
fn fs_rcas(in: Fullscreen) -> @location(0) vec4<f32> {
    let sp = vec2<i32>(in.clip.xy);
    let most = vec2<i32>(textureDimensions(source)) - vec2<i32>(1);
    let b = rcas_load(sp + vec2<i32>(0, -1), most);
    let d = rcas_load(sp + vec2<i32>(-1, 0), most);
    let e = rcas_load(sp, most);
    let f = rcas_load(sp + vec2<i32>(1, 0), most);
    let h = rcas_load(sp + vec2<i32>(0, 1), most);
    // Min and max of the ring.
    let mn4 = min(min(b, d), min(f, h));
    let mx4 = max(max(b, d), max(f, h));
    let lobe_r = rcas_lobe(mn4.r, mx4.r, e.r);
    let lobe_g = rcas_lobe(mn4.g, mx4.g, e.g);
    let lobe_b = rcas_lobe(mn4.b, mx4.b, e.b);
    let lobe = max(-RCAS_LIMIT, min(max(lobe_r, max(lobe_g, lobe_b)), 0.0)) * fsr.rcas.x;
    // Resolve.
    let pix = (lobe * b + lobe * d + lobe * h + lobe * f + e) / (4.0 * lobe + 1.0);
    return vec4<f32>(pix, 1.0);
}
