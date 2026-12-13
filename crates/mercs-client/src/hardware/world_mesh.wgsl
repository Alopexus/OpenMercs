
// **The remade world's meshes, indexed** (`world_mesh.rs`, ADR 0223): the
// part of the world's shader that draws a remade sheet or structure from
// shared corners. It follows the Enhanced variant's text in a module of its
// own, built only where the device holds such meshes, so the faces' modules
// are the text they were.
//
// **What a corner holds is its own alone**: where it stands and where its
// level's morph carries it, in one stream (the depth prepass and the shadow
// casters read no other), and its texels and normal with their endpoints in
// a second. Nothing of a triangle is in a corner, so the triangles of a
// mesh share theirs, and the vertex stage runs once a corner, reading no
// other corner.
//
// **What was a face's is the draw's or the fragment's.** The albedo, the
// damage level and what the texels take are one word a draw's record holds
// (`flags.y` and `flags.z`, where a face draw holds its fan's slots). The
// triangle's own plane is the fragment's: the cross of its position's
// screen derivatives, turned by the triangle's facing, which is the normal
// the faces' path computed from the same three corners. The fragment's
// place and texels are interpolated, where the faces' path met the pixel's
// ray with the triangle's plane (a backdrop face a million units across
// needs that; a sheet's triangle does not). So `fs_mesh` hands
// `shade_enhanced` the varyings a face's vertex stage would have, and every
// law of the look after that is the same text.

// A mesh draw's `flags.z`: the word's fourth byte, and this bit where the
// mesh shades by its corners' normals (a sheet).
const MESH_SMOOTH: u32 = 0x100u;

// **The far test built in** (`world_mesh.rs`): true only for a pass with a
// far distance, where a triangle whose every corner lies past it is not
// drawn, as the faces' vertex stage drops such a face. Enhanced's world
// pass has none, and its builds hold no discard.
override FAR_TEST: bool = false;

// The corner's place, and its level's morph's endpoint.
struct MeshPlace {
    @location(0) position: vec3<f32>,
    @location(1) target_position: vec3<f32>,
}

// The corner's texels and normal, and the endpoint's.
struct MeshSurface {
    @location(2) uv: vec2<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) target_uv: vec2<f32>,
    @location(5) target_normal: vec3<f32>,
}

struct MeshVaryings {
    {{MESH_INVARIANT}}@builtin(position) clip: vec4<f32>,
    // xyz: the corner about the eye; w: the view depth.
    @location(0) about: vec4<f32>,
    @location(1) uv: vec2<f32>,
    // The corner's normal turned with its placement; a mesh that shades by
    // its triangles' own planes leaves it unread.
    @location(2) normal: vec3<f32>,
    // 1 at a corner within the far distance, 0 past it: zero across a
    // triangle only where every corner of it is past.
    @location(3) within: f32,
    @location(4) @interpolate(flat, either) instance: u32,
}

struct MeshDepth {
    {{MESH_INVARIANT}}@builtin(position) clip: vec4<f32>,
    @location(3) within: f32,
}

// A mesh draw's word, as a face's corners carry theirs.
fn mesh_word(draw: Draw) -> u32 {
    return u32(draw.flags.y) | ((u32(draw.flags.z) & 0xFFu) << 24u);
}

// **A corner about the eye**, its draw's morph followed with the faces'
// own arithmetic (`sheet_position`), so a corner lands where the faces'
// path put it, to the bit.
fn mesh_at(draw: Draw, position: vec3<f32>, endpoint: vec3<f32>) -> vec3<f32> {
    var at = position;
    if draw.flags.w >= 1.0 {
        let fraction = clamp(draw.flags.w - 1.0, 0.0, 1.0);
        if fraction >= 1.0 {
            at = endpoint;
        } else if fraction > 0.0 {
            at = mix(position, endpoint, fraction);
        }
    }
    return placed(draw, at);
}

@vertex
fn vs_mesh(
    place: MeshPlace,
    surface: MeshSurface,
    @builtin(instance_index) instance: u32,
) -> MeshVaryings {
    var out: MeshVaryings;
    let draw = draws[instance];
    let at = mesh_at(draw, place.position, place.target_position);
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.about = vec4<f32>(at, out.clip.w);
    var uv = surface.uv;
    var normal = surface.normal;
    if draw.flags.w >= 1.0 {
        let fraction = clamp(draw.flags.w - 1.0, 0.0, 1.0);
        if fraction >= 1.0 {
            uv = surface.target_uv;
            normal = surface.target_normal;
        } else if fraction > 0.0 {
            uv = mix(surface.uv, surface.target_uv, fraction);
            normal = mix(surface.normal, surface.target_normal, fraction);
        }
    }
    out.uv = uv;
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    if (u32(draw.flags.z) & MESH_SMOOTH) != 0u {
        out.normal = normalize(turned(draw, normal));
    }
    out.within = select(1.0, 0.0, out.clip.w > frame.fog.w);
    out.instance = instance;
    return out;
}

// **A corner's depth alone** (the depth prepass): its place by `mesh_at`,
// as `vs_mesh` takes it, so the two put it at one depth.
@vertex
fn vs_mesh_depth(place: MeshPlace, @builtin(instance_index) instance: u32) -> MeshDepth {
    var out: MeshDepth;
    let draw = draws[instance];
    out.clip = frame.view_projection * vec4<f32>(mesh_at(draw, place.position, place.target_position), 1.0);
    out.within = select(1.0, 0.0, out.clip.w > frame.fog.w);
    return out;
}

// **A corner into a cascade of the shadow map** (N18), as `vs_shadow`
// places a face's: by its draw, the morph followed, and nothing else.
@vertex
fn vs_mesh_shadow(
    place: MeshPlace,
    @builtin(instance_index) instance: u32,
) -> @builtin(position) vec4<f32> {
    let draw = draws[instance];
    return frame.view_projection * vec4<f32>(mesh_at(draw, place.position, place.target_position), 1.0);
}

// **The light the faces' vertex stage gives a face** (`vs_main`'s
// expression), for a mesh's triangle with no material: by its own plane,
// the fragment in place of the face's centre.
struct MeshLight {
    base: vec3<f32>,
    light: vec3<f32>,
}

fn mesh_light(draw: Draw, word: u32, unit: vec3<f32>, p: vec3<f32>) -> MeshLight {
    let lambert = abs(-dot(unit, frame.light.xyz));
    var base = vec3<f32>(frame.light.w + (1.0 - frame.light.w) * lambert * frame.terms.x);
    if frame.authored[0].w > 0.5 {
        base = authored_fixed(unit, p, 1.0);
    }
    var dynamic = vec3<f32>(0.0);
    var lights = min(u32(frame.terms.w), MAX_LIGHTS);
    if !POINT_LIGHTS {
        lights = 0u;
    }
    for (var i = 0u; i < lights; i++) {
        if draw.gate.y != 0u {
            // An ordinary draw's lights are `ordinary_light`'s (Q9).
            if draw.gate.z == 0u {
                dynamic += gated_light(draw.gate, i, select(unit, -unit, dot(unit, p) > 0.0), p);
            }
            continue;
        }
        let light = frame.lights[2u * i];
        let d = light.xyz - p;
//[[box]]
        if any(abs(d) > vec3<f32>(light.w)) {
            continue;
        }
//[[falloff]]
        let reach = light_reach(d, light.w);
        if reach <= 0.0 {
            continue;
        }
//[[end]]
        let length_d = length(d);
        if length_d <= EPSILON {
            continue;
        }
        let cosine = max(dot(unit, d) / length_d, 0.0);
//[[box]]
        dynamic += frame.lights[2u * i + 1u].xyz * cosine;
//[[falloff]]
        dynamic += frame.lights[2u * i + 1u].xyz * cosine * reach;
//[[end]]
    }
    var out: MeshLight;
    out.base = base;
    out.light = damaged(clamp(base + dynamic, vec3<f32>(0.0), vec3<f32>(1.0)), (word >> DAMAGE_SHIFT) & 0xFu);
    return out;
}

// **The varyings a face's vertex stage would have handed this fragment.**
// Called first in the fragment stage: it takes screen derivatives.
fn mesh_varyings(in: MeshVaryings, front: bool) -> Varyings {
    let draw = draws[in.instance];
    let word = mesh_word(draw);
    let p = in.about.xyz;
    let px = dpdx(p);
    let py = dpdy(p);
    // The triangle's own plane, facing the eye where its front is seen and
    // away where its back is, as the normal of its winding does.
    var unit = cross(px, py);
    if dot(unit, unit) > 0.0 {
        unit = normalize(unit);
    } else {
        unit = vec3<f32>(0.0, 1.0, 0.0);
    }
    if (dot(unit, p) > 0.0) == front {
        unit = -unit;
    }
    // How the texels change across the triangle: the gradients of `u` and
    // `v` in its plane, which a material's normal map is laid along.
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let across = cross(py, unit);
    let along = cross(unit, px);
    let area = dot(px, across);
    var map_u = vec3<f32>(0.0);
    var map_v = vec3<f32>(0.0);
    if area != 0.0 {
        map_u = (across * ux.x + along * uy.x) / area;
        map_v = (across * ux.y + along * uy.y) / area;
    }
    var out: Varyings;
    out.clip = in.clip;
    out.about = in.about;
    out.word = word;
    out.plane = unit;
    out.at = p;
    out.uv = in.uv;
    out.map_u = map_u;
    out.map_v = map_v;
    out.rebase = vec2<f32>(0.0, 0.0);
    out.ids = vec3<u32>(0u, in.instance, 0u);
    out.normal = unit;
    out.centre = p;
    out.smooth_normal = unit;
    out.smooth_sheet = 0.0;
    if (u32(draw.flags.z) & MESH_SMOOTH) != 0u {
        out.smooth_normal = in.normal;
        out.smooth_sheet = 1.0;
    }
    out.intensity = vec3<u32>(0u);
    out.colour = vec3<f32>(0.0);
    out.base = vec3<f32>(0.0);
    // The vertex stage's light, where a face is drawn by it: any but an
    // image's material.
    if FACES != 1u {
        let lit = mesh_light(draw, word, unit, p);
        let full = f32(1u << MODULATION_SHIFT);
        out.intensity = vec3<u32>(clamp(lit.light, vec3<f32>(0.0), vec3<f32>(1.0)) * full);
        out.base = lit.base;
        out.colour = flat_lit(word, lit.light);
    }
    return out;
}

@fragment
fn fs_mesh(in: MeshVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let face = mesh_varyings(in, front);
    if FAR_TEST && in.within <= 0.0 {
        discard;
    }
    return shade_enhanced(face);
}

// The meshes' opaque triangles' depth drawn first, as `fs_prepass`.
@fragment
fn fs_mesh_prepass(in: MeshDepth) -> @location(0) vec4<f32> {
    if FAR_TEST && in.within <= 0.0 {
        discard;
    }
    return vec4<f32>(0.0);
}

// **A keyed triangle cast into the shadow map** where its texel is drawn,
// as `fs_shadow_keyed` casts a face's.
@fragment
fn fs_mesh_shadow_keyed(in: MeshVaryings) {
    if (mesh_word(draws[in.instance]) & TEXTURED) != 0u {
        var clear = textureSampleLevel(image, image_sampler, in.uv, 0.0).a == 0.0;
        if material.flags.x > 0.5 && material.slope.w <= 0.5 {
            clear = textureSampleLevel(material_albedo, material_sampler, in.uv, 0.0).a < 0.5;
        }
        if clear {
            discard;
        }
    }
}
