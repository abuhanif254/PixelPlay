use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::camera::Camera;
use crate::mesh::{MeshData, PbrVertex};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],      // xyz = eye, w = fog_density
    pub accent_color: [f32; 4],    // rgb = accent, w = elapsed_sec
    pub point_light: [f32; 4],     // xyz = primary dynamic light pos, w = intensity
    pub secondary_light: [f32; 4], // xyz = secondary light pos, w = intensity
    pub secondary_color: [f32; 4], // rgb = secondary light color, w = nitro_intensity
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct ObjectUniforms {
    pub model: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    pub pbr_params: [f32; 4], // metallic, roughness, material_type, pad
}

pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}

pub struct DrawableObject {
    pub mesh_idx: usize,
    pub uniform_buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub uniform: ObjectUniforms,
    pub visible: bool,
}

pub struct PbrRenderer {
    pub backend_label: &'static str,
    pub fog_density: f32,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    depth_view: wgpu::TextureView,
    frame_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    object_bind_group_layout: wgpu::BindGroupLayout,
    meshes: Vec<GpuMesh>,
    objects: Vec<DrawableObject>,
}

impl PbrRenderer {
    #[cfg(target_arch = "wasm32")]
    pub async fn from_offscreen_canvas(
        canvas: web_sys::OffscreenCanvas,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
            ..Default::default()
        });

        let surface = instance
            .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
            .map_err(|e| format!("Failed to create wgpu OffscreenCanvas surface: {e:?}"))?;

        Self::init_with_surface(instance, surface, width, height).await
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn from_html_canvas(
        canvas: web_sys::HtmlCanvasElement,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
            ..Default::default()
        });

        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| format!("Failed to create wgpu HtmlCanvas surface: {e:?}"))?;

        Self::init_with_surface(instance, surface, width, height).await
    }

    async fn init_with_surface(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| "No compatible WebGPU/WebGL2 GPU adapter found".to_string())?;

        let backend_label = match adapter.get_info().backend {
            wgpu::Backend::BrowserWebGpu => "webgpu",
            wgpu::Backend::Gl => "webgl2",
            _ => "webgpu",
        };

        let limits = if backend_label == "webgl2" {
            wgpu::Limits::downlevel_webgl2_defaults()
        } else {
            wgpu::Limits::default()
        };

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Spielcade PBR Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(|e| format!("Failed to acquire GPU device: {e:?}"))?;

        let caps = surface.get_capabilities(&adapter);
        // Prefer non-sRGB swapchain format since our PBR shader performs explicit ACES + 1/2.2 gamma
        // (avoids double-gamma washout across both WebGPU and WebGL2 backends).
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let safe_w = width.max(1);
        let safe_h = height.max(1);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: safe_w,
            height: safe_h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = Self::create_depth_view(&device, safe_w, safe_h);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade PBR WGSL Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("pbr_shader.wgsl").into()),
        });

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Frame Uniforms Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let object_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Object Uniforms Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let init_frame = FrameUniforms {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 2.0, 6.0, 0.032],
            accent_color: [0.0, 0.9, 1.0, 0.0],
            point_light: [0.0, 3.0, 0.0, 18.0],
            secondary_light: [0.0, 1.0, 0.0, 0.0],
            secondary_color: [1.0, 0.18, 0.34, 0.0],
        };

        let frame_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Frame Uniform Buffer"),
            contents: bytemuck::bytes_of(&init_frame),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Frame Bind Group"),
            layout: &frame_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Pipeline Layout"),
            bind_group_layouts: &[&frame_bind_group_layout, &object_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade PBR Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[PbrVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Ok(Self {
            backend_label,
            fog_density: 0.032,
            surface,
            device,
            queue,
            config,
            pipeline,
            depth_view,
            frame_buffer,
            frame_bind_group,
            object_bind_group_layout,
            meshes: Vec::new(),
            objects: Vec::new(),
        })
    }

    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    pub fn set_fog_density(&mut self, density: f32) {
        self.fog_density = density.clamp(0.001, 0.2);
    }

    pub fn upload_mesh(&mut self, data: &MeshData) -> usize {
        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mesh VB"),
                contents: bytemuck::cast_slice(&data.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mesh IB"),
                contents: bytemuck::cast_slice(&data.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let idx = self.meshes.len();
        self.meshes.push(GpuMesh {
            vertex_buffer,
            index_buffer,
            index_count: data.indices.len() as u32,
        });
        idx
    }

    pub fn add_object(
        &mut self,
        mesh_idx: usize,
        model: Mat4,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        material_type: f32,
    ) -> usize {
        let uniform = ObjectUniforms {
            model: model.to_cols_array_2d(),
            base_color,
            pbr_params: [metallic, roughness, material_type, 0.0],
        };
        let uniform_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Object Uniform Buffer"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Object Bind Group"),
            layout: &self.object_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let idx = self.objects.len();
        self.objects.push(DrawableObject {
            mesh_idx,
            uniform_buffer,
            bind_group,
            uniform,
            visible: true,
        });
        idx
    }

    pub fn update_object_transform(&mut self, obj_idx: usize, model: Mat4) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.uniform.model = model.to_cols_array_2d();
            self.queue
                .write_buffer(&obj.uniform_buffer, 0, bytemuck::bytes_of(&obj.uniform));
        }
    }

    pub fn update_object_appearance(
        &mut self,
        obj_idx: usize,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        material_type: f32,
    ) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.uniform.base_color = base_color;
            obj.uniform.pbr_params = [metallic, roughness, material_type, 0.0];
            self.queue
                .write_buffer(&obj.uniform_buffer, 0, bytemuck::bytes_of(&obj.uniform));
        }
    }

    pub fn set_object_visible(&mut self, obj_idx: usize, visible: bool) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.visible = visible;
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let safe_w = width.max(1);
        let safe_h = height.max(1);
        if self.config.width == safe_w && self.config.height == safe_h {
            return;
        }
        self.config.width = safe_w;
        self.config.height = safe_h;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = Self::create_depth_view(&self.device, safe_w, safe_h);
    }

    pub fn render(
        &mut self,
        camera: &Camera,
        elapsed_sec: f32,
        accent_rgb: [f32; 3],
        point_light: Vec3,
    ) {
        self.render_with_lights(
            camera,
            elapsed_sec,
            accent_rgb,
            (point_light, 22.0),
            (Vec3::ZERO, [1.0, 0.18, 0.34], 0.0),
            0.0,
        );
    }

    pub fn render_with_lights(
        &mut self,
        camera: &Camera,
        elapsed_sec: f32,
        accent_rgb: [f32; 3],
        primary_light: (Vec3, f32),
        secondary_light: (Vec3, [f32; 3], f32),
        nitro_intensity: f32,
    ) {
        let eye = camera.eye_position();
        let frame_uniform = FrameUniforms {
            view_proj: camera.view_projection().to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, self.fog_density],
            accent_color: [accent_rgb[0], accent_rgb[1], accent_rgb[2], elapsed_sec],
            point_light: [
                primary_light.0.x,
                primary_light.0.y,
                primary_light.0.z,
                primary_light.1,
            ],
            secondary_light: [
                secondary_light.0.x,
                secondary_light.0.y,
                secondary_light.0.z,
                secondary_light.2,
            ],
            secondary_color: [
                secondary_light.1[0],
                secondary_light.1[1],
                secondary_light.1[2],
                nitro_intensity.clamp(0.0, 1.0),
            ],
        };
        self.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame_uniform));

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Spielcade Frame Encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spielcade PBR Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.025,
                            g: 0.034,
                            b: 0.068,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);

            for obj in &self.objects {
                if !obj.visible {
                    continue;
                }
                let mesh = &self.meshes[obj.mesh_idx];
                pass.set_bind_group(1, &obj.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}
