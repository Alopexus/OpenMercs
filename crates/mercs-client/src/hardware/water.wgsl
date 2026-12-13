// **The river's water** (item 11, `water.rs`): a flat sheet at the water's
// level along recipe 7's course, about the eye, archive units. Ripples ride
// the course's own coordinates downstream (two octaves of value noise on an
// integer hash, so every GPU draws the same; the memory note
// `shader-hash-integer`), and tilt the surface's normal; the sky is
// reflected by Fresnel's law (the sky's own colours, straight up and at the
// horizon, as drawn this frame), the sun glints off it, and the water's body darkens
// with its depth and clears to nothing at the shore. Premultiplied over the
// world, tested against its depth and not written to it.

struct Frame {
    // The projection times the view's rotation, with the depth mapped into
    // the viewport's range: positions reach it about the eye.
    view_projection: mat4x4<f32>,
    // xyz: the way the sun's light travels; w: 1 with a sun.
    sun: vec4<f32>,
    // rgb: the sun's colour; w: the mission's clock, seconds.
    sun_colour: vec4<f32>,
    ambient: vec4<f32>,
    // x: the fog's complete distance (<= 0: none), y: its scale, z: 1 when
    // the pass is fogged at all; w: its ramp (N11, `fog_ramped`).
    fog: vec4<f32>,
    fog_colour: vec4<f32>,
    // The sky straight up and at the horizon, sRGB.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
    // The second look's scales (`fs_second`, ADR 0218): x its waves, y the
    // sun's glitter and the night's stars, z the foam along the shore, w how
    // clear the water is (1 its own; more, clearer).
    look: vec4<f32>,
    // The sky's own for the second look's reflection. `cloud`: the clouds'
    // colour as the sky draws them (sRGB) and, in w, how much of the sky
    // they cover. `disc`: the way to the sky's sun or moon (zero: none) and,
    // in w, its stars (0 to 1). `disc_colour`: the disc's light (sRGB) and,
    // in w, 1 where it is a moon.
    cloud: vec4<f32>,
    disc: vec4<f32>,
    disc_colour: vec4<f32>,
    // What disturbs the surface (ADR 0218). x: 1 where the marks' window
    // holds any this frame; y: how much foam they lay (0: none).
    mark_count: vec4<f32>,
    // The marks' window (`water_marks.wgsl`): xy where this view's eye
    // stands from its centre (world x and z, units); z: one over its side
    // (units).
    window: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

// The water's body: clear and green in the shallows, dark and blue-green
// at DEEP metres; its cover over the bed, SHALLOW_COVER at the shore's
// edge rising to DEEP_COVER; the shore fades in over SHORE metres of depth.
const SHALLOW: vec3<f32> = vec3<f32>(0.16, 0.24, 0.17);
const DEEP_BODY: vec3<f32> = vec3<f32>(0.035, 0.085, 0.095);
const DEEP: f32 = 1.8;
const SHALLOW_COVER: f32 = 0.55;
const DEEP_COVER: f32 = 0.92;
const SHORE: f32 = 0.35;
// The ripples: wavelengths in metres, how fast they ride downstream
// (metres a second), and how far they tilt the surface.
const RIPPLE_A: f32 = 3.5;
const RIPPLE_B: f32 = 1.1;
const FLOW_SPEED: f32 = 0.8;
const TILT: f32 = 0.22;
// The marks (ADR 0218): how much of the sky a metre of a crest's height
// takes, and the foam's colour under a white light.
const CREST_LIGHT: f32 = 0.9;
const FOAM: vec3<f32> = vec3<f32>(0.86, 0.9, 0.9);
// The sun's glint: its sharpness and its strength.
const GLINT_POWER: f32 = 180.0;
const GLINT: f32 = 2.5;

struct Corner {
    @location(0) position: vec3<f32>,
    // x: metres along the course, y: metres across it.
    @location(1) flow: vec2<f32>,
    // The course's way downstream, world x and z, its length the drift's
    // share of FLOW_SPEED (one on a river, less on a lake).
    @location(2) tangent: vec2<f32>,
    @location(3) depth: f32,
}

struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) about_eye: vec3<f32>,
    @location(1) flow: vec2<f32>,
    @location(2) tangent: vec2<f32>,
    // x: the water's depth, metres; y: the view's depth, for the fog.
    @location(3) depths: vec2<f32>,
}

@vertex
fn vs_main(corner: Corner) -> Surface {
    var out: Surface;
    out.clip = frame.view_projection * vec4<f32>(corner.position, 1.0);
    out.about_eye = corner.position;
    out.flow = corner.flow;
    out.tangent = corner.tangent;
    out.depths = vec2<f32>(corner.depth, out.clip.w);
    return out;
}

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A lattice point's value in [0, 1], from its integer coordinates.
fn lattice(i: vec2<i32>, octave: u32) -> f32 {
    let h = pcg(bitcast<u32>(i.x) ^ pcg(bitcast<u32>(i.y) ^ pcg(octave)));
    return f32(h >> 8u) / 16777216.0;
}

// Value noise and its gradient, in lattice units.
fn noise(p: vec2<f32>, octave: u32) -> vec3<f32> {
    let cell = floor(p);
    let f = p - cell;
    let i = vec2<i32>(cell);
    let a = lattice(i, octave);
    let b = lattice(i + vec2<i32>(1, 0), octave);
    let c = lattice(i + vec2<i32>(0, 1), octave);
    let d = lattice(i + vec2<i32>(1, 1), octave);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let value = mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
    let gx = du.x * mix(b - a, d - c, u.y);
    let gy = du.y * mix(c - a, d - b, u.x);
    return vec3<f32>(value, gx, gy);
}

// The marks' window (`water_marks.wgsl`): what disturbs the water, stamped
// once a frame about the eye. rg: the slope the marks add (metres a metre,
// along world x and z); b: the foam they lay; a: their height (metres).
@group(0) @binding(3) var marks_map: texture_2d<f32>;
@group(0) @binding(4) var marks_sampler: sampler;

// **What the marks do to the surface at `p`** (about the eye, world x and z,
// units): xy the slope they add, z the foam they lay, w their height. One
// sample of the window; nothing past its edge, fading over its last tenth.
fn marks_at(p: vec2<f32>) -> vec4<f32> {
    let q = (p + frame.window.xy) * frame.window.z;
    let inside = clamp((0.5 - max(abs(q.x), abs(q.y))) * 20.0, 0.0, 1.0);
    if inside <= 0.0 {
        return vec4<f32>(0.0);
    }
    let texel = textureSampleLevel(marks_map, marks_sampler, q + vec2<f32>(0.5), 0.0) * inside;
    return vec4<f32>(texel.xy, texel.z * frame.mark_count.y, texel.w);
}

// How much of the fog's colour a point at `depth` takes, as the world's law.
fn fog_ramped(t: f32) -> f32 {
    if frame.fog.w < 0.5 {
        return t;
    }
    let x = 1.0 - t;
    if frame.fog.w < 1.5 {
        return 1.0 - x * x * (3.0 - 2.0 * x);
    }
    return 1.0 - x * (2.0 - x);
}

fn fog_share(depth: f32) -> f32 {
    if frame.fog.z < 0.5 {
        return 0.0;
    }
    var t = 1.0;
    if frame.fog.x > 0.0 {
        t = fog_ramped(clamp(1.0 - min(depth / frame.fog.x, 1.0), 0.0, 1.0));
    }
    return clamp(1.0 - t * frame.fog.y, 0.0, 1.0);
}

@fragment
fn fs_main(in: Surface) -> @location(0) vec4<f32> {
    let depth = in.depths.x;
    if depth <= 0.0 {
        discard;
    }
    let seconds = frame.sun_colour.w;
    // The ripples, in the course's own coordinates: two octaves riding
    // downstream at different paces, across one another a little.
    let drift = vec2<f32>(seconds * FLOW_SPEED * length(in.tangent), 0.0);
    let a = noise((in.flow - drift) / RIPPLE_A, 1u);
    let b = noise((in.flow - drift * 1.6 + vec2<f32>(0.0, seconds * 0.15)) / RIPPLE_B, 2u);
    // Each octave's gradient in its own lattice's units (at most 1.5).
    let slope = a.yz * 0.7 + b.yz * 0.3;
    // Along and across the course to world x and z.
    let along = normalize(vec3<f32>(in.tangent.x, 0.0, in.tangent.y));
    let side = vec3<f32>(-along.z, 0.0, along.x);
    var n = normalize(vec3<f32>(0.0, 1.0, 0.0) - TILT * (slope.x * along + slope.y * side));
    // What disturbs it (ADR 0218): the marks' slope tilts it further.
    var marks = vec4<f32>(0.0);
    if frame.mark_count.x > 0.5 {
        marks = marks_at(in.about_eye.xz);
        n = normalize(vec3<f32>(0.0, 1.0, 0.0) - TILT * (slope.x * along + slope.y * side) - vec3<f32>(marks.x, 0.0, marks.y));
    }
    let view = normalize(-in.about_eye);
    let facing = clamp(dot(n, view), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    // The sky it reflects: the horizon's colour low, the zenith's high.
    let r = reflect(-view, n);
    let sky = mix(frame.horizon.rgb, frame.zenith.rgb, clamp(sqrt(max(r.y, 0.0)) * 1.2, 0.0, 1.0));
    // The body, lit by the ambient and the sun from above.
    var light = frame.ambient.rgb;
    var glint = vec3<f32>(0.0);
    if frame.sun.w > 0.5 {
        let to_sun = -frame.sun.xyz;
        light += frame.sun_colour.rgb * max(to_sun.y, 0.0) * 0.6;
        glint = frame.sun_colour.rgb * pow(max(dot(r, to_sun), 0.0), GLINT_POWER) * GLINT;
    }
    let deep = clamp(depth / DEEP, 0.0, 1.0);
    let body = mix(SHALLOW, DEEP_BODY, deep) * light;
    var colour = mix(body, sky, fresnel) + glint;
    let cover = mix(SHALLOW_COVER, DEEP_COVER, deep);
    var alpha = clamp(depth / SHORE, 0.0, 1.0) * mix(cover, 1.0, fresnel);
    if frame.mark_count.x > 0.5 {
        // The marks' crests take a little of the sky, their troughs lose it;
        // their foam is white in the scene's light, and covers the water.
        colour += sky * clamp(marks.w * CREST_LIGHT, -0.12, 0.25);
        let foam = clamp(marks.z, 0.0, 1.0);
        colour = mix(colour, FOAM * min(light * 1.35 + vec3<f32>(0.12), vec3<f32>(1.0)), foam);
        alpha = mix(alpha, clamp(depth / SHORE, 0.0, 1.0), foam * 0.85);
    }
    // The depth fog, then the mist's layer of fog (ADR 0207), nearer the eye,
    // toward its own colour.
    colour = mix(colour, frame.fog_colour.rgb, fog_share(in.depths.y));
    let share = fog_layer_share(frame.fog_layer, in.about_eye);
    if share > 0.0 {
        colour = mix(colour, fog_layer_mist(frame.fog_layer, in.about_eye), share);
    }
    return vec4<f32>(colour * alpha, alpha);
}

// **The second look** (ADR 0218; the owner, 2026-11-24: "a better whole-new
// shader/effect"), the pipeline's fragment unless `MERCS_WATER_LOOK=1`. The
// same sheet and the same frame as `fs_main`:
//
// - **Waves**: three layers of a generated map of slopes (dozens of small
//   waves a tile, the longest a few metres, as a lake's or a river's are),
//   their tiles of lengths that share no factor, each turned and riding
//   its own way; standing up in gusts and lying smooth in the lanes
//   between. The map's coarser levels serve far water and water seen at a
//   glance, so it neither shimmers nor bands.
// - **The sky in it**: the horizon's colour low and the zenith's high as
//   before, with the sky's own clouds, stars and disc. The sun's (or the
//   moon's) light is glitter: the surface is rough enough that each wave
//   the pixel sees mirrors it as a point, as the first look's did; and
//   what the map's levels have averaged away widens the lobe, so far water
//   carries a sheen in place of points.
// - **The body**: light is absorbed along its path through the water, so a
//   shallow shows its bed and deep water is dark; what the water scatters
//   back is green in the shallows and blue-black in the deep, brighter on a
//   wave's face turned to the sun.
// - **The shore**: a line of foam where the water thins to nothing, lapping.
// - The marks (rings, wakes, churn) as in `fs_main`.
const SCATTER_SHALLOW: vec3<f32> = vec3<f32>(0.10, 0.25, 0.21);
const SCATTER_DEEP: vec3<f32> = vec3<f32>(0.010, 0.050, 0.070);
// How fast light dies in the water, a metre; and the depth over which the
// scattered colour turns from the shallows' to the deep's.
const ABSORB: f32 = 1.25;
const TURN: f32 = 1.6;
// **The slope map** (`water.rs`, `slope_map`): a tiling field of small
// waves, dozens of them, made once. rg: its slope along u and v, as
// (value - 0.5) * SLOPE_SPAN; b: the mean of the slope's square over the
// texel, as value * MOMENT_SPAN, so a coarser level still knows how rough
// the water it averaged was; a: its height, 0.5 the mean.
@group(0) @binding(1) var slopes: texture_2d<f32>;
@group(0) @binding(2) var slopes_sampler: sampler;
const SLOPE_SPAN: f32 = 0.8;
const MOMENT_SPAN: f32 = 0.16;
// The narrowest the glitter's lobe is, as a slope's variance: the first
// look's glint (`pow(.., 180)`) in these terms.
const LOBE_FLOOR: f32 = 0.0014;
// How bright a light's glitter is against the light itself.
const GLITTER: f32 = 0.55;

// **One layer of the slope map** at `p` (the course's coordinates, metres):
// its tile `tile` metres long, turned about the flow by `turn` (cosine and
// sine) and slid `shift` metres in its own frame. xy: its slope along and
// across the course; z: the slope variance its level has averaged away;
// w: its height about its mean.
fn slope_layer(p: vec2<f32>, tile: f32, turn: vec2<f32>, shift: vec2<f32>) -> vec4<f32> {
    let q = vec2<f32>(turn.x * p.x + turn.y * p.y, -turn.y * p.x + turn.x * p.y);
    let texel = textureSample(slopes, slopes_sampler, (q - shift) / tile);
    let s = (texel.rg - vec2<f32>(0.5)) * SLOPE_SPAN;
    let lost = max(texel.b * MOMENT_SPAN - dot(s, s), 0.0);
    return vec4<f32>(turn.x * s.x - turn.y * s.y, turn.y * s.x + turn.x * s.y, lost, texel.a - 0.5);
}

// **A light's glitter on the water** (Cox and Munk's facets): the share of
// the surface's facets tilted to mirror `to_light` to the eye, about the
// slope `tilt` (the surface's rise along world x and z) with the variance
// `spread`: narrow where the pixel sees the waves, so each is a point of
// light; wide where they are too small to see, so the far water carries a
// long sheen.
fn glitter(tilt: vec2<f32>, spread: f32, view: vec3<f32>, to_light: vec3<f32>) -> f32 {
    let half = normalize(to_light + view);
    if half.y <= 0.02 {
        return 0.0;
    }
    let d = vec2<f32>(-half.x, -half.z) / half.y - tilt;
    let share = exp(-0.5 * dot(d, d) / spread) / (6.2831853 * spread);
    let facing = 0.02 + 0.98 * pow(1.0 - clamp(dot(view, half), 0.0, 1.0), 5.0);
    let up = half.y * half.y;
    return GLITTER * facing * share / (4.0 * up * up * max(view.y, 0.06));
}

// The night's stars in the way `r` (up the sky): points on a lattice over
// the dome, each its own brightness.
fn stars(r: vec3<f32>) -> f32 {
    let uv = r.xz / (r.y + 0.35) * 26.0;
    let cell = floor(uv);
    let i = vec2<i32>(cell);
    let h = lattice(i, 7u);
    if h < 0.86 {
        return 0.0;
    }
    let at = vec2<f32>(lattice(i, 8u), lattice(i, 9u)) * 0.7 + 0.15;
    let d = length(uv - cell - at);
    return (h - 0.86) / 0.14 * clamp(1.0 - d / 0.16, 0.0, 1.0);
}

@fragment
fn fs_second(in: Surface) -> @location(0) vec4<f32> {
    let seconds = frame.sun_colour.w;
    let pace = length(in.tangent);
    let drift = FLOW_SPEED * pace;
    // Three layers of the slope map, their tiles 19 m, 11.7 m and 4.5 m
    // long (no two share a factor), each turned its own way about the flow
    // and riding it at its own pace over water that itself drifts
    // downstream.
    let broad = slope_layer(in.flow, 19.0, vec2<f32>(1.0, 0.0), seconds * vec2<f32>(0.75 + drift, 0.0));
    let middle = slope_layer(
        in.flow,
        11.74,
        vec2<f32>(0.9205, 0.3907),
        seconds * vec2<f32>(0.6 + 0.9205 * drift, -0.3907 * drift),
    );
    let fine = slope_layer(
        in.flow,
        4.485,
        vec2<f32>(0.7547, -0.6561),
        seconds * vec2<f32>(0.36 + 0.7547 * drift, 0.6561 * drift),
    );
    let depth = in.depths.x;
    if depth <= 0.0 {
        discard;
    }
    // Gusts: patches some thirty metres across where the small waves stand
    // up, and lanes between them where the water lies nearly smooth.
    let gust = mix(0.35, 1.2, smoothstep(0.3, 0.72, noise(in.flow / 31.0 + vec2<f32>(seconds * 0.04, seconds * 0.015), 11u).x));
    let strength = frame.look.x;
    let slope = (broad.xy + middle.xy * 0.8 * gust + fine.xy * 0.6 * gust) * strength;
    let height = (broad.w + middle.w * 0.6 * gust + fine.w * 0.3 * gust) * strength;
    // What the levels sampled have averaged away, for the glitter's lobe.
    var lost = (broad.z + middle.z * 0.64 * gust * gust + fine.z * 0.36 * gust * gust) * strength * strength;
    let along = normalize(vec3<f32>(in.tangent.x, 0.0, in.tangent.y));
    let side = vec3<f32>(-along.z, 0.0, along.x);
    var tilt = slope.x * along + slope.y * side;
    var marks = vec4<f32>(0.0);
    if frame.mark_count.x > 0.5 {
        marks = marks_at(in.about_eye.xz);
        tilt += vec3<f32>(marks.x, 0.0, marks.y);
    }
    // Waves thin out toward the shore, where the bed holds them.
    let shoal = clamp(depth / 0.6, 0.25, 1.0);
    tilt *= shoal;
    lost *= shoal * shoal;
    let n = normalize(vec3<f32>(0.0, 1.0, 0.0) - tilt);
    let view = normalize(-in.about_eye);
    let facing = clamp(dot(n, view), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    // The sky it reflects; a way under the horizon is folded back up, as
    // rough water seen at a glance shows the sky and never the ground.
    var r = reflect(-view, n);
    r.y = 0.4 * abs(r.y) + 0.6 * max(r.y, 0.0);
    var sky = mix(frame.horizon.rgb, frame.zenith.rgb, clamp(sqrt(r.y) * 1.2, 0.0, 1.0));
    // The sky's clouds, where it has them: broad patches over the dome,
    // drifting, in the colour the sky draws them.
    if frame.cloud.w > 0.0 {
        let dome = r.xz / (r.y + 0.3);
        let patches = noise(dome * 1.1 + vec2<f32>(seconds * 0.004, 0.0), 12u).x;
        let small = noise(dome * 3.3 - vec2<f32>(0.0, seconds * 0.006), 13u).x;
        let field = patches * 0.7 + small * 0.3;
        let edge = 1.0 - frame.cloud.w;
        sky = mix(sky, frame.cloud.rgb, smoothstep(edge - 0.1, edge + 0.25, field) * 0.85);
    }
    var light = frame.ambient.rgb;
    var sheen = vec3<f32>(0.0);
    var lit_face = 0.0;
    let spread = LOBE_FLOOR + lost;
    let rise = vec2<f32>(tilt.x, tilt.z);
    if frame.sun.w > 0.5 {
        let to_sun = -frame.sun.xyz;
        let up = max(to_sun.y, 0.0);
        light += frame.sun_colour.rgb * up * 0.6;
        sheen = frame.sun_colour.rgb * glitter(rise, spread, view, to_sun) * frame.look.y;
        // A wave's face turned to the sun scatters more of it back.
        lit_face = clamp(dot(vec2<f32>(n.x, n.z), vec2<f32>(to_sun.x, to_sun.z)) * 3.0, 0.0, 1.0) * up;
    }
    // The sky's own disc where it has one (the sun's, or the moon's at
    // night): its light glitters down the waves in place of the scene's.
    if dot(frame.disc.xyz, frame.disc.xyz) > 0.25 {
        sheen = frame.disc_colour.rgb * glitter(rise, spread, view, frame.disc.xyz) * frame.look.y;
    }
    // The sky's stars, as many as it draws.
    if frame.disc.w > 0.0 {
        sky += vec3<f32>(0.85, 0.9, 1.0) * stars(r) * frame.disc.w * 1.4 * frame.look.y;
    }
    // The body: light dies along its path through the water, longer at a
    // glance than straight down.
    let path = depth * (1.0 + 1.6 * (1.0 - facing));
    let kept = exp(-ABSORB / max(frame.look.w, 0.05) * path);
    let turn = 1.0 - exp(-depth / TURN);
    let scatter = mix(SCATTER_SHALLOW, SCATTER_DEEP, turn) * light * (1.0 + 0.8 * lit_face)
        + sky * clamp(marks.w * CREST_LIGHT + height * 0.12, -0.1, 0.25);
    // Premultiplied over the bed: what the water scatters where the bed's
    // light is lost, and the sky by Fresnel's law over both; the glitter is
    // the light's own mirrored, and adds to them.
    var cover = 1.0 - kept * (1.0 - fresnel);
    var colour = scatter * (1.0 - kept) * (1.0 - fresnel) + sky * fresnel + sheen;
    cover = max(cover, clamp(max(sheen.r, max(sheen.g, sheen.b)), 0.0, 1.0));
    // The foam: the marks', and a line lapping along the shore.
    let grain = noise(in.flow / 0.9 + vec2<f32>(seconds * 0.2, seconds * 0.07), 10u);
    let lap = 0.5 + 0.5 * sin(seconds * 1.1 + grain.x * 9.0 + in.flow.x * 0.35);
    let reach = 0.10 + 0.16 * lap;
    let line = (1.0 - smoothstep(reach * 0.35, reach, depth)) * smoothstep(0.0, 0.03, depth);
    let foam = clamp(marks.z + line * (0.35 + 0.65 * grain.x) * frame.look.z, 0.0, 1.0);
    colour = mix(colour, FOAM * min(light * 1.35 + vec3<f32>(0.12), vec3<f32>(1.0)), foam);
    cover = mix(cover, 1.0, foam * 0.85);
    // The water thins to nothing at its edge.
    let edge = smoothstep(0.0, 0.05, depth);
    colour *= edge;
    cover *= edge;
    // The depth fog, then the mist's layer of fog (ADR 0207).
    colour = mix(colour, frame.fog_colour.rgb * cover, fog_share(in.depths.y));
    let share = fog_layer_share(frame.fog_layer, in.about_eye);
    if share > 0.0 {
        colour = mix(colour, fog_layer_mist(frame.fog_layer, in.about_eye) * cover, share);
    }
    return vec4<f32>(colour, cover);
}
