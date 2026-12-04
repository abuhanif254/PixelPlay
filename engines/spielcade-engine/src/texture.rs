//! Spielcade Engine v2.0 — GPU PBR Texture Manager & Hardware Mipmap Generator
//!
//! Uploads RGBA8 textures (decoded off-main-thread via browser native `createImageBitmap`
//! in the Dedicated Web Worker — 0 KB added to `game.wasm`) and builds complete GPU mipmap
//! pyramids using `mipmap.wgsl` across both WebGPU and WebGL2 backends.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MipKind {
    SrgbColor,
    LinearData,
    NormalMap,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MaterialTextureSlot {
    Albedo,
    Normal,
    Orm,
    Emissive,
}

/// Per-material GPU uniforms bound at `@group(2) @binding(5)`.
/// `emissive_flags.w` selects specialized shader overlays while keeping full PBR texture lookup:
///   0.0 = Standard Textured PBR (car paint, carbon, cliffs, gantries, props)
///   1.0 = Wet-Asphalt Studio Floor (Foundry Benchmark grid overlay)
///   2.0 = Monsoon Wet-Asphalt Highway (textured tarmac + painted lane markings + soft car AO)
///   3.0 = High-HDR Holographic Checkpoint Arch / Boost Chevron
///   4.0 = Translucent Screen-Dithered Fresnel Ghost Rival
///   5.0 = Brushed Dark-Steel Guardrail with Thin Embedded Neon Guide Strip
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct MaterialUniforms {
    pub uv_scale_offset: [f32; 4], // xy = tiling scale, zw = UV offset
    pub factors: [f32; 4],         // x = normal_strength, y = roughness_mul, z = metallic_mul, w = wetness_boost
    pub emissive_flags: [f32; 4],  // rgb = emissive tint/boost, a = shader_mode
}

impl Default for MaterialUniforms {
    fn default() -> Self {
        Self {
            uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
            factors: [1.0, 1.0, 1.0, 0.0],
            emissive_flags: [1.0, 1.0, 1.0, 0.0],
        }
    }
}

pub struct GpuTexture {
    pub _texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
}

pub struct PbrMaterial {
    pub albedo: Option<GpuTexture>,
    pub normal: Option<GpuTexture>,
    pub orm: Option<GpuTexture>,
    pub emissive: Option<GpuTexture>,
    pub uniform: MaterialUniforms,
    pub uniform_buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
}

pub struct TextureSystem {
    pub material_bind_group_layout: wgpu::BindGroupLayout,
    material_sampler: wgpu::Sampler,

    // Shared 1x1 neutral fallback textures so untextured materials work with 0 extra VRAM
    default_white: GpuTexture,
    default_flat_normal: GpuTexture,
    default_orm: GpuTexture,
    default_black: GpuTexture,

    // GPU mipmap blit pipelines
    mip_bgl: wgpu::BindGroupLayout,
    mip_sampler: wgpu::Sampler,
    mip_srgb_pipeline: wgpu::RenderPipeline,
    mip_linear_pipeline: wgpu::RenderPipeline,
    mip_normal_pipeline: wgpu::RenderPipeline,
}

impl TextureSystem {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, backend_label: &str) -> Self {
        let material_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Spielcade PBR Material BGL"),
                entries: &[
                    // 0: Albedo (sRGB-encoded in Rgba8Unorm for cross-backend mip compatibility)
                    tex_entry(0),
                    // 1: Tangent-Space Normal Map (Linear)
                    tex_entry(1),
                    // 2: ORM + Wetness (R=AO, G=Roughness, B=Metallic, A=Wetness/Clearcoat)
                    tex_entry(2),
                    // 3: Emissive Mask (sRGB-encoded)
                    tex_entry(3),
                    // 4: Anisotropic Trilinear Repeating Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // 5: MaterialUniforms
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        // Enable 8x hardware anisotropic filtering on WebGPU for crisp highway grazing angles
        let anisotropy = if backend_label == "webgpu" { 8 } else { 1 };
        let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Spielcade Material Aniso Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: anisotropy,
            ..Default::default()
        });

        let mip_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade GPU Mipmap WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mipmap.wgsl").into()),
        });

        let mip_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mipmap Source BGL"),
            entries: &[
                tex_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let mip_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mipmap Pipeline Layout"),
            bind_group_layouts: &[&mip_bgl],
            push_constant_ranges: &[],
        });

        let make_mip_pipeline = |label: &str, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&mip_pl),
                vertex: wgpu::VertexState {
                    module: &mip_shader,
                    entry_point: Some("vs_mipmap"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &mip_shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let mip_srgb_pipeline = make_mip_pipeline("Mipmap sRGB", "fs_mipmap_srgb");
        let mip_linear_pipeline = make_mip_pipeline("Mipmap Linear", "fs_mipmap_linear");
        let mip_normal_pipeline = make_mip_pipeline("Mipmap Normal", "fs_mipmap_normal");

        let mip_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Mipmap Clamp Linear Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let default_white = Self::create_1x1(device, queue, "Default White", [255, 255, 255, 255]);
        let default_flat_normal =
            Self::create_1x1(device, queue, "Default Flat Normal", [128, 128, 255, 255]);
        // Neutral ORM: AO=1.0, Roughness=1.0 (multiplied by object roughness), Metallic=1.0, Wetness=0.0
        let default_orm = Self::create_1x1(device, queue, "Default Neutral ORM", [255, 255, 255, 0]);
        let default_black = Self::create_1x1(device, queue, "Default Black", [0, 0, 0, 255]);

        Self {
            material_bind_group_layout,
            material_sampler,
            default_white,
            default_flat_normal,
            default_orm,
            default_black,
            mip_bgl,
            mip_sampler,
            mip_srgb_pipeline,
            mip_linear_pipeline,
            mip_normal_pipeline,
        }
    }

    fn create_1x1(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        rgba: [u8; 4],
    ) -> GpuTexture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        GpuTexture {
            _texture: texture,
            view,
            width: 1,
            height: 1,
            mip_count: 1,
        }
    }

    /// Uploads RGBA8 bytes to GPU and generates the full mipmap pyramid on hardware.
    pub fn upload_rgba8_with_mipmaps(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
        kind: MipKind,
    ) -> Result<GpuTexture, String> {
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if width == 0 || height == 0 || rgba.len() < expected {
            return Err(format!(
                "Invalid RGBA8 texture dimensions ({width}x{height}, {} bytes)",
                rgba.len()
            ));
        }

        let max_dim = width.max(height);
        let mip_count = (max_dim as f32).log2().floor() as u32 + 1;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        if mip_count > 1 {
            let pipeline = match kind {
                MipKind::SrgbColor => &self.mip_srgb_pipeline,
                MipKind::LinearData => &self.mip_linear_pipeline,
                MipKind::NormalMap => &self.mip_normal_pipeline,
            };

            let views: Vec<wgpu::TextureView> = (0..mip_count)
                .map(|mip| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        label: Some("Mip Level View"),
                        base_mip_level: mip,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect();

            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("GPU Mipmap Generator Encoder"),
            });

            for mip in 1..mip_count {
                let src_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Mip Src BG"),
                    layout: &self.mip_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&views[(mip - 1) as usize]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.mip_sampler),
                        },
                    ],
                });

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Mip Blit Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &views[mip as usize],
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &src_bg, &[]);
                pass.draw(0..3, 0..1);
            }

            queue.submit(std::iter::once(encoder.finish()));
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Ok(GpuTexture {
            _texture: texture,
            view,
            width,
            height,
            mip_count,
        })
    }

    pub fn create_material(&self, device: &wgpu::Device, uniform: MaterialUniforms) -> PbrMaterial {
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Material Uniform Buffer"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = self.build_material_bind_group(
            device,
            &self.default_white.view,
            &self.default_flat_normal.view,
            &self.default_orm.view,
            &self.default_black.view,
            &uniform_buffer,
        );
        PbrMaterial {
            albedo: None,
            normal: None,
            orm: None,
            emissive: None,
            uniform,
            uniform_buffer,
            bind_group,
        }
    }

    /// Creates a PBR material pre-populated with crisp 1x1 fallback color & ORM texels so the
    /// scene renders dark and cohesive immediately before external R2 WebP textures stream in.
    pub fn create_material_with_fallback(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniform: MaterialUniforms,
        fallback_albedo_srgb: [u8; 4],
        fallback_orm_rgba: [u8; 4],
    ) -> PbrMaterial {
        let albedo = Self::create_1x1(device, queue, "Fallback Albedo", fallback_albedo_srgb);
        let orm = Self::create_1x1(device, queue, "Fallback ORM", fallback_orm_rgba);
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Material Uniform Buffer"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = self.build_material_bind_group(
            device,
            &albedo.view,
            &self.default_flat_normal.view,
            &orm.view,
            &self.default_black.view,
            &uniform_buffer,
        );
        PbrMaterial {
            albedo: Some(albedo),
            normal: None,
            orm: Some(orm),
            emissive: None,
            uniform,
            uniform_buffer,
            bind_group,
        }
    }

    pub fn rebuild_material_bind_group(&self, device: &wgpu::Device, mat: &mut PbrMaterial) {
        let albedo_v = mat
            .albedo
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.default_white.view);
        let normal_v = mat
            .normal
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.default_flat_normal.view);
        let orm_v = mat
            .orm
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.default_orm.view);
        let emissive_v = mat
            .emissive
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.default_black.view);
        mat.bind_group = self.build_material_bind_group(
            device,
            albedo_v,
            normal_v,
            orm_v,
            emissive_v,
            &mat.uniform_buffer,
        );
    }

    fn build_material_bind_group(
        &self,
        device: &wgpu::Device,
        albedo: &wgpu::TextureView,
        normal: &wgpu::TextureView,
        orm: &wgpu::TextureView,
        emissive: &wgpu::TextureView,
        uniform_buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Spielcade PBR Material BG"),
            layout: &self.material_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(albedo),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(normal),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(orm),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(emissive),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.material_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: uniform_buffer.as_entire_binding(),
                },
            ],
        })
    }
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
