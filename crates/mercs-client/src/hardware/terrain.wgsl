// **A resident terrain's tiles** (stream F, F6; `terrain.rs`). A tile is a
// square of `SIDE`² heights held in a storage buffer at its slot; its index
// list, uploaded with it, names its cells' triangles by their place in that
// buffer, so a vertex is found from its index alone: the slot and the vertex
// `(i, j)` within it. The tile is placed from the frame's anchor by its draw
// record, in whole units, and the eye taken off it.

const SIDE: u32 = 17u;
const VERTICES: u32 = 289u;
const DEVICE_DEPTH_STEP: f32 = {{DEVICE_DEPTH_STEP}};

struct Frame {
    // The projection about the eye, into the viewport's depth range.
    clip: mat4x4<f32>,
    // xyz: the light's direction; w: the ambient term.
    authored: array<vec4<f32>, 5>,
    light: vec4<f32>,
    // x: the directional term; y: the depth offset in steps; z: 1 when the
    // pass is fogged; w: the contour interval, 0 for none.
    terms: vec4<f32>,
    // x: the fog's complete distance (<= 0: the byte's law); y: its scale;
    // z: its ramp (N11).
    fog: vec4<f32>,
    // rgb: the fog colour.
    fog_colour: vec4<f32>,
    // xyz: the eye less the anchor.
    eye: vec4<f32>,
}

struct Draw {
    // xyz: vertex (0, 0) less the anchor, whole units; w: the vertex spacing.
    origin: vec4<f32>,
    // rgb: the cells' colour; w: 1 when its cells are raised.
    colour: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> draws: array<Draw>;
@group(0) @binding(2) var<storage, read> heights: array<f32>;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    // Where the fragment stands about the eye, which the facet's normal is
    // taken across, and its view depth, which the fog reads.
    @location(0) at: vec3<f32>,
    @location(1) depth: f32,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    // The height above the floor's plane.
    @location(3) height: f32,
}

@vertex
fn vs_main(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> Varyings {
    let draw = draws[instance];
    let local = vertex % VERTICES;
    let i = local % SIDE;
    let j = local / SIDE;
    let spacing = draw.origin.w;
    // **The same point to the bit wherever two tiles share it**: its place
    // from the anchor is whole units, exact, and the eye comes off after.
    let from_anchor = draw.origin.xyz + vec3<f32>(f32(i) * spacing, heights[vertex], f32(j) * spacing);
    let at = from_anchor - frame.eye.xyz;
    var out: Varyings;
    out.clip = frame.clip * vec4<f32>(at, 1.0);
    out.at = at;
    out.depth = out.clip.w;
    out.colour = draw.colour;
    out.height = from_anchor.y;
    return out;
}

struct Output {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fs_main(in: Varyings) -> Output {
    // **Each triangle lit flat**, by its own plane, so the cells read as the
    // simulation's triangles; the light is the stage's flat term,
    // `ambient + (1 - ambient) |n . l| directional`.
    let normal = normalize(cross(dpdx(in.at), dpdy(in.at)));
    let ambient = frame.light.w;
    let lambert = abs(dot(normal, normalize(frame.light.xyz)));
    var fixed = vec3<f32>(ambient + (1.0 - ambient) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 { fixed = clamp(authored_fixed(normal, in.at, 1.0), vec3<f32>(0.0), vec3<f32>(1.0)); }
    var colour = in.colour.rgb * fixed;
    // **The contours**, on a raised cell: a line a pixel or so wide at every
    // multiple of the interval but the floor's own height.
    let level = in.height / max(frame.terms.w, 1.0e-6);
    let width = max(fwidth(level), 1.0e-6);
    let line = 1.0 - clamp(abs(fract(level - 0.5) - 0.5) / width, 0.0, 1.0);
    if frame.terms.w > 0.0 && in.colour.w > 0.5 && abs(round(level)) >= 1.0 {
        colour = colour * (1.0 - 0.5 * line);
    }
    // The device's fog, as the world's: per fragment from its own depth
    // where the law has a distance, else the byte's constant.
    if frame.terms.z > 0.5 {
        var fraction: f32;
        if frame.fog.x > 0.0 {
            var t = clamp(1.0 - min(in.depth / frame.fog.x, 1.0), 0.0, 1.0);
            // The Enhanced ramp (N11), as `terrain_ground.wgsl`'s.
            if frame.fog.z > 0.5 {
                let x = 1.0 - t;
                if frame.fog.z < 1.5 {
                    t = 1.0 - x * x * (3.0 - 2.0 * x);
                } else {
                    t = 1.0 - x * (2.0 - x);
                }
            }
            fraction = clamp(1.0 - t * frame.fog.y, 0.0, 1.0);
        } else {
            let byte = floor(clamp(frame.fog.y * 255.0, 0.0, 255.0));
            fraction = (255.0 - byte) / 255.0;
        }
        colour = mix(colour, frame.fog_colour.rgb, fraction);
    }
    // The floor's depth offset, as the world's `fs_offset` writes it.
    let gradient = max(abs(dpdx(in.clip.z)), abs(dpdy(in.clip.z)));
    var out: Output;
    out.colour = vec4<f32>(colour, 1.0);
    // Only ever pushed back (the steps are never below zero), which is what
    // lets the device test depth before shading where it can
    // (`@early_depth_test(greater_equal)`, `terrain::conservative`).
    out.depth = clamp(in.clip.z + max(frame.terms.y, 0.0) * (DEVICE_DEPTH_STEP + gradient), 0.0, 1.0);
    return out;
}

// RGB fixed lights from SKYGND.PAR, world axes with point positions about the eye.
fn authored_fixed(n: vec3<f32>, p: vec3<f32>, occlusion: f32) -> vec3<f32> {
    var sum = frame.authored[0].rgb * occlusion;
    for (var i = 0u; i < 2u; i++) {
        let source = frame.authored[1u + 2u*i];
        var direction = -source.xyz;
        if source.w > 0.5 {
            let delta = source.xyz - p;
            direction = delta / max(length(delta), 1.1920929e-7);
        }
        sum += frame.authored[2u + 2u*i].rgb * max(dot(n, direction), 0.0);
    }
    return sum;
}
fn authored_ground() -> vec3<f32> {
    var sum = frame.authored[0].rgb;
    for (var i = 0u; i < 2u; i++) {
        let source = frame.authored[1u + 2u*i];
        sum += frame.authored[2u + 2u*i].rgb * select(abs(source.y), 1.0, source.w > 0.5);
    }
    return clamp(sum, vec3<f32>(0.0), vec3<f32>(1.0));
}
