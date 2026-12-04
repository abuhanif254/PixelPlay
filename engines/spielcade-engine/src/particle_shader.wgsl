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
    // Soft radial/streak energy falloff from quad center
    let d = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let dist2 = dot(d, d);
    let falloff = clamp(1.0 - dist2, 0.0, 1.0);
    let alpha = falloff * falloff * in.color.a;
    if (alpha < 0.005) {
        discard;
    }
    return vec4<f32>(in.color.rgb * alpha, alpha);
}
