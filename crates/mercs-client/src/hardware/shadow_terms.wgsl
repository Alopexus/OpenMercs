// **Modern shadows' terms** (N18; `shadow_map.rs`, ADR 0045, *Modern
// shadows*): what a view's receivers read the frame's shadow map by, at the
// end of every world shader's frame block (`mercs_render::shadow::ShadowTerms`).
// Appended to every variant of those shaders; `shadow_receive.wgsl`, which
// reads them, only to the variants that draw shadows.

struct ShadowTerms {
    // Each cascade's view-projection about the view's eye, into the
    // device's depth (`mercs_render::shadow::device_clip`).
    cascades: array<mat4x4<f32>, 4>,
    // The world units one texel of each cascade spans.
    texel: vec4<f32>,
    // x: how many cascades (0: no shadows); y: the filter's radius in
    // texels; z, w: the distance from the eye the shadows start fading at
    // and are gone by.
    params: vec4<f32>,
    // xyz: the way the key light travels, world axes; w: 1 for the legacy
    // stand-in's `|n . l|` law.
    key: vec4<f32>,
    // rgb: the key's colour as the light law takes it; w: 1 when live.
    key_colour: vec4<f32>,
    // The rest of the fixed light, which a shadow leaves: the ambient, and
    // the fill's travel and colour (zero for none).
    ambient: vec4<f32>,
    fill: vec4<f32>,
    fill_colour: vec4<f32>,
    // **A blast's shadow cube** (`mercs_render::shadow::BlastShadow`): each
    // face's view-projection about the view's eye, into the device's depth,
    // drawn as tiles three across and two down of one layer; and the
    // blast's centre about the eye, `w` that layer plus one (0: none).
    blast: array<mat4x4<f32>, 6>,
    blast_centre: vec4<f32>,
    // The blast's light's colour now, and its reach.
    blast_light: vec4<f32>,
}
