// **The instrument canvas** (`crate::instrument`, `docs/PLAN_ENHANCED_HUD.md`
// step E1): one quad an instance, each pixel taken back onto its panel's
// plane by the panel's inverse homography and covered by its shape's
// distance there, against the plane's length a pixel spans, as
// `instrument::coverage` has it line for line; blended premultiplied over
// the frame's bytes.

struct Frame {
    // The target's size across and down, then where it stands in the
    // texture drawn into (a screen's corner in the cockpit's atlas; 0 for
    // the frame).
    size: vec4<f32>,
    // Three rows a panel: its inverse homography, the frame's pixels to
    // its plane (`instrument::Panel`), the flat panel's first.
    panels: array<vec4<f32>, 192>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
// The glyph cache's coverage, read texel for texel.
@group(0) @binding(1) var atlas: texture_2d<f32>;
// The map layer (`instrument::MapLayer`): two channels of coverage, the
// minor contours' and the major's, read texel for texel; or one, their
// strength (`radar_map`'s `MERCS_RADAR_MAP_FORMAT=r8|bc4`), in the first.
@group(0) @binding(2) var map: texture_2d<f32>;

const SEGMENT: u32 = 0u;
const ARC: u32 = 1u;
const DISC: u32 = 2u;
const RECT: u32 = 3u;
const CONVEX: u32 = 4u;
const GLYPH: u32 = 5u;
const MAP: u32 = 6u;
const SECTOR: u32 = 7u;
const ATLAS_SIDE: u32 = 2048u;
const MAX_PANELS: u32 = 64u;
const TAU: f32 = 6.28318530718;

struct Instance {
    @location(0) quad: vec4<f32>,
    @location(1) p0: vec4<f32>,
    @location(2) p1: vec4<f32>,
    @location(3) kind: u32,
    @location(4) colour: u32,
    @location(5) panel: u32,
};

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) p0: vec4<f32>,
    @location(1) @interpolate(flat) p1: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) colour: u32,
    @location(4) @interpolate(flat) panel: u32,
};

@vertex
fn vs_instrument(@builtin(vertex_index) corner: u32, i: Instance) -> Varyings {
    // Two triangles over the quad: 0 1 2, 0 2 3, corners clockwise from
    // the top left.
    var corners = array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u);
    let c = corners[corner];
    let x = select(i.quad.x, i.quad.z, c == 1u || c == 2u);
    let y = select(i.quad.y, i.quad.w, c >= 2u);
    var out: Varyings;
    out.clip = vec4<f32>(x / frame.size.x * 2.0 - 1.0, 1.0 - y / frame.size.y * 2.0, 0.0, 1.0);
    out.p0 = i.p0;
    out.p1 = i.p1;
    out.kind = i.kind;
    out.colour = i.colour;
    out.panel = i.panel;
    return out;
}

// Where a panel's inverse takes a point of the frame, divided through.
fn onto(panel: u32, q: vec2<f32>) -> vec2<f32> {
    let k = min(panel, MAX_PANELS - 1u) * 3u;
    let v = vec3<f32>(q, 1.0);
    let w = dot(frame.panels[k + 2u].xyz, v);
    return vec2<f32>(dot(frame.panels[k].xyz, v), dot(frame.panels[k + 1u].xyz, v)) / w;
}

fn segment_distance(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let p = q - a;
    let d = b - a;
    let along = dot(d, d);
    var t = 0.0;
    if along > 0.0 {
        t = clamp(dot(p, d) / along, 0.0, 1.0);
    }
    return length(p - d * t);
}

fn texel(x: i32, y: i32) -> f32 {
    if x < 0 || y < 0 || x >= i32(ATLAS_SIDE) || y >= i32(ATLAS_SIDE) {
        return 0.0;
    }
    return textureLoad(atlas, vec2<i32>(x, y), 0).r;
}

fn glyph_sample(p0: vec4<f32>, p1: vec4<f32>, x: f32, y: f32) -> f32 {
    if x >= 0.0 && y >= 0.0 && x < p1.x && y < p1.y {
        return texel(i32(p0.z) + i32(x), i32(p0.w) + i32(y));
    }
    return 0.0;
}

fn coverage(frame_q: vec2<f32>, p0: vec4<f32>, p1: vec4<f32>, kind: u32, panel: u32) -> f32 {
    let q = onto(panel, frame_q);
    let across = onto(panel, frame_q + vec2<f32>(1.0, 0.0));
    let down = onto(panel, frame_q + vec2<f32>(0.0, 1.0));
    let f = max(sqrt(length(across - q) * length(down - q)), 0.000001);
    if kind == SEGMENT {
        let d = segment_distance(q, p0.xy, p0.zw);
        let w = p1.x;
        return clamp(0.5 + (max(w, f) / 2.0 - d) / f, 0.0, 1.0) * min(w / f, 1.0);
    }
    if kind == ARC {
        let v = q - p0.xy;
        let radius = p0.z;
        let width = p0.w;
        let start = p1.x;
        let sweep = p1.y;
        let ring = abs(length(v) - radius);
        var d = ring;
        if sweep < TAU {
            let angle = atan2(v.x, -v.y);
            let raw = angle - start;
            let along = raw - TAU * floor(raw / TAU);
            if along > sweep {
                let end = start + sweep;
                let s = p0.xy + radius * vec2<f32>(sin(start), -cos(start));
                let e = p0.xy + radius * vec2<f32>(sin(end), -cos(end));
                d = min(length(q - s), length(q - e));
            }
        }
        return clamp(0.5 + (max(width, f) / 2.0 - d) / f, 0.0, 1.0) * min(width / f, 1.0);
    }
    if kind == DISC {
        return clamp(0.5 + (p0.z - length(q - p0.xy)) / f, 0.0, 1.0);
    }
    if kind == RECT {
        let centre = (p0.xy + p0.zw) / 2.0;
        let half = (p0.zw - p0.xy) / 2.0;
        let r = max(min(p1.x, min(half.x, half.y)), 0.0);
        let e = abs(q - centre) - half + vec2<f32>(r);
        let sdf = length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0) - r;
        let stroke = p1.y;
        if stroke > 0.0 {
            return clamp(0.5 - (abs(sdf + stroke / 2.0) - stroke / 2.0) / f, 0.0, 1.0);
        }
        return clamp(0.5 - sdf / f, 0.0, 1.0);
    }
    if kind == CONVEX {
        var c = array<vec2<f32>, 4>(p0.xy, p0.zw, p1.xy, p1.zw);
        var area = 0.0;
        for (var k = 0u; k < 4u; k += 1u) {
            let a = c[k];
            let b = c[(k + 1u) % 4u];
            area += a.x * b.y - b.x * a.y;
        }
        let sign = select(1.0, -1.0, area < 0.0);
        var sdf = -3.4e38;
        for (var k = 0u; k < 4u; k += 1u) {
            let a = c[k];
            let b = c[(k + 1u) % 4u];
            let e = b - a;
            let l = length(e);
            if l < 0.0001 {
                continue;
            }
            let n = vec2<f32>(e.y / l * sign, -e.x / l * sign);
            sdf = max(sdf, dot(q - a, n));
        }
        return clamp(0.5 - sdf / f, 0.0, 1.0);
    }
    if kind == SECTOR {
        // `instrument::sector_distance`: the band's radii and the two
        // straight sides, each moved `p1.z` inward; `p1.w` a stroke's width.
        let v = q - p0.xy;
        let r = length(v);
        let a = p1.x - p1.y;
        let b = p1.x + p1.y;
        let sdf = max(
            max(p0.z - r, r - p0.w),
            max(p1.z - dot(v, vec2<f32>(cos(a), sin(a))), p1.z + dot(v, vec2<f32>(cos(b), sin(b)))),
        );
        if p1.w > 0.0 {
            return clamp(0.5 - (abs(sdf) - p1.w / 2.0) / f, 0.0, 1.0);
        }
        return clamp(0.5 - sdf / f, 0.0, 1.0);
    }
    if kind == GLYPH {
        // A texel `p1.zw` units of the plane, a unit where they are unset.
        let texel = select(vec2<f32>(1.0), p1.zw, p1.z > 0.0);
        let l = (q - p0.xy) / texel;
        if l.x < -1.0 || l.y < -1.0 || l.x > p1.x + 1.0 || l.y > p1.y + 1.0 {
            return 0.0;
        }
        let t = l - vec2<f32>(0.5);
        let o = floor(t);
        let fr = t - o;
        let top = glyph_sample(p0, p1, o.x, o.y) * (1.0 - fr.x) + glyph_sample(p0, p1, o.x + 1.0, o.y) * fr.x;
        let bottom = glyph_sample(p0, p1, o.x, o.y + 1.0) * (1.0 - fr.x) + glyph_sample(p0, p1, o.x + 1.0, o.y + 1.0) * fr.x;
        return top * (1.0 - fr.y) + bottom * fr.y;
    }
    return 0.0;
}

fn map_texel(x: i32, y: i32, channel: u32) -> f32 {
    let size = vec2<i32>(textureDimensions(map));
    if x < 0 || y < 0 || x >= size.x || y >= size.y {
        return 0.0;
    }
    let t = textureLoad(map, vec2<i32>(x, y), 0);
    return select(t.r, t.g, channel == 1u);
}

fn map_bilinear(l: vec2<f32>, channel: u32) -> f32 {
    let t = l - vec2<f32>(0.5);
    let o = vec2<i32>(floor(t));
    let fr = t - floor(t);
    let top = mix(map_texel(o.x, o.y, channel), map_texel(o.x + 1, o.y, channel), fr.x);
    let bottom = mix(map_texel(o.x, o.y + 1, channel), map_texel(o.x + 1, o.y + 1, channel), fr.x);
    return mix(top, bottom, fr.y);
}

// **The map layer's alpha** at a pixel: the pixel's footprint on the map
// (a texel a unit) averaged over four bilinear taps, so a map drawn at twice
// the frame's density turns without shimmer; and the pulse's lift by how
// near the pixel stands to its edge, as each line was lifted by its middle.
// `p0` the radar's centre, the edge (negative for none) and the reach;
// `p1` the channel's place, the lifted alpha and the map's size; `channel`
// the one read (0 the minor lines, 1 the major), at `rest` alpha.
fn map_alpha(frame_q: vec2<f32>, p0: vec4<f32>, p1: vec4<f32>, panel: u32, channel: u32, rest: f32) -> f32 {
    let q = onto(panel, frame_q);
    if q.x < -2.0 || q.y < -2.0 || q.x > p1.z + 2.0 || q.y > p1.w + 2.0 {
        return 0.0;
    }
    let across = onto(panel, frame_q + vec2<f32>(1.0, 0.0)) - q;
    let down = onto(panel, frame_q + vec2<f32>(0.0, 1.0)) - q;
    var cover = 0.0;
    for (var i = 0u; i < 2u; i += 1u) {
        for (var j = 0u; j < 2u; j += 1u) {
            let at = q + across * (f32(i) * 0.5 - 0.25) + down * (f32(j) * 0.5 - 0.25);
            cover += map_bilinear(at, channel);
        }
    }
    cover *= 0.25;
    var lift = 0.0;
    if p0.z >= 0.0 {
        lift = max(1.0 - abs(length(q - p0.xy) - p0.z) / p0.w, 0.0);
    }
    return cover * mix(rest, p1.y, lift);
}

// **The map's one channel, its strength** (`radar_map`'s `r8` and `bc4`):
// the footprint's four taps of the first channel, as `map_alpha` reads it,
// at `rest` (the strongest the two inks make together, the strength's
// whole); the pulse lifts a texel toward what the two channels lifted to
// `p1.y` would make, read from its strength against the inks' shares of
// the whole (`minor`, and the major's found from it and `rest`): a minor
// line's coverage up to the minor's share, a whole major line's up to the
// major's, and past it a whole major line with a minor line under it, the
// two lifted, the major over the minor. Exact for those; a major line's
// fading edge is read as a minor line's, lifted brighter.
fn map_strength(frame_q: vec2<f32>, p0: vec4<f32>, p1: vec4<f32>, panel: u32, rest: f32, minor: f32) -> f32 {
    let q = onto(panel, frame_q);
    if q.x < -2.0 || q.y < -2.0 || q.x > p1.z + 2.0 || q.y > p1.w + 2.0 {
        return 0.0;
    }
    let across = onto(panel, frame_q + vec2<f32>(1.0, 0.0)) - q;
    let down = onto(panel, frame_q + vec2<f32>(0.0, 1.0)) - q;
    var s = 0.0;
    for (var i = 0u; i < 2u; i += 1u) {
        for (var j = 0u; j < 2u; j += 1u) {
            let at = q + across * (f32(i) * 0.5 - 0.25) + down * (f32(j) * 0.5 - 0.25);
            s += map_bilinear(at, 0u);
        }
    }
    s *= 0.25;
    var lift = 0.0;
    if p0.z >= 0.0 {
        lift = max(1.0 - abs(length(q - p0.xy) - p0.z) / p0.w, 0.0);
    }
    // The lifted alpha as a share of `p1.y`.
    var cover = s;
    if minor > 0.0 {
        let minor_ink = minor * rest;
        let major = (rest - minor_ink) / max(1.0 - minor_ink, 1e-4) / rest;
        if s <= minor {
            cover = s / minor;
        } else if s <= major {
            cover = 1.0;
        } else {
            cover = 1.0 + (s - major) / max(1.0 - major, 1e-4) * (1.0 - p1.y);
        }
    }
    return mix(s * rest, cover * p1.y, lift);
}

@fragment
fn fs_instrument(in: Varyings) -> @location(0) vec4<f32> {
    let c = unpack4x8unorm(in.colour);
    if in.kind == MAP {
        let q = in.clip.xy - frame.size.zw;
        // **One channel, the strength** (`radar_map`'s `r8`, `bc4`): the
        // channel's place past 4 carries the minor ink's share of the
        // whole, the colour's alpha the whole.
        if in.p1.x >= 3.5 {
            let a = map_strength(q, in.p0, in.p1, in.panel, c.a, in.p1.x - 4.0);
            return vec4<f32>(c.rgb * a, a);
        }
        // **Both channels in one** (K8, `radar_map::canvas`'s `one-map`):
        // the channel's place past 2 carries the major lines' resting
        // alpha; the major over the minor, premultiplied, one colour.
        if in.p1.x >= 1.5 {
            let minor = map_alpha(q, in.p0, in.p1, in.panel, 0u, c.a);
            let major = map_alpha(q, in.p0, in.p1, in.panel, 1u, in.p1.x - 2.0);
            let a = major + minor * (1.0 - major);
            return vec4<f32>(c.rgb * a, a);
        }
        let a = map_alpha(q, in.p0, in.p1, in.panel, u32(in.p1.x), c.a);
        return vec4<f32>(c.rgb * a, a);
    }
    // The fragment's place is the texture's; the drawing's is its target's.
    let a = c.a * coverage(in.clip.xy - frame.size.zw, in.p0, in.p1, in.kind, in.panel);
    return vec4<f32>(c.rgb * a, a);
}
