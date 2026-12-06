use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use spielcade_scene::{Aabb, Frustum};
use wgpu::util::DeviceExt;

use crate::camera::Camera;
use crate::ibl::SplitSumIbl;
use crate::lighting::{DynamicLight, LightingUniforms, MAX_DYNAMIC_LIGHTS};
use crate::mesh::{InstanceRaw, MeshData, PbrVertex};
use crate::shadow::{CascadeShadowSystem, SHADOW_CASCADE_SIZE};
use crate::texture::{MaterialTextureSlot, MaterialUniforms, MipKind, PbrMaterial, TextureSystem};

const MAX_PARTICLE_VERTICES: usize = 7200; // 1,200 simultaneous 3D additive VFX quads in 1 draw call
const MAX_DECAL_VERTICES: usize = 14400; // 2,400 persistent 3D terrain-conforming tire skidmark quads
const MAX_SMOKE_VERTICES: usize = 6000; // 1,000 soft alpha-blended volumetric smoke/spray puffs

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],      // xyz = eye, w = fog_density
    pub accent_color: [f32; 4],    // rgb = accent, w = elapsed_sec
    pub point_light: [f32; 4],     // xyz = primary dynamic light pos, w = intensity
    pub secondary_light: [f32; 4], // xyz = secondary light pos, w = intensity
    pub secondary_color: [f32; 4], // rgb = secondary light color, w = nitro_intensity
    pub car_shadow: [f32; 4],      // xyz = player car pos, w = car yaw_rad
    // Spielcade Engine v3.0 — Global Environment & Weather Uniforms
    pub wind_env: [f32; 4],        // xy = world wind_xz (m/s), z = time_of_day_hours (0..24), w = weather_wetness (0..1)
    pub sun_dir_cloud: [f32; 4],   // xyz = normalized sun/moon key dir, w = cloud_cover (0..1)
    pub sun_color_night: [f32; 4], // rgb = linear HDR sun/moon radiance, w = night_lights_factor (0..1)
}

/// Global open-world environment state streamed into `FrameUniforms` every frame.
/// Default matches exact `Cyber-Canyon Drift v2.5.0` golden-hour parameters (zero visual regression!).
#[derive(Copy, Clone, Debug)]
pub struct EnvironmentState {
    pub wind_xz: [f32; 2],
    pub time_of_day_hours: f32,
    pub weather_wetness: f32,
    pub sun_dir: Vec3,
    pub sun_radiance: [f32; 3],
    pub cloud_cover: f32,
    pub night_lights_factor: f32,
}

impl Default for EnvironmentState {
    fn default() -> Self {
        Self {
            wind_xz: [0.0, 0.0],
            time_of_day_hours: 16.8,
            weather_wetness: 0.0,
            sun_dir: Vec3::new(0.52, 0.56, 0.64).normalize(),
            sun_radiance: [2.85, 2.18, 1.48],
            cloud_cover: 0.36,
            night_lights_factor: 0.0,
        }
    }
}

impl EnvironmentState {
    /// Computes physically smooth 24-hour Dhaka sun/moon direction & linear HDR radiance
    /// from `WorldClock` and `WeatherSystem` parameters.
    pub fn from_world_cycle(
        time_of_day_hours: f32,
        raw_sun_dir: Vec3,
        weather_wetness: f32,
        cloud_cover: f32,
        wind_xz: [f32; 2],
        night_lights_factor: f32,
    ) -> Self {
        let night = night_lights_factor.clamp(0.0, 1.0);
        let clouds = cloud_cover.clamp(0.0, 1.0);
        let wet = weather_wetness.clamp(0.0, 1.0);
        let sun_norm = raw_sun_dir.normalize_or_zero();
        let sun_elev = sun_norm.y;

        // Smoothly pivot key light to elevated cool moonlight when the sun sets below horizon
        let moon_dir = Vec3::new(-0.42, 0.52, -0.66).normalize();
        let effective_dir = if sun_elev >= 0.08 {
            sun_norm
        } else {
            let t = ((0.08 - sun_elev) / 0.24).clamp(0.0, 1.0);
            sun_norm.lerp(moon_dir, t).normalize_or_zero()
        };

        // Golden dawn/sunset warmth vs crisp tropical midday sun vs cool Dhaka moonlight
        let high_sun = ((sun_elev - 0.14) / 0.56).clamp(0.0, 1.0);
        let golden = [2.95_f32, 2.02_f32, 1.24_f32];
        let midday = [3.15_f32, 2.98_f32, 2.68_f32];
        let moon = [0.42_f32, 0.56_f32, 0.88_f32];
        let cloud_dim = 1.0 - clouds * 0.42;

        let day_rad = [
            (golden[0] + (midday[0] - golden[0]) * high_sun) * cloud_dim,
            (golden[1] + (midday[1] - golden[1]) * high_sun) * cloud_dim,
            (golden[2] + (midday[2] - golden[2]) * high_sun) * cloud_dim,
        ];
        let sun_radiance = [
            day_rad[0] + (moon[0] - day_rad[0]) * night,
            day_rad[1] + (moon[1] - day_rad[1]) * night,
            day_rad[2] + (moon[2] - day_rad[2]) * night,
        ];

        Self {
            wind_xz,
            time_of_day_hours: time_of_day_hours.rem_euclid(24.0),
            weather_wetness: wet,
            sun_dir: effective_dir,
            sun_radiance,
            cloud_cover: clouds,
            night_lights_factor: night,
        }
    }

    /// Returns a guaranteed above-horizon directional light vector (`y >= 0.28`) for 2-Cascade CSM
    /// so shadow projection matrices remain numerically well-conditioned across all 24 hours.
    pub fn shadow_light_dir(&self) -> Vec3 {
        let mut d = self.sun_dir.normalize_or_zero();
        if d.length_squared() < 0.1 {
            return Vec3::new(0.52, 0.56, 0.64).normalize();
        }
        if d.y < 0.28 {
            d.y = 0.28;
            d = d.normalize();
        }
        d
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct ObjectUniforms {
    pub model: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    pub pbr_params: [f32; 4], // metallic, roughness, material_mode_hint, clearcoat
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ParticleVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

impl ParticleVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32x4
    ];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ParticleVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PostParams {
    texel_dir: [f32; 4], // xy = texel size (1/w, 1/h), z = bloom_strength, w = nitro_intensity
}

pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
    pub local_aabb: Aabb,
}

pub struct DrawableObject {
    pub mesh_idx: usize,
    pub material_idx: usize,
    pub uniform_buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub uniform: ObjectUniforms,
    pub world_aabb: Aabb,
    pub visible: bool,
    pub casts_shadow: bool,
    pub alpha_blend: bool,
}

/// GPU-instanced prop batch (renders dozens or hundreds of props in 1 draw call!).
pub struct InstancedBatch {
    pub mesh_idx: usize,
    pub material_idx: usize,
    pub uniform_buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub instance_buffer: wgpu::Buffer,
    pub instance_count: u32,
    pub shadow_instance_count: u32,
    pub capacity: usize,
    pub world_aabb: Aabb,
    pub visible: bool,
    pub casts_shadow: bool,
    pub alpha_blend: bool,
}

struct PostTargets {
    scene_w: u32,
    scene_h: u32,
    hdr_view: wgpu::TextureView,
    bloom_q_view: wgpu::TextureView,
    bloom_e_view: wgpu::TextureView,
    ldr_view: wgpu::TextureView,
    bg_bright_down: wgpu::BindGroup,
    bg_kawase_down: wgpu::BindGroup,
    bg_kawase_up: wgpu::BindGroup,
    bg_tonemap_scene: wgpu::BindGroup,
    bg_tonemap_bloom: wgpu::BindGroup,
    bg_fxaa: wgpu::BindGroup,
}

pub struct PbrRenderer {
    pub backend_label: &'static str,
    pub fog_density: f32,
    pub sky_enabled: bool,
    pub bloom_strength: f32,
    render_scale: f32,
    car_shadow_pos: Vec3,
    car_shadow_yaw: f32,
    environment: EnvironmentState,

    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    hdr_format: wgpu::TextureFormat,

    texture_system: TextureSystem,
    materials: Vec<PbrMaterial>,

    shadow_system: CascadeShadowSystem,
    _ibl: SplitSumIbl,
    lighting_uniforms: LightingUniforms,
    lighting_buffer: wgpu::Buffer,
    lighting_bind_group: wgpu::BindGroup,

    sky_pipeline: wgpu::RenderPipeline,
    pbr_pipeline: wgpu::RenderPipeline,
    pbr_instanced_pipeline: wgpu::RenderPipeline,
    alpha_glass_pipeline: wgpu::RenderPipeline,
    alpha_glass_instanced_pipeline: wgpu::RenderPipeline,
    decal_pipeline: wgpu::RenderPipeline,
    smoke_pipeline: wgpu::RenderPipeline,
    particle_pipeline: wgpu::RenderPipeline,
    bright_down_pipeline: wgpu::RenderPipeline,
    kawase_down_pipeline: wgpu::RenderPipeline,
    kawase_up_pipeline: wgpu::RenderPipeline,
    tonemap_pipeline: wgpu::RenderPipeline,
    fxaa_pipeline: wgpu::RenderPipeline,

    depth_view: wgpu::TextureView,
    frame_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    object_bind_group_layout: wgpu::BindGroupLayout,

    decal_vb: wgpu::Buffer,
    decal_vertex_count: u32,
    smoke_vb: wgpu::Buffer,
    smoke_vertex_count: u32,
    particle_vb: wgpu::Buffer,
    particle_vertex_count: u32,

    post_sampler: wgpu::Sampler,
    post_src_layout: wgpu::BindGroupLayout,
    post_bloom_layout: wgpu::BindGroupLayout,
    bright_params_buf: wgpu::Buffer,
    kawase_down_params_buf: wgpu::Buffer,
    kawase_up_params_buf: wgpu::Buffer,
    tonemap_params_buf: wgpu::Buffer,
    fxaa_params_buf: wgpu::Buffer,
    post_targets: PostTargets,

    meshes: Vec<GpuMesh>,
    objects: Vec<DrawableObject>,
    instanced_batches: Vec<InstancedBatch>,
    glass_draw_order: Vec<(usize, f32)>,
    pub last_culled_objects: u32,
    pub last_draw_calls: u32,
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
                    label: Some("Spielcade Engine v2 PBR Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(|e| format!("Failed to acquire GPU device: {e:?}"))?;

        let caps = surface.get_capabilities(&adapter);
        let swap_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        // Negotiate true Rgba16Float HDR render target on WebGPU; safely fall back on WebGL2 if needed
        let hdr_format = if backend_label == "webgpu" {
            wgpu::TextureFormat::Rgba16Float
        } else {
            let feats = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
            let ok = feats
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
                && feats.flags.contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
            if ok {
                wgpu::TextureFormat::Rgba16Float
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            }
        };

        let safe_w = width.max(1);
        let safe_h = height.max(1);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: swap_format,
            width: safe_w,
            height: safe_h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let texture_system = TextureSystem::new(&device, &queue, backend_label);

        // Built-in standard fallback materials (indices 0..3):
        //   0: Standard Neutral PBR
        //   1: Foundry Benchmark Studio Floor (shader_mode = 1.0)
        //   2: Holographic Checkpoint Arch / Boost Pad (shader_mode = 3.0)
        //   3: Translucent Fresnel Ghost Rival (shader_mode = 4.0)
        let mut materials = Vec::with_capacity(12);
        materials.push(texture_system.create_material(&device, MaterialUniforms::default()));
        materials.push(texture_system.create_material(
            &device,
            MaterialUniforms {
                emissive_flags: [1.0, 1.0, 1.0, 1.0],
                ..Default::default()
            },
        ));
        materials.push(texture_system.create_material(
            &device,
            MaterialUniforms {
                emissive_flags: [1.0, 1.0, 1.0, 3.0],
                ..Default::default()
            },
        ));
        materials.push(texture_system.create_material(
            &device,
            MaterialUniforms {
                emissive_flags: [1.0, 1.0, 1.0, 4.0],
                ..Default::default()
            },
        ));

        let depth_view = Self::create_depth_view(&device, safe_w, safe_h);

        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade Early-Z Sky WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sky_shader.wgsl").into()),
        });
        let pbr_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade Textured Tangent PBR WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("pbr_shader.wgsl").into()),
        });
        let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade Particle WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("particle_shader.wgsl").into()),
        });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spielcade Kawase Bloom + ACES + FXAA WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post_process.wgsl").into()),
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

        // Milestone 3: 2-Cascade PCF Shadow Map + Startup GPU Split-Sum HDR IBL + 32-Light UBO (@group(3))
        let shadow_system = CascadeShadowSystem::new(&device, &object_bind_group_layout);
        let ibl = SplitSumIbl::bake_on_gpu(&device, &queue, hdr_format, [0.0, 0.90, 1.0]);

        let lighting_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Spielcade Lighting, CSM & IBL BGL"),
                entries: &[
                    // 0: LightingUniforms (CSM matrices + 32 dynamic point/spot lights)
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // 1: 2-Cascade Depth Shadow Atlas
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // 2: Hardware PCF Comparison Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                    // 3: Diffuse Irradiance Cubemap
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::Cube,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // 4: 5-Mip Prefiltered Specular Cubemap
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::Cube,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // 5: 2D Split-Sum BRDF LUT
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // 6: Trilinear Clamp IBL Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 6,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let lighting_uniforms = LightingUniforms::default();
        let lighting_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Spielcade 32-Light & CSM Uniform Buffer"),
            contents: bytemuck::bytes_of(&lighting_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let lighting_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Spielcade Lighting, CSM & IBL BG"),
            layout: &lighting_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: lighting_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_system.atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_system.compare_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&ibl.irradiance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&ibl.prefilter_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&ibl.brdf_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&ibl.sampler),
                },
            ],
        });

        let post_src_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post Source Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let post_bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post Bloom Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let default_env = EnvironmentState::default();
        let init_frame = FrameUniforms {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 2.0, 6.0, 0.032],
            accent_color: [0.0, 0.9, 1.0, 0.0],
            point_light: [0.0, 3.0, 0.0, 18.0],
            secondary_light: [0.0, 1.0, 0.0, 0.0],
            secondary_color: [1.0, 0.18, 0.34, 0.0],
            car_shadow: [0.0, -999.0, 0.0, 0.0],
            wind_env: [
                default_env.wind_xz[0],
                default_env.wind_xz[1],
                default_env.time_of_day_hours,
                default_env.weather_wetness,
            ],
            sun_dir_cloud: [
                default_env.sun_dir.x,
                default_env.sun_dir.y,
                default_env.sun_dir.z,
                default_env.cloud_cover,
            ],
            sun_color_night: [
                default_env.sun_radiance[0],
                default_env.sun_radiance[1],
                default_env.sun_radiance[2],
                default_env.night_lights_factor,
            ],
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

        // 1. Early-Z Skybox Pipeline (rendered AFTER opaque PBR with depth_compare = LessEqual!)
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sky Layout"),
            bind_group_layouts: &[&frame_bind_group_layout],
            push_constant_ranges: &[],
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade Early-Z Sky Pipeline"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: Some("vs_sky"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: Some("fs_sky"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 2. Opaque Textured Tangent-Space PBR Pipeline (@group(0..3))
        let pbr_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Textured PBR Pipeline Layout"),
            bind_group_layouts: &[
                &frame_bind_group_layout,
                &object_bind_group_layout,
                &texture_system.material_bind_group_layout,
                &lighting_bind_group_layout,
            ],
            push_constant_ranges: &[],
        });
        let pbr_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade v2 PBR Render Pipeline"),
            layout: Some(&pbr_layout),
            vertex: wgpu::VertexState {
                module: &pbr_shader,
                entry_point: Some("vs_main"),
                buffers: &[PbrVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &pbr_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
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
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let pbr_instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Spielcade v2 GPU-Instanced PBR Pipeline"),
                layout: Some(&pbr_layout),
                vertex: wgpu::VertexState {
                    module: &pbr_shader,
                    entry_point: Some("vs_instanced"),
                    buffers: &[PbrVertex::layout(), InstanceRaw::pbr_layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &pbr_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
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
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // 2b. Spielcade Engine v3.0 Alpha-Blended Fresnel Glass Pipelines
        //     (depth-test ON, depth-write OFF, two-sided for interior cabin & storefront visibility!)
        let alpha_glass_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade v3 Alpha Cabin Glass Pipeline"),
            layout: Some(&pbr_layout),
            vertex: wgpu::VertexState {
                module: &pbr_shader,
                entry_point: Some("vs_main"),
                buffers: &[PbrVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &pbr_shader,
                entry_point: Some("fs_alpha_glass"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let alpha_glass_instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Spielcade v3 GPU-Instanced Alpha Glass Pipeline"),
                layout: Some(&pbr_layout),
                vertex: wgpu::VertexState {
                    module: &pbr_shader,
                    entry_point: Some("vs_instanced"),
                    buffers: &[PbrVertex::layout(), InstanceRaw::pbr_layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &pbr_shader,
                    entry_point: Some("fs_alpha_glass"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // 3a. Persistent 3D Tire Skidmark Ribbon Decal Pipeline (Alpha-Blended + GPU Depth Bias)
        let decal_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade Tire Skidmark Decal Pipeline"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_particle"),
                buffers: &[ParticleVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_skidmark"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -1.5,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let decal_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Skidmark Decal VB"),
            size: (MAX_DECAL_VERTICES * std::mem::size_of::<ParticleVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 3b. Alpha-Blended Volumetric Tire Smoke & Rain Rooster Spray Pipeline
        let smoke_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade Volumetric Smoke Pipeline"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_particle"),
                buffers: &[ParticleVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_smoke"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let smoke_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Volumetric Smoke VB"),
            size: (MAX_SMOKE_VERTICES * std::mem::size_of::<ParticleVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 3c. Additive HDR 3D Particle / VFX Pipeline
        let particle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spielcade Additive Particle Pipeline"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_particle"),
                buffers: &[ParticleVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_particle"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let particle_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Particle VB"),
            size: (MAX_PARTICLE_VERTICES * std::mem::size_of::<ParticleVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 4. Quarter-Res Dual-Kawase Bloom + ACES Tonemap + FXAA 3.11 Pipelines
        let post_single_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post Single Layout"),
            bind_group_layouts: &[&post_src_layout],
            push_constant_ranges: &[],
        });
        let post_comp_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post Composite Layout"),
            bind_group_layouts: &[&post_src_layout, &post_bloom_layout],
            push_constant_ranges: &[],
        });

        let make_post = |label: &str,
                         layout: &wgpu::PipelineLayout,
                         entry: &str,
                         target_format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &post_shader,
                    entry_point: Some("vs_fullscreen"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &post_shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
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

        let bright_down_pipeline = make_post(
            "Bloom Bright Down (1/4 Res)",
            &post_single_layout,
            "fs_bright_down",
            hdr_format,
        );
        let kawase_down_pipeline = make_post(
            "Dual-Kawase Down (1/8 Res)",
            &post_single_layout,
            "fs_kawase_down",
            hdr_format,
        );
        let kawase_up_pipeline = make_post(
            "Dual-Kawase Up (1/4 Res)",
            &post_single_layout,
            "fs_kawase_up",
            hdr_format,
        );
        let tonemap_pipeline = make_post(
            "ACES Tonemap + Luma -> LDR",
            &post_comp_layout,
            "fs_tonemap_aces",
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let fxaa_pipeline = make_post(
            "FXAA 3.11 -> Swapchain",
            &post_single_layout,
            "fs_fxaa",
            swap_format,
        );

        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Post Linear Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let make_post_buf = |label: &str| {
            let p = PostParams {
                texel_dir: [0.001, 0.001, 0.45, 0.0],
            };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(&p),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let bright_params_buf = make_post_buf("Bright Down Params");
        let kawase_down_params_buf = make_post_buf("Kawase Down Params");
        let kawase_up_params_buf = make_post_buf("Kawase Up Params");
        let tonemap_params_buf = make_post_buf("Tonemap Params");
        let fxaa_params_buf = make_post_buf("FXAA Params");

        let post_targets = Self::create_post_targets(
            &device,
            &queue,
            hdr_format,
            safe_w,
            safe_h,
            safe_w,
            safe_h,
            &post_sampler,
            &post_src_layout,
            &post_bloom_layout,
            &bright_params_buf,
            &kawase_down_params_buf,
            &kawase_up_params_buf,
            &tonemap_params_buf,
            &fxaa_params_buf,
            0.46,
        );

        Ok(Self {
            backend_label,
            fog_density: 0.032,
            sky_enabled: false,
            bloom_strength: 0.46,
            render_scale: 1.0,
            car_shadow_pos: Vec3::new(0.0, -999.0, 0.0),
            car_shadow_yaw: 0.0,
            environment: default_env,
            surface,
            device,
            queue,
            config,
            hdr_format,
            texture_system,
            materials,
            shadow_system,
            _ibl: ibl,
            lighting_uniforms,
            lighting_buffer,
            lighting_bind_group,
            sky_pipeline,
            pbr_pipeline,
            pbr_instanced_pipeline,
            alpha_glass_pipeline,
            alpha_glass_instanced_pipeline,
            decal_pipeline,
            smoke_pipeline,
            particle_pipeline,
            bright_down_pipeline,
            kawase_down_pipeline,
            kawase_up_pipeline,
            tonemap_pipeline,
            fxaa_pipeline,
            depth_view,
            frame_buffer,
            frame_bind_group,
            object_bind_group_layout,
            decal_vb,
            decal_vertex_count: 0,
            smoke_vb,
            smoke_vertex_count: 0,
            particle_vb,
            particle_vertex_count: 0,
            post_sampler,
            post_src_layout,
            post_bloom_layout,
            bright_params_buf,
            kawase_down_params_buf,
            kawase_up_params_buf,
            tonemap_params_buf,
            fxaa_params_buf,
            post_targets,
            meshes: Vec::new(),
            objects: Vec::new(),
            instanced_batches: Vec::new(),
            glass_draw_order: Vec::with_capacity(32),
            last_culled_objects: 0,
            last_draw_calls: 0,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn create_post_targets(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hdr_format: wgpu::TextureFormat,
        swap_w: u32,
        swap_h: u32,
        scene_w: u32,
        scene_h: u32,
        sampler: &wgpu::Sampler,
        src_layout: &wgpu::BindGroupLayout,
        bloom_layout: &wgpu::BindGroupLayout,
        bright_buf: &wgpu::Buffer,
        kawase_down_buf: &wgpu::Buffer,
        kawase_up_buf: &wgpu::Buffer,
        tonemap_buf: &wgpu::Buffer,
        fxaa_buf: &wgpu::Buffer,
        bloom_strength: f32,
    ) -> PostTargets {
        let make_rt = |label: &str, w: u32, h: u32, format: wgpu::TextureFormat| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.max(1),
                    height: h.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            tex.create_view(&wgpu::TextureViewDescriptor::default())
        };

        // Quarter-res & eighth-res Dual-Kawase bloom pyramid (75% less pixel fill than half-res!)
        let bloom_q_w = (scene_w / 4).max(1);
        let bloom_q_h = (scene_h / 4).max(1);
        let bloom_e_w = (scene_w / 8).max(1);
        let bloom_e_h = (scene_h / 8).max(1);

        let hdr_view = make_rt("HDR Scene RT", scene_w, scene_h, hdr_format);
        let bloom_q_view = make_rt("Bloom Quarter RT", bloom_q_w, bloom_q_h, hdr_format);
        let bloom_e_view = make_rt("Bloom Eighth RT", bloom_e_w, bloom_e_h, hdr_format);
        let ldr_view = make_rt("LDR FXAA Input RT", swap_w, swap_h, wgpu::TextureFormat::Rgba8Unorm);

        let make_src_bg = |label: &str, view: &wgpu::TextureView, buf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: src_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: buf.as_entire_binding(),
                    },
                ],
            })
        };

        let bg_bright_down = make_src_bg("BG Bright Down", &hdr_view, bright_buf);
        let bg_kawase_down = make_src_bg("BG Kawase Down", &bloom_q_view, kawase_down_buf);
        let bg_kawase_up = make_src_bg("BG Kawase Up", &bloom_e_view, kawase_up_buf);
        let bg_tonemap_scene = make_src_bg("BG Tonemap Scene", &hdr_view, tonemap_buf);
        let bg_tonemap_bloom = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("BG Tonemap Bloom"),
            layout: bloom_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&bloom_q_view),
            }],
        });
        let bg_fxaa = make_src_bg("BG FXAA", &ldr_view, fxaa_buf);

        let inv_sw = 1.0 / (scene_w.max(1) as f32);
        let inv_sh = 1.0 / (scene_h.max(1) as f32);
        let inv_qw = 1.0 / (bloom_q_w as f32);
        let inv_qh = 1.0 / (bloom_q_h as f32);
        let inv_ew = 1.0 / (bloom_e_w as f32);
        let inv_eh = 1.0 / (bloom_e_h as f32);
        let inv_nat_w = 1.0 / (swap_w.max(1) as f32);
        let inv_nat_h = 1.0 / (swap_h.max(1) as f32);

        queue.write_buffer(
            bright_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_sw, inv_sh, bloom_strength, 0.0],
            }),
        );
        queue.write_buffer(
            kawase_down_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_qw, inv_qh, bloom_strength, 0.0],
            }),
        );
        queue.write_buffer(
            kawase_up_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_ew, inv_eh, bloom_strength, 0.0],
            }),
        );
        queue.write_buffer(
            tonemap_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_sw, inv_sh, bloom_strength, 0.0],
            }),
        );
        queue.write_buffer(
            fxaa_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_nat_w, inv_nat_h, 0.0, 0.0],
            }),
        );

        PostTargets {
            scene_w,
            scene_h,
            hdr_view,
            bloom_q_view,
            bloom_e_view,
            ldr_view,
            bg_bright_down,
            bg_kawase_down,
            bg_kawase_up,
            bg_tonemap_scene,
            bg_tonemap_bloom,
            bg_fxaa,
        }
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

    pub fn set_sky_enabled(&mut self, enabled: bool) {
        self.sky_enabled = enabled;
    }

    pub fn set_bloom_strength(&mut self, strength: f32) {
        self.bloom_strength = strength.clamp(0.0, 1.5);
    }

    pub fn set_car_shadow(&mut self, pos: Vec3, yaw_rad: f32) {
        self.car_shadow_pos = pos;
        self.car_shadow_yaw = yaw_rad;
    }

    /// Updates global v3.0 wind, 24h sun/moon direction & radiance, cloud cover, and monsoon wetness.
    pub fn set_environment(&mut self, env: EnvironmentState) {
        self.environment = env;
    }

    pub fn environment(&self) -> EnvironmentState {
        self.environment
    }

    /// Toggles alpha-blended Fresnel glass rendering for a single drawable object (e.g. car canopy).
    pub fn set_object_alpha_blend(&mut self, obj_idx: usize, alpha_blend: bool) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.alpha_blend = alpha_blend;
            if alpha_blend {
                obj.casts_shadow = false;
            }
        }
    }

    /// Toggles alpha-blended Fresnel glass rendering for a GPU-instanced batch (e.g. mall fronts).
    pub fn set_instanced_batch_alpha_blend(&mut self, batch_idx: usize, alpha_blend: bool) {
        if let Some(batch) = self.instanced_batches.get_mut(batch_idx) {
            batch.alpha_blend = alpha_blend;
            if alpha_blend {
                batch.casts_shadow = false;
            }
        }
    }

    /// Streams up to 32 active dynamic point & spotlight sources into the Forward+ light buffer.
    pub fn set_dynamic_lights(&mut self, lights: &[DynamicLight]) {
        let count = lights.len().min(MAX_DYNAMIC_LIGHTS);
        self.lighting_uniforms.light_meta[0] = count as u32;
        for i in 0..count {
            self.lighting_uniforms.lights[i] = lights[i];
        }
    }

    pub fn set_object_casts_shadow(&mut self, obj_idx: usize, casts_shadow: bool) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.casts_shadow = casts_shadow;
        }
    }

    pub fn active_render_scale(&self) -> f32 {
        self.render_scale
    }

    pub fn last_culled_objects(&self) -> u32 {
        self.last_culled_objects
    }

    pub fn last_draw_calls(&self) -> u32 {
        self.last_draw_calls
    }

    /// Dynamically scales internal HDR scene resolution (0.70..1.0) without touching
    /// the native swapchain — preserves crisp FXAA output while locking 60 FPS on iGPUs.
    pub fn set_render_scale(&mut self, scale: f32) {
        let clamped = scale.clamp(0.70, 1.0);
        let new_scene_w = ((self.config.width as f32) * clamped).round().max(64.0) as u32;
        let new_scene_h = ((self.config.height as f32) * clamped).round().max(64.0) as u32;
        self.render_scale = clamped;
        if new_scene_w == self.post_targets.scene_w && new_scene_h == self.post_targets.scene_h {
            return;
        }
        self.depth_view = Self::create_depth_view(&self.device, new_scene_w, new_scene_h);
        self.post_targets = Self::create_post_targets(
            &self.device,
            &self.queue,
            self.hdr_format,
            self.config.width,
            self.config.height,
            new_scene_w,
            new_scene_h,
            &self.post_sampler,
            &self.post_src_layout,
            &self.post_bloom_layout,
            &self.bright_params_buf,
            &self.kawase_down_params_buf,
            &self.kawase_up_params_buf,
            &self.tonemap_params_buf,
            &self.fxaa_params_buf,
            self.bloom_strength,
        );
    }

    pub fn set_decals(&mut self, vertices: &[ParticleVertex]) {
        let count = vertices.len().min(MAX_DECAL_VERTICES);
        self.decal_vertex_count = count as u32;
        if count > 0 {
            self.queue
                .write_buffer(&self.decal_vb, 0, bytemuck::cast_slice(&vertices[..count]));
        }
    }

    pub fn set_smoke_particles(&mut self, vertices: &[ParticleVertex]) {
        let count = vertices.len().min(MAX_SMOKE_VERTICES);
        self.smoke_vertex_count = count as u32;
        if count > 0 {
            self.queue
                .write_buffer(&self.smoke_vb, 0, bytemuck::cast_slice(&vertices[..count]));
        }
    }

    pub fn set_particles(&mut self, vertices: &[ParticleVertex]) {
        let count = vertices.len().min(MAX_PARTICLE_VERTICES);
        self.particle_vertex_count = count as u32;
        if count > 0 {
            self.queue
                .write_buffer(&self.particle_vb, 0, bytemuck::cast_slice(&vertices[..count]));
        }
    }

    /// Registers a new textured PBR material with instant 1x1 fallback color & ORM texels.
    pub fn create_material_with_fallback(
        &mut self,
        uniform: MaterialUniforms,
        fallback_albedo_srgb: [u8; 4],
        fallback_orm_rgba: [u8; 4],
    ) -> usize {
        let mat = self.texture_system.create_material_with_fallback(
            &self.device,
            &self.queue,
            uniform,
            fallback_albedo_srgb,
            fallback_orm_rgba,
        );
        let idx = self.materials.len();
        self.materials.push(mat);
        idx
    }

    /// Uploads an RGBA8 texture decoded in the Web Worker to the specified material slot,
    /// generates its full hardware GPU mipmap chain, and hot-swaps the material bind group.
    pub fn upload_material_texture(
        &mut self,
        mat_idx: usize,
        slot: MaterialTextureSlot,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), String> {
        let mat = self
            .materials
            .get_mut(mat_idx)
            .ok_or_else(|| format!("Invalid material index {mat_idx}"))?;

        let (label, kind) = match slot {
            MaterialTextureSlot::Albedo => ("PBR Albedo", MipKind::SrgbColor),
            MaterialTextureSlot::Normal => ("PBR Normal", MipKind::NormalMap),
            MaterialTextureSlot::Orm => ("PBR ORM", MipKind::LinearData),
            MaterialTextureSlot::Emissive => ("PBR Emissive", MipKind::SrgbColor),
        };

        let gpu_tex = self.texture_system.upload_rgba8_with_mipmaps(
            &self.device,
            &self.queue,
            label,
            width,
            height,
            rgba,
            kind,
        )?;

        match slot {
            MaterialTextureSlot::Albedo => mat.albedo = Some(gpu_tex),
            MaterialTextureSlot::Normal => mat.normal = Some(gpu_tex),
            MaterialTextureSlot::Orm => mat.orm = Some(gpu_tex),
            MaterialTextureSlot::Emissive => mat.emissive = Some(gpu_tex),
        }

        self.texture_system
            .rebuild_material_bind_group(&self.device, mat);
        Ok(())
    }

    pub fn set_object_material(&mut self, obj_idx: usize, mat_idx: usize) {
        if mat_idx < self.materials.len() {
            if let Some(obj) = self.objects.get_mut(obj_idx) {
                obj.material_idx = mat_idx;
            }
        }
    }

    pub fn upload_mesh(&mut self, data: &MeshData) -> usize {
        let local_aabb = data.compute_aabb();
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
            local_aabb,
        });
        idx
    }

    /// Hot-swaps an existing GPU mesh slot with newly streamed `.glb` geometry without breaking object handles!
    pub fn replace_mesh(&mut self, mesh_idx: usize, data: &MeshData) {
        if mesh_idx >= self.meshes.len() || data.vertices.is_empty() || data.indices.is_empty() {
            return;
        }
        let local_aabb = data.compute_aabb();
        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Streamed GLB Mesh VB"),
                contents: bytemuck::cast_slice(&data.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Streamed GLB Mesh IB"),
                contents: bytemuck::cast_slice(&data.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        self.meshes[mesh_idx] = GpuMesh {
            vertex_buffer,
            index_buffer,
            index_count: data.indices.len() as u32,
            local_aabb,
        };
        for obj in &mut self.objects {
            if obj.mesh_idx == mesh_idx {
                let m = Mat4::from_cols_array_2d(&obj.uniform.model);
                obj.world_aabb = local_aabb.transformed(m);
            }
        }
        // Expand instanced batch AABBs conservatively when a hotter `.glb` prop replaces a fallback mesh
        let pad = local_aabb.half_extents().max_element().max(2.0);
        for batch in &mut self.instanced_batches {
            if batch.mesh_idx == mesh_idx && batch.world_aabb.is_valid() {
                batch.world_aabb.min -= Vec3::splat(pad);
                batch.world_aabb.max += Vec3::splat(pad);
            }
        }
    }

    fn compute_batch_world_aabb(&self, mesh_idx: usize, instances: &[InstanceRaw]) -> Aabb {
        let local = self
            .meshes
            .get(mesh_idx)
            .map(|m| m.local_aabb)
            .unwrap_or_default();
        let mut union = Aabb::default();
        for inst in instances {
            let m = Mat4::from_cols_array_2d(&inst.model);
            let b = local.transformed(m);
            if b.is_valid() {
                union.min = union.min.min(b.min);
                union.max = union.max.max(b.max);
            }
        }
        union
    }

    /// Registers a GPU-instanced prop batch drawn in 1 single draw call (both PBR + CSM Shadow passes!).
    #[allow(clippy::too_many_arguments)]
    pub fn add_instanced_batch(
        &mut self,
        mesh_idx: usize,
        material_idx: usize,
        metallic: f32,
        roughness: f32,
        clearcoat: f32,
        casts_shadow: bool,
        instances: &[InstanceRaw],
    ) -> usize {
        let safe_mat = if material_idx < self.materials.len() {
            material_idx
        } else {
            0
        };
        let uniform = ObjectUniforms {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 0.0],
            pbr_params: [metallic, roughness, 0.0, clearcoat],
        };
        let uniform_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Instanced Batch Uniform"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Instanced Batch BG"),
            layout: &self.object_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let capacity = instances.len().max(1);
        let init_bytes: Vec<InstanceRaw> = if instances.is_empty() {
            vec![InstanceRaw::from_matrix(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0])]
        } else {
            instances.to_vec()
        };
        let instance_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("GPU Instance Buffer"),
                contents: bytemuck::cast_slice(&init_bytes),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let world_aabb = self.compute_batch_world_aabb(mesh_idx, instances);

        let idx = self.instanced_batches.len();
        self.instanced_batches.push(InstancedBatch {
            mesh_idx,
            material_idx: safe_mat,
            uniform_buffer,
            bind_group,
            instance_buffer,
            instance_count: instances.len() as u32,
            shadow_instance_count: instances.len() as u32,
            capacity,
            world_aabb,
            visible: true,
            casts_shadow,
            alpha_blend: false,
        });
        idx
    }

    /// Registers a GPU-instanced alpha-blended Fresnel glass batch (shopping mall fronts, NPC windows).
    pub fn add_instanced_glass_batch(
        &mut self,
        mesh_idx: usize,
        material_idx: usize,
        roughness: f32,
        instances: &[InstanceRaw],
    ) -> usize {
        let idx = self.add_instanced_batch(
            mesh_idx,
            material_idx,
            0.04,
            roughness.clamp(0.035, 0.28),
            0.0,
            false,
            instances,
        );
        self.set_instanced_batch_alpha_blend(idx, true);
        idx
    }

    /// Updates dynamic instance transforms in-place, automatically growing GPU buffer capacity
    /// on demand (essential for streaming open-world chunks with varying prop/crowd density!).
    pub fn update_instanced_batch(&mut self, batch_idx: usize, instances: &[InstanceRaw]) {
        self.update_instanced_batch_with_shadow_count(batch_idx, instances, instances.len() as u32);
    }

    /// Updates dynamic instance transforms while capping CSM shadow-pass instances to the leading
    /// `shadow_count` items (e.g. Ring-0 chunks within 165m), slashing shadow GPU cost by ~78%
    /// while keeping the full 49-chunk distant skyline visible in the main HDR pass!
    pub fn update_instanced_batch_with_shadow_count(
        &mut self,
        batch_idx: usize,
        instances: &[InstanceRaw],
        shadow_count: u32,
    ) {
        let Some(mesh_idx) = self.instanced_batches.get(batch_idx).map(|b| b.mesh_idx) else {
            return;
        };
        let world_aabb = self.compute_batch_world_aabb(mesh_idx, instances);
        let batch = &mut self.instanced_batches[batch_idx];
        let count = instances.len();
        batch.instance_count = count as u32;
        batch.shadow_instance_count = shadow_count.min(count as u32);
        batch.world_aabb = world_aabb;
        if count == 0 {
            return;
        }
        if count > batch.capacity {
            let new_cap = count.next_power_of_two().max(16);
            let mut padded = Vec::with_capacity(new_cap);
            padded.extend_from_slice(instances);
            padded.resize(new_cap, InstanceRaw::from_matrix(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0]));
            batch.instance_buffer =
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("GPU Instance Buffer (Resized)"),
                        contents: bytemuck::cast_slice(&padded),
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    });
            batch.capacity = new_cap;
        } else {
            self.queue.write_buffer(
                &batch.instance_buffer,
                0,
                bytemuck::cast_slice(instances),
            );
        }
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
        self.add_object_with_clearcoat(
            mesh_idx,
            model,
            base_color,
            metallic,
            roughness,
            material_type,
            0.0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_object_with_clearcoat(
        &mut self,
        mesh_idx: usize,
        model: Mat4,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        material_type: f32,
        clearcoat: f32,
    ) -> usize {
        // Map legacy procedural material hints to built-in default material slots
        let default_mat = if material_type > 0.5 && material_type < 1.5 {
            1 // Foundry studio floor
        } else if material_type > 3.5 && material_type < 4.5 {
            2 // Holographic arch / boost pad
        } else if material_type > 4.5 && material_type < 5.5 {
            3 // Fresnel ghost rival
        } else {
            0 // Standard PBR
        };
        self.add_object_with_material(
            mesh_idx,
            default_mat,
            model,
            base_color,
            metallic,
            roughness,
            clearcoat,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_object_with_material(
        &mut self,
        mesh_idx: usize,
        material_idx: usize,
        model: Mat4,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        clearcoat: f32,
    ) -> usize {
        let safe_mat = if material_idx < self.materials.len() {
            material_idx
        } else {
            0
        };
        let uniform = ObjectUniforms {
            model: model.to_cols_array_2d(),
            base_color,
            pbr_params: [metallic, roughness, 0.0, clearcoat],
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
        let world_aabb = self
            .meshes
            .get(mesh_idx)
            .map(|m| m.local_aabb.transformed(model))
            .unwrap_or_default();
        let idx = self.objects.len();
        self.objects.push(DrawableObject {
            mesh_idx,
            material_idx: safe_mat,
            uniform_buffer,
            bind_group,
            uniform,
            world_aabb,
            visible: true,
            casts_shadow: safe_mat != 1 && safe_mat != 2 && safe_mat != 3,
            alpha_blend: false,
        });
        idx
    }

    /// Adds a single transparent Fresnel glass mesh (e.g. player vehicle windshield revealing driver).
    /// `tint_opacity.a` specifies glass base opacity (`0.14..0.85`; e.g. `0.24` for crystal-clear cabin glass).
    pub fn add_glass_object(
        &mut self,
        mesh_idx: usize,
        material_idx: usize,
        model: Mat4,
        tint_opacity: [f32; 4],
        roughness: f32,
    ) -> usize {
        let idx = self.add_object_with_material(
            mesh_idx,
            material_idx,
            model,
            tint_opacity,
            0.04,
            roughness.clamp(0.035, 0.28),
            0.0,
        );
        self.set_object_alpha_blend(idx, true);
        idx
    }

    pub fn update_object_transform(&mut self, obj_idx: usize, model: Mat4) {
        if let Some(obj) = self.objects.get_mut(obj_idx) {
            obj.uniform.model = model.to_cols_array_2d();
            if let Some(mesh) = self.meshes.get(obj.mesh_idx) {
                obj.world_aabb = mesh.local_aabb.transformed(model);
            }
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
            let cc = obj.uniform.pbr_params[3];
            obj.uniform.base_color = base_color;
            obj.uniform.pbr_params = [metallic, roughness, material_type, cc];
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

        let scene_w = ((safe_w as f32) * self.render_scale).round().max(64.0) as u32;
        let scene_h = ((safe_h as f32) * self.render_scale).round().max(64.0) as u32;
        self.depth_view = Self::create_depth_view(&self.device, scene_w, scene_h);
        self.post_targets = Self::create_post_targets(
            &self.device,
            &self.queue,
            self.hdr_format,
            safe_w,
            safe_h,
            scene_w,
            scene_h,
            &self.post_sampler,
            &self.post_src_layout,
            &self.post_bloom_layout,
            &self.bright_params_buf,
            &self.kawase_down_params_buf,
            &self.kawase_up_params_buf,
            &self.tonemap_params_buf,
            &self.fxaa_params_buf,
            self.bloom_strength,
        );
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
        let vp = camera.view_projection();
        let inv_vp = vp.inverse();

        let env = self.environment;
        let sun_dir = env.sun_dir.normalize_or_zero();
        let frame_uniform = FrameUniforms {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: inv_vp.to_cols_array_2d(),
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
            car_shadow: [
                self.car_shadow_pos.x,
                self.car_shadow_pos.y,
                self.car_shadow_pos.z,
                self.car_shadow_yaw,
            ],
            wind_env: [
                env.wind_xz[0],
                env.wind_xz[1],
                env.time_of_day_hours,
                env.weather_wetness,
            ],
            sun_dir_cloud: [sun_dir.x, sun_dir.y, sun_dir.z, env.cloud_cover],
            sun_color_night: [
                env.sun_radiance[0],
                env.sun_radiance[1],
                env.sun_radiance[2],
                env.night_lights_factor,
            ],
        };
        self.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame_uniform));

        // Update 2-Cascade PCF Shadow Matrices centered around player/camera focus
        let cam_fwd = (camera.target - eye).normalize_or_zero();
        let focus = if self.car_shadow_pos.y > -500.0 {
            self.car_shadow_pos
        } else {
            camera.target
        };
        let key_dir = env.shadow_light_dir();
        self.shadow_system
            .update_cascades(&self.queue, focus, cam_fwd, key_dir);
        self.lighting_uniforms.shadow_vp_near = self.shadow_system.light_vp[0].to_cols_array_2d();
        self.lighting_uniforms.shadow_vp_far = self.shadow_system.light_vp[1].to_cols_array_2d();
        self.queue.write_buffer(
            &self.lighting_buffer,
            0,
            bytemuck::bytes_of(&self.lighting_uniforms),
        );

        let inv_sw = 1.0 / (self.post_targets.scene_w.max(1) as f32);
        let inv_sh = 1.0 / (self.post_targets.scene_h.max(1) as f32);
        self.queue.write_buffer(
            &self.tonemap_params_buf,
            0,
            bytemuck::bytes_of(&PostParams {
                texel_dir: [inv_sw, inv_sh, self.bloom_strength, nitro_intensity.clamp(0.0, 1.0)],
            }),
        );

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };

        let swap_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Spielcade Engine v2 HDR Frame Encoder"),
            });

        // PASS 0: 2-Cascade Directional Shadow Map Depth Pass (Near 0..42m | Far 42..165m)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spielcade 2-Cascade CSM Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_system.atlas_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow_system.pipeline);
            let cs = SHADOW_CASCADE_SIZE as f32;
            for cascade in 0..2usize {
                let cascade_frustum = Frustum::from_view_proj(self.shadow_system.light_vp[cascade]);
                pass.set_viewport((cascade as f32) * cs, 0.0, cs, cs, 0.0, 1.0);
                pass.set_bind_group(0, &self.shadow_system.cascade_bgs[cascade], &[]);
                pass.set_pipeline(&self.shadow_system.pipeline);
                for obj in &self.objects {
                    if !obj.visible
                        || !obj.casts_shadow
                        || obj.alpha_blend
                        || !cascade_frustum.intersects_aabb(&obj.world_aabb)
                    {
                        continue;
                    }
                    let mesh = &self.meshes[obj.mesh_idx];
                    pass.set_bind_group(1, &obj.bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
                // Draw all shadow-casting GPU-instanced prop batches in 1 draw call per batch (frustum-culled!)
                pass.set_pipeline(&self.shadow_system.instanced_pipeline);
                for batch in &self.instanced_batches {
                    let shadow_n = batch.shadow_instance_count.min(batch.instance_count);
                    if !batch.visible
                        || !batch.casts_shadow
                        || batch.alpha_blend
                        || shadow_n == 0
                        || (batch.world_aabb.is_valid()
                            && !cascade_frustum.intersects_aabb(&batch.world_aabb))
                    {
                        continue;
                    }
                    let mesh = &self.meshes[batch.mesh_idx];
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, batch.instance_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..shadow_n);
                }
            }
        }

        let frustum = Frustum::from_view_proj(vp);
        let mut culled_count = 0u32;
        let mut draw_calls = 0u32;

        // PASS 1: Opaque Textured PBR (Frustum-Culled + GPU-Instanced) -> Early-Z Skybox -> VFX
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spielcade HDR Scene Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.015,
                            g: 0.022,
                            b: 0.044,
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

            // 1a. Frustum-culled opaque textured PBR meshes (transparent glass deferred to 1b-glass)
            self.glass_draw_order.clear();
            pass.set_pipeline(&self.pbr_pipeline);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(3, &self.lighting_bind_group, &[]);
            for (obj_idx, obj) in self.objects.iter().enumerate() {
                if !obj.visible {
                    continue;
                }
                if !frustum.intersects_aabb(&obj.world_aabb) {
                    culled_count += 1;
                    continue;
                }
                if obj.alpha_blend {
                    let center = (obj.world_aabb.min + obj.world_aabb.max) * 0.5;
                    self.glass_draw_order.push((obj_idx, eye.distance_squared(center)));
                    continue;
                }
                let mesh = &self.meshes[obj.mesh_idx];
                let mat = &self.materials[obj.material_idx];
                pass.set_bind_group(1, &obj.bind_group, &[]);
                pass.set_bind_group(2, &mat.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                draw_calls += 1;
            }

            // 1a-instanced. GPU-Instanced opaque prop batches (1 draw call per prop class!)
            let mut has_instanced_glass = false;
            if !self.instanced_batches.is_empty() {
                pass.set_pipeline(&self.pbr_instanced_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_bind_group(3, &self.lighting_bind_group, &[]);
                for batch in &self.instanced_batches {
                    if !batch.visible || batch.instance_count == 0 {
                        continue;
                    }
                    if batch.alpha_blend {
                        has_instanced_glass = true;
                        continue;
                    }
                    if batch.world_aabb.is_valid() && !frustum.intersects_aabb(&batch.world_aabb) {
                        culled_count += 1;
                        continue;
                    }
                    let mesh = &self.meshes[batch.mesh_idx];
                    let mat = &self.materials[batch.material_idx];
                    pass.set_bind_group(1, &batch.bind_group, &[]);
                    pass.set_bind_group(2, &mat.bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, batch.instance_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..batch.instance_count);
                    draw_calls += 1;
                }
            }

            // 1a-decals. Persistent 3D Tire Skidmark Ribbons directly on wet asphalt (1 draw call!)
            if self.decal_vertex_count > 0 {
                pass.set_pipeline(&self.decal_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_vertex_buffer(0, self.decal_vb.slice(..));
                pass.draw(0..self.decal_vertex_count, 0..1);
                draw_calls += 1;
            }

            // 1b. Early-Z Skybox (only shades visible sky pixels — ~80% pixels rejected by GPU depth!)
            if self.sky_enabled {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.draw(0..3, 0..1);
                draw_calls += 1;
            }

            // 1b-glass. Alpha-Blended Fresnel Glass Pass (after skybox & opaque interior/driver!)
            //           Sorted back-to-front so car windshields & shopping mall storefronts layer cleanly.
            if !self.glass_draw_order.is_empty() {
                self.glass_draw_order.sort_by(|a, b| b.1.total_cmp(&a.1));
                pass.set_pipeline(&self.alpha_glass_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_bind_group(3, &self.lighting_bind_group, &[]);
                for &(obj_idx, _) in &self.glass_draw_order {
                    let obj = &self.objects[obj_idx];
                    let mesh = &self.meshes[obj.mesh_idx];
                    let mat = &self.materials[obj.material_idx];
                    pass.set_bind_group(1, &obj.bind_group, &[]);
                    pass.set_bind_group(2, &mat.bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                    draw_calls += 1;
                }
            }
            if has_instanced_glass {
                pass.set_pipeline(&self.alpha_glass_instanced_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_bind_group(3, &self.lighting_bind_group, &[]);
                for batch in &self.instanced_batches {
                    if !batch.visible || !batch.alpha_blend || batch.instance_count == 0 {
                        continue;
                    }
                    if batch.world_aabb.is_valid() && !frustum.intersects_aabb(&batch.world_aabb) {
                        culled_count += 1;
                        continue;
                    }
                    let mesh = &self.meshes[batch.mesh_idx];
                    let mat = &self.materials[batch.material_idx];
                    pass.set_bind_group(1, &batch.bind_group, &[]);
                    pass.set_bind_group(2, &mat.bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, batch.instance_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..batch.instance_count);
                    draw_calls += 1;
                }
            }

            // 1c. Alpha-Blended Volumetric Tire Smoke & Rain Rooster Spray Plumes (1 draw call!)
            if self.smoke_vertex_count > 0 {
                pass.set_pipeline(&self.smoke_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_vertex_buffer(0, self.smoke_vb.slice(..));
                pass.draw(0..self.smoke_vertex_count, 0..1);
                draw_calls += 1;
            }

            // 1d. Additive HDR 3D Particles (Sparks, Tail Laser Trails, Monsoon Rain)
            if self.particle_vertex_count > 0 {
                pass.set_pipeline(&self.particle_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_vertex_buffer(0, self.particle_vb.slice(..));
                pass.draw(0..self.particle_vertex_count, 0..1);
                draw_calls += 1;
            }
        }

        // PASS 2: Bloom Bright-Pass Extract + Box Downsample -> 1/4 Res Bloom Q
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Bloom Bright Down Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.bloom_q_view,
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
            pass.set_pipeline(&self.bright_down_pipeline);
            pass.set_bind_group(0, &self.post_targets.bg_bright_down, &[]);
            pass.draw(0..3, 0..1);
        }

        // PASS 3: Dual-Kawase Downsample (1/4 Res -> 1/8 Res)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Kawase Down Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.bloom_e_view,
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
            pass.set_pipeline(&self.kawase_down_pipeline);
            pass.set_bind_group(0, &self.post_targets.bg_kawase_down, &[]);
            pass.draw(0..3, 0..1);
        }

        // PASS 4: Dual-Kawase Tent Upsample (1/8 Res -> 1/4 Res)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Kawase Up Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.bloom_q_view,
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
            pass.set_pipeline(&self.kawase_up_pipeline);
            pass.set_bind_group(0, &self.post_targets.bg_kawase_up, &[]);
            pass.draw(0..3, 0..1);
        }

        // PASS 5: HDR + Bloom + ACES Filmic + Luma Pack -> Native-Res LDR Target
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ACES Tonemap Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.ldr_view,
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
            pass.set_pipeline(&self.tonemap_pipeline);
            pass.set_bind_group(0, &self.post_targets.bg_tonemap_scene, &[]);
            pass.set_bind_group(1, &self.post_targets.bg_tonemap_bloom, &[]);
            pass.draw(0..3, 0..1);
        }

        // PASS 6: FXAA 3.11 Edge Smoothing -> Swapchain
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("FXAA 3.11 Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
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
            pass.set_pipeline(&self.fxaa_pipeline);
            pass.set_bind_group(0, &self.post_targets.bg_fxaa, &[]);
            pass.draw(0..3, 0..1);
        }

        self.last_culled_objects = culled_count;
        self.last_draw_calls = draw_calls;
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_uniforms_are_16_byte_aligned_and_preserve_v2_golden_hour_defaults() {
        assert_eq!(std::mem::size_of::<FrameUniforms>(), 272);
        assert_eq!(std::mem::size_of::<FrameUniforms>() % 16, 0);

        let def = EnvironmentState::default();
        assert_eq!(def.wind_xz, [0.0, 0.0]);
        assert_eq!(def.weather_wetness, 0.0);
        assert_eq!(def.night_lights_factor, 0.0);
        assert_eq!(def.sun_radiance, [2.85, 2.18, 1.48]);
        assert!((def.sun_dir - Vec3::new(0.52, 0.56, 0.64).normalize()).length() < 1e-5);
    }

    #[test]
    fn world_cycle_environment_keeps_valid_csm_shadow_direction_across_all_24_hours() {
        for hour_step in 0..24 {
            let h = hour_step as f32 + 0.5;
            let angle = ((h - 6.0) / 24.0) * std::f32::consts::TAU;
            let raw_sun = Vec3::new(angle.cos() * 0.86, angle.sin(), 0.48).normalize();
            let night = if !(5.5..=18.8).contains(&h) { 1.0 } else { 0.0 };
            let env = EnvironmentState::from_world_cycle(
                h,
                raw_sun,
                0.65,
                0.50,
                [2.4, 1.1],
                night,
            );
            let sdir = env.shadow_light_dir();
            assert!((sdir.length() - 1.0).abs() < 1e-4, "shadow_light_dir must stay unit length at hour {h}");
            assert!(sdir.y >= 0.279, "shadow_light_dir must stay above horizon at hour {h}, got {}", sdir.y);
            assert!(env.sun_radiance[0] > 0.1 && env.sun_radiance[2] > 0.1);
        }
        // Midnight must smoothly shift from golden sunlight to cool blue moonlight
        let midnight = EnvironmentState::from_world_cycle(
            23.5,
            Vec3::new(0.0, -0.9, 0.4).normalize(),
            0.9,
            0.8,
            [4.5, 2.0],
            1.0,
        );
        assert!(midnight.sun_radiance[2] > midnight.sun_radiance[0]);
        assert_eq!(midnight.night_lights_factor, 1.0);
    }
}
