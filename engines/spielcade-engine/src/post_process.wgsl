// ============================================================================
// Spielcade 2.0 — Multi-Pass HDR Bloom, Nitro Vignette & ACES Filmic Composite
// Passes:
//   1. fs_bright_extract : Soft-knee HDR bright threshold -> Half-Res Bloom A
//   2. fs_blur           : 9-tap Separable Gaussian Blur (H -> V)
//   3. fs_composite      : HDR Scene + Volumetric Bloom + Nitro Speed Vignette
//                          + ACES Filmic Tone Mapping + Exact sRGB Gamma
// ============================================================================

struct PostParams {
    texel_dir: vec4<f32>,  // xy = blur step direction * texel_size, z = bloom_strength, w = nitro_intensity
};

@group(0) @binding(0)
var t_src: texture_2d<f32>;

@group(0) @binding(1)
var s_linear: sampler;

@group(0) @binding(2)
var<uniform> post: PostParams;

@group(1) @binding(0)
var t_bloom: texture_2d<f32>;

struct FullscreenOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> FullscreenOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );
    var out: FullscreenOut;
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_bright_extract(in: FullscreenOut) -> @location(0) vec4<f32> {
    let o = post.texel_dir.xy;
    let c0 = textureSample(t_src, s_linear, in.uv + vec2<f32>(-o.x, -o.y)).rgb;
    let c1 = textureSample(t_src, s_linear, in.uv + vec2<f32>( o.x, -o.y)).rgb;
    let c2 = textureSample(t_src, s_linear, in.uv + vec2<f32>(-o.x,  o.y)).rgb;
    let c3 = textureSample(t_src, s_linear, in.uv + vec2<f32>( o.x,  o.y)).rgb;
    let col = (c0 + c1 + c2 + c3) * 0.25;

    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    let threshold = 0.85;
    let knee = 0.45;
    let soft = clamp(luma - threshold + knee, 0.0, 2.0 * knee);
    let contrib = max(luma - threshold, (soft * soft) / (4.0 * knee + 0.0001)) / max(luma, 0.0001);
    return vec4<f32>(col * clamp(contrib, 0.0, 3.0), 1.0);
}

@fragment
fn fs_blur(in: FullscreenOut) -> @location(0) vec4<f32> {
    let step_uv = post.texel_dir.xy;
    var acc = textureSample(t_src, s_linear, in.uv).rgb * 0.227027;
    acc = acc + textureSample(t_src, s_linear, in.uv + step_uv * 1.384615).rgb * 0.316216;
    acc = acc + textureSample(t_src, s_linear, in.uv - step_uv * 1.384615).rgb * 0.316216;
    acc = acc + textureSample(t_src, s_linear, in.uv + step_uv * 3.230769).rgb * 0.070270;
    acc = acc + textureSample(t_src, s_linear, in.uv - step_uv * 3.230769).rgb * 0.070270;
    return vec4<f32>(acc, 1.0);
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_composite(in: FullscreenOut) -> @location(0) vec4<f32> {
    let nitro = post.texel_dir.w;
    let bloom_strength = post.texel_dir.z;

    // Subtle radial chromatic speed-split under Nitro Overdrive
    let center = in.uv - vec2<f32>(0.5, 0.5);
    let r2 = dot(center, center);
    let ca_shift = center * (nitro * 0.009 * r2);

    var scene_rgb = textureSample(t_src, s_linear, in.uv).rgb;
    if (nitro > 0.02) {
        let sr = textureSample(t_src, s_linear, in.uv + ca_shift).r;
        let sb = textureSample(t_src, s_linear, in.uv - ca_shift).b;
        scene_rgb = vec3<f32>(sr, scene_rgb.g, sb);
    }

    let bloom_rgb = textureSample(t_bloom, s_linear, in.uv).rgb;
    var hdr = scene_rgb + bloom_rgb * (bloom_strength + nitro * 0.18);

    // Cinematic subtle automotive lens vignette
    let vig = 1.0 - smoothstep(0.32, 0.92, r2 * (1.2 + nitro * 0.35)) * (0.28 + nitro * 0.15);
    hdr = hdr * vig;

    // ACES Filmic Tone Mapping + Exact sRGB Gamma Encoding
    let mapped = aces_filmic(hdr * 1.08);
    let gamma = pow(max(mapped, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(gamma, 1.0);
}
