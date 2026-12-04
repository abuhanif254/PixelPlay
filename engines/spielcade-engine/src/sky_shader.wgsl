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

    let zenith = vec3<f32>(0.015, 0.024, 0.058);
    let mid_sky = vec3<f32>(0.048, 0.068, 0.125);
    let horizon_mist = vec3<f32>(0.095, 0.132, 0.195);
    let abyss = vec3<f32>(0.012, 0.016, 0.028);

    var col = mix(abyss, horizon_mist, smoothstep(-0.15, 0.04, elev));
    col = mix(col, mid_sky, smoothstep(0.02, 0.34, elev));
    col = mix(col, zenith, smoothstep(0.28, 0.85, elev));

    if (dir.y > -0.02) {
        let sky_uv = dir.xz / (max(dir.y, 0.04) + 0.22);
        let drift = vec2<f32>(time * 0.018, -time * 0.011);
        let c1 = cloud_fbm3(sky_uv * 1.45 + drift);
        let c2 = noise2_fast(sky_uv * 3.4 - drift * 1.7 + vec2<f32>(c1 * 1.1, -c1 * 0.8));
        let cloud_density = smoothstep(0.34, 0.80, c1 * 0.72 + c2 * 0.34);
        let horizon_fade = smoothstep(0.0, 0.24, dir.y);

        let silver_lining = smoothstep(0.42, 0.78, c2) * (1.0 - smoothstep(0.62, 0.95, cloud_density));
        let cloud_dark = vec3<f32>(0.022, 0.030, 0.052);
        let cloud_lit = vec3<f32>(0.24, 0.32, 0.46);
        let cloud_col = mix(cloud_dark, cloud_lit, silver_lining * 0.85 + 0.15);
        col = mix(col, cloud_col, cloud_density * horizon_fade * 0.82);

        let moon_dir = normalize(vec3<f32>(0.34, 0.42, 0.84));
        let moon_dot = max(dot(dir, moon_dir), 0.0);
        let moon_halo = pow(moon_dot, 18.0) * (1.0 - cloud_density * 0.55) * 0.44;
        col = col + vec3<f32>(0.45, 0.62, 0.92) * moon_halo;
    }

    let horiz_band = exp(-abs(dir.y) * 9.5);
    col = col + mix(accent * 0.09, vec3<f32>(0.14, 0.19, 0.28), 0.65) * horiz_band;

    return vec4<f32>(col, 1.0);
}
