// ============================================================================
// Spielcade Engine v2.0 — Quarter-Res Dual-Kawase Bloom + ACES Filmic + FXAA 3.11
// Passes:
//   1. fs_bright_down  : Soft-knee HDR bright threshold + 4-tap box downsample -> 1/4 Res
//   2. fs_kawase_down  : 5-tap Dual-Kawase downsample (1/4 Res -> 1/8 Res)
//   3. fs_kawase_up    : 8-tap Dual-Kawase tent upsample (1/8 Res -> 1/4 Res)
//   4. fs_tonemap_aces : HDR Scene + Bloom + Nitro Speed Cue + ACES Filmic + sRGB + Luma in .a -> LDR
//   5. fs_fxaa         : Crisp FXAA 3.11 edge smoothing (LDR -> Swapchain)
// ============================================================================

struct PostParams {
    texel_dir: vec4<f32>,  // xy = texel size (1/w, 1/h), z = bloom_strength, w = nitro_intensity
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
fn fs_bright_down(in: FullscreenOut) -> @location(0) vec4<f32> {
    let o = post.texel_dir.xy * 1.5;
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
fn fs_kawase_down(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hp = post.texel_dir.xy * 1.25;
    var sum = textureSample(t_src, s_linear, in.uv).rgb * 4.0;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(-hp.x, -hp.y)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>( hp.x, -hp.y)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(-hp.x,  hp.y)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>( hp.x,  hp.y)).rgb;
    return vec4<f32>(sum * 0.125, 1.0);
}

@fragment
fn fs_kawase_up(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hp = post.texel_dir.xy * 1.5;
    var sum = textureSample(t_src, s_linear, in.uv + vec2<f32>(-hp.x * 2.0, 0.0)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>( hp.x * 2.0, 0.0)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(0.0, -hp.y * 2.0)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(0.0,  hp.y * 2.0)).rgb;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(-hp.x, -hp.y)).rgb * 2.0;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>( hp.x, -hp.y)).rgb * 2.0;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>(-hp.x,  hp.y)).rgb * 2.0;
    sum = sum + textureSample(t_src, s_linear, in.uv + vec2<f32>( hp.x,  hp.y)).rgb * 2.0;
    return vec4<f32>(sum / 12.0, 1.0);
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
fn fs_tonemap_aces(in: FullscreenOut) -> @location(0) vec4<f32> {
    let nitro = post.texel_dir.w;
    let bloom_strength = post.texel_dir.z;

    let center = in.uv - vec2<f32>(0.5, 0.5);
    let r2 = dot(center, center);
    let ca_shift = center * (nitro * 0.0085 * r2);

    // Sample unconditionally in uniform control flow for strict WebGPU parity
    let base_rgb = textureSample(t_src, s_linear, in.uv).rgb;
    let shift_r = textureSample(t_src, s_linear, in.uv + ca_shift).r;
    let shift_b = textureSample(t_src, s_linear, in.uv - ca_shift).b;
    let scene_rgb = mix(base_rgb, vec3<f32>(shift_r, base_rgb.g, shift_b), clamp(nitro * 12.0, 0.0, 1.0));

    let bloom_rgb = textureSample(t_bloom, s_linear, in.uv).rgb;
    var hdr = scene_rgb + bloom_rgb * (bloom_strength + nitro * 0.18);

    let vig = 1.0 - smoothstep(0.36, 0.96, r2 * (1.1 + nitro * 0.32)) * (0.14 + nitro * 0.12);
    hdr = hdr * vig;

    let mapped = aces_filmic(hdr * 1.12);
    let gamma = pow(max(mapped, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    // Pack perceptual luma in alpha for single-fetch FXAA 3.11 pass
    let luma = dot(gamma, vec3<f32>(0.299, 0.587, 0.114));
    return vec4<f32>(gamma, luma);
}

@fragment
fn fs_fxaa(in: FullscreenOut) -> @location(0) vec4<f32> {
    let px = post.texel_dir.xy;
    let c_m = textureSample(t_src, s_linear, in.uv);
    let c_nw = textureSample(t_src, s_linear, in.uv + vec2<f32>(-px.x, -px.y));
    let c_ne = textureSample(t_src, s_linear, in.uv + vec2<f32>( px.x, -px.y));
    let c_sw = textureSample(t_src, s_linear, in.uv + vec2<f32>(-px.x,  px.y));
    let c_se = textureSample(t_src, s_linear, in.uv + vec2<f32>( px.x,  px.y));

    let luma_m = c_m.a;
    let luma_nw = c_nw.a;
    let luma_ne = c_ne.a;
    let luma_sw = c_sw.a;
    let luma_se = c_se.a;

    let luma_min = min(luma_m, min(min(luma_nw, luma_ne), min(luma_sw, luma_se)));
    let luma_max = max(luma_m, max(max(luma_nw, luma_ne), max(luma_sw, luma_se)));
    let luma_range = luma_max - luma_min;

    // Compute gradient direction across edge
    var dir = vec2<f32>(
        -((luma_nw + luma_ne) - (luma_sw + luma_se)),
        ((luma_nw + luma_sw) - (luma_ne + luma_se))
    );
    let dir_reduce = max((luma_nw + luma_ne + luma_sw + luma_se) * 0.03125, 0.0078125);
    let rcp_dir_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);
    dir = clamp(dir * rcp_dir_min, vec2<f32>(-6.0), vec2<f32>(6.0)) * px;

    let rgb_a = 0.5 * (
        textureSample(t_src, s_linear, in.uv + dir * (1.0 / 3.0 - 0.5)).rgb +
        textureSample(t_src, s_linear, in.uv + dir * (2.0 / 3.0 - 0.5)).rgb
    );
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        textureSample(t_src, s_linear, in.uv + dir * -0.5).rgb +
        textureSample(t_src, s_linear, in.uv + dir *  0.5).rgb
    );
    let luma_b = dot(rgb_b, vec3<f32>(0.299, 0.587, 0.114));

    var fxaa_rgb = rgb_b;
    if (luma_b < luma_min || luma_b > luma_max) {
        fxaa_rgb = rgb_a;
    }

    // Preserve razor-sharp texture detail on low-contrast flat regions
    let edge_mask = step(max(0.045, luma_max * 0.11), luma_range);
    let out_rgb = mix(c_m.rgb, fxaa_rgb, edge_mask);
    return vec4<f32>(out_rgb, 1.0);
}
