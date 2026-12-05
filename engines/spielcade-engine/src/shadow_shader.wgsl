// ============================================================================
// Spielcade Engine v2.0 — Ultra-Lean Depth-Only Cascaded Shadow Map Shader
// Supports both single-object (`vs_shadow`) and GPU-instanced (`vs_shadow_instanced`)
// rendering into a 2048x1024 Depth32Float side-by-side shadow atlas.
// ============================================================================

struct ShadowPassUniforms {
    light_view_proj: mat4x4<f32>,
};

struct ObjectUniforms {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    pbr_params: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> shadow_pass: ShadowPassUniforms;

@group(1) @binding(0)
var<uniform> obj: ObjectUniforms;

struct ShadowVertexIn {
    @location(0) position: vec3<f32>,
};

struct ShadowInstanceIn {
    @location(5) m0: vec4<f32>,
    @location(6) m1: vec4<f32>,
    @location(7) m2: vec4<f32>,
    @location(8) m3: vec4<f32>,
};

@vertex
fn vs_shadow(in: ShadowVertexIn) -> @builtin(position) vec4<f32> {
    let world_pos = obj.model * vec4<f32>(in.position, 1.0);
    return shadow_pass.light_view_proj * world_pos;
}

@vertex
fn vs_shadow_instanced(in: ShadowVertexIn, inst: ShadowInstanceIn) -> @builtin(position) vec4<f32> {
    let inst_model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    let world_pos = inst_model * vec4<f32>(in.position, 1.0);
    return shadow_pass.light_view_proj * world_pos;
}
