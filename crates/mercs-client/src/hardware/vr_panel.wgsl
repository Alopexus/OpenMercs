// Project a cached UI layer through a per-eye inverse homography.
struct Plane { rows: array<vec4<f32>,3>, size: vec4<f32> };
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var sample_image: sampler;
@group(0) @binding(2) var<uniform> plane: Plane;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let p=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(p[i],0.0,1.0);
}
@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {
    let q=vec3(p.xy,1.0);
    let w=dot(plane.rows[2].xyz,q);
    if w<=0.0 || 1.0/w<5.0 {discard;}
    let uv=vec2(dot(plane.rows[0].xyz,q),dot(plane.rows[1].xyz,q))/w/plane.size.xy;
    if any(uv<vec2(0.0)) || any(uv>vec2(1.0)) {discard;}
    return textureSampleLevel(image,sample_image,uv,0.0);
}
