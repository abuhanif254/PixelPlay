//! Spielcade Engine v2.0 — 2-Cascade Directional PCF Shadow Map System
//!
//! Renders texel-snapped Near (`0..42m`) and Far (`42..165m`) orthographic cascades into a
//! single side-by-side `2048x1024` `Depth32Float` atlas — 100% compatible across WebGPU and
//! WebGL2 without `texture_depth_2d_array` downlevel issues.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::mesh::{InstanceRaw, PbrVertex};

pub const SHADOW_CASCADE_SIZE: u32 = 1024;
pub const SHADOW_ATLAS_WIDTH: u32 = SHADOW_CASCADE_SIZE * 2;
pub const SHADOW_ATLAS_HEIGHT: u32 = SHADOW_CASCADE_SIZE;

/// Near cascade covers +/- 28m tightly around the car/camera look-ahead (~5.4 cm/texel).
pub const CASCADE_NEAR_EXTENT: f32 = 28.0;
/// Far cascade covers +/- 115m for canyon cliffs, distant gantries & bridges.
pub const CASCADE_FAR_EXTENT: f32 = 115.0;
pub const CASCADE_SPLIT_DIST: f32 = 42.0;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct ShadowPassUniforms {
    pub light_view_proj: [[f32; 4]; 4],
}

pub struct CascadeShadowSystem {
    pub pipeline: wgpu::RenderPipeline,
    pub instanced_pipeline: wgpu::RenderPipeline,
    pub atlas_view: wgpu::TextureView,
    pub compare_sampler: wgpu::Sampler,
    pub _atlas_texture: wgpu::Texture,

    pub cascade_bufs: [wgpu::Buffer; 2],
    pub cascade_bgs: [wgpu::BindGroup; 2],
    pub light_vp: [Mat4; 2],
}

impl CascadeShadowSystem {
    pub fn new(
        device: &wgpu::Device,
        object_bind_group_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Spielcade 2-Cascade Shadow Atlas"),
            size: wgpu::Extent3d {
                width: SHADOW_ATLAS_WIDTH,
                height: SHADOW_ATLAS_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let compare_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow PCF Compare Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow Pass Uniform BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade Shadow Depth WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shadow_shader.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Pipeline Layout"),
            bind_group_layouts: &[&shadow_bgl, object_bind_group_layout],
            push_constant_ranges: &[],
        });

        // Only bind position attribute (offset 0 of 56-byte PbrVertex stride)
        let shadow_vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PbrVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            }],
        };

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade CSM Depth Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                buffers: &[shadow_vertex_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let instanced_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow Instanced Pipeline Layout"),
                bind_group_layouts: &[&shadow_bgl],
                push_constant_ranges: &[],
            });

        let instanced_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade CSM Instanced Depth Pipeline"),
            layout: Some(&instanced_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow_instanced"),
                buffers: &[shadow_vertex_layout, InstanceRaw::shadow_layout()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let init_u = ShadowPassUniforms {
            light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        };
        let buf0 = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shadow Cascade 0 Uniform"),
            contents: bytemuck::bytes_of(&init_u),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let buf1 = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shadow Cascade 1 Uniform"),
            contents: bytemuck::bytes_of(&init_u),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let make_bg = |label: &str, buf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &shadow_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            })
        };
        let bg0 = make_bg("Shadow Cascade 0 BG", &buf0);
        let bg1 = make_bg("Shadow Cascade 1 BG", &buf1);

        Self {
            pipeline,
            instanced_pipeline,
            atlas_view,
            compare_sampler,
            _atlas_texture: atlas_texture,
            cascade_bufs: [buf0, buf1],
            cascade_bgs: [bg0, bg1],
            light_vp: [Mat4::IDENTITY, Mat4::IDENTITY],
        }
    }

    /// Computes texel-snapped Near & Far orthographic light-space matrices centered ahead of the camera
    /// so shadow edges stay rock-steady with zero swimming while racing at 300+ km/h.
    pub fn update_cascades(
        &mut self,
        queue: &wgpu::Queue,
        focus_pos: Vec3,
        cam_forward: Vec3,
        light_dir: Vec3,
    ) {
        let dir = light_dir.normalize_or_zero();
        let fwd_xz = Vec3::new(cam_forward.x, 0.0, cam_forward.z).normalize_or_zero();

        let near_center = focus_pos + fwd_xz * 12.0;
        let far_center = focus_pos + fwd_xz * 58.0;

        self.light_vp[0] = build_snapped_ortho(near_center, dir, CASCADE_NEAR_EXTENT, 130.0);
        self.light_vp[1] = build_snapped_ortho(far_center, dir, CASCADE_FAR_EXTENT, 220.0);

        for c in 0..2 {
            let u = ShadowPassUniforms {
                light_view_proj: self.light_vp[c].to_cols_array_2d(),
            };
            queue.write_buffer(&self.cascade_bufs[c], 0, bytemuck::bytes_of(&u));
        }
    }
}

fn build_snapped_ortho(center: Vec3, light_dir: Vec3, half_extent: f32, depth_range: f32) -> Mat4 {
    let up = if light_dir.y.abs() > 0.97 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    // Lock orthographic shadow frustum to world-space texel increments to eliminate edge swimming
    let base_view = Mat4::look_at_rh(light_dir * (depth_range * 0.5), Vec3::ZERO, up);
    let texel_size = (half_extent * 2.0) / (SHADOW_CASCADE_SIZE as f32);
    let ls_center = base_view.transform_point3(center);
    let snap_x = (ls_center.x / texel_size).floor() * texel_size;
    let snap_y = (ls_center.y / texel_size).floor() * texel_size;
    let snapped_center = base_view
        .inverse()
        .transform_point3(Vec3::new(snap_x, snap_y, ls_center.z));

    let view = Mat4::look_at_rh(
        snapped_center + light_dir * (depth_range * 0.5),
        snapped_center,
        up,
    );
    let proj = Mat4::orthographic_rh(
        -half_extent,
        half_extent,
        -half_extent,
        half_extent,
        1.0,
        depth_range,
    );
    proj * view
}
