// ============================================================================
// Spielcade Engine v2.0 — Hardware-Textured Tangent-Space PBR WGSL Shader
// Zero per-pixel procedural FBM loops — samples real GPU mipmapped PBR maps:
//   @group(2) @binding(0) t_albedo   (sRGB Base Color)
//   @group(2) @binding(1) t_normal   (Linear Tangent-Space OpenGL Normal Map)
//   @group(2) @binding(2) t_orm      (R=AO, G=Roughness, B=Metallic, A=Wetness)
//   @group(2) @binding(3) t_emissive (sRGB Emissive Mask)
//   @group(2) @binding(4) s_material (Anisotropic Trilinear Repeat Sampler)
//   @group(2) @binding(5) mat        (MaterialUniforms)
//
// Shader Modes (`mat.emissive_flags.w`):
//   0.0 = Standard Textured PBR (basalt cliffs, gantries, car paint, carbon, rims)
//   1.0 = Wet-Asphalt Studio Floor (Foundry Benchmark grid overlay)
//   2.0 = Monsoon Wet-Asphalt Highway (textured tarmac + painted markings + car AO)
//   3.0 = High-HDR Holographic Checkpoint Arch / Speed Boost Pad
//   4.0 = Translucent Screen-Dithered Fresnel Ghost Rival Car
//   5.0 = Brushed Dark-Steel Guardrail with Thin Embedded Neon Guide Strip
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz = eye, w = fog_density
    accent_color: vec4<f32>,    // rgb = game accent, w = elapsed time (sec)
    point_light: vec4<f32>,     // xyz = car headlight pool / primary light, w = intensity
    secondary_light: vec4<f32>, // xyz = tail / drift plasma glow, w = intensity
    secondary_color: vec4<f32>, // rgb = secondary light color, w = nitro_intensity (0..1)
    car_shadow: vec4<f32>,      // xyz = player car pos, w = car yaw_rad
};

struct ObjectUniforms {
    model: mat4x4<f32>,
    base_color: vec4<f32>,    // rgb = albedo tint, a = emissive strength (HDR)
    pbr_params: vec4<f32>,    // x = metallic_mul, y = roughness_mul, z = legacy_mode, w = clearcoat
};

struct MaterialUniforms {
    uv_scale_offset: vec4<f32>, // xy = UV tiling scale, zw = UV offset
    factors: vec4<f32>,         // x = normal_strength, y = roughness_mul, z = metallic_mul, w = wetness_boost
    emissive_flags: vec4<f32>,  // rgb = emissive tint, a = shader_mode
};

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

@group(1) @binding(0)
var<uniform> obj: ObjectUniforms;

@group(2) @binding(0)
var t_albedo: texture_2d<f32>;

@group(2) @binding(1)
var t_normal: texture_2d<f32>;

@group(2) @binding(2)
var t_orm: texture_2d<f32>;

@group(2) @binding(3)
var t_emissive: texture_2d<f32>;

@group(2) @binding(4)
var s_material: sampler;

@group(2) @binding(5)
var<uniform> mat: MaterialUniforms;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1_ao: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) world_tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1_ao: vec2<f32>,
};

const PI: f32 = 3.14159265359;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_position = obj.model * vec4<f32>(in.position, 1.0);
    out.world_pos = world_position.xyz;
    out.world_normal = normalize((obj.model * vec4<f32>(in.normal, 0.0)).xyz);
    let wt = (obj.model * vec4<f32>(in.tangent.xyz, 0.0)).xyz;
    let wt_len = max(length(wt), 0.0001);
    out.world_tangent = vec4<f32>(wt / wt_len, in.tangent.w);
    out.uv = in.uv;
    out.uv1_ao = in.uv1_ao;
    out.clip_position = frame.view_proj * world_position;
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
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
    let t = clamp(1.0 - cos_theta, 0.0, 1.0);
    let t2 = t * t;
    return f0 + (vec3<f32>(1.0) - f0) * (t2 * t2 * t);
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
    clearcoat: f32,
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

    var spec = (ndf * g * f) / max(4.0 * n_dot_v * n_dot_l, 0.001);

    if (clearcoat > 0.01) {
        let cc_ndf = distribution_ggx(n_dot_h, 0.055);
        let cc_f = fresnel_schlick(h_dot_v, vec3<f32>(0.04));
        spec = spec + cc_ndf * cc_f * clearcoat * 0.24;
    }

    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    return (kd * albedo / PI + spec) * radiance * n_dot_l;
}

/// Fast HDR twilight environment reflection response (replaced by Split-Sum IBL cubemap in Milestone 3)
fn sample_env_ibl(r: vec3<f32>, accent: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
    let zenith = vec3<f32>(0.038, 0.058, 0.125);
    let cloud_band = vec3<f32>(0.22, 0.30, 0.44);
    let canyon_glow = mix(accent * 0.72, vec3<f32>(0.92, 0.16, 0.30) * 0.55, clamp(r.x * 0.5 + 0.5, 0.0, 1.0));
    let horizon = mix(cloud_band * 0.62, canyon_glow, 0.42);
    let ground = vec3<f32>(0.014, 0.019, 0.032);

    var env = mix(ground, horizon, smoothstep(0.0, 0.46, up));
    env = mix(env, cloud_band, smoothstep(0.46, 0.68, up) * 0.48);
    env = mix(env, zenith, smoothstep(0.62, 1.0, up));

    let moon_dir = normalize(vec3<f32>(0.25, 0.88, 0.40));
    let sky_break = pow(max(dot(r, moon_dir), 0.0), mix(64.0, 4.0, roughness));
    let arch_streaks = pow(max(0.0, sin(r.z * 10.0 + r.x * 4.5)), 6.0) * smoothstep(0.04, 0.48, r.y);
    let horizon_sheen = pow(max(1.0 - abs(r.y), 0.0), mix(16.0, 2.5, roughness));

    return env
        + vec3<f32>(0.86, 0.96, 1.25) * sky_break * (1.0 - roughness * 0.65)
        + canyon_glow * horizon_sheen * 0.78 * (1.0 - roughness * 0.50)
        + accent * arch_streaks * 0.82 * (1.0 - roughness * 0.72);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample all GPU PBR maps unconditionally in uniform control flow (strict WebGPU compliance!)
    let tiled_uv = in.uv * mat.uv_scale_offset.xy + mat.uv_scale_offset.zw;
    let albedo_sample = textureSample(t_albedo, s_material, tiled_uv);
    let normal_sample = textureSample(t_normal, s_material, tiled_uv).xyz;
    let orm_sample = textureSample(t_orm, s_material, tiled_uv);
    let emissive_sample = textureSample(t_emissive, s_material, tiled_uv).rgb;

    let n_geo = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let accent = frame.accent_color.rgb;
    let time = frame.accent_color.w;
    let nitro = frame.secondary_color.w;
    let mode = mat.emissive_flags.w;

    // Mode 4.0: Translucent Screen-Dithered Fresnel Ghost Rival Car
    if (mode > 3.5 && mode < 4.5) {
        let fresnel = pow(max(1.0 - max(dot(n_geo, v), 0.0), 0.0), 2.1);
        let scan = 0.5 + 0.5 * sin(in.world_pos.y * 30.0 - time * 15.0);
        let px = u32(in.clip_position.x) & 1u;
        let py = u32(in.clip_position.y) & 1u;
        let checker = f32((px + py) & 1u);
        if (fresnel < 0.36 && checker > 0.5 && scan < 0.62) {
            discard;
        }
        let holo = mix(accent, vec3<f32>(0.78, 1.0, 0.0), fresnel) * (0.95 + 2.4 * fresnel + 0.5 * scan);
        return vec4<f32>(holo, 1.0);
    }

    // MikkTSpace Tangent-Space Normal Map perturbation (zero procedural FBM!)
    let t_raw = in.world_tangent.xyz - n_geo * dot(n_geo, in.world_tangent.xyz);
    let t_len = length(t_raw);
    var t_vec = vec3<f32>(1.0, 0.0, 0.0);
    if (t_len > 0.0001) {
        t_vec = t_raw / t_len;
    }
    let b_vec = cross(n_geo, t_vec) * in.world_tangent.w;
    let map_n = normal_sample * 2.0 - vec3<f32>(1.0);
    let n_strength = mat.factors.x;
    let ts_n = normalize(vec3<f32>(map_n.x * n_strength, map_n.y * n_strength, max(map_n.z, 0.001)));
    var n = normalize(t_vec * ts_n.x + b_vec * ts_n.y + n_geo * ts_n.z);

    // Base PBR material channels driven by GPU-mipmapped Albedo + opaque glTF 2.0 ORM maps
    var albedo = obj.base_color.rgb * srgb_to_linear(albedo_sample.rgb);
    var contact_ao = in.uv1_ao.x * orm_sample.r;
    var roughness = clamp(obj.pbr_params.y * orm_sample.g * mat.factors.y, 0.035, 0.98);
    var metallic = clamp(obj.pbr_params.x * orm_sample.b * mat.factors.z, 0.0, 0.98);
    // Derive standing-water/rain-streak wetness directly from low roughness basins (0.04..0.34)
    let wetness = clamp((1.0 - smoothstep(0.08, 0.36, orm_sample.g)) * mat.factors.w, 0.0, 1.0);
    var clearcoat = clamp(max(obj.pbr_params.w, wetness), 0.0, 1.0);
    var emissive = srgb_to_linear(emissive_sample) * mat.emissive_flags.rgb + obj.base_color.rgb * obj.base_color.a;

    // Mode 1.0: Foundry Benchmark Studio Floor grid overlay
    if (mode > 0.5 && mode < 1.5) {
        let p = in.world_pos.xz;
        let gx = abs(fract(p.x * 0.5) - 0.5);
        let gz = abs(fract(p.y * 0.5) - 0.5);
        let grid_line = smoothstep(0.485, 0.5, max(gx, gz));
        let dist_fade = exp(-dot(p, p) * 0.012);
        albedo = mix(albedo, accent * 0.45, grid_line * dist_fade * 0.55);
    }

    // Mode 2.0: Monsoon Wet-Asphalt Highway Markings + Puddle Ripples + Car Contact AO
    if (mode > 1.5 && mode < 2.5) {
        let u = in.uv.x;
        let s = in.uv.y;
        let p = in.world_pos.xz;

        // Subtle animated raindrop ripple strictly inside ORM standing-water puddles
        let ripple = sin(p.x * 5.2 + time * 7.0) * cos(p.y * 5.2 - time * 6.0) * wetness * 0.016;
        n = normalize(n + vec3<f32>(ripple, 0.0, -ripple));

        // Subtle tire wear polish along u = 0.28 and u = 0.72
        let td1 = (u - 0.28) * 9.0;
        let td2 = (u - 0.72) * 9.0;
        let tire_track = clamp(exp(-(td1 * td1)) + exp(-(td2 * td2)), 0.0, 1.0);
        albedo = albedo * (1.0 - tire_track * 0.18);
        roughness = clamp(roughness * (1.0 - tire_track * 0.14), 0.035, 0.98);

        // Weathered painted highway lane markings modulated by asphalt AO
        let center_dash = (1.0 - smoothstep(0.005, 0.011, abs(u - 0.5))) * step(0.46, fract(s * 0.085));
        let left_line = (1.0 - smoothstep(0.036, 0.048, u)) * smoothstep(0.024, 0.032, u);
        let right_line = smoothstep(0.952, 0.964, u) * (1.0 - smoothstep(0.968, 0.976, u));
        let paint_wear = 0.62 + 0.38 * orm_sample.r;

        albedo = mix(albedo, vec3<f32>(0.50, 0.62, 0.74), (center_dash + left_line) * paint_wear * 0.72);
        albedo = mix(albedo, vec3<f32>(0.72, 0.44, 0.18), right_line * paint_wear * 0.68);

        // Crisp weathered motorsport Start/Finish checkered line near s = 3.5..5.2m
        let sf_zone = 1.0 - smoothstep(0.85, 1.25, abs(s - 4.2));
        let sf_check = step(0.5, fract(u * 18.0)) * step(0.5, fract(s * 1.15))
                     + (1.0 - step(0.5, fract(u * 18.0))) * (1.0 - step(0.5, fract(s * 1.15)));
        albedo = mix(albedo, vec3<f32>(0.48, 0.52, 0.58), sf_zone * sf_check * paint_wear * 0.72);

        // Subtle reflective road cat's-eye studs
        let stud_pulse = step(0.92, fract(s * 0.16));
        emissive = emissive
            + accent * (left_line * stud_pulse * 1.6 + center_dash * 0.16)
            + vec3<f32>(1.0, 0.18, 0.30) * (right_line * stud_pulse * 1.6)
            + vec3<f32>(0.78, 1.0, 0.0) * sf_zone * sf_check * 0.12;

        // Grounded Soft Elliptical Under-Car Contact Shadow
        let car_delta = in.world_pos.xz - frame.car_shadow.xz;
        let cy = cos(frame.car_shadow.w);
        let sy = sin(frame.car_shadow.w);
        let local_x = car_delta.x * cy - car_delta.y * sy;
        let local_z = car_delta.x * sy + car_delta.y * cy;
        let ellip = (local_x * local_x) / (1.35 * 1.35) + (local_z * local_z) / (2.75 * 2.75);
        let car_ao = mix(0.14, 1.0, smoothstep(0.55, 1.45, ellip));
        contact_ao = contact_ao * car_ao;
    }

    // Mode 3.0: High-HDR Holographic Checkpoint Arch / Speed Boost Pad
    if (mode > 2.5 && mode < 3.5) {
        let scan = 0.65 + 0.35 * sin(in.uv.y * 22.0 - time * 10.0);
        let fresnel = pow(max(1.0 - max(dot(n_geo, v), 0.0), 0.0), 1.6);
        emissive = obj.base_color.rgb * (1.8 + 1.4 * scan + 1.5 * fresnel) * max(obj.base_color.a, 1.4);
    }

    // Mode 5.0: Textured Brushed Dark-Steel Guardrail with Thin Embedded Neon Guide Strip
    if (mode > 4.5 && mode < 5.5) {
        let strip = smoothstep(0.68, 0.75, in.uv.x) * (1.0 - smoothstep(0.81, 0.88, in.uv.x));
        let rail_neon = mat.emissive_flags.rgb;
        albedo = mix(albedo, rail_neon, strip);
        metallic = mix(metallic, 0.10, strip);
        roughness = mix(roughness, 0.12, strip);
        emissive = rail_neon * strip * 2.6;
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // 1. Key Cold Monsoon Moonlight Directional Light
    let key_dir = normalize(vec3<f32>(0.36, 0.86, 0.36));
    let key_rad = vec3<f32>(1.65, 1.88, 2.35);
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0, clearcoat);

    // 2. Canyon Atmospheric Rim Light
    let rim_dir = normalize(vec3<f32>(-0.70, 0.38, -0.60));
    let rim_rad = accent * (1.15 + 0.55 * nitro);
    lo = lo + eval_light(n, v, rim_dir, rim_rad, albedo, metallic, roughness, f0, clearcoat);

    // 3. Primary Dynamic Point Light (Car Headlight Pool illuminating textured asphalt & cliffs)
    let pl_vec = frame.point_light.xyz - in.world_pos;
    let pl_dist2 = max(dot(pl_vec, pl_vec), 1.5);
    let pl_dir = normalize(pl_vec);
    let pl_rad = mix(vec3<f32>(0.92, 0.97, 1.06), accent, 0.16) * (frame.point_light.w / pl_dist2);
    lo = lo + eval_light(n, v, pl_dir, pl_rad, albedo, metallic, roughness, f0, clearcoat);

    // 4. Secondary Dynamic Point Light (Tail Lightbar & Drift/Nitro Glow)
    if (frame.secondary_light.w > 0.01) {
        let sl_vec = frame.secondary_light.xyz - in.world_pos;
        let sl_dist2 = max(dot(sl_vec, sl_vec), 0.75);
        let sl_dir = normalize(sl_vec);
        let sl_rad = frame.secondary_color.rgb * (frame.secondary_light.w / sl_dist2);
        lo = lo + eval_light(n, v, sl_dir, sl_rad, albedo, metallic, roughness, f0, clearcoat);
    }

    // 5. HDR IBL Specular & Clearcoat Reflection modulated by baked + texture AO
    let r = reflect(-v, n);
    let n_dot_v = max(dot(n, v), 0.0);
    let f_ibl = fresnel_schlick(n_dot_v, f0);
    let env_spec = sample_env_ibl(r, accent, roughness);
    let env_diff = sample_env_ibl(n, accent, 0.94) * (1.0 - metallic);
    var cc_env = vec3<f32>(0.0);
    if (clearcoat > 0.01) {
        let cc_f = fresnel_schlick(n_dot_v, vec3<f32>(0.04));
        cc_env = sample_env_ibl(r, accent, 0.05) * cc_f * clearcoat * 0.78;
    }
    let ambient = (env_diff * albedo * 0.42 + env_spec * f_ibl * (1.0 - roughness * 0.42) + cc_env) * contact_ao;

    // 6. Volumetric Monsoon Canyon Mist blending cleanly into Early-Z Skybox
    let cam_dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = max(frame.camera_pos.w, 0.001);
    let height_mist = exp(-max(in.world_pos.y + 4.0, 0.0) * 0.025);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density * (0.72 + 0.52 * height_mist)), 0.0, 0.88);
    let fog_color = mix(vec3<f32>(0.052, 0.074, 0.125), accent * 0.14, clamp(nitro * 0.35 + 0.10, 0.0, 0.55));

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    return vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
}
