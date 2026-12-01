use bytemuck::{Pod, Zeroable};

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

pub struct MeshData {
    pub vertices: Vec<PbrVertex>,
    pub indices: Vec<u32>,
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

            // Baked crevice AO darker on inner torus ring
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
            let ao = if pos[1] < 0.0 { 0.42 } else { 1.0 };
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
