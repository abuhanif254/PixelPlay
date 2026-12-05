// ============================================================================
// Spielcade Engine v2.0 — Ultra-Lean Depth-Only Cascaded Shadow Map Shader
// Vertex-only pass (zero fragment work) rendering Near & Far orthographic
// cascades into a 2048x1024 Depth32Float side-by-side shadow atlas.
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

@vertex
fn vs_shadow(in: ShadowVertexIn) -> @builtin(position) vec4<f32> {
    let world_pos = obj.model * vec4<f32>(in.position, 1.0);
    return shadow_pass.light_view_proj * world_pos;
}
