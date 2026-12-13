struct Eye {
    origin:vec4f, right:vec4f, up:vec4f, ahead:vec4f, fov:vec4f,
    l:vec4f, dl:vec4f, r:vec4f, dr:vec4f,
}
@group(0) @binding(0) var<uniform> eye:Eye;
@group(0) @binding(1) var screen:texture_2d<f32>;
@group(0) @binding(2) var linear_filter:sampler;
struct Vertex { @builtin(position) pos:vec4f, @location(0) ray:vec3f }
@vertex fn vs(@builtin(vertex_index) i:u32)->Vertex {
    let uv=vec2f(f32((i<<1u)&2u),f32(i&2u));
    let ray=eye.ahead.xyz+eye.right.xyz*mix(eye.fov.x,eye.fov.y,uv.x)
        +eye.up.xyz*mix(eye.fov.z,eye.fov.w,uv.y);
    return Vertex(vec4f(uv*vec2f(2,-2)+vec2f(-1,1),0,1),ray);
}

// Closest approach of a viewing ray to a tracked beam, clipped at the panel.
fn beam(v:vec3f, origin:vec4f, d:vec3f)->f32 {
    let a=origin.xyz-eye.origin.xyz;
    let k=dot(v,d);
    let t=(k*dot(a,v)-dot(a,d))/max(0.000001,1.0-k*k);
    let p=a+d*t;
    let s=dot(v,p);
    if origin.w==0 || s<0.03 || t<0 || t>2.5 || p.z+eye.origin.z < -eye.origin.w {return 0;}
    return 1.0-smoothstep(0.001,0.0035,length(p-s*v));
}

@fragment fn fs(input:Vertex)->@location(0) vec4f {
    let v=normalize(input.ray);
    let t=(-eye.origin.w-eye.origin.z)/min(v.z,-0.00001);
    let uv=vec2f(0.5)+(eye.origin.xy+t*v.xy)/vec2f(2*eye.right.w,-2*eye.up.w);
    var colour=vec3f(0.026,0.036,0.048);
    if t>0 && v.z<0 && all(uv>=vec2f(0)) && all(uv<=vec2f(1)) {
        colour=textureSampleLevel(screen,linear_filter,uv,0).rgb;
    }
    colour=mix(colour,vec3f(0.31,0.89,1),beam(v,eye.l,eye.dl.xyz)*0.85);
    colour=mix(colour,vec3f(1,0.72,0.31),beam(v,eye.r,eye.dr.xyz)*0.85);
    // The shell frame stores display bytes in an unorm texture.
    if eye.ahead.w>0 {
        colour=select(colour/12.92,pow((colour+0.055)/1.055,vec3f(2.4)),colour>vec3f(0.04045));
    }
    return vec4f(colour,1);
}
