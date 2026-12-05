//! Cyber-Canyon Drift v1.0.0 — Spielcade Engine v2.0 Production Flagship 3D Original (Rust + wgpu -> WASM)
//!
//! Powered by Frozen Spielcade Engine v2.0 (`spielcade-abi`, `spielcade-physics`, `spielcade-scene`, `spielcade-engine`):
//!   - 18 Hardware-Mipmapped Seamless PBR Textures + Tangent-Space Normals + Quarter-Res Dual-Kawase Bloom + FXAA 3.11
//!   - Deterministic 120 Hz Rapier3D 6-DOF 4-Wheel Raycast Suspension, Pacejka Simcade Drift & Knockable Props
//!   - 2-Cascade Texel-Snapped PCF Directional Shadow Atlas + GPU Split-Sum PBR IBL + 32-Light Forward+ Array
//!   - Zero-Bloat Binary glTF 2.0 (`.glb`) Importer, Hierarchical `SceneGraph`, GPU Hardware Instancing & Frustum Culling
//!   - Persistent 3D Tire Skidmarks, Volumetric Drift Smoke, 4-Mode Motorsport Camera Rig + 360-deg Orbit Showcase

pub mod ai_traffic;
pub mod car_mesh;
pub mod ghost;
pub mod physics;
pub mod track;
pub mod vfx;

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use spielcade_engine::{
    compute_deterministic_run_digest, load_glb_scene, Camera, DynamicLight, FramePacer, InputState,
    InstanceRaw, MaterialTextureSlot, MaterialUniforms, MeshData, PbrRenderer, SceneGraph,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::ai_traffic::AiTrafficSystem;
use crate::car_mesh::build_cyber_car_meshes;
use crate::ghost::{GhostRecorder, GhostRecording};
use crate::physics::{VehicleState, TOTAL_CHECKPOINTS, TOTAL_LAPS};
use crate::track::{CyberCanyonTrack, CHECKPOINTS_PER_LAP};
use crate::vfx::CyberVfxSystem;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CameraMode {
    Chase,
    LowDrift,
    Hood,
    Bumper,
}

impl CameraMode {
    fn next(self) -> Self {
        match self {
            Self::Chase => Self::LowDrift,
            Self::LowDrift => Self::Hood,
            Self::Hood => Self::Bumper,
            Self::Bumper => Self::Chase,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Chase => "CHASE",
            Self::LowDrift => "DRIFT",
            Self::Hood => "HOOD",
            Self::Bumper => "BUMPER",
        }
    }
}

struct CyberCanyonGame {
    renderer: PbrRenderer,
    camera: Camera,
    pacer: FramePacer,
    input: InputState,
    track: CyberCanyonTrack,
    car: VehicleState,
    vfx: CyberVfxSystem,
    ghost_rival: GhostRecording,
    ghost_recorder: GhostRecorder,
    personal_best_score: u32,

    slug: String,
    run_seed: u64,
    elapsed_sec: f32,
    paused: bool,
    destroyed: bool,
    run_emitted: bool,
    last_ts_ms: f64,
    last_telemetry_ms: f64,
    camera_mode: CameraMode,
    smooth_cam_eye: Vec3,
    smooth_cam_target: Vec3,

    // Named PBR Material slots (populated off-main-thread via `spielcade_upload_texture`)
    mat_asphalt: usize,
    mat_basalt: usize,
    mat_meadow: usize,
    mat_rail_left: usize,
    mat_rail_right: usize,
    mat_gantry: usize,
    mat_building: usize,
    mat_foliage: usize,
    mat_curb: usize,
    mat_car_paint: usize,
    mat_car_carbon: usize,

    // Hot-swappable GPU mesh slots (upgraded seamlessly when `.glb` scenes stream in!)
    mesh_chassis: usize,
    mesh_canopy: usize,
    mesh_carbon: usize,
    mesh_active_wing: usize,
    mesh_brake_disc: usize,
    mesh_trim: usize,
    mesh_tail: usize,
    mesh_tire: usize,
    mesh_rim: usize,
    mesh_bollard: usize,
    mesh_chevron: usize,
    mesh_tunnel_arch: usize,
    mesh_bridge_pylon: usize,
    mesh_coastal_villa: usize,
    mesh_modern_tower: usize,
    mesh_pit_grandstand: usize,
    mesh_pine_tree: usize,

    // Live 6-Supercar AI Traffic & Grand-Tour Opponent Pack (GPU-instanced!)
    ai_traffic: AiTrafficSystem,
    ai_chassis_batch: usize,
    ai_canopy_batch: usize,
    ai_carbon_batch: usize,
    ai_head_batch: usize,
    ai_tail_batch: usize,
    ai_tire_batch: usize,
    ai_rim_batch: usize,

    // Hierarchical `SceneGraph` for articulated player VX-09 hypercar
    car_graph: SceneGraph,
    car_root_node: usize,
    car_wing_node: usize,
    wheel_hub_nodes: [usize; 4],
    wheel_spin_nodes: [usize; 4],
    wing_pitch_rad: f32,
    brake_heat: f32,

    // Dynamic scene object & GPU-instanced batch indices
    car_chassis_obj: usize,
    car_canopy_obj: usize,
    car_carbon_obj: usize,
    car_wing_obj: usize,
    car_trim_obj: usize,
    car_tail_obj: usize,
    car_nitro_obj: usize,
    tire_objs: [usize; 4],
    rim_objs: [usize; 4],
    brake_disc_objs: [usize; 4],
    bollard_batch: usize,
    bollard_instances: Vec<InstanceRaw>,
    ghost_obj: usize,
    checkpoint_objs: [usize; CHECKPOINTS_PER_LAP],
    accent_rgb: [f32; 3],
    on_event: Option<js_sys::Function>,
}

thread_local! {
    static ACTIVE_GAME: RefCell<Option<Rc<RefCell<CyberCanyonGame>>>> = const { RefCell::new(None) };
}

fn now_ms() -> f64 {
    let global = js_sys::global();
    if let Ok(perf) = js_sys::Reflect::get(&global, &JsValue::from_str("performance")) {
        if let Some(p) = perf.dyn_ref::<web_sys::Performance>() {
            return p.now();
        }
    }
    js_sys::Date::now()
}

fn schedule_raf(cb: &Closure<dyn FnMut(f64)>) {
    let global = js_sys::global();
    if let Ok(raf) = js_sys::Reflect::get(&global, &JsValue::from_str("requestAnimationFrame")) {
        if let Some(raf_fn) = raf.dyn_ref::<js_sys::Function>() {
            let _ = raf_fn.call1(&global, cb.as_ref().unchecked_ref());
        }
    }
}

fn emit_event(cb: &Option<js_sys::Function>, event_type: &str, payload: JsValue) {
    if let Some(func) = cb {
        let _ = func.call2(&JsValue::NULL, &JsValue::from_str(event_type), &payload);
    }
}

impl CyberCanyonGame {
    fn build(
        mut renderer: PbrRenderer,
        slug: String,
        width: u32,
        height: u32,
        run_seed: u64,
        on_event: Option<js_sys::Function>,
    ) -> Self {
        renderer.set_fog_density(0.0018);
        renderer.set_sky_enabled(true);
        renderer.set_bloom_strength(0.32);

        let track = CyberCanyonTrack::build();

        // 0. Register Engine v2.5 Cinematic Real-World PBR Material Slots (upgraded live via Poly Haven scans!)
        let mat_asphalt = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [2.4, 0.11, 0.0, 0.0],
                factors: [0.90, 1.0, 1.0, 0.72],
                emissive_flags: [1.0, 1.0, 1.0, 2.0], // Mode 2.0: Scenic damp highway + crisp lines + car AO
            },
            [48, 50, 54, 255],
            [220, 82, 16, 255],
        );
        let mat_basalt = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [0.95, 0.95, 0.0, 0.0],
                factors: [1.20, 1.0, 1.0, 0.18],
                emissive_flags: [1.0, 1.0, 1.0, 8.0], // Mode 8.0: Alpine Mountain Tri-Slope Grass -> Granite -> Snow Ridge
            },
            [116, 114, 110, 255],
            [215, 212, 10, 255],
        );
        let mat_meadow = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.25, 1.25, 0.0, 0.0],
                factors: [1.05, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0], // Pure photographed Poly Haven `leafy_grass` sunlit fields!
            },
            [68, 118, 52, 255],
            [220, 218, 4, 255],
        );
        let mat_rail_left = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.8, 0.0, 0.0],
                factors: [1.15, 1.0, 1.0, 0.18],
                emissive_flags: [0.98, 0.94, 0.82, 5.0], // Mode 5.0: Galvanized steel + spaced white cat-eyes
            },
            [112, 116, 122, 255],
            [225, 92, 198, 255],
        );
        let mat_rail_right = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.8, 0.0, 0.0],
                factors: [1.15, 1.0, 1.0, 0.18],
                emissive_flags: [1.0, 0.34, 0.12, 5.0], // Mode 5.0: Galvanized steel + spaced amber-red cat-eyes
            },
            [112, 116, 122, 255],
            [225, 92, 198, 255],
        );
        let mat_gantry = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [2.0, 3.0, 0.0, 0.0],
                factors: [1.15, 1.0, 1.0, 0.15],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [102, 104, 108, 255],
            [225, 152, 48, 255],
        );
        let mat_building = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.6, 1.6, 0.0, 0.0],
                factors: [1.05, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 7.0], // Mode 7.0: Architectural Travertine Concrete + Reflective Glass + Warm Windows!
            },
            [188, 182, 174, 255],
            [225, 148, 16, 255],
        );
        let mat_foliage = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [2.0, 2.0, 0.0, 0.0],
                factors: [0.80, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 9.0], // Mode 9.0: Organic Alpine Pine Cedar Bark + Sunlit Conifer Crown!
            },
            [92, 132, 68, 255],
            [215, 206, 6, 255],
        );
        let mat_curb = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.85, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 6.0], // Mode 6.0: Real FIA Red & White painted apex rumble curbs
            },
            [180, 180, 180, 255],
            [220, 148, 12, 255],
        );
        // Neutral bright metallic-pearl flake clearcoat base (tinted per-car via `base_color` / `InstanceRaw`!)
        let mat_car_paint = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [3.5, 4.5, 0.0, 0.0],
                factors: [0.40, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [212, 216, 222, 255],
            [248, 44, 102, 255],
        );
        let mat_car_carbon = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [6.0, 6.0, 0.0, 0.0],
                factors: [1.10, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [44, 48, 56, 255],
            [235, 76, 108, 255],
        );

        // 1. Spatially Frustum-Culled 16-Chunk Scenic World (Highway + Green Fields + Layered Alpine Mountains!)
        for road_chunk in track.build_road_chunks() {
            let m = renderer.upload_mesh(&road_chunk);
            let obj = renderer.add_object_with_material(
                m,
                mat_asphalt,
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 0.0],
                1.0,
                1.0,
                0.0,
            );
            renderer.set_object_casts_shadow(obj, false);
        }

        // 16 frustum-culled sunlit rolling green meadow verges + continuous valley pasture floor!
        for meadow_chunk in track.build_meadow_fields_chunks() {
            let m = renderer.upload_mesh(&meadow_chunk);
            let obj = renderer.add_object_with_material(
                m,
                mat_meadow,
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 0.0],
                1.0,
                1.0,
                0.0,
            );
            renderer.set_object_casts_shadow(obj, false);
        }
        let valley_mesh = renderer.upload_mesh(&track.build_valley_floor_mesh());
        let valley_obj = renderer.add_object_with_material(
            valley_mesh,
            mat_meadow,
            Mat4::IDENTITY,
            [0.95, 1.0, 0.92, 0.0],
            1.0,
            1.0,
            0.0,
        );
        renderer.set_object_casts_shadow(valley_obj, false);

        // 360-degree panoramic soaring distant alpine mountain range encircling the valley!
        let dist_mtn_mesh = renderer.upload_mesh(&track.build_distant_mountains_mesh());
        let dist_mtn_obj = renderer.add_object_with_material(
            dist_mtn_mesh,
            mat_basalt,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        renderer.set_object_casts_shadow(dist_mtn_obj, false);

        // Raised 3D FIA Red & White alternating motorsport apex rumble curbs (zero fake glow!)
        let curbs_mesh = renderer.upload_mesh(&track.build_apex_curbs_mesh());
        let curbs_obj = renderer.add_object_with_material(
            curbs_mesh,
            mat_curb,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.08,
        );
        renderer.set_object_casts_shadow(curbs_obj, false);

        // 16 frustum-culled volcanic wet-basalt canyon cliff chunks (plunges open over suspension bridge!)
        for cliff_chunk in track.build_canyon_walls_chunks() {
            let m = renderer.upload_mesh(&cliff_chunk);
            renderer.add_object_with_material(
                m,
                mat_basalt,
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 0.0],
                1.0,
                1.0,
                0.0,
            );
        }

        // 16 frustum-culled left (Cyan) & right (Crimson) brushed-steel W-beam guardrail chunks
        for left_rail in track.build_barrier_rail_chunks(-1.0) {
            let m = renderer.upload_mesh(&left_rail);
            renderer.add_object_with_material(
                m,
                mat_rail_left,
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 0.0],
                1.0,
                1.0,
                0.15,
            );
        }
        for right_rail in track.build_barrier_rail_chunks(1.0) {
            let m = renderer.upload_mesh(&right_rail);
            renderer.add_object_with_material(
                m,
                mat_rail_right,
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 0.0],
                1.0,
                1.0,
                0.15,
            );
        }

        // Structural gantries, suspension bridge steel box-girder deck, streetlamps & tunnel ceiling LEDs
        let gantries_mesh = renderer.upload_mesh(&track.build_gantry_structures_mesh());
        let bridge_deck_mesh = renderer.upload_mesh(&track.build_bridge_deck_mesh());
        let lamp_poles_mesh = renderer.upload_mesh(&track.build_streetlamp_poles_mesh());
        let lamp_heads_mesh = renderer.upload_mesh(&track.build_streetlamp_heads_mesh());
        let tunnel_lights_mesh = renderer.upload_mesh(&track.build_tunnel_lights_mesh());

        renderer.add_object_with_material(
            gantries_mesh,
            mat_gantry,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.10,
        );
        renderer.add_object_with_material(
            bridge_deck_mesh,
            mat_gantry,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.15,
        );
        renderer.add_object_with_material(
            lamp_poles_mesh,
            mat_gantry,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.10,
        );
        let lamp_heads_obj = renderer.add_object(
            lamp_heads_mesh,
            Mat4::IDENTITY,
            [1.0, 0.82, 0.52, 2.4],
            0.1,
            0.15,
            0.0,
        );
        renderer.set_object_casts_shadow(lamp_heads_obj, false);
        let tunnel_lights_obj = renderer.add_object(
            tunnel_lights_mesh,
            Mat4::IDENTITY,
            [0.88, 0.94, 1.0, 2.6],
            0.05,
            0.12,
            0.0,
        );
        renderer.set_object_casts_shadow(tunnel_lights_obj, false);

        // 1b. GPU-Instanced Modular 3D World Architecture (3 single draw calls + full CSM shadows!)
        //     Instant boot fallbacks hot-swap live to full `.glb` detail via `spielcade_load_glb`!
        let mesh_tunnel_arch = renderer.upload_mesh(&CyberCanyonTrack::build_tunnel_arch_fallback_mesh());
        let tunnel_insts: Vec<InstanceRaw> = track
            .tunnel_arch_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_tunnel_arch, mat_gantry, 1.0, 1.0, 0.08, true, &tunnel_insts);

        let mesh_bridge_pylon = renderer.upload_mesh(&CyberCanyonTrack::build_bridge_pylon_fallback_mesh());
        let pylon_insts: Vec<InstanceRaw> = track
            .bridge_pylon_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_bridge_pylon, mat_gantry, 1.0, 1.0, 0.15, true, &pylon_insts);

        let mesh_chevron = renderer.upload_mesh(&CyberCanyonTrack::build_chevron_fallback_mesh());
        let chevron_insts: Vec<InstanceRaw> = track
            .chevron_sign_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_chevron, 0, 0.25, 0.30, 0.0, true, &chevron_insts);

        // 1c. High-Detail Blender 5.3 Scenic Buildings & Alpine Pine Forest (4 single GPU-instanced draw calls!)
        let mesh_coastal_villa = renderer.upload_mesh(&CyberCanyonTrack::build_coastal_villa_fallback_mesh());
        let villa_insts: Vec<InstanceRaw> = track
            .coastal_villa_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_coastal_villa, mat_building, 1.0, 1.0, 0.25, true, &villa_insts);

        let mesh_modern_tower = renderer.upload_mesh(&CyberCanyonTrack::build_modern_tower_fallback_mesh());
        let tower_insts: Vec<InstanceRaw> = track
            .modern_tower_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_modern_tower, mat_building, 1.0, 1.0, 0.30, false, &tower_insts);

        let mesh_pit_grandstand = renderer.upload_mesh(&CyberCanyonTrack::build_pit_grandstand_fallback_mesh());
        let grandstand_insts: Vec<InstanceRaw> = track
            .pit_grandstand_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_pit_grandstand, mat_building, 1.0, 1.0, 0.20, true, &grandstand_insts);

        let mesh_pine_tree = renderer.upload_mesh(&CyberCanyonTrack::build_pine_tree_fallback_mesh());
        let tree_insts: Vec<InstanceRaw> = track
            .pine_tree_instances()
            .into_iter()
            .map(|(m, c)| InstanceRaw::from_matrix(m, c))
            .collect();
        renderer.add_instanced_batch(mesh_pine_tree, mat_foliage, 1.0, 1.0, 0.0, false, &tree_insts);

        // 2. Sleek Motorsport Sector Timing Arches (material_type = 4.0 -> Mode 3.0)
        let cp_mesh = renderer.upload_mesh(&CyberCanyonTrack::build_checkpoint_arch_mesh());
        let mut checkpoint_objs = [0usize; CHECKPOINTS_PER_LAP];
        for c in 0..CHECKPOINTS_PER_LAP {
            let mat = track.checkpoint_matrix(c);
            let color = if c == 1 {
                [1.0, 0.76, 0.12, 1.45] // Warm motorsport gold active target gate
            } else if c == 0 {
                [1.0, 0.24, 0.18, 1.15] // Crimson Start/Finish timing arch
            } else {
                [0.85, 0.92, 1.0, 0.85] // Restrained brushed-steel white sector gate
            };
            checkpoint_objs[c] = renderer.add_object(cp_mesh, mat, color, 0.25, 0.25, 4.0);
        }

        // 3. Apex Speed Boost Pads (material_type = 4.0 -> Mode 3.0)
        let pad_mesh = renderer.upload_mesh(&CyberCanyonTrack::build_boost_pad_mesh());
        for i in 0..track.boost_pads.len() {
            let mat = track.boost_pad_matrix(i);
            renderer.add_object(pad_mesh, mat, [1.0, 0.68, 0.10, 1.35], 0.15, 0.2, 4.0);
        }

        // 3b. 24 Dynamic 6-DOF Knockable Safety Bollards in 1 SINGLE GPU-Instanced Batch!
        let mesh_bollard = renderer.upload_mesh(&CyberCanyonTrack::build_bollard_mesh());
        let bollard_instances: Vec<InstanceRaw> = track
            .bollard_spawns()
            .iter()
            .enumerate()
            .map(|(i, &(pos, rot))| {
                let color = if i % 2 == 0 {
                    [1.0, 0.52, 0.08, 1.1] // High-vis motorsport amber reflector
                } else {
                    [0.0, 0.90, 1.0, 1.1] // Electric cyan apex marker
                };
                InstanceRaw::from_matrix(Mat4::from_rotation_translation(rot, pos), color)
            })
            .collect();
        let bollard_batch = renderer.add_instanced_batch(
            mesh_bollard,
            0,
            0.15,
            0.32,
            0.0,
            true,
            &bollard_instances,
        );

        // 4. Sculpted Smooth VX-09 Obsidian Viper Mk.II Hyper-Coupe + Hierarchical SceneGraph
        let car_meshes = build_cyber_car_meshes();
        let mesh_chassis = renderer.upload_mesh(&car_meshes.chassis);
        let mesh_canopy = renderer.upload_mesh(&car_meshes.canopy);
        let mesh_carbon = renderer.upload_mesh(&car_meshes.carbon_aero);
        let mesh_active_wing = renderer.upload_mesh(&car_meshes.active_wing);
        let mesh_brake_disc = renderer.upload_mesh(&car_meshes.brake_disc);
        let mesh_trim = renderer.upload_mesh(&car_meshes.neon_trim);
        let mesh_tail = renderer.upload_mesh(&car_meshes.tail_bar);
        let nitro_m = renderer.upload_mesh(&car_meshes.nitro_flames);
        let mesh_tire = renderer.upload_mesh(&car_meshes.tire);
        let mesh_rim = renderer.upload_mesh(&car_meshes.rim);
        let ghost_m = renderer.upload_mesh(&car_meshes.ghost_hull);

        let car = VehicleState::spawn_at_start(&track);
        let car_xform = car.chassis_matrix();

        // Build hierarchical `SceneGraph`: Chassis Root -> Active_Wing + 4 Wheel Hubs -> 4 Wheel Spins
        let mut car_graph = SceneGraph::new();
        let car_root_node = car_graph.add_node("VX09_Chassis", None, car.pos, car.rot, Vec3::ONE);
        let car_wing_node = car_graph.add_node(
            "Active_Wing",
            Some(car_root_node),
            Vec3::new(0.0, 1.07, -1.96),
            Quat::IDENTITY,
            Vec3::ONE,
        );
        let mut wheel_hub_nodes = [0usize; 4];
        let mut wheel_spin_nodes = [0usize; 4];
        let init_wheels = car.wheels();
        for i in 0..4 {
            let hub = car_graph.add_node(
                format!("Wheel_Hub_{i}"),
                Some(car_root_node),
                init_wheels[i].local_offset,
                Quat::IDENTITY,
                Vec3::ONE,
            );
            let init_spin = if init_wheels[i].local_offset.x < 0.0 {
                Quat::from_rotation_y(std::f32::consts::PI)
            } else {
                Quat::IDENTITY
            };
            let spin = car_graph.add_node(
                format!("Wheel_Spin_{i}"),
                Some(hub),
                Vec3::ZERO,
                init_spin,
                Vec3::ONE,
            );
            wheel_hub_nodes[i] = hub;
            wheel_spin_nodes[i] = spin;
        }
        car_graph.propagate_transforms();

        // Exotic Ferrari/McLaren Rosso Corsa Carmine metallic-flake supercar body with wet clearcoat (1.0)!
        let car_chassis_obj = renderer.add_object_with_material(
            mesh_chassis,
            mat_car_paint,
            car_xform,
            [0.86, 0.048, 0.056, 0.0],
            1.0,
            1.0,
            1.0,
        );
        // Mirror-tinted seamless fighter-jet canopy glass
        let car_canopy_obj = renderer.add_object_with_clearcoat(
            mesh_canopy,
            car_xform,
            [0.02, 0.03, 0.055, 0.0],
            0.94,
            0.05,
            0.0,
            1.0,
        );
        // 2x2 Twill Woven Forged Carbon-Fiber splitter, diffuser & swan-neck struts
        let car_carbon_obj = renderer.add_object_with_material(
            mesh_carbon,
            mat_car_carbon,
            car_xform,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.55,
        );
        // Articulated Active GT Rear Wing (Airbrake on braking, DRS on Nitro!)
        let wing_world = car_graph.node(car_wing_node).unwrap().world_matrix;
        let car_wing_obj = renderer.add_object_with_material(
            mesh_active_wing,
            mat_car_carbon,
            wing_world,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.65,
        );
        // Crisp automotive Xenon LED DRL headlights
        let car_trim_obj = renderer.add_object(
            mesh_trim,
            car_xform,
            [0.95, 0.97, 1.0, 3.2],
            0.1,
            0.15,
            0.0,
        );
        // Blazing HDR crimson full-width tail lightbar (blooms vividly!)
        let car_tail_obj = renderer.add_object(
            mesh_tail,
            car_xform,
            [1.0, 0.10, 0.24, 3.8],
            0.1,
            0.15,
            0.0,
        );
        // Twin plasma nitro exhaust plumes
        let car_nitro_obj = renderer.add_object(
            nitro_m,
            car_xform,
            [0.15, 0.96, 1.0, 4.2],
            0.0,
            0.1,
            4.0,
        );
        renderer.set_object_visible(car_nitro_obj, false);

        let mut tire_objs = [0usize; 4];
        let mut rim_objs = [0usize; 4];
        let mut brake_disc_objs = [0usize; 4];
        for i in 0..4 {
            let ww = car_graph.node(wheel_spin_nodes[i]).unwrap().world_matrix;
            // Matte dark vulcanized rubber tire
            tire_objs[i] =
                renderer.add_object(mesh_tire, ww, [0.024, 0.026, 0.032, 0.0], 0.08, 0.72, 0.0);
            // Bright machined titanium forged alloy rim (hot-swaps to 10-spoke twin-Y `.glb`!)
            rim_objs[i] =
                renderer.add_object(mesh_rim, ww, [0.64, 0.69, 0.78, 0.0], 0.94, 0.16, 0.0);
            // Ventilated carbon-ceramic brake disc (heats to glowing incandescent orange-red!)
            brake_disc_objs[i] =
                renderer.add_object(mesh_brake_disc, ww, [0.34, 0.31, 0.30, 0.0], 0.78, 0.36, 0.0);
            renderer.set_object_casts_shadow(brake_disc_objs[i], false);
        }

        // 4b. 6 Real 3D AI Grand-Tour Opponent Supercars (sharing real CarConcept `.glb` meshes via GPU instancing!)
        let ai_traffic = AiTrafficSystem::spawn(&track);
        let (ai_ch, ai_ca, ai_cb, ai_hd, ai_tl, ai_ti, ai_rm) = ai_traffic.build_body_instances();
        let ai_chassis_batch = renderer.add_instanced_batch(mesh_chassis, mat_car_paint, 1.0, 1.0, 1.0, true, &ai_ch);
        let ai_canopy_batch = renderer.add_instanced_batch(mesh_canopy, 0, 0.94, 0.05, 1.0, false, &ai_ca);
        let ai_carbon_batch = renderer.add_instanced_batch(mesh_carbon, mat_car_carbon, 1.0, 1.0, 0.55, false, &ai_cb);
        let ai_head_batch = renderer.add_instanced_batch(mesh_trim, 0, 0.1, 0.15, 0.0, false, &ai_hd);
        let ai_tail_batch = renderer.add_instanced_batch(mesh_tail, 0, 0.1, 0.15, 0.0, false, &ai_tl);
        let ai_tire_batch = renderer.add_instanced_batch(mesh_tire, 0, 0.08, 0.72, 0.0, false, &ai_ti);
        let ai_rim_batch = renderer.add_instanced_batch(mesh_rim, 0, 0.94, 0.16, 0.0, false, &ai_rm);

        // 5. Holographic Ghost Rival Car (material_type = 5.0)
        let ghost_rival = GhostRecording::build_studio_par_ghost(&track);
        let ghost_obj = renderer.add_object(
            ghost_m,
            car_xform,
            [0.0, 0.95, 1.0, 2.0],
            0.2,
            0.1,
            5.0,
        );

        let mut camera = Camera::new(width as f32 / height.max(1) as f32);
        camera.fov_y_rad = 54.0_f32.to_radians();
        camera.far = 1100.0;

        let fwd3 = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos());
        let init_eye = car.pos - fwd3 * 6.8 + Vec3::Y * 2.25;
        let init_target = car.pos + fwd3 * 7.5 + Vec3::Y * 1.0;
        camera.set_look_at(init_eye, init_target, Vec3::Y);
        renderer.set_car_shadow(car.pos, car.yaw);

        let now = now_ms();

        Self {
            renderer,
            camera,
            pacer: FramePacer::new(60),
            input: InputState::default(),
            track,
            car,
            vfx: CyberVfxSystem::new(),
            ghost_rival,
            ghost_recorder: GhostRecorder::new(),
            personal_best_score: 0,
            slug,
            run_seed,
            elapsed_sec: 0.0,
            paused: false,
            destroyed: false,
            run_emitted: false,
            last_ts_ms: now,
            last_telemetry_ms: now,
            camera_mode: CameraMode::Chase,
            smooth_cam_eye: init_eye,
            smooth_cam_target: init_target,
            mat_asphalt,
            mat_basalt,
            mat_meadow,
            mat_rail_left,
            mat_rail_right,
            mat_gantry,
            mat_building,
            mat_foliage,
            mat_curb,
            mat_car_paint,
            mat_car_carbon,
            mesh_chassis,
            mesh_canopy,
            mesh_carbon,
            mesh_active_wing,
            mesh_brake_disc,
            mesh_trim,
            mesh_tail,
            mesh_tire,
            mesh_rim,
            mesh_bollard,
            mesh_chevron,
            mesh_tunnel_arch,
            mesh_bridge_pylon,
            mesh_coastal_villa,
            mesh_modern_tower,
            mesh_pit_grandstand,
            mesh_pine_tree,
            ai_traffic,
            ai_chassis_batch,
            ai_canopy_batch,
            ai_carbon_batch,
            ai_head_batch,
            ai_tail_batch,
            ai_tire_batch,
            ai_rim_batch,
            car_graph,
            car_root_node,
            car_wing_node,
            wheel_hub_nodes,
            wheel_spin_nodes,
            wing_pitch_rad: 0.0,
            brake_heat: 0.0,
            car_chassis_obj,
            car_canopy_obj,
            car_carbon_obj,
            car_wing_obj,
            car_trim_obj,
            car_tail_obj,
            car_nitro_obj,
            tire_objs,
            rim_objs,
            brake_disc_objs,
            bollard_batch,
            bollard_instances,
            ghost_obj,
            checkpoint_objs,
            accent_rgb: [1.0, 0.58, 0.24],
            on_event,
        }
    }

    fn update_checkpoint_highlights(&mut self) {
        let next_slot = self.car.next_cp_slot;
        for c in 0..CHECKPOINTS_PER_LAP {
            let color = if c == next_slot {
                [1.0, 0.76, 0.12, 1.55] // Warm motorsport gold active target gate
            } else if c == 0 {
                [1.0, 0.24, 0.18, 1.15] // Crimson Start/Finish timing arch
            } else {
                [0.85, 0.92, 1.0, 0.85] // Brushed-steel white ambient sector arch
            };
            self.renderer
                .update_object_appearance(self.checkpoint_objs[c], color, 0.25, 0.25, 4.0);
        }
    }

    fn tick(&mut self, dt: f32) {
        self.elapsed_sec += dt;
        self.car.step(&self.track, &self.input, dt);

        // Advance 6 live 3D AI opponent supercars + resolve elastic collisions & near-miss overtake bonuses!
        let traffic_fx = self.ai_traffic.step(
            &self.track,
            self.car.pos,
            self.car.speed_ms,
            self.car.mass_kg(),
            self.elapsed_sec,
            dt,
        );
        if traffic_fx.collision_impulse.length_squared() > 1.0 {
            self.car.apply_external_impulse(traffic_fx.collision_impulse);
            self.car.shake_impulse = (self.car.shake_impulse + 0.45).min(1.0);
            if let Some(cp) = traffic_fx.collision_point {
                self.vfx.spawn_collision_sparks(cp);
            }
        }
        if traffic_fx.clean_overtakes > 0 && !self.car.finished {
            let bonus = (traffic_fx.clean_overtakes as f32) * 150.0;
            self.car.total_score += bonus;
            self.car.nitro = (self.car.nitro + (traffic_fx.clean_overtakes as f32) * 6.0).min(100.0);
        }
        let (ai_ch, ai_ca, ai_cb, ai_hd, ai_tl, ai_ti, ai_rm) = self.ai_traffic.build_body_instances();
        self.renderer.update_instanced_batch(self.ai_chassis_batch, &ai_ch);
        self.renderer.update_instanced_batch(self.ai_canopy_batch, &ai_ca);
        self.renderer.update_instanced_batch(self.ai_carbon_batch, &ai_cb);
        self.renderer.update_instanced_batch(self.ai_head_batch, &ai_hd);
        self.renderer.update_instanced_batch(self.ai_tail_batch, &ai_tl);
        self.renderer.update_instanced_batch(self.ai_tire_batch, &ai_ti);
        self.renderer.update_instanced_batch(self.ai_rim_batch, &ai_rm);

        self.vfx.step(&self.car, dt);

        if self.car.run_started && !self.car.finished {
            self.ghost_recorder.maybe_record(
                self.car.run_time_sec,
                self.car.pos,
                self.car.yaw,
                self.car.roll,
            );
        }

        if self.car.checkpoint_just_hit {
            self.update_checkpoint_highlights();
        }

        // Sync player hypercar via hierarchical `SceneGraph` (Chassis -> Active Wing & 4 Wheel Assemblies!)
        let target_wing_pitch = if self.car.is_braking && self.car.speed_ms > 16.0 {
            0.46_f32 // +26 deg high-downforce Airbrake deployment!
        } else if self.car.is_boosting {
            -0.16_f32 // -9 deg low-drag DRS flatten!
        } else {
            ((self.car.speed_ms / 90.0) * 0.10).clamp(0.0, 0.10)
        };
        self.wing_pitch_rad += (target_wing_pitch - self.wing_pitch_rad) * (dt * 11.0).min(1.0);

        // Carbon-ceramic brake rotor thermal simulation (heats bright molten orange-red under braking!)
        if self.car.is_braking && self.car.speed_ms > 12.0 {
            self.brake_heat = (self.brake_heat + dt * 1.85).min(1.0);
        } else {
            self.brake_heat = (self.brake_heat - dt * (0.28 + self.car.speed_ms * 0.004)).max(0.0);
        }

        self.car_graph
            .set_local_trs(self.car_root_node, self.car.pos, self.car.rot, Vec3::ONE);
        self.car_graph.set_local_trs(
            self.car_wing_node,
            Vec3::new(0.0, 1.07, -1.96),
            Quat::from_rotation_x(self.wing_pitch_rad),
            Vec3::ONE,
        );
        let wheels = self.car.wheels();
        for (i, w) in wheels.iter().enumerate() {
            self.car_graph.set_local_trs(
                self.wheel_hub_nodes[i],
                w.local_offset,
                Quat::from_rotation_y(w.steer_rad),
                Vec3::ONE,
            );
            // Rotate right-side wheels 180 deg around Y so outward forged rim dish faces right with CCW winding!
            let spin_rot = if w.local_offset.x < 0.0 {
                Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-w.spin_rad)
            } else {
                Quat::from_rotation_x(w.spin_rad)
            };
            self.car_graph.set_local_trs(
                self.wheel_spin_nodes[i],
                Vec3::ZERO,
                spin_rot,
                Vec3::ONE,
            );
        }
        self.car_graph.propagate_transforms();

        let car_xform = self.car_graph.node(self.car_root_node).unwrap().world_matrix;
        let wing_xform = self.car_graph.node(self.car_wing_node).unwrap().world_matrix;
        self.renderer.set_car_shadow(self.car.pos, self.car.yaw);
        self.renderer.update_object_transform(self.car_chassis_obj, car_xform);
        self.renderer.update_object_transform(self.car_canopy_obj, car_xform);
        self.renderer.update_object_transform(self.car_carbon_obj, car_xform);
        self.renderer.update_object_transform(self.car_wing_obj, wing_xform);
        self.renderer.update_object_transform(self.car_trim_obj, car_xform);
        self.renderer.update_object_transform(self.car_tail_obj, car_xform);

        // Dynamic HDR tail lightbar radiance
        let tail_color = if self.car.is_boosting {
            [0.18, 0.96, 1.0, 4.8]
        } else if self.car.is_braking {
            [1.0, 0.06, 0.16, 5.2]
        } else if self.car.is_drifting {
            [1.0, 0.22, 0.18, 4.4]
        } else {
            [1.0, 0.10, 0.24, 3.6]
        };
        self.renderer
            .update_object_appearance(self.car_tail_obj, tail_color, 0.1, 0.15, 0.0);

        let show_flames = self.car.is_boosting || (self.car.is_drifting && self.car.speed_ms > 32.0);
        self.renderer.set_object_visible(self.car_nitro_obj, show_flames);
        if show_flames {
            let pulse = 0.85 + 0.35 * (self.elapsed_sec * 38.0).sin();
            let scale_z = if self.car.is_boosting { 1.45 * pulse } else { 0.72 * pulse };
            let flame_xform = car_xform * Mat4::from_scale(Vec3::new(1.0, 1.0, scale_z));
            self.renderer.update_object_transform(self.car_nitro_obj, flame_xform);
            let flame_col = if self.car.is_boosting {
                [0.25, 0.96, 1.0, 4.6]
            } else {
                [1.0, 0.45, 0.10, 3.4]
            };
            self.renderer
                .update_object_appearance(self.car_nitro_obj, flame_col, 0.0, 0.1, 4.0);
        }

        // Apply propagated wheel world transforms + glowing carbon-ceramic brake discs
        let h = self.brake_heat;
        let disc_color = [
            0.34 + 0.66 * h,
            0.31 - 0.03 * h,
            0.30 - 0.26 * h,
            h * h * 4.4,
        ];
        for i in 0..4 {
            let world_w = self.car_graph.node(self.wheel_spin_nodes[i]).unwrap().world_matrix;
            self.renderer.update_object_transform(self.tire_objs[i], world_w);
            self.renderer.update_object_transform(self.rim_objs[i], world_w);
            self.renderer.update_object_transform(self.brake_disc_objs[i], world_w);
            self.renderer
                .update_object_appearance(self.brake_disc_objs[i], disc_color, 0.78, 0.36, 0.0);
        }

        // Sync 24 dynamic knockable safety bollards into 1 single GPU-instanced buffer (zero alloc!)
        for (i, inst) in self.bollard_instances.iter_mut().enumerate() {
            let bm = self.car.bollard_matrix(i, 1.0);
            inst.model = bm.to_cols_array_2d();
        }
        self.renderer
            .update_instanced_batch(self.bollard_batch, &self.bollard_instances);

        // Holographic Ghost Rival Car
        if self.car.run_started {
            if let Some(ghost_mat) = self.ghost_rival.sample_matrix(self.car.run_time_sec) {
                self.renderer.set_object_visible(self.ghost_obj, true);
                self.renderer.update_object_transform(self.ghost_obj, ghost_mat);
            } else {
                self.renderer.set_object_visible(self.ghost_obj, false);
            }
        } else {
            // Park ghost visibly slightly ahead on the start grid for dramatic opening frame!
            if let Some(ghost_mat) = self.ghost_rival.sample_matrix(0.28) {
                self.renderer.set_object_visible(self.ghost_obj, true);
                self.renderer.update_object_transform(self.ghost_obj, ghost_mat);
            }
        }

        // 4-Mode Motorsport Camera Rig (Chase / Wide Drift / Hood / Road-Hugging Bumper)
        // + Automatic 360-deg Cinematic Orbit Showcase upon crossing the Finish Line!
        let fwd_h = Vec3::new(self.car.yaw.sin(), 0.0, self.car.yaw.cos());
        let right_h = Vec3::new(-self.car.yaw.cos(), 0.0, self.car.yaw.sin());
        let speed_ratio = (self.car.speed_ms / 95.0).clamp(0.0, 1.0);

        let (desired_eye, desired_target, desired_fov_deg, cam_up) = if self.car.finished {
            let orbit_ang = self.elapsed_sec * 0.58;
            let orbit_off = Vec3::new(orbit_ang.sin() * 6.4, 1.85, orbit_ang.cos() * 6.4);
            (
                self.car.pos + orbit_off,
                self.car.pos + Vec3::Y * 0.85,
                50.0,
                Vec3::Y,
            )
        } else {
            let cam_bank = Quat::from_axis_angle(fwd_h, self.car.roll * 0.34) * Vec3::Y;
            match self.camera_mode {
                CameraMode::Chase => {
                    let back = 6.7 + speed_ratio * 1.45;
                    let height = 2.20 + speed_ratio * 0.30;
                    let drift_swing = right_h * (self.car.slip_angle * 2.35);
                    (
                        self.car.pos - fwd_h * back + Vec3::Y * height + drift_swing,
                        self.car.pos + fwd_h * 9.5 + Vec3::Y * 1.05,
                        54.0 + speed_ratio * 15.0 + if self.car.is_boosting { 6.5 } else { 0.0 },
                        cam_bank,
                    )
                }
                CameraMode::LowDrift => {
                    let back = 5.1 + speed_ratio * 0.90;
                    let drift_swing = right_h * (self.car.slip_angle * 3.25);
                    (
                        self.car.pos - fwd_h * back + Vec3::Y * 1.34 + drift_swing,
                        self.car.pos + fwd_h * 11.0 + Vec3::Y * 0.82,
                        59.0 + speed_ratio * 15.0 + if self.car.is_boosting { 7.5 } else { 0.0 },
                        cam_bank,
                    )
                }
                CameraMode::Hood => (
                    self.car.pos + fwd_h * 0.95 + Vec3::Y * 1.18,
                    self.car.pos + fwd_h * 24.0 + Vec3::Y * 0.80,
                    64.0 + speed_ratio * 12.0,
                    cam_bank,
                ),
                CameraMode::Bumper => (
                    self.car.pos + fwd_h * 2.48 + Vec3::Y * 0.56,
                    self.car.pos + fwd_h * 28.0 + Vec3::Y * 0.50,
                    70.0 + speed_ratio * 11.0 + if self.car.is_boosting { 5.0 } else { 0.0 },
                    cam_bank,
                ),
            }
        };

        let follow_lerp = if self.car.finished {
            (dt * 3.8).min(1.0)
        } else {
            match self.camera_mode {
                CameraMode::Hood | CameraMode::Bumper => 1.0,
                _ => (dt * 9.5).min(1.0),
            }
        };
        self.smooth_cam_eye = self.smooth_cam_eye.lerp(desired_eye, follow_lerp);
        self.smooth_cam_target = self.smooth_cam_target.lerp(desired_target, (dt * 12.0).min(1.0));

        let shake_amp = if self.car.finished {
            0.0
        } else {
            self.car.shake_impulse * 0.20 + if self.car.is_boosting { 0.032 } else { 0.0 }
        };
        let shake = if shake_amp > 0.001 {
            Vec3::new(
                (self.elapsed_sec * 57.0).sin() * shake_amp,
                (self.elapsed_sec * 73.0).cos() * shake_amp * 0.65,
                0.0,
            )
        } else {
            Vec3::ZERO
        };

        let target_fov = desired_fov_deg.to_radians();
        self.camera.fov_y_rad += (target_fov - self.camera.fov_y_rad) * (dt * 6.5).min(1.0);
        self.camera
            .set_look_at(self.smooth_cam_eye + shake, self.smooth_cam_target, cam_up);

        if self.car.finished && !self.run_emitted {
            self.run_emitted = true;
            self.complete_run();
        }
    }

    fn frame(&mut self, ts_ms: f64) {
        if self.destroyed {
            return;
        }
        let raw_dt = ((ts_ms - self.last_ts_ms) / 1000.0) as f32;
        self.last_ts_ms = ts_ms;

        if !self.paused {
            let steps = self.pacer.advance(raw_dt.max(0.001));
            if let Some(new_scale) = self.pacer.take_scale_update() {
                self.renderer.set_render_scale(new_scale);
            }
            for _ in 0..steps {
                let dt = self.pacer.fixed_dt;
                self.tick(dt);
            }
        }

        // Upload persistent 3D skidmark decals (dirty-flagged), volumetric smoke & additive HDR VFX
        if self.vfx.take_dirty_decals() {
            self.renderer.set_decals(&self.vfx.decal_vertices);
        }
        let eye = self.camera.eye_position();
        self.vfx
            .build_vertices(eye, self.camera.target, self.elapsed_sec, self.car.speed_ms);
        self.renderer.set_smoke_particles(&self.vfx.smoke_vertices);
        self.renderer.set_particles(&self.vfx.vertices);

        // Build 32-Light Dynamic Array:
        //   0-1 : Dual 6-DOF Car Headlight Spotlights (pitch dynamically with Rapier3D suspension!)
        //   2   : Dynamic Rear Brake / Drift / Nitro Tail Glow
        //   3.. : Nearest Overhead Canyon Highway Streetlamps + Active Checkpoint Gate Glow
        let car_fwd = (self.car.rot * Vec3::Z).normalize_or_zero();
        let car_right = (self.car.rot * (-Vec3::X)).normalize_or_zero();
        let car_up = (self.car.rot * Vec3::Y).normalize_or_zero();
        let spot_dir = (car_fwd - car_up * 0.10).normalize_or_zero();

        let head_l = self.car.pos + car_fwd * 2.32 - car_right * 0.64 + car_up * 0.56;
        let head_r = self.car.pos + car_fwd * 2.32 + car_right * 0.64 + car_up * 0.56;
        let tail_pos = self.car.pos - car_fwd * 2.65 + car_up * 0.85;
        let (tail_rgb, tail_power) = if self.car.is_boosting {
            ([0.14, 0.96, 1.0], 78.0)
        } else if self.car.is_braking {
            ([1.0, 0.08, 0.16], 86.0)
        } else if self.car.is_drifting {
            ([1.0, 0.25, 0.14], 54.0)
        } else {
            ([1.0, 0.10, 0.24], 32.0)
        };

        let mut dynamic_lights = Vec::with_capacity(32);
        // Dual high-intensity automotive LED headlight cones
        dynamic_lights.push(DynamicLight::spot(
            head_l,
            (spot_dir - car_right * 0.04).normalize(),
            [0.92, 0.97, 1.08],
            145.0,
            72.0,
            0.22,
            0.58,
        ));
        dynamic_lights.push(DynamicLight::spot(
            head_r,
            (spot_dir + car_right * 0.04).normalize(),
            [0.92, 0.97, 1.08],
            145.0,
            72.0,
            0.22,
            0.58,
        ));
        // Rear tail / brake / nitro glow pool
        dynamic_lights.push(DynamicLight::point(tail_pos, tail_rgb, tail_power, 26.0));

        // Active next checkpoint gate warm motorsport amber bounce light
        let next_cp_seg = self.track.checkpoint_segments[self.car.next_cp_slot];
        let cp_s = self.track.samples[next_cp_seg];
        dynamic_lights.push(DynamicLight::point(
            cp_s.pos + cp_s.up * 5.2,
            [1.0, 0.72, 0.22],
            88.0,
            36.0,
        ));

        // Stream 6 nearest overhead streetlamps + tunnel ceiling LEDs within 120m (10 total active lights -> locked 60 FPS!)
        let mut lamp_candidates: Vec<(f32, Vec3, [f32; 3], f32, f32)> = self
            .track
            .street_lamps
            .iter()
            .map(|l| (l.light_pos, l.color, 92.0_f32, 36.0_f32))
            .chain(
                self.track
                    .tunnel_lights
                    .iter()
                    .map(|l| (l.light_pos, l.color, 130.0_f32, 32.0_f32)),
            )
            .filter_map(|(pos, color, intensity, range)| {
                let d2 = pos.distance_squared(self.car.pos);
                if d2 < 120.0 * 120.0 {
                    Some((d2, pos, color, intensity, range))
                } else {
                    None
                }
            })
            .collect();
        lamp_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, pos, color, intensity, range) in lamp_candidates.iter().take(6) {
            dynamic_lights.push(DynamicLight::point(pos, color, intensity, range));
        }

        self.renderer.set_dynamic_lights(&dynamic_lights);

        let headlight_pool = self.car.pos + car_fwd * 10.5 + Vec3::Y * 1.4;
        self.renderer.render_with_lights(
            &self.camera,
            self.elapsed_sec,
            self.accent_rgb,
            (headlight_pool, 64.0),
            (tail_pos, tail_rgb, tail_power),
            if self.car.is_boosting { 1.0 } else { 0.0 },
        );

        // Emit throttled telemetry (~10 Hz)
        if ts_ms - self.last_telemetry_ms >= 100.0 {
            self.last_telemetry_ms = ts_ms;
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"fps".into(), &JsValue::from(self.pacer.rolling_fps()));
            let _ = js_sys::Reflect::set(
                &obj,
                &"frameTimeMs".into(),
                &JsValue::from(((self.pacer.rolling_frame_ms() as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(self.car.display_score()));
            let _ = js_sys::Reflect::set(&obj, &"speedKmh".into(), &JsValue::from(self.car.speed_kmh().round() as u32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftMultiplier".into(),
                &JsValue::from(((self.car.drift_multiplier as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"lap".into(), &JsValue::from(self.car.lap));
            let _ = js_sys::Reflect::set(&obj, &"totalLaps".into(), &JsValue::from(TOTAL_LAPS));
            let _ = js_sys::Reflect::set(&obj, &"checkpoints".into(), &JsValue::from(self.car.checkpoints_cleared));
            let _ = js_sys::Reflect::set(&obj, &"totalCheckpoints".into(), &JsValue::from(TOTAL_CHECKPOINTS));
            let _ = js_sys::Reflect::set(&obj, &"nitroPct".into(), &JsValue::from(self.car.nitro.round() as u32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftScore".into(),
                &JsValue::from(self.car.unbanked_drift_score.round() as u32),
            );
            let _ = js_sys::Reflect::set(&obj, &"isDrifting".into(), &JsValue::from(self.car.is_drifting));
            let _ = js_sys::Reflect::set(&obj, &"isBoosting".into(), &JsValue::from(self.car.is_boosting));
            let _ = js_sys::Reflect::set(&obj, &"rpm".into(), &JsValue::from(self.car.rpm.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"gear".into(), &JsValue::from(self.car.gear as i32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"lateralG".into(),
                &JsValue::from(((self.car.lateral_g as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"longG".into(),
                &JsValue::from(((self.car.long_g as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftAngleDeg".into(),
                &JsValue::from(self.car.slip_angle.to_degrees().abs().round() as u32),
            );
            let cam_label = if self.car.finished {
                "ORBIT"
            } else {
                self.camera_mode.label()
            };
            let _ = js_sys::Reflect::set(&obj, &"cameraMode".into(), &JsValue::from_str(cam_label));
            let _ = js_sys::Reflect::set(&obj, &"onCurb".into(), &JsValue::from(self.car.on_curb));
            let _ = js_sys::Reflect::set(&obj, &"onPuddle".into(), &JsValue::from(self.car.on_puddle));
            let _ = js_sys::Reflect::set(
                &obj,
                &"lapTimeMs".into(),
                &JsValue::from((self.car.run_time_sec * 1000.0).round() as u32),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"renderScale".into(),
                &JsValue::from(((self.renderer.active_render_scale() as f64) * 100.0).round() / 100.0),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"culledObjects".into(),
                &JsValue::from(self.renderer.last_culled_objects()),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"backend".into(),
                &JsValue::from_str(self.renderer.backend_label),
            );
            let state_str = if self.car.finished {
                "finished"
            } else if self.paused {
                "paused"
            } else {
                "playing"
            };
            let _ = js_sys::Reflect::set(&obj, &"state".into(), &JsValue::from_str(state_str));
            emit_event(&self.on_event, "TELEMETRY", obj.into());
        }
    }

    fn complete_run(&mut self) {
        let final_score = self.car.display_score() as u64;
        let duration_ms = ((self.car.run_time_sec * 1000.0).round() as u64).max(3000);
        let cp = self.car.checkpoints_cleared as u64;
        let digest = compute_deterministic_run_digest(
            &self.slug,
            self.run_seed,
            final_score,
            duration_ms,
            cp,
        );

        if (final_score as u32) >= self.personal_best_score {
            self.personal_best_score = final_score as u32;
            let new_ghost = self.ghost_recorder.finish(final_score as u32, self.car.run_time_sec);
            let serialized = new_ghost.serialize_compact();
            self.ghost_rival = new_ghost;

            let save_obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&save_obj, &"slotKey".into(), &JsValue::from_str("pb_ghost_v1"));
            let _ = js_sys::Reflect::set(&save_obj, &"payload".into(), &JsValue::from_str(&serialized));
            emit_event(&self.on_event, "SAVE_REQUEST", save_obj.into());
        }

        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(final_score as u32));
        let _ = js_sys::Reflect::set(&obj, &"durationMs".into(), &JsValue::from(duration_ms as u32));
        let _ = js_sys::Reflect::set(&obj, &"checkpoints".into(), &JsValue::from(cp as u32));
        let _ = js_sys::Reflect::set(&obj, &"telemetryHash".into(), &JsValue::from_str(&digest));
        emit_event(&self.on_event, "RUN_COMPLETE", obj.into());
    }

    fn upload_named_texture(
        &mut self,
        material_name: &str,
        slot_name: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        let slot = match slot_name {
            "albedo" => MaterialTextureSlot::Albedo,
            "normal" => MaterialTextureSlot::Normal,
            "orm" => MaterialTextureSlot::Orm,
            "emissive" => MaterialTextureSlot::Emissive,
            _ => return,
        };
        match material_name {
            "asphalt_wet" => {
                let _ = self.renderer.upload_material_texture(self.mat_asphalt, slot, width, height, rgba);
            }
            "basalt_cliff" => {
                let _ = self.renderer.upload_material_texture(self.mat_basalt, slot, width, height, rgba);
            }
            "meadow_grass" => {
                let _ = self.renderer.upload_material_texture(self.mat_meadow, slot, width, height, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_foliage, slot, width, height, rgba);
            }
            "guardrail_steel" => {
                let _ = self.renderer.upload_material_texture(self.mat_rail_left, slot, width, height, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_rail_right, slot, width, height, rgba);
            }
            "concrete_gantry" => {
                let _ = self.renderer.upload_material_texture(self.mat_gantry, slot, width, height, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_building, slot, width, height, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_curb, slot, width, height, rgba);
            }
            "car_paint" => {
                let _ = self.renderer.upload_material_texture(self.mat_car_paint, slot, width, height, rgba);
            }
            "car_carbon" => {
                let _ = self.renderer.upload_material_texture(self.mat_car_carbon, slot, width, height, rgba);
            }
            _ => {}
        }
    }

    /// Decodes a streamed binary glTF 2.0 (`.glb`) scene pack and hot-swaps any matching
    /// named vehicle or modular world prop GPU mesh slots with zero frame drops!
    fn load_glb_pack(&mut self, _asset_name: &str, bytes: &[u8]) -> u32 {
        let Ok(scene) = load_glb_scene(bytes) else {
            return 0;
        };
        let mut swapped = 0u32;
        for node in &scene.nodes {
            if node.is_collider {
                continue;
            }
            let Some(m_idx) = node.mesh_index else {
                continue;
            };
            let Some(glb_mesh) = scene.meshes.get(m_idx) else {
                continue;
            };
            let target_slot = match node.name.as_str() {
                "Chassis" => Some(self.mesh_chassis),
                "Canopy_Glass" => Some(self.mesh_canopy),
                "Carbon_Aero" => Some(self.mesh_carbon),
                "Active_Wing" => Some(self.mesh_active_wing),
                "Brake_Disc" => Some(self.mesh_brake_disc),
                "Headlights" => Some(self.mesh_trim),
                "Taillights" => Some(self.mesh_tail),
                "Tire" => Some(self.mesh_tire),
                "Rim" => Some(self.mesh_rim),
                "Bollard_Dynamic" => Some(self.mesh_bollard),
                "Chevron_Sign" => Some(self.mesh_chevron),
                "Tunnel_Arch" => Some(self.mesh_tunnel_arch),
                "Bridge_Pylon" => Some(self.mesh_bridge_pylon),
                "Coastal_Villa" => Some(self.mesh_coastal_villa),
                "Modern_Tower" => Some(self.mesh_modern_tower),
                "Pit_Grandstand" => Some(self.mesh_pit_grandstand),
                "Pine_Tree" => Some(self.mesh_pine_tree),
                _ => None,
            };
            let Some(slot) = target_slot else {
                continue;
            };
            let mut merged = MeshData::default();
            for prim in &glb_mesh.primitives {
                let part = MeshData::from_glb_primitive(prim);
                merged.push_transformed(&part, Mat4::IDENTITY);
            }
            if !merged.vertices.is_empty() && !merged.indices.is_empty() {
                self.renderer.replace_mesh(slot, &merged);
                swapped += 1;
            }
        }
        swapped
    }

    fn restart(&mut self, new_seed: u64) {
        self.run_seed = new_seed;
        self.car.reset_to_start(&self.track);
        self.ai_traffic.reset(&self.track);
        self.vfx.reset();
        self.renderer.set_decals(&[]);
        self.renderer.set_smoke_particles(&[]);
        self.ghost_recorder.reset();
        self.run_emitted = false;
        self.paused = false;
        self.wing_pitch_rad = 0.0;
        self.brake_heat = 0.0;
        self.last_ts_ms = now_ms();
        self.update_checkpoint_highlights();

        // Sync reset dynamic bollards into GPU instance buffer immediately
        for (i, inst) in self.bollard_instances.iter_mut().enumerate() {
            let bm = self.car.bollard_matrix(i, 1.0);
            inst.model = bm.to_cols_array_2d();
        }
        self.renderer
            .update_instanced_batch(self.bollard_batch, &self.bollard_instances);

        let fwd_h = Vec3::new(self.car.yaw.sin(), 0.0, self.car.yaw.cos());
        self.smooth_cam_eye = self.car.pos - fwd_h * 6.8 + Vec3::Y * 2.25;
        self.smooth_cam_target = self.car.pos + fwd_h * 7.5 + Vec3::Y * 1.0;
        self.renderer.set_car_shadow(self.car.pos, self.car.yaw);
    }
}

#[wasm_bindgen]
pub async fn spielcade_init(
    canvas: JsValue,
    config: JsValue,
    on_event: Option<js_sys::Function>,
) -> Result<JsValue, JsValue> {
    let width = js_sys::Reflect::get(&config, &"width".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0) as u32;
    let height = js_sys::Reflect::get(&config, &"height".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0) as u32;
    let dpr = js_sys::Reflect::get(&config, &"dpr".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(1.0, 2.0) as f32;
    let run_seed = js_sys::Reflect::get(&config, &"runSeed".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as u64;
    let slug = js_sys::Reflect::get(&config, &"slug".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "cyber-canyon-drift".to_string());

    let pixel_w = ((width as f32) * dpr).round().max(1.0) as u32;
    let pixel_h = ((height as f32) * dpr).round().max(1.0) as u32;

    let renderer = if let Ok(offscreen) = canvas.clone().dyn_into::<web_sys::OffscreenCanvas>() {
        PbrRenderer::from_offscreen_canvas(offscreen, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else if let Ok(html_canvas) = canvas.dyn_into::<web_sys::HtmlCanvasElement>() {
        PbrRenderer::from_html_canvas(html_canvas, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else {
        return Err(JsValue::from_str("Expected OffscreenCanvas or HtmlCanvasElement"));
    };

    let backend_str = renderer.backend_label;
    let game = Rc::new(RefCell::new(CyberCanyonGame::build(
        renderer, slug, pixel_w, pixel_h, run_seed, on_event,
    )));

    ACTIVE_GAME.with(|slot| {
        *slot.borrow_mut() = Some(game.clone());
    });

    let raf_handle: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let raf_clone = raf_handle.clone();
    let game_loop = game.clone();

    *raf_clone.borrow_mut() = Some(Closure::wrap(Box::new(move |ts: f64| {
        let still_alive = {
            let mut g = game_loop.borrow_mut();
            g.frame(ts);
            !g.destroyed
        };
        if still_alive {
            if let Some(ref cb) = *raf_handle.borrow() {
                schedule_raf(cb);
            }
        }
    }) as Box<dyn FnMut(f64)>));

    if let Some(ref cb) = *raf_clone.borrow() {
        schedule_raf(cb);
    }

    Ok(JsValue::from_str(backend_str))
}

#[wasm_bindgen]
pub fn spielcade_resize(width: u32, height: u32, dpr: f32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            let scale = dpr.clamp(1.0, 2.0);
            let pw = ((width as f32) * scale).round().max(1.0) as u32;
            let ph = ((height as f32) * scale).round().max(1.0) as u32;
            g.camera.aspect = (pw as f32) / (ph.max(1) as f32);
            g.renderer.resize(pw, ph);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_upload_texture(
    material_name: &str,
    slot_name: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            game.borrow_mut()
                .upload_named_texture(material_name, slot_name, width, height, rgba);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_load_glb(asset_name: &str, bytes: &[u8]) -> u32 {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            return game.borrow_mut().load_glb_pack(asset_name, bytes);
        }
        0
    })
}

#[wasm_bindgen]
pub fn spielcade_input_key(code: &str, pressed: bool) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.input.set_key_code(code, pressed);
            if pressed && code == "KeyC" {
                g.camera_mode = g.camera_mode.next();
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_pointer(dx: f32, dy: f32, _buttons: u32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.input.pointer_dx += dx;
            g.input.pointer_dy += dy;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_gamepad(axes: &[f32], buttons: &[f32]) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            let raw_steer = axes.first().copied().unwrap_or(0.0);
            let steer = if raw_steer.abs() < 0.12 { 0.0 } else { raw_steer };
            let rt = buttons.get(7).copied().unwrap_or(0.0);
            let lt = buttons.get(6).copied().unwrap_or(0.0);
            let drift = buttons.first().copied().unwrap_or(0.0) > 0.5
                || buttons.get(2).copied().unwrap_or(0.0) > 0.5;
            let boost = buttons.get(1).copied().unwrap_or(0.0) > 0.5
                || buttons.get(5).copied().unwrap_or(0.0) > 0.5;
            g.input.set_gamepad(steer, rt - lt, drift, boost);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_load_save(_slot_key: &str, payload: &str) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            if let Some(parsed) = GhostRecording::parse_compact(payload) {
                g.personal_best_score = parsed.score;
                g.ghost_rival = parsed;
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_pause() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            game.borrow_mut().paused = true;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resume() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.paused = false;
            g.last_ts_ms = now_ms();
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_restart(new_seed: u32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            game.borrow_mut().restart(new_seed as u64);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_set_audio(_muted: bool, _volume: f32) {}

#[wasm_bindgen]
pub fn spielcade_destroy() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow_mut().take() {
            game.borrow_mut().destroyed = true;
        }
    });
}
