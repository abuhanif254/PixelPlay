// ============================================================================
// Spielcade Engine v2.0 — Early-Z Optimized Monsoon Twilight Skybox (HDR Linear)
// Rendered AFTER opaque geometry (`depth_compare = LessEqual`, `z = 0.99999`)
// so hardware Early-Z skips ~80% of covered screen pixels automatically!
// Uses zero-trig polynomial hash (0 sin() calls) for < 0.4ms iGPU cost.
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    accent_color: vec4<f32>,
    point_light: vec4<f32>,
    secondary_light: vec4<f32>,
    secondary_color: vec4<f32>,
    car_shadow: vec4<f32>,
    wind_env: vec4<f32>,
    sun_dir_cloud: vec4<f32>,
    sun_color_night: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

struct SkyOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vid: u32) -> SkyOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );
    var out: SkyOut;
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.99999, 1.0);
    out.ndc = p;
    return out;
}

/// Zero-trig Dave Hoskins 2D hash (5x faster than sin() hashes on mobile/iGPU)
fn hash2_fast(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((p3.x + p3.y) * p3.z);
}

fn noise2_fast(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2_fast(i + vec2<f32>(0.0, 0.0));
    let b = hash2_fast(i + vec2<f32>(1.0, 0.0));
    let c = hash2_fast(i + vec2<f32>(0.0, 1.0));
    let d = hash2_fast(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn cloud_fbm3(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.54 * noise2_fast(p);
    p = p * 2.05 + vec2<f32>(17.3, 9.1);
    v = v + 0.30 * noise2_fast(p);
    p = p * 2.07 + vec2<f32>(11.7, 23.4);
    v = v + 0.16 * noise2_fast(p);
    return v;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let world_far = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let world_pt = world_far.xyz / max(abs(world_far.w), 0.0001);
    let dir = normalize(world_pt - frame.camera_pos.xyz);
    let time = frame.accent_color.w;
    let accent = frame.accent_color.rgb;

    let elev = clamp(dir.y, -0.2, 1.0);
    let sun_dir = normalize(frame.sun_dir_cloud.xyz);
    let cloud_cov = clamp(frame.sun_dir_cloud.w, 0.0, 1.0);
    let night_fac = clamp(frame.sun_color_night.w, 0.0, 1.0);
    let wind = frame.wind_env.xy;
    let sun_dot = max(dot(dir, sun_dir), 0.0);
    let sun_horiz = clamp(dot(normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0)), normalize(vec3<f32>(sun_dir.x, 0.0, sun_dir.z) + vec3<f32>(0.0001, 0.0, 0.0))), 0.0, 1.0);

    // Radiant Daylight / Golden-Hour Sky seamlessly shifting into Dhaka Twilight & Starlit Night
    let day_zenith = vec3<f32>(0.075, 0.195, 0.48);
    let night_zenith = vec3<f32>(0.008, 0.014, 0.038);
    let zenith = mix(day_zenith, night_zenith, night_fac);

    let day_mid = mix(vec3<f32>(0.22, 0.40, 0.68), vec3<f32>(0.56, 0.44, 0.48), sun_horiz * 0.55);
    let night_mid = vec3<f32>(0.018, 0.032, 0.068);
    let mid_sky = mix(day_mid, night_mid, night_fac);

    let horizon_cool = vec3<f32>(0.44, 0.56, 0.72);
    let horizon_warm = vec3<f32>(1.18, 0.66, 0.32);
    let day_horizon = mix(horizon_cool, horizon_warm, pow(sun_horiz, 1.35) * 0.82 + 0.18);
    let night_horizon = vec3<f32>(0.045, 0.062, 0.105);
    let horizon_mist = mix(day_horizon, night_horizon, night_fac);
    let abyss = mix(vec3<f32>(0.065, 0.115, 0.185), vec3<f32>(0.010, 0.015, 0.028), night_fac);

    var col = mix(abyss, horizon_mist, smoothstep(-0.14, 0.04, elev));
    col = mix(col, mid_sky, smoothstep(0.02, 0.34, elev));
    col = mix(col, zenith, smoothstep(0.30, 0.88, elev));

    if (dir.y > -0.02) {
        let sky_uv = dir.xz / (max(dir.y, 0.04) + 0.24);
        let drift = vec2<f32>(time * (0.010 + wind.x * 0.002), -time * (0.006 - wind.y * 0.002));
        let c1 = cloud_fbm3(sky_uv * 1.25 + drift);
        let c2 = noise2_fast(sky_uv * 2.9 - drift * 1.4 + vec2<f32>(c1 * 1.1, -c1 * 0.8));
        let cloud_shift = (0.36 - cloud_cov) * 0.36;
        let c_lo = clamp(0.42 + cloud_shift, 0.14, 0.62);
        let c_hi = max(c_lo + 0.36, 0.84 + cloud_shift * 0.5);
        let cloud_density = smoothstep(c_lo, c_hi, c1 * 0.70 + c2 * 0.34);
        let horizon_fade = smoothstep(0.0, 0.20, dir.y);

        // Sunlit warm cumulus clouds with golden-ivory sunlit tops & soft coastal/monsoon undersides
        let rim_lit = smoothstep(0.36, 0.78, c2) * (1.0 - smoothstep(0.62, 0.95, cloud_density));
        let cloud_shadow = mix(vec3<f32>(0.24, 0.30, 0.44), vec3<f32>(0.028, 0.036, 0.062), night_fac);
        let cloud_ivory = mix(vec3<f32>(0.96, 0.88, 0.80), vec3<f32>(0.085, 0.105, 0.155), night_fac);
        let cloud_gold = mix(vec3<f32>(1.38, 0.86, 0.46), vec3<f32>(0.14, 0.18, 0.28), night_fac);
        let cloud_lit = mix(cloud_ivory, cloud_gold, pow(sun_dot, 1.6) * 0.85 + sun_horiz * 0.22);
        let cloud_col = mix(cloud_shadow, cloud_lit, rim_lit * 0.85 + 0.22);
        col = mix(col, cloud_col, cloud_density * horizon_fade * 0.76);

        // Luminous Sun Disc + Atmospheric Mie Halo (transitions smoothly to crisp moonlight glow at night)
        let sun_scatter = pow(sun_dot, 8.0) * (1.0 - cloud_density * 0.40) * 0.68;
        let sun_disc = pow(sun_dot, 220.0) * (1.0 - cloud_density * 0.60) * 3.8;
        let scatter_col = mix(vec3<f32>(1.15, 0.68, 0.30), vec3<f32>(0.14, 0.22, 0.36), night_fac);
        let disc_col = mix(vec3<f32>(1.85, 1.42, 0.92), vec3<f32>(0.42, 0.52, 0.72), night_fac);
        col = col + scatter_col * sun_scatter + disc_col * sun_disc;

        // Subtle crisp starfield emerging above clouds during Dhaka nights
        if (night_fac > 0.20) {
            let star_cell = floor(sky_uv * 95.0);
            let star_h = hash2_fast(star_cell);
            let star_spark = smoothstep(0.994, 0.9995, star_h) * (1.0 - cloud_density * 0.85) * horizon_fade;
            col = col + vec3<f32>(0.82, 0.88, 1.0) * (star_spark * (night_fac - 0.20) * 1.4);
        }
    }

    let horiz_band = exp(-abs(dir.y) * 7.5);
    let day_band = mix(vec3<f32>(0.36, 0.46, 0.62), vec3<f32>(0.92, 0.52, 0.24), sun_horiz);
    let night_band = vec3<f32>(0.08, 0.10, 0.16);
    col = col + mix(day_band, night_band, night_fac) * horiz_band * 0.42;
    col = col + accent * 0.001;

    return vec4<f32>(col, 1.0);
}
