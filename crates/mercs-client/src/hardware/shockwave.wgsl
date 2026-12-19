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
    if here >= terms.frame.y {
        // The scene's point about the eye, where a surface was drawn.
        let ndc = vec2<f32>(
            (frag.x - terms.view.x) / terms.view.z * 2.0 - 1.0,
            1.0 - (frag.y - terms.view.y) / terms.view.w * 2.0,
        );
        let h = terms.unproject * vec4<f32>(ndc, here, 1.0);
        let solid = here < 1.0 && abs(h.w) > 1e-20;
        let point = h.xyz / select(1.0, h.w, solid);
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
            // Read from nearer the middle: what is under the band is pushed
            // outwards.
            let way = toward / reach * vec2<f32>(1.0 / max(squash, 1e-3), 1.0);
            offset -= way * (ring.more.z * strength);
        }
    }
    var at = frag.xy + offset;
    let moved = vec2<i32>(clamp(at, vec2<f32>(0.0), size - vec2<f32>(1.0)));
    if textureLoad(depth, moved, 0) < terms.frame.y {
        at = frag.xy;
    }
    return textureSampleLevel(behind, linear_sampler, at / size, 0.0);
}
