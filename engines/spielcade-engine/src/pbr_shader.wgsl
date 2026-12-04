// ============================================================================
// Spielcade 2.0 — AAA Lean PBR WGSL Shader (v2 — Cyber-Canyon Ready)
// Features:
//   - Cook-Torrance GGX Microfacet Specular BRDF + Clearcoat Fresnel
//   - Procedural Cyber-Canyon HDR IBL Environment Reflections
//   - 6 Procedural AAA Material Shaders:
//       0.0 = Standard Metallic / Hypercar Clearcoat PBR
//       1.0 = Wet-Asphalt Studio Floor (Foundry Benchmark)
//       2.0 = Cyber-Canyon Monsoon Wet-Asphalt Highway (puddles, ripples, apex stripes)
//       3.0 = Stratified Basalt Canyon Cliffs + Recessed Neon Skyline Spires
//       4.0 = Animated Holographic Energy Gate / Boost Chevron
//       5.0 = Translucent Holographic Ghost Rival Car (screen-dithered Fresnel)
//   - Dual Directional Key + Cyber Rim + Headlight + Tail/Drift Plasma Point Lights
//   - Baked Vertex AO + Atmospheric Canyon Mist + ACES Filmic Tone Mapping
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz = eye, w = fog_density
    accent_color: vec4<f32>,    // rgb = game accent, w = elapsed time (sec)
    point_light: vec4<f32>,     // xyz = primary dynamic light pos, w = intensity
    secondary_light: vec4<f32>, // xyz = secondary light (tail/drift plasma) pos, w = intensity
    secondary_color: vec4<f32>, // rgb = secondary light color, w = nitro_intensity (0..1)
};

struct ObjectUniforms {
    model: mat4x4<f32>,
    base_color: vec4<f32>,    // rgb = albedo, a = emissive strength
    pbr_params: vec4<f32>,    // x = metallic, y = roughness, z = material_type, w = extra
};

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

@group(1) @binding(0)
var<uniform> obj: ObjectUniforms;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) baked_ao: f32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) baked_ao: f32,
};

const PI: f32 = 3.14159265359;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_position = obj.model * vec4<f32>(in.position, 1.0);
    out.world_pos = world_position.xyz;
    out.world_normal = normalize((obj.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.uv = in.uv;
    out.baked_ao = in.baked_ao;
    out.clip_position = frame.view_proj * world_position;
    return out;
}

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = (n_dot_h * n_dot_h) * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 0.00001);
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 0.00001);
}

fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    return geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn eval_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    f0: vec3<f32>,
) -> vec3<f32> {
    let n_dot_l = max(dot(n, l), 0.0);
    if (n_dot_l <= 0.0) {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_h = max(dot(n, h), 0.0);
    let h_dot_v = max(dot(h, v), 0.0);

    let ndf = distribution_ggx(n_dot_h, roughness);
    let g = geometry_smith(n_dot_v, n_dot_l, roughness);
    let f = fresnel_schlick(h_dot_v, f0);

    let spec = (ndf * g * f) / max(4.0 * n_dot_v * n_dot_l, 0.001);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    return (kd * albedo / PI + spec) * radiance * n_dot_l;
}

/// Procedural cyber-canyon twilight HDR cubemap reflection model
fn sample_procedural_ibl(r: vec3<f32>, accent: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
    let zenith = vec3<f32>(0.025, 0.032, 0.095);
    let rose_glow = vec3<f32>(0.85, 0.14, 0.34);
    let horizon_mix = mix(accent * 0.65, rose_glow * 0.55, clamp(r.x * 0.5 + 0.5, 0.0, 1.0));
    let horizon = mix(vec3<f32>(0.08, 0.11, 0.22), horizon_mix, 0.48);
    let ground = vec3<f32>(0.015, 0.018, 0.030);

    var env = mix(ground, horizon, smoothstep(0.0, 0.48, up));
    env = mix(env, zenith, smoothstep(0.48, 1.0, up));

    // Crisp overhead canyon cloud break + cyber gantry strip reflections
    let softbox = pow(max(dot(normalize(r), normalize(vec3<f32>(0.15, 0.94, 0.28))), 0.0), mix(96.0, 5.0, roughness));
    let neon_band = pow(max(1.0 - abs(r.y), 0.0), mix(24.0, 3.0, roughness));
    let gantry_ribbons = pow(max(0.0, sin(r.z * 14.0 + r.x * 6.0)), 6.0) * smoothstep(0.15, 0.65, r.y);

    return env
        + vec3<f32>(1.05, 1.12, 1.35) * softbox * (1.0 - roughness * 0.65)
        + horizon_mix * neon_band * 0.95 * (1.0 - roughness * 0.48)
        + accent * gantry_ribbons * 0.55 * (1.0 - roughness * 0.7);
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
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let accent = frame.accent_color.rgb;
    let time = frame.accent_color.w;
    let nitro = frame.secondary_color.w;

    var albedo = obj.base_color.rgb;
    var emissive_strength = obj.base_color.a;
    var emissive_color = albedo;
    var metallic = obj.pbr_params.x;
    var roughness = clamp(obj.pbr_params.y, 0.04, 0.98);
    let material_type = obj.pbr_params.z;

    // ------------------------------------------------------------------------
    // Material 5.0: Holographic Ghost Rival Car (screen-space dithered Fresnel)
    // ------------------------------------------------------------------------
    if (material_type > 4.5) {
        let fresnel = pow(1.0 - max(dot(n, v), 0.0), 2.3);
        let scan = 0.5 + 0.5 * sin(in.world_pos.y * 28.0 - time * 14.0);
        let px = u32(in.clip_position.x) & 1u;
        let py = u32(in.clip_position.y) & 1u;
        let checker = f32((px + py) & 1u);
        if (fresnel < 0.35 && checker > 0.5 && scan < 0.65) {
            discard;
        }
        let holo = mix(accent, vec3<f32>(0.78, 1.0, 0.0), fresnel) * (0.9 + 1.9 * fresnel + 0.45 * scan);
        let mapped = aces_filmic(holo);
        return vec4<f32>(pow(mapped, vec3<f32>(1.0 / 2.2)), 1.0);
    }

    // ------------------------------------------------------------------------
    // Material 1.0: Wet-Asphalt Studio Floor (Foundry Benchmark)
    // ------------------------------------------------------------------------
    if (material_type > 0.5 && material_type < 1.5) {
        let p = in.world_pos.xz;
        let puddle = sin(p.x * 0.55 + 0.7) * cos(p.y * 0.48 - 0.4) + 0.5 * sin(p.x * 1.2 - p.y * 1.1);
        let wetness = smoothstep(-0.15, 0.65, puddle);
        roughness = mix(0.46, 0.07, wetness);
        metallic = mix(0.05, 0.35, wetness);

        let gx = abs(fract(p.x * 0.5) - 0.5);
        let gz = abs(fract(p.y * 0.5) - 0.5);
        let grid_line = smoothstep(0.485, 0.5, max(gx, gz));
        let dist_fade = exp(-dot(p, p) * 0.012);
        albedo = mix(albedo, accent * 0.45, grid_line * dist_fade * 0.55);
    }

    // ------------------------------------------------------------------------
    // Material 2.0: Cyber-Canyon Monsoon Wet-Asphalt Highway
    //   uv.x in [0..1] across road width, uv.y = meters along track spline
    // ------------------------------------------------------------------------
    if (material_type > 1.5 && material_type < 2.5) {
        let p = in.world_pos.xz;
        let u = in.uv.x;
        let s = in.uv.y;

        // Multi-scale monsoon puddle field with mirror-slick specular pools
        let p1 = sin(p.x * 0.085 + 0.6) * cos(p.y * 0.075 - 0.3);
        let p2 = 0.55 * sin(p.x * 0.21 - p.y * 0.19 + 1.4);
        let p3 = 0.25 * cos(p.x * 0.48 + p.y * 0.52);
        let wetness = smoothstep(-0.10, 0.58, p1 + p2 + p3);

        // Subtle asphalt aggregate variation & tire wear tracks at u=0.30 and u=0.70
        let grain = 0.5 + 0.5 * sin(s * 7.5 + u * 52.0);
        let td1 = (u - 0.30) * 10.0;
        let td2 = (u - 0.70) * 10.0;
        let tire_track = exp(-(td1 * td1)) + exp(-(td2 * td2));

        albedo = vec3<f32>(0.028, 0.034, 0.052) * (0.85 + 0.25 * grain);
        albedo = mix(albedo, vec3<f32>(0.016, 0.020, 0.032), clamp(tire_track * 0.55, 0.0, 0.65));
        roughness = mix(0.46, 0.045, wetness);
        metallic = mix(0.10, 0.50, wetness);

        // Subtle animated raindrop ripple normal perturbation on wet puddles
        let ripple = sin(p.x * 3.8 + time * 5.2) * cos(p.y * 3.8 - time * 4.6) * wetness * 0.022;
        n = normalize(n + vec3<f32>(ripple, 0.0, -ripple));

        // Center dashed electric-cyan racing telemetry stripe
        let center_line = 1.0 - smoothstep(0.008, 0.018, abs(u - 0.5));
        let dash = step(0.42, fract(s * 0.095));
        let center_glow = center_line * dash;

        // Edge apex curbing bands (Left Cyan, Right Crimson-Rose) — strict low < high WGSL smoothstep
        let left_curb = (1.0 - smoothstep(0.042, 0.068, u)) * smoothstep(0.006, 0.022, u);
        let right_curb = smoothstep(0.932, 0.958, u) * (1.0 - smoothstep(0.978, 0.994, u));
        let curb_stripe = 0.45 + 0.55 * step(0.5, fract(s * 0.16));

        // Start/Finish checkered line near s = 0..4m
        let sf_zone = 1.0 - smoothstep(1.8, 3.2, abs(s - 3.0));
        let sf_check = step(0.5, fract(u * 12.0)) * step(0.5, fract(s * 0.85))
                     + (1.0 - step(0.5, fract(u * 12.0))) * (1.0 - step(0.5, fract(s * 0.85)));

        let cyan = accent;
        let rose = vec3<f32>(1.0, 0.18, 0.34);

        albedo = mix(albedo, vec3<f32>(0.92, 0.95, 1.0), sf_zone * sf_check * 0.85);
        emissive_color = cyan * (center_glow * 1.15 + left_curb * curb_stripe * 1.45)
                       + rose * (right_curb * curb_stripe * 1.45)
                       + vec3<f32>(0.78, 1.0, 0.0) * sf_zone * sf_check * 0.55;
        emissive_strength = max(emissive_strength, 1.0);
    }

    // ------------------------------------------------------------------------
    // Material 3.0: Stratified Basalt Canyon Cliffs & Cyber Megastructures
    // ------------------------------------------------------------------------
    if (material_type > 2.5 && material_type < 3.5) {
        let h = in.world_pos.y;
        let strata = 0.5 + 0.5 * sin(h * 0.85 + sin(in.world_pos.x * 0.06 + in.world_pos.z * 0.06) * 2.2);
        let vertical_wet = smoothstep(0.2, 0.85, sin(in.world_pos.x * 0.14 - in.world_pos.z * 0.11));

        albedo = mix(vec3<f32>(0.032, 0.036, 0.056), vec3<f32>(0.078, 0.068, 0.105), strata);
        roughness = mix(0.76, 0.28, vertical_wet * 0.65);
        metallic = 0.14;

        // Luminous cyber-grid horizon window bands etched into tall canyon cliff facades
        let band_y = smoothstep(0.90, 0.98, abs(sin(h * 0.42)));
        let band_x = step(0.35, fract((in.world_pos.x + in.world_pos.z) * 0.045));
        let high_mask = smoothstep(8.0, 18.0, h);
        let window_glow = band_y * band_x * high_mask;

        let tower_tint = mix(accent, vec3<f32>(1.0, 0.22, 0.38), step(0.5, fract(h * 0.11)));
        emissive_color = tower_tint * window_glow * 1.25;
        emissive_strength = max(emissive_strength, 1.0);
    }

    // ------------------------------------------------------------------------
    // Material 4.0: Holographic Checkpoint Arch / Speed Boost Pad
    // ------------------------------------------------------------------------
    if (material_type > 3.5 && material_type < 4.5) {
        let scan = 0.55 + 0.45 * sin(in.uv.y * 24.0 - time * 11.0);
        let fresnel = pow(1.0 - max(dot(n, v), 0.0), 1.8);
        emissive_color = albedo * (1.2 + 1.4 * scan + 1.2 * fresnel);
        emissive_strength = max(obj.base_color.a, 1.35);
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // 1. Key Moonlight / Twilight Rim Directional Light
    let key_dir = normalize(vec3<f32>(0.42, 0.84, 0.34));
    let key_rad = vec3<f32>(1.65, 1.78, 2.15);
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0);

    // 2. Cyber Rim Light (cool accent backlight)
    let rim_dir = normalize(vec3<f32>(-0.72, 0.38, -0.58));
    let rim_rad = accent * (1.8 + 0.6 * nitro);
    lo += eval_light(n, v, rim_dir, rim_rad, albedo, metallic, roughness, f0);

    // 3. Primary Dynamic Point Light (Car Headlight Pool or Orbit Light)
    let pl_vec = frame.point_light.xyz - in.world_pos;
    let pl_dist2 = max(dot(pl_vec, pl_vec), 1.2);
    let pl_dir = normalize(pl_vec);
    let pl_rad = mix(vec3<f32>(0.88, 0.96, 1.0), accent, 0.28) * (frame.point_light.w / pl_dist2);
    lo += eval_light(n, v, pl_dir, pl_rad, albedo, metallic, roughness, f0);

    // 4. Secondary Dynamic Point Light (Tail Lightbar & Drift / Nitro Underbody Glow)
    if (frame.secondary_light.w > 0.01) {
        let sl_vec = frame.secondary_light.xyz - in.world_pos;
        let sl_dist2 = max(dot(sl_vec, sl_vec), 0.65);
        let sl_dir = normalize(sl_vec);
        let sl_rad = frame.secondary_color.rgb * (frame.secondary_light.w / sl_dist2);
        lo += eval_light(n, v, sl_dir, sl_rad, albedo, metallic, roughness, f0);
    }

    // 5. Procedural HDR IBL Specular & Diffuse Ambient modulated by baked AO
    let r = reflect(-v, n);
    let f_ibl = fresnel_schlick(max(dot(n, v), 0.0), f0);
    let env_spec = sample_procedural_ibl(r, accent, roughness);
    let env_diff = sample_procedural_ibl(n, accent, 0.95) * (1.0 - metallic);
    let ambient = (env_diff * albedo * 0.34 + env_spec * f_ibl * (1.0 - roughness * 0.52)) * in.baked_ao;

    // 6. Emissive core / neon strips contribution (valid WGSL statement syntax)
    var emissive = albedo * obj.base_color.a;
    if (material_type > 1.5) {
        emissive = emissive_color * emissive_strength;
    }

    // 7. Atmospheric Distance & Canyon Depth Mist
    let cam_dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = max(frame.camera_pos.w, 0.001);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density), 0.0, 0.90);
    let fog_color = mix(vec3<f32>(0.016, 0.022, 0.048), accent * 0.11, clamp(nitro * 0.4 + 0.14, 0.0, 0.6));

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    // ACES Filmic Tone Mapping + safe sRGB Gamma
    let mapped = aces_filmic(hdr);
    let gamma = pow(max(mapped, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(gamma, 1.0);
}
