
// **The street lamps lighting what stands under them** (the city uplift,
// stage 4; `lamp_light.rs`): a handful of lamps apart from the frame's
// point lights, each shining down from its lens, full within about 60° of
// straight down and none past about 84°, falling off as `(1 - q)²` to its
// reach, on the side facing it. The pass's `Frame` names them `lamps`.

const LAMPS_MOST: u32 = 16u;

struct LampTerms {
    // x: how many lamps.
    count: vec4<f32>,
    // Two rows a lamp: its lens about the eye and its reach; its colour,
    // already faded, and a spare lane.
    lights: array<vec4<f32>, 32>,
}

fn lamp_light(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = min(u32(frame.lamps.count.x), LAMPS_MOST);
    for (var i = 0u; i < count; i += 1u) {
        let place = frame.lamps.lights[i * 2u];
        let d = place.xyz - p;
        let q = dot(d, d) / (place.w * place.w);
        if q >= 1.0 {
            continue;
        }
        let reach = sqrt(dot(d, d));
        if reach <= 0.0001 {
            continue;
        }
        let k = 1.0 - q;
        let down = smoothstep(0.1, 0.5, d.y / reach);
        sum += frame.lamps.lights[i * 2u + 1u].rgb * (k * k * down * max(dot(n, d) / reach, 0.0));
    }
    return sum;
}

// **[`lamp_light`] over the lamps `marked` alone** (ADR 0147, the props'
// copies, `light_cull.rs`): bit `i` for lamp `i`, every lamp whose reach
// meets the copy marked, in the same order, so the sum is the same.
fn lamp_light_marked(n: vec3<f32>, p: vec3<f32>, marked: u32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = min(u32(frame.lamps.count.x), LAMPS_MOST);
    var left = marked & ((1u << count) - 1u);
    while left != 0u {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let place = frame.lamps.lights[i * 2u];
        let d = place.xyz - p;
        let q = dot(d, d) / (place.w * place.w);
        if q >= 1.0 {
            continue;
        }
        let reach = sqrt(dot(d, d));
        if reach <= 0.0001 {
            continue;
        }
        let k = 1.0 - q;
        let down = smoothstep(0.1, 0.5, d.y / reach);
        sum += frame.lamps.lights[i * 2u + 1u].rgb * (k * k * down * max(dot(n, d) / reach, 0.0));
    }
    return sum;
}
