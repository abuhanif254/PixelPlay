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
    out.inst_tint = obj.base_color;
    out.clip_position = frame.view_proj * world_position;
    return out;
}

@vertex
fn vs_instanced(in: VertexInput, inst: InstanceInput) -> VertexOutput {
    var out: VertexOutput;
    let inst_model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    let world_position = inst_model * vec4<f32>(in.position, 1.0);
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

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // 1. Key Golden-Hour Sunset Directional Light — modulated by 2-Cascade PCF Shadow Map!
    let key_dir = normalize(vec3<f32>(0.52, 0.56, 0.64));
    let key_rad = vec3<f32>(2.45, 1.72, 1.15) * shadow_vis;
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0, clearcoat);

    // 2. Complementary Cool Twilight Sky Rim Fill (cinematic warm-key vs cool-shadow separation!)
    let rim_dir = normalize(vec3<f32>(-0.58, 0.45, -0.68));
    let rim_rad = mix(vec3<f32>(0.42, 0.64, 1.02), accent, 0.12) * (0.95 + 0.30 * nitro);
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

    // Slightly ground-shadow IBL ambient in deeply shadowed regions for rich contrast
    let shadow_ao = mix(0.68, 1.0, shadow_vis);
    let ambient = (kd_ibl * irradiance * albedo * 0.56 + spec_ibl * 0.88) * contact_ao * shadow_ao;

    // 5. Golden-Hour Atmospheric Perspective Mist blending crisply into Sunset Skybox
    let fog_density = max(frame.camera_pos.w, 0.001);
    let height_mist = exp(-max(in.world_pos.y + 4.0, 0.0) * 0.025);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density * (0.72 + 0.45 * height_mist)), 0.0, 0.82);
    let sun_scatter_fog = pow(max(dot(-v, key_dir), 0.0), 3.0);
    let fog_color = mix(vec3<f32>(0.075, 0.098, 0.155), vec3<f32>(0.36, 0.20, 0.12), sun_scatter_fog * 0.72);

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    return vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
}
