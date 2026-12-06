// ============================================================================
// Spielcade Engine v2.0 — AAA Tangent PBR + 2-Cascade PCF Shadows +
// Split-Sum HDR IBL + 32-Light Dynamic Array (Point & Headlight Spotlights)
//
// Bind Groups:
//   @group(0) : FrameUniforms (camera, time, fog, car shadow)
//   @group(1) : ObjectUniforms (model matrix, base tint, PBR multipliers)
//   @group(2) : Material Textures (t_albedo, t_normal, t_orm, t_emissive, sampler, mat)
//   @group(3) : Lighting & Shadows (32-light UBO, 2-Cascade Depth Atlas, Split-Sum IBL)
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz = eye, w = fog_density
    accent_color: vec4<f32>,    // rgb = game accent, w = elapsed time (sec)
    point_light: vec4<f32>,     // xyz = primary dynamic light pos, w = intensity
    secondary_light: vec4<f32>, // xyz = tail / drift plasma glow, w = intensity
    secondary_color: vec4<f32>, // rgb = secondary light color, w = nitro_intensity (0..1)
    car_shadow: vec4<f32>,      // xyz = player car pos, w = car yaw_rad
    wind_env: vec4<f32>,        // xy = world wind_xz (m/s), z = time_of_day_hours (0..24), w = weather_wetness (0..1)
    sun_dir_cloud: vec4<f32>,   // xyz = normalized sun/moon key light dir, w = cloud_cover (0..1)
    sun_color_night: vec4<f32>, // rgb = linear HDR sun/moon radiance, w = night_lights_factor (0..1)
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

struct DynamicLight {
    pos_range: vec4<f32>,    // xyz = world pos, w = inv_range
    color_int: vec4<f32>,    // rgb = linear HDR color, w = intensity
    dir_cone: vec4<f32>,     // xyz = normalized spotlight dir (0 => point light), w = cos_outer
    spot_params: vec4<f32>,  // x = inv_cone_span, yzw = reserved
};

struct LightingUniforms {
    shadow_vp_near: mat4x4<f32>,
    shadow_vp_far: mat4x4<f32>,
    shadow_params: vec4<f32>, // x = split_dist, y = inv_atlas_w, z = inv_atlas_h, w = shadow_strength
    light_meta: vec4<u32>,    // x = active_light_count (0..32)
    lights: array<DynamicLight, 32>,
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

@group(3) @binding(0)
var<uniform> lighting: LightingUniforms;

@group(3) @binding(1)
var t_shadow: texture_depth_2d;

@group(3) @binding(2)
var s_shadow: sampler_comparison;

@group(3) @binding(3)
var t_irradiance: texture_cube<f32>;

@group(3) @binding(4)
var t_prefilter: texture_cube<f32>;

@group(3) @binding(5)
var t_brdf_lut: texture_2d<f32>;

@group(3) @binding(6)
var s_ibl: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1_ao: vec2<f32>,
};

struct InstanceInput {
    @location(5) m0: vec4<f32>,
    @location(6) m1: vec4<f32>,
    @location(7) m2: vec4<f32>,
    @location(8) m3: vec4<f32>,
    @location(9) tint_emissive: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) world_tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1_ao: vec2<f32>,
    @location(5) inst_tint: vec4<f32>,
};

const PI: f32 = 3.14159265359;

/// Zero-CPU-cost GPU vertex animation for foliage wind sway (modes 9.0, 14.0),
/// fluttering roadside banners (mode 11.0), wing-flapping sky birds (mode 15.0),
/// and living walking/idle Dhaka citizens (mode 17.0)!
fn apply_wind_sway(
    world_pos: vec3<f32>,
    local_pos: vec3<f32>,
    uv_y: f32,
    inst_alpha: f32,
    model_up: vec3<f32>,
    model_fwd: vec3<f32>,
) -> vec3<f32> {
    let mode = mat.emissive_flags.w;
    let t = frame.accent_color.w;

    // Mode 15.0: Zero-CPU GPU Wing-Flapping Sky Birds (Black Kites, Dhaka Crows & Coastal Seagulls!)
    if (mode > 14.5 && mode < 15.5) {
        let wing_span = abs(local_pos.x);
        let seed = inst_alpha;
        let flap_freq = 6.0 + fract(seed * 3.71) * 2.0;
        let cycle = t * flap_freq + seed * 6.28318;
        // Authentic flap-and-soar cadence (3s active wingbeats -> 2s graceful gliding!)
        let glide_env = 0.22 + 0.78 * smoothstep(-0.22, 0.46, sin(t * 0.82 + seed * 11.3));
        let flap_y = (sin(cycle) * 0.64 * glide_env + 0.09 * (1.0 - glide_env)) * wing_span * (0.48 + wing_span * 0.85);
        let body_bob = -sin(cycle) * 0.042 * glide_env * (1.0 - smoothstep(0.0, 0.14, wing_span));
        let up_dir = normalize(model_up + vec3<f32>(0.0, 0.0001, 0.0));
        return world_pos + up_dir * (flap_y + body_bob);
    }

    // Mode 17.0: Zero-CPU GPU Procedural Citizen Walk Stride, Arm Counter-Swing & Idle Breathing!
    // inst_alpha >= 1.0 => Walking (`phase_seed = fract(inst_alpha)`), < 1.0 => Idle / Chatting / Vending!
    if (mode > 16.5 && mode < 17.5) {
        let walking = step(1.0, inst_alpha);
        let seed = fract(inst_alpha);
        let walk_freq = 6.4 + fract(seed * 7.13) * 1.4;
        let cycle = t * walk_freq + seed * 6.28318;
        let side = select(-1.0, 1.0, local_pos.x >= 0.0);
        let center_fade = smoothstep(0.025, 0.095, abs(local_pos.x));

        // 1. Alternating Leg Stride & Foot Lift (feet at y=0 swing cleanly; hips at y=0.84 stay anchored!)
        let leg_w = clamp((0.84 - local_pos.y) / 0.84, 0.0, 1.0);
        let leg_swing = sin(cycle) * side * center_fade * leg_w * 0.27 * walking;
        let foot_lift = max(0.0, cos(cycle) * side) * center_fade * leg_w * 0.055 * walking;

        // 2. Counter-Swinging Arms (|x| > 0.145, y in [0.68..1.40]) + subtle idle conversational gesture
        let arm_mask = smoothstep(0.145, 0.185, abs(local_pos.x))
            * smoothstep(0.68, 0.80, local_pos.y)
            * (1.0 - smoothstep(1.34, 1.44, local_pos.y));
        let arm_w = clamp((1.38 - local_pos.y) / 0.64, 0.0, 1.0);
        let arm_walk_z = -sin(cycle) * side * arm_w * arm_mask * 0.24 * walking;
        let arm_idle_z = sin(t * 2.2 + seed * 12.56 + side) * arm_w * arm_mask * 0.026 * (1.0 - walking);

        // 3. Natural Walking Bounce & Calm Idle Breathing
        let walk_bob = abs(sin(cycle)) * 0.032 * walking * smoothstep(0.55, 0.90, local_pos.y);
        let idle_breath = sin(t * 2.0 + seed * 6.28318) * 0.012 * (1.0 - walking) * smoothstep(0.92, 1.48, local_pos.y);

        let dz = leg_swing + arm_walk_z + arm_idle_z;
        let dy = foot_lift + walk_bob + idle_breath;
        let up_dir = normalize(model_up + vec3<f32>(0.0, 0.0001, 0.0));
        let fwd_dir = normalize(model_fwd + vec3<f32>(0.0, 0.0, 0.0001));
        return world_pos + fwd_dir * dz + up_dir * dy;
    }

    let wind = frame.wind_env.xy;
    let wind_speed2 = dot(wind, wind);
    if (wind_speed2 <= 0.0001) {
        return world_pos;
    }
    // Mode 9.0 = Alpine Pines, Mode 14.0 = Dhaka Textured Foliage (Mango/Banyan/Krishnachura/Palm/Jungle/Bamboo), Mode 11.0 = Banners
    let is_foliage = (mode > 8.5 && mode < 9.5) || (mode > 13.5 && mode < 14.5);
    let is_banner = mode > 10.5 && mode < 11.5;
    if (!is_foliage && !is_banner) {
        return world_pos;
    }
    let wind_speed = sqrt(wind_speed2);
    let phase = world_pos.x * 0.27 + world_pos.z * 0.31 + t * (1.8 + wind_speed * 0.35);
    let bend = select(
        clamp(uv_y, 0.0, 1.0) * 0.14,
        clamp(max(local_pos.y - 1.2, 0.0) * 0.082, 0.0, 0.72),
        is_foliage
    );
    let gust = 0.65 + 0.35 * sin(phase);
    let flutter = sin(phase * 2.3 + local_pos.y * 1.4) * 0.18;
    let disp = wind * (bend * gust * 0.12) + vec2<f32>(-wind.y, wind.x) * (bend * flutter * 0.05);
    return vec3<f32>(world_pos.x + disp.x, world_pos.y, world_pos.z + disp.y);
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let raw_world = obj.model * vec4<f32>(in.position, 1.0);
    let model_up = (obj.model * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz;
    let model_fwd = (obj.model * vec4<f32>(0.0, 0.0, 1.0, 0.0)).xyz;
    let swayed = apply_wind_sway(raw_world.xyz, in.position, in.uv.y, obj.base_color.a, model_up, model_fwd);
    let world_position = vec4<f32>(swayed, 1.0);
    out.world_pos = world_position.xyz;
    out.world_normal = normalize((obj.model * vec4<f32>(in.normal, 0.0)).xyz);
    let wt = (obj.model * vec4<f32>(in.tangent.xyz, 0.0)).xyz;
    let wt_len = max(length(wt), 0.0001);
    out.world_tangent = vec4<f32>(wt / wt_len, in.tangent.w);
    out.uv = in.uv;
    out.uv1_ao = in.uv1_ao;
    out.inst_tint = obj.base_color;
    out.clip_position = frame.view_proj * world_position;
    return out;
}

@vertex
fn vs_instanced(in: VertexInput, inst: InstanceInput) -> VertexOutput {
    var out: VertexOutput;
    let inst_model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    let raw_world = inst_model * vec4<f32>(in.position, 1.0);
    let model_up = (inst_model * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz;
    let model_fwd = (inst_model * vec4<f32>(0.0, 0.0, 1.0, 0.0)).xyz;
    let swayed = apply_wind_sway(raw_world.xyz, in.position, in.uv.y, inst.tint_emissive.a, model_up, model_fwd);
    let world_position = vec4<f32>(swayed, 1.0);
    out.world_pos = world_position.xyz;
    out.world_normal = normalize((inst_model * vec4<f32>(in.normal, 0.0)).xyz);
    let wt = (inst_model * vec4<f32>(in.tangent.xyz, 0.0)).xyz;
    let wt_len = max(length(wt), 0.0001);
    out.world_tangent = vec4<f32>(wt / wt_len, in.tangent.w);
    out.uv = in.uv;
    out.uv1_ao = in.uv1_ao;
    out.inst_tint = inst.tint_emissive;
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

fn fresnel_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let t = clamp(1.0 - cos_theta, 0.0, 1.0);
    let t2 = t * t;
    let max_f = max(vec3<f32>(1.0 - roughness), f0);
    return f0 + (max_f - f0) * (t2 * t2 * t);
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

/// Evaluates 2-Cascade PCF directional shadow factor (1.0 = fully lit, 0.18 = deep shadow)
/// using branchless atlas UV selection & 4-tap rotated Poisson PCF in uniform control flow.
fn sample_csm_shadow(world_pos: vec3<f32>, n_geo: vec3<f32>, cam_dist: f32) -> f32 {
    let use_far = cam_dist > lighting.shadow_params.x;
    let normal_bias = select(0.06, 0.18, use_far);
    let biased_pos = world_pos + n_geo * normal_bias;

    let clip_near = lighting.shadow_vp_near * vec4<f32>(biased_pos, 1.0);
    let clip_far = lighting.shadow_vp_far * vec4<f32>(biased_pos, 1.0);
    let clip = select(clip_near, clip_far, use_far);
    let ndc = clip.xyz / max(abs(clip.w), 0.0001);

    let raw_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let in_bounds = raw_uv.x > 0.01 && raw_uv.x < 0.99 && raw_uv.y > 0.01 && raw_uv.y < 0.99 && ndc.z > 0.0 && ndc.z < 1.0;

    let half_u = clamp(raw_uv.x, 0.004, 0.996) * 0.5;
    let atlas_u = select(half_u, 0.5 + half_u, use_far);
    let atlas_uv = vec2<f32>(atlas_u, clamp(raw_uv.y, 0.004, 0.996));
    let depth_ref = clamp(ndc.z - select(0.0008, 0.0018, use_far), 0.0, 1.0);

    let texel = vec2<f32>(lighting.shadow_params.y, lighting.shadow_params.z) * 1.45;
    let u_min = select(0.002, 0.502, use_far);
    let u_max = select(0.498, 0.998, use_far);

    let uv0 = vec2<f32>(clamp(atlas_uv.x - texel.x * 0.75, u_min, u_max), clamp(atlas_uv.y - texel.y * 0.25, 0.002, 0.998));
    let uv1 = vec2<f32>(clamp(atlas_uv.x + texel.x * 0.25, u_min, u_max), clamp(atlas_uv.y - texel.y * 0.75, 0.002, 0.998));
    let uv2 = vec2<f32>(clamp(atlas_uv.x + texel.x * 0.75, u_min, u_max), clamp(atlas_uv.y + texel.y * 0.25, 0.002, 0.998));
    let uv3 = vec2<f32>(clamp(atlas_uv.x - texel.x * 0.25, u_min, u_max), clamp(atlas_uv.y + texel.y * 0.75, 0.002, 0.998));

    let s0 = textureSampleCompareLevel(t_shadow, s_shadow, uv0, depth_ref);
    let s1 = textureSampleCompareLevel(t_shadow, s_shadow, uv1, depth_ref);
    let s2 = textureSampleCompareLevel(t_shadow, s_shadow, uv2, depth_ref);
    let s3 = textureSampleCompareLevel(t_shadow, s_shadow, uv3, depth_ref);
    let pcf = (s0 + s1 + s2 + s3) * 0.25;

    // Fade shadow gracefully beyond 145m into horizon canyon mist
    let dist_fade = 1.0 - smoothstep(130.0, 165.0, cam_dist);
    let raw_vis = select(1.0, pcf, in_bounds);
    let strength = lighting.shadow_params.w * dist_fade;
    return mix(1.0, raw_vis, strength);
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
    let cam_vec = frame.camera_pos.xyz - in.world_pos;
    let cam_dist = length(cam_vec);
    let v = cam_vec / max(cam_dist, 0.0001);
    let accent = frame.accent_color.rgb;
    let time = frame.accent_color.w;
    let nitro = frame.secondary_color.w;
    let mode = mat.emissive_flags.w;

    // Sample 2-Cascade PCF directional shadow unconditionally before any early discard
    let shadow_vis = sample_csm_shadow(in.world_pos, n_geo, cam_dist);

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
    var albedo = in.inst_tint.rgb * srgb_to_linear(albedo_sample.rgb);
    var contact_ao = in.uv1_ao.x * orm_sample.r;
    var roughness = clamp(obj.pbr_params.y * orm_sample.g * mat.factors.y, 0.035, 0.98);
    var metallic = clamp(obj.pbr_params.x * orm_sample.b * mat.factors.z, 0.0, 0.98);
    let wetness = clamp((1.0 - smoothstep(0.08, 0.36, orm_sample.g)) * mat.factors.w, 0.0, 1.0);
    var clearcoat = clamp(max(obj.pbr_params.w, wetness), 0.0, 1.0);
    var emissive = srgb_to_linear(emissive_sample) * mat.emissive_flags.rgb + in.inst_tint.rgb * in.inst_tint.a;

    // Mode 1.0: Foundry Benchmark Studio Floor grid overlay
    if (mode > 0.5 && mode < 1.5) {
        let p = in.world_pos.xz;
        let gx = abs(fract(p.x * 0.5) - 0.5);
        let gz = abs(fract(p.y * 0.5) - 0.5);
        let grid_line = smoothstep(0.485, 0.5, max(gx, gz));
        let dist_fade = exp(-dot(p, p) * 0.012);
        albedo = mix(albedo, accent * 0.45, grid_line * dist_fade * 0.55);
    }

    // Mode 2.0: Monsoon Wet-Asphalt Highway Markings + Puddle Ripples + Ground Contact AO
    if (mode > 1.5 && mode < 2.5) {
        let u = in.uv.x;
        let s = in.uv.y;
        let p = in.world_pos.xz;

        let ripple = sin(p.x * 5.2 + time * 7.0) * cos(p.y * 5.2 - time * 6.0) * wetness * 0.016;
        n = normalize(n + vec3<f32>(ripple, 0.0, -ripple));

        let td1 = (u - 0.28) * 9.0;
        let td2 = (u - 0.72) * 9.0;
        let tire_track = clamp(exp(-(td1 * td1)) + exp(-(td2 * td2)), 0.0, 1.0);
        albedo = albedo * (1.0 - tire_track * 0.18);
        roughness = clamp(roughness * (1.0 - tire_track * 0.14), 0.035, 0.98);

        let center_dash = (1.0 - smoothstep(0.005, 0.011, abs(u - 0.5))) * step(0.46, fract(s * 0.085));
        let left_line = (1.0 - smoothstep(0.036, 0.048, u)) * smoothstep(0.024, 0.032, u);
        let right_line = smoothstep(0.952, 0.964, u) * (1.0 - smoothstep(0.968, 0.976, u));
        let paint_wear = 0.66 + 0.34 * orm_sample.r;

        // Crisp realistic weathered off-white highway lines + subtle amber edge shoulder paint
        albedo = mix(albedo, vec3<f32>(0.76, 0.78, 0.80), (center_dash + left_line) * paint_wear * 0.78);
        albedo = mix(albedo, vec3<f32>(0.78, 0.56, 0.22), right_line * paint_wear * 0.72);

        // Crisp weathered motorsport Start/Finish checkered line near s = 3.5..5.2m
        let sf_zone = 1.0 - smoothstep(0.85, 1.25, abs(s - 4.2));
        let sf_check = step(0.5, fract(u * 18.0)) * step(0.5, fract(s * 1.15))
                     + (1.0 - step(0.5, fract(u * 18.0))) * (1.0 - step(0.5, fract(s * 1.15)));
        albedo = mix(albedo, vec3<f32>(0.72, 0.74, 0.76), sf_zone * sf_check * paint_wear * 0.76);

        // Subtle spaced realistic highway cat-eye studs (zero neon line glow!)
        let stud_pulse = step(0.94, fract(s * 0.14));
        emissive = emissive
            + vec3<f32>(0.95, 0.92, 0.82) * (left_line * stud_pulse * 0.75)
            + vec3<f32>(1.0, 0.42, 0.12) * (right_line * stud_pulse * 0.75);

        // Subtle under-car ambient occlusion complementing real directional CSM shadow
        let car_delta = in.world_pos.xz - frame.car_shadow.xz;
        let cy = cos(frame.car_shadow.w);
        let sy = sin(frame.car_shadow.w);
        let local_x = car_delta.x * cy - car_delta.y * sy;
        let local_z = car_delta.x * sy + car_delta.y * cy;
        let ellip = (local_x * local_x) / (1.28 * 1.28) + (local_z * local_z) / (2.55 * 2.55);
        let car_ao = mix(0.24, 1.0, smoothstep(0.55, 1.35, ellip));
        contact_ao = contact_ao * car_ao;
    }

    // Mode 3.0: Sleek Motorsport Sector Timing Gate / Apex Boost Pad (restrained realistic HDR LEDs!)
    if (mode > 2.5 && mode < 3.5) {
        let scan = 0.75 + 0.25 * sin(in.uv.y * 16.0 - time * 8.0);
        let fresnel = pow(max(1.0 - max(dot(n_geo, v), 0.0), 0.0), 2.2);
        albedo = mix(vec3<f32>(0.04, 0.05, 0.06), in.inst_tint.rgb * 0.35, fresnel);
        metallic = 0.72;
        roughness = 0.24;
        emissive = in.inst_tint.rgb * (0.48 + 0.35 * scan + 0.55 * fresnel) * max(in.inst_tint.a, 0.75);
    }

    // Mode 5.0: Real Weathered Galvanized Steel W-Beam Guardrail + Spaced Discrete Cat-Eye Reflectors!
    if (mode > 4.5 && mode < 5.5) {
        // Horizontal W-beam specular crease + tiny spaced roadside safety delineator markers every ~8m
        let cat_eye_y = smoothstep(0.64, 0.70, in.uv.x) * (1.0 - smoothstep(0.76, 0.82, in.uv.x));
        let cat_eye_x = step(0.93, fract(in.uv.y * 1.25));
        let cat_eye = cat_eye_y * cat_eye_x;
        let marker_col = mat.emissive_flags.rgb;
        albedo = mix(albedo, marker_col, cat_eye);
        metallic = mix(metallic, 0.15, cat_eye);
        roughness = mix(roughness, 0.18, cat_eye);
        emissive = marker_col * cat_eye * 1.45;
    }

    // Mode 6.0: Real FIA Painted Red-and-White Alternating Motorsport Apex Rumble Curbs!
    if (mode > 5.5 && mode < 6.5) {
        let stripe = step(0.5, fract(in.uv.y * 0.5));
        let fia_red = vec3<f32>(0.68, 0.045, 0.045);
        let fia_white = vec3<f32>(0.78, 0.80, 0.82);
        let wear = 0.74 + 0.26 * orm_sample.r;
        albedo = mix(fia_red, fia_white, stripe) * wear;
        metallic = 0.04;
        roughness = clamp(0.54 + 0.18 * orm_sample.g, 0.38, 0.86);
        clearcoat = 0.08;
        emissive = vec3<f32>(0.0);
    }

    // Mode 7.0: Photorealistic Architectural Buildings (Travertine Concrete + Reflective Glass Curtain Walls + Warm Interior Windows!)
    if (mode > 6.5 && mode < 7.5) {
        let is_wall = step(abs(n_geo.y), 0.45);
        let floor_f = fract(in.world_pos.y * 0.24);
        let col_coord = (in.world_pos.x + in.world_pos.z) * 0.38;
        let col_f = fract(col_coord);
        let is_window = is_wall
            * step(0.24, floor_f) * (1.0 - step(0.84, floor_f))
            * step(0.14, col_f) * (1.0 - step(0.88, col_f));

        // Pseudo-random per-room warm sunset interior lighting pattern (alive hillside villas & resort towers!)
        let cell_id = floor(in.world_pos.y * 0.24) * 37.0 + floor(col_coord) * 19.0;
        let room_hash = fract(sin(cell_id) * 43758.5453);
        let room_lit = step(0.56, room_hash) * is_window;

        let concrete_col = albedo * vec3<f32>(0.96, 0.93, 0.88);
        let glass_col = vec3<f32>(0.05, 0.10, 0.16);
        let night_boost = mix(1.0, 2.25, clamp(frame.sun_color_night.w, 0.0, 1.0));
        albedo = mix(concrete_col, glass_col, is_window);
        metallic = mix(0.06, 0.72, is_window);
        roughness = mix(clamp(roughness, 0.46, 0.85), 0.07, is_window);
        clearcoat = mix(0.05, 0.95, is_window);
        emissive = vec3<f32>(1.0, 0.72, 0.36) * room_lit * (0.55 + 0.45 * fract(room_hash * 7.3)) * night_boost;
    }

    // Mode 8.0: Scenic Layered Alpine Mountains (Sunlit Grass Foothills -> Photographed Granite Cliff -> High Alpine Ridge!)
    if (mode > 7.5 && mode < 8.5) {
        let slope_flat = smoothstep(0.58, 0.86, n_geo.y);
        let low_alt = 1.0 - smoothstep(26.0, 62.0, in.world_pos.y);
        let grass_blend = slope_flat * low_alt;
        let high_peak = smoothstep(78.0, 158.0, in.world_pos.y) * smoothstep(0.30, 0.75, n_geo.y);

        let meadow_col = vec3<f32>(0.11, 0.22, 0.068) * (0.78 + 0.22 * orm_sample.r);
        let ridge_col = vec3<f32>(0.68, 0.70, 0.74) * (0.85 + 0.15 * orm_sample.r);
        albedo = mix(albedo, meadow_col, grass_blend * 0.85);
        albedo = mix(albedo, ridge_col, high_peak * 0.72);
        roughness = mix(roughness, 0.84, grass_blend);
    }

    // Mode 9.0: Organic Alpine Pine Trees (Warm Cedar Bark Trunk + Rich Multi-Tone Golden-Hour Evergreen Crown!)
    if (mode > 8.5 && mode < 9.5) {
        let is_foliage = step(0.22, in.uv.y);
        let crown_h = clamp((in.uv.y - 0.22) / 0.76, 0.0, 1.0);
        let bark_col = vec3<f32>(0.17, 0.10, 0.06) * (0.75 + 0.25 * orm_sample.r);
        let pine_deep = vec3<f32>(0.038, 0.115, 0.036);
        let pine_sun = vec3<f32>(0.135, 0.275, 0.072);
        let foliage_col = mix(pine_deep, pine_sun, crown_h * 0.82 + 0.18 * orm_sample.r);
        albedo = mix(bark_col, foliage_col, is_foliage) * in.inst_tint.rgb;
        metallic = 0.02;
        roughness = mix(0.88, 0.74, is_foliage);
        clearcoat = 0.0;
        emissive = vec3<f32>(0.0);
    }

    // Mode 10.0: Dhaka Illuminated Shop Signage, Dusk-Reactive Windows, Animated LED Billboards
    //            & Live Phase-Synced Traffic Signal Lights (`inst_tint.a = 1.0 Red | 2.0 Yellow | 3.0 Green`)!
    if (mode > 9.5 && mode < 10.5) {
        let night_t = clamp(frame.sun_color_night.w, 0.0, 1.0);
        let em_luma = dot(emissive, vec3<f32>(0.299, 0.587, 0.114));
        let sig_code = in.inst_tint.a;
        if (sig_code > 0.5 && sig_code < 3.5 && em_luma > 0.015) {
            // Classify Traffic Signal Red / Yellow / Green lens pixels from baked emissive hue
            let is_red = emissive.r > 0.45 && emissive.g < 0.28 && emissive.b < 0.25;
            let is_yellow = emissive.r > 0.45 && emissive.g > 0.32 && emissive.b < 0.25;
            let is_green = emissive.g > 0.45 && emissive.r < 0.30;
            if (is_red || is_yellow || is_green) {
                let want_red = sig_code < 1.5;
                let want_yellow = sig_code >= 1.5 && sig_code < 2.5;
                let want_green = sig_code >= 2.5;
                let is_active = (is_red && want_red) || (is_yellow && want_yellow) || (is_green && want_green);
                if (is_active) {
                    emissive = emissive * mix(2.6, 4.0, night_t);
                    roughness = 0.18;
                } else {
                    // Realistic dark smoked-glass unlit signal bulb!
                    albedo = albedo * 0.14;
                    emissive = vec3<f32>(0.0);
                    roughness = 0.35;
                }
            }
        } else if (em_luma > 0.015) {
            // Deterministic spatial block & floor hash so neighboring signs & windows vary naturally!
            let bx = floor(in.world_pos.x * 0.085);
            let bz = floor(in.world_pos.z * 0.085);
            let fl = floor(in.world_pos.y * 0.31);
            let blk_hash = fract(sin(bx * 127.1 + bz * 311.7) * 43758.5453);
            let room_hash = fract(sin(bx * 41.3 + bz * 73.9 + fl * 19.7) * 29413.173);

            // Detect warm residential windows vs cool/saturated backlit shop signs, billboards & clock dials
            let is_cool_or_sign = smoothstep(0.10, 0.42, max(emissive.b, emissive.g) - emissive.r * 0.45)
                + smoothstep(0.45, 0.85, em_luma);
            let sign_weight = clamp(is_cool_or_sign, 0.0, 1.0);

            // Subtle authentic Dhaka commercial neon tint variety (teal-cyan / golden-amber / emerald / coral)
            let neon_a = vec3<f32>(0.86, 1.08, 1.12);
            let neon_b = vec3<f32>(1.14, 0.96, 0.78);
            let neon_tint = mix(neon_a, neon_b, smoothstep(0.25, 0.75, blk_hash));

            // Animated LED billboard micro-scanline + gentle sweeping commercial sheen
            let led_scan = 0.90 + 0.10 * sin(in.uv.y * 240.0 - time * 2.2);
            let sweep = 0.94 + 0.14 * pow(0.5 + 0.5 * sin(in.world_pos.x * 0.16 + in.world_pos.z * 0.16 - time * 1.15), 4.0);
            let sign_boost = mix(1.05, 3.05, night_t) * led_scan * sweep;

            // Apartment & shop interior rooms stagger on smoothly at dusk (70% lit at night!)
            let room_lit = mix(0.28, 1.0, step(0.28, room_hash));
            let window_boost = mix(0.45, 2.55 * room_lit, night_t);

            let final_boost = mix(window_boost, sign_boost, sign_weight);
            emissive = emissive * mix(vec3<f32>(1.0), neon_tint, sign_weight * 0.55) * final_boost;
        }
    }

    // Mode 12.0: Dhaka Urban Avenue & Biome Country/Coastal Asphalt
    //            (uv1_ao.y: 0=2-lane Street, 1=4-lane Arterial, 2=Intersection Hub; inst_tint.a >= 0.5 = Country/Scenic Road)
    if (mode > 11.5 && mode < 12.5) {
        let u = in.uv.x;
        let s_m = in.uv.y; // longitudinal distance along arm in meters
        let road_kind = in.uv1_ao.y;
        let is_scenic_road = step(0.5, in.inst_tint.a);
        let p = in.world_pos.xz;
        let paint_wear = 0.72 + 0.28 * orm_sample.r;

        // Realistic gritty matte Dhaka bitumen aggregate micro-grain (eliminates glossy plastic glare!)
        let grain_hi = sin(p.x * 11.3 + p.y * 7.1) * cos(p.y * 13.7 - p.x * 5.9);
        let grain_lo = sin(p.x * 1.65 - p.y * 1.25) * cos(p.y * 1.45 + p.x * 0.95);
        let patch_var = sin(p.x * 0.19 + p.y * 0.13) * cos(p.y * 0.17 - p.x * 0.11);
        albedo = albedo * (0.74 + 0.08 * grain_hi + 0.09 * grain_lo + 0.06 * patch_var);
        roughness = clamp(0.84 + 0.12 * orm_sample.g - 0.03 * grain_lo, 0.72, 0.97);
        metallic = 0.01;
        clearcoat = clamp(frame.wind_env.w * 0.45, 0.0, 0.45);

        // Monsoon rain puddle micro-ripples only when road is actually wet
        let rain_wet = frame.wind_env.w;
        let ripple = sin(p.x * 5.0 + time * 6.5) * cos(p.y * 5.0 - time * 5.8) * rain_wet * 0.015;
        n = normalize(n + vec3<f32>(ripple, 0.0, -ripple));

        if (road_kind < 1.5) {
            // Subtle worn tire lanes + soft earthy dust edge on countryside/jungle/village roads!
            let t1 = (u - 0.26) * 8.5;
            let t2 = (u - 0.74) * 8.5;
            let tire_wear = clamp(exp(-(t1 * t1)) + exp(-(t2 * t2)), 0.0, 1.0);
            albedo = albedo * (1.0 - tire_wear * 0.13);
            roughness = clamp(roughness - tire_wear * 0.05, 0.66, 0.97);

            let edge_dust = (1.0 - smoothstep(0.0, 0.14, u)) + smoothstep(0.86, 1.0, u);
            let dust_col = vec3<f32>(0.24, 0.22, 0.16) * (0.85 + 0.15 * grain_lo);
            albedo = mix(albedo, dust_col, clamp(edge_dust, 0.0, 1.0) * is_scenic_road * 0.55);

            // Crisp weathered white outer shoulder lines
            let edge_l = smoothstep(0.022, 0.030, u) * (1.0 - smoothstep(0.036, 0.045, u));
            let edge_r = smoothstep(0.955, 0.964, u) * (1.0 - smoothstep(0.970, 0.978, u));
            var white_mask = (edge_l + edge_r) * mix(1.0, 0.55, is_scenic_road);
            var yellow_mask = 0.0;

            if (road_kind > 0.5) {
                // 4-Lane Arterial Boulevard: double solid Dhaka yellow centerline + dashed white lane lines
                let c_l = 1.0 - smoothstep(0.005, 0.010, abs(u - 0.486));
                let c_r = 1.0 - smoothstep(0.005, 0.010, abs(u - 0.514));
                yellow_mask = clamp(c_l + c_r, 0.0, 1.0);

                let dash = step(0.45, fract(s_m * 0.16));
                let lane_l = (1.0 - smoothstep(0.005, 0.010, abs(u - 0.25))) * dash;
                let lane_r = (1.0 - smoothstep(0.005, 0.010, abs(u - 0.75))) * dash;
                white_mask = clamp(white_mask + lane_l + lane_r, 0.0, 1.0);
            } else {
                // 2-Lane Street / Country Highway: single dashed golden-yellow centerline
                let dash = step(0.42, fract(s_m * 0.18));
                yellow_mask = (1.0 - smoothstep(0.007, 0.014, abs(u - 0.50))) * dash;
            }

            albedo = mix(albedo, vec3<f32>(0.80, 0.82, 0.84), white_mask * paint_wear * 0.80);
            albedo = mix(albedo, vec3<f32>(0.86, 0.62, 0.14), yellow_mask * paint_wear * 0.88);
        }

        // Ground contact AO beneath the player vehicle
        let car_delta = in.world_pos.xz - frame.car_shadow.xz;
        let cy = cos(frame.car_shadow.w);
        let sy = sin(frame.car_shadow.w);
        let local_x = car_delta.x * cy - car_delta.y * sy;
        let local_z = car_delta.x * sy + car_delta.y * cy;
        let ellip = (local_x * local_x) / (1.28 * 1.28) + (local_z * local_z) / (2.55 * 2.55);
        let car_ao = mix(0.28, 1.0, smoothstep(0.55, 1.35, ellip));
        contact_ao = contact_ao * car_ao;
    }

    // Mode 13.0: Biome-Aware Road Shoulders & Curbs
    //            (inst_tint.a < 0.5 = Dhaka Black/White Urban Curb, 0.5..1.5 = Natural Grassy/Earthy Country Verge, > 1.5 = Coastal Sandstone Promenade!)
    if (mode > 12.5 && mode < 13.5) {
        let is_deck = step(0.5, in.uv1_ao.y);
        let wear = 0.78 + 0.22 * orm_sample.r;
        let wp = in.world_pos.xz;
        let earth_var = 0.5 + 0.5 * sin(wp.x * 0.65 + wp.y * 0.52) * cos(wp.y * 0.43 - wp.x * 0.37);

        if (in.inst_tint.a > 1.5) {
            // Coastal Marine Drive Promenade: sunlit sandstone curb + warm golden-sand beach walkway!
            let stone_seam = smoothstep(0.45, 0.50, abs(fract(in.uv.y * 0.55) - 0.5));
            let curb_sandstone = vec3<f32>(0.76, 0.69, 0.56) * (1.0 - stone_seam * 0.18) * wear;
            let deck_promenade = mix(vec3<f32>(0.78, 0.72, 0.58), vec3<f32>(0.84, 0.76, 0.58), earth_var) * wear;
            albedo = mix(curb_sandstone, deck_promenade, is_deck);
            metallic = 0.0;
            roughness = 0.90;
            clearcoat = 0.0;
            emissive = vec3<f32>(0.0);
        } else if (in.inst_tint.a > 0.5) {
            // Rural Village / Green Fields / Tropical Jungle / Mountain Hills: natural earthy gravel bevel + lush grass verge!
            let gravel_col = mix(vec3<f32>(0.36, 0.30, 0.22), vec3<f32>(0.44, 0.37, 0.27), earth_var) * wear;
            let grass_col = mix(vec3<f32>(0.18, 0.31, 0.12), vec3<f32>(0.27, 0.40, 0.16), earth_var) * in.inst_tint.rgb * wear;
            albedo = mix(gravel_col, grass_col, is_deck);
            metallic = 0.0;
            roughness = 0.93;
            clearcoat = 0.0;
            emissive = vec3<f32>(0.0);
        } else {
            // Iconic Dhaka black & white striped concrete curb along urban road edges (1.5m alternating blocks)
            let stripe = step(0.5, fract(in.uv.y * 0.66));
            let curb_black = vec3<f32>(0.065, 0.070, 0.078) * wear;
            let curb_white = vec3<f32>(0.78, 0.79, 0.80) * wear;
            let curb_col = mix(curb_black, curb_white, stripe);

            // Interlocking weathered matte Dhaka concrete sidewalk paving slabs (1.2m grid)
            let gx = abs(fract(wp.x * 0.82) - 0.5);
            let gz = abs(fract(wp.y * 0.82) - 0.5);
            let seam = smoothstep(0.46, 0.50, max(gx, gz));
            let slab_col = vec3<f32>(0.58, 0.56, 0.52) * in.inst_tint.rgb * (1.0 - seam * 0.22) * wear;

            albedo = mix(curb_col, slab_col, is_deck);
            metallic = 0.01;
            roughness = clamp(mix(0.78, 0.88, is_deck) + 0.08 * orm_sample.g, 0.74, 0.96);
            clearcoat = 0.0;
            emissive = vec3<f32>(0.0);
        }
    }

    // Mode 15.0: Sculpted Wing-Flapping Sky Birds (matte feathers — dark kites, crows & coastal white seagulls!)
    if (mode > 14.5 && mode < 15.5) {
        metallic = 0.0;
        roughness = 0.86;
        clearcoat = 0.0;
        emissive = vec3<f32>(0.0);
    }

    // Mode 16.0: Animated Shimmering Bay of Bengal Ocean Sea & Rolling White Shoreline Surf Foam!
    if (mode > 15.5 && mode < 16.5) {
        let wp = in.world_pos.xz;
        let wind = frame.wind_env.xy;
        let w_t = time * 1.45;

        // 4 layered Gerstner-inspired ocean swell & capillary ripple normal waves
        let w1 = sin(wp.x * 0.24 + wp.y * 0.16 + w_t * 1.15);
        let w2 = cos(wp.x * 0.17 - wp.y * 0.31 + w_t * 1.55);
        let w3 = sin(wp.x * 0.62 + wp.y * 0.54 - w_t * 2.35 + wind.x * 0.2);
        let w4 = cos(wp.x * 1.35 - wp.y * 1.18 + w_t * 3.10 + wind.y * 0.2);
        let nx = (w1 * 0.055 + w3 * 0.032 + w4 * 0.018);
        let nz = (w2 * 0.055 - w3 * 0.028 + w4 * 0.022);
        n = normalize(vec3<f32>(nx, 1.0, nz));

        // Shore-to-deep-ocean gradient driven by local UV.y (0 = beach shoreline -> 1 = deep Bay horizon!)
        let shore_t = clamp(in.uv.y, 0.0, 1.0);
        let shallow_turquoise = vec3<f32>(0.06, 0.42, 0.48);
        let mid_coastal = vec3<f32>(0.025, 0.24, 0.38);
        let deep_bay = vec3<f32>(0.012, 0.11, 0.24);
        var water_col = mix(shallow_turquoise, mid_coastal, smoothstep(0.0, 0.38, shore_t));
        water_col = mix(water_col, deep_bay, smoothstep(0.32, 0.92, shore_t));

        // Animated rolling shoreline surf foam waves lapping gently onto the golden sand!
        let surf_band = 1.0 - smoothstep(0.0, 0.16, shore_t);
        let surf_wave = sin(shore_t * 42.0 - time * 2.4 + sin(wp.x * 0.18) * 2.2);
        let surf_lace = smoothstep(0.45, 0.85, surf_wave + 0.22 * w3) * surf_band;
        let crest_foam = smoothstep(0.76, 0.95, (w1 * 0.5 + w2 * 0.5) + 0.35 * w3) * 0.22;
        let foam = clamp(surf_lace * 0.92 + crest_foam, 0.0, 1.0);

        albedo = mix(water_col, vec3<f32>(0.88, 0.93, 0.96), foam);
        metallic = 0.02;
        roughness = mix(0.075, 0.68, foam);
        clearcoat = mix(0.95, 0.10, foam);
        emissive = vec3<f32>(0.0);
    }

    // Mode 17.0: Living Bangladeshi Citizens — Selective UV-Row Clothing Tinting (16 Colors, Zero Skin Tinting!)
    // glTF top-down UV rows: [0.75..1.00]=Skin/Hair/Shoes/Bag, [0.50..0.75]=Tintable Upper Shirt/Sari/Panjabi,
    //                        [0.25..0.50]=Un-tinted Gold Zari & Crimson Gamcha, [0.00..0.25]=Lower Trousers/Lungi!
    if (mode > 16.5 && mode < 17.5) {
        let base_lin = srgb_to_linear(albedo_sample.rgb);
        let seed = fract(in.inst_tint.a);
        let v_uv = in.uv.y;
        if (v_uv >= 0.75) {
            // Natural subtle South Asian skin-tone & leather variance without ever turning skin blue/green!
            let skin_var = 0.90 + fract(seed * 13.73) * 0.20;
            albedo = base_lin * skin_var;
        } else if (v_uv >= 0.50) {
            // 100% per-instance 16-color Bangladeshi garment palette (Shirts, Jamdani Saris, Panjabis, Tees!)
            albedo = base_lin * in.inst_tint.rgb;
        } else if (v_uv >= 0.25) {
            // Preserve authentic golden Zari border & vivid red-white-green Gamcha un-tinted!
            albedo = base_lin;
        } else {
            // Subtle 28% complementary trouser/denim/lungi tint variation
            let lower_tint = mix(vec3<f32>(1.0), in.inst_tint.rgb * 0.72 + vec3<f32>(0.32), 0.28);
            albedo = base_lin * lower_tint;
        }
        metallic = clamp(orm_sample.b * 0.6, 0.0, 0.45);
        roughness = clamp(orm_sample.g, 0.58, 0.94);
        clearcoat = 0.0;
        emissive = vec3<f32>(0.0);
    }

    // Mode 18.0: Unified Multi-Biome Matte Terrain Ground (`inst_tint.a <= 0.5` = Natural Grass/Sand/Village/Jungle/Hills;
    //            `inst_tint.a > 0.5` = Matte Dry Dhaka Urban Courtyard & Old Town Bazaar Paving — 1 single GPU batch!)
    if (mode > 17.5 && mode < 18.5) {
        let wp = in.world_pos.xz;
        let macro_a = sin(wp.x * 0.045 + wp.y * 0.032) * cos(wp.y * 0.041 - wp.x * 0.027);
        let macro_b = sin(wp.x * 0.14 - wp.y * 0.11) * cos(wp.y * 0.13 + wp.x * 0.09);
        let micro_g = sin(wp.x * 1.9 + wp.y * 2.3) * cos(wp.y * 2.1 - wp.x * 1.7);
        let patch_var = 0.86 + 0.10 * macro_a + 0.06 * macro_b + 0.035 * micro_g;

        if (in.inst_tint.a > 0.5) {
            // Matte dry urban courtyard / brick-dust bazaar paving slabs (zero grass green bleed!)
            let tex_luma = dot(srgb_to_linear(albedo_sample.rgb), vec3<f32>(0.299, 0.587, 0.114));
            let gx = abs(fract(wp.x * 0.62) - 0.5);
            let gz = abs(fract(wp.y * 0.62) - 0.5);
            let seam = smoothstep(0.46, 0.50, max(gx, gz));
            let grit_tone = 0.78 + 0.22 * tex_luma + 0.04 * micro_g;
            albedo = in.inst_tint.rgb * grit_tone * (1.0 - seam * 0.14) * (0.90 + 0.08 * macro_a);
            roughness = clamp(0.84 + 0.10 * orm_sample.g, 0.80, 0.96);
        } else {
            // Warm sunlit meadow/village/beach-sand/jungle/highland terrain keyed softly off base tint
            let warm_shift = mix(vec3<f32>(0.93, 0.98, 0.92), vec3<f32>(1.06, 1.00, 0.88), 0.5 + 0.5 * macro_a);
            albedo = albedo * patch_var * warm_shift;
            roughness = clamp(0.88 + 0.09 * orm_sample.g - 0.02 * macro_b, 0.82, 0.98);
        }
        metallic = 0.0;
        clearcoat = 0.0;
        emissive = vec3<f32>(0.0);
    }

    // Global dynamic monsoon rain surface wetness (0.0 on Cyber-Canyon Drift => 0 change!)
    let global_wet = clamp(frame.wind_env.w, 0.0, 1.0);
    let is_ocean = mode > 15.5 && mode < 16.5;
    let is_natural_terrain = mode > 17.5 && mode < 18.5;
    if (global_wet > 0.001 && !is_ocean) {
        let wet_cap = select(1.0, 0.25, is_natural_terrain);
        let env_wet = global_wet * wet_cap * smoothstep(0.55, 0.92, n_geo.y);
        albedo = albedo * (1.0 - env_wet * 0.22);
        roughness = mix(roughness, 0.14, env_wet * 0.55);
        clearcoat = max(clearcoat, env_wet * 0.72);
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let night_fac = clamp(frame.sun_color_night.w, 0.0, 1.0);

    // 1. Dynamic 24h Sun/Moon Directional Light — modulated by 2-Cascade PCF Shadow Map!
    // (Defaults to exact v2.5.0 golden-hour sun_dir & sun_rad when EnvironmentState::default() is used)
    let key_dir = normalize(frame.sun_dir_cloud.xyz);
    let key_rad = frame.sun_color_night.rgb * shadow_vis;
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0, clearcoat);

    // 2. Crisp Sky Fill Light opposite the key light (dims smoothly into moonlit twilight at night)
    let rim_dir = normalize(vec3<f32>(-0.58, 0.45, -0.68));
    let rim_rad = vec3<f32>(0.55, 0.78, 1.18) * (0.95 + 0.22 * nitro) * mix(1.0, 0.28, night_fac);
    lo = lo + eval_light(n, v, rim_dir, rim_rad, albedo, metallic, roughness, f0, clearcoat);

    // 3. Up to 32 Dynamic Point & Spotlight Sources (Dual Headlight Cones + Streetlamps + Brake Glow)
    let active_lights = min(lighting.light_meta.x, 32u);
    if (active_lights > 0u) {
        for (var i = 0u; i < active_lights; i = i + 1u) {
            let dl = lighting.lights[i];
            let l_vec = dl.pos_range.xyz - in.world_pos;
            let dist2 = dot(l_vec, l_vec);
            let inv_r = dl.pos_range.w;
            let norm_d2 = dist2 * inv_r * inv_r;
            if (norm_d2 >= 1.0) {
                continue;
            }
            let dist = sqrt(max(dist2, 0.0001));
            let l_dir = l_vec / dist;

            // Smooth physically-based windowing attenuation hitting exact zero at range boundary
            let win = max(1.0 - norm_d2, 0.0);
            var atten = (win * win) / max(dist2 + 1.2, 1.0);

            // Spotlight cone falloff if dir_cone.xyz is non-zero
            let spot_axis = dl.dir_cone.xyz;
            if (dot(spot_axis, spot_axis) > 0.1) {
                let cos_theta = dot(-l_dir, spot_axis);
                let spot_t = clamp((cos_theta - dl.dir_cone.w) * dl.spot_params.x, 0.0, 1.0);
                atten = atten * spot_t * spot_t;
                if (atten <= 0.0001) {
                    continue;
                }
            }

            let rad = dl.color_int.rgb * (dl.color_int.w * atten);
            lo = lo + eval_light(n, v, l_dir, rad, albedo, metallic, roughness, f0, clearcoat);
        }
    } else {
        // Legacy 2-light fallback (used by Foundry Benchmark when no dynamic light array is set)
        let pl_vec = frame.point_light.xyz - in.world_pos;
        let pl_dist2 = max(dot(pl_vec, pl_vec), 1.5);
        let pl_dir = normalize(pl_vec);
        let pl_rad = mix(vec3<f32>(0.92, 0.97, 1.06), accent, 0.16) * (frame.point_light.w / pl_dist2);
        lo = lo + eval_light(n, v, pl_dir, pl_rad, albedo, metallic, roughness, f0, clearcoat);
    }

    // 4. True Split-Sum PBR Image-Based Lighting (Diffuse Irradiance + 5-Mip Prefilter + BRDF LUT!)
    let r = reflect(-v, n);
    let n_dot_v = max(dot(n, v), 0.001);
    let f_ibl = fresnel_schlick_roughness(n_dot_v, f0, roughness);
    let kd_ibl = (vec3<f32>(1.0) - f_ibl) * (1.0 - metallic);

    let irradiance = textureSampleLevel(t_irradiance, s_ibl, n, 0.0).rgb;
    let prefiltered = textureSampleLevel(t_prefilter, s_ibl, r, roughness * 4.0).rgb;
    let brdf = textureSampleLevel(t_brdf_lut, s_ibl, vec2<f32>(n_dot_v, roughness), 0.0).rg;
    var spec_ibl = prefiltered * (f_ibl * brdf.x + vec3<f32>(brdf.y));

    if (clearcoat > 0.01) {
        let cc_f = fresnel_schlick_roughness(n_dot_v, vec3<f32>(0.04), 0.05);
        let cc_pref = textureSampleLevel(t_prefilter, s_ibl, r, 0.15).rgb;
        spec_ibl = spec_ibl + cc_pref * cc_f * clearcoat * 0.85;
    }

    // Slightly ground-shadow IBL ambient in deeply shadowed regions for crisp sunlit depth
    let shadow_ao = mix(0.64, 1.0, shadow_vis);
    let ibl_day_scale = mix(1.0, 0.34, night_fac);
    let ambient = (kd_ibl * irradiance * albedo * 0.72 + spec_ibl * 0.94) * contact_ao * shadow_ao * ibl_day_scale;

    // 5. Atmospheric Perspective harmonized 1:1 with Photorealistic Sky v3.5 horizon (Noon Azure <-> Golden Hour <-> Night!)
    let fog_density = max(frame.camera_pos.w, 0.001);
    let height_mist = exp(-max(in.world_pos.y + 8.0, 0.0) * 0.018);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density * (0.68 + 0.42 * height_mist)), 0.0, 0.78);
    let sun_scatter_fog = pow(max(dot(-v, key_dir), 0.0), 2.6);
    let golden_t = smoothstep(0.46, 0.04, clamp(key_dir.y, -0.2, 1.0)) * (1.0 - night_fac);
    let noon_fog = mix(vec3<f32>(0.50, 0.67, 0.86), vec3<f32>(0.80, 0.84, 0.90), sun_scatter_fog * 0.65);
    let gold_fog = mix(vec3<f32>(0.38, 0.50, 0.68), vec3<f32>(0.98, 0.62, 0.34), sun_scatter_fog * 0.74);
    let day_fog = mix(noon_fog, gold_fog, golden_t);
    let fog_color = mix(day_fog, vec3<f32>(0.038, 0.055, 0.100), night_fac);

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    return vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
}

/// Dedicated Alpha-Blended Fresnel Glass Pass (`alpha_glass_pipeline` & `alpha_glass_instanced_pipeline`).
/// Renders crystal-clear automotive windshields (revealing cockpit interiors & seated drivers)
/// and Dhaka shopping mall glass storefronts with Schlick Fresnel sky reflections, sun glints,
/// rainwater micro-beads, and atmospheric haze.
@fragment
fn fs_alpha_glass(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    // Sample all material textures unconditionally in uniform control flow (strict WebGPU compliance!)
    let tiled_uv = in.uv * mat.uv_scale_offset.xy + mat.uv_scale_offset.zw;
    let albedo_sample = textureSample(t_albedo, s_material, tiled_uv);
    let normal_sample = textureSample(t_normal, s_material, tiled_uv).xyz;
    let orm_sample = textureSample(t_orm, s_material, tiled_uv);
    let emissive_sample = textureSample(t_emissive, s_material, tiled_uv).rgb;

    let n_raw = normalize(in.world_normal);
    let n_geo = select(-n_raw, n_raw, is_front);
    let cam_vec = frame.camera_pos.xyz - in.world_pos;
    let cam_dist = length(cam_vec);
    let v = cam_vec / max(cam_dist, 0.0001);
    let time = frame.accent_color.w;
    let global_wet = clamp(frame.wind_env.w, 0.0, 1.0);
    let night_fac = clamp(frame.sun_color_night.w, 0.0, 1.0);

    // Subtle tangent normal + monsoon rainwater micro-bead ripple on windshield/storefront glass
    let t_raw = in.world_tangent.xyz - n_geo * dot(n_geo, in.world_tangent.xyz);
    let t_len = length(t_raw);
    var t_vec = vec3<f32>(1.0, 0.0, 0.0);
    if (t_len > 0.0001) {
        t_vec = t_raw / t_len;
    }
    let b_vec = cross(n_geo, t_vec) * in.world_tangent.w;
    let map_n = normal_sample * 2.0 - vec3<f32>(1.0);
    let n_strength = mat.factors.x * 0.35;
    let ts_n = normalize(vec3<f32>(map_n.x * n_strength, map_n.y * n_strength, max(map_n.z, 0.001)));
    var n = normalize(t_vec * ts_n.x + b_vec * ts_n.y + n_geo * ts_n.z);

    if (global_wet > 0.05) {
        let bead = sin(in.world_pos.x * 28.0 + time * 4.0) * cos(in.world_pos.y * 34.0 - time * 7.5);
        n = normalize(n + vec3<f32>(bead, 0.0, -bead) * (global_wet * 0.022));
    }

    let n_dot_v = max(dot(n, v), 0.001);
    let roughness = clamp(obj.pbr_params.y * orm_sample.g * mat.factors.y, 0.035, 0.28);
    let f0 = vec3<f32>(0.045); // Physical laminated automotive & architectural glass (IOR ~1.52)
    let fresnel_rgb = fresnel_schlick_roughness(n_dot_v, f0, roughness);
    let fresnel = clamp(fresnel_rgb.x, 0.04, 0.94);

    // Split-Sum HDR environment cubemap reflection across the glass curvature
    let r = reflect(-v, n);
    let prefiltered = textureSampleLevel(t_prefilter, s_ibl, r, roughness * 3.5).rgb * mix(1.0, 0.34, night_fac);
    let brdf = textureSampleLevel(t_brdf_lut, s_ibl, vec2<f32>(n_dot_v, roughness), 0.0).rg;
    let env_spec = prefiltered * (fresnel_rgb * brdf.x + vec3<f32>(brdf.y));

    // Crisp directional sun/moon specular highlight glint
    let key_dir = normalize(frame.sun_dir_cloud.xyz);
    let key_rad = frame.sun_color_night.rgb;
    let n_dot_l = max(dot(n, key_dir), 0.0);
    var sun_spec = vec3<f32>(0.0);
    if (n_dot_l > 0.0) {
        let h = normalize(v + key_dir);
        let n_dot_h = max(dot(n, h), 0.0);
        let h_dot_v = max(dot(h, v), 0.0);
        let ndf = distribution_ggx(n_dot_h, max(roughness, 0.045));
        let g = geometry_smith(n_dot_v, n_dot_l, max(roughness, 0.045));
        let f = fresnel_schlick(h_dot_v, f0);
        sun_spec = ((ndf * g * f) / max(4.0 * n_dot_v * n_dot_l, 0.001)) * key_rad * n_dot_l;
    }

    // Glass tint RGB + requested opacity (defaults to 0.24 crystal-clear cabin tint if alpha <= 0.01)
    let tint_rgb = in.inst_tint.rgb * srgb_to_linear(albedo_sample.rgb);
    let requested_alpha = select(0.24, clamp(in.inst_tint.a, 0.08, 0.86), in.inst_tint.a > 0.01);
    let view_alpha_mul = select(0.72, 1.0, is_front);
    let final_alpha = clamp((requested_alpha + fresnel * 0.56) * view_alpha_mul, 0.08, 0.92);

    let glass_emissive = srgb_to_linear(emissive_sample) * mat.emissive_flags.rgb;
    let ambient_tint = tint_rgb * mix(vec3<f32>(0.42, 0.50, 0.58), vec3<f32>(0.10, 0.14, 0.22), night_fac);
    var hdr = mix(ambient_tint, env_spec * 1.15, clamp(fresnel * 1.35 + 0.18, 0.0, 1.0)) + sun_spec + glass_emissive;

    // Match opaque scene & Photorealistic Sky v3.5 atmospheric perspective
    let fog_density = max(frame.camera_pos.w, 0.001);
    let height_mist = exp(-max(in.world_pos.y + 8.0, 0.0) * 0.018);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density * (0.68 + 0.42 * height_mist)), 0.0, 0.78);
    let sun_scatter_fog = pow(max(dot(-v, key_dir), 0.0), 2.6);
    let golden_t = smoothstep(0.46, 0.04, clamp(key_dir.y, -0.2, 1.0)) * (1.0 - night_fac);
    let noon_fog = mix(vec3<f32>(0.50, 0.67, 0.86), vec3<f32>(0.80, 0.84, 0.90), sun_scatter_fog * 0.65);
    let gold_fog = mix(vec3<f32>(0.38, 0.50, 0.68), vec3<f32>(0.98, 0.62, 0.34), sun_scatter_fog * 0.74);
    let day_fog = mix(noon_fog, gold_fog, golden_t);
    let fog_color = mix(day_fog, vec3<f32>(0.038, 0.055, 0.100), night_fac);
    hdr = mix(hdr, fog_color, fog_factor);

    return vec4<f32>(max(hdr, vec3<f32>(0.0)), final_alpha);
}
