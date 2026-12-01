// ============================================================================
// Spielcade 2.0 — AAA Lean PBR WGSL Shader
// Features:
//   - Cook-Torrance GGX Microfacet Specular BRDF (D_GGX, G_Smith, F_Schlick)
//   - Procedural Cyber-Canyon HDR IBL Environment Reflections (zero heavy HDRI download)
//   - Wet-Asphalt Specular Puddle Roughness Modulation (material_id == 0)
//   - Dual Directional Key + Accent Rim Lighting + Dynamic Orbiting Point Light
//   - Baked Vertex AO / Lightmap Cavity Attenuation
//   - ACES Filmic Tone Mapping + Gamma Correction
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    accent_color: vec4<f32>,  // rgb = game accent, w = elapsed time (sec)
    point_light: vec4<f32>,   // xyz = orbiting light pos, w = intensity
};

struct ObjectUniforms {
    model: mat4x4<f32>,
    base_color: vec4<f32>,    // rgb = albedo, a = emissive strength
    pbr_params: vec4<f32>,    // x = metallic, y = roughness, z = material_type, w = unused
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
    // Uniform-scale rigid transform normal rotation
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

/// Procedural studio / cyber-canyon HDR environment cubemap approximation
fn sample_procedural_ibl(r: vec3<f32>, accent: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
    let zenith = vec3<f32>(0.02, 0.03, 0.08);
    let horizon = mix(vec3<f32>(0.09, 0.12, 0.22), accent * 0.55, 0.35);
    let ground = vec3<f32>(0.015, 0.018, 0.028);

    var env = mix(ground, horizon, smoothstep(0.0, 0.5, up));
    env = mix(env, zenith, smoothstep(0.5, 1.0, up));

    // Crisp overhead studio softbox reflections modulated by roughness
    let softbox = pow(max(dot(normalize(r), normalize(vec3<f32>(0.2, 0.92, 0.3))), 0.0), mix(96.0, 6.0, roughness));
    let neon_band = pow(1.0 - abs(r.y), mix(28.0, 3.0, roughness)) * (0.4 + 0.6 * max(r.x, 0.0));
    return env + vec3<f32>(1.1, 1.15, 1.35) * softbox * (1.0 - roughness * 0.65)
               + accent * neon_band * 0.85 * (1.0 - roughness * 0.5);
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
    let n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let accent = frame.accent_color.rgb;
    let time = frame.accent_color.w;

    var albedo = obj.base_color.rgb;
    var metallic = obj.pbr_params.x;
    var roughness = clamp(obj.pbr_params.y, 0.04, 0.98);
    let material_type = obj.pbr_params.z;

    // Material Type 1.0 = Wet-Asphalt Studio Floor with procedural puddle reflections & precision grid
    if (material_type > 0.5 && material_type < 1.5) {
        let p = in.world_pos.xz;
        let puddle = sin(p.x * 0.55 + 0.7) * cos(p.y * 0.48 - 0.4) + 0.5 * sin(p.x * 1.2 - p.y * 1.1);
        let wetness = smoothstep(-0.15, 0.65, puddle);
        roughness = mix(0.46, 0.07, wetness);
        metallic = mix(0.05, 0.35, wetness);

        // Subtle luminous telemetry grid lines baked into asphalt
        let gx = abs(fract(p.x * 0.5) - 0.5);
        let gz = abs(fract(p.y * 0.5) - 0.5);
        let grid_line = smoothstep(0.485, 0.5, max(gx, gz));
        let dist_fade = exp(-dot(p, p) * 0.012);
        albedo = mix(albedo, accent * 0.45, grid_line * dist_fade * 0.55);
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // 1. Key Directional Light (crisp warm overhead)
    let key_dir = normalize(vec3<f32>(0.55, 0.82, 0.45));
    let key_rad = vec3<f32>(2.4, 2.35, 2.25);
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0);

    // 2. Cyber Rim Light (cool accent backlight)
    let rim_dir = normalize(vec3<f32>(-0.75, 0.35, -0.65));
    let rim_rad = accent * 2.1;
    lo += eval_light(n, v, rim_dir, rim_rad, albedo, metallic, roughness, f0);

    // 3. Dynamic Orbiting Point Light (tests real-time dynamic specular response)
    let pl_vec = frame.point_light.xyz - in.world_pos;
    let pl_dist2 = max(dot(pl_vec, pl_vec), 0.25);
    let pl_dir = normalize(pl_vec);
    let pl_rad = mix(accent, vec3<f32>(1.0, 0.28, 0.48), 0.5 + 0.5 * sin(time * 0.8))
                 * (frame.point_light.w / pl_dist2);
    lo += eval_light(n, v, pl_dir, pl_rad, albedo, metallic, roughness, f0);

    // 4. Procedural HDR IBL Specular & Diffuse Ambient modulated by baked AO
    let r = reflect(-v, n);
    let f_ibl = fresnel_schlick(max(dot(n, v), 0.0), f0);
    let env_spec = sample_procedural_ibl(r, accent, roughness);
    let env_diff = sample_procedural_ibl(n, accent, 0.95) * (1.0 - metallic);
    let ambient = (env_diff * albedo * 0.32 + env_spec * f_ibl * (1.0 - roughness * 0.55)) * in.baked_ao;

    // 5. Emissive accent core contribution
    let emissive = albedo * obj.base_color.a;

    // Atmospheric distance fog into Obsidian (#06070B)
    let cam_dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_factor = clamp(1.0 - exp(-cam_dist * 0.032), 0.0, 0.92);
    let fog_color = vec3<f32>(0.014, 0.017, 0.029);

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    // ACES Filmic Tone Mapping + sRGB Gamma
    let mapped = aces_filmic(hdr);
    let gamma = pow(mapped, vec3<f32>(1.0 / 2.2));
    return vec4<f32>(gamma, 1.0);
}
