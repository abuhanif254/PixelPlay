// ============================================================================
// Spielcade 2.0 — Procedural Monsoon Twilight Storm Skybox Shader (HDR Linear)
// Zero vertex buffer (3-vertex full-screen triangle), multi-octave FBM storm
// cloud deck backlit by distant cyber-canyon cyan/crimson horizon haze.
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz = eye, w = fog_density
    accent_color: vec4<f32>,    // rgb = accent, w = elapsed_sec
    point_light: vec4<f32>,     // xyz = primary dynamic light pos, w = intensity
    secondary_light: vec4<f32>, // xyz = tail / drift plasma pos, w = intensity
    secondary_color: vec4<f32>, // rgb = secondary light color, w = nitro_intensity
    car_shadow: vec4<f32>,      // xyz = car pos, w = car yaw_rad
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
    out.clip_pos = vec4<f32>(p, 0.9999, 1.0);
    out.ndc = p;
    return out;
}

fn hash2(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i + vec2<f32>(0.0, 0.0));
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.52;
    for (var i = 0; i < 5; i = i + 1) {
        v = v + a * noise2(p);
        p = p * 2.04 + vec2<f32>(19.3, 7.1);
        a = a * 0.49;
    }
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

    // Rich stormy coastal twilight palette (linear HDR)
    let zenith = vec3<f32>(0.015, 0.024, 0.058);
    let mid_sky = vec3<f32>(0.048, 0.068, 0.125);
    let horizon_mist = vec3<f32>(0.095, 0.132, 0.195);
    let abyss = vec3<f32>(0.012, 0.016, 0.028);

    var col = mix(abyss, horizon_mist, smoothstep(-0.15, 0.04, elev));
    col = mix(col, mid_sky, smoothstep(0.02, 0.34, elev));
    col = mix(col, zenith, smoothstep(0.28, 0.85, elev));

    // Volumetric monsoon storm clouds projected onto upper sky dome
    if (dir.y > -0.02) {
        let sky_uv = dir.xz / (max(dir.y, 0.04) + 0.22);
        let drift = vec2<f32>(time * 0.018, -time * 0.011);
        let c1 = fbm(sky_uv * 1.45 + drift);
        let c2 = fbm(sky_uv * 3.1 - drift * 1.7 + vec2<f32>(c1 * 1.3, -c1 * 0.9));
        let cloud_density = smoothstep(0.36, 0.82, c1 * 0.68 + c2 * 0.42);
        let horizon_fade = smoothstep(0.0, 0.24, dir.y);

        // Moonlight silver-blue cloud tops vs moody dark thunder undersides
        let silver_lining = smoothstep(0.42, 0.78, c2) * (1.0 - smoothstep(0.65, 0.95, cloud_density));
        let cloud_dark = vec3<f32>(0.022, 0.030, 0.052);
        let cloud_lit = vec3<f32>(0.22, 0.29, 0.44);
        let cloud_col = mix(cloud_dark, cloud_lit, silver_lining * 0.85 + 0.15);
        col = mix(col, cloud_col, cloud_density * horizon_fade * 0.82);

        // Subtle volumetric moonlight glow break behind clouds
        let moon_dir = normalize(vec3<f32>(0.34, 0.42, 0.84));
        let moon_dot = max(dot(dir, moon_dir), 0.0);
        let moon_halo = pow(moon_dot, 18.0) * (1.0 - cloud_density * 0.55) * 0.42;
        col = col + vec3<f32>(0.45, 0.62, 0.92) * moon_halo;
    }

    // Subtle canyon mist horizon glow (distant Neo-Kagoshima cyber scatter)
    let horiz_band = exp(-abs(dir.y) * 9.5);
    col = col + mix(accent * 0.09, vec3<f32>(0.14, 0.19, 0.28), 0.65) * horiz_band;

    return vec4<f32>(col, 1.0);
}
