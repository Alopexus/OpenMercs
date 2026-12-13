struct Settings { effects: vec4<f32>, lut: vec4<f32> };
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var look: texture_3d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> settings: Settings;
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn fullscreen(@builtin(vertex_index) id:u32)->Out {
    let uv=vec2(f32((id<<1u)&2u),f32(id&2u));
    var out:Out;out.position=vec4(uv*vec2(2.0,-2.0)+vec2(-1.0,1.0),0.0,1.0);out.uv=uv;return out;
}
@fragment fn extract(in:Out)->@location(0) vec4<f32> {
    let c=textureSampleLevel(source,linear_sampler,in.uv,0.0).rgb;
    let brightness=max(c.r,max(c.g,c.b));
    return vec4(c*max(brightness-settings.effects.y,0.0)/max(brightness,0.0001),1.0);
}
fn blurred(uv:vec2<f32>,axis:vec2<f32>)->vec4<f32> {
    let step=axis/vec2<f32>(textureDimensions(source));
    var c=textureSampleLevel(source,linear_sampler,uv,0.0).rgb*0.227027;
    c+=(textureSampleLevel(source,linear_sampler,uv+step*1.384615,0.0).rgb+textureSampleLevel(source,linear_sampler,uv-step*1.384615,0.0).rgb)*0.316216;
    c+=(textureSampleLevel(source,linear_sampler,uv+step*3.230769,0.0).rgb+textureSampleLevel(source,linear_sampler,uv-step*3.230769,0.0).rgb)*0.070270;
    return vec4(c,1.0);
}
@fragment fn horizontal(in:Out)->@location(0) vec4<f32> {return blurred(in.uv,vec2(2.0,0.0));}
@fragment fn vertical(in:Out)->@location(0) vec4<f32> {return blurred(in.uv,vec2(0.0,2.0));}
// The room's colour at `uv` for the display. Rendered at the frame's size
// or smaller, a plain bilinear read. **Supersampled** (render scale 2), the
// four texels under the output pixel are averaged weighted toward the dark,
// 1 / (1 + brightest channel), as `shell_resolve.wgsl` resolves its samples:
// a plain average in HDR lets one highlight texel outweigh the other three
// and keep its hard edge.
fn room(uv:vec2<f32>)->vec3<f32> {
    let size=vec2<f32>(textureDimensions(source));
    let texels=abs(dpdx(uv).x)*size.x;
    if texels<1.01 {return textureSampleLevel(source,linear_sampler,uv,0.0).rgb;}
    let at=uv*size-vec2(0.5);
    let base=vec2<i32>(floor(at));
    let f=at-floor(at);
    let top=vec2<i32>(size)-vec2(1);
    var sum=vec3(0.0);var weights=0.0;
    for(var j=0;j<2;j+=1){for(var i=0;i<2;i+=1){
        let c=max(textureLoad(source,clamp(base+vec2(i,j),vec2(0),top),0).rgb,vec3(0.0));
        let share=select(1.0-f.x,f.x,i==1)*select(1.0-f.y,f.y,j==1);
        let w=share/(1.0+max(c.r,max(c.g,c.b)));
        sum+=c*w;weights+=w;
    }}
    return sum/max(weights,0.000001);
}
@fragment fn display(in:Out)->@location(0) vec4<f32> {
    var c=(room(in.uv)+textureSampleLevel(bloom,linear_sampler,in.uv,0.0).rgb*settings.effects.z)*exp2(settings.effects.x);
    if settings.lut.w>0.5 {
        let n=settings.lut.x;
        let uvw=clamp((log2(max(c,vec3(0.0000001)))-vec3(settings.lut.y))/(settings.lut.z-settings.lut.y),vec3(0.0),vec3(1.0));
        c=textureSampleLevel(look,linear_sampler,uvw*(n-1.0)/n+vec3(0.5/n),0.0).rgb;
    } else {c=pow(max(c/(vec3(1.0)+c),vec3(0.0)),vec3(1.0/2.2));}
    return vec4(c*(1.0-settings.effects.w),1.0);
}
