// **The water's marks, stamped** (ADR 0218, `water.rs`): what disturbs the
// water (the rings of a footfall, a wake and a splash, the churn round a
// wading Mech, the foam it leaves) drawn once a frame into a window about
// the eye, a quad a mark, their sum what the water's shader reads with one
// sample: rg the slope they add (metres a metre, along world x and z), b
// the foam they lay, a their height (metres). The window is cleared and
// drawn anew every frame from the marks' own ages, so it holds no state
// and a replay draws the same water.

// Half the window's side, metres (`water.rs`, `WINDOW_SIDE`).
const HALF: f32 = 128.0;

// A mark, two rows: its centre from the window's (world x and z, units),
// its age or the clock (seconds), its waves' height (metres) or a foam
// patch's cover; then a ring's wavelength or a churn's or a patch's radius
// (metres), a ring's speed (metres a second) or a churn's foam, a ring's or
// a patch's life (seconds), and its kind (0 a ring, 1 a churn, 2 a patch
// of foam).
struct Stamp {
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
}

struct Stamped {
    @builtin(position) clip: vec4<f32>,
    // Metres from the mark's centre.
    @location(0) d: vec2<f32>,
    @location(1) @interpolate(flat) a: vec4<f32>,
    @location(2) @interpolate(flat) b: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, stamp: Stamp) -> Stamped {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    // How far the mark reaches: a ring to a little past its front, a churn
    // to its radius, a patch of foam to the farthest its ragged edge goes.
    var reach = 0.0;
    if stamp.b.w > 1.5 {
        if stamp.a.z > 0.0 && stamp.a.z < stamp.b.z {
            reach = stamp.b.x * 1.3;
        }
    } else if stamp.b.w > 0.5 {
        reach = stamp.b.x;
    } else if stamp.a.z > 0.0 && stamp.a.z < stamp.b.z {
        reach = 2.0 * stamp.b.x + stamp.b.y * stamp.a.z;
    }
    let d = corners[index] * reach;
    let p = stamp.a.xy * 0.01 + d;
    var out: Stamped;
    // The window's u runs along world x and its v along world z.
    out.clip = vec4<f32>(p.x / HALF, -p.y / HALF, 0.0, 1.0);
    out.d = d;
    out.a = stamp.a;
    out.b = stamp.b;
    return out;
}

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn lattice(i: vec2<i32>, octave: u32) -> f32 {
    let h = pcg(bitcast<u32>(i.x) ^ pcg(bitcast<u32>(i.y) ^ pcg(octave)));
    return f32(h >> 8u) / 16777216.0;
}

// Value noise and its gradient, in lattice units (as `water.wgsl`'s).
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

// **One mark at `d` metres from its centre**: xy its slope, z its foam, w
// its height. A ring is a packet of waves whose front runs out from its
// centre at its speed: sharp ahead of the front, trailing off behind it
// over a width that grows with its age, fading over its life and as it
// spreads. A churn is the water stirred within a radius. A patch of foam
// spreads fast at first, is ragged at its edge and mottled from the first,
// and thins to flecks before it is gone.
@fragment
fn fs_main(in: Stamped) -> @location(0) vec4<f32> {
    let a = in.a;
    let b = in.b;
    let d = in.d;
    let r = length(d);
    if b.w > 1.5 {
        let age = a.z;
        let life = b.z;
        let left = 1.0 - age / life;
        let radius = b.x * (0.4 + 0.6 * sqrt(clamp(age / (0.3 * life), 0.0, 1.0)));
        let n = noise(d * 0.8 + vec2<f32>(age * 0.11, 0.0), 17u);
        let m = noise(d * 2.7 - vec2<f32>(0.0, age * 0.17), 18u);
        let g = noise(d * 7.5 + vec2<f32>(age * 0.07, age * 0.05), 19u);
        let field = n.x * 0.45 + m.x * 0.35 + g.x * 0.2;
        let rim = 1.0 - smoothstep(0.35, 1.0, r / (radius * (0.7 + 0.6 * n.x)));
        let thick = rim * (0.3 + 0.7 * left);
        let bar = mix(0.78, 0.22, thick);
        let foam = a.w * smoothstep(bar - 0.1, bar + 0.1, field) * min(thick * 3.0, 1.0) * min(age / 0.2, 1.0);
        let slope = (n.yz * 0.4 + m.yz * 0.6) * 0.14 * left * rim;
        return vec4<f32>(slope, foam, 0.0);
    }
    if b.w > 0.5 {
        let radius = b.x;
        if r >= radius {
            return vec4<f32>(0.0);
        }
        let share = 1.0 - r / radius;
        let fall = share * share * (3.0 - 2.0 * share);
        let n = noise(d * 1.9 + vec2<f32>(a.z * 2.3, -a.z * 1.7), 3u);
        let m = noise(d * 4.3 - vec2<f32>(a.z * 3.1, a.z * 2.9), 4u);
        return vec4<f32>(
            (n.yz * 0.6 + m.yz * 0.4) * a.w * fall * 6.0,
            b.y * fall * (0.35 + 0.65 * n.x * m.x * 2.0),
            a.w * fall * (n.x - 0.5),
        );
    }
    let age = a.z;
    let life = b.z;
    let wave = b.x;
    let front = 0.5 * wave + b.y * age;
    let u = r - front;
    let behind = wave * (1.5 + 1.2 * age);
    if u > 1.5 * wave || u < -2.5 * behind {
        return vec4<f32>(0.0);
    }
    var envelope = 0.0;
    if u > 0.0 {
        let x = u / (0.6 * wave);
        envelope = exp(-x * x);
    } else {
        let x = u / behind;
        envelope = exp(-x * x);
    }
    let left = 1.0 - age / life;
    let fade = left * left * min(age / 0.12, 1.0);
    let spread = 1.0 / sqrt(1.0 + r / wave);
    let size = a.w * fade * spread * envelope;
    let phase = 6.2831853 * u / wave;
    var slope = vec2<f32>(0.0);
    if r > 0.01 {
        slope = (d / r) * (-size * 6.2831853 / wave * sin(phase));
    }
    // Foam rides the young front's crests.
    return vec4<f32>(slope, size / wave * 9.0 * max(cos(phase), 0.0) * left, size * cos(phase));
}
