struct Frame {
    camera: mat4x4<f32>,
    shadow: mat4x4<f32>,
    eye: vec4<f32>,
    direction: vec4<f32>,
    key: vec4<f32>,
    ambient: vec4<f32>,
    // The MechBay's ambience (crate::shell_ambience): the sway clock in
    // seconds, the cables' sway in metres, their turbulence, and the takeoff's
    // glow. Zero in every other room.
    ambience: vec4<f32>,
};
// `clip` is a world-space half-space: where its xyz is non-zero, a fragment
// with dot(position, xyz) past w is not drawn. It exists for sliding doors,
// whose leaves travel along the front of a wall rather than into a pocket, so
// there is nothing in the room to hide them. Zero for everything else.
//
// `parameters.w` is how much of that half-space to keep, and a plain clip is
// the `0` a freshly posed object already carries. Between 0 and 1 the region
// is dissolved with an ordered dither instead of cut away, which is how the
// Dropship takes its own foreground out of the way when the camera goes
// forward to the Mech bay. A dither rather than alpha because this pipeline
// does not blend and a room of this size cannot be depth-sorted against
// itself.
struct Object { model: mat4x4<f32>, parameters: vec4<f32>, surface:vec4<f32>, wear:array<vec4<f32>,2>, clip:vec4<f32> };
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var static_shadow_map: texture_depth_2d;
@group(0) @binding(4) var reflection_probe: texture_cube<f32>;
@group(0) @binding(5) var reflection_sampler: sampler;
struct Practical {position_radius:vec4<f32>,direction_cone:vec4<f32>,colour_energy:vec4<f32>,baseline:vec4<f32>,flags:vec4<f32>};
struct Practicals {count:vec4<f32>,values:array<Practical>};
@group(0) @binding(6) var<storage,read> practicals:Practicals;
@group(1) @binding(0) var<uniform> object: Object;
@group(1) @binding(1) var albedo_map: texture_2d<f32>;
@group(1) @binding(2) var albedo_sampler: sampler;
@group(1) @binding(3) var normal_map:texture_2d<f32>;
@group(1) @binding(4) var orm_map:texture_2d<f32>;
@group(1) @binding(5) var illumination_map:texture_2d<f32>;
@group(1) @binding(6) var emission_map:texture_2d<f32>;
struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) section: u32,
};
// **Centroid-interpolated**, so a pixel a triangle only partly covers is lit
// at a point inside the triangle. At the pixel's centre, which can lie
// outside it under MSAA, the normal and UV extrapolate past the edge, and a
// curved surface such as a hanging cable overshoots into a bright rim along
// its silhouette that no sample count smooths.
struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) position: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) colour: vec4<f32>,
    @location(3) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(4) @interpolate(flat) section: u32,
    // Model space, where the battle wear's scorch is fixed to the hull.
    @location(5) local: vec3<f32>,
};
// A hanging cable's sway (section 254). Fixed at the ceiling, from z 22 m,
// and swinging furthest at its lowest; neighbouring points move nearly alike,
// so the cable bends rather than tears. Every frequency is a whole number of
// cycles in the clock's 600 s wrap, so the wrap cannot be seen. The
// turbulence adds faster, rougher swings for a takeoff shaking the roof.
fn cable_sway(p: vec3<f32>) -> vec3<f32> {
    let hang = clamp((22.0 - p.z) / 12.0, 0.0, 1.0);
    let phase = dot(p.xy, vec2(0.21, 0.13));
    let t = frame.ambience.x;
    let w = 6.2831853 / 600.0;
    // Higher sections lead the weighted end. The travelling impulse
    // reaches the far bundles last. Integer harmonics keep the wrap smooth.
    let lag = t - hang * 0.42 - p.y * 0.034;
    let calm = mix(vec2(sin(92.0*w*lag+phase),sin(67.0*w*lag+phase)),
                   vec2(sin(64.0*w*lag+phase),sin(46.0*w*lag+1.7*phase)),hang);
    let rough = vec2(sin(350.0 * w * lag + 2.3 * phase), sin(247.0 * w * lag + 3.1 * phase));
    let swing = (calm + frame.ambience.z * 0.6 * rough) * frame.ambience.y * hang;
    return vec3(swing, 0.0);
}
fn transformed(v: Vertex) -> Varying {
    var out: Varying;
    var position = v.position;
    if v.section == 254u { position += cable_sway(v.position); }
    var normal = v.normal;
    let clock = frame.ambience.x;
    if v.section == 253u {
        let angle = clock*0.62831853;
        let spin = mat2x2(vec2(cos(angle),sin(angle)),vec2(-sin(angle),cos(angle)));
        let hub = vec2(-2.41,3.15);
        position = vec3(position.x,hub+spin*(position.yz-hub));
        normal = vec3(normal.x,spin*normal.yz);
    }
    if v.section == 251u { position.z += 0.0015*sin(clock*25.132741); }
    if v.section == 249u { position.x += frame.ambience.z; }
    let world = object.model * vec4(position, 1.0);
    out.clip = frame.camera * world;
    out.position = world.xyz;
    // Preserve authored nonuniform parent scales without distorting lighting.
    let a=object.model[0].xyz;let b=object.model[1].xyz;let c=object.model[2].xyz;
    let inverse_transpose=mat3x3(cross(b,c),cross(c,a),cross(a,b))*(1.0/dot(a,cross(b,c)));
    out.normal = inverse_transpose*normal;
    out.colour = v.colour;
    out.uv = v.uv;
    out.section = v.section;
    out.local = v.position;
    return out;
}
// The battle wear, crate::battle_wear's copy, and remade.wgsl's (a test holds
// those lines equal): change one, change all three.
fn wear_hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.547); }
fn wear_noise(p: vec3<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(wear_hash(i), wear_hash(i + vec3(1.0, 0.0, 0.0)), u.x),
                mix(wear_hash(i + vec3(0.0, 1.0, 0.0)), wear_hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(wear_hash(i + vec3(0.0, 0.0, 1.0)), wear_hash(i + vec3(1.0, 0.0, 1.0)), u.x),
                mix(wear_hash(i + vec3(0.0, 1.0, 1.0)), wear_hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}
fn scorch_at(p: vec3<f32>) -> f32 {
    let n = 0.65 * wear_noise(p * 1.3) + 0.35 * wear_noise(p * 3.7 + vec3(5.2, 1.3, 7.7));
    return clamp((n - 0.25) / 0.5, 0.0, 1.0);
}
fn worn(colour: vec3<f32>, wear: f32, scorch: f32) -> vec3<f32> {
    let sooted = colour * (1.0 - 0.45 * wear);
    let charred = smoothstep(scorch - 0.12, scorch + 0.12, wear * 1.05);
    return mix(sooted, colour * vec3(0.17, 0.15, 0.13), charred);
}
@vertex fn vertex(v: Vertex) -> Varying { return transformed(v); }
@vertex fn shadow_vertex(v: Vertex) -> Varying {
    var out = transformed(v);
    out.clip = frame.shadow * object.model * vec4(v.position, 1.0);
    return out;
}
fn dither(screen: vec2<f32>) -> f32 {
    var pattern = array<f32, 16>(
        0.0, 8.0, 2.0, 10.0,
        12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0,
        15.0, 7.0, 13.0, 5.0,
    );
    let x = u32(screen.x) % 4u;
    let y = u32(screen.y) % 4u;
    return (pattern[y * 4u + x] + 0.5) / 16.0;
}
fn clipped(position: vec3<f32>, screen: vec2<f32>) -> bool {
    if dot(object.clip.xyz, object.clip.xyz) <= 0.0 {
        return false;
    }
    if dot(object.clip.xyz, position) <= object.clip.w {
        return false;
    }
    return dither(screen) >= object.parameters.w;
}
@fragment fn shadow_fragment(v: Varying) {
    if textureSample(albedo_map, albedo_sampler, v.uv).a < 0.5 { discard; }
    // Clipped away here too, or the part of the leaf that is not drawn would
    // still cast its shadow across the room.
    if clipped(v.position, v.clip.xy) { discard; }
}
struct Fragment { @location(0) colour: vec4<f32>, @location(1) section: u32 };
@fragment fn fragment(v: Varying) -> Fragment {
    let texel = textureSample(albedo_map, albedo_sampler, v.uv);
    if texel.a < 0.5 { discard; }
    if clipped(v.position, v.clip.xy) { discard; }
    let geometry_normal = normalize(v.normal);
    let dx=dpdx(v.position);let dy=dpdy(v.position);let du=dpdx(v.uv);let dv=dpdy(v.uv);
    let determinant=du.x*dv.y-du.y*dv.x;
    var normal=geometry_normal;
    let encoded=textureSample(normal_map,albedo_sampler,v.uv).xyz*2.0-vec3(1.0);
    if abs(determinant)>0.00000001 {
        let tangent=normalize((dx*dv.y-dy*du.y)/determinant);
        let bitangent=normalize((dy*du.x-dx*dv.x)/determinant);
        // Native texture V is flipped relative to Blender's tangent convention.
        normal=normalize(tangent*encoded.x-bitangent*encoded.y+geometry_normal*encoded.z);
    }
    let orm=textureSample(orm_map,albedo_sampler,v.uv).rgb;
    let metallic=clamp(orm.b,0.0,1.0);
    // **Specular anti-aliasing** (Kaplanyan and Hoffman 2016, as bounded by
    // Tokuyoshi and Kaplanyan 2019). Lighting is worked out once a pixel even
    // under MSAA, so where the normal turns fast across a pixel -- a thin
    // cable, a bevelled floor-panel edge -- a tight highlight lands on one
    // pixel and misses the next, and the edge glitters. Widen the highlight by
    // the normal's own spread over the pixel: 2 * sigma^2 * |dn|^2, sigma^2 =
    // 0.25, capped at 0.3 so a sharp bevel is not made matte. A surface
    // whose normal is steady keeps its authored roughness exactly.
    let dndx=dpdx(normal);let dndy=dpdy(normal);
    // A hanging cable (section 254) far enough off to be thinner than a pixel
    // spans its whole curve in one pixel, and its normal's derivatives across
    // a 2x2 quad no longer see that. So its highlight is widened by how much
    // of the cable one pixel covers: a pixel's footprint in metres against
    // the cables' typical 8 cm, reaching fully rough once a pixel is as wide
    // as the cable. A near cable keeps its highlight.
    let footprint=max(length(dpdx(v.position)),length(dpdy(v.position)));
    let thin=select(0.0,clamp(footprint/0.08,0.0,1.0),v.section==254u);
    let spread=max(min(2.0*0.25*(dot(dndx,dndx)+dot(dndy,dndy)),0.3),thin);
    let authored=clamp(orm.g,0.06,1.0);
    let roughness=pow(clamp(pow(authored,4.0)+spread,0.0,1.0),0.25);
    let light = normalize(-frame.direction.xyz);
    let shadow_clip = frame.shadow * vec4(v.position, 1.0);
    let p = shadow_clip.xyz / shadow_clip.w;
    let uv = p.xy * vec2(0.5, -0.5) + vec2(0.5);
    var visibility = 1.0;
    var static_visibility=1.0;
    if all(uv >= vec2(0.0)) && all(uv <= vec2(1.0)) && p.z >= 0.0 && p.z <= 1.0 {
        visibility = textureSampleCompareLevel(shadow_map, shadow_sampler, uv, p.z - 0.0006);
        static_visibility=textureSampleCompareLevel(static_shadow_map,shadow_sampler,uv,p.z-0.0006);
    }
    visibility = mix(1.0, visibility, frame.direction.w);
    static_visibility=mix(1.0,static_visibility,frame.direction.w);
    let base = v.colour.rgb * texel.rgb;
    let view = normalize(frame.eye.xyz - v.position);
    let half_vector = normalize(view + light);
    let nv=max(dot(normal,view),0.001);let nl=max(dot(normal,light),0.0);let nh=max(dot(normal,half_vector),0.0);let vh=max(dot(view,half_vector),0.0);
    let f0=mix(vec3(0.04),base,metallic);let fresnel=f0+(vec3(1.0)-f0)*pow(1.0-vh,5.0);
    let a2=pow(roughness,4.0);let denominator=nh*nh*(a2-1.0)+1.0;let distribution=a2/max(3.14159265*denominator*denominator,0.000001);
    let k=(roughness+1.0)*(roughness+1.0)/8.0;let geometry=(nv/(nv*(1.0-k)+k))*(nl/max(nl*(1.0-k)+k,0.00001));
    let direct_specular=fresnel*distribution*geometry/max(4.0*nv*max(nl,0.001),0.001);
    let reflected=textureSampleLevel(reflection_probe,reflection_sampler,reflect(-view,normal),roughness*f32(textureNumLevels(reflection_probe)-1u)).rgb;
    var illumination=frame.ambient.rgb+frame.key.rgb*nl*visibility*static_visibility;
    if object.surface.x>0.5 {
        // Static shadows/indirect are already baked. Only moving occluders shade
        // this map again; retaining some indirect avoids a fully black contact.
        illumination=textureSample(illumination_map,albedo_sampler,v.uv).rgb*mix(0.35,1.0,visibility);
    }
    var colour=base*(1.0-metallic)*illumination+reflected*f0*(1.0-roughness*0.35)*orm.r;
    if object.surface.x<0.5 {colour+=direct_specular*frame.key.rgb*nl*visibility*static_visibility;}
    // Static diffuse is baked; practicals provide view-dependent highlights and
    // independently animated lighting deltas. Live objects receive full lighting.
    for(var i=0u;i<u32(practicals.count.x);i+=1u) {
        let lamp=practicals.values[i];let offset=lamp.position_radius.xyz-v.position;
        let d2=max(dot(offset,offset),0.04);let radius=lamp.position_radius.w;
        let sun=lamp.flags.x>0.5;
        if !sun && d2>radius*radius {continue;}
        let l=select(normalize(offset),normalize(-lamp.direction_cone.xyz),sun);
        let ndl=max(dot(normal,l),0.0);if ndl<=0.0 {continue;}
        var falloff=1.0;
        if !sun {
            let cone=dot(-l,normalize(lamp.direction_cone.xyz));
            if cone<lamp.direction_cone.w {continue;}
            let feather=smoothstep(lamp.direction_cone.w,min(1.0,lamp.direction_cone.w+0.06),cone);
            falloff=feather*pow(max(1.0-pow(d2/(radius*radius),2.0),0.0),2.0)/(12.5663706*d2);
        }
        let energy=lamp.colour_energy.rgb*lamp.colour_energy.w*falloff;
        let delta=(lamp.colour_energy.rgb*lamp.colour_energy.w-lamp.baseline.rgb*lamp.baseline.w)*falloff;
        let hh=normalize(view+l);let nnh=max(dot(normal,hh),0.0);let vvh=max(dot(view,hh),0.0);
        let ff=f0+(vec3(1.0)-f0)*pow(1.0-vvh,5.0);
        let dd=a2/max(3.14159265*pow(nnh*nnh*(a2-1.0)+1.0,2.0),0.000001);
        let gg=(nv/(nv*(1.0-k)+k))*(ndl/max(ndl*(1.0-k)+k,0.00001));
        let ss=ff*dd*gg/max(4.0*nv*ndl,0.001);
        let shade=select(1.0,visibility*static_visibility,sun);
        colour+=ss*energy*ndl*shade;
        let diffuse_energy=select(energy,delta,object.surface.x>0.5);
        colour+=base*(1.0-metallic)*diffuse_energy*ndl*shade/3.14159265;
    }
    // A light's fitting glows with it: emission near a practical that names
    // a fitting (flags.y, metres) is scaled by its gain (flags.z), which is
    // how a flickering lamp's fitting flickers too.
    var emission=textureSample(emission_map,albedo_sampler,v.uv).rgb;
    if max(emission.r,max(emission.g,emission.b))>0.0 {
        for(var i=0u;i<u32(practicals.count.x);i+=1u) {
            let lamp=practicals.values[i];
            if lamp.flags.y>0.0 {
                let o=lamp.position_radius.xyz-v.position;
                if dot(o,o)<lamp.flags.y*lamp.flags.y {emission*=lamp.flags.z;}
            }
        }
    }
    colour+=emission+base*v.colour.a;
    // Negative y distinguishes the Office from the bay's positive sway.
    if frame.ambience.y < -0.5 && abs(v.position.x-3.919)<0.012 {
        let q=v.position.yz-vec2(-2.41,3.15);
        if dot(q,q)<0.1369 {
            let a=atan2(q.y,q.x)-frame.ambience.x*0.62831853-0.17;
            colour*=1.0-0.27*smoothstep(0.20,0.96,cos(6.0*a));
        }
    }
    if v.section==252u || v.section==250u {
        let phase=dot(floor(v.position*5.0),vec3(0.31,1.57,0.69));
        let activity=sin(phase+frame.ambience.x*1.256637)+0.31*sin(phase*3.0+frame.ambience.x*2.932153);
        colour*=1.0-0.42*smoothstep(0.88,1.2,activity)*frame.ambience.w;
    }
    // The takeoff's amber, through the clerestory and on the sky beyond it.
    colour+=vec3(1.0,0.55,0.12)*frame.ambience.w*object.surface.w;
    if object.surface.z>0.5 {colour=base*1.15;}
    if v.section < 8u {
        let wear=object.wear[v.section/4u][v.section%4u];
        if wear>0.0 {
            colour=worn(colour,wear,scorch_at(v.local));
            // Pitting finer than a face, which the software preview has no room for.
            colour*=1.0-0.3*wear*wear_noise(v.local*9.0);
        }
    }
    if v.section < 8u && v.section == u32(object.parameters.x) {
        colour = mix(colour, vec3(1.0, 0.35, 0.05), 0.25);
    }
    let fog = 1.0 - exp(-length(frame.eye.xyz - v.position) * frame.ambient.w);
    colour = mix(colour, vec3(0.018, 0.012, 0.011), fog);
    if frame.eye.w>0.5 && frame.eye.w<1.5 {colour=base;}
    if frame.eye.w>1.5 && frame.eye.w<2.5 {colour=illumination;}
    if frame.eye.w>2.5 && frame.eye.w<3.5 {colour=orm;}
    if frame.eye.w>3.5 && frame.eye.w<4.5 {colour=reflected;}
    var out: Fragment;
    out.colour = vec4(max(colour,vec3(0.0)), object.surface.y);
    out.section = select(v.section, 255u, object.parameters.y > 0.5);
    return out;
}
