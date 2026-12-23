// **A Mech's reactor going up, as a shockwave** (ADR 0289,
// `hardware/shockwave.rs`): a sphere growing from the blast's middle, seen
// on the screen, the scene inside a thin band at its edge pushed outwards
// from the middle. The band is the sphere's outline on the screen, where
// the scene lies at or behind its front, and where its shell meets the
// scene's own surfaces (the ground round the blast, a wall), found from the
// depth. Drawn over the current frame inside the rings' rectangle (a
// scissor), from a copy of that rectangle (`behind`); never on the
// cockpit's pixels (depth under `frame.y`), and never taking a cockpit
// pixel from where it moved to. Unmoved, a pixel is read at its own centre,
// its own value.

struct Ring {
    // xy the middle, zw the radii across and up, in the scene's pixels.
    place: vec4<f32>,
    // x the depth of the ring's front; y the band's half width and z the
    // push at its strongest, both in pixels up the screen; w the band's
    // half width in world units.
    more: vec4<f32>,
    // xyz the sphere's middle about the eye, w its radius, world units.
    world: vec4<f32>,
}

struct Terms {
    rings: array<Ring, 4>,
    // The viewport's (x, y, depth) back to the eye's space.
    unproject: mat4x4<f32>,
    // The viewport: x, y, width, height in the scene's pixels.
    view: vec4<f32>,
    // x the rings' count; y the cockpit's depth slice.
    frame: vec4<f32>,
}

@group(0) @binding(0) var<uniform> terms: Terms;
@group(0) @binding(1) var behind: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var linear_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

// A smooth bump over a band, 1 at its middle and its edges at rest.
fn bump(across: f32) -> f32 {
    let inside = max(1.0 - across * across, 0.0);
    return inside * inside;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(behind));
    let here = textureLoad(depth, vec2<i32>(frag.xy), 0);
    var offset = vec2<f32>(0.0);
    // How far from the eye the blasts that move this pixel reach at all.
    var back = 0.0;
    if here >= terms.frame.y {
        // The scene's point about the eye, where a surface was drawn.
        let ndc = vec2<f32>(
            (frag.x - terms.view.x) / terms.view.z * 2.0 - 1.0,
            1.0 - (frag.y - terms.view.y) / terms.view.w * 2.0,
        );
        let h = terms.unproject * vec4<f32>(ndc, here, 1.0);
        let solid = here < 1.0 && abs(h.w) > 1e-20;
        let point = h.xyz / select(1.0, h.w, solid);
        let level = lying(frag.xy, point, solid);
        let count = min(u32(terms.frame.x), 4u);
        for (var i = 0u; i < count; i++) {
            let ring = terms.rings[i];
            // Across the screen in pixels up it, so the ring is round
            // whatever the projection's aspect.
            let squash = ring.place.w / max(ring.place.z, 1.0);
            let toward = (frag.xy - ring.place.xy) * vec2<f32>(squash, 1.0);
            let reach = length(toward);
            if reach <= 0.5 {
                continue;
            }
            var strength = 0.0;
            // The outline, where nothing nearer than its front stands.
            if here >= ring.more.x {
                strength = bump((reach - ring.place.w) / max(ring.more.y, 0.5));
            }
            // The shell where it meets a surface.
            if solid {
                let shell = (distance(point, ring.world.xyz) - ring.world.w) / max(ring.more.w, 1.0);
                strength = max(strength, bump(shell));
            }
            if strength > 0.0 {
                let ends = length(ring.world.xyz) + ring.world.w;
                back = max(back, ends);
                // Before the blast or in it, the ground ripples and what
                // stands on it does not: a Mech stretched as the ring passed.
                if solid && length(point) < ends {
                    strength *= level;
                }
            }
            // Read from nearer the middle: what is under the band is pushed
            // outwards.
            let way = toward / reach * vec2<f32>(1.0 / max(squash, 1e-3), 1.0);
            offset -= way * (ring.more.z * strength);
        }
    }
    return textureSampleLevel(behind, linear_sampler, reached(frag.xy, offset, here, back) / size, 0.0);
}

// How far a surface lies like ground, 0 upright to 1 lying, from the scene's
// points beside it. The sky lies.
fn lying(at: vec2<f32>, point: vec3<f32>, solid: bool) -> f32 {
    if !solid {
        return 1.0;
    }
    let across = scene_point(at + vec2<f32>(1.0, 0.0)) - point;
    let down = scene_point(at + vec2<f32>(0.0, 1.0)) - point;
    let n = cross(down, across);
    return smoothstep(0.6, 0.85, abs(n.y) / max(length(n), 1.0e-6));
}

// The scene's point at a pixel, about the eye.
fn scene_point(at: vec2<f32>) -> vec3<f32> {
    let held = clamp(at, vec2<f32>(0.0), vec2<f32>(textureDimensions(depth)) - vec2<f32>(1.0));
    let ndc = vec2<f32>(
        (held.x - terms.view.x) / terms.view.z * 2.0 - 1.0,
        1.0 - (held.y - terms.view.y) / terms.view.w * 2.0,
    );
    let h = terms.unproject * vec4<f32>(ndc, textureLoad(depth, vec2<i32>(held), 0), 1.0);
    return h.xyz / select(h.w, 1.0e-20, abs(h.w) < 1.0e-20);
}

// **Where a moved pixel reads from**: along its push, never across the outline
// of a thing that stands before the blast or in it. Read where the push ended,
// a pixel beside such a Mech took the Mech's colour, and the Mech's own took the
// sky's: its outline came out torn and doubled (the owner, 2026-12-23). The push
// is held to `EDGE_SHARE` of the way to the first such outline, so it comes to
// nothing at the outline and grows evenly from it: nothing crosses, nothing is
// drawn twice, and the scene beside the Mech only stretches. What stands wholly
// behind the blast (a ridge against the sky) moves together, as before.
fn reached(start: vec2<f32>, offset: vec2<f32>, here: f32, back: f32) -> vec2<f32> {
    let push = length(offset);
    if push < 0.25 {
        return start;
    }
    let most = vec2<f32>(textureDimensions(behind)) - vec2<f32>(1.0);
    // Looked for a little past the push's end, so its hold comes on before it.
    let span = 1.0 / EDGE_SHARE;
    var clear = 0.0;
    var last = eye_distance(start, here);
    var edge = span;
    for (var look = 1u; look <= LOOKS; look++) {
        let t = span * f32(look) / f32(LOOKS);
        let away = seen(clamp(start + offset * t, vec2<f32>(0.0), most));
        if outline(last, away, back) {
            // The outline's own place between the two looks.
            var low = clear;
            var high = t;
            for (var half = 0u; half < HALVINGS; half++) {
                let middle = 0.5 * (low + high);
                if outline(last, seen(clamp(start + offset * middle, vec2<f32>(0.0), most)), back) {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            edge = low;
            break;
        }
        clear = t;
        last = away;
    }
    return clamp(start + offset * min(edge * EDGE_SHARE, 1.0), vec2<f32>(0.0), most);
}

const EDGE_SHARE: f32 = 0.7;
const LOOKS: u32 = 8u;
const HALVINGS: u32 = 4u;
// The share of its distance, and the units, a surface may step between two
// looks and still be one surface.
const SURFACE_STEP: f32 = 0.06;
const SURFACE_UNITS: f32 = 60.0;

// Whether two places along a push are either side of an outline that holds it:
// a step in depth whose nearer side is not wholly behind the blast. The
// cockpit (a distance below nothing) always is.
fn outline(a: f32, b: f32, back: f32) -> bool {
    let near = min(a, b);
    return near < 0.0 || (near < back && abs(a - b) > SURFACE_STEP * near + SURFACE_UNITS);
}

// How far from the eye the scene stands at a pixel; below nothing, the cockpit.
fn seen(at: vec2<f32>) -> f32 {
    let there = textureLoad(depth, vec2<i32>(at), 0);
    return select(eye_distance(at, there), -1.0, there < terms.frame.y);
}

// How far from the eye the scene stands at a pixel, world units.
fn eye_distance(at: vec2<f32>, depth_there: f32) -> f32 {
    if depth_there >= 1.0 {
        return 1.0e9;
    }
    let ndc = vec2<f32>(
        (at.x - terms.view.x) / terms.view.z * 2.0 - 1.0,
        1.0 - (at.y - terms.view.y) / terms.view.w * 2.0,
    );
    let h = terms.unproject * vec4<f32>(ndc, depth_there, 1.0);
    return length(h.xyz) / max(abs(h.w), 1.0e-20);
}
