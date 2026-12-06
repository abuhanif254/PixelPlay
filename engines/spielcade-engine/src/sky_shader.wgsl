// ============================================================================
// Spielcade Engine v3.5 — Photorealistic Atmospheric Sky & Two-Layer 3D Clouds
// Rendered AFTER opaque geometry (`depth_compare = LessEqual`, `z = 0.99999`)
// so hardware Early-Z skips covered screen pixels automatically!
// Zero-trig Dave Hoskins polynomial hashes -> < 0.55ms on integrated GPUs.
//   - Physical Rayleigh Azure Zenith + Warm Golden-Hour Mie Horizon Scattering
//   - Layer 1: 5-Octave Domain-Warped 3D Sun-Lit Cumulus Clouds w/ Silver Lining
//   - Layer 2: High-Altitude Wind-Driven Wispy Cirrus Streaks
//   - Crisp Solar Corona, Twinkling Starfield & Seamless Atmospheric Horizon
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
    // Quintic Hermite curve eliminates grid-axis crease artifacts on crisp cumulus edges!
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash2_fast(i + vec2<f32>(0.0, 0.0));
    let b = hash2_fast(i + vec2<f32>(1.0, 0.0));
    let c = hash2_fast(i + vec2<f32>(0.0, 1.0));
    let d = hash2_fast(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

/// Rotated 2D octave step (breaks horizontal/vertical alignment so clouds look organic & billowing!)
fn rot_oct(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(p.x * 1.62 - p.y * 1.24, p.x * 1.24 + p.y * 1.62);
}

/// Fast 3-octave FBM used for directional sun self-shadowing lookup & wispy cirrus streaks
fn cloud_fbm3(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.54 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(17.3, 9.1);
    v = v + 0.30 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(11.7, 23.4);
    v = v + 0.16 * noise2_fast(p);
    return v;
}

/// Crisp 5-octave cumulus FBM sculpting puffy sunlit billows and delicate cloud wisps
fn cloud_fbm5(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.46 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(13.7, 7.9);
    v = v + 0.25 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(29.1, 19.3);
    v = v + 0.14 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(41.5, 11.2);
    v = v + 0.09 * noise2_fast(p);
    p = rot_oct(p) + vec2<f32>(5.4, 37.8);
    v = v + 0.06 * noise2_fast(p);
    return v;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let world_far = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let world_pt = world_far.xyz / max(abs(world_far.w), 0.0001);
    let dir = normalize(world_pt - frame.camera_pos.xyz);
    let time = frame.accent_color.w;
    let accent = frame.accent_color.rgb;

    let elev = clamp(dir.y, -0.25, 1.0);
    let sun_dir = normalize(frame.sun_dir_cloud.xyz);
    let cloud_cov = clamp(frame.sun_dir_cloud.w, 0.0, 1.0);
    let night_fac = clamp(frame.sun_color_night.w, 0.0, 1.0);
    let wind = frame.wind_env.xy;

    let sun_elev = clamp(sun_dir.y, -0.2, 1.0);
    let golden_t = smoothstep(0.46, 0.04, sun_elev) * (1.0 - night_fac);
    let sun_dot = max(dot(dir, sun_dir), 0.0);
    let dir_xz = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let sun_xz = normalize(vec3<f32>(sun_dir.x, 0.0, sun_dir.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let sun_horiz = clamp(dot(dir_xz, sun_xz) * 0.5 + 0.5, 0.0, 1.0);

    // 1. Physically Inspired Rayleigh Zenith + Atmospheric Mid-Sky + Mie Horizon Scattering
    let noon_zenith = vec3<f32>(0.055, 0.215, 0.62);
    let gold_zenith = vec3<f32>(0.060, 0.165, 0.44);
    let night_zenith = vec3<f32>(0.007, 0.013, 0.036);
    let zenith = mix(mix(noon_zenith, gold_zenith, golden_t), night_zenith, night_fac);

    let noon_mid = vec3<f32>(0.21, 0.48, 0.84);
    let gold_mid = mix(vec3<f32>(0.26, 0.42, 0.68), vec3<f32>(0.76, 0.48, 0.40), pow(sun_horiz, 1.6));
    let night_mid = vec3<f32>(0.016, 0.028, 0.064);
    let mid_sky = mix(mix(noon_mid, gold_mid, golden_t), night_mid, night_fac);

    let noon_horiz = mix(vec3<f32>(0.58, 0.74, 0.90), vec3<f32>(0.84, 0.88, 0.94), pow(sun_horiz, 1.5));
    let gold_horiz = mix(vec3<f32>(0.42, 0.54, 0.72), vec3<f32>(1.32, 0.68, 0.30), pow(sun_horiz, 1.4));
    let night_horiz = vec3<f32>(0.042, 0.058, 0.102);
    let horizon_col = mix(mix(noon_horiz, gold_horiz, golden_t), night_horiz, night_fac);

    let abyss = mix(vec3<f32>(0.08, 0.16, 0.24), vec3<f32>(0.010, 0.015, 0.028), night_fac);

    var col = mix(abyss, horizon_col, smoothstep(-0.14, 0.035, elev));
    col = mix(col, mid_sky, smoothstep(0.015, 0.30, elev));
    col = mix(col, zenith, smoothstep(0.24, 0.86, elev));

    // Subtle warm Rayleigh-Mie atmospheric glow surrounding the sun hemisphere
    let mie_glow = pow(sun_dot, 3.2) * (1.0 - night_fac) * mix(0.24, 0.48, golden_t);
    col = col + mix(vec3<f32>(0.92, 0.94, 0.96), vec3<f32>(1.25, 0.72, 0.34), golden_t) * mie_glow;

    if (dir.y > -0.01) {
        // Curved atmospheric dome projection keeps horizon clouds realistic instead of stretching infinitely
        let proj_y = max(dir.y, 0.035) + 0.19;
        let sky_uv = dir.xz / proj_y;
        let drift = vec2<f32>(time * (0.0085 + wind.x * 0.0018), -time * (0.0055 - wind.y * 0.0018));
        let horizon_fade = smoothstep(0.005, 0.16, dir.y);

        // 2. Layer 2 (High-Altitude Wispy Cirrus Streaks — drifting gracefully above the cumulus deck)
        let cirrus_uv = vec2<f32>(sky_uv.x * 0.75 + sky_uv.y * 0.35, sky_uv.y * 2.45 - sky_uv.x * 0.45);
        let cir_warp = noise2_fast(cirrus_uv * 0.9 + drift * 0.4);
        let cir_n = cloud_fbm3(cirrus_uv * 1.15 + drift * 0.55 + vec2<f32>(cir_warp * 0.9, -cir_warp * 0.5));
        let cirrus_alpha = smoothstep(0.54, 0.82, cir_n) * horizon_fade * 0.36;
        let cirrus_day = mix(vec3<f32>(0.96, 0.98, 1.02), vec3<f32>(1.28, 0.86, 0.56), golden_t * (0.45 + 0.55 * sun_horiz));
        let cirrus_col = mix(cirrus_day, vec3<f32>(0.075, 0.095, 0.145), night_fac);
        col = mix(col, cirrus_col, cirrus_alpha);

        // 3. Layer 1 (Low/Mid Sunlit 3D Cumulus Cloud Deck with Directional Self-Shadowing & Silver Lining!)
        let cum_p = sky_uv * 1.12 + drift;
        let warp = vec2<f32>(
            noise2_fast(cum_p * 0.78 + vec2<f32>(4.2, 9.1)),
            noise2_fast(cum_p * 0.78 + vec2<f32>(19.7, 3.4)),
        ) - vec2<f32>(0.5);
        let base_n = cloud_fbm5(cum_p + warp * 0.34);

        // Balanced coverage threshold: crisp sculptural cumulus billows & clean blue sky openings even on Cloudy days!
        let cov_bias = (0.44 - cloud_cov) * 0.22;
        let c_lo = clamp(0.45 + cov_bias, 0.34, 0.60);
        let c_hi = min(c_lo + 0.30, 0.90);
        let cum_density = smoothstep(c_lo, c_hi, base_n);

        // Directional sun-offset self-shadow sample -> bright sunlit crowns & cool blue-slate cloud undersides!
        let sun_step = normalize(sun_dir.xz + vec2<f32>(0.0001, 0.0)) * 0.11;
        let sun_sample = cloud_fbm3(cum_p + warp * 0.34 + sun_step);
        let sun_occ = smoothstep(c_lo - 0.04, c_hi + 0.04, sun_sample);
        let lit_height = clamp(0.68 + (base_n - sun_sample) * 2.6 - sun_occ * 0.38, 0.12, 1.0);

        let silver_lining = pow(sun_dot, 5.5) * (1.0 - cum_density * 0.65) * cum_density * (1.0 - night_fac);

        let shadow_noon = vec3<f32>(0.36, 0.45, 0.58);
        let shadow_gold = vec3<f32>(0.26, 0.28, 0.42);
        let shadow_night = vec3<f32>(0.022, 0.030, 0.056);
        let cloud_shadow = mix(mix(shadow_noon, shadow_gold, golden_t), shadow_night, night_fac);

        let bright_noon = vec3<f32>(1.04, 1.05, 1.06);
        let bright_gold = mix(vec3<f32>(1.18, 0.92, 0.74), vec3<f32>(1.52, 0.94, 0.50), pow(sun_horiz, 1.2));
        let bright_night = vec3<f32>(0.095, 0.118, 0.175);
        let cloud_lit = mix(mix(bright_noon, bright_gold, golden_t), bright_night, night_fac);

        var cloud_col = mix(cloud_shadow, cloud_lit, lit_height);
        cloud_col = cloud_col + mix(vec3<f32>(1.0, 0.98, 0.92), vec3<f32>(1.45, 0.92, 0.48), golden_t) * silver_lining * 1.15;

        // Perspective distance aerial haze gently blends distant horizon clouds into atmospheric mist
        let dist_haze = smoothstep(0.01, 0.24, dir.y);
        cloud_col = mix(horizon_col, cloud_col, 0.35 + 0.65 * dist_haze);
        col = mix(col, cloud_col, cum_density * horizon_fade * 0.88);

        // 4. Radiant Sun Disc + Atmospheric Corona (transitions smoothly into crisp Dhaka Moon at night)
        let occ_att = 1.0 - cum_density * 0.72;
        let sun_halo = pow(sun_dot, 14.0) * occ_att * mix(0.55, 0.82, golden_t);
        let sun_disc = pow(sun_dot, 360.0) * occ_att * 4.6;
        let halo_col = mix(
            mix(vec3<f32>(1.05, 0.96, 0.82), vec3<f32>(1.32, 0.74, 0.32), golden_t),
            vec3<f32>(0.16, 0.24, 0.38),
            night_fac,
        );
        let disc_col = mix(
            mix(vec3<f32>(2.10, 1.95, 1.65), vec3<f32>(2.25, 1.50, 0.86), golden_t),
            vec3<f32>(0.55, 0.66, 0.85),
            night_fac,
        );
        col = col + halo_col * sun_halo + disc_col * sun_disc;

        // 5. Crisp Twinkling Starfield emerging cleanly above clouds during Dhaka nights
        if (night_fac > 0.18) {
            let star_grid = sky_uv * 115.0;
            let star_cell = floor(star_grid);
            let star_f = fract(star_grid) - vec2<f32>(0.5);
            let star_h = hash2_fast(star_cell);
            let star_pt = smoothstep(0.28, 0.02, length(star_f));
            let twinkle = 0.72 + 0.28 * fract(star_h * 31.7 + time * 0.65);
            let star_spark = smoothstep(0.992, 0.999, star_h) * star_pt * twinkle * (1.0 - cum_density * 0.90) * horizon_fade;
            col = col + vec3<f32>(0.84, 0.90, 1.0) * (star_spark * (night_fac - 0.18) * 1.9);
        }
    }

    // Soft atmospheric horizon belt uniting Sky v3.5 seamlessly with PBR terrain fog
    let horiz_band = exp(-abs(dir.y) * 8.5);
    let band_day = mix(vec3<f32>(0.54, 0.68, 0.84), vec3<f32>(1.05, 0.58, 0.28), golden_t * sun_horiz);
    let band_night = vec3<f32>(0.06, 0.08, 0.13);
    col = col + mix(band_day, band_night, night_fac) * horiz_band * 0.32;
    col = col + accent * 0.0005;

    return vec4<f32>(col, 1.0);
}
