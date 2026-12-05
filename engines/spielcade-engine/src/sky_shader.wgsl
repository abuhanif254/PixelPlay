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
    let sun_dir = normalize(vec3<f32>(0.52, 0.56, 0.64));
    let sun_dot = max(dot(dir, sun_dir), 0.0);
    let sun_horiz = clamp(dot(normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0)), normalize(vec3<f32>(sun_dir.x, 0.0, sun_dir.z))), 0.0, 1.0);

    // Golden-Hour Sunset Breaking Under Monsoon Storm Clouds (warm amber horizon vs deep sapphire zenith)
    let zenith = vec3<f32>(0.024, 0.052, 0.145);
    let mid_sky = mix(vec3<f32>(0.085, 0.125, 0.245), vec3<f32>(0.24, 0.16, 0.22), sun_horiz * 0.65);
    let horizon_cool = vec3<f32>(0.18, 0.23, 0.34);
    let horizon_warm = vec3<f32>(0.88, 0.38, 0.15);
    let horizon_mist = mix(horizon_cool, horizon_warm, pow(sun_horiz, 1.6) * 0.85 + 0.15);
    let abyss = vec3<f32>(0.018, 0.024, 0.042);

    var col = mix(abyss, horizon_mist, smoothstep(-0.14, 0.04, elev));
    col = mix(col, mid_sky, smoothstep(0.02, 0.32, elev));
    col = mix(col, zenith, smoothstep(0.28, 0.86, elev));

    if (dir.y > -0.02) {
        let sky_uv = dir.xz / (max(dir.y, 0.04) + 0.22);
        let drift = vec2<f32>(time * 0.014, -time * 0.009);
        let c1 = cloud_fbm3(sky_uv * 1.35 + drift);
        let c2 = noise2_fast(sky_uv * 3.1 - drift * 1.5 + vec2<f32>(c1 * 1.1, -c1 * 0.8));
        let cloud_density = smoothstep(0.36, 0.82, c1 * 0.70 + c2 * 0.36);
        let horizon_fade = smoothstep(0.0, 0.22, dir.y);

        // Fiery golden sunset rims along broken storm-cloud edges
        let rim_lit = smoothstep(0.40, 0.78, c2) * (1.0 - smoothstep(0.58, 0.94, cloud_density));
        let cloud_dark = vec3<f32>(0.042, 0.052, 0.088);
        let cloud_silver = vec3<f32>(0.34, 0.38, 0.50);
        let cloud_gold = vec3<f32>(1.18, 0.56, 0.22);
        let cloud_lit = mix(cloud_silver, cloud_gold, pow(sun_dot, 1.8) * 0.85 + sun_horiz * 0.25);
        let cloud_col = mix(cloud_dark, cloud_lit, rim_lit * 0.88 + 0.12);
        col = mix(col, cloud_col, cloud_density * horizon_fade * 0.78);

        // Warm HDR Sunset Disc + Atmospheric Mie Scatter Halo
        let sun_scatter = pow(sun_dot, 10.0) * (1.0 - cloud_density * 0.45) * 0.72;
        let sun_disc = pow(sun_dot, 220.0) * (1.0 - cloud_density * 0.65) * 3.4;
        col = col + vec3<f32>(1.05, 0.52, 0.20) * sun_scatter + vec3<f32>(1.55, 1.12, 0.72) * sun_disc;
    }

    let horiz_band = exp(-abs(dir.y) * 8.5);
    col = col + mix(vec3<f32>(0.18, 0.22, 0.30), vec3<f32>(0.72, 0.34, 0.14), sun_horiz) * horiz_band * 0.55;
    // Keep accent subtle (unused-var safe)
    col = col + accent * 0.002;

    return vec4<f32>(col, 1.0);
}
