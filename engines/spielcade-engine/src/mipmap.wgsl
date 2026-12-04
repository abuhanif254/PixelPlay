// ============================================================================
// Spielcade Engine v2.0 — Hardware GPU Mipmap Chain Generator (WGSL)
// Generates full mip pyramids on GPU in < 1ms for both WebGPU and WebGL2:
//   - fs_mipmap_srgb   : Linear-space box filter for sRGB Albedo / Emissive
//   - fs_mipmap_linear : Linear 4-tap filter for ORM (AO / Roughness / Metallic)
//   - fs_mipmap_normal : Renormalized tangent-space normal map mip downsampler
// ============================================================================

@group(0) @binding(0)
var t_src: texture_2d<f32>;

@group(0) @binding(1)
var s_src: sampler;

struct MipOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_mipmap(@builtin(vertex_index) vid: u32) -> MipOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );
    var out: MipOut;
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

@fragment
fn fs_mipmap_srgb(in: MipOut) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(t_src));
    let o = vec2<f32>(0.5, 0.5) / max(dims, vec2<f32>(1.0));
    let c0 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x, -o.y));
    let c1 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x, -o.y));
    let c2 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x,  o.y));
    let c3 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x,  o.y));
    let lin = (srgb_to_lin(c0.rgb) + srgb_to_lin(c1.rgb) + srgb_to_lin(c2.rgb) + srgb_to_lin(c3.rgb)) * 0.25;
    let alpha = (c0.a + c1.a + c2.a + c3.a) * 0.25;
    return vec4<f32>(lin_to_srgb(lin), alpha);
}

@fragment
fn fs_mipmap_linear(in: MipOut) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(t_src));
    let o = vec2<f32>(0.5, 0.5) / max(dims, vec2<f32>(1.0));
    let c0 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x, -o.y));
    let c1 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x, -o.y));
    let c2 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x,  o.y));
    let c3 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x,  o.y));
    return (c0 + c1 + c2 + c3) * 0.25;
}

@fragment
fn fs_mipmap_normal(in: MipOut) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(t_src));
    let o = vec2<f32>(0.5, 0.5) / max(dims, vec2<f32>(1.0));
    let n0 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x, -o.y)).xyz * 2.0 - vec3<f32>(1.0);
    let n1 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x, -o.y)).xyz * 2.0 - vec3<f32>(1.0);
    let n2 = textureSample(t_src, s_src, in.uv + vec2<f32>(-o.x,  o.y)).xyz * 2.0 - vec3<f32>(1.0);
    let n3 = textureSample(t_src, s_src, in.uv + vec2<f32>( o.x,  o.y)).xyz * 2.0 - vec3<f32>(1.0);
    let avg = n0 + n1 + n2 + n3;
    let len = max(length(avg), 0.0001);
    let norm = avg / len;
    return vec4<f32>(norm * 0.5 + vec3<f32>(0.5), 1.0);
}
