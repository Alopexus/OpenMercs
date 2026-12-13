// The title's live backdrop (crate::title_scene): a sky drawn here, the
// owner's painted planes over it, smoke between them, and sprites for the
// embers, ash, tatters, gunfire and lightning.
//
// Everything is in the frame's own pixels, 1672 by 941 with y down, until the
// vertex stage: a depth's travel is added there and the view maps the frame
// to the screen. Colours are the picture's own, gamma-encoded as the frame
// texture holds them, and composited premultiplied, as the still was made.

struct Globals {
    // Screen pixels per frame pixel; where the frame's top left falls; time.
    view: vec4<f32>,
    // Screen size; the effects' strength as they arrive; the storm's flash.
    screen: vec4<f32>,
    // The lightning in the cloud: where, how bright, how far it reaches.
    strike: vec4<f32>,
    // The still's opacity while it fades.
    still: vec4<f32>,
    // Each depth's travel, frame pixels.
    offsets: array<vec4<f32>, 8>,
    // Each plane's rectangle in the frame, and its depth and kind.
    planes: array<vec4<f32>, 8>,
    plane_info: array<vec4<f32>, 8>,
};
@group(0) @binding(0) var<uniform> g: Globals;
// The sky's light map (crate::title_scene::SKY_LIGHT): where the smoke is
// dark and the cloud red, and nothing finer.
@group(0) @binding(1) var sky_light: texture_2d<f32>;
@group(0) @binding(2) var sky_sampler: sampler;
@group(1) @binding(0) var plane_texture: texture_2d<f32>;
@group(1) @binding(1) var plane_sampler: sampler;

const SUN: vec2<f32> = vec2<f32>(1443.0, 641.0);

fn clip_of(p: vec2<f32>) -> vec4<f32> {
    let s = g.view.yz + p * g.view.x;
    return vec4<f32>(s.x / g.screen.x * 2.0 - 1.0, 1.0 - s.y / g.screen.y * 2.0, 0.0, 1.0);
}

// The frame point under a screen pixel, at depth `slot`.
fn frame_of(pixel: vec2<f32>, slot: u32) -> vec2<f32> {
    return (pixel - g.view.yz) / g.view.x - g.offsets[slot].xy;
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    // Quintic, so the lattice leaves no line where the cells meet.
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < octaves; i++) {
        value += amplitude * noise(q);
        q = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * q * 2.03 + vec2<f32>(17.1, 9.2);
        amplitude *= 0.5;
    }
    return value;
}

// ---------------------------------------------------------------------------
// The sky.

struct Fullscreen {
    @builtin(position) clip: vec4<f32>,
};

@vertex fn fullscreen(@builtin(vertex_index) i: u32) -> Fullscreen {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Fullscreen;
    out.clip = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

@fragment fn sky(v: Fullscreen) -> @location(0) vec4<f32> {
    let t = g.view.w;
    let p = frame_of(v.clip.xy, 0u);

    // The light map read through rolling, rising smoke: the dark mass's
    // edge billows and climbs, and the red field churns, while the picture's
    // composition stays where it was painted.
    let q = p / 170.0;
    let roll = vec2<f32>(
        fbm(q * 0.8 + vec2<f32>(t * 0.020, t * 0.060), 4),
        fbm(q * 0.8 + vec2<f32>(3.7, 1.9 + t * 0.055), 4),
    ) - 0.5;
    let warp = roll * vec2<f32>(150.0, 90.0);
    let light = textureSample(sky_light, sky_sampler, (p + warp + vec2<f32>(167.0, 94.0)) / vec2<f32>(2006.0, 1129.0)).r;

    // The cloud: broad billows, fine wisps over them, drifting downwind
    // (left) and rising, each at its own pace.
    let broad = fbm(p / 150.0 + roll * 1.6 + vec2<f32>(t * 0.030, t * 0.012), 6);
    let fine = fbm(p / 42.0 + roll * 3.0 + vec2<f32>(t * 0.070, t * 0.030), 4);
    let detail = (broad - 0.5) * 1.25 + (fine - 0.5) * 0.55;
    var red = light * (1.0 + detail);
    // Bright wisps where the billows crest.
    let crest = smoothstep(0.6, 0.8, broad + (fine - 0.5) * 0.35);
    red += 0.16 * crest * light;
    // The dark mass is smoke, not a void: maroon folds in the black.
    let dark = 1.0 - smoothstep(0.04, 0.3, light);
    red += (0.006 + 0.03 * fine * broad) * dark;
    var colour = vec3<f32>(red, red * 0.062 + crest * light * 0.05, red * 0.058);

    // The sun, low over the right city, and the light round it.
    let d = distance(p, SUN);
    colour += vec3<f32>(0.55, 0.16, 0.06) * exp(-d / 55.0) * (0.85 + 0.15 * sin(t * 0.7));
    colour += vec3<f32>(0.18, 0.04, 0.02) * exp(-d / 240.0);
    let disc = 1.0 - smoothstep(22.0, 26.0, d);
    let mottled = 0.86 + 0.14 * fbm(p / 8.0 + vec2<f32>(t * 0.1, 0.0), 2);
    let limb = mix(vec3<f32>(1.0, 0.93, 0.72), vec3<f32>(1.0, 0.62, 0.3), smoothstep(6.0, 25.0, d));
    colour = mix(colour, limb * mottled, disc);

    // Lightning in the cloud: the thick of it lights most.
    let away = distance(p, g.strike.xy);
    let lit = g.strike.z * exp(-(away * away) / (g.strike.w * g.strike.w));
    colour += vec3<f32>(1.0, 0.72, 0.78) * lit * (0.15 + 0.9 * broad * broad) * (0.35 + 0.65 * (1.0 - dark));

    return vec4<f32>(colour, 1.0);
}

// ---------------------------------------------------------------------------
// The planes.

struct PlaneOut {
    @builtin(position) clip: vec4<f32>,
    // The point in the frame at rest, for the flag's wave.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) plane: u32,
};

fn corner_of(i: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    return corners[i];
}

@vertex fn plane_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) plane: u32) -> PlaneOut {
    let rect = g.planes[plane];
    let slot = u32(g.plane_info[plane].x);
    let at = rect.xy + corner_of(i) * rect.zw;
    var out: PlaneOut;
    out.clip = clip_of(at + g.offsets[slot].xy);
    out.at = at;
    out.plane = plane;
    return out;
}

@fragment fn plane_fragment(v: PlaneOut) -> @location(0) vec4<f32> {
    let rect = g.planes[v.plane];
    let kind = u32(g.plane_info[v.plane].y);
    let t = g.view.w;
    var at = v.at;
    if kind == 1u {
        // The flag: still at the pole, rippling more the further out.
        let out = max(1606.0 + (at.y - 435.0) * 0.107 - at.x, 0.0);
        let reach = pow(clamp(out / 90.0, 0.0, 1.0), 1.3);
        let wave = sin(out * 0.075 - t * 5.2 + at.y * 0.012) * 4.0
            + sin(out * 0.19 - t * 8.7 + at.y * 0.05) * 1.6;
        at += vec2<f32>(sin(out * 0.05 - t * 4.1) * 2.0 * reach, wave * reach);
    }
    var colour = textureSample(plane_texture, plane_sampler, (at - rect.xy) / rect.zw);
    if kind == 2u {
        return colour * g.still.x;
    }
    // A stroke of lightning lifts every silhouette a touch.
    colour = vec4<f32>(colour.rgb + vec3<f32>(0.05, 0.03, 0.04) * g.screen.w * colour.a, colour.a);
    return colour;
}

// ---------------------------------------------------------------------------
// The smoke between the planes.

struct SmokeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
};

// Each smoke layer's rectangle in the frame and its depth.
fn smoke_rect(layer: u32) -> vec4<f32> {
    switch layer {
        case 0u: { return vec4<f32>(560.0, 240.0, 1180.0, 600.0); }
        case 1u: { return vec4<f32>(360.0, 560.0, 1180.0, 420.0); }
        case 2u: { return vec4<f32>(480.0, 560.0, 1300.0, 460.0); }
        default: { return vec4<f32>(-120.0, 480.0, 1920.0, 540.0); }
    }
}

fn smoke_slot(layer: u32) -> u32 {
    switch layer {
        case 0u: { return 1u; }
        case 1u: { return 2u; }
        case 2u: { return 4u; }
        default: { return 6u; }
    }
}

@vertex fn smoke_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) layer: u32) -> SmokeOut {
    let rect = smoke_rect(layer);
    let at = rect.xy + corner_of(i) * rect.zw;
    var out: SmokeOut;
    out.clip = clip_of(at + g.offsets[smoke_slot(layer)].xy);
    out.at = at;
    out.layer = layer;
    return out;
}

// A column of smoke from `base`, leaning downwind (left) as it climbs and
// widening, its texture carried upward at `rise` pixels a second.
fn plume(p: vec2<f32>, base: vec2<f32>, width: f32, tall: f32, rise: f32, seed: f32, t: f32) -> vec2<f32> {
    let h = base.y - p.y;
    let up = max(h, 0.0);
    let centre = base.x - pow(up, 1.3) * 0.09 * (1.0 + 0.25 * sin(t * 0.21 + seed));
    let w = width + up * 0.42;
    let dx = (p.x - centre) / w;
    let q = vec2<f32>(p.x * 0.011 + t * 0.06 + seed, (p.y + t * rise) * 0.011);
    let warp = fbm(q * 0.6 + vec2<f32>(seed, t * 0.02), 3);
    let n = fbm(q + warp * 1.4, 5);
    let shape = exp(-dx * dx * 2.2) * smoothstep(-24.0, 20.0, h) * (1.0 - smoothstep(tall * 0.45, tall, up));
    let density = clamp((n - 0.30 + shape * 0.5) * shape * 1.9, 0.0, 1.0);
    // How hot it still is: the base, lit by the fire under it.
    return vec2<f32>(density, exp(-up / 55.0));
}

// A bank of smoke lying along the ground, drifting downwind.
fn bank(p: vec2<f32>, top: f32, bottom: f32, speed: f32, scale: f32, t: f32) -> f32 {
    let q = vec2<f32>(p.x / scale + t * speed, p.y / (scale * 0.55) + t * 0.02);
    let n = fbm(q + fbm(q * 0.5 + vec2<f32>(t * 0.03, 2.0), 3), 5);
    let band = smoothstep(top, top + (bottom - top) * 0.45, p.y) * (1.0 - smoothstep(bottom - 30.0, bottom, p.y));
    return clamp((n - 0.42) * 2.6, 0.0, 1.0) * band;
}

@fragment fn smoke_fragment(v: SmokeOut) -> @location(0) vec4<f32> {
    let t = g.view.w;
    let p = v.at;
    let rect = smoke_rect(v.layer);
    // Softened at the rectangle's edges so none of them shows.
    let inside = min(min(p.x - rect.x, rect.x + rect.z - p.x), min(p.y - rect.y, rect.y + rect.w - p.y));
    let edge = smoothstep(0.0, 70.0, inside);
    var density = 0.0;
    var heat = 0.0;
    var dark = vec3<f32>(0.06, 0.022, 0.018);
    var light = vec3<f32>(0.42, 0.07, 0.05);
    var opacity = 0.8;
    switch v.layer {
        case 0u: {
            // Far: columns from the burning city to the right and between
            // the Mech's legs, thin with distance.
            var bases = array<vec4<f32>, 4>(
                vec4<f32>(1625.0, 712.0, 18.0, 420.0),
                vec4<f32>(1300.0, 735.0, 14.0, 380.0),
                vec4<f32>(1090.0, 780.0, 16.0, 420.0),
                vec4<f32>(700.0, 790.0, 20.0, 470.0),
            );
            for (var i = 0; i < 4; i++) {
                let b = bases[i];
                let s = plume(p, b.xy, b.z, b.w, 26.0, f32(i) * 7.3, t);
                density = max(density, s.x);
                heat = max(heat, s.y * s.x);
            }
            opacity = 0.55;
            dark = vec3<f32>(0.16, 0.03, 0.025);
            light = vec3<f32>(0.55, 0.10, 0.07);
        }
        case 1u: {
            // The valley: haze lying where the distant Mechs walk.
            density = bank(p, 620.0, 960.0, 0.05, 210.0, t) * 0.8;
            let s = plume(p, vec2<f32>(930.0, 830.0), 22.0, 360.0, 30.0, 3.1, t);
            density = max(density, s.x);
            heat = s.y * s.x;
            opacity = 0.5;
            dark = vec3<f32>(0.14, 0.03, 0.025);
            light = vec3<f32>(0.5, 0.09, 0.06);
        }
        case 2u: {
            // About the Mech's feet: smoke rolling off the rubble.
            density = bank(p, 700.0, 1010.0, 0.07, 160.0, t);
            var bases = array<vec4<f32>, 2>(
                vec4<f32>(1500.0, 835.0, 22.0, 170.0),
                vec4<f32>(980.0, 900.0, 26.0, 340.0),
            );
            for (var i = 0; i < 2; i++) {
                let b = bases[i];
                let s = plume(p, b.xy, b.z, b.w, 34.0, 11.0 + f32(i) * 5.0, t);
                density = max(density, s.x);
                heat = max(heat, s.y * s.x);
            }
            opacity = 0.62;
        }
        default: {
            // Near: a few thin wisps passing low.
            density = bank(p, 620.0, 1030.0, 0.11, 300.0, t) * 0.55;
            opacity = 0.32;
            dark = vec3<f32>(0.12, 0.03, 0.025);
        }
    }
    // Lit from above by the red sky where it thins, and from below by fire.
    let lit = 1.0 - smoothstep(0.1, 0.8, density);
    var colour = mix(dark, light, lit * 0.8);
    colour += vec3<f32>(0.9, 0.32, 0.08) * heat * 0.9;
    colour += vec3<f32>(0.3, 0.2, 0.22) * g.screen.w * 0.1;
    let alpha = density * opacity * edge * g.screen.z;
    return vec4<f32>(colour * alpha, alpha);
}

// ---------------------------------------------------------------------------
// The sprites.

struct Sprite {
    @location(0) at_size: vec4<f32>,
    @location(1) colour: vec4<f32>,
    // Angle, shape, depth, unused.
    @location(2) info: vec4<f32>,
    @location(3) extra: vec4<f32>,
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) extra: vec4<f32>,
    @location(3) @interpolate(flat) shape: u32,
    @location(4) dim: f32,
};

@vertex fn sprite_vertex(@builtin(vertex_index) i: u32, s: Sprite) -> SpriteOut {
    let shape = u32(s.info.y);
    let corner = corner_of(i) * 2.0 - 1.0;
    var half = s.at_size.zw * 0.5;
    // A light's quad holds its halo as well as its core.
    if shape == 0u && s.extra.y < 0.5 {
        half *= 3.0;
    }
    if shape == 1u {
        half.y *= 3.0;
    }
    // Never thinner than about a pixel and a half on screen: a smaller
    // sprite is drawn that size and dimmed by what it gained, as the
    // MechBay's motes are.
    let least = 1.5 / g.view.x;
    let grown = max(half, vec2<f32>(least));
    let dim = (half.x * half.y) / (grown.x * grown.y);
    let a = s.info.x;
    let along = vec2<f32>(cos(a), sin(a));
    let across = vec2<f32>(-along.y, along.x);
    let p = s.at_size.xy + along * corner.x * grown.x + across * corner.y * grown.y;
    var out: SpriteOut;
    out.clip = clip_of(p + g.offsets[u32(s.info.z)].xy);
    out.corner = corner;
    out.colour = s.colour;
    out.extra = s.extra;
    out.shape = shape;
    out.dim = dim;
    return out;
}

@fragment fn sprite_fragment(v: SpriteOut) -> @location(0) vec4<f32> {
    let c = v.corner;
    let r2 = dot(c, c);
    let strength = v.colour.a * v.dim;
    switch v.shape {
        case 0u: {
            if v.extra.y > 0.5 {
                // A broad light: a flash, a fire's glow.
                let f = pow(max(1.0 - r2, 0.0), 2.0);
                return vec4<f32>(v.colour.rgb * f * strength, 0.0);
            }
            // An ember: a hot core in a faint halo, the quad three cores
            // across.
            let core = exp(-r2 * 9.0 * 2.2);
            let halo = exp(-r2 * 9.0 * 0.35) * 0.22;
            let hot = mix(v.colour.rgb, vec3<f32>(1.0, 0.92, 0.7), core * 0.6);
            return vec4<f32>(hot * (core + halo) * strength, 0.0);
        }
        case 1u: {
            // A streak: soft across, and for a tracer bright at its head
            // and fading to its tail.
            let across = exp(-c.y * c.y * 9.0 * 3.0) + exp(-c.y * c.y * 9.0 * 0.5) * 0.25;
            var along = 1.0 - smoothstep(0.8, 1.0, abs(c.x));
            if v.extra.y < 0.5 {
                along = smoothstep(-1.0, 0.4, c.x) * (1.0 - smoothstep(0.85, 1.0, c.x));
            }
            let hot = mix(v.colour.rgb, vec3<f32>(1.0, 0.95, 0.85), exp(-c.y * c.y * 9.0 * 4.0) * 0.5);
            return vec4<f32>(hot * across * along * strength, 0.0);
        }
        case 2u: {
            // A flake of ash, ragged at its edge.
            let angle = atan2(c.y, c.x);
            let seed = v.extra.x * 40.0;
            let edge = 0.72 + 0.2 * sin(angle * 3.0 + seed) * sin(angle * 5.0 + seed * 0.7);
            let f = 1.0 - smoothstep(edge - 0.25, edge, sqrt(r2));
            let a = f * strength;
            if v.extra.y > 0.5 {
                // Still glowing: it gives light as well as hiding it.
                return vec4<f32>(v.colour.rgb * a * 1.4, a * 0.4);
            }
            return vec4<f32>(v.colour.rgb * a, a);
        }
        default: {
            // A strip of burning cloth, torn from a flag or a tarpaulin: long
            // along the quad, rippling, ragged at its sides and its tail,
            // and burning away from its head, where the fire glows along
            // the burn and licks past it.
            let t = v.extra.z;
            let seed = v.extra.x * 97.0;
            let burnt = v.extra.y;
            let x = c.x * 1.15;
            let y = c.y * 1.25 - sin(x * 3.0 + t * 9.0 + seed) * 0.16;
            let half = 0.62 + 0.14 * noise(vec2<f32>(x * 2.5 + seed, 1.0)) - 0.2 * noise(vec2<f32>(x * 11.0 + seed, 5.0));
            let across = abs(y) - half;
            let tail = -0.9 + 0.22 * noise(vec2<f32>(y * 5.0 + seed, 2.0));
            let front = 0.62 - burnt * 1.1 + 0.28 * (noise(vec2<f32>(y * 3.5 + seed, t * 0.7)) - 0.5);
            let along = x - front;
            let aa = max(fwidth(x), fwidth(y)) * 1.5;
            let cloth_mask = (1.0 - smoothstep(-aa, aa, across))
                * (1.0 - smoothstep(-aa, aa, along))
                * smoothstep(-aa, aa, x - tail);
            let flicker = 0.7 + 0.3 * sin(t * 19.0 + y * 6.0 + seed) * sin(t * 11.0 + seed);
            // The glowing band behind the burn line, and the flame beyond it.
            let band = (1.0 - smoothstep(0.0, 0.32, -along)) * cloth_mask;
            let flame = exp(-max(along, 0.0) * 5.0) * (1.0 - smoothstep(-0.1, 0.25, across))
                * step(0.0, along) * flicker;
            let fold = 0.55 + 0.7 * noise(vec2<f32>(x * 2.0 + t * 1.5, y * 2.0 + seed));
            let cloth = vec3<f32>(0.075, 0.024, 0.02) * fold + vec3<f32>(0.08, 0.012, 0.01);
            let fire = mix(vec3<f32>(1.0, 0.28, 0.04), vec3<f32>(1.0, 0.86, 0.5), band * band) * band * 2.2 * flicker;
            let a = cloth_mask * strength;
            let glow = (fire * cloth_mask + vec3<f32>(1.0, 0.4, 0.08) * flame * 0.9) * strength;
            return vec4<f32>(cloth * (1.0 - band) * a + glow, a);
        }
    }
}

// ---------------------------------------------------------------------------
// The grade over it all: the corners darkened, and the storm's flash.

@fragment fn grade(v: Fullscreen) -> @location(0) vec4<f32> {
    let uv = v.clip.xy / g.screen.xy;
    let centred = (uv - 0.5) * vec2<f32>(1.25, 1.0) * 2.0;
    let vignette = smoothstep(0.6, 1.5, length(centred)) * 0.38;
    let flash = vec3<f32>(0.22, 0.14, 0.17) * g.screen.w * 0.06;
    return vec4<f32>(flash, vignette);
}
