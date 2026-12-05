// ============================================================================
// Spielcade Engine v2.0 — Startup GPU Split-Sum HDR IBL Baker (WGSL)
// Runs once at initialization (< 4ms) across both WebGPU and WebGL2:
//   1. fs_bake_env_face        : Renders stormy monsoon dusk canyon HDR cubemap
//   2. fs_bake_irradiance_face : Cosine-weighted diffuse irradiance cubemap (32x32)
//   3. fs_bake_prefilter_face  : GGX importance-sampled 5-mip specular cubemap (128x128)
//   4. fs_bake_brdf_lut        : Karis Split-Sum 2D BRDF Integration LUT (128x128)
// ============================================================================

struct BakeParams {
    face_rough: vec4<f32>, // x = cubemap face (0..5), y = roughness (0..1), z/w = accent.rg
    accent_b: vec4<f32>,   // x = accent.b
};

@group(0) @binding(0)
var<uniform> bake: BakeParams;

@group(1) @binding(0)
var t_env: texture_cube<f32>;

@group(1) @binding(1)
var s_env: sampler;

struct FullscreenOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

const PI: f32 = 3.14159265359;

@vertex
fn vs_bake(@builtin(vertex_index) vid: u32) -> FullscreenOut {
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

/// Converts cubemap face index (0..5) and UV (0..1) into a normalized 3D world direction.
fn cube_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let a = uv.x * 2.0 - 1.0;
    let b = 1.0 - uv.y * 2.0;
    if (face == 0u) {
        return normalize(vec3<f32>(1.0, b, -a));
    }
    if (face == 1u) {
        return normalize(vec3<f32>(-1.0, b, a));
    }
    if (face == 2u) {
        return normalize(vec3<f32>(a, 1.0, -b));
    }
    if (face == 3u) {
        return normalize(vec3<f32>(a, -1.0, b));
    }
    if (face == 4u) {
        return normalize(vec3<f32>(a, b, 1.0));
    }
    return normalize(vec3<f32>(-a, b, -1.0));
}

fn radical_inverse_vdc(bits_in: u32) -> f32 {
    var bits = (bits_in << 16u) | (bits_in >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return f32(bits) * 2.3283064365386963e-10;
}

fn hammersley(i: u32, n: u32) -> vec2<f32> {
    return vec2<f32>(f32(i) / f32(n), radical_inverse_vdc(i));
}

fn importance_sample_ggx(xi: vec2<f32>, n: vec3<f32>, roughness: f32) -> vec3<f32> {
    let a = roughness * roughness;
    let phi = 2.0 * PI * xi.x;
    let cos_theta = sqrt((1.0 - xi.y) / max(1.0 + (a * a - 1.0) * xi.y, 0.0001));
    let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));

    let h_tan = vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);

    var up = vec3<f32>(0.0, 0.0, 1.0);
    if (abs(n.z) >= 0.999) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent = normalize(cross(up, n));
    let bitangent = cross(n, tangent);
    return normalize(tangent * h_tan.x + bitangent * h_tan.y + n * h_tan.z);
}

fn hash2_env(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((p3.x + p3.y) * p3.z);
}

fn noise_env(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2_env(i);
    let b = hash2_env(i + vec2<f32>(1.0, 0.0));
    let c = hash2_env(i + vec2<f32>(0.0, 1.0));
    let d = hash2_env(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

/// Pass 1: Bake Rich Monsoon Dusk Canyon HDR Environment Cubemap (128x128 per face)
@fragment
fn fs_bake_env_face(in: FullscreenOut) -> @location(0) vec4<f32> {
    let face = u32(bake.face_rough.x + 0.5);
    let dir = cube_dir(face, in.uv);
    let accent = vec3<f32>(bake.face_rough.z, bake.face_rough.w, bake.accent_b.x);

    let elev = clamp(dir.y, -1.0, 1.0);
    let key_dir = normalize(vec3<f32>(0.52, 0.56, 0.64));
    let sun_dot = max(dot(dir, key_dir), 0.0);
    let sun_side = clamp(dot(dir.xz, normalize(key_dir.xz)) * 0.5 + 0.5, 0.0, 1.0);

    // Rich Golden-Hour Sunset under Storm Clouds HDR Environment (drives automotive clearcoat + wet puddle reflections!)
    let zenith = vec3<f32>(0.045, 0.088, 0.22);
    let mid_sky = mix(vec3<f32>(0.14, 0.21, 0.36), vec3<f32>(0.38, 0.24, 0.22), sun_side);
    let horizon_canyon = mix(vec3<f32>(0.24, 0.32, 0.46), vec3<f32>(1.15, 0.50, 0.20), pow(sun_side, 1.4));
    let ground = vec3<f32>(0.032, 0.036, 0.048);

    var col = mix(ground, horizon_canyon, smoothstep(-0.22, 0.06, elev));
    col = mix(col, mid_sky, smoothstep(0.02, 0.40, elev));
    col = mix(col, zenith, smoothstep(0.36, 0.92, elev));

    // Bright cloud breaks & warm sunset-lit storm cloud bellies for crisp car paint reflections
    if (dir.y > 0.0) {
        let uv_c = dir.xz / (dir.y + 0.28);
        let n1 = noise_env(uv_c * 1.8) * 0.6 + noise_env(uv_c * 4.2) * 0.4;
        let cloud_lit = smoothstep(0.35, 0.82, n1) * smoothstep(0.0, 0.26, dir.y);
        let cloud_tint = mix(vec3<f32>(0.42, 0.52, 0.72), vec3<f32>(1.05, 0.58, 0.28), sun_side);
        col = mix(col, cloud_tint, cloud_lit * 0.52);
    }

    // Primary HDR Golden-Hour Sun specular source matching directional CSM key light (0.52, 0.56, 0.64)
    col = col + vec3<f32>(4.2, 2.8, 1.45) * pow(sun_dot, 36.0);
    col = col + vec3<f32>(1.15, 0.62, 0.26) * pow(sun_dot, 5.0) * 0.55;

    // Subtle warm highway overhead sodium lamp specular streaks reflected across curved clearcoat & puddles
    let strip_band = smoothstep(0.08, 0.50, dir.y) * (1.0 - smoothstep(0.68, 0.92, dir.y));
    let lamp_wave = pow(max(0.0, cos(dir.z * 9.0 - dir.x * 11.0)), 18.0);
    let sky_break = pow(max(0.0, sin(dir.z * 11.0 + dir.x * 6.0)), 14.0);
    col = col + vec3<f32>(1.0, 0.76, 0.42) * lamp_wave * strip_band * 1.35;
    col = col + mix(vec3<f32>(0.72, 0.84, 1.0), accent, 0.15) * sky_break * strip_band * 0.95;

    // Warm golden horizon reflection band
    let horiz = exp(-abs(dir.y) * 8.5);
    col = col + horizon_canyon * horiz * 0.55;

    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}

/// Pass 2: Bake Cosine-Weighted Diffuse Irradiance Cubemap (32x32 per face)
@fragment
fn fs_bake_irradiance_face(in: FullscreenOut) -> @location(0) vec4<f32> {
    let face = u32(bake.face_rough.x + 0.5);
    let n = cube_dir(face, in.uv);

    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(n.y) > 0.99) {
        up = vec3<f32>(0.0, 0.0, 1.0);
    }
    let right = normalize(cross(up, n));
    let ortho_up = cross(n, right);

    var irr = vec3<f32>(0.0);
    var samples = 0.0;
    let delta_phi = 0.392699;   // PI / 8 (16 azimuth steps)
    let delta_theta = 0.261799; // PI / 12 (6 elevation steps)

    for (var p = 0; p < 16; p = p + 1) {
        let phi = f32(p) * delta_phi;
        let cp = cos(phi);
        let sp = sin(phi);
        for (var t = 0; t < 6; t = t + 1) {
            let theta = (f32(t) + 0.5) * delta_theta;
            let st = sin(theta);
            let ct = cos(theta);
            let tan_sample = vec3<f32>(st * cp, st * sp, ct);
            let sample_vec = tan_sample.x * right + tan_sample.y * ortho_up + tan_sample.z * n;
            irr = irr + textureSampleLevel(t_env, s_env, sample_vec, 0.0).rgb * ct * st;
            samples = samples + 1.0;
        }
    }
    irr = PI * irr / max(samples, 1.0);
    return vec4<f32>(irr, 1.0);
}

/// Pass 3: Bake Prefiltered Specular Environment Cubemap (5 Roughness Mips)
@fragment
fn fs_bake_prefilter_face(in: FullscreenOut) -> @location(0) vec4<f32> {
    let face = u32(bake.face_rough.x + 0.5);
    let roughness = clamp(bake.face_rough.y, 0.02, 1.0);
    let n = cube_dir(face, in.uv);
    let r = n;
    let v = r;

    const SAMPLE_COUNT: u32 = 32u;
    var total_weight = 0.0;
    var prefiltered = vec3<f32>(0.0);

    for (var i = 0u; i < SAMPLE_COUNT; i = i + 1u) {
        let xi = hammersley(i, SAMPLE_COUNT);
        let h = importance_sample_ggx(xi, n, roughness);
        let l = normalize(2.0 * dot(v, h) * h - v);
        let n_dot_l = max(dot(n, l), 0.0);
        if (n_dot_l > 0.0) {
            prefiltered = prefiltered + textureSampleLevel(t_env, s_env, l, 0.0).rgb * n_dot_l;
            total_weight = total_weight + n_dot_l;
        }
    }
    prefiltered = prefiltered / max(total_weight, 0.0001);
    return vec4<f32>(prefiltered, 1.0);
}

fn g_schlick_ibl(n_dot_v: f32, roughness: f32) -> f32 {
    let k = (roughness * roughness) * 0.5;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 0.0001);
}

fn g_smith_ibl(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    return g_schlick_ibl(n_dot_v, roughness) * g_schlick_ibl(n_dot_l, roughness);
}

/// Pass 4: Bake 2D Split-Sum BRDF Integration LUT (128x128 Rgba8Unorm)
@fragment
fn fs_bake_brdf_lut(in: FullscreenOut) -> @location(0) vec4<f32> {
    let n_dot_v = max(in.uv.x, 0.001);
    let roughness = max(in.uv.y, 0.02);

    let v = vec3<f32>(sqrt(max(1.0 - n_dot_v * n_dot_v, 0.0)), 0.0, n_dot_v);
    let n = vec3<f32>(0.0, 0.0, 1.0);

    var a_sum = 0.0;
    var b_sum = 0.0;
    const SAMPLE_COUNT: u32 = 48u;

    for (var i = 0u; i < SAMPLE_COUNT; i = i + 1u) {
        let xi = hammersley(i, SAMPLE_COUNT);
        let h = importance_sample_ggx(xi, n, roughness);
        let l = normalize(2.0 * dot(v, h) * h - v);

        let n_dot_l = max(l.z, 0.0);
        let n_dot_h = max(h.z, 0.0);
        let v_dot_h = max(dot(v, h), 0.0);

        if (n_dot_l > 0.0) {
            let g = g_smith_ibl(n_dot_v, n_dot_l, roughness);
            let g_vis = (g * v_dot_h) / max(n_dot_h * n_dot_v, 0.0001);
            let t = clamp(1.0 - v_dot_h, 0.0, 1.0);
            let t2 = t * t;
            let fc = t2 * t2 * t;
            a_sum = a_sum + (1.0 - fc) * g_vis;
            b_sum = b_sum + fc * g_vis;
        }
    }

    let scale = clamp(a_sum / f32(SAMPLE_COUNT), 0.0, 1.0);
    let bias = clamp(b_sum / f32(SAMPLE_COUNT), 0.0, 1.0);
    return vec4<f32>(scale, bias, 0.0, 1.0);
}
