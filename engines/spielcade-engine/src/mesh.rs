use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};
use spielcade_scene::{Aabb, GlbPrimitive};

/// Per-instance GPU transform & tint payload (80 bytes, VertexStepMode::Instance).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceRaw {
    pub model: [[f32; 4]; 4],
    pub tint_emissive: [f32; 4], // rgb = albedo/emissive tint, a = emissive boost (HDR)
}

impl InstanceRaw {
    pub const PBR_ATTRIBS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4
    ];

    pub const SHADOW_ATTRIBS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4
    ];

    #[inline]
    pub fn from_matrix(model: Mat4, tint_emissive: [f32; 4]) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            tint_emissive,
        }
    }

    pub fn pbr_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::PBR_ATTRIBS,
        }
    }

    pub fn shadow_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::SHADOW_ATTRIBS,
        }
    }
}

/// Engine v2.0 PBR vertex layout (56 bytes) with MikkTSpace-compatible tangent & handedness
/// for tangent-space normal mapping plus dual UV/AO channel for lightmaps & wetness masks.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct PbrVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4], // xyz = tangent, w = bitangent handedness (+1.0 or -1.0)
    pub uv: [f32; 2],      // TEXCOORD_0
    pub uv1_ao: [f32; 2],  // x = baked_ao (0..1), y = auxiliary surface/lightmap channel
}

impl PbrVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x4,
        3 => Float32x2,
        4 => Float32x2
    ];

    #[inline]
    pub fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2], baked_ao: f32) -> Self {
        Self {
            position,
            normal,
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv,
            uv1_ao: [baked_ao, 0.0],
        }
    }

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
    pub fn from_glb_primitive(prim: &GlbPrimitive) -> Self {
        let vertices = prim
            .vertices
            .iter()
            .map(|v| PbrVertex {
                position: v.position,
                normal: v.normal,
                tangent: v.tangent,
                uv: v.uv,
                uv1_ao: v.uv1_ao,
            })
            .collect();
        Self {
            vertices,
            indices: prim.indices.clone(),
        }
    }

    pub fn compute_aabb(&self) -> Aabb {
        let mut aabb = Aabb::default();
        for v in &self.vertices {
            let p = Vec3::from_array(v.position);
            aabb.min = aabb.min.min(p);
            aabb.max = aabb.max.max(p);
        }
        if aabb.is_valid() {
            aabb
        } else {
            Aabb {
                min: Vec3::splat(-0.5),
                max: Vec3::splat(0.5),
            }
        }
    }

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
            let final_n = if n.length_squared() > 0.0001 {
                n
            } else {
                Vec3::Y
            };
            let t_raw = transform
                .transform_vector3(Vec3::new(v.tangent[0], v.tangent[1], v.tangent[2]))
                .normalize_or_zero();
            let t_ortho = (t_raw - final_n * final_n.dot(t_raw)).normalize_or_zero();
            let final_t = if t_ortho.length_squared() > 0.0001 {
                t_ortho
            } else {
                fallback_tangent(final_n)
            };

            self.vertices.push(PbrVertex {
                position: p.to_array(),
                normal: final_n.to_array(),
                tangent: [final_t.x, final_t.y, final_t.z, v.tangent[3]],
                uv: v.uv,
                uv1_ao: v.uv1_ao,
            });
        }
        for &idx in &other.indices {
            self.indices.push(base + idx);
        }
    }

    /// Computes Lengyel / MikkTSpace-compatible orthogonal vertex tangents & bitangent handedness
    /// directly from triangle positions, normals, and TEXCOORD_0 UVs.
    pub fn compute_tangents(&mut self) {
        let n_verts = self.vertices.len();
        if n_verts == 0 {
            return;
        }
        let mut tan1 = vec![Vec3::ZERO; n_verts];
        let mut tan2 = vec![Vec3::ZERO; n_verts];

        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= n_verts || i1 >= n_verts || i2 >= n_verts {
                continue;
            }
            let p0 = Vec3::from_array(self.vertices[i0].position);
            let p1 = Vec3::from_array(self.vertices[i1].position);
            let p2 = Vec3::from_array(self.vertices[i2].position);

            let uv0 = Vec2::from_array(self.vertices[i0].uv);
            let uv1 = Vec2::from_array(self.vertices[i1].uv);
            let uv2 = Vec2::from_array(self.vertices[i2].uv);

            let e1 = p1 - p0;
            let e2 = p2 - p0;
            let duv1 = uv1 - uv0;
            let duv2 = uv2 - uv0;

            let det = duv1.x * duv2.y - duv2.x * duv1.y;
            if det.abs() < 1e-8 {
                continue;
            }
            let r = 1.0 / det;
            let sdir = (e1 * duv2.y - e2 * duv1.y) * r;
            let tdir = (e2 * duv1.x - e1 * duv2.x) * r;

            tan1[i0] += sdir;
            tan1[i1] += sdir;
            tan1[i2] += sdir;

            tan2[i0] += tdir;
            tan2[i1] += tdir;
            tan2[i2] += tdir;
        }

        for i in 0..n_verts {
            let n = Vec3::from_array(self.vertices[i].normal).normalize_or_zero();
            let n_safe = if n.length_squared() > 0.0001 { n } else { Vec3::Y };
            let t1 = tan1[i];
            let t2 = tan2[i];

            let ortho = (t1 - n_safe * n_safe.dot(t1)).normalize_or_zero();
            let t_final = if ortho.length_squared() > 0.0001 {
                ortho
            } else {
                fallback_tangent(n_safe)
            };
            let handedness = if n_safe.cross(t_final).dot(t2) < 0.0 {
                -1.0
            } else {
                1.0
            };
            self.vertices[i].tangent = [t_final.x, t_final.y, t_final.z, handedness];
        }
    }
}

#[inline]
fn fallback_tangent(n: Vec3) -> Vec3 {
    let ref_axis = if n.y.abs() < 0.98 { Vec3::Y } else { Vec3::X };
    ref_axis.cross(n).normalize_or_zero()
}

/// High-precision wet-asphalt studio plane with radial baked AO falloff.
pub fn build_studio_floor(half_extent: f32) -> MeshData {
    let vertices = vec![
        PbrVertex::new([-half_extent, 0.0, -half_extent], [0.0, 1.0, 0.0], [0.0, 0.0], 0.72),
        PbrVertex::new([-half_extent, 0.0, half_extent], [0.0, 1.0, 0.0], [0.0, 1.0], 0.72),
        PbrVertex::new([half_extent, 0.0, half_extent], [0.0, 1.0, 0.0], [1.0, 1.0], 0.72),
        PbrVertex::new([half_extent, 0.0, -half_extent], [0.0, 1.0, 0.0], [1.0, 0.0], 0.72),
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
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

            vertices.push(PbrVertex::new(
                [x * radius, y * radius, z * radius],
                [x, y, z],
                [u, v],
                baked_ao,
            ));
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

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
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

            vertices.push(PbrVertex::new([px, py, pz], [nx, ny, nz], [u, v], baked_ao));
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

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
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
            vertices.push(PbrVertex::new(*pos, *normal, uv, ao));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}

/// Low-profile cylinder along the X axis (ideal for racing wheels & rims) or Y axis (pillars).
pub fn build_cylinder(radius: f32, width: f32, segments: u32, align_x: bool) -> MeshData {
    let segs = segments.max(8);
    let half_w = width * 0.5;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let angle = u * std::f32::consts::TAU;
        let (s, c) = angle.sin_cos();

        let (p0, p1, n) = if align_x {
            ([-half_w, c * radius, s * radius], [half_w, c * radius, s * radius], [0.0, c, s])
        } else {
            ([c * radius, -half_w, s * radius], [c * radius, half_w, s * radius], [c, 0.0, s])
        };

        vertices.push(PbrVertex::new(p0, n, [u, 0.0], 0.8));
        vertices.push(PbrVertex::new(p1, n, [u, 1.0], 0.8));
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

    for &side in &[-1.0_f32, 1.0_f32] {
        let center_idx = vertices.len() as u32;
        let (center_pos, cap_n) = if align_x {
            ([side * half_w, 0.0, 0.0], [side, 0.0, 0.0])
        } else {
            ([0.0, side * half_w, 0.0], [0.0, side, 0.0])
        };
        vertices.push(PbrVertex::new(center_pos, cap_n, [0.5, 0.5], 0.65));

        let ring_start = vertices.len() as u32;
        for i in 0..=segs {
            let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (s, c) = angle.sin_cos();
            let pos = if align_x {
                [side * half_w, c * radius, s * radius]
            } else {
                [c * radius, side * half_w, s * radius]
            };
            vertices.push(PbrVertex::new(
                pos,
                cap_n,
                [0.5 + 0.5 * c, 0.5 + 0.5 * s],
                0.92,
            ));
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

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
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
        [t0, t3, t2, t1],
        [b0, b1, b2, b3],
        [b3, b2, t2, t3],
        [b1, b0, t0, t1],
        [b2, b1, t1, t2],
        [b0, b3, t3, t0],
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
            vertices.push(PbrVertex::new(p.to_array(), n, uv, ao));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}
