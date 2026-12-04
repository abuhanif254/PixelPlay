// ============================================================================
// Spielcade 2.0 — AAA Linear HDR PBR WGSL Shader (v3 — Photorealistic Canyon)
// Outputs linear HDR radiance into offscreen HDR target -> Bloom -> ACES pass.
// Materials (obj.pbr_params.z):
//   0.0 = Clearcoat Sculpted Hypercar & Forged Alloy Hardware PBR
//   1.0 = Wet-Asphalt Studio Floor (Foundry Benchmark)
//   2.0 = Monsoon Wet-Asphalt Highway (micro-grain normals, mirror puddles,
//         animated rain ripples, weathered lane markings & soft car shadow)
//   3.0 = Dark Volcanic Wet-Basalt Canyon Cliffs (3D FBM rock relief & mist)
//   4.0 = High-HDR Holographic Checkpoint Arch / Boost Chevron (feeds Bloom)
//   5.0 = Translucent Screen-Dithered Fresnel Ghost Rival Car
//   6.0 = Brushed Dark-Steel Guardrail with Thin Embedded Neon Guide Strip
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz = eye, w = fog_density
    accent_color: vec4<f32>,    // rgb = game accent, w = elapsed time (sec)
    point_light: vec4<f32>,     // xyz = car headlight pool / primary light, w = intensity
    secondary_light: vec4<f32>, // xyz = tail / drift plasma glow, w = intensity
    secondary_color: vec4<f32>, // rgb = secondary light color, w = nitro_intensity (0..1)
    car_shadow: vec4<f32>,      // xyz = player car pos, w = car yaw_rad (0 = disabled)
};

struct ObjectUniforms {
    model: mat4x4<f32>,
    base_color: vec4<f32>,    // rgb = albedo, a = emissive strength (HDR)
    pbr_params: vec4<f32>,    // x = metallic, y = roughness, z = material_type, w = clearcoat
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

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn vnoise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i + vec2<f32>(0.0, 0.0));
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        val = val + amp * vnoise2(p);
        p = p * 2.07 + vec2<f32>(13.7, 29.1);
        amp = amp * 0.5;
    }
    return val;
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

    // Automotive glossy wet-clearcoat second specular lobe
    if (clearcoat > 0.01) {
        let cc_ndf = distribution_ggx(n_dot_h, 0.055);
        let cc_f = fresnel_schlick(h_dot_v, vec3<f32>(0.04));
        spec = spec + cc_ndf * cc_f * clearcoat * 0.22;
    }

    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    return (kd * albedo / PI + spec) * radiance * n_dot_l;
}

/// Photorealistic moody monsoon canyon HDR IBL reflection probe
fn sample_procedural_ibl(r: vec3<f32>, accent: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
    let zenith = vec3<f32>(0.04, 0.06, 0.13);
    let cloud_band = vec3<f32>(0.22, 0.29, 0.42);
    let canyon_glow = mix(accent * 0.72, vec3<f32>(0.92, 0.16, 0.30) * 0.55, clamp(r.x * 0.5 + 0.5, 0.0, 1.0));
    let horizon = mix(cloud_band * 0.6, canyon_glow, 0.42);
    let ground = vec3<f32>(0.015, 0.020, 0.032);

    var env = mix(ground, horizon, smoothstep(0.0, 0.46, up));
    env = mix(env, cloud_band, smoothstep(0.46, 0.68, up) * 0.45);
    env = mix(env, zenith, smoothstep(0.62, 1.0, up));

    // Crisp overhead stormy sky break + cyan gantry reflections in clearcoat & wet puddles
    let sky_break = pow(max(dot(normalize(r), normalize(vec3<f32>(0.25, 0.88, 0.40))), 0.0), mix(72.0, 4.0, roughness));
    let arch_streaks = pow(max(0.0, sin(r.z * 11.0 + r.x * 5.0)), 8.0) * smoothstep(0.04, 0.48, r.y);
    let horizon_sheen = pow(max(1.0 - abs(r.y), 0.0), mix(18.0, 2.5, roughness));

    return env
        + vec3<f32>(0.85, 0.96, 1.25) * sky_break * (1.0 - roughness * 0.65)
        + canyon_glow * horizon_sheen * 0.78 * (1.0 - roughness * 0.5)
        + accent * arch_streaks * 0.85 * (1.0 - roughness * 0.72);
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
    var clearcoat = obj.pbr_params.w;
    var contact_ao = in.baked_ao;

    // ------------------------------------------------------------------------
    // Material 5.0: Holographic Ghost Rival Car (screen-dithered Fresnel HDR)
    // ------------------------------------------------------------------------
    if (material_type > 4.5 && material_type < 5.5) {
        let fresnel = pow(max(1.0 - max(dot(n, v), 0.0), 0.0), 2.1);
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

    // ------------------------------------------------------------------------
    // Material 1.0: Wet-Asphalt Studio Floor (Foundry Benchmark)
    // ------------------------------------------------------------------------
    if (material_type > 0.5 && material_type < 1.5) {
        let p = in.world_pos.xz;
        let puddle = sin(p.x * 0.55 + 0.7) * cos(p.y * 0.48 - 0.4) + 0.5 * sin(p.x * 1.2 - p.y * 1.1);
        let wetness = smoothstep(-0.15, 0.65, puddle);
        roughness = mix(0.46, 0.06, wetness);
        metallic = mix(0.05, 0.35, wetness);
        let gx = abs(fract(p.x * 0.5) - 0.5);
        let gz = abs(fract(p.y * 0.5) - 0.5);
        let grid_line = smoothstep(0.485, 0.5, max(gx, gz));
        let dist_fade = exp(-dot(p, p) * 0.012);
        albedo = mix(albedo, accent * 0.45, grid_line * dist_fade * 0.55);
    }

    // ------------------------------------------------------------------------
    // Material 2.0: Photorealistic Monsoon Wet-Asphalt Highway
    // ------------------------------------------------------------------------
    if (material_type > 1.5 && material_type < 2.5) {
        let p = in.world_pos.xz;
        let u = in.uv.x;
        let s = in.uv.y;

        // Multi-octave organic rain puddle pools & aggregate grain
        let puddle_field = fbm2(p * 0.075 + vec2<f32>(2.1, -1.3));
        let micro_grain = vnoise2(p * 3.8);
        let wetness = smoothstep(0.38, 0.68, puddle_field);

        // Tire wear grooves at u = 0.28 and u = 0.72
        let td1 = (u - 0.28) * 9.5;
        let td2 = (u - 0.72) * 9.5;
        let tire_track = clamp(exp(-(td1 * td1)) + exp(-(td2 * td2)), 0.0, 1.0);

        albedo = mix(vec3<f32>(0.032, 0.036, 0.048), vec3<f32>(0.015, 0.018, 0.026), wetness * 0.7 + tire_track * 0.35);
        albedo = albedo * (0.86 + 0.28 * micro_grain);

        // Dry porous asphalt (rough ~0.58) vs glossy standing rain pools (mirror ~0.035!)
        roughness = mix(0.56, 0.035, wetness);
        metallic = mix(0.04, 0.28, wetness);
        clearcoat = wetness * 0.95;

        // Analytic wet asphalt micro-normal + subtle raindrop ring ripples in puddles
        let g_dx = (vnoise2(p * 3.8 + vec2<f32>(0.15, 0.0)) - micro_grain) * (1.0 - wetness * 0.85) * 0.16;
        let g_dz = (vnoise2(p * 3.8 + vec2<f32>(0.0, 0.15)) - micro_grain) * (1.0 - wetness * 0.85) * 0.16;
        let ripple = sin(p.x * 5.4 + time * 7.0) * cos(p.y * 5.4 - time * 6.2) * wetness * 0.014;
        n = normalize(n + vec3<f32>(g_dx + ripple, 0.0, g_dz - ripple));

        // Crisp weathered painted highway lane markings (subtle, realistic — not cartoon)
        let center_dash = (1.0 - smoothstep(0.005, 0.011, abs(u - 0.5))) * step(0.46, fract(s * 0.085));
        let left_line = (1.0 - smoothstep(0.036, 0.048, u)) * smoothstep(0.024, 0.032, u);
        let right_line = smoothstep(0.952, 0.964, u) * (1.0 - smoothstep(0.968, 0.976, u));

        // Subtle reflective asphalt paint wear
        let paint_wear = 0.65 + 0.35 * micro_grain;
        albedo = mix(albedo, vec3<f32>(0.45, 0.56, 0.68), (center_dash + left_line) * paint_wear * 0.7);
        albedo = mix(albedo, vec3<f32>(0.68, 0.42, 0.18), right_line * paint_wear * 0.65);

        // Start/Finish checkered grid near s = 0..4m
        let sf_zone = 1.0 - smoothstep(1.6, 2.8, abs(s - 3.0));
        let sf_check = step(0.5, fract(u * 14.0)) * step(0.5, fract(s * 0.9))
                     + (1.0 - step(0.5, fract(u * 14.0))) * (1.0 - step(0.5, fract(s * 0.9)));
        albedo = mix(albedo, vec3<f32>(0.82, 0.88, 0.95), sf_zone * sf_check * 0.85);

        // Subtle HDR road-cat's-eye studs along curbs + painted finish sheen
        let stud_pulse = step(0.92, fract(s * 0.16));
        emissive_color = accent * (left_line * stud_pulse * 1.9 + center_dash * 0.28)
                       + vec3<f32>(1.0, 0.18, 0.30) * (right_line * stud_pulse * 1.9)
                       + vec3<f32>(0.78, 1.0, 0.0) * sf_zone * sf_check * 0.35;
        emissive_strength = 1.0;

        // Grounded Soft Elliptical Under-Car Contact Shadow directly on wet asphalt!
        let car_delta = in.world_pos.xz - frame.car_shadow.xz;
        let cy = cos(frame.car_shadow.w);
        let sy = sin(frame.car_shadow.w);
        let local_x = car_delta.x * cy - car_delta.y * sy;
        let local_z = car_delta.x * sy + car_delta.y * cy;
        let ellip = (local_x * local_x) / (1.35 * 1.35) + (local_z * local_z) / (2.75 * 2.75);
        let car_ao = mix(0.14, 1.0, smoothstep(0.55, 1.45, ellip));
        contact_ao = contact_ao * car_ao;
    }

    // ------------------------------------------------------------------------
    // Material 3.0: Photorealistic Dark Volcanic Wet-Basalt Canyon Cliffs
    // ------------------------------------------------------------------------
    if (material_type > 2.5 && material_type < 3.5) {
        let p3 = in.world_pos;
        let rock_uv = vec2<f32>((p3.x + p3.z) * 0.065, p3.y * 0.095);
        let rock_n = fbm2(rock_uv);
        let strata = fbm2(vec2<f32>(rock_uv.x * 0.6, p3.y * 0.28 + rock_n * 1.8));
        let detail = vnoise2(rock_uv * 6.5);

        // Analytic rock crag bump normal perturbation
        let r_dx = (fbm2(rock_uv + vec2<f32>(0.08, 0.0)) - rock_n) * 1.4;
        let r_dy = (fbm2(rock_uv + vec2<f32>(0.0, 0.08)) - rock_n) * 1.4;
        n = normalize(n + vec3<f32>(r_dx, r_dy, -r_dx * 0.6));

        // Dark Icelandic volcanic basalt palette — zero cartoonish neon zebra stripes!
        let basalt_dark = vec3<f32>(0.018, 0.022, 0.032);
        let basalt_slate = vec3<f32>(0.058, 0.068, 0.088);
        let moss_wet = vec3<f32>(0.032, 0.044, 0.056);

        albedo = mix(basalt_dark, basalt_slate, smoothstep(0.28, 0.78, strata));
        albedo = mix(albedo, moss_wet, smoothstep(0.55, 0.85, detail) * 0.35);

        // Rain-soaked vertical rock runoff streaks catch moonlight & cyan arch bounce
        let rain_streak = smoothstep(0.45, 0.82, vnoise2(vec2<f32>((p3.x - p3.z) * 0.22, p3.y * 0.03)));
        roughness = mix(0.84, 0.22, rain_streak * 0.75);
        metallic = 0.08;
        clearcoat = rain_streak * 0.45;
        emissive_color = vec3<f32>(0.0);
        emissive_strength = 0.0;
    }

    // ------------------------------------------------------------------------
    // Material 4.0: High-HDR Holographic Checkpoint Arch / Speed Boost Pad
    // ------------------------------------------------------------------------
    if (material_type > 3.5 && material_type < 4.5) {
        let scan = 0.65 + 0.35 * sin(in.uv.y * 22.0 - time * 10.0);
        let fresnel = pow(max(1.0 - max(dot(n, v), 0.0), 0.0), 1.6);
        emissive_color = albedo * (1.8 + 1.4 * scan + 1.5 * fresnel);
        emissive_strength = max(obj.base_color.a, 1.5);
    }

    // ------------------------------------------------------------------------
    // Material 6.0: Brushed Dark-Steel Guardrail with Thin Embedded Neon Tube
    // ------------------------------------------------------------------------
    if (material_type > 5.5) {
        let strip = smoothstep(0.68, 0.75, in.uv.x) * (1.0 - smoothstep(0.81, 0.88, in.uv.x));
        let metal_albedo = vec3<f32>(0.065, 0.075, 0.095);
        let rail_neon = obj.base_color.rgb;
        albedo = mix(metal_albedo, rail_neon, strip);
        metallic = mix(0.84, 0.1, strip);
        roughness = mix(0.32, 0.12, strip);
        emissive_color = rail_neon * strip * 2.6;
        emissive_strength = 1.0;
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // 1. Key Cold Monsoon Moonlight Directional Light
    let key_dir = normalize(vec3<f32>(0.36, 0.86, 0.36));
    let key_rad = vec3<f32>(1.55, 1.78, 2.25);
    var lo = eval_light(n, v, key_dir, key_rad, albedo, metallic, roughness, f0, clearcoat);

    // 2. Subtle Canyon Rim Light
    let rim_dir = normalize(vec3<f32>(-0.70, 0.38, -0.60));
    let rim_rad = accent * (1.15 + 0.55 * nitro);
    lo = lo + eval_light(n, v, rim_dir, rim_rad, albedo, metallic, roughness, f0, clearcoat);

    // 3. Primary Dynamic Point Light (Car Headlights illuminating wet asphalt & cliffs)
    let pl_vec = frame.point_light.xyz - in.world_pos;
    let pl_dist2 = max(dot(pl_vec, pl_vec), 1.5);
    let pl_dir = normalize(pl_vec);
    let pl_rad = mix(vec3<f32>(0.90, 0.96, 1.05), accent, 0.18) * (frame.point_light.w / pl_dist2);
    lo = lo + eval_light(n, v, pl_dir, pl_rad, albedo, metallic, roughness, f0, clearcoat);

    // 4. Secondary Dynamic Point Light (Crimson Tail Lightbar & Drift/Nitro Wet Reflection)
    if (frame.secondary_light.w > 0.01) {
        let sl_vec = frame.secondary_light.xyz - in.world_pos;
        let sl_dist2 = max(dot(sl_vec, sl_vec), 0.75);
        let sl_dir = normalize(sl_vec);
        let sl_rad = frame.secondary_color.rgb * (frame.secondary_light.w / sl_dist2);
        lo = lo + eval_light(n, v, sl_dir, sl_rad, albedo, metallic, roughness, f0, clearcoat);
    }

    // 5. Procedural HDR IBL Specular & Clearcoat Reflection modulated by contact AO
    let r = reflect(-v, n);
    let n_dot_v = max(dot(n, v), 0.0);
    let f_ibl = fresnel_schlick(n_dot_v, f0);
    let env_spec = sample_procedural_ibl(r, accent, roughness);
    let env_diff = sample_procedural_ibl(n, accent, 0.94) * (1.0 - metallic);
    var cc_env = vec3<f32>(0.0);
    if (clearcoat > 0.01) {
        let cc_f = fresnel_schlick(n_dot_v, vec3<f32>(0.04));
        cc_env = sample_procedural_ibl(r, accent, 0.05) * cc_f * clearcoat * 0.75;
    }
    let ambient = (env_diff * albedo * 0.36 + env_spec * f_ibl * (1.0 - roughness * 0.45) + cc_env) * contact_ao;

    // 6. HDR Emissive contribution (values > 1.0 feed directly into Dual-Kawase Bloom!)
    var emissive = albedo * obj.base_color.a;
    if (material_type > 1.5) {
        emissive = emissive_color * emissive_strength;
    }

    // 7. Volumetric Monsoon Canyon Mist blending smoothly into the Storm Skybox
    let cam_dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = max(frame.camera_pos.w, 0.001);
    let height_mist = exp(-max(in.world_pos.y + 4.0, 0.0) * 0.025);
    let fog_factor = clamp(1.0 - exp(-cam_dist * fog_density * (0.72 + 0.52 * height_mist)), 0.0, 0.88);
    let fog_color = mix(vec3<f32>(0.052, 0.074, 0.125), accent * 0.14, clamp(nitro * 0.35 + 0.10, 0.0, 0.55));

    var hdr = ambient + lo + emissive;
    hdr = mix(hdr, fog_color, fog_factor);

    // Output Linear HDR (Post-Process pass handles Bloom, ACES Filmic & Gamma!)
    return vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
}
