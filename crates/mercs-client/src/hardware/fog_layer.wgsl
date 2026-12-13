
// **The mist's layer of fog with depth** (ADR 0207, option C;
// `mercs_render::fog_layer::FogLayer`, whose `share`, `sky_share` and `mist`
// are this law on the CPU): a level layer whose top is a world height and
// whose density rises from nothing at the top with the depth below it. A
// sight line is fogged by its stretch below the top: `L` that stretch's
// length, `d` its mean depth below the top, the share `1 - exp(-k L d)`
// times the field's thickness along it, toward the mist's own colour.
// Round twenty-four's look: the mist pale and lit by the scene, brighter
// toward the sun; a **field** over the ground (two octaves of value noise
// drifting with the wind) that thins and thickens the density and lifts and
// lowers the top, taken at the eye and at the stretch's depth-weighted
// middle: an approximation of the field along the line by two samples, the
// eye's from the CPU, one a fragment. Appended to every shader that
// fogs; each passes its own frame's `fog_layer` block.

// The block's five rows (`FogLayer::terms`).
struct FogLayerTerms {
    // x the top less the eye's height (positive with the eye under it),
    // y the density `k` per square unit, z 1 when the layer is on, w how
    // much the field varies it (0: the even layer, no field read).
    shape: vec4<f32>,
    // rgb the mist's colour as the scene lights it (sRGB), w its glow
    // toward the sun.
    colour: vec4<f32>,
    // xyz toward the sun (or zero), w how far the field swings the top.
    sun: vec4<f32>,
    // Where the field's two octaves stand under the eye, each in its own
    // cells: xy the larger, zw the finer.
    octaves: vec4<f32>,
    // x the larger cells a world unit, y the field at the eye, z the depth
    // the density stops rising at (a basin fills with mist, not a wall).
    field: vec4<f32>,
}

// The finer octave's cells against the larger's, turned
// (`fog_layer::FIELD_TURN`).
const FOG_LAYER_TURN: vec2<f32> = vec2<f32>(1.7011, 1.2819);
// A gap's density, times the layer's, at full variation; a bank's is twice
// (`fog_layer::THINNEST`).
const FOG_LAYER_THINNEST: f32 = 0.1;

// The integral of `clamp(depth, 0, deepest)` from no depth to `x`.
fn fog_layer_integral(x: f32, deepest: f32) -> f32 {
    let inside = clamp(x, 0.0, deepest);
    return 0.5 * inside * inside + deepest * max(x - deepest, 0.0);
}

// The mean depth below the top over a straight line whose ends lie `a` and
// `b` below it (negative above), no point's taken deeper than `deepest`.
fn fog_layer_mean_depth(a: f32, b: f32, deepest: f32) -> f32 {
    let low = min(a, b);
    let high = max(a, b);
    if high - low < 1.0 {
        return clamp(0.5 * (a + b), 0.0, deepest);
    }
    if low >= 0.0 && high <= deepest {
        return 0.5 * (a + b);
    }
    if low >= deepest {
        return deepest;
    }
    if high <= 0.0 {
        return 0.0;
    }
    return (fog_layer_integral(high, deepest) - fog_layer_integral(low, deepest)) / (high - low);
}

// Where along the line (0 the eye, 1 the far end) the stretch under the top
// has its depth-weighted middle.
fn fog_layer_centre(a: f32, b: f32) -> f32 {
    if a >= 0.0 && b >= 0.0 {
        return (a + 2.0 * b) / max(3.0 * (a + b), 1.0e-6);
    }
    if b > 0.0 {
        let enters = a / (a - b);
        return enters + (1.0 - enters) * (2.0 / 3.0);
    }
    if a > 0.0 {
        return a / (3.0 * (a - b));
    }
    return 0.5;
}

// A lattice point's value, 0 to 1, from its index (a whole number under
// 65,536): arithmetic only.
fn fog_layer_hash(i: f32) -> f32 {
    var p = fract(i * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}

// Value noise on a lattice of 256 cells a side.
fn fog_layer_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let u = f * f * (3.0 - 2.0 * f);
    let low = cell - 256.0 * floor(cell / 256.0);
    let high = select(low + 1.0, vec2<f32>(0.0), low >= vec2<f32>(255.0));
    let a = fog_layer_hash(low.x + 256.0 * low.y);
    let b = fog_layer_hash(high.x + 256.0 * low.y);
    let c = fog_layer_hash(low.x + 256.0 * high.y);
    let d = fog_layer_hash(high.x + 256.0 * high.y);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The field at `q` about the eye (world x and z): about one half.
fn fog_layer_field(t: FogLayerTerms, q: vec2<f32>) -> f32 {
    let cells = t.field.x;
    let large = fog_layer_noise(q * cells + t.octaves.xy);
    let turned = vec2<f32>(
        FOG_LAYER_TURN.x * q.x + FOG_LAYER_TURN.y * q.y,
        FOG_LAYER_TURN.x * q.y - FOG_LAYER_TURN.y * q.x,
    );
    let fine = fog_layer_noise(turned * cells + t.octaves.zw);
    return 0.5 + (0.65 * large + 0.35 * fine - 0.5) * 1.1;
}

// The density's factor where the field is `n`.
fn fog_layer_thickness(t: FogLayerTerms, n: f32) -> f32 {
    let ramp = smoothstep(0.25, 0.75, n);
    return 1.0 + (FOG_LAYER_THINNEST + (2.0 - FOG_LAYER_THINNEST) * ramp - 1.0) * t.shape.w;
}

// The layer's share of the mist's colour for a point `about` the eye (world
// axes, world units).
fn fog_layer_share(t: FogLayerTerms, about: vec3<f32>) -> f32 {
    if t.shape.z < 0.5 {
        return 0.0;
    }
    var a = t.shape.x;
    var b = a - about.y;
    let swing = t.sun.w;
    // No stretch of the line under the highest the top reaches: clear,
    // and nothing of the field read.
    if max(a, b) + swing <= 0.0 {
        return 0.0;
    }
    let reach = length(about);
    if t.shape.w <= 0.0 {
        return 1.0 - exp(-t.shape.y * reach * fog_layer_mean_depth(a, b, t.field.z));
    }
    // One sample of the field a fragment (the GTX 960's budget): at the
    // stretch's depth-weighted middle, which also lifts the far end's top
    // (for a line seen from above it lies near that end), with the eye's.
    let at_eye = t.field.y;
    a += swing * (2.0 * at_eye - 1.0);
    let centre = fog_layer_centre(a, b);
    let at_centre = fog_layer_field(t, about.xz * centre);
    b += swing * (2.0 * at_centre - 1.0);
    let even = t.shape.y * reach * fog_layer_mean_depth(a, b, t.field.z);
    let we = select(0.0, 1.0, a > 0.0);
    let thick = (we * fog_layer_thickness(t, at_eye) + 2.0 * fog_layer_thickness(t, at_centre))
        / (we + 2.0);
    return 1.0 - exp(-even * thick);
}

// The share for a ray to the sky along `d`: the whole of it for a ray that
// stays in the layer for ever, else the stretch from the eye up to the top,
// through the field at the eye (one value a frame: no sample a pixel).
fn fog_layer_sky_share(t: FogLayerTerms, d: vec3<f32>) -> f32 {
    if t.shape.z < 0.5 {
        return 0.0;
    }
    let size = max(length(d), 1.0e-6);
    let up = d.y / size;
    var a = t.shape.x;
    if t.shape.w > 0.0 {
        a += t.sun.w * (2.0 * t.field.y - 1.0);
    }
    if up <= 0.0 {
        return select(0.0, 1.0, a > 0.0 || up < 0.0);
    }
    if a <= 0.0 {
        return 0.0;
    }
    let thick = fog_layer_thickness(t, t.field.y);
    return 1.0 - exp(-t.shape.y * fog_layer_integral(a, t.field.z) / up * thick);
}

// The depth fog's share and the layer's together, as their transmittances
// multiply; the depth fog's to the bit where the layer takes none (every
// map but the layer's, which draw as they did).
fn fog_layer_combined(fraction: f32, share: f32) -> f32 {
    if share <= 0.0 {
        return fraction;
    }
    return 1.0 - (1.0 - fraction) * (1.0 - share);
}

// The mist's colour (sRGB) along a sight line `about` the eye: brighter
// toward the sun.
fn fog_layer_mist(t: FogLayerTerms, about: vec3<f32>) -> vec3<f32> {
    let towards = max(dot(about, t.sun.xyz) / max(length(about), 1.0e-6), 0.0);
    let s2 = towards * towards;
    return t.colour.rgb * (1.0 + t.colour.w * s2 * s2 * s2);
}

// The same in linear light, for the passes that fog in it: decoded as the
// hosts' `srgb_decode`, the glow held to white (here, so a pass whose own
// decode is cut from a variant still has it).
fn fog_layer_mist_linear(t: FogLayerTerms, about: vec3<f32>) -> vec3<f32> {
    let c = clamp(fog_layer_mist(t, about), vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
