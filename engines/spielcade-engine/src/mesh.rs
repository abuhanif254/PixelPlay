use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct PbrVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub baked_ao: f32,
}

impl PbrVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32
    ];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PbrVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<PbrVertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn push_transformed(&mut self, other: &MeshData, transform: Mat4) {
        let base = self.vertices.len() as u32;
        let normal_mat = transform.inverse().transpose();
        self.vertices.reserve(other.vertices.len());
        self.indices.reserve(other.indices.len());

        for v in &other.vertices {
            let p = transform.transform_point3(Vec3::from_array(v.position));
            let n = normal_mat
                .transform_vector3(Vec3::from_array(v.normal))
                .normalize_or_zero();
            self.vertices.push(PbrVertex {
                position: p.to_array(),
                normal: if n.length_squared() > 0.0001 {
                    n.to_array()
                } else {
                    [0.0, 1.0, 0.0]
                },
                uv: v.uv,
                baked_ao: v.baked_ao,
            });
        }
        for &idx in &other.indices {
            self.indices.push(base + idx);
        }
    }
}

/// High-precision wet-asphalt studio plane with radial baked AO falloff.
pub fn build_studio_floor(half_extent: f32) -> MeshData {
    let vertices = vec![
        PbrVertex { position: [-half_extent, 0.0, -half_extent], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0], baked_ao: 0.72 },
        PbrVertex { position: [-half_extent, 0.0,  half_extent], normal: [0.0, 1.0, 0.0], uv: [0.0, 1.0], baked_ao: 0.72 },
        PbrVertex { position: [ half_extent, 0.0,  half_extent], normal: [0.0, 1.0, 0.0], uv: [1.0, 1.0], baked_ao: 0.72 },
        PbrVertex { position: [ half_extent, 0.0, -half_extent], normal: [0.0, 1.0, 0.0], uv: [1.0, 0.0], baked_ao: 0.72 },
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    MeshData { vertices, indices }
}

/// Smooth UV sphere for testing metallic chrome & roughness PBR response.
pub fn build_uv_sphere(radius: f32, rings: u32, sectors: u32) -> MeshData {
    let mut vertices = Vec::with_capacity(((rings + 1) * (sectors + 1)) as usize);
    let mut indices = Vec::with_capacity((rings * sectors * 6) as usize);

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        let y = phi.cos();
        let sin_phi = phi.sin();

        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let x = sin_phi * theta.cos();
            let z = sin_phi * theta.sin();
            let baked_ao = 0.65 + 0.35 * ((y + 1.0) * 0.5);

            vertices.push(PbrVertex {
                position: [x * radius, y * radius, z * radius],
                normal: [x, y, z],
                uv: [u, v],
                baked_ao,
            });
        }
    }

    let stride = sectors + 1;
    for r in 0..rings {
        for s in 0..sectors {
            let i0 = r * stride + s;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    MeshData { vertices, indices }
}

/// High-craft PBR Torus for kinetic specular grazing-angle showcase.
pub fn build_torus(major_r: f32, minor_r: f32, major_seg: u32, minor_seg: u32) -> MeshData {
    let mut vertices = Vec::with_capacity(((major_seg + 1) * (minor_seg + 1)) as usize);
    let mut indices = Vec::with_capacity((major_seg * minor_seg * 6) as usize);

    for i in 0..=major_seg {
        let u = i as f32 / major_seg as f32;
        let theta = u * std::f32::consts::TAU;
        let (sin_t, cos_t) = theta.sin_cos();

        for j in 0..=minor_seg {
            let v = j as f32 / minor_seg as f32;
            let phi = v * std::f32::consts::TAU;
            let (sin_p, cos_p) = phi.sin_cos();

            let r = major_r + minor_r * cos_p;
            let px = r * cos_t;
            let py = minor_r * sin_p;
            let pz = r * sin_t;

            let nx = cos_p * cos_t;
            let ny = sin_p;
            let nz = cos_p * sin_t;

            let baked_ao = 0.55 + 0.45 * ((cos_p + 1.0) * 0.5);

            vertices.push(PbrVertex {
                position: [px, py, pz],
                normal: [nx, ny, nz],
                uv: [u, v],
                baked_ao,
            });
        }
    }

    let stride = minor_seg + 1;
    for i in 0..major_seg {
        for j in 0..minor_seg {
            let i0 = i * stride + j;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }

    MeshData { vertices, indices }
}

/// Crisp architectural monolith box with per-face hard normals and ground-contact baked AO.
pub fn build_monolith_box(hx: f32, hy: f32, hz: f32) -> MeshData {
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        // +Z
        ([[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]], [0.0, 0.0, 1.0]),
        // -Z
        ([[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]], [0.0, 0.0, -1.0]),
        // +X
        ([[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]], [1.0, 0.0, 0.0]),
        // -X
        ([[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]], [-1.0, 0.0, 0.0]),
        // +Y
        ([[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]], [0.0, 1.0, 0.0]),
        // -Y
        ([[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]], [0.0, -1.0, 0.0]),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (f_idx, (corners, normal)) in faces.iter().enumerate() {
        let base = (f_idx * 4) as u32;
        for (c_idx, pos) in corners.iter().enumerate() {
            let ao = if pos[1] < 0.0 { 0.45 } else { 1.0 };
            let uv = match c_idx {
                0 => [0.0, 1.0],
                1 => [1.0, 1.0],
                2 => [1.0, 0.0],
                _ => [0.0, 0.0],
            };
            vertices.push(PbrVertex {
                position: *pos,
                normal: *normal,
                uv,
                baked_ao: ao,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    MeshData { vertices, indices }
}

/// Low-profile cylinder along the X axis (ideal for racing wheels & rims) or Y axis (pillars).
pub fn build_cylinder(radius: f32, width: f32, segments: u32, align_x: bool) -> MeshData {
    let segs = segments.max(8);
    let half_w = width * 0.5;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Side tread wall
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let angle = u * std::f32::consts::TAU;
        let (s, c) = angle.sin_cos();

        let (p0, p1, n) = if align_x {
            ([-half_w, c * radius, s * radius], [half_w, c * radius, s * radius], [0.0, c, s])
        } else {
            ([c * radius, -half_w, s * radius], [c * radius, half_w, s * radius], [c, 0.0, s])
        };

        vertices.push(PbrVertex { position: p0, normal: n, uv: [u, 0.0], baked_ao: 0.8 });
        vertices.push(PbrVertex { position: p1, normal: n, uv: [u, 1.0], baked_ao: 0.8 });
    }
    for i in 0..segs {
        let i0 = i * 2;
        let i1 = i0 + 1;
        let i2 = i0 + 2;
        let i3 = i0 + 3;
        if align_x {
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        } else {
            indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }

    // End caps
    for &side in &[-1.0_f32, 1.0_f32] {
        let center_idx = vertices.len() as u32;
        let (center_pos, cap_n) = if align_x {
            ([side * half_w, 0.0, 0.0], [side, 0.0, 0.0])
        } else {
            ([0.0, side * half_w, 0.0], [0.0, side, 0.0])
        };
        vertices.push(PbrVertex {
            position: center_pos,
            normal: cap_n,
            uv: [0.5, 0.5],
            baked_ao: 0.65,
        });

        let ring_start = vertices.len() as u32;
        for i in 0..=segs {
            let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (s, c) = angle.sin_cos();
            let pos = if align_x {
                [side * half_w, c * radius, s * radius]
            } else {
                [c * radius, side * half_w, s * radius]
            };
            vertices.push(PbrVertex {
                position: pos,
                normal: cap_n,
                uv: [0.5 + 0.5 * c, 0.5 + 0.5 * s],
                baked_ao: 0.92,
            });
        }
        for i in 0..segs {
            let a = ring_start + i;
            let b = ring_start + i + 1;
            let flip = (side > 0.0) ^ align_x;
            if flip {
                indices.extend_from_slice(&[center_idx, b, a]);
            } else {
                indices.extend_from_slice(&[center_idx, a, b]);
            }
        }
    }

    MeshData { vertices, indices }
}

/// Sculpted tapered wedge prism (for aerodynamic hypercar nose, canopy, rear diffuser, and spoilers).
pub fn build_tapered_prism(
    half_w_bottom: f32,
    half_w_top: f32,
    height: f32,
    half_l_bottom: f32,
    half_l_top: f32,
    top_z_shift: f32,
) -> MeshData {
    let b0 = Vec3::new(-half_w_bottom, 0.0, -half_l_bottom);
    let b1 = Vec3::new(half_w_bottom, 0.0, -half_l_bottom);
    let b2 = Vec3::new(half_w_bottom, 0.0, half_l_bottom);
    let b3 = Vec3::new(-half_w_bottom, 0.0, half_l_bottom);

    let t0 = Vec3::new(-half_w_top, height, -half_l_top + top_z_shift);
    let t1 = Vec3::new(half_w_top, height, -half_l_top + top_z_shift);
    let t2 = Vec3::new(half_w_top, height, half_l_top + top_z_shift);
    let t3 = Vec3::new(-half_w_top, height, half_l_top + top_z_shift);

    let quads: [[Vec3; 4]; 6] = [
        [t0, t3, t2, t1], // Top
        [b0, b1, b2, b3], // Bottom
        [b3, b2, t2, t3], // +Z Front/Rear
        [b1, b0, t0, t1], // -Z
        [b2, b1, t1, t2], // +X Right
        [b0, b3, t3, t0], // -X Left
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (q_idx, q) in quads.iter().enumerate() {
        let base = (q_idx * 4) as u32;
        let normal = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
        let n = if normal.length_squared() > 0.0001 {
            normal.to_array()
        } else {
            [0.0, 1.0, 0.0]
        };

        for (i, p) in q.iter().enumerate() {
            let ao = if p.y <= 0.01 { 0.48 } else { 1.0 };
            let uv = match i {
                0 => [0.0, 0.0],
                1 => [1.0, 0.0],
                2 => [1.0, 1.0],
                _ => [0.0, 1.0],
            };
            vertices.push(PbrVertex {
                position: p.to_array(),
                normal: n,
                uv,
                baked_ao: ao,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    MeshData { vertices, indices }
}
