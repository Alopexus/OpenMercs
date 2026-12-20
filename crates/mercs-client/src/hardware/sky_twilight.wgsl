
// **The twilight state** (ADR 0307; `sky_modern.rs`'s `twilight_shader`):
// stars fading toward a glowing horizon. Appended to the modern sky's
// shader, and three of its lines spliced to call it, only where a mission's
// record asks for the state (`twilight=<stars>,<glow>`), in a pipeline of
// its own: the day's and the night's skies draw with the shader they always
// had, and never compile this.
//
// What the Rust side has already taken by the sun's depth: `m.zenith.rgb`
// (from the record's fill toward the night's), `m.zenith.w` (the stars'
// strength) and `m.sun_colour.rgb` (the sun's light, fading as it sinks).
// Read here: `m.air.w`, the glow in multiples of the sun's colour, and
// `m.depth.w`, the sine of the height at which the glow falls to 1/e.

// **The horizon's glow on the sun's side**: a band hugging the horizon,
// widest straight toward the sun and gone straight away from it, in the
// sun's colour; and a broader, paler lightening of that side of the sky
// above it. Added to the sky under the clouds, and to the fog and the haze
// the horizon is drawn through, so the glow is not lost in them.
fn twilight_glow(d: vec3<f32>) -> vec3<f32> {
    let level = max(length(d.xz), 1.0e-4);
    let flat_sun = normalize(m.sun.xz + vec2<f32>(1.0e-6, 0.0));
    let side = 0.5 + 0.5 * dot(flat_sun, d.xz / level);
    let up = max(d.y, 0.0);
    let reach = max(m.depth.w, 1.0e-3);
    let band = side * side * side * exp(-up / reach);
    let broad = side * side * exp(-up / (reach * 4.0)) * 0.05;
    let warm = m.sun_colour.rgb;
    let pale = mix(warm, vec3<f32>(luma(warm)), 0.6);
    return (warm * band + pale * broad) * m.air.w;
}

// **The stars** at the strength the sun's depth leaves (`m.zenith.w`), the
// night's field: dimmed where the sky behind them is bright, over a brighter
// range than the night's (luma 0.01 to 0.08 against its 0.004 to 0.03), so
// they thin into the glow rather than vanish above it, and in the lowest
// fifteen degrees, where the horizon's haze stands.
fn twilight_stars(d: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    if m.zenith.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let dark = 1.0 - smoothstep(0.01, 0.08, luma(c));
    let high = smoothstep(0.0, 0.25, d.y);
    return vec3<f32>(star_field(d, 1.0) * dark * high * m.zenith.w);
}
