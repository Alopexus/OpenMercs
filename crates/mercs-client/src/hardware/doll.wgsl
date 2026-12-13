// **The dash's 3D model** (the Enhanced HUD's E5): a Mech's archive faces
// in its sections' armour colours, lit, for the cockpit's side displays.
// See `doll.rs`.

struct Doll {
    // Model space to clip space; and the turn alone, for the normals.
    clip: mat4x4<f32>,
    turn: mat4x4<f32>,
    // 0..8 the sections ahead, 8..11 the torsos' backs, 11 a part tagged
    // none; sRGB, premultiplied.
    colours: array<vec4<f32>, 12>,
    // x: the left torso's edge, y: the right's, z: 1 to divide a centre
    // torso into its sides.
    split: vec4<f32>,
}

@group(0) @binding(0) var<uniform> doll: Doll;

// The light in view space, from the upper left and ahead.
const LIGHT: vec3<f32> = vec3<f32>(-0.42, 0.58, 0.70);

// `across` and `back` are the vertex's at rest (`DollVertex`), so a
// posed doll's colours stay on their sections as its torso turns.
struct In {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) section: u32,
    @location(3) across: f32,
    @location(4) back: u32,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) back: u32,
    @location(2) across: f32,
    @location(3) @interpolate(flat) section: u32,
}

@vertex
fn vs_doll(v: In) -> Out {
    var out: Out;
    out.clip = doll.clip * vec4<f32>(v.position, 1.0);
    out.normal = (doll.turn * vec4<f32>(v.normal, 0.0)).xyz;
    out.back = v.back;
    out.across = v.across;
    out.section = v.section;
    return out;
}

@fragment
fn fs_doll(in: Out) -> @location(0) vec4<f32> {
    var section = in.section;
    if section == 2u && doll.split.z > 0.5 {
        if in.across > doll.split.x {
            section = 1u;
        } else if in.across < doll.split.y {
            section = 3u;
        }
    }
    var colour = doll.colours[11];
    if section < 8u {
        colour = doll.colours[section];
        // A torso's back, by its rear armour: the Mech faces +z, at rest.
        if section >= 1u && section <= 3u && in.back == 1u {
            colour = doll.colours[8u + section - 1u];
        }
    }
    // A face seen from its back is lit as its front.
    var n = normalize(in.normal);
    if n.z < 0.0 {
        n = -n;
    }
    let lambert = max(dot(n, normalize(LIGHT)), 0.0);
    // Its edge brighter, as the silhouettes' lines over their fills.
    let rim = pow(1.0 - abs(n.z), 2.0);
    let k = min(0.22 + 0.30 * lambert + 0.60 * rim, 1.0);
    return vec4<f32>(colour.rgb * k, 1.0);
}
