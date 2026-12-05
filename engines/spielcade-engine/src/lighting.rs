//! Spielcade Engine v2.0 — 32-Light Dynamic Forward+ Buffer (Point & Spotlights)
//!
//! Packed into a single WebGL2-safe UBO (2,208 bytes, well under the 16 KB downlevel cap)
//! alongside the 2-Cascade PCF Shadow Map matrices so all dynamic lighting & shadows bind
//! in a single `@group(3)` slot across both WebGPU and WebGL2.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::shadow::{CASCADE_SPLIT_DIST, SHADOW_ATLAS_HEIGHT, SHADOW_ATLAS_WIDTH};

pub const MAX_DYNAMIC_LIGHTS: usize = 32;

/// Single point light or directional cone spotlight (64 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct DynamicLight {
    /// xyz = world position, w = inverse_range (1.0 / max_radius)
    pub pos_range: [f32; 4],
    /// rgb = linear HDR color, w = radiant intensity
    pub color_int: [f32; 4],
    /// xyz = normalized spotlight forward direction (all zeros => omnidirectional point light),
    /// w = cos(outer_cone_angle)
    pub dir_cone: [f32; 4],
    /// x = 1.0 / max(cos(inner) - cos(outer), 0.001), yzw = reserved
    pub spot_params: [f32; 4],
}

impl Default for DynamicLight {
    fn default() -> Self {
        Self {
            pos_range: [0.0, 0.0, 0.0, 0.0],
            color_int: [0.0, 0.0, 0.0, 0.0],
            dir_cone: [0.0, 0.0, 0.0, -1.0],
            spot_params: [1.0, 0.0, 0.0, 0.0],
        }
    }
}

impl DynamicLight {
    /// Creates an omnidirectional point light (e.g., canyon streetlamp, tail glow, checkpoint gate).
    pub fn point(pos: Vec3, color: [f32; 3], intensity: f32, range: f32) -> Self {
        Self {
            pos_range: [pos.x, pos.y, pos.z, 1.0 / range.max(0.5)],
            color_int: [color[0], color[1], color[2], intensity],
            dir_cone: [0.0, 0.0, 0.0, -1.0],
            spot_params: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a focused cone spotlight (e.g., dual asymmetric car headlights).
    pub fn spot(
        pos: Vec3,
        dir: Vec3,
        color: [f32; 3],
        intensity: f32,
        range: f32,
        inner_cone_rad: f32,
        outer_cone_rad: f32,
    ) -> Self {
        let d = dir.normalize_or_zero();
        let cos_inner = inner_cone_rad.cos();
        let cos_outer = outer_cone_rad.cos().min(cos_inner - 0.005);
        Self {
            pos_range: [pos.x, pos.y, pos.z, 1.0 / range.max(0.5)],
            color_int: [color[0], color[1], color[2], intensity],
            dir_cone: [d.x, d.y, d.z, cos_outer],
            spot_params: [1.0 / (cos_inner - cos_outer).max(0.001), 0.0, 0.0, 0.0],
        }
    }
}

/// Complete `@group(3) @binding(0)` lighting & cascaded shadow uniform block (2,208 bytes).
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct LightingUniforms {
    pub shadow_vp_near: [[f32; 4]; 4],
    pub shadow_vp_far: [[f32; 4]; 4],
    /// x = cascade split distance (m), y = 1/atlas_w, z = 1/atlas_h, w = shadow strength (0..1)
    pub shadow_params: [f32; 4],
    /// x = active dynamic light count (0..32), yzw = reserved
    pub light_meta: [u32; 4],
    pub lights: [DynamicLight; MAX_DYNAMIC_LIGHTS],
}

impl Default for LightingUniforms {
    fn default() -> Self {
        Self {
            shadow_vp_near: Mat4::IDENTITY.to_cols_array_2d(),
            shadow_vp_far: Mat4::IDENTITY.to_cols_array_2d(),
            shadow_params: [
                CASCADE_SPLIT_DIST,
                1.0 / (SHADOW_ATLAS_WIDTH as f32),
                1.0 / (SHADOW_ATLAS_HEIGHT as f32),
                0.82,
            ],
            light_meta: [0, 0, 0, 0],
            lights: [DynamicLight::default(); MAX_DYNAMIC_LIGHTS],
        }
    }
}
