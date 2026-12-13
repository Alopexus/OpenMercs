// The shell's particles: the MechBay's welding sparks and the dust in its
// lamp beams (crate::shell_ambience). Additive, depth-tested and not writing
// depth, so their order does not matter and bloom makes the hot ones glow.
//
// Each particle is one camera-facing quad, six vertices from its instance. A
// particle with a velocity is a spark, a streak along the way it is going as
// long as it travels in `STREAK` seconds; one without is a mote, a soft dot.
struct Frame {
    camera: mat4x4<f32>,
    shadow: mat4x4<f32>,
    eye: vec4<f32>,
    direction: vec4<f32>,
    key: vec4<f32>,
    ambient: vec4<f32>,
    ambience: vec4<f32>,
};
@group(0) @binding(0) var<uniform> frame: Frame;

struct Particle {
    @location(0) position: vec3<f32>,
    @location(1) velocity: vec3<f32>,
    // Linear colour, already scaled by its brightness; and the width, metres.
    @location(2) colour: vec4<f32>,
};
struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec3<f32>,
    // Across the quad, -1 to 1 both ways.
    @location(1) corner: vec2<f32>,
    @location(2) @interpolate(flat) streak: u32,
};

const STREAK: f32 = 0.035;
// The least a mote is drawn across, as a fraction of its distance: about a
// pixel at 1080 lines, so every mote is a speck and a distant field of them
// still reads. A smaller one would fall between samples
// and vanish, so it is drawn this size and dimmed by the width it gained.
// Dimming by the area would conserve its light exactly, and left distant dust
// invisible; dust in a beam is seen as glints, so it keeps more.
const LEAST_ANGLE: f32 = 0.0009;

@vertex fn vertex(@builtin(vertex_index) i: u32, p: Particle) -> Varying {
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let c = corners[i];
    let view = normalize(p.position - frame.eye.xyz);
    var along: vec3<f32>;
    var across: vec3<f32>;
    var dim = 1.0;
    let travel = p.velocity * STREAK;
    let streak = dot(travel, travel) > 0.000001;
    if streak {
        along = travel * 0.5;
        let side = cross(travel, view);
        across = select(vec3(0.0, 0.0, 1.0), normalize(side), dot(side, side) > 0.0000001) * p.colour.a;
    } else {
        let right = normalize(cross(view, vec3(0.0, 0.0, 1.0)));
        let least = LEAST_ANGLE * length(p.position - frame.eye.xyz);
        let width = max(p.colour.a, least);
        dim = p.colour.a / width;
        along = cross(right, view) * width;
        across = right * width;
    }
    let world = p.position + along * c.y + across * c.x;
    var out: Varying;
    out.clip = frame.camera * vec4(world, 1.0);
    out.colour = p.colour.rgb * dim;
    out.corner = c;
    out.streak = u32(streak);
    return out;
}

@fragment fn fragment(v: Varying) -> @location(0) vec4<f32> {
    var fall: f32;
    if v.streak == 1u {
        // Hot along its length, soft across it and at its tail.
        fall = (1.0 - v.corner.x * v.corner.x) * smoothstep(-1.0, 0.2, v.corner.y);
    } else {
        let r = dot(v.corner, v.corner);
        fall = max(1.0 - r, 0.0);
        fall = fall * fall;
    }
    return vec4(v.colour * fall, 0.0);
}
