//! World-Space Axis-Aligned Bounding Boxes (AABB) & 6-Plane Gribb-Hartmann Camera Frustum Culler.

use glam::{Mat4, Vec3, Vec4};

#[derive(Copy, Clone, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Default for Aabb {
    fn default() -> Self {
        Self {
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
        }
    }
}

impl Aabb {
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x && self.min.y <= self.max.y && self.min.z <= self.max.z
    }

    pub fn from_positions(positions: &[[f32; 3]]) -> Self {
        let mut aabb = Self::default();
        for &p in positions {
            let v = Vec3::from_array(p);
            aabb.min = aabb.min.min(v);
            aabb.max = aabb.max.max(v);
        }
        if !aabb.is_valid() {
            Self {
                min: Vec3::splat(-0.5),
                max: Vec3::splat(0.5),
            }
        } else {
            aabb
        }
    }

    #[inline]
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    #[inline]
    pub fn half_extents(&self) -> Vec3 {
        (self.max - self.min) * 0.5
    }

    /// Transforms a local-space AABB into a conservative world-space AABB using Arvo's fast method.
    pub fn transformed(&self, m: Mat4) -> Self {
        if !self.is_valid() {
            return *self;
        }
        let c = self.center();
        let e = self.half_extents();
        let new_c = m.transform_point3(c);

        let ax = m.x_axis.truncate().abs();
        let ay = m.y_axis.truncate().abs();
        let az = m.z_axis.truncate().abs();
        let new_e = ax * e.x + ay * e.y + az * e.z;

        Self {
            min: new_c - new_e,
            max: new_c + new_e,
        }
    }
}

/// 6-plane perspective/orthographic frustum for WebGPU `[0, 1]` NDC depth (`glam::Mat4::perspective_rh`).
#[derive(Copy, Clone, Debug)]
pub struct Frustum {
    /// Plane equation `n.x * x + n.y * y + n.z * z + d >= 0` is inside.
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);

        let raw = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r2,      // Near (WebGPU z >= 0)
            r3 - r2, // Far  (WebGPU z <= w)
        ];

        let mut planes = [Vec4::ZERO; 6];
        for i in 0..6 {
            let len = raw[i].truncate().length();
            planes[i] = if len > 1e-6 { raw[i] / len } else { raw[i] };
        }
        Self { planes }
    }

    /// Returns `true` if the AABB intersects or is fully inside the camera frustum.
    #[inline]
    pub fn intersects_aabb(&self, aabb: &Aabb) -> bool {
        if !aabb.is_valid() {
            return true;
        }
        for p in &self.planes {
            let px = if p.x >= 0.0 { aabb.max.x } else { aabb.min.x };
            let py = if p.y >= 0.0 { aabb.max.y } else { aabb.min.y };
            let pz = if p.z >= 0.0 { aabb.max.z } else { aabb.min.z };
            if p.x * px + p.y * py + p.z * pz + p.w < 0.0 {
                return false;
            }
        }
        true
    }
}
