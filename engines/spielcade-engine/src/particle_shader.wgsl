// ============================================================================
// Spielcade 2.0 — Additive HDR 3D Particle & VFX Ribbon Shader
// Single-draw-call GPU renderer for:
//   - Golden-orange hot drift sparks
//   - Wet-asphalt tire spray mist
//   - Glowing crimson tail-light trails
//   - Diagonal monsoon rain streaks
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

struct ParticleVertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>, // rgb = HDR color, a = opacity
};

struct ParticleOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_particle(in: ParticleVertex) -> ParticleOut {
    var out: ParticleOut;
    out.clip_pos = frame.view_proj * vec4<f32>(in.position, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}

@fragment
fn fs_particle(in: ParticleOut) -> @location(0) vec4<f32> {
    // Soft radial/streak energy falloff from quad center (Additive HDR sparks, trails & rain)
    let d = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let dist2 = dot(d, d);
    let falloff = clamp(1.0 - dist2, 0.0, 1.0);
    let alpha = falloff * falloff * in.color.a;
    if (alpha < 0.005) {
        discard;
    }
    return vec4<f32>(in.color.rgb * alpha, alpha);
}

@fragment
fn fs_skidmark(in: ParticleOut) -> @location(0) vec4<f32> {
    // Vulcanized dual-tread rubber skidmark / puddle wake ribbon decal (Alpha-Blended)
    let edge = abs(in.uv.x - 0.5) * 2.0;
    let width_mask = 1.0 - smoothstep(0.68, 1.0, edge);
    let groove = 0.78 + 0.22 * cos(in.uv.x * 18.849556);
    let chatter = 0.88 + 0.12 * sin(in.uv.y * 14.0);
    let alpha = clamp(width_mask * groove * chatter * in.color.a, 0.0, 0.88);
    if (alpha < 0.008) {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}

@fragment
fn fs_smoke(in: ParticleOut) -> @location(0) vec4<f32> {
    // Soft volumetric billowed tire drift smoke & rain rooster spray puff (Alpha-Blended)
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let r2 = dot(p, p);
    let core = clamp(1.0 - r2, 0.0, 1.0);
    let lobe = 0.84 + 0.16 * sin(p.x * 4.5 + p.y * 3.1) * cos(p.y * 4.2 - p.x * 2.4);
    let alpha = clamp(core * core * lobe * in.color.a, 0.0, 0.72);
    if (alpha < 0.008) {
        discard;
    }
    // 3D top-lit skylight rim vs subtle shaded underside so smoke reads with volumetric depth
    let top_shade = clamp(0.76 + 0.30 * p.y, 0.52, 1.12);
    return vec4<f32>(in.color.rgb * top_shade, alpha);
}
