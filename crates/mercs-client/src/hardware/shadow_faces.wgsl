// **The stage's faces cast into the shadow map** (N18; `shadow_map.rs`): the
// faces the device draws one submission at a time (the archive's actors, the
// vehicles among them), fanned on the CPU about the frame's eye and drawn
// here into a cascade's layer, depth alone.

struct Caster {
    // The cascade's view-projection about the frame's eye, into the device's
    // depth, column-major.
    clip: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return caster.clip * vec4<f32>(position, 1.0);
}
