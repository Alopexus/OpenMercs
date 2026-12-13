// **The interior's own lights, baked** (the Mali lane, 2026-11-30;
// `interior.rs`, `LIGHTS_BAKED`): `light_at`'s walk over the practicals
// taken once a texel of the occlusion atlas's layout, and read by each
// opaque fragment in its place. The walk is a load-and-store loop (three
// rows of the frame's block a light, each light's reach and cosines); a
// tile-based GPU whose fragments wait on memory pays for it at every pixel
// of the cockpit, every frame, for lights that stand still on faces that
// stand still. Appended to `interior.wgsl` only where the lever asks, with
// the three edits `interior.rs`'s `baked_form` makes to its text; without
// it the interior's shader is as it was, to the byte.
//
// **What is baked**: each texel's diffuse sum, the irradiance each light
// gives by the cosine it arrives at (`light_map`, linear, as `inside` holds
// it before the near occlusion); and its highlight, as one lobe that gives
// what the lights' lobes gave together: the way the highlight's light comes
// from, each light's direction weighed by its highlight from the eye, in
// the part's own axes (`light_way`), and the light along that way that
// gives the walk's sum (`light_shine`). **The highlight is the walk's own
// for the face's finish as its surface names it, from where the eye stood
// at the bake**; a worn edge's bare metal, grime's dulling and the eye's
// bob take the same light along the same way through their own lobe. That
// is the look's one change, and it is small.
//
// The display covers (the glass's) have no texel of the atlas and keep the
// walk. While the lever is on (`frame.inside.x` below nought) the frame's
// block leaves the practicals out of the opaque cells' bits.
//
// **A light that has changed since the bake** (a display's light dipping
// under a blow, a lamp lit) **is walked as its change**: a row after the
// interior's lights, at the light's place, its flux the light's now less
// the one baked (below nought for a light gone dimmer), in the opaque
// cells' bits alone. The sum is the baked one and the changes, so nothing
// waits on a bake; the maps are drawn again only once the changes have
// stood a while, or outnumber the rows left for them.

@group(0) @binding(9) var light_map: texture_2d<f32>;
@group(0) @binding(10) var light_way: texture_2d<f32>;
@group(0) @binding(11) var light_shine: texture_2d<f32>;

// Where the fragment being lit reads the bake: its atlas place, and one in
// z where it has one (an opaque face; `fs_main` sets it, the glass never).
var<private> baked_at: vec3<f32> = vec3<f32>(0.0);
// The fragment's part, whose rows turn the baked way into the frame's axes.
var<private> baked_part: u32 = 0u;

// **The baked lights at the fragment**: the diffuse sum as `inside` takes
// it, and the highlight as `inside_glints` does (before the law's highlight
// share and the finish's shine): the baked light along the baked way,
// through the fragment's own lobe. Nought where the fragment has no texel
// or the lever is off.
fn baked_lights(n: vec3<f32>, view: vec3<f32>, m: Material) -> Lit {
    var out: Lit;
    out.diffuse = vec3<f32>(0.0);
    out.specular = vec3<f32>(0.0);
    if baked_at.z < 0.5 || frame.inside.x >= 0.0 {
        return out;
    }
    out.diffuse = textureSampleLevel(light_map, maps, baked_at.xy, 0.0).rgb;
    let shine = textureSampleLevel(light_shine, maps, baked_at.xy, 0.0).rgb;
    let d = textureSampleLevel(light_way, maps, baked_at.xy, 0.0).xyz * 2.0 - vec3<f32>(1.0);
    let r0 = frame.parts[baked_part * 3u].xyz;
    let r1 = frame.parts[baked_part * 3u + 1u].xyz;
    let r2 = frame.parts[baked_part * 3u + 2u].xyz;
    let turned_way = vec3<f32>(dot(r0, d), dot(r1, d), dot(r2, d));
    let size = dot(turned_way, turned_way);
    if size > 0.0001 {
        out.specular = shine * ggx(n, view, turned_way * inverseSqrt(size), m.f0, m.rough);
    }
    return out;
}

// **The roughness a surface's highlight is baked for**: `fs_main`'s for the
// surface as its paint and finish name it, before any wear or grime.
fn baked_rough(word: u32) -> f32 {
    let surface = min(word & 0xFFu, SURFACES - 1u);
    if surface == GLOW || surface == DECAL || surface == SCREEN {
        return 0.3;
    }
    if surface == PRINT {
        return 0.55;
    }
    let paint = surfaces.s[surface * 3u];
    let wear = surfaces.s[surface * 3u + 2u];
    var rough = paint.a;
    if wear.w > 0.5 && wear.w <= 1.5 && wear.z > 0.0 {
        rough = wear.z;
    }
    return clamp(rough, 0.0, 1.0);
}

struct LightBake {
    @builtin(position) clip: vec4<f32>,
    // About the eye, in the frame's axes, as `vs_main` places it.
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) word: u32,
};

// A corner at its place in the occlusion atlas.
@vertex
fn vs_light_bake(corner: Corner) -> LightBake {
    let part = (corner.word >> PART_SHIFT) & 3u;
    let r0 = frame.parts[part * 3u];
    let r1 = frame.parts[part * 3u + 1u];
    let r2 = frame.parts[part * 3u + 2u];
    var out: LightBake;
    out.clip = vec4<f32>(corner.uv.x * 2.0 - 1.0, 1.0 - corner.uv.y * 2.0, 0.0, 1.0);
    out.position = placed(corner);
    out.normal = vec3<f32>(dot(r0.xyz, corner.normal), dot(r1.xyz, corner.normal), dot(r2.xyz, corner.normal));
    out.word = corner.word;
    return out;
}

struct Baked {
    // The diffuse sum; one in alpha where a face wrote it.
    @location(0) light: vec4<f32>,
    // The light along the baked way that gives the walk's highlight.
    @location(1) shine: vec4<f32>,
    // The way the highlight's light comes from, in the part's axes, 0 to 1.
    @location(2) way: vec4<f32>,
};

// The dielectric the highlight is baked through; the fragment's own
// reflectance is taken when it is read.
const BAKED_F0: f32 = 0.04;

// **`light_at`'s walk over the practicals at a texel**: every light, by the
// same reach, cosines and fade, in the same order; its highlights from the
// eye as it stands (the origin of the frame's axes), through the surface's
// own finish.
@fragment
fn fs_light_bake(in: LightBake) -> Baked {
    let n = facing_eye(in.normal, in.position);
    let p = in.position;
    let view = normalize(-p);
    let rough = baked_rough(in.word);
    // The interior's lights themselves (`frame.damage[1].y`): the rows after
    // them are the changes since a bake, which the opaque faces walk.
    let own = min(u32(frame.damage[1].y), MAX_PRACTICALS);
    var inside = vec3<f32>(0.0);
    var glints = vec3<f32>(0.0);
    var toward = vec3<f32>(0.0);
    for (var i = 0u; i < own; i += 1u) {
        let place = frame.practicals[i * 3u];
        let facing = frame.practicals[i * 3u + 1u].xyz;
        let flux = frame.practicals[i * 3u + 2u].rgb * select(frame.inside.y, frame.inside.z, frame.practicals[i * 3u + 2u].w > 0.5);
        let d = place.xyz - p;
        let reach2 = dot(d, d);
        let limit = frame.practicals[i * 3u + 1u].w;
        if reach2 > abs(limit) {
            continue;
        }
        let l = d * inverseSqrt(max(reach2, 0.0001));
        let leaving = max(dot(facing, -l), 0.0);
        let arriving = max(dot(n, l), 0.0);
        if leaving <= 0.0 || arriving <= 0.0 {
            continue;
        }
        var irradiance = flux * leaving / (reach2 + place.w / 3.14159265) / SUN_IRRADIANCE;
        if limit < 0.0 {
            irradiance *= clamp((1.0 + reach2 / limit) / PRACTICAL_FADE, 0.0, 1.0);
        }
        inside += irradiance * arriving;
        let glint = irradiance * ggx(n, view, l, vec3<f32>(BAKED_F0), rough).x;
        glints += glint;
        toward += l * max(max(glint.r, glint.g), glint.b);
    }
    var out: Baked;
    out.light = vec4<f32>(inside, 1.0);
    out.shine = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    out.way = vec4<f32>(0.5, 0.5, 0.5, 1.0);
    let size = length(toward);
    if size > 0.0 {
        let way = toward / size;
        // The light along the way that gives the walk's sum through the
        // same lobe: the sum over the lobe there.
        let lobe = ggx(n, view, way, vec3<f32>(BAKED_F0), rough).x;
        out.shine = vec4<f32>(glints / max(lobe, 0.00001), 1.0);
        // The way in the part's own axes (its rows turned back), so the
        // map holds whichever way the Mech faces.
        let part = (in.word >> PART_SHIFT) & 3u;
        let r0 = frame.parts[part * 3u].xyz;
        let r1 = frame.parts[part * 3u + 1u].xyz;
        let r2 = frame.parts[part * 3u + 2u].xyz;
        let own_way = normalize(r0 * way.x + r1 * way.y + r2 * way.z);
        out.way = vec4<f32>(own_way * 0.5 + vec3<f32>(0.5), 1.0);
    }
    return out;
}
